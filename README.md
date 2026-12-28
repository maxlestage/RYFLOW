# RYFLOW

**Build Beyond Limits.**

L'atelier de création d'applications de l'écosystème RYTHME et FACILE : un framework d'interface, Liquid Glass, un éditeur visuel, et trois cibles, Web, iOS et Android.

RYFLOW est en conception. Ce dépôt contient pour l'instant son site de présentation : **https://maxlestage.github.io/RYFLOW/** ([English](https://maxlestage.github.io/RYFLOW/en/), [Español](https://maxlestage.github.io/RYFLOW/es/)).

## Le site

Il est écrit uniquement en [RYTHME](https://github.com/maxlestage/Rythme), avec [FACILE](https://github.com/maxlestage/Facile) : les pages, les styles, les démonstrations et l'export.

| Fichier | Rôle |
| --- | --- |
| `site/textes/fr.ry`, `en.ry`, `es.ry` | les textes, un fichier par langue, avec les mêmes champs |
| `site/accueil.ry`, `technique.ry`, `infos.ry` | les pages |
| `site/cadre.ry` | l'en-tête, la barre du bas et le pied de page |
| `site/client/` | les démonstrations à toucher : le Studio et le verre |
| `site/style.ry`, `site/styles/` | les styles et les animations |
| `site/public/` | les polices et les images |
| `site/tests/` | les tests |
| `site/exporter.ry` | l'écriture du site en fichiers, pour GitHub Pages |

## Le modifier depuis un téléphone

1. Ouvrir le fichier sur GitHub, par exemple `site/textes/fr.ry`, et toucher le crayon.
2. Changer le texte, puis « Commit changes » sur `master`.
3. Le site est vérifié, testé et publié tout seul. L'onglet **Actions** montre où il en est.

Un champ ajouté dans une langue doit l'être dans les deux autres : les tests le vérifient. Si une vérification échoue, le site déjà en ligne reste en place.

## Le lancer sur un ordinateur

```sh
facile dev site             # http://localhost:3000
facile test site            # les tests
rythme site/exporter.ry     # les fichiers du site, dans dist/
```

## Licence

RYFLOW est sous licence privée : voir `LICENSE`. © 2026 Maxime Nathan Lestage, tous droits réservés. Les polices du site gardent la leur, SIL OFL : voir `site/public/fonts/LICENCES.txt`.
