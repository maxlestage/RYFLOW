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

## Signer

Aucune clé ne s'écrit dans le projet.

| Variable | Rôle |
| --- | --- |
| `RYFLOW_ANDROID_KEYSTORE`, `RYFLOW_ANDROID_PASSWORD`, `RYFLOW_ANDROID_ALIAS` | le fichier de clés, son mot de passe et le nom de la clé |
| `RYFLOW_APPLE_TEAM` | l'équipe d'un compte développeur d'Apple : elle donne le `.ipa` |
| `RYFLOW_APPLE_METHOD` | `app-store-connect` (d'office), `release-testing`, `debugging` ou `enterprise` |

Sans clé, l'APK publié et l'application iOS se construisent, mais ne s'installent pas sur un appareil.

## Ce que fait l'hôte

- Les liens `fr.exemple.carnet:/note/3` ouvrent l'écran `#/note/3`. Avec `site`, les liens https aussi, si votre serveur le confirme (`assetlinks.json` pour Android).
- Le geste Retour va à l'écran d'avant, puis quitte. Les barres du système, l'encoche et le clavier ne couvrent rien.
- La taille du texte, le mode sombre et la réduction des animations sont ceux de l'appareil.
- Les demandes à `/api/...` partent vers `site`, par l'hôte : il n'y a pas de règle CORS à ouvrir.
- Une notification prévue survit à la fermeture de l'application et au redémarrage du téléphone.

## Ce qui est essayé

À chaque changement, `exemples/appareil` est construite pour les deux plateformes, puis essayée dans un émulateur Android et un simulateur d'iPhone : permissions, position, son, copie, notification, rappel, lien, retour. L'émulateur de ces essais n'a pas de carte graphique : le verre y est opaque, et son dessin n'est donc pas essayé sur Android. Un simulateur ne remplace pas un vrai appareil, surtout pour le verre, la vibration, l'appareil photo et la fluidité.
