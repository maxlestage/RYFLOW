# L'architecture de RYFLOW

RYFLOW n'ajoute pas de langage : une interface s'écrit en RYTHME, FACILE sert les applications, et le cœur est en Rust.

```
src/app.ry ──rythme──▶ JSON ──▶ UI IR vérifiée ──▶ rendu Web ──▶ build/web/
    ▲                              │
    └────────── code RYTHME ◀──────┘   (pour l'éditeur visuel)
```

## Les crates

| Crate | Rôle | Ne connaît pas |
| --- | --- | --- |
| `ryflow-core` | erreurs, identifiants, versions, `project.ryflow`, appel des outils | les interfaces |
| `ryflow-ui-ir` | l'arbre d'une interface, le catalogue des composants, la vérification, l'écriture en RYTHME | RYTHME comme programme, les plateformes |
| `ryflow-rythme` | exécute `src/app.ry` et en reçoit l'UI IR ; contient `ryflow/ui.ry` | le rendu |
| `ryflow-render-web` | l'UI IR en HTML sémantique et en CSS | le projet, le disque |
| `ryflow-editor` | lit et change le code d'une interface, un composant à la fois | le disque, les plateformes |
| `ryflow-assets` | allège les images et les scripts, et ôte leurs notes aux photos | les interfaces |
| `ryflow-mobile` | écrit les projets Gradle et Xcode, avec leurs hôtes natifs | les outils de Google et d'Apple |
| `ryflow-package` | archives, nomenclature, empreintes, signature, recherche de secrets | les interfaces |
| `ryflow-extensions` | ce qu'une extension ajoute et a le droit de faire ; le catalogue | le rendu |
| `ryflow-studio-web` | l'éditeur du Studio, en WebAssembly, pour le site | le disque |
| `ryflow-cli` | la commande `ryflow`, les outils de `dev` et le Studio | |

Une crate n'est séparée que lorsque son rôle est stable. Les autres rôles du cahier des charges vivent dans celles-ci.

À lire aussi : [les extensions](extensions.md), [iOS et Android](mobile.md), [le Studio](studio.md), [les tests et la vitesse](tests.md), [la sécurité](../SECURITY.md).

## Le contrat avec RYTHME

- `src/app.ry` définit l'application en trois fonctions, sans rien changer sur place :

| Fonction | Rend |
| --- | --- |
| `init()` | le premier état |
| `act(etat action valeur)` | l'état qui suit une action |
| `view(etat)` | l'écran de cet état |
| `keep(etat)`, au choix | les champs de l'état que l'appareil garde |

- Sans `init` ni `act`, `view()` donne un écran qui ne réagit pas, et sa page n'a aucun script.
- `valeur` est ce que l'événement donne : `()` pour un bouton, le texte d'un champ, `true` ou `false` pour un interrupteur. `ui.on_press("supprimer" 3)` donne `3` ; `ui.on_change("cocher" 3)` donne `[3 true]`.
- Chaque fonction de `ryflow/ui` rend un simple enregistrement : `{kind props events children id}`.
- RYFLOW exécute le code avec `rythme run --sandbox` : sans fichiers, réseau, variables d'environnement ni autres programmes, et 30 secondes au plus.
- Le code réécrit depuis l'UI IR redonne exactement la même UI IR : un test le vérifie. L'éditeur visuel, lui, change le code sur place.

- Ce que `keep` rend est écrit dans le navigateur (`localStorage`, sous l'identifiant de l'application) dès qu'il change, et revient dans l'état à l'ouverture. Un champ que `init` n'a plus, ou d'une autre sorte, est laissé. `ryflow check` vérifie que tout pourra revenir.
- `ryflow check` visite l'application : il suit les liens d'écran en écran (200 au plus), lance une fois chaque action de chacun et vérifie ce qui suit.

## Le thème

```toml
[theme]
radius = 14
font = "rounded"
text = 110
spacing = 120
material = "frosted"
shadow = "none"

[theme.light]
accent = "#a83c12"

[theme.dark]
accent = "#ffab85"
```

