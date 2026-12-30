use crate::{Template, colors, host, mirror, number, write, xml};
use ryflow_core::{Color, Error, Orientation, Project, Result};
use std::fs;
use std::path::{Path, PathBuf};

/// Le projet Xcode, dans le projet RYFLOW.
pub const IOS_FOLDER: &str = "build/ios";

macro_rules! templates {
    ($($path:literal),* $(,)?) => { [$(($path, include_str!(concat!("../ios/", $path)))),*] };
}

pub(crate) const FILES: [Template; 10] = templates![
    "Info.plist",
    "Application.xcodeproj/project.pbxproj",
    "Application/Application.swift",
    "Application/MiseAJour.swift",
    "Application/Pont.swift",
    "Application/PrivacyInfo.xcprivacy",
    "Application/Assets.xcassets/Contents.json",
    "Application/Assets.xcassets/AccentColor.colorset/Contents.json",
    "Application/Assets.xcassets/AppIcon.appiconset/Contents.json",
    "Application/Assets.xcassets/Fond.colorset/Contents.json",
];

/// Pourquoi l'application demande une permission : Apple refuse une application qui ne le dit pas.
fn reason(language: &str, name: &str, what: &str) -> String {
    let texts = match (language.split('-').next().unwrap_or_default(), what) {
        ("fr", "camera") => "{} s'en sert quand vous prenez une photo.",
        ("fr", "microphone") => "{} s'en sert quand vous enregistrez un son.",
        ("fr", "biometrics") => "{} s'en sert pour s'assurer que c'est vous.",
        ("fr", _) => "{} s'en sert quand vous demandez où vous êtes.",
        ("es", "camera") => "{} la usa cuando hace una foto.",
        ("es", "microphone") => "{} lo usa cuando graba un sonido.",
        ("es", "biometrics") => "{} lo usa para comprobar que es usted.",
        ("es", _) => "{} la usa cuando pregunta dónde está.",
        (_, "camera") => "{} uses it when you take a photo.",
        (_, "microphone") => "{} uses it when you record a sound.",
        (_, "biometrics") => "{} uses it to make sure it is you.",
        (_, _) => "{} uses it when you ask where you are.",
    };
    texts.replace("{}", name)
}

/// Écrit le projet Xcode de l'application. `web` est son interface, `icon` son icône.
pub fn ios(project: &Project, web: &Path, icon: Option<&Path>) -> Result<PathBuf> {
    let app = &project.manifest.app;
    let asked = project.manifest.permissions;
    let updates = &project.manifest.updates;
    let [light, dark, accent] = colors(&project.manifest);
    let language = app.language.as_str();
    let reasons: String = [
        ("NSCameraUsageDescription", asked.camera, "camera"),
        ("NSMicrophoneUsageDescription", asked.microphone, "microphone"),
        ("NSLocationWhenInUseUsageDescription", asked.location, "location"),
        ("NSFaceIDUsageDescription", asked.biometrics, "biometrics"),
    ]
    .iter()
    .filter(|(_, yes, _)| *yes)
    .map(|(key, _, what)| format!("    <key>{key}</key><string>{}</string>\n", xml(&reason(language, &app.name, what))))
    .collect();
    let given: String = [
        ("location", asked.location),
        ("microphone", asked.microphone),
        ("notifications", asked.notifications),
        ("camera", asked.camera),
        ("biometrics", asked.biometrics),
    ]
    .iter()
    .filter(|(_, yes)| *yes)
    .map(|(name, _)| format!("<string>{name}</string>"))
    .collect();
    let part = |c: Color| {
        format!("{{\"red\":\"0x{:02X}\",\"green\":\"0x{:02X}\",\"blue\":\"0x{:02X}\",\"alpha\":\"1.000\"}}", c.red, c.green, c.blue)
    };
    // La signature se choisit dans Xcode, ou par RYFLOW_APPLE_TEAM : elle ne s'écrit pas dans le projet.
    let settings = format!(
        "{{ASSETCATALOG_COMPILER_APPICON_NAME = {}; ASSETCATALOG_COMPILER_GLOBAL_ACCENT_COLOR_NAME = AccentColor; CODE_SIGN_STYLE = Automatic; CURRENT_PROJECT_VERSION = {}; ENABLE_USER_SCRIPT_SANDBOXING = YES; GENERATE_INFOPLIST_FILE = NO; INFOPLIST_FILE = Info.plist; IPHONEOS_DEPLOYMENT_TARGET = 17.0; LD_RUNPATH_SEARCH_PATHS = \"@executable_path/Frameworks\"; MARKETING_VERSION = {}; PRODUCT_BUNDLE_IDENTIFIER = {}; PRODUCT_NAME = Application; SWIFT_EMIT_LOC_STRINGS = NO; SWIFT_VERSION = 6.0; TARGETED_DEVICE_FAMILY = \"1,2\"; }}",
        if icon.is_some() { "AppIcon" } else { "\"\"" },
        number(app.version)?,
        app.version,
        app.id,
    );
    let values = [
        ("langue", language.to_string()),
        ("id", app.id.to_string()),
        ("nom", xml(&app.name)),
        ("site", xml(&app.site)),
        ("version", app.version.to_string()),
        ("numero", number(app.version)?.to_string()),
        ("permis", given),
        (
            "tenue",
            match app.orientation {
                Orientation::Any => &["Portrait", "LandscapeLeft", "LandscapeRight"][..],
                Orientation::Portrait => &["Portrait"],
                Orientation::Landscape => &["LandscapeLeft", "LandscapeRight"],
            }
            .iter()
            .map(|o| format!("<string>UIInterfaceOrientation{o}</string>"))
            .collect(),
        ),
        ("raisons", reasons),
        ("maj_adresse", updates.address.clone()),
        ("maj_cle", updates.key.clone()),
        ("maj_hote", host(project)),
        (
            "clair",
            // Un serveur de cette machine, pour essayer ; jamais dans une application publiée.
            if project.manifest.is_trial() {
                "    <key>NSAppTransportSecurity</key><dict><key>NSAllowsLocalNetworking</key><true/></dict>\n".to_string()
            } else {
                String::new()
            },
        ),
        ("reglages", settings),
        ("fond_clair", part(light)),
        ("fond_sombre", part(dark)),
        ("accent", part(accent)),
        (
            "image",
            if icon.is_some() { r#"{"filename":"icone.png","idiom":"universal","platform":"ios","size":"1024x1024"}"# } else { "" }
                .to_string(),
        ),
    ];
    write(project, IOS_FOLDER, &FILES, &values)?;
    let root = project.root().join(IOS_FOLDER);
    mirror(web, &root.join("Application/web"))?;
    let image = root.join("Application/Assets.xcassets/AppIcon.appiconset/icone.png");
    if let Some(icon) = icon {
        fs::copy(icon, &image).map_err(|e| Error::io(icon, e))?;
    } else if image.exists() {
        fs::remove_file(&image).map_err(|e| Error::io(&image, e))?;
    }
    Ok(root)
}
