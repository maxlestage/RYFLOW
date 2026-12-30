//! `ryflow build --target android` et `--target ios` : l'interface, l'hôte natif,
//! puis les outils de Google ou d'Apple s'ils sont là.

use crate::{offline, server, web};
use ryflow_core::{Color, Error, FACILE, LIGHT, Profile, Project, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Ce qui se donne aux gens ou aux magasins.
pub const DELIVERY: &str = "build/livrables";

/// Une plateforme native.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// Android.
    Android,
    /// iPhone et iPad.
    Ios,
}

impl Platform {
    fn name(self) -> &'static str {
        if self == Platform::Android { "android" } else { "ios" }
    }
}

/// Écrit le projet natif, puis le construit si la machine en est capable.
pub fn build(project: &Project, platform: Platform, profile: Profile) -> Result<()> {
    let manifest = &project.manifest;
    let wanted = if platform == Platform::Android { manifest.targets.android } else { manifest.targets.ios };
    if !wanted {
        let name = platform.name();
        return Err(Error::Invalid(format!("project.ryflow ne vise pas {name} : mettez {name} = true sous [targets]")));
    }
    if server::exists(project) && manifest.app.site.is_empty() {
        return Err(Error::Invalid(
            "cette application a un serveur : écrivez `site = \"https://…/\"` sous [app], l'adresse où elle le trouvera".to_string(),
        ));
    }
    if manifest.is_trial() && profile.is_release() {
        return Err(Error::Invalid(
            "app.site ou updates.address est sur cette machine : c'est bon pour essayer (--profile debug), pas pour publier".to_string(),
        ));
    }
    let page = web::build(project, profile, web::Purpose::Native)?;
    let web = page.parent().unwrap_or(project.root()).to_path_buf();
    let icon = Some(project.root().join(offline::ICON)).filter(|p| p.is_file());
    match platform {
        Platform::Android => android(project, &web, icon.as_deref(), profile),
        Platform::Ios => ios(project, &web, icon.as_deref(), profile),
    }
}

/// Le nom d'un livrable, comme `carnet-1.2.0.apk`.
fn delivery(project: &Project, end: &str) -> Result<PathBuf> {
    let app = &project.manifest.app;
    let folder = project.root().join(DELIVERY);
    fs::create_dir_all(&folder).map_err(|e| Error::io(&folder, e))?;
    Ok(folder.join(format!("{}-{}{end}", app.id.as_str().rsplit('.').next().unwrap_or("application"), app.version)))
}

fn present(from: &Path, to: &Path) -> Result<()> {
    if from.is_dir() {
        if to.exists() {
            fs::remove_dir_all(to).map_err(|e| Error::io(to, e))?;
        }
        web::copy(from, to)?;
    } else {
        fs::copy(from, to).map_err(|e| Error::io(from, e))?;
    }
    println!("✓ {}", to.display());
    Ok(())
}

/// Lance un outil de la plateforme, dont la sortie se voit.
fn run(command: &mut Command, name: &'static str) -> Result<()> {
    let status = command.status().map_err(|e| Error::tool(name, e.to_string()))?;
    if status.success() { Ok(()) } else { Err(Error::tool(name, "la construction a échoué : voir plus haut".to_string())) }
}

/// L'outil est-il dans le PATH ?
pub fn found(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| std::env::split_paths(&paths).any(|p| p.join(name).is_file()))
}

/// Le SDK d'Android, là où Google le met d'habitude.
pub fn android_sdk() -> Option<PathBuf> {
    let named = ["ANDROID_HOME", "ANDROID_SDK_ROOT"].into_iter().filter_map(std::env::var_os).map(PathBuf::from);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let usual = home.into_iter().flat_map(|h| [h.join("Library/Android/sdk"), h.join("Android/Sdk")]);
    named.chain(usual).find(|p| p.join("platforms").is_dir())
}

fn android(project: &Project, web: &Path, icon: Option<&Path>, profile: Profile) -> Result<()> {
    // Un coin transparent laisse voir le fond de l'application.
    let around = icon.map(|path| {
        let light = project.manifest.theme.light.palette(LIGHT).background;
        let corner = fs::read(path).ok().and_then(|bytes| ryflow_assets::corner(&bytes));
        (path, corner.map_or(light, |[red, green, blue]| Color { red, green, blue }))
    });
    let root = ryflow_mobile::android(project, web, around)?;
    println!("✓ {} : le projet Gradle, avec l'interface dedans", root.display());
    let (Some(sdk), true) = (android_sdk(), found("gradle")) else {
        println!(
            "Pour l'APK, il faut Gradle 9.6 ou plus et le SDK d'Android (ANDROID_HOME) ; `ryflow doctor` dit ce qui manque. Android Studio ouvre aussi ce dossier."
        );
        return Ok(());
    };
    let mut gradle = Command::new("gradle");
    gradle.current_dir(&root).env("ANDROID_HOME", sdk).args(["--console=plain", "--quiet"]);
    let out = root.join("app/build/outputs");
    if !profile.is_release() {
        run(gradle.arg(":app:assembleDebug"), "gradle")?;
        return present(&out.join("apk/debug/app-debug.apk"), &delivery(project, "-essai.apk")?);
    }
    run(gradle.args([":app:lintRelease", ":app:assembleRelease", ":app:bundleRelease"]), "gradle")?;
    let signed = out.join("apk/release/app-release.apk");
    if signed.is_file() {
        present(&signed, &delivery(project, ".apk")?)?;
    } else {
        present(&out.join("apk/release/app-release-unsigned.apk"), &delivery(project, "-sans-signature.apk")?)?;
        println!(
            "Sans clé, un APK ne s'installe pas : donnez RYFLOW_ANDROID_KEYSTORE et RYFLOW_ANDROID_PASSWORD, ou --profile debug pour l'essayer."
        );
    }
    present(&out.join("bundle/release/app-release.aab"), &delivery(project, ".aab")?)
}