- `radius` (0 à 32) : l'arrondi. `font` : `system`, `rounded`, `serif` ou `mono`, des polices de l'appareil.
- `text` (80 à 130) : la taille des textes, en pour cent ; elle s'ajoute à celle que la personne a réglée sur son appareil. `spacing` (50 à 200) : les espaces entre les composants et dans les cartes.
- `material` et `shadow` : la matière et l'ombre des `glass_card` qui n'en disent pas. Ce qu'une carte écrit passe avant.
- Les couleurs : `background`, `text`, `muted`, `surface`, `accent`, `on_accent`. Celles que vous n'écrivez pas restent celles de RYFLOW. Sans `on_accent`, le texte des boutons est blanc ou noir, le plus lisible.
- `backdrop = "color"` met derrière l'application trois grandes formes de couleur, tirées de `accent` : le verre a alors quelque chose à montrer. RYFLOW choisit leur force pour que le texte et les liens restent lisibles dessus. Sans cette ligne, ou `"plain"`, le fond est uni ; il l'est aussi quand l'appareil demande moins de transparence ou plus de contraste.
- `ryflow lint` calcule les contrastes et signale ce qui se lirait mal (WCAG 2, niveau AA).
- Un champ `theme` dans l'état (`"system"`, `"light"`, `"dark"` ou `"contrast"`) laisse la personne choisir ; rendu par `keep`, son choix reste.
- `"contrast"` donne le contraste le plus fort : noir sur blanc, ou blanc sur noir si l'appareil est en sombre, des contours francs et un verre opaque. `accent` y reste s'il se lit très bien (WCAG 2, niveau AAA) ; sinon il est assombri ou éclairci.
- `[theme.accents]` propose jusqu'à 12 couleurs, comme `prune = "#7a1fa2"`. Un champ `accent` dans l'état en choisit une par son nom, ou `""` pour celle du projet : boutons, liens et formes du fond changent aussitôt. RYFLOW écrit chacune d'avance, assombrie ou éclaircie s'il le faut, pour qu'elle se lise en clair, en sombre et en contraste.
- Le verre n'est jamais obligatoire. `glass = false` dans `[theme]` donne une application classique : cartes et barres opaques, sans flou, reflet ni courbure, sans rien changer au code. Un champ `glass` dans l'état (`true` ou `false`) laisse la personne en décider, et passe avant le projet.
- Quand l'appareil demande plus de contraste, les contours prennent la couleur du texte.

## Publier

`ryflow build` prépare l'application pour ses visiteurs. `--profile`, ou `profile` sous `[build]`, change ce qu'il fait ; `ryflow dev` travaille toujours en `development`.

| Profil | Sur le Web |
| --- | --- |
| `development` | le code tel quel, rien de gardé sur l'appareil |
| `debug` | la même chose ; chaque message et l'état qui suit s'écrivent dans la console |
| `release` | le profil de départ : le code sans ses commentaires, le moteur demandé tout de suite, l'application gardée sur l'appareil et installable |
| `release-optimized` | comme `release` ; il servira aux applications iOS et Android |
| `release-small` | sans les commentaires, et rien de gardé : l'appareil ne donne aucune place, mais il faut du réseau |
| `release-performance` | comme `release`, et la page s'ouvre toujours depuis l'appareil, sans attendre le réseau ; une nouvelle version se voit à l'ouverture suivante |

- Le programme envoyé ne contient que les fonctions de RYFLOW et les composants dont l'application se sert : plus il est court, plus vite elle répond. Si un écran peut venir d'ailleurs (`net.load`, `net.submit`, `code.execute`, un enregistrement écrit à la main), tous les composants restent.
- L'écran s'affiche avant que le moteur soit prêt. Ce que l'on touche ou écrit en attendant est retenu, puis rejoué ; si l'appareil avait gardé un autre état, seul le texte écrit est repris.
- Gardée, l'application s'ouvre hors connexion. Les adresses `/api/...` passent toujours par le réseau.
- Une version se garde entière ou pas du tout, et le moteur ne se retélécharge que s'il a changé.
- Les fichiers de `assets/` de plus de 2 Mo restent sur le serveur ; une vidéo ou un son plus petit se lit hors connexion.
- `assets/icone.png`, carrée, 512 pixels de préférence, est l'icône de l'application installée.
- Repasser à un profil qui ne garde rien efface ce que les appareils avaient gardé.

## Paquets

```toml
[dependencies]
outils = { git = "https://exemple.fr/outils", tag = "v1.0.0" }
formes = { path = "../formes" }
```

- `ryflow install` les télécharge par RYTHME et écrit `rythme.lock`, à garder avec le projet : tout le monde a le même code. `rythme.toml` est écrit par RYFLOW. La même commande met `src/ryflow/` à jour après un changement de version : n'écrivez rien dans ces fichiers.
- `use outils` donne le fichier principal du paquet, `use outils/texte` un de ses fichiers, dans `src/`, les tests et `server/`. Un paquet dont un autre a besoin s'ajoute lui aussi à `[dependencies]`.
- Rien ne s'exécute à l'installation. Ensuite, un paquet a les mêmes droits que votre code : dans le navigateur, ceux de la page ; sur le serveur, tous. Choisissez-les bien.

## Ce que la page a le droit de faire

Chaque page porte une règle (CSP) : ses scripts, ses données et ses polices viennent d'elle-même, et les serveurs de `[network]` sont les seuls autres à qui elle peut parler. Les images peuvent venir de partout en https. Avec `build/server/`, `[permissions]` décide aussi : appareil photo, microphone et position sont fermés s'ils ne sont pas déclarés. Un hébergement de fichiers seuls ne peut pas envoyer cette seconde règle.

## Parler à un serveur

Une demande est une valeur, que `init` ou `act` rend avec l'état. La réponse revient à `act` :

```rythme
use ryflow/net

fn act(etat action valeur) = match action
  "charger" -> net.with({..etat attend: true} [net.load("/api/taches" "recues")])
  "recues" -> match valeur
    Ok(taches) -> {..etat attend: false taches: taches}
    Err(raison) -> {..etat attend: false raison: raison}
  end
end
```

