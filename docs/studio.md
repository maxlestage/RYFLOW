# Le Studio, et les outils de `ryflow dev`

## `ryflow studio`

Il ouvre `http://localhost:4200`, sur cette machine seule. L'aperçu est l'application elle-même.

- **Ajouter** : glissez un composant dans l'aperçu, ou touchez-le. **Écran** montre leur arbre, **Fichiers** ceux du projet.
- **Réglages** : ceux du composant choisi, tirés du catalogue de l'UI IR ; ses interactions, sa place, ses mouvements.
- **Code** : le fichier, enregistré tout seul. **Thème** : `[theme]` de `project.ryflow`. **Construire** : vérifier, tester, construire.
- Annuler, rétablir (Ctrl Z, Ctrl Maj Z), monter et descendre (Alt et les flèches), retirer (Suppr).
- Sur un téléphone, appuyez un instant sur un composant pour le déplacer.

### Le code reste le vôtre

Le Studio n'a pas de fichier à lui. Un geste change quelques caractères de votre code RYTHME, là où le composant est écrit (`ryflow-editor`). Une condition, une boucle ou une fonction restent telles quelles : ce qu'elles donnent se règle, mais ne se déplace pas. Une valeur calculée se montre comme du code.

## Le Studio du site

https://maxlestage.github.io/RYFLOW/studio/ est le même Studio, sans rien installer : l'éditeur est compilé en WebAssembly (`ryflow-studio-web`), et l'aperçu est une application RYFLOW (`exemples/apercu`) qui exécute le programme. Il travaille sur les applications de l'atelier, gardées sur l'appareil. **Partager, puis Installer** pose l'application sur l'écran d'accueil du téléphone : son code et son thème voyagent dans l'adresse, après le `#`, que le navigateur n'envoie à aucun serveur ; ce que rend son `keep` reste sur l'appareil. Une application y tient en un fichier ; pour plusieurs fichiers, des images, un serveur ou une construction, il faut `ryflow studio`.

## Les outils de `ryflow dev`

Le bouton **Outils**, en bas de la page, ou Ctrl Maj O :

- **Journal** : chaque action, sa durée, et « Y revenir » pour remettre l'état d'après elle.
- **État** : en JSON, que l'on peut changer et essayer.
- **Écran** : les éléments et leur taille ; « Voir » les montre.
- **Vitesse** : la durée des images et des actions, et ce que coûte le verre sur cet appareil.
- **Erreurs** : celles de la page, et ce que ses règles ont refusé.

Rien de tout cela n'existe dans la version publiée.
