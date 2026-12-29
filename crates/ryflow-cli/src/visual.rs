//! `ryflow test --ecrans` : chaque écran de l'application, comparé à celui que l'on avait gardé.
//!
//! La page de chaque écran est gardée en texte, dans `tests/ecrans/`. S'il y a un navigateur
//! Chromium sur la machine, son image l'est aussi : au jour, la nuit, et sur un grand écran.

use crate::{native, web};
use ryflow_core::{Error, Project, Result};
use ryflow_render_web::Page;
use ryflow_ui_ir::Document;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Où sont les écrans gardés, dans le projet.
const KEPT: &str = "tests/ecrans";
const FRESH: &str = "build/ecrans";
/// Chaque prise : son nom, sa largeur, sa hauteur, et son thème.
const VIEWS: [(&str, u32, u32, &str); 3] = [("jour", 375, 900, "light"), ("nuit", 375, 900, "dark"), ("large", 1280, 900, "light")];
/// La part des points qui peuvent changer sans que l'écran ait changé : le lissage d'un texte.
const TOLERANCE: f64 = 0.0005;

/// Compare, ou garde ce que l'on voit maintenant.
pub fn test(project: &Project, keep: bool) -> Result<()> {
    let document = ryflow_rythme::interface(project)?;
    let tour = ryflow_rythme::tour(project, &document)?;
    let (kept, fresh) = (project.root().join(KEPT), project.root().join(FRESH));
    if fresh.exists() {
        fs::remove_dir_all(&fresh).map_err(|e| Error::io(&fresh, e))?;
    }
    fs::create_dir_all(&fresh).map_err(|e| Error::io(&fresh, e))?;
    let assets = project.root().join("assets");
    if assets.is_dir() {
        web::copy(&assets, &fresh.join("assets"))?;
    }
    let pages: Vec<(String, &Document)> = tour.pages.iter().map(|(address, d)| (slug(address), d)).collect();
    let mut names = Vec::new();
    for (name, document) in &pages {
        project.write(format!("{FRESH}/{name}.html"), &body(project, document, "light"))?;
        names.push(format!("{name}.html"));
    }
    match browser() {
        Some(browser) => names.extend(shoot(project, &browser, &fresh, &pages)?),
        None => println!("Sans Chromium, seules les pages se comparent, pas leurs images (RYFLOW_NAVIGATEUR dit où il est)."),
    }
    if keep {
        fs::create_dir_all(&kept).map_err(|e| Error::io(&kept, e))?;
        for entry in fs::read_dir(&kept).map_err(|e| Error::io(&kept, e))?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            // Un écran qui n'existe plus ne se compare plus.
            if (name.ends_with(".html") || name.ends_with(".png")) && !names.contains(&name) {
                fs::remove_file(entry.path()).map_err(|e| Error::io(entry.path(), e))?;
            }
        }
        for name in &names {
            fs::copy(fresh.join(name), kept.join(name)).map_err(|e| Error::io(kept.join(name), e))?;
        }
        println!("✓ {} écran(s) gardés dans {KEPT}", pages.len());
        return Ok(());
    }
    let mut wrong = Vec::new();
    for name in &names {
        let (before, now) = (kept.join(name), fresh.join(name));
        if !before.is_file() {
            wrong.push(format!("{name} : jamais gardé"));
        } else if name.ends_with(".png") {
            if let Some(part) = differs(&before, &now)? {
                wrong.push(format!("{name} : {:.2} % de l'image a changé ; voir {FRESH}/{name}", part * 100.0));
            }
        } else if read(&before)? != read(&now)? {
            wrong.push(format!("{name} : la page a changé"));
        }
    }
    if wrong.is_empty() {
        println!("✓ {} écran(s), {} comparaison(s) : rien n'a changé", pages.len(), names.len());
        return Ok(());
    }
    Err(Error::Program(format!("{}\nSi c'est voulu : `ryflow test --ecrans --garder`", wrong.join("\n"))))
}

fn read(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|e| Error::io(path, e))
}

/// `/tache/3` en nom de fichier ; la même adresse donne toujours le même.
fn slug(address: &str) -> String {
    let plain: String = address.trim_matches('/').chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).take(60).collect();
    if plain.is_empty() { "accueil".to_string() } else { plain }
}