- `net.load(adresse action)` lit, `net.submit("post" adresse contenu action)` envoie du JSON. Une valeur en dernier revient avec la réponse : `[valeur Ok(...)]`.
- L'adresse est celle du serveur de l'application (`/api/...`), un fichier du projet (`assets/...`) ou un autre serveur en https, écrit dans `[network]` de `project.ryflow`. Les autres sont refusés, au contrôle et dans l'application.
- `raison` est le message du serveur, ou `"network"` (il ne répond pas), `"timeout"` (après 20 secondes) ou `"forbidden"` (serveur non déclaré).
- Une réponse n'arrive qu'une fois, et `act` reçoit l'état du moment : l'application reste utilisable en attendant.
- `ryflow check` essaie chaque réponse avec un serveur qui ne répond pas, et avec le contenu du fichier pour `assets/...`. Il n'appelle jamais un vrai serveur.
- Dans les tests, `net.state(...)` donne l'état et `net.asked(...)` les demandes.

Le serveur de l'application s'écrit avec FACILE, dans `server/api.ry` :

```rythme
fn routes(serveur) = serveur |> on_get("/api/taches" fn(req) = json(["Lire"]))
```

`ryflow dev` lance l'application et son serveur ensemble. `ryflow build` écrit les deux dans `build/server/`, que `facile serve` lance ; `ryflow test` lance aussi `server/tests/`. Les écritures envoyées par un autre site sont refusées. Un hébergement de fichiers seuls, comme GitHub Pages, ne lance pas de serveur. Exemple entier : `exemples/messages`.

`ryflow new NOM --template comptes` part d'une application avec des comptes : s'inscrire, se connecter, sortir, et des notes que chacun est seul à voir. Le mot de passe ne reste jamais dans l'application ; la connexion est un cookie signé, tenu par FACILE. Pour de vrai, donnez au serveur `DATABASE_URL`, `APP_KEY` et une adresse en https : en http, Safari refuse le cookie de connexion. Exemple entier : `exemples/comptes`.

## Revenir plus tard

```rythme
use ryflow/time

"partir" -> net.with(etat [time.later(1 "tic")])
"tic" -> net.with({..etat heure: valeur} [time.later(1 "tic")])
```

`act` reçoit l'heure qu'il est, en secondes, ou `[valeur heure]` si une valeur est donnée. Un téléphone ralentit les applications qu'on ne regarde pas : le temps passé est la différence de deux heures, pas un nombre d'appels. Rien ne s'arrête tout seul : `act` décide de redemander ou non.

## Partager et copier

```rythme
use ryflow/device

"partager" -> net.with(etat [device.share({title: "Ma tâche" url: "#/tache/3"} "partage")])
"partage" -> match valeur
  Ok(_) -> etat
  Err(raison) -> {..etat raison: raison}
end
```

- `device.share` ouvre le menu Partager de l'appareil, avec un `text`, une adresse `url`, ou les deux. `device.copy(texte "copie")` copie.
- `raison` est `"cancelled"` quand la personne referme le menu, `"unavailable"` quand l'appareil ne sait pas faire : tous les ordinateurs n'ont pas ce menu, prévoyez la copie.
- Un navigateur n'accepte qu'à la suite d'un geste, et en https. Demandez-le depuis un bouton.

## Le reste de l'appareil

```rythme
"situer" -> net.with(etat [device.locate("ici")])
"ici" -> match valeur
  Ok(ou) -> {..etat latitude: ou.latitude longitude: ou.longitude}
  Err(raison) -> {..etat raison: raison}
end
```

| Demande | `Ok(...)` | Permission |
| --- | --- | --- |
| `device.locate(action)` | `{latitude longitude accuracy}` | `location` |
| `device.notify({title text to after id} action)` | `true` ; `after` secondes plus tard, trente jours au plus | `notifications` |
| `device.record(secondes action)` | un son, pour `ui.audio` et `keep` | `microphone` |
| `device.can(action)` | ce que l'appareil sait faire : `"yes"`, `"ask"` ou `"no"` pour `share copy photo haptic locate notify record online` | |
| `device.resumed(action)` | `true`, quand la personne revient à l'application | |
| `device.haptic("success")`, `device.forget("id")` | rien ne revient | |
| `device.open("tel:…")` | `true` : un site, un appel, un message ou un courriel, hors de l'application | |
| `device.unlock("Voir vos notes" action)` | `true` : le visage, le doigt ou le code de la personne ; jamais dans un navigateur | `biometrics` |
| `device.hide("jeton" texte)`, `device.reveal("jeton" action)`, `device.erase("jeton")` | le texte rangé dans le trousseau de l'appareil ; `"missing"` s'il n'y est pas | |
| `device.file([".csv"] action)` | `{name size text data}` : un fichier choisi par la personne | |
| `device.save("liste.csv" contenu)` | `true` : un fichier, rangé ou envoyé par la personne | |
| `device.contact(action)` | `{name phone email}` : une seule personne du carnet | |
| `device.paste(action)` | le texte copié ailleurs | |
| `device.awake(true)`, `device.badge(3)` | rien ne revient : l'écran reste allumé, un nombre sur l'icône | |
| `device.info(action)` | `{platform system model version language}` | |

