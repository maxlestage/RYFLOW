#!/bin/bash
# L'exemple « comptes » et son serveur, sur cette machine, pour l'essayer dans une vraie application.
#   essais/comptes.sh ecrire DOSSIER      écrit DOSSIER/comptes, à construire en `debug`, et son serveur
#   essais/comptes.sh servir DOSSIER      sert ses comptes sur http://localhost:8098/
set -euo pipefail
ici=$(cd "$(dirname "$0")/.." && pwd)
case "$1" in
  ecrire)
    mkdir -p "$2"
    cp -r "$ici/exemples/comptes" "$2/comptes"
    rm -rf "$2/comptes/build"
    perl -pi -e 's|^id = .*|$&\nsite = "http://localhost:8098/"|' "$2/comptes/project.ryflow"
    (cd "$2/comptes" && "$ici/target/release/ryflow" build)
    ;;
  servir)
    # En développement : un cookie de production ne passe qu'en https.
    PORT=8098 FACILE_ENV=development APP_KEY="une cle pour cet essai seulement, bien longue" exec facile serve "$2/comptes/build/server"
    ;;
esac