/// La page d'un écran, seule : sans script, elle ne bouge pas.
fn body(project: &Project, document: &Document, theme: &str) -> String {
    let app = &project.manifest.app;
    let page = Page {
        title: &app.name,
        description: "",
        site: "",
        language: &app.language,
        theme: Some(theme),
        mode: None,
        accent: None,
        glass: None,
        style: project.manifest.theme.clone(),
        servers: &[],
        live: None,
        kept: None,
    };
    ryflow_render_web::page(document, &page)
}

/// Un navigateur Chromium, là où il est d'habitude.
fn browser() -> Option<PathBuf> {
    if let Some(chosen) = std::env::var_os("RYFLOW_NAVIGATEUR") {
        return Some(PathBuf::from(chosen)).filter(|p| p.is_file());
    }
    let named =
        ["chromium", "chromium-browser", "google-chrome", "google-chrome-stable"].into_iter().find(|n| native::found(n)).map(PathBuf::from);
    named.or_else(|| Some(PathBuf::from("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")).filter(|p| p.is_file()))
}

/// Prend l'image de chaque écran, quelques-unes à la fois.
fn shoot(project: &Project, browser: &Path, fresh: &Path, pages: &[(String, &Document)]) -> Result<Vec<String>> {
    let mut work = Vec::new();
    for (name, document) in pages {
        for (view, width, height, theme) in VIEWS {
            let page = fresh.join(format!("{name}-{view}.page.html"));
            fs::write(&page, body(project, document, theme)).map_err(|e| Error::io(&page, e))?;
            work.push((format!("{name}-{view}.png"), page, width, height));
        }
    }
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, usize::from).clamp(1, 4);
    let run = |worker: usize| -> Result<()> {
        let profile = fresh.join(format!(".navigateur-{worker}"));
        while let Some((name, page, width, height)) = work.get(next.fetch_add(1, Ordering::Relaxed)) {
            let image = fresh.join(name);
            let status = Command::new(browser)
                .args(["--headless", "--no-sandbox", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1"])
                .args(["--force-prefers-reduced-motion", "--font-render-hinting=none", "--disable-lcd-text", "--virtual-time-budget=2000"])
                .args([
                    "--disable-component-update",
                    "--disable-background-networking",
                    "--no-first-run",
                    "--host-resolver-rules=MAP * ~NOTFOUND",
                ])
                .arg(format!("--user-data-dir={}", profile.display()))
                .arg(format!("--window-size={width},{height}"))
                .arg(format!("--screenshot={}", image.display()))
                .arg(format!("file://{}", page.display()))
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            if !status.is_ok_and(|s| s.success()) || !image.is_file() {
                return Err(Error::Invalid(format!("{} n'a pas pu prendre l'image de {name}", browser.display())));
            }
        }
        Ok(())
    };
    let results: Vec<Result<()>> = std::thread::scope(|scope| {
        let run = &run;
        let handles: Vec<_> = (0..threads).map(|w| scope.spawn(move || run(w))).collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|_| Err(Error::Invalid("une image n'a pas pu être prise".to_string()))))
            .collect()
    });
    results.into_iter().collect::<Result<()>>()?;
    Ok(work.into_iter().map(|(name, ..)| name).collect())
}

/// La part des points qui ont changé, si elle compte.
fn differs(before: &Path, now: &Path) -> Result<Option<f64>> {
    let (a, b) = (points(before)?, points(now)?);
    if (a.0, a.1) != (b.0, b.1) {
        return Ok(Some(1.0));
    }
    // Un point a changé s'il se voit : huit nuances de plus ou de moins ne se voient pas.
    let step = a.2.len() / (a.0 as usize * a.1 as usize).max(1);
    let changed =
        a.2.chunks(step.max(1)).zip(b.2.chunks(step.max(1))).filter(|(x, y)| x.iter().zip(*y).any(|(p, q)| p.abs_diff(*q) > 8)).count();
    let part = changed as f64 / f64::from(a.0 * a.1);
    Ok(Some(part).filter(|p| *p > TOLERANCE))
}

fn points(path: &Path) -> Result<(u32, u32, Vec<u8>)> {
    let wrong = |e: String| Error::Invalid(format!("{} : {e}", path.display()));
    let mut reader = png::Decoder::new(std::io::Cursor::new(read(path)?)).read_info().map_err(|e| wrong(e.to_string()))?;
    let mut points = vec![0; reader.output_buffer_size().ok_or_else(|| wrong("une image trop grande".to_string()))?];
    let frame = reader.next_frame(&mut points).map_err(|e| wrong(e.to_string()))?;
    points.truncate(frame.buffer_size());
    Ok((frame.width, frame.height, points))
}