La même fonction marche dans un navigateur, sur iOS et sur Android. `raison` est `"refused"` sans permission. Dans un navigateur, une notification différée n'attend que tant que la page est ouverte ; Safari n'a pas de vibration.

## Garder beaucoup : `ryflow/base`

`keep` garde quelques réglages, relus en entier à chaque ouverture. Une base garde des milliers de notes, de messages ou de photos, et n'en lit que ce qu'il faut.

```rythme
use ryflow/base

"ajouter" -> net.with(etat [base.store("notes" id {titre: "Pain" le: 3} "gardee")])
"chercher" -> net.with(etat [base.query("notes" {find: valeur by: "le" down: true limit: 50} "trouvees")])
"trouvees" -> match valeur
  Ok(notes) -> {..etat notes: notes}      # [{id value} …]
  Err(_) -> etat
end
```

`store_all` écrit plusieurs contenus, tous ou aucun ; `one`, `total`, `delete` et `empty` font le reste. Une table se crée en y écrivant. La recherche ne regarde ni les accents ni les majuscules. C'est IndexedDB, dans un navigateur comme dans l'application ; la base n'est pas chiffrée : un secret va dans `device.hide`.

## Prendre une photo

```rythme
"photo" -> net.with(etat [device.photo("prise")])
"prise" -> match valeur
  Ok(photo) -> {..etat photo: photo}
  Err(_) -> etat
end

ui.image(etat.photo "Ma photo")
```

Sur un téléphone, on prend une photo ou on en choisit une ; sur un ordinateur, on choisit un fichier. Aucune permission n'est demandée d'avance : la personne choisit elle-même. La photo est réduite à 1000 pixels au plus, en JPEG, et ne quitte pas l'appareil. Elle se donne à `ui.image`, `ui.avatar` et `ui.poster`, et `keep` la garde comme le reste. `raison` est `"cancelled"`, `"unavailable"` ou `"full"` : un navigateur ne garde qu'environ 5 Mo par site, soit quelques dizaines de photos.

## Plusieurs écrans

L'état porte l'adresse de l'écran, dans son champ `screen` :

```rythme
fn init() = {screen: [] taches: []}

fn view(etat) = match etat.screen
  [] -> _liste(etat)
  ["tache" id] -> _detail(etat id)
  _ -> _introuvable()
end
```

- Un lien y mène : `ui.link("Ouvrir" "/tache/3")` donne `["tache" "3"]`. Ce sont toujours des textes : comparez `"{x.id}"` à `id`.
- Une action aussi : `{..etat screen: []}` revient au premier écran.
- L'adresse de la page suit, après un `#` : elle se partage, se recharge, et les boutons Retour et Avancer marchent, sur n'importe quel hébergement.
- N'importe qui peut écrire n'importe quelle adresse : il faut un dernier cas `_ -> ...`, que `ryflow check` essaie.
- Un lien mène en haut de l'écran et donne le focus à son titre ; le bouton Retour rend la place d'avant.
- `screen` ne se garde pas avec `keep`.

`enter`, si l'application la définit, est appelée à chaque arrivée sur un écran, par un lien, une action, le bouton Retour ou l'adresse de la page. Elle rend l'état, et des demandes s'il le faut :

```rythme
fn enter(etat) = match etat.screen
  ["tache" id] -> net.with({..etat tache: ()} [net.load("/api/taches/{id}" "recue")])
  _ -> etat
end
```

## Exécuter du code écrit dans l'application

`ryflow/code` exécute un programme RYTHME que la personne a écrit, à part de l'application : il ne voit ni son état, ni la page, ni un serveur, et s'arrête s'il boucle.

```rythme
use ryflow/code

"lancer" -> net.with(etat [code.execute(etat.programme "fini")])
"fini" -> match valeur
  Ok(ecrit) -> {..etat sortie: ecrit}
  Err({message line}) -> {..etat sortie: "ligne {line} : {message}"}
end
```

Le programme peut écrire `use ryflow/ui` : `exemples/atelier` s'en sert pour essayer, dans une application RYFLOW, des applications RYFLOW.

## Une application dans le navigateur

RYFLOW n'a pas de moteur à lui : une application qui réagit est un îlot de FACILE, où son code RYTHME tourne en WebAssembly.

1. Le premier écran est écrit d'avance en HTML par `ryflow-render-web`.
2. Un îlot tient en un fichier : `ryflow-rythme` range chaque fichier du projet dans un bloc, et `facile check` vérifie le tout.
3. `live.ry` redessine l'écran à chaque action. Un test compare sa page à celle du rendu en Rust.
4. `build/web/_ryflow/` contient le programme, `facile.js` et `facile.wasm`, pris à la version de FACILE installée. Le dossier `build/web/` marche sur n'importe quel hébergement, à n'importe quelle adresse.

Le moteur pèse environ 2,6 Mo compressé, une seule fois : le navigateur le garde.

Limites d'aujourd'hui : un `type` ne s'utilise que dans le fichier qui le définit ; `use` s'écrit `use dossier/fichier` ou `use dossier/fichier as nom`.

## Le contrat avec FACILE

