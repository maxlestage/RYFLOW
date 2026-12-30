#!/bin/bash
# L'exemple « appareil », dans le simulateur d'un iPhone : chaque capacité, par son hôte natif.
#   essais/ios.sh APPLICATION.app DOSSIER_DES_CAPTURES [MISES_À_JOUR [COMPTES.app]]
set -euo pipefail
# Rien n'attend sans fin : une commande du simulateur a 60 secondes, son démarrage 6 minutes.
borne() { perl -e 'alarm shift; exec @ARGV or die' "$@"; }
# Une machine lente a plus de temps, pas moins de contrôles : RYFLOW_LENTEUR=4 multiplie chaque borne.
fois=${RYFLOW_LENTEUR:-1}
simulateur() { borne $((60 * fois)) xcrun simctl "$@"; }
id=app.ryflow.appareil
telephone=$(simulateur list devices available -j | python3 -c 'import json,sys
for r, l in sorted(json.load(sys.stdin)["devices"].items(), reverse=True):
    for d in l:
        if "iOS" in r and d["name"].startswith("iPhone"): print(d["udid"]); raise SystemExit')
simulateur boot "$telephone" || true
echo "Démarrage du simulateur"
borne $((360 * fois)) xcrun simctl bootstatus "$telephone" -b | tail -1
simulateur install "$telephone" "$1"
echo "Application installée"
simulateur location "$telephone" set 48.8566,2.3522

# Lance l'application, y exécute du JavaScript, et donne son résultat ; 60 secondes au plus.
sortie=$(mktemp)
essai() {
  simulateur terminate "$telephone" $id > /dev/null 2>&1 || true
  : > "$sortie"
  perl -e 'alarm shift; exec @ARGV or die' $((60 * fois)) xcrun simctl launch --console-pty "$telephone" $id -ryflowEssai "$1" > "$sortie" 2>&1 < /dev/null &
  local lance=$!
  for _ in $(seq 1 $((60 * fois - 2))); do
    if grep -aq "RYFLOW ESSAI" "$sortie" || ! kill -0 $lance 2> /dev/null; then break; fi
    sleep 1
  done
  kill $lance 2> /dev/null || true
  wait $lance 2> /dev/null || true
  grep -a "RYFLOW ESSAI" "$sortie" | head -1 || tail -5 "$sortie" >&2
}
echecs=0
verifier() { # nom, motif attendu, vu
  if [[ "$3" =~ $2 ]]; then echo "✓ $1"; else echo "✗ $1 : attendu $2, vu ${3:-rien}"; echecs=$((echecs + 1)); fi
}
debut='const dort = (n) => new Promise((f) => setTimeout(f, n)); const voir = async (s) => { for (let i = 0; i < 100 * FOIS; i++) { const e = document.querySelector(s); if (e) return e.innerText; await dort(200); } return "rien pour " + s; }; await voir("[data-live]"); await dort(1500);'
debut=${debut//FOIS/$fois}
vivre=$debut
# Ce que l'appareil sait faire s'écrit après l'écran : chaque contrôle attend sa réponse.
debut+=" const info = () => (document.querySelector('#info') || {}).innerText; for (let i = 0; i < 100 * $fois && !(info() && document.querySelector('.r-badge')); i++) await dort(200);"

vu=$(essai "$debut return [isSecureContext, innerWidth === document.documentElement.scrollWidth, ...[...document.querySelectorAll('.r-badge')].map((e) => e.innerText)].join('|')")
echo "$vu"
verifier "l'application vit, sans déborder" 'true.*(Prêt|À demander)' "$vu"
simulateur io "$telephone" screenshot "$2/ios-1.png" || echo "pas de capture"
# Rien ne sert d'essayer la suite d'une application qui ne vit pas : on dit plutôt ce que l'on voit.
if [ $echecs -gt 0 ]; then
  echo "--- ce qu'elle a écrit"; tail -20 "$sortie" | cut -c1-400
  echo "--- son journal"
  simulateur spawn "$telephone" log show --last 6m --style compact --predicate 'process == "Application" OR process CONTAINS "WebContent"' 2> /dev/null | grep -iE "error|fail|fault|crash|terminat|denied" | tail -30 | cut -c1-300 || true
  echo "--- l'écran"
  sips -Z 260 -s format jpeg -s formatOptions 40 "$2/ios-1.png" --out "$2/ios-petit.jpg" > /dev/null 2>&1 && base64 -i "$2/ios-petit.jpg" | fold -w 200 || true
  exit 1
fi

for droit in location microphone; do simulateur privacy "$telephone" grant $droit $id; done
vu=$(essai "$debut document.querySelector('#situer').click(); return await voir('#dit_locate')")
verifier "se situer" '48[.]86, 2[.]35' "$vu"
vu=$(essai "$debut document.querySelector('#copier').click(); return await voir('#dit_copy')")
verifier "copier" 'Copié' "$vu"
# Un Mac lent rend le presse-papiers du téléphone avec un peu de retard.
for _ in 1 2 3 4 5; do
  vu=$(simulateur pbpaste "$telephone" || true)
  [ -n "$vu" ] && break
  sleep 2
done
verifier "le texte est dans le presse-papiers" 'écrite en RYTHME' "$vu"
vu=$(essai "$debut document.querySelector('#enregistrer').click(); return await voir('#dit_record') + ' ' + (document.querySelector('audio')?.src ?? '').slice(0, 30)")
verifier "enregistrer" 'Écoutez|ne sait pas' "$vu"
echo "$vu"
vu=$(essai "$debut document.querySelector('#ranger').click(); return await voir('#dit_vault')")
verifier "un secret va au trousseau et en revient" 'paillasson' "$vu"
vu=$(essai "$debut document.querySelector('#garder').click(); return await voir('#dit_base') + ' ' + document.querySelector('#info').innerText")
verifier "la base garde cent notes" '100 .*iOS' "$vu"
vu=$(essai "$debut document.querySelector('#deverrouiller').click(); return await voir('#dit_unlock')")
# Un simulateur sans code le dit, ou attend quelqu'un : jamais il ne laisse passer.
verifier "sans preuve, rien ne se déverrouille" 'ne sait pas|Annulé|rien pour #dit_unlock' "$vu"
vu=$(essai "$debut location.hash = '#/rappel'; await dort(800); const la = document.querySelector('main').innerText.includes('Vous venez de la notification.'); history.back(); await dort(800); return la + ' ' + document.querySelector('main').innerText.includes('Vibrer')")
verifier "un écran, puis le retour" 'true true' "$vu"

# Les mises à jour à distance, écrites par essais/miseajour.sh : le simulateur les prend sur cette machine.
if [ -n "${3:-}" ]; then
  mkdir -p "$3/serveur"
  python3 -m http.server 8099 --bind 127.0.0.1 --directory "$3/serveur" > "$2/miseajour.txt" 2>&1 &
  serveur=$!
  version="$debut await dort(ATTENTE); return info()"
  recevoir() { rm -rf "$2/serveur/"*; cp -r "$2/$1/." "$2/serveur/"; essai "${version/ATTENTE/$((8000 * fois))}" > /dev/null; }
  recevoir fausse "$3"
  vu=$(essai "${version/ATTENTE/500}")
  verifier "une version signée par un autre est refusée" '· 0[.]1[.]0' "$vu"
  recevoir bonne "$3"
  vu=$(essai "${version/ATTENTE/500}")
  verifier "une version de l'auteur se montre à l'ouverture suivante" '· 0[.]2[.]0' "$vu"
  recevoir cassee "$3"
  essai "await new Promise((f) => setTimeout(f, $((26000 * fois)))); return 'attendu'" > /dev/null
  grep -a "RYFLOW :" "$sortie" || echo "  rien abandonné pendant l'ouverture"
  vu=$(essai "${version/ATTENTE/500}")
  verifier "une version qui ne démarre pas rend sa place à la précédente" '· 0[.]2[.]0' "$vu"
  kill $serveur 2> /dev/null || true
fi
# Un lien ouvre son écran ; en dernier, car le système demande d'abord, et sa question reste là.
simulateur openurl "$telephone" "$id:/rappel" || true
sleep 3
simulateur io "$telephone" screenshot "$2/ios-2.png" || echo "pas de capture"
# Des comptes et leur serveur, servi par essais/comptes.sh : la connexion passe par l'hôte natif.
if [ -n "${4:-}" ]; then
  simulateur terminate "$telephone" $id > /dev/null 2>&1 || true
  simulateur install "$telephone" "$4"
  id=app.comptes
  vivre+=" const titre = async (mot) => { for (let i = 0; i < 100 * $fois; i++) { if (document.querySelector('h1')?.innerText.includes(mot)) return true; await dort(200); } return document.querySelector('main').innerText; };"
  vivre+=" const note = async () => { for (let i = 0; i < 100 * $fois; i++) { if (document.querySelector('main').innerText.includes('Du pain')) return 'sa note'; await dort(200); } return 'pas de note'; };"
  vivre+=" const ecrire = async (ou, texte) => { await voir(ou); const e = document.querySelector(ou); e.value = texte; e.dispatchEvent(new Event('input', { bubbles: true })); await dort(300); };"
  vu=$(essai "$vivre const la = await titre('Se connecter'); location.hash = '#/creer'; await ecrire('#nom', 'Ana'); await ecrire('#email', 'ana' + Date.now() + '@exemple.fr'); await ecrire('#secret', 'une phrase bien longue'); document.querySelector('#valider').click(); const entre = await titre('Bonjour Ana'); if (entre !== true) return la + ' ' + entre; await ecrire('#texte', 'Du pain'); document.querySelector('#ajouter').click(); const n = await note(); await dort(3000); return la + ' ' + entre + ' ' + n")
  verifier "elle s'inscrit, et sa note est chez elle" 'true true sa note' "$vu"
  vu=$(essai "$vivre return await titre('Bonjour Ana') + ' ' + await note()")
  verifier "fermée puis rouverte, elle est toujours connectée" 'true sa note' "$vu"
  essai "$vivre await titre('Bonjour Ana'); document.querySelector('#sortir').click(); await titre('Se connecter'); await dort(3000); return 'sortie'" > /dev/null
  # Seul, un vrai s'écrit `1` sur iPhone : on le met dans une phrase.
  vu=$(essai "$vivre return 'dehors ' + await titre('Se connecter')")
  verifier "sortie, elle le reste" 'dehors true' "$vu"
fi
if [ $echecs -gt 0 ]; then echo "$echecs échec(s)"; exit 1; fi
echo "iOS : tout marche"
