# Sécurité

## Signaler un problème

Ouvrez un avis privé dans l'onglet **Security** du dépôt (« Report a vulnerability »). Ne décrivez pas une faille dans une *issue* publique. Dites ce que vous avez fait, ce que vous avez vu, et la version (`ryflow --version`).

## Ce que RYFLOW garantit

| Sujet | Règle |
| --- | --- |
| Le code d'un projet | s'exécute avec `rythme run --sandbox` pendant les contrôles : ni fichiers, ni réseau, ni variables d'environnement, et 30 secondes au plus |
| La page publiée | porte une règle (CSP) : ses scripts viennent d'elle, et elle ne parle qu'aux serveurs de `[network]` |
| Les textes | ne deviennent jamais du HTML ; une adresse est vérifiée deux fois, à la construction et sur l'appareil |
| Les permissions | se déclarent dans `project.ryflow` ; la plateforme demande toujours à la personne |
| Les secrets | la construction s'arrête si une clé connue, ou une valeur de `.env`, allait être publiée |
| Les photos | perdent leur lieu, leur date et leur appareil avant d'être publiées |
| Les extensions | n'ont que ce que le projet accepte aussi ; leurs outils s'exécutent à part, et ce qu'ils écrivent ne s'exécute pas |
| Le catalogue | se lit en https, et l'empreinte de chaque extension est vérifiée avant de l'ajouter |
| Les livrables | sont identiques à chaque construction, avec leur nomenclature (CycloneDX) et leurs empreintes ; `ryflow key` et `RYFLOW_SIGNING_KEY` les signent (Ed25519) |
| Les applications iOS et Android | n'ouvrent que leurs propres fichiers ; un lien s'ouvre dans le navigateur ; aucun trafic en clair |
| Les mises à jour à distance | ne sont prises que signées par votre clé (ECDSA P-256), pour la même application et plus récentes ; chaque fichier est vérifié, et une version qui ne démarre pas rend sa place |
| Le coffre d'un téléphone | chiffre les secrets avec une clé que le système garde (trousseau d'iOS, Keystore d'Android) ; un mot de passe de compte n'y va jamais, ni dans l'état |
| Les opérations sensibles | extensions, imports, constructions, livrables, clés et Studio sont notés dans `.ryflow/journal.log` : la date, la commande et son issue, jamais un secret. Il reste sur votre machine |
| Le Studio | n'écoute que cette machine, demande un mot que seule sa page connaît, et n'ouvre aucun fichier hors du projet |

## Ce qu'il ne garantit pas

- Le code du serveur (`server/api.ry`) a tous les droits de la machine qui le lance.
- Un paquet ou une extension a, dans la page, les mêmes droits que votre code : ses permissions sont limitées, pas ce qu'il lit de l'état. Choisissez-les bien.
- Les secrets d'un serveur se donnent par l'environnement, jamais dans `src/`.

## Les dépendances

`unsafe` est interdit dans toutes les crates. Une exception, justifiée sur place : les trois fonctions que `ryflow-studio-web` donne au navigateur sous leur nom (`no_mangle`) ; elles ne touchent à aucun pointeur. `cargo deny` vérifie à chaque changement que les dépendances Rust n'ont pas de faille connue et que leurs licences conviennent.