`ryflow dev` écrit une application FACILE dans `build/server/`, qui sert la version Web. Quand un fichier change, l'application refaite prend la place de l'ancienne sans recharger la page : l'écran, le défilement et l'état restent. Un champ de l'état devenu d'une autre sorte, ou que le JSON ne rend pas tel quel, repart de `init` ; une demande en cours est oubliée. Recharger la page à la main repart de zéro, sauf ce que `keep` garde. Le serveur ne redémarre que si son code, `project.ryflow` ou un paquet change. FACILE et `ryflow` s'arrêtent ensemble.

## Les composants

| Fonction | Options ou arguments | Événement |
| --- | --- | --- |
| `column`, `row` | `gap` et `padding` (0 à 400), `align` (start, center, end, stretch) | |
| `grid` | `min`, la largeur d'une colonne au moins (40 à 1000, 160 sans rien dire), `gap`, `padding` | |
| `stack` | `padding`, `align` : ses composants l'un sur l'autre, le dernier devant ; `ui.place` dit où chacun se met | |
| `scroll` | étiquette, des composants sur une ligne, que l'on fait glisser | |
| `glass_card` | `gap`, `padding`, `material`, `blur` (0 à 80), `opacity` (0 à 1), `radius` (0 à 200), `reflection`, `refraction`, `dynamic_light` (`true` ou `false`), `shadow` (none, soft, deep), `noise` (none, soft, strong) | |
| `nav_bar` | titre, puis au plus 4 liens, boutons ou menus : le titre de l'écran, qui reste en haut ; un premier lien d'icône `back` va à gauche | |
| `tab_bar` | des liens : les écrans principaux, en bas, ou sur le côté d'un grand écran ; une par écran, dans le premier composant | |
| `heading`, `paragraph` | texte | |
| `rich_text` | des morceaux et des liens dans une même phrase | |
| `span` | texte, puis au choix `strong`, `emphasis`, `mark`, `code` ou `strike` ; dans `rich_text` seulement | |
| `badge` | texte, et son sens au choix : accent, success, warning, danger | |
| `avatar` | nom, puis au choix l'adresse d'une photo ; sans elle, ses initiales | |
| `button` | étiquette, `"quiet"` au choix ; `disabled` | `on_press` |
| `link` | étiquette, adresse ; `"main"` ou `"quiet"` au choix, pour la forme d'un bouton | |
| `image` | fichier, description ; `ratio` | |
| `field` | étiquette, contenu au choix ; `kind`, `hint`, `error`, `disabled` | `on_change`, `on_submit` |
| `toggle` | étiquette, `true` ou `false` ; `disabled` | `on_change` |
| `choice` | étiquette, réponses (`"fr"` ou `["fr" "Français"]`), la réponse choisie ou `""` ; `disabled` | `on_change` |
| `slider` | étiquette, valeur, minimum, maximum ; `step`, `disabled` ; `act` reçoit un nombre | `on_change` |
| `progress` | étiquette, de 0 à 1 ; sans ce nombre, une attente dont on ignore la fin | |
| `chart` | étiquette, `[["Lundi" 12] ["Mardi" 8]]` : des nombres positifs, en barres | |
| `video` | adresse, description, puis au choix `ui.poster` et `ui.ratio` ; elle ne part jamais seule | |
| `audio` | étiquette, adresse ; en MP3, que tous les appareils lisent | |
| `drawing` | description, largeur, hauteur, des formes : `ui.disc`, `ui.box`, `ui.stroke`, `ui.curve`, `ui.polygon`, `ui.blob` | |
| `table` | étiquette, `[["Équipe" "Points"] ["Rouge" 12]]` : la première ligne nomme les colonnes ; plus large que l'écran, il glisse seul sur le côté | |
| `collection` | étiquette, `[["tarte" "Tarte" "45 minutes" "assets/tarte.webp"] …]` : une clé, un titre, puis au choix un texte et une image | `on_change` : la clé de l'élément touché |
| `menu` | étiquette, des actions (`"Copier"` ou `["copier" "Copier"]`) ; `"quiet"`, `disabled` ; `act` reçoit celle que l'on a touchée | `on_change` |
| `swipe` | une ligne, puis un à trois boutons : on les découvre en la faisant glisser vers la gauche ; avec une souris, ils restent visibles | |
| `refresh` | étiquette, occupé : actualise l'écran quand on le tire vers le bas ; le premier composant, ou juste après la `nav_bar` | `press` |
| `more` | étiquette, occupé : la fin d'une longue liste, qui demande la suite quand on y arrive | `press` |
| `toast` | texte, `tone` : un message qui passe en bas de l'écran, quatre secondes ; directement dans le premier composant | `close` |
| `popover` | étiquette, des composants : un bouton discret les montre par-dessus l'écran ; toucher à côté les referme | |
| `list` | des composants, séparés par un trait | |
| `dialog` | titre, des composants ; une à la fois, dans le premier composant | `on_close` |

Tout composant accepte aussi, avec `|>` :

