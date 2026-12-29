# Les extensions

Une extension est un paquet RYTHME avec un fichier `extension.ryflow`. Elle dit qui elle est, ce qu'elle ajoute et ce qu'elle demande.

```toml
format = 1
id = "tableur"                 # son nom dans un projet : use tableur
name = "Tableur"
version = "1.0.0"
ryflow = "0.1"                 # la version de RYFLOW dont elle a besoin
description = "Lit un fichier CSV."
kinds = ["import"]
permissions = []               # camera, microphone, location, notifications, photos
servers = []                   # les serveurs à qui son code parle

[dependencies]                 # les paquets dont elle a besoin
outils = "1.0.0"

[points.imports]
csv = "main"                   # src/main.ry lit les fichiers .csv
```

## Ce qu'une extension ajoute

| `kinds` | `[points]` | Contrat |
| --- | --- | --- |
| `components`, `materials`, `platform` | rien | des fonctions et des valeurs : `use cartes`, puis `cartes.profil("Léa" "Peintre")` |
| `theme` | `theme = "theme.toml"` | ce que contient `[theme]` ; le projet écrit `from = "aurore"`, et ce qu'il écrit lui-même passe avant |
| `template` | `template = "modele"` | les fichiers d'un projet neuf : `ryflow new Boutique --template vitrine` |
| `import` | `[points.imports]` | `fn importer(nom texte)` rend `[["prix.json" "..."]]`, écrits dans `assets/` par `ryflow import prix.csv` |
| `build` | `build = "main"` | `fn fichiers(quoi)` rend les fichiers à ajouter à la version publiée |
| `tool`, `debug` | `[points.tools]` | `fn outil(quoi)` rend un texte : `ryflow run audit/ecran`. `quoi` a `application` et `ecran` ; un outil `debug` reçoit aussi `journal`, celui de `ryflow dev` |

## Ce qu'elle a le droit de faire

- Chaque permission et chaque serveur doivent être déclarés par l'extension **et** par le projet. Sinon `ryflow check` et `ryflow build` s'arrêtent, et disent quoi accepter ou quoi retirer.
- Son code est relu : s'il se sert de l'appareil sans le déclarer, il est refusé.
- `importer`, `fichiers` et `outil` s'exécutent à part, avec `rythme run --sandbox` : ni fichiers, ni réseau, ni variables d'environnement. Ils reçoivent un texte et rendent un texte.
- Les fichiers qu'elle ajoute sont du texte (`txt`, `json`, `xml`, `csv`, `md`). Rien qui s'exécute, et rien sous `_ryflow/`.
- Ses fonctions, elles, tournent dans la page, avec les droits de la page. Une extension de code natif n'existe pas.

## Le catalogue

- `ryflow search [MOT]` le lit, `ryflow add NOM` ajoute une extension dans `extensions/NOM`, `ryflow remove NOM` la retire, `ryflow extensions` montre celles du projet.
- Le fichier reçu doit avoir l'empreinte écrite dans la liste ; sinon rien n'est ajouté.
- `RYFLOW_CATALOGUE` choisit un autre catalogue : une adresse https, ou un dossier.
- `ryflow new MaCarte --extension` crée une extension, `ryflow add ../MaCarte/` l'essaie, `ryflow catalogue DOSSIER VERS` fait un catalogue de toutes celles d'un dossier.