fn ios(project: &Project, web: &Path, icon: Option<&Path>, profile: Profile) -> Result<()> {
    let root = ryflow_mobile::ios(project, web, icon)?;
    println!("✓ {} : le projet Xcode, avec l'interface dedans", root.join("Application.xcodeproj").display());
    if !found("xcodebuild") {
        println!("Pour le construire, il faut un Mac et Xcode 16 ou plus : seuls les outils d'Apple font une application iOS.");
        return Ok(());
    }
    if icon.is_some() {
        // Apple veut une image de 1024 pixels.
        let image = root.join("Application/Assets.xcassets/AppIcon.appiconset/icone.png");
        run(Command::new("sips").args(["-z", "1024", "1024"]).arg(&image).stdout(std::process::Stdio::null()), "sips")?;
    }
    let out = root.join("build");
    let xcode = |words: &[&str]| {
        let mut command = Command::new("xcodebuild");
        command.current_dir(&root).args([
            "-quiet",
            "-project",
            "Application.xcodeproj",
            "-scheme",
            "Application",
            "-derivedDataPath",
            "build",
        ]);
        command.args(words);
        command
    };
    if !profile.is_release() {
        // Une signature de cette machine, sans compte : sans elle, le simulateur refuse le trousseau.
        run(
            &mut xcode(&["-configuration", "Debug", "-destination", "generic/platform=iOS Simulator", "CODE_SIGN_IDENTITY=-", "build"]),
            "xcodebuild",
        )?;
        return present(&out.join("Build/Products/Debug-iphonesimulator/Application.app"), &delivery(project, "-simulateur.app")?);
    }
    let archive = ["-configuration", "Release", "-destination", "generic/platform=iOS", "-archivePath", "build/Application.xcarchive"];
    let Ok(team) = std::env::var("RYFLOW_APPLE_TEAM") else {
        run(xcode(&archive).args(["CODE_SIGNING_ALLOWED=NO", "archive"]), "xcodebuild")?;
        present(&out.join("Application.xcarchive/Products/Applications/Application.app"), &delivery(project, "-sans-signature.app")?)?;
        println!("Pour un .ipa, il faut un compte développeur d'Apple : donnez son équipe dans RYFLOW_APPLE_TEAM.");
        return Ok(());
    };
    if !team.bytes().all(|b| b.is_ascii_alphanumeric()) || team.is_empty() {
        return Err(Error::Invalid("RYFLOW_APPLE_TEAM a des lettres et des chiffres, comme ABCDE12345".to_string()));
    }
    // Une clé d'App Store Connect signe sans personne devant l'écran, comme sur un serveur.
    let mut account = vec!["-allowProvisioningUpdates".to_string()];
    if let (Ok(key), Ok(id), Ok(issuer)) =
        (std::env::var("RYFLOW_APPLE_KEY"), std::env::var("RYFLOW_APPLE_KEY_ID"), std::env::var("RYFLOW_APPLE_KEY_ISSUER"))
    {
        account
            .extend(["-authenticationKeyPath", &key, "-authenticationKeyID", &id, "-authenticationKeyIssuerID", &issuer].map(String::from));
    }
    run(xcode(&archive).args(&account).args([&format!("DEVELOPMENT_TEAM={team}"), "archive"]), "xcodebuild")?;
    let how = std::env::var("RYFLOW_APPLE_METHOD").unwrap_or_else(|_| "app-store-connect".to_string());
    if !["app-store-connect", "release-testing", "debugging", "enterprise"].contains(&how.as_str()) {
        return Err(Error::Invalid("RYFLOW_APPLE_METHOD : app-store-connect, release-testing, debugging ou enterprise".to_string()));
    }
    project.write(
        format!("{}/Export.plist", ryflow_mobile::IOS_FOLDER),
        &format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>method</key><string>{how}</string><key>teamID</key><string>{team}</string></dict></plist>\n"
        ),
    )?;
    let mut export = Command::new("xcodebuild");
    export.current_dir(&root).args(["-quiet", "-exportArchive", "-archivePath", "build/Application.xcarchive"]);
    run(export.args(&account).args(["-exportPath", "build/export", "-exportOptionsPlist", "Export.plist"]), "xcodebuild")?;
    present(&out.join("export/Application.ipa"), &delivery(project, ".ipa")?)
}

/// Ce que la machine sait construire, pour `ryflow doctor`.
pub fn doctor() {
    let line = |ok: bool, yes: String, no: &str| println!("{}", if ok { format!("✓ {yes}") } else { format!("– {no}") });
    line(FACILE.version().is_ok(), "Web : prêt".to_string(), "Web : il manque FACILE");
    let sdk = android_sdk();
    match (&sdk, found("gradle"), found("java")) {
        (Some(sdk), true, true) => println!("✓ Android : prêt ({})", sdk.display()),
        (sdk, gradle, java) => {
            let missing: Vec<&str> = [(sdk.is_some(), "le SDK d'Android (ANDROID_HOME)"), (gradle, "Gradle"), (java, "Java 17 ou plus")]
                .into_iter()
                .filter_map(|(ok, name)| (!ok).then_some(name))
                .collect();
            println!("– Android : le projet s'écrit ; pour l'APK, il manque {}", missing.join(", "));
        }
    }
    line(found("xcodebuild"), "iOS : prêt (Xcode)".to_string(), "iOS : le projet s'écrit ; pour l'application, il faut un Mac et Xcode");
}
