#!/bin/bash
# L'exemple « appareil », dans le simulateur d'un iPhone : chaque capacité, par son hôte natif.
#   essais/ios.sh APPLICATION.app DOSSIER_DES_CAPTURES
set -euo pipefail
id=app.ryflow.appareil
telephone=$(xcrun simctl list devices available -j | python3 -c 'import json,sys
for r, l in sorted(json.load(sys.stdin)["devices"].items(), reverse=True):
    for d in l:
        if "iOS" in r and d["name"].startswith("iPhone"): print(d["udid"]); raise SystemExit')
xcrun simctl boot "$telephone" || true
echo "Démarrage du simulateur"
xcrun simctl bootstatus "$telephone" -b | tail -1
xcrun simctl install "$telephone" "$1"
echo "Application installée"
xcrun simctl location "$telephone" set 48.8566,2.3522

# Lance l'application, y exécute du JavaScript, et donne son résultat ; 45 secondes au plus.
sortie=$(mktemp)
essai() {
  xcrun simctl terminate "$telephone" $id > /dev/null 2>&1 || true
  : > "$sortie"
  xcrun simctl launch --stdout="$sortie" --stderr="$sortie" "$telephone" $id -ryflowEssai "$1" > /dev/null || true
  for _ in $(seq 1 45); do
    if grep -q "RYFLOW ESSAI" "$sortie"; then
      grep -a "RYFLOW ESSAI" "$sortie" | head -1
      return
    fi
    sleep 1
  done
  tail -5 "$sortie" >&2
}
echecs=0
verifier() { # nom, motif attendu, vu
  if [[ "$3" =~ $2 ]]; then echo "✓ $1"; else echo "✗ $1 : attendu $2, vu ${3:-rien}"; echecs=$((echecs + 1)); fi
}
debut='const dort = (n) => new Promise((f) => setTimeout(f, n)); const voir = async (s) => { for (let i = 0; i < 100; i++) { const e = document.querySelector(s); if (e) return e.innerText; await dort(200); } return "rien pour " + s; }; await voir("[data-live]"); await dort(1500);'

vu=$(essai "$debut return [isSecureContext, innerWidth === document.documentElement.scrollWidth, ...[...document.querySelectorAll('.r-badge')].map((e) => e.innerText)].join('|')")
echo "$vu"
verifier "l'application vit, sans déborder" 'true.*(Prêt|À demander)' "$vu"
xcrun simctl io "$telephone" screenshot "$2/ios-1.png"

for droit in location microphone; do xcrun simctl privacy "$telephone" grant $droit $id; done
vu=$(essai "$debut document.querySelector('#situer').click(); return await voir('#dit_locate')")
verifier "se situer" '48[.]86, 2[.]35' "$vu"
vu=$(essai "$debut document.querySelector('#copier').click(); return await voir('#dit_copy')")
verifier "copier" 'Copié' "$vu"
verifier "le texte est dans le presse-papiers" 'écrite en RYTHME' "$(xcrun simctl pbpaste "$telephone")"
vu=$(essai "$debut document.querySelector('#enregistrer').click(); return await voir('#dit_record') + ' ' + (document.querySelector('audio')?.src ?? '').slice(0, 30)")
verifier "enregistrer" 'Écoutez|ne sait pas' "$vu"
echo "$vu"
vu=$(essai "$debut location.hash = '#/rappel'; await dort(800); const la = document.querySelector('main').innerText.includes('Vous venez de la notification.'); history.back(); await dort(800); return la + ' ' + document.querySelector('main').innerText.includes('Vibrer')")
verifier "un écran, puis le retour" 'true true' "$vu"

# Un lien ouvre son écran.
xcrun simctl openurl "$telephone" "$id:/rappel" || true
sleep 3
xcrun simctl io "$telephone" screenshot "$2/ios-2.png"
if [ $echecs -gt 0 ]; then echo "$echecs échec(s)"; exit 1; fi
echo "iOS : tout marche"
