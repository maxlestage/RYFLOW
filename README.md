# RYFLOW

**Build Beyond Limits.**

L'atelier de création d'applications de l'écosystème RYTHME et FACILE : un framework d'interface, Liquid Glass, un éditeur visuel, et trois cibles, Web, iOS et Android.

RYFLOW est en conception : ses sept phases sont ouvertes, et [ce qui manque encore](docs/architecture.md#où-en-est-le-cahier-des-charges) est dit. Le site : **https://maxlestage.github.io/RYFLOW/** ([English](https://maxlestage.github.io/RYFLOW/en/), [Español](https://maxlestage.github.io/RYFLOW/es/)).

## La commande `ryflow`

Une interface s'écrit en RYTHME :

```rythme
use ryflow/ui

fn init() = {touches: 0}

fn act(etat action _) = match action
  "toucher" -> {touches: etat.touches + 1}
  _ -> etat
end

fn view(etat) = ui.glass_card({blur: 20 radius: 28} [
  ui.heading("Bonjour")
  ui.button("Touché {etat.touches} fois") |> ui.on_press("toucher")
])
```

Un exemple entier : [exemples/taches](exemples/taches), à essayer sur https://maxlestage.github.io/RYFLOW/exemple/. Avec son serveur : [exemples/messages](exemples/messages), et des comptes : [exemples/comptes](exemples/comptes). Pour écrire et essayer une application depuis un téléphone : [exemples/atelier](exemples/atelier), sur https://maxlestage.github.io/RYFLOW/atelier/.

```sh
cargo build --release       # donne target/release/ryflow
ryflow new MonApplication
cd MonApplication
ryflow dev                  # http://localhost:3000, refaite à chaque changement
ryflow check                # vérifie le projet et son interface
ryflow lint                 # donne des conseils
ryflow test                 # lance ses tests
ryflow build                # écrit build/web/
ryflow build --target android   # APK et AAB ; ios pour l'application iOS
ryflow studio               # l'éditeur visuel
ryflow add cartes           # une extension du catalogue
ryflow package              # tout ce qui se livre
```

Il faut `rythme` et `facile`. L'architecture, les composants et ce qui reste à faire : [docs/architecture.md](docs/architecture.md). Et aussi [les extensions](docs/extensions.md), [iOS et Android](docs/mobile.md), [le Studio](docs/studio.md), [les tests et la vitesse](docs/tests.md), [la sécurité](SECURITY.md).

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
cargo build --release
rythme site/exporter.ry     # les fichiers du site, dans dist/
```

## Licence

RYFLOW est sous licence privée : voir `LICENSE`. © 2026 Maxime Nathan Lestage, tous droits réservés. Les polices du site gardent la leur, SIL OFL : voir `site/public/fonts/LICENCES.txt`.
