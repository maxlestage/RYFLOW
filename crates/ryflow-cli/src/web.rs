use crate::{live, offline};
use ryflow_core::{Error, Profile, Project, Result, Theme};
use ryflow_render_web::{Kept, Live, Page};
use std::fs;
use std::path::{Path, PathBuf};

/// Le dossier de la version Web, dans le projet.
pub const FOLDER: &str = "build/web";

/// Écrit l'application Web et donne le chemin de sa page.
pub fn build(project: &Project, profile: Profile) -> Result<PathBuf> {
    if !project.manifest.targets.web {
        return Err(Error::Invalid("project.ryflow ne vise pas le Web : mettez web = true sous [targets]".to_string()));
    }
    let document = ryflow_rythme::interface(project)?;
    let app = &project.manifest.app;
    let theme = match app.theme {
        Theme::System => None,
        Theme::Light => Some("light"),
        Theme::Dark => Some("dark"),
    };
    // Le choix de l'application, s'il y en a un, passe avant celui du projet.
    let own = ryflow_rythme::own_theme(project)?;
    let theme = if own.is_some() { None } else { theme };
    let mode = own.as_deref().filter(|m| *m != "system");
    let accent = ryflow_rythme::own_accent(project)?;
    let glass = ryflow_rythme::own_glass(project)?;
    let files = live::build(project, own.is_some(), accent.is_some(), glass.is_some(), profile)?;
    let accent = accent.as_deref().filter(|a| !a.is_empty());
    let live = files.as_ref().map(|f| Live {
        program: &f.program,
        script: &f.script,
        screens: f.screens,
        engine: profile.is_offline().then_some(f.engine.as_str()),
        glass: f.glass.as_deref(),
    });
    let (style, servers) = (project.manifest.theme.clone(), project.manifest.network.servers.as_slice());
    for name in ["app.webmanifest", "garde.js"] {
        let path = project.root().join(FOLDER).join(live::FOLDER).join(name);
        if path.exists() {
            fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
        }
    }
    let offline = if profile.is_offline() { Some(offline::prepare(project)?) } else { None };
    let kept = offline.as_ref().map(|o| Kept { manifest: &o.manifest, script: &o.script, icon: o.icon.as_deref() });
    let html = ryflow_render_web::page(
        &document,
        &Page { title: &app.name, language: &app.language, theme, mode, accent, glass, style, servers, live, kept },
    );
    let assets = project.root().join(FOLDER).join("assets");
    if assets.exists() {
        fs::remove_dir_all(&assets).map_err(|e| Error::io(&assets, e))?;
    }
    let source = project.root().join("assets");
    if source.is_dir() {
        copy(&source, &assets)?;
    }
    let page = project.write(format!("{FOLDER}/index.html"), &html)?;
    match &offline {
        Some(kept) => {
            let mut program = vec![kept.script.clone()];
            program.extend(files.into_iter().flat_map(|f| [f.program, f.script, f.engine].into_iter().chain(f.glass)));
            offline::write(project, &program, profile == Profile::ReleasePerformance)?;
        }
        None => offline::remove(project)?,
    }
    Ok(page)
}

/// Copie un dossier. Les liens symboliques sont laissés : ils pourraient
/// faire sortir du projet un fichier privé.
pub fn copy(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to).map_err(|e| Error::io(to, e))?;
    for entry in fs::read_dir(from).map_err(|e| Error::io(from, e))? {
        let entry = entry.map_err(|e| Error::io(from, e))?;
        let kind = entry.file_type().map_err(|e| Error::io(entry.path(), e))?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target).map_err(|e| Error::io(entry.path(), e))?;
        }
    }
    Ok(())
}