- `ui.animate("rise")` : un mouvement, parmi `fade`, `rise`, `drop`, `left`, `right`, `zoom`, `flip`, `bounce`, `shake`, `pulse`, `float` et `spin` ; `ui.delay(0.2)` et `ui.duration(1)`, en secondes ; `ui.trigger("view")` le lie au défilement. `ui.stagger([...] "rise")` fait arriver une liste l'un après l'autre. Rien ne bouge chez qui a demandé moins d'animations.
- `ui.place("top-end")` dans un `stack`, `ui.max_width(480)`, `ui.min_height(200)`, et `ui.grow()` pour prendre la place qui reste dans une rangée.

`named` donne à un composant un nom unique dans l'écran. Une étiquette ne peut pas être vide, parce que c'est aussi ce que lit un lecteur d'écran.

### Les champs

```rythme
ui.field("Âge" etat.age) |> ui.kind("number") |> ui.error(etat.faute) |> ui.on_change("age")
```

`kind` choisit le clavier du téléphone et ce que le navigateur propose : `number`, `date`, `time`, `email`, `password`, `phone`, `url`, `search`, `long` pour plusieurs lignes, ou `code`, sans majuscules ni corrections automatiques. `act` reçoit toujours un texte : `"2.5"` (la virgule devient un point), `"2026-12-31"`, `"18:30"`. Le clavier des nombres d'un iPhone n'a pas de signe moins : pour un nombre négatif, laissez un champ ordinaire.

`hint` explique, `error` dit ce qui ne va pas à la place de `hint`, et un lecteur d'écran lit l'un et l'autre. `disabled` éteint un bouton, un champ, un interrupteur ou un choix.

### La mise en page

```rythme
ui.grid({min: 140 gap: 12} [ui.glass_card({} [..]) ui.glass_card({} [..])])
ui.scroll("Photos" [ui.image("assets/mer.webp" "La mer") |> ui.ratio("3:4") ..])
```

- `grid` met autant de colonnes égales que la largeur en permet, chacune d'au moins `min` : deux sur un téléphone, davantage sur un ordinateur, une seule si `min` ne tient pas deux fois. Il n'y a pas de taille d'écran à prévoir.
- `scroll` est le seul composant qui dépasse de l'écran : lui seul glisse, la page jamais. Il se parcourt aussi au clavier, d'où son étiquette.
- `ui.ratio` coupe une image à 1:1, 4:3, 3:4, 3:2, 2:3, 16:9 ou 9:16, et prend sa place avant qu'elle arrive.

### Un texte mis en forme

```rythme
ui.rich_text(["Il reste " ui.bold("{n} places") ". " ui.link("Réserver" "/reserver") " avant " ui.italic("ce soir") "."])
```

Les morceaux sont des textes, `ui.bold`, `ui.italic`, `ui.mark` (surligné), `ui.code`, `ui.span("…" "strike")` (barré) et des `ui.link`. Les espaces entre deux morceaux s'écrivent dans les textes. Pour un texte simple, `ui.paragraph` suffit.

### Les icônes

```rythme
ui.button("Supprimer" "quiet") |> ui.icon("trash") |> ui.on_press("supprimer")
ui.button("Ajouter") |> ui.icon("plus") |> ui.compact() |> ui.on_press("ajouter")
ui.tab_bar([ui.link("Accueil" "/") |> ui.icon("home") ui.link("Réglages" "/reglages") |> ui.icon("settings")])
```

`ui.icon` va sur un bouton, un lien ou un menu, et prend la couleur du texte. Avec `ui.compact`, on ne voit que l'icône ; l'étiquette reste obligatoire, un lecteur d'écran la lit. Les noms : `plus`, `minus`, `check`, `close`, `trash`, `edit`, `search`, `settings`, `home`, `list`, `star`, `heart`, `share`, `copy`, `play`, `pause`, `back`, `next`, `up`, `down`, `refresh`, `download`, `user`, `calendar`, `camera`, `clock`, `bell`, `info`, `lock`, `mail`, `sun`, `moon`, `more`.

### Un dessin

```rythme
ui.drawing("Un soleil sur la mer" 200 120 [
  ui.box(0 0 200 80 ui.fade("#8ec5ff" "#fff3d6"))
  ui.disc(100 60 30 "#ffaa00")
  ui.box(0 80 200 40)
  ui.curve([[0 80] [50 74] [100 80] [150 74] [200 80]] "text" 3)
])
```

`x` va vers la droite et `y` vers le bas, dans la largeur et la hauteur que l'on donne ; le dessin prend ensuite toute la place, net à toutes les tailles. Les couleurs `text`, `soft`, `accent`, `success`, `warning` et `danger` suivent le thème, clair ou sombre ; une autre s'écrit `"#ff8800"`. Une forme recouvre celles d'avant. `ui.curve` et `ui.blob` passent par les points sans faire de coin, et `ui.fade` remplit une forme avec deux couleurs, vers le bas ou vers la droite (`"right"`).

### Une fenêtre

```rythme
ui.dialog("Supprimer cette tâche ?" [
  ui.button("Supprimer") |> ui.on_press("supprimer" x.id)
  ui.button("Garder" "quiet") |> ui.on_press("garder")
]) |> ui.on_close("garder")
```

Elle est ouverte tant que `view` la donne : c'est l'état qui décide. RYFLOW s'occupe du reste : l'écran derrière ne répond plus, le focus entre dans la fenêtre puis revient au bouton qui l'a ouverte, et `on_close` part quand on touche à côté, avec la touche Échap ou en changeant d'écran.

