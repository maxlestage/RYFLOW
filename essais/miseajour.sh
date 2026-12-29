#!/bin/bash
# Trois mises à jour à distance de l'exemple « appareil », pour l'essayer comme le ferait un téléphone :
#   bonne/   0.2.0, signée par l'auteur
#   fausse/  0.3.0, signée par quelqu'un d'autre
#   cassee/  0.4.0, signée par l'auteur, mais qui ne démarre pas
#
#   essais/miseajour.sh DOSSIER      écrit DOSSIER/appareil, à construire en `debug`, et les trois versions
set -euo pipefail
mkdir -p "$1"
ici=$(cd "$(dirname "$0")/.." && pwd) ou=$(cd "$1" && pwd)
ryflow="$ici/target/release/ryflow"
cp -r "$ici/exemples/appareil" "$ou/appareil"
rm -rf "$ou/appareil/build"
cle() { "$ryflow" key "$ou/$1" | sed -n 's/^clé des mises à jour.* : //p'; }
auteur=$(cle auteur) autre=$(cle autre)
declarer() { printf '\n[updates]\naddress = "http://localhost:8099/"\nkey = "%s"\n' "$2" >> "$1/project.ryflow"; }

publier() { # nom, version, clé publique, clé privée
  cp -r "$ici/exemples/appareil" "$ou/$1-source"
  rm -rf "$ou/$1-source/build"
  declarer "$ou/$1-source" "$3"
  perl -pi -e "s/^version = .*/version = \"$2\"/" "$ou/$1-source/project.ryflow"
  (cd "$ou/$1-source" && RYFLOW_SIGNING_KEY="$ou/$4" "$ryflow" update)
  mv "$ou/$1-source/build/miseajour" "$ou/$1"
}
publier bonne 0.2.0 "$auteur" auteur
publier fausse 0.3.0 "$autre" autre
publier cassee 0.4.0 "$auteur" auteur
declarer "$ou/appareil" "$auteur"

# `ryflow update` ne laisse pas partir une version qui ne démarre pas : on l'abîme, puis on la signe à sa place.
python3 - "$ou" <<'P'
import hashlib, json, os, subprocess, sys
ou = sys.argv[1]
liste = os.path.join(ou, "cassee", "miseajour.txt")
contenu = json.loads(open(liste, "rb").read().split(b"\n", 1)[1])
for f in contenu["files"]:
    if f["path"] == "_ryflow/app.ry":
        vide = b"ceci n'est pas un programme (\n"
        f["sha256"], f["size"] = hashlib.sha256(vide).hexdigest(), len(vide)
        open(os.path.join(ou, "cassee", "f", f["sha256"]), "wb").write(vide)
texte = json.dumps(contenu).encode()
graine = bytes.fromhex(open(os.path.join(ou, "auteur")).read().strip())
secret = hashlib.sha256(b"ryflow mises a jour\0" + graine).digest()
der = bytes.fromhex("30310201010420") + secret + bytes.fromhex("a00a06082a8648ce3d030107")
open(os.path.join(ou, "cle.der"), "wb").write(der)
signature = subprocess.run(["openssl", "dgst", "-sha256", "-sign", os.path.join(ou, "cle.der"), "-keyform", "DER"], input=texte, capture_output=True, check=True).stdout
open(liste, "wb").write(signature.hex().encode() + b"\n" + texte)
P
echo "✓ $ou"
