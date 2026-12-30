# iOS et Android

Une application neuve vise le Web, l'iPhone et Android.

La même application, dans un hôte natif : l'interface est rangée dans l'application, et l'hôte répond à ce qu'elle demande à l'appareil. L'hôte iOS est en Swift, l'hôte Android en Java, sans autre dépendance que le système.

```toml
[app]
id = "fr.exemple.carnet"
site = "https://exemple.fr/carnet/"   # où elle trouve son serveur, et l'adresse que l'on partage

[targets]
ios = true
android = true

[permissions]
location = true
```

```sh
ryflow doctor                                    # ce que cette machine sait construire
ryflow build --target android --profile debug    # un APK à essayer
ryflow build --target android                    # APK et AAB
ryflow build --target ios --profile debug        # pour le simulateur
ryflow build --target ios                        # pour les appareils
```

Le projet natif s'écrit partout, dans `build/android/` (Gradle) et `build/ios/` (Xcode). Il est refait à chaque fois : ne le changez pas à la main. Les livrables vont dans `build/livrables/`.

## Ce qu'il faut

| Cible | Outils |
| --- | --- |
| Android | Java 17, Gradle 9.6 ou plus, le SDK (`ANDROID_HOME`) ; Android 8 ou plus sur l'appareil |
| iOS | un Mac et Xcode 16 ou plus ; iOS 17 ou plus sur l'appareil |

## Sans ordinateur

GitHub construit l'application à votre place, depuis un téléphone :

1. dans le Studio ou l'atelier, **Partager** donne un lien : toute l'application est dedans ;
2. dans le dépôt, onglet **Actions → Fabriquer une application → Run workflow** : collez le lien, choisissez Android ou iOS ;
3. le résultat est en bas de la page du lancement, sous **Artifacts**.

Sans clé, Android donne un APK d'essai, qui s'installe directement. Sans compte développeur d'Apple, l'application iOS se construit mais ne s'installe sur aucun iPhone. Avec vos clés, rangées dans les secrets du dépôt, elles se publient : `RYFLOW_ANDROID_KEYSTORE_BASE64`, `RYFLOW_ANDROID_PASSWORD`, `RYFLOW_ANDROID_ALIAS`, `RYFLOW_APPLE_TEAM`, `RYFLOW_APPLE_KEY_BASE64`, `RYFLOW_APPLE_KEY_ID`, `RYFLOW_APPLE_KEY_ISSUER`.

`ryflow receive LIEN` fait la même chose sur un ordinateur : le lien devient un projet, avec les permissions que son code demande.

## L'icône et la tenue

`assets/icone.png` est l'icône. Android la découpe en rond, en goutte ou en carré, selon le téléphone : elle y est un peu réduite, sur la couleur de son coin. `orientation = "portrait"` (ou `"landscape"`), dans `[app]`, dit comment on tient le téléphone ; sans elle, l'écran tourne. Une tablette tourne toujours.

## Signer

Aucune clé ne s'écrit dans le projet.

| Variable | Rôle |
| --- | --- |
| `RYFLOW_ANDROID_KEYSTORE`, `RYFLOW_ANDROID_PASSWORD`, `RYFLOW_ANDROID_ALIAS` | le fichier de clés, son mot de passe et le nom de la clé |
| `RYFLOW_APPLE_TEAM` | l'équipe d'un compte développeur d'Apple : elle donne le `.ipa` |
| `RYFLOW_APPLE_KEY`, `RYFLOW_APPLE_KEY_ID`, `RYFLOW_APPLE_KEY_ISSUER` | une clé d'App Store Connect (son fichier, son numéro, son émetteur) : elle signe sans personne devant l'écran |
| `RYFLOW_APPLE_METHOD` | `app-store-connect` (d'office), `release-testing`, `debugging` ou `enterprise` |

Sans clé, l'APK publié et l'application iOS se construisent, mais ne s'installent pas sur un appareil.

## Mettre à jour sans repasser par un magasin

Une correction de l'interface peut aller droit sur les téléphones :

```sh
ryflow key ~/ma-cle                              # une fois ; elle montre la clé à écrire sous [updates]
RYFLOW_SIGNING_KEY=~/ma-cle ryflow update        # écrit build/miseajour/, à mettre à cette adresse
```

```toml
[updates]
address = "https://exemple.fr/maj/"              # un hébergement de fichiers suffit
key = "3059…"                                    # la clé publique : elle vérifie, et ne signe pas
```

- L'application la cherche à son ouverture, et la montre à la suivante. Ce qui n'a pas changé ne se retélécharge pas.
- Elle n'est prise que si elle est signée par vous, faite pour cette application, et plus récente : augmentez `app.version`.
- Si elle ne démarre pas, en vingt secondes ou en deux ouvertures, le téléphone revient à la précédente et ne la reprend plus. Pour revenir en arrière vous-même, publiez l'ancien code sous une version plus haute.
- Une nouvelle permission, une autre tenue ou une nouvelle version de RYFLOW change l'application native : celle-là passe par le magasin, et les téléphones qui ne l'ont pas encore ignorent la mise à jour.
- Gardez la clé : sans elle, il faut republier l'application pour en changer. Les magasins acceptent les corrections, pas une application devenue autre chose.

## Ce que fait l'hôte

- Les liens `fr.exemple.carnet:/note/3` ouvrent l'écran `#/note/3`. Avec `site`, les liens https aussi, si votre serveur le confirme (`assetlinks.json` pour Android).
- Le geste Retour va à l'écran d'avant, puis quitte. Les barres du système, l'encoche et le clavier ne couvrent rien.
- La taille du texte, le mode sombre et la réduction des animations sont ceux de l'appareil.
- Pour essayer avec un serveur de votre machine, `site = "http://localhost:4000/"` marche avec `--profile debug` seulement ; sur un téléphone Android branché, `adb reverse tcp:4000 tcp:4000` le relie.
- Les demandes à `/api/...` partent vers `site`, par l'hôte : il n'y a pas de règle CORS à ouvrir. Le cookie d'une connexion est gardé par le système ; l'interface ne le voit pas.
- Un fichier et une personne se choisissent dans les fenêtres du système : l'application ne reçoit que ce que l'on y touche, sans permission. Sur un Android où l'application Contacts n'a jamais servi, la première demande peut revenir `cancelled` ; la suivante marche.
- Une notification prévue survit à la fermeture de l'application et au redémarrage du téléphone.

## Ce qui est essayé

À chaque changement, `exemples/appareil` est construite pour les deux plateformes, puis essayée dans un émulateur Android et un simulateur d'iPhone : permissions, position, son, copie, notification, rappel, coffre, base de données, lien, retour, puis trois mises à jour à distance : la bonne, celle d'un autre et une qui ne démarre pas. L'émulateur de ces essais n'a pas de carte graphique : le verre y est opaque, et son dessin n'est donc pas essayé sur Android. `exemples/comptes` y est essayée aussi, avec son serveur : s'inscrire, noter, fermer, rouvrir, sortir. Ranger un fichier, le rouvrir et choisir une personne ne sont essayés que sur Android. La signature d'Apple et le visage ou l'empreinte ne le sont pas encore. Un simulateur ne remplace pas un vrai appareil, surtout pour le verre, la vibration, l'appareil photo et la fluidité.