Un `choice` montre toutes ses réponses jusqu'à cinq ; au-delà, il devient un menu.

## Les matériaux du verre

`material` choisit une matière ; chaque option écrite à côté passe avant elle.

| `material` | Flou | Opacité | Effets |
| --- | --- | --- | --- |
| sans | 20 | 0.6 | aucun |
| `clear` | 2 | 0.08 | reflet |
| `frosted` | 26 | 0.46 | reflet, grain léger |
| `ultra` | 10 | 0.14 | reflet, bord, couleurs vives |
| `liquid` | 6 | 0.18 | reflet, bord, lumière ; avec une souris, ses coins se déforment pendant le défilement |
| `dynamic` | 16 | 0.3 | reflet, lumière ; adoucit les contrastes de ce qui passe derrière |
| `vibrant` | 12 | 0.22 | reflet, bord, lumière, couleurs très vives |
| `adaptive` | 28 sur iPhone et iPad, 12 ailleurs | 0.38 ou 0.8 | reflet sur iPhone et iPad |
| `solid` | aucun | opaque | aucun |

- `reflection` : un reflet blanc, et un filet de lumière sur le bord, vif du côté du jour, plus faible en face. La lumière reste en place : le filet tourne quand le panneau traverse l'écran, ou une rangée que l'on fait glisser. Le reflet s'affaiblit de lui-même quand le texte est clair.
- `refraction` : le bord disperse la lumière, bleu d'un côté, rouge de l'autre. Avec `backdrop = "color"`, dans une application qui réagit, il courbe aussi les formes du fond.
- `noise` : le grain d'un verre dépoli, `"soft"` ou `"strong"`. `"none"` l'enlève à `frosted`.
- `dynamic_light` : une lumière qui se déplace avec le panneau quand l'écran défile. Un navigateur sans `animation-timeline` la montre immobile, comme un appareil qui demande moins d'animations.

Sur des couleurs vives, `clear`, `ultra`, `liquid` et `vibrant` laissent passer beaucoup de couleur : pour un texte long, préférez `frosted`, `dynamic`, ou une `opacity` plus haute.

### Un verre posé sur un verre

Un `glass_card` dans un autre se place tout seul au-dessus, sans rien écrire :

- Ses coins suivent ceux du panneau qui le porte, moins son `padding`. Un `radius` écrit passe avant.
- Son ombre est plus courte, ses bords plus fins, et il est un peu plus clair : l'œil le voit plus près.
- Il laisse passer le flou et la lumière du panneau au lieu de les refaire : un seul flou à calculer, quel que soit le nombre d'étages.

### Le fond courbé

Aucun style ne sait déformer dans Safari ce qui est derrière un panneau. RYFLOW connaît les formes de son fond : `_ryflow/verre.js` les redessine, courbées, sous chaque verre qui a `refraction`, dans une seule toile WebGL 2. Il n'accompagne que les applications qui s'en servent.

- Il lit les formes, les couleurs et l'angle de la lumière dans les styles calculés : ils ne sont écrits qu'une fois.
- Avec `reflection`, le bord renvoie d'autant plus de lumière qu'il est penché, comme un vrai verre vu de biais.
- La toile avance avec la page, et se redessine quand quelque chose bouge. Au repos, rien ne tourne.
- Sous le doigt, une goutte grossit le fond, le panneau gonfle un peu et se laisse tirer, puis tout revient en souplesse ; pas si l'appareil demande moins d'animations.
- Dans une rangée qui glisse, la courbure s'efface pendant un geste rapide et revient à l'arrêt.
- La toile dessine aussi le flou et les couleurs de la matière, pour toutes les cartes à la fois : `data-toile` sur la page le dit aux styles, qui ne demandent plus un flou par carte à chaque image. Sur un fond uni, il n'y a rien à flouter.
- La lumière qui traverse le verre pendant le défilement est dessinée par la toile elle aussi. Au doigt, aucun effet des styles ne suit le défilement : chacun ferait repeindre la carte entière à chaque image. Sur une page de sept cartes, un défilement repeint ainsi sept fois moins de pixels.
- Seul le fond se courbe. Un verre dans un autre, dans une fenêtre, dans une rangée ou sur une image garde le verre des styles, comme un appareil sans WebGL 2 ou qui demande moins de transparence ou plus de contraste.

### Au toucher

`toucher.js` accompagne toute application qui réagit : la pastille d'un choix ou des onglets coule de l'ancienne place à la nouvelle, au doigt comme au clavier. On peut aussi glisser le doigt sur les onglets ou les réponses : la pastille suit, et la case sous le doigt est choisie quand on le lève. Un interrupteur se tire de la même façon, et le bouton d'un réglage grossit tant qu'on le tient. Une fenêtre, un menu ou une bulle sort du bouton que l'on a touché, comme une goutte qui s'étire, et y rentre en se fermant : c'est une copie muette du panneau qui bouge, retirée aussitôt après. Un écran grandit depuis ce que l'on a touché, recule quand on revient, et glisse du côté de l'onglet choisi ; il ne sort jamais des marges, et rien ne s'ajoute au retour que Safari anime déjà. Boutons et interrupteurs s'enfoncent, en CSS.

