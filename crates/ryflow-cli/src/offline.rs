//! L'application gardée sur l'appareil : elle s'ouvre hors connexion et
//! s'installe sur l'écran d'accueil.

use crate::{live, web};
use ryflow_core::{DARK, Error, LIGHT, Orientation, Project, Result, Theme};
use ryflow_ui_ir::Value;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::Path;

/// Le service worker, à la racine : il ne vaut que pour son dossier.
pub const WORKER: &str = "sw.js";
/// L'icône de l'application, si le projet en a une.
pub const ICON: &str = "assets/icone.png";
/// Un fichier plus gros reste sur le serveur : l'appareil n'est pas à nous.
const LARGEST: u64 = 2 * 1024 * 1024;

const REGISTER: &str = "if (\"serviceWorker\" in navigator)
  navigator.serviceWorker.register(new URL(\"../sw.js\", import.meta.url), { updateViaCache: \"none\" }).catch(() => {});
";

/// Pour qui avait gardé l'application, quand elle ne se garde plus : tout s'en va.
const GONE: &str = "// Écrit par RYFLOW : cette version ne se garde pas sur l'appareil.
self.addEventListener(\"install\", () => self.skipWaiting());
self.addEventListener(\"activate\", (e) => e.waitUntil((async () => {
  const debut = \"ryflow \" + self.registration.scope + \" \";
  for (const nom of await caches.keys()) if (nom.startsWith(debut)) await caches.delete(nom);
  await self.registration.unregister();
  for (const page of await self.clients.matchAll({ type: \"window\" })) page.navigate(page.url);
})()));
";

const KEEP: &str = "// Une version se garde entière ou pas du tout : la page va toujours avec son programme.
const DEBUT = \"ryflow \" + self.registration.scope + \" \";
const CACHE = DEBUT + VERSION;
const ici = (chemin) => new URL(chemin, self.registration.scope).href;
const PAGE = ici(\"./\");
const FIXES = new Set(PROGRAMME.map(ici));
const AUTRES = new Set(FICHIERS.map(ici));

async function garder(cache, adresse) {
  // Le même fichier que la version d'avant ne se télécharge pas deux fois.
  const fixe = adresse.includes(\"?v=\");
  const reponse = (fixe && await caches.match(adresse)) || await fetch(adresse, { cache: fixe ? \"default\" : \"no-cache\" });
  if (!reponse.ok) throw new Error(adresse + \" : \" + reponse.status);
  await cache.put(adresse, reponse);
}

self.addEventListener(\"install\", (e) => e.waitUntil((async () => {
  const cache = await caches.open(CACHE);
  await Promise.all([PAGE, ...FIXES, ...AUTRES].map((adresse) => garder(cache, adresse)));
  await self.skipWaiting();
})()));

self.addEventListener(\"activate\", (e) => e.waitUntil((async () => {
  for (const nom of await caches.keys()) if (nom.startsWith(DEBUT) && nom !== CACHE) await caches.delete(nom);
  await self.clients.claim();
})()));

async function garde(adresse) {
  return (await (await caches.open(CACHE)).match(adresse)) || null;
}

async function reseau(demande, adresse) {
  const vite = new Promise((suite) => setTimeout(async () => { const g = await garde(adresse); if (g) suite(g); }, 3000));
  const neuf = fetch(demande).catch(async (raison) => { const g = await garde(adresse); if (g) return g; throw raison; });
  return Promise.race([neuf, vite]);
}

// Un lecteur de vidéo ou de son demande un fichier par morceaux.
async function morceau(demande, adresse) {
  const reponse = await garde(adresse), [, de, a] = /^bytes=(\\d+)-(\\d*)$/.exec(demande.headers.get(\"range\")) || [];
  if (!reponse || !de) return fetch(demande);
  const tout = await reponse.blob(), fin = Math.min(a ? +a : tout.size - 1, tout.size - 1);
  if (+de > fin) return fetch(demande);
  const headers = { \"content-type\": reponse.headers.get(\"content-type\") || \"\", \"content-range\": `bytes ${de}-${fin}/${tout.size}`, \"content-length\": fin - de + 1, \"accept-ranges\": \"bytes\" };
  return new Response(tout.slice(+de, fin + 1), { status: 206, headers });
}

// Une notification touchée ouvre l'application, à l'écran qu'elle donne.
self.addEventListener(\"notificationclick\", (e) => {
  e.notification.close();
  const ou = PAGE + String(e.notification.data || \"\").replace(/^(?!#\\/).*/, \"\");
  e.waitUntil((async () => {
    const [page] = await self.clients.matchAll({ type: \"window\" });
    if (!page) return self.clients.openWindow(ou);
    await page.focus();
    if (ou !== PAGE) await page.navigate(ou).catch(() => {});
  })());
});

const appareil = async (demande, adresse) => (await garde(adresse)) || fetch(demande);

self.addEventListener(\"fetch\", (e) => {
  const demande = e.request;
  if (demande.method !== \"GET\") return;
  const lieu = new URL(demande.url);
  lieu.hash = \"\";
  if (demande.headers.has(\"range\")) {
    if (AUTRES.has(lieu.href)) e.respondWith(morceau(demande, lieu.href));
  } else if (demande.mode === \"navigate\") {
    lieu.search = \"\";
    if (lieu.href === PAGE || lieu.href === ici(\"index.html\")) e.respondWith((D_ABORD ? appareil : reseau)(demande, PAGE));
  } else if (FIXES.has(lieu.href)) e.respondWith(appareil(demande, lieu.href));
  else if (AUTRES.has(lieu.href)) e.respondWith((D_ABORD ? appareil : reseau)(demande, lieu.href));
});
";

/// Ce que la page dit de l'application installée.
pub struct Files {
    /// L'adresse du manifeste Web.
    pub manifest: String,
    /// L'adresse du script qui garde l'application.
    pub script: String,
    /// L'adresse de l'icône.
    pub icon: Option<String>,
}

/// Écrit le manifeste Web et le script, avant la page qui les nomme.
pub fn prepare(project: &Project) -> Result<Files> {
    let app = &project.manifest.app;
    let style = &project.manifest.theme;
    let colors = if app.theme == Theme::Dark { style.dark.palette(DARK) } else { style.light.palette(LIGHT) };
    let text = |t: &str| Value::from(t).to_json();
    let icon = project.root().join(ICON);
    let icons = if icon.is_file() {
        format!("{{\"src\":\"../{ICON}\",\"sizes\":\"{}\",\"type\":\"image/png\"}}", size(&icon)?)
    } else {
        String::new()
    };
    let manifest = format!(
        "{{\"name\":{0},\"short_name\":{0},\"lang\":{1},\"start_url\":\"../\",\"scope\":\"../\",\"display\":\"standalone\",{3}\"background_color\":\"{2}\",\"theme_color\":\"{2}\",\"icons\":[{icons}]}}\n",
        text(&app.name),
        text(&app.language),
        colors.background,
        match app.orientation {
            Orientation::Any => "",
            Orientation::Portrait => "\"orientation\":\"portrait\",",
            Orientation::Landscape => "\"orientation\":\"landscape\",",
        },
    );
    let folder = format!("{}/{}", web::FOLDER, live::FOLDER);
    project.write(format!("{folder}/app.webmanifest"), &manifest)?;
    project.write(format!("{folder}/garde.js"), REGISTER)?;
    Ok(Files {
        manifest: live::address("app.webmanifest", manifest.as_bytes()),
        script: live::address("garde.js", REGISTER.as_bytes()),
        icon: icon.is_file().then(|| ICON.to_string()),
    })
}

/// Écrit le service worker, quand tout le reste est là. `program` : les
/// adresses de ce qui ne change qu'avec la version.
pub fn write(project: &Project, program: &[String], device_first: bool) -> Result<()> {
    let folder = project.root().join(web::FOLDER);
    let mut hasher = DefaultHasher::new();
    let mut files = Vec::new();
    let mut paths = Vec::new();
    walk(&folder, "", &mut paths)?;
    for path in &paths {
        let full = folder.join(path);
        if path == WORKER {
            continue;
        }
        path.hash(&mut hasher);
        fs::read(&full).map_err(|e| Error::io(&full, e))?.hash(&mut hasher);
        if path.starts_with("assets/") && fs::metadata(&full).is_ok_and(|m| m.len() <= LARGEST) {
            files.push(path.split('/').map(escape).collect::<Vec<_>>().join("/"));
        }
    }
    let list = |l: &[String]| format!("[{}]", l.iter().map(|t| Value::from(t.as_str()).to_json()).collect::<Vec<_>>().join(", "));
    let text = format!(
        "// Écrit par RYFLOW : garde l'application sur l'appareil.\nconst VERSION = \"{:016x}\", D_ABORD = {device_first};\nconst PROGRAMME = {};\nconst FICHIERS = {};\n{KEEP}",
        hasher.finish(),
        list(program),
        list(&files)
    );
    project.write(format!("{}/{WORKER}", web::FOLDER), &text).map(|_| ())
}

/// Écrit celui qui défait une version gardée.
pub fn remove(project: &Project) -> Result<()> {
    project.write(format!("{}/{WORKER}", web::FOLDER), GONE).map(|_| ())
}

/// Les fichiers d'un dossier, dans un ordre qui ne change pas.
fn walk(folder: &Path, before: &str, found: &mut Vec<String>) -> Result<()> {
    let mut entries: Vec<_> = fs::read_dir(folder).map_err(|e| Error::io(folder, e))?.flatten().collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = format!("{before}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() { walk(&entry.path(), &format!("{name}/"), found)? } else { found.push(name) }
    }
    Ok(())
}

/// Un nom de fichier tel qu'une adresse l'écrit.
fn escape(name: &str) -> String {
    name.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") })
        .collect()
}

/// Les dimensions d'une image PNG, comme `512x512`.
fn size(path: &Path) -> Result<String> {
    let bytes = fs::read(path).map_err(|e| Error::io(path, e))?;
    let number = |at: usize| bytes.get(at..at + 4).map(|b| b.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)));
    match (bytes.starts_with(b"\x89PNG\r\n\x1a\n"), number(16), number(20)) {
        (true, Some(width), Some(height)) if width == height && width >= 180 => Ok(format!("{width}x{height}")),
        _ => Err(Error::Invalid(format!("{ICON} : l'icône est une image PNG carrée, de 180 pixels au moins (512 de préférence)"))),
    }
}
