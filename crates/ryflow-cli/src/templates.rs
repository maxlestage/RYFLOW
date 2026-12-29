//! Les modèles de départ de `ryflow new`.

use ryflow_core::{Error, Result};
use ryflow_rythme::{APP_PATH, LIBRARIES};

/// Celui d'un projet neuf.
pub const FIRST: &str = "bonjour";

/// Un fichier : son chemin dans le projet et son texte.
type File = (&'static str, &'static str);

/// Le test d'un modèle qui n'a pas les siens.
const DRAWS: &str = "use ../src/app\nuse ../src/ryflow/net\n\ntest \"le premier écran se dessine\"\n  assert_eq(app.view(net.state(app.init())).kind \"column\")\nend\n";

/// Un modèle : son nom, ce qu'il montre, et ses fichiers à lui.
const ALL: [(&str, &str, &[File]); 11] = [
    (
        FIRST,
        "un titre et un bouton qui compte",
        &[(APP_PATH, include_str!("../modele/src/app.ry")), ("tests/app_test.ry", include_str!("../modele/tests/app_test.ry"))],
    ),
    ("compteur", "un nombre gardé sur l'appareil", &[(APP_PATH, include_str!("../modeles/compteur.ry")), ("tests/app_test.ry", DRAWS)]),
    ("courses", "une liste que l'on coche", &[(APP_PATH, include_str!("../modeles/courses.ry")), ("tests/app_test.ry", DRAWS)]),
    ("addition", "des réglages et un calcul", &[(APP_PATH, include_str!("../modeles/addition.ry")), ("tests/app_test.ry", DRAWS)]),
    ("minuteur", "le temps qui passe", &[(APP_PATH, include_str!("../modeles/minuteur.ry")), ("tests/app_test.ry", DRAWS)]),
    ("carnet", "plusieurs écrans et des notes", &[(APP_PATH, include_str!("../modeles/carnet.ry")), ("tests/app_test.ry", DRAWS)]),
    (
        "habitudes",
        "des onglets, un graphique et des couleurs",
        &[(APP_PATH, include_str!("../modeles/habitudes.ry")), ("tests/app_test.ry", DRAWS)],
    ),
    ("fleur", "un dessin que l'on règle", &[(APP_PATH, include_str!("../modeles/fleur.ry")), ("tests/app_test.ry", DRAWS)]),
    (
        "messages",
        "une application et son serveur, écrit avec FACILE",
        &[
            (APP_PATH, include_str!("../../../exemples/messages/src/app.ry")),
            ("tests/app_test.ry", include_str!("../../../exemples/messages/tests/app_test.ry")),
            ("server/api.ry", include_str!("../../../exemples/messages/server/api.ry")),
            ("server/tests/api_test.ry", include_str!("../../../exemples/messages/server/tests/api_test.ry")),
        ],
    ),
    (
        "comptes",
        "s'inscrire, se connecter, et des notes que chacun est seul à voir",
        &[
            (APP_PATH, include_str!("../../../exemples/comptes/src/app.ry")),
            ("tests/app_test.ry", include_str!("../../../exemples/comptes/tests/app_test.ry")),
            ("server/api.ry", include_str!("../../../exemples/comptes/server/api.ry")),
            ("server/tests/api_test.ry", include_str!("../../../exemples/comptes/server/tests/api_test.ry")),
        ],
    ),
    (
        "appareil",
        "position, son, photo, notifications : ce que sait l'appareil",
        &[
            (APP_PATH, include_str!("../../../exemples/appareil/src/app.ry")),
            ("src/textes.ry", include_str!("../../../exemples/appareil/src/textes.ry")),
            ("src/langue.ry", include_str!("../../../exemples/appareil/src/langue.ry")),
            ("tests/app_test.ry", include_str!("../../../exemples/appareil/tests/app_test.ry")),
        ],
    ),
];

/// Les fichiers d'un projet neuf, à partir de ce modèle.
pub fn files(name: &str) -> Result<Vec<File>> {
    let Some((_, _, own)) = ALL.iter().find(|(n, ..)| *n == name) else {
        let names: Vec<&str> = ALL.iter().map(|(n, ..)| *n).collect();
        return Err(Error::Invalid(format!("« {name} » n'est pas un modèle : {}", names.join(", "))));
    };
    Ok(base().into_iter().chain(own.iter().copied()).collect())
}

/// Ce que tout projet a.
pub fn base() -> Vec<File> {
    LIBRARIES.into_iter().chain([(".gitignore", "/build/\n/.env\n")]).collect()
}

/// Les modèles, un par ligne.
pub fn list() -> String {
    ALL.iter().map(|(name, about, _)| format!("  {name:<11} {about}\n")).collect()
}