Les gestes d'un téléphone : une ligne `swipe` glisse par le navigateur lui-même, et se referme quand on touche ailleurs ; `refresh` suit le doigt quand l'écran est tout en haut ; une fenêtre qui a `on_close`, un menu et une bulle se tirent vers le bas pour se fermer. Le geste n'est écouté que le temps qu'il dure : le défilement n'attend rien.

 Rien de cela ne bouge si l'appareil demande moins d'animations.

### Sur un appareil lent

Pendant un geste ou un défilement, `toucher.js` mesure le temps entre deux images. S'il dépasse 40 ms, plus de la moitié du temps et deux fois de suite, `data-allege` monte d'un palier sur la page : 1, la courbure se dessine moins finement ; 2, plus de courbure ; 3, le verre est opaque. Si le dernier palier n'accélère rien, tout revient. Un téléphone limité à 30 images par seconde garde son verre.

### Sans verre

Un Android sans carte graphique, comme un émulateur sur un serveur, n'a pas de verre : `verre.js` le voit au nom de son moteur graphique, et rend le panneau opaque. Imiter le verre avec le processeur y bloquait tout le système après quelques changements d'écran.

Le reste du verre est en CSS, sans programme. Si l'appareil demande moins de transparence ou plus de contraste, ou si le navigateur ne sait pas flouter, le panneau est opaque.

## Les problèmes d'une interface

| Code | Problème |
| --- | --- |
| UI001 | la valeur n'est pas une interface |
| UI002 | propriété inconnue |
| UI003 | propriété manquante |
| UI004 | valeur refusée |
| UI005 | événement inconnu |
| UI006 | nom refusé |
| UI007 | nom déjà pris |
| UI008 | plus de 48 niveaux |
| UI009 | plus de 10 000 composants |
| UI010 | ce composant ne contient rien |
| UI011 | `tab_bar` mal placée, ou qui contient autre chose que des liens |
| UI012 | `dialog` mal placée, ou une deuxième |
| UI013 | la valeur d'un `slider` hors de ses bornes |
| UI014 | un `rich_text` qui contient autre chose que des morceaux et des liens, ou un morceau hors d'un `rich_text` |
| UI015 | `nav_bar` ailleurs qu'en premier, ou qui contient autre chose que des liens, des boutons, des menus et des bulles |
| UI016 | un `swipe` qui n'a pas une ligne, puis un à trois boutons |
| UI018 | un `toast` ailleurs que dans le premier composant |
| UI017 | un `refresh` ailleurs qu'en haut de l'écran |

`ryflow lint` ajoute des conseils, qui n'arrêtent rien :

| Code | Conseil |
| --- | --- |
| UI101 | aucun titre dans l'écran |
| UI102 | un bouton ou un menu sans action |
| UI103 | deux liens du même nom vers deux endroits |
| UI104 | un troisième verre posé sur deux autres |
| UI105 | une fenêtre sans bouton ou sans `on_close` |

## `project.ryflow`

Un fichier TOML, au format 1. Un champ inconnu est refusé.

| Champ | Valeur |
| --- | --- |
| `format` | `1` |
| `ryflow` | la version de RYFLOW demandée |
| `[app]` | `id`, `name`, `version`, `language`, `theme` (system, light, dark) ; au choix `description`, une phrase, et `site`, son adresse sur le Web, comme `https://exemple.fr/carnet/` |
| `[targets]` | `web`, `ios`, `android` |
| `[permissions]` | `camera`, `microphone`, `location`, `notifications`, `photos` |
| `[network]` | `servers` : les autres serveurs à qui l'application parle, comme `["api.exemple.fr"]`, en https |
| `[theme]` | `radius` (0 à 32), `font` : system, rounded, serif, mono, `backdrop` : plain, color ; `[theme.light]` et `[theme.dark]` : les couleurs ; `[theme.accents]` : celles que l'on peut choisir |
| `[dependencies]` | les paquets RYTHME, un par ligne |
| `[build]` | `profile` : development, debug, release, release-optimized, release-small, release-performance |

## Où en est le cahier des charges

| Phase | État |
| --- | --- |
| 1. Core | faite |
| 2. UI Framework | faite : trente-six composants, état, navigation, douze mouvements |
| 3. Web Engine | faite : DOM, hors connexion, rechargement sans perdre l'état |
| 4. Liquid Glass | faite : huit matières, courbure par la carte graphique, thèmes, allègement automatique |
| 5. Mobile | hôtes, permissions et livrables faits et essayés en simulateur ; restent la signature d'Apple et de vrais appareils |
| 6. Visual Builder | faite : `ryflow studio` |
| 7. Production | débogueur, profileur, extensions, sécurité, livraison et documentation faits ; reste l'usage |

Ce qui manque, dit franchement :

- le moteur met plus de 100 ms à démarrer : voir [la vitesse](tests.md#la-vitesse) ;
- RYTHME ne se compile pas encore d'avance pour le navigateur : le programme est interprété ;
- rien n'a été essayé sur un vrai iPhone ni sur un vrai téléphone Android.
