# Tester

| Commande | Ce qu'elle vérifie |
| --- | --- |
| `ryflow check` | visite chaque écran, essaie chaque action et chaque réponse possible |
| `ryflow lint` | la même chose, et des conseils : contraste, boutons sans action, bibliothèques anciennes |
| `ryflow test` | vos tests, en RYTHME : `tests/`, et `server/tests/` pour le serveur |
| `ryflow test --ecrans` | chaque écran, comparé à celui gardé dans `tests/ecrans/` ; `--garder` prend les nouveaux |

`--ecrans` compare la page de chaque écran, et son image s'il y a un Chromium sur la machine (`RYFLOW_NAVIGATEUR` dit où il est) : au jour, la nuit et en grand. Les images dépendent des polices de la machine : gardez-les et comparez-les au même endroit.

## Ceux de RYFLOW

| Où | Quoi |
| --- | --- |
| `cargo test --workspace` | les crates, la commande, et le rendu Rust comparé au rendu RYTHME |
| `facile test site` | le site |
| `essais/navigateurs.mjs` | chaque exemple dans Chromium, Firefox et WebKit, de 280 à 1280 pixels, avec les règles WCAG 2.2 AA (axe) |
| `essais/gestes.mjs` | les gestes au doigt : glisser une ligne, tirer pour actualiser, tirer une fenêtre |
| `essais/studio.mjs` | le Studio : chaque geste, vérifié dans le fichier du projet |
| `essais/vitesse.mjs` | la vitesse, face aux objectifs |
| `essais/android.mjs`, `essais/ios.sh` | l'application dans un émulateur et un simulateur |
| `cargo deny check` | les failles connues et les licences des dépendances |

## La vitesse

Au 95e centile, dans Chromium, sur une machine de GitHub ; un téléphone modeste est imité en ralentissant le processeur quatre fois.

| Mesure | Objectif | Ordinateur | Ralenti 4 fois |
| --- | --- | --- | --- |
| Première image | | 84 ms | 272 ms |
| Moteur prêt | 100 ms | 438 ms | 1205 ms |
| Mise à jour d'un composant | 8 ms | 3,0 ms | 8,2 ms |
| Réponse affichée | 50 ms | 10 ms | 21 ms |

Le moteur est celui de FACILE, un fichier WebAssembly de 7,4 Mo : l'essentiel de son temps est là. L'écran, lui, est déjà affiché, et ce que l'on touche en attendant n'est pas perdu.

Où passe ce temps, pour `exemples/taches`, sur une machine de développement :

| Étape | Temps |
| --- | --- |
| Recevoir et compiler le moteur | 25 ms |
| `facile_load` : le premier usage du moteur, que le navigateur finit alors de compiler | 60 ms |
| `facile_load` : lire le programme de l'application, 41 Ko | 45 ms |
| Dessiner l'écran | 10 ms |
| Le verre, sans carte graphique | 110 ms |

- Les machines d'essai n'ont pas de carte graphique : le processeur y dessine le verre, et retient le moteur. Ce que gagne un vrai téléphone n'est pas mesuré.
- Le reste se joue dans FACILE. Une application plus courte se lit plus vite : 15 Ko demandent 30 ms de moins.

Un changement se voit dans `ryflow dev` en 180 à 400 ms selon l'application, et une construction Web prend environ une demi-seconde.
