#!/bin/bash
# L'exemple « appareil », dans le simulateur d'un iPhone : chaque capacité, par son hôte natif.
#   essais/ios.sh APPLICATION.app DOSSIER_DES_CAPTURES
set -euo pipefail
# Rien n'attend sans fin : une commande du simulateur a 60 secondes, son démarrage 6 minutes.
borne() { perl -e 'alarm shift; exec @ARGV or die' "$@"; }
simulateur() { borne 60 xcrun simctl "$@"; }
id=app.ryflow.appareil
telephone=$(simulateur list devices available -j | python3 -c 'import json,sys
for r, l in sorted(json.load(sys.stdin)["devices"].items(), reverse=True):
    for d in l:
        if "iOS" in r and d["name"].startswith("iPhone"): print(d["udid"]); raise SystemExit')
simulateur boot "$telephone" || true
echo "Démarrage du simulateur"
borne 360 xcrun simctl bootstatus "$telephone" -b | tail -1
simulateur install "$telephone" "$1"
echo "Application installée"
simulateur location "$telephone" set 48.8566,2.3522

# Lance l'application, y exécute du JavaScript, et donne son résultat ; 60 secondes au plus.
sortie=$(mktemp)
essai() {
  simulateur terminate "$telephone" $id > /dev/null 2>&1 || true
  : > "$sortie"
  perl -e 'alarm shift; exec @ARGV or die' 60 xcrun simctl launch --console-pty "$telephone" $id -ryflowEssai "$1" > "$sortie" 2>&1 < /dev/null &
  local lance=$!
  for _ in $(seq 1 58); do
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
debut='const dort = (n) => new Promise((f) => setTimeout(f, n)); const voir = async (s) => { for (let i = 0; i < 100; i++) { const e = document.querySelector(s); if (e) return e.innerText; await dort(200); } return "rien pour " + s; }; await voir("[data-live]"); await dort(1500);'

vu=$(essai "$debut return [isSecureContext, innerWidth === document.documentElement.scrollWidth, ...[...document.querySelectorAll('.r-badge')].map((e) => e.innerText)].join('|')")
echo "$vu"
verifier "l'application vit, sans déborder" 'true.*(Prêt|À demander)' "$vu"
simulateur io "$telephone" screenshot "$2/ios-1.png" || echo "pas de capture"

for droit in location microphone; do simulateur privacy "$telephone" grant $droit $id; done
vu=$(essai "$debut document.querySelector('#situer').click(); return await voir('#dit_locate')")
verifier "se situer" '48[.]86, 2[.]35' "$vu"
vu=$(essai "$debut document.querySelector('#copier').click(); return await voir('#dit_copy')")
verifier "copier" 'Copié' "$vu"
verifier "le texte est dans le presse-papiers" 'écrite en RYTHME' "$(simulateur pbpaste "$telephone" || true)"
vu=$(essai "$debut document.querySelector('#enregistrer').click(); return await voir('#dit_record') + ' ' + (document.querySelector('audio')?.src ?? '').slice(0, 30)")
verifier "enregistrer" 'Écoutez|ne sait pas' "$vu"
echo "$vu"
vu=$(essai "$debut document.querySelector('#ranger').click(); return await voir('#dit_vault')")
verifier "un secret va au trousseau et en revient" 'paillasson' "$vu"
vu=$(essai "$debut document.querySelector('#garder').click(); return await voir('#dit_base') + ' ' + document.querySelector('#info').innerText")
verifier "la base garde cent notes" '100 .*iOS' "$vu"
vu=$(essai "$debut document.querySelector('#deverrouiller').click(); return await voir('#dit_unlock')")
verifier "sans code, rien ne se déverrouille" 'ne sait pas' "$vu"
vu=$(essai "$debut location.hash = '#/rappel'; await dort(800); const la = document.querySelector('main').innerText.includes('Vous venez de la notification.'); history.back(); await dort(800); return la + ' ' + document.querySelector('main').innerText.includes('Vibrer')")
verifier "un écran, puis le retour" 'true true' "$vu"

# Un lien ouvre son écran.
simulateur openurl "$telephone" "$id:/rappel" || true
sleep 3
simulateur io "$telephone" screenshot "$2/ios-2.png" || echo "pas de capture"
if [ $echecs -gt 0 ]; then echo "$echecs échec(s)"; exit 1; fi
echo "iOS : tout marche"
