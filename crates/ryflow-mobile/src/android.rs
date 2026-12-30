use crate::{Template, colors, host, mirror, number, write, xml};
use ryflow_core::{Color, Error, Orientation, Project, Result};
use std::fs;
use std::path::{Path, PathBuf};

/// Le projet Gradle, dans le projet RYFLOW.
pub const ANDROID_FOLDER: &str = "build/android";

macro_rules! templates {
    ($($path:literal),* $(,)?) => { [$(($path, include_str!(concat!("../android/", $path)))),*] };
}

pub(crate) const FILES: [Template; 18] = templates![
    "settings.gradle.kts",
    "build.gradle.kts",
    "gradle.properties",
    "app/build.gradle.kts",
    "app/garder.pro",
    "app/src/main/AndroidManifest.xml",
    "app/src/main/java/app/ryflow/hote/Application.java",
    "app/src/main/java/app/ryflow/hote/Coffre.java",
    "app/src/main/java/app/ryflow/hote/MiseAJour.java",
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

/// L'image, un peu en retrait : le tour que le téléphone découpe n'emporte rien d'elle.
const SHAPED: &str = "<?xml version=\"1.0\" encoding=\"utf-8\"?>
<adaptive-icon xmlns:android=\"http://schemas.android.com/apk/res/android\">
    <background android:drawable=\"@color/icone_fond\" />
    <foreground>
        <inset android:drawable=\"@mipmap/icone_image\" android:inset=\"16.7%\" />
    </foreground>
</adaptive-icon>
";

/// Écrit le projet Gradle de l'application. `web` est son interface, `icon` son icône et la
/// couleur qui l'entoure : Android la découpe en rond, en goutte ou en carré, selon le téléphone.
pub fn android(project: &Project, web: &Path, icon: Option<(&Path, Color)>) -> Result<PathBuf> {
    let app = &project.manifest.app;
    let asked = project.manifest.permissions;
    let updates = &project.manifest.updates;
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
        (
            "tenue",
            match app.orientation {
                Orientation::Any => "unspecified",
                Orientation::Portrait => "portrait",
                Orientation::Landscape => "sensorLandscape",
            }
            .to_string(),
        ),
        ("maj_adresse", updates.address.clone()),
        ("maj_cle", updates.key.clone()),
        ("maj_hote", host(project)),
        (
            "clair",
            // Un serveur de cette machine, pour essayer ; jamais dans une application publiée.
            if project.manifest.is_trial() {
                "<domain-config cleartextTrafficPermitted=\"true\"><domain>localhost</domain></domain-config>".to_string()
            } else {
                String::new()
            },
        ),
        ("icone_fond", icon.map_or(accent, |(_, around)| around).to_string()),
    ];
    write(project, ANDROID_FOLDER, &FILES, &values)?;
    let root = project.root().join(ANDROID_FOLDER);
    let main = root.join("app/src/main");
    mirror(web, &main.join("assets/web"))?;
    let (mipmap, shaped) = (main.join("res/mipmap-xxxhdpi"), main.join("res/mipmap-anydpi"));
    for folder in [&mipmap, &shaped] {
        if folder.exists() {
            fs::remove_dir_all(folder).map_err(|e| Error::io(folder, e))?;
        }
    }
    if let Some((icon, _)) = icon {
        for folder in [&mipmap, &shaped] {
            fs::create_dir_all(folder).map_err(|e| Error::io(folder, e))?;
        }
        fs::copy(icon, mipmap.join("icone_image.png")).map_err(|e| Error::io(icon, e))?;
        let path = shaped.join("icone.xml");
        fs::write(&path, SHAPED).map_err(|e| Error::io(&path, e))?;
    }
    Ok(root)
}
