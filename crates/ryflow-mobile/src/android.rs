use crate::{Template, colors, mirror, number, write, xml};
use ryflow_core::{Error, Project, Result};
use std::fs;
use std::path::{Path, PathBuf};

/// Le projet Gradle, dans le projet RYFLOW.
pub const ANDROID_FOLDER: &str = "build/android";

macro_rules! templates {
    ($($path:literal),* $(,)?) => { [$(($path, include_str!(concat!("../android/", $path)))),*] };
}

const FILES: [Template; 17] = templates![
    "settings.gradle.kts",
    "build.gradle.kts",
    "gradle.properties",
    "app/build.gradle.kts",
    "app/garder.pro",
    "app/src/main/AndroidManifest.xml",
    "app/src/main/java/app/ryflow/hote/Application.java",
    "app/src/main/java/app/ryflow/hote/Coffre.java",
    "app/src/main/java/app/ryflow/hote/Partage.java",
    "app/src/main/java/app/ryflow/hote/Rappel.java",
    "app/src/main/java/app/ryflow/hote/Ressources.java",
    "app/src/main/res/drawable/avis.xml",
    "app/src/main/res/drawable/icone.xml",
    "app/src/main/res/values/valeurs.xml",
    "app/src/main/res/values-night/valeurs.xml",
    "app/src/main/res/xml/copies.xml",
    "app/src/main/res/xml/reseau.xml",
];

/// Écrit le projet Gradle de l'application. `web` est son interface, `icon` son icône.
pub fn android(project: &Project, web: &Path, icon: Option<&Path>) -> Result<PathBuf> {
    let app = &project.manifest.app;
    let asked = project.manifest.permissions;
    let [light, dark, accent] = colors(&project.manifest);
    let permission = |yes: bool, names: &[&str]| -> String {
        if !yes {
            return String::new();
        }
        names.iter().map(|n| format!("    <uses-permission android:name=\"android.permission.{n}\" />\n")).collect()
    };
    let permissions = [
        permission(asked.microphone, &["RECORD_AUDIO", "MODIFY_AUDIO_SETTINGS"]),
        permission(asked.location, &["ACCESS_COARSE_LOCATION", "ACCESS_FINE_LOCATION"]),
        permission(asked.notifications, &["POST_NOTIFICATIONS", "RECEIVE_BOOT_COMPLETED"]),
        permission(asked.biometrics, &["USE_BIOMETRIC"]),
    ]
    .concat();
    // Le site de l'application s'ouvre dans l'application, si son serveur le confirme à Android.
    let links = app.site.strip_prefix("https://").and_then(|s| s.split_once('/')).map_or(String::new(), |(server, path)| {
        format!(
            "            <intent-filter android:autoVerify=\"true\">\n                <action android:name=\"android.intent.action.VIEW\" />\n                <category android:name=\"android.intent.category.DEFAULT\" />\n                <category android:name=\"android.intent.category.BROWSABLE\" />\n                <data android:scheme=\"https\" />\n                <data android:host=\"{server}\" />\n                <data android:pathPrefix=\"/{path}\" />\n            </intent-filter>\n"
        )
    });
    let on = |yes: bool| yes.to_string();
    let policy = [("camera", asked.camera), ("microphone", asked.microphone), ("geolocation", asked.location)]
        .map(|(name, yes)| format!("{name}=({})", if yes { "self" } else { "" }))
        .join(", ");
    let name = |text: &str| xml(text).replace('\\', "\\\\").replace('\'', "\\'").replace('@', "\\@").replace('?', "\\?");
    let values = [
        ("dossier", app.id.as_str().rsplit('.').next().unwrap_or("application").to_string()),
        ("id", app.id.to_string()),
        ("nom", name(&app.name)),
        ("site", name(&app.site)),
        ("version", app.version.to_string()),
        ("numero", number(app.version)?.to_string()),
        ("permissions", permissions),
        ("liens", links),
        ("icone", if icon.is_some() { "@mipmap/icone" } else { "@drawable/icone" }.to_string()),
        ("fond_clair", light.to_string()),
        ("fond_sombre", dark.to_string()),
        ("accent", accent.to_string()),
        ("camera", on(asked.camera)),
        ("location", on(asked.location)),
        ("microphone", on(asked.microphone)),
        ("notifications", on(asked.notifications)),
        ("biometrics", on(asked.biometrics)),
        ("policy", policy),
    ];
    write(project, ANDROID_FOLDER, &FILES, &values)?;
    let root = project.root().join(ANDROID_FOLDER);
    let main = root.join("app/src/main");
    mirror(web, &main.join("assets/web"))?;
    let mipmap = main.join("res/mipmap-xxxhdpi");
    match icon {
        Some(icon) => {
            fs::create_dir_all(&mipmap).map_err(|e| Error::io(&mipmap, e))?;
            fs::copy(icon, mipmap.join("icone.png")).map_err(|e| Error::io(icon, e))?;
        }
        None if mipmap.exists() => fs::remove_dir_all(&mipmap).map_err(|e| Error::io(&mipmap, e))?,
        None => {}
    }
    Ok(root)
}
