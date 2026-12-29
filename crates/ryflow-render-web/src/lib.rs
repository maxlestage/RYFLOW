//! Le rendu Web de RYFLOW : l'UI IR en HTML sémantique et en CSS.
//!
//! Le premier écran est écrit d'avance, ici. Une application qui réagit le
//! redessine ensuite dans le navigateur avec [`live`], le même rendu en
//! RYTHME ; un test vérifie que les deux donnent la même page.

use ryflow_core::{Backdrop, Color, DARK, Font, LIGHT, Palette, Style};
use ryflow_ui_ir::{Document, Kind, Node, Value};
use std::collections::BTreeSet;
use std::fmt::Write;

const STYLE: &str = include_str!("style.css");

/// Le même rendu en RYTHME, pour le navigateur : `ecran(vue actuel)` donne la vue
/// d'un îlot de FACILE, dont chaque message est `[action valeur]`, et `[:lien ()]` pour un lien touché.
const LIVE: &str = include_str!("live.ry");
/// Ce que l'application demande au rendu en RYTHME ; le reste n'est là que pour servir ceux-ci.
pub const LIVE_ENTRIES: [&str; 5] = ["ecran", "lire", "ecrire", "sure", "fenetre"];

/// Le même rendu en RYTHME, sans les composants que l'application ne montre jamais ;
/// tous si l'on ne sait pas lesquels.
pub fn live(kinds: Option<&BTreeSet<&'static str>>) -> String {
    let Some(kinds) = kinds else { return LIVE.to_string() };
    // Dans `_composant`, chaque composant commence une ligne : `    "row" -> …`.
    let kind = |line: &str| -> Option<Option<&'static str>> {
        if line.starts_with("    _ ->") {
            return Some(None);
        }
        let name = line.strip_prefix("    \"")?.split_once("\" ->")?.0;
        Kind::ALL.iter().map(|k| k.spec().name).find(|n| *n == name).map(Some)
    };
    let (mut inside, mut keep) = (false, true);
    let mut out = String::with_capacity(LIVE.len());
    for line in LIVE.lines() {
        if line.starts_with("fn ") {
            (inside, keep) = (line.starts_with("fn _composant("), true);
        } else if let Some(kind) = inside.then(|| kind(line)).flatten() {
            keep = kind.is_none_or(|k| kinds.contains(k));
        }
        if keep {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// Ce qui rend une page vivante, à côté d'elle.
#[derive(Debug, Clone, Copy)]
pub struct Live<'a> {
    /// L'adresse du programme RYTHME.
    pub program: &'a str,
    /// L'adresse du script de FACILE.
    pub script: &'a str,
    /// L'adresse de son moteur, pour le demander tout de suite ; rien pour attendre.
    pub engine: Option<&'a str>,
    /// L'adresse de ce qui courbe le fond sous le verre, s'il y en a.
    pub glass: Option<&'a str>,
    /// A-t-elle plusieurs écrans ? Leur adresse suit alors un `#`, que tout
    /// hébergement laisse au navigateur.
    pub screens: bool,
}

/// Ce qui garde l'application sur l'appareil, et l'installe.
#[derive(Debug, Clone, Copy)]
pub struct Kept<'a> {
    /// L'adresse du manifeste Web.
    pub manifest: &'a str,
    /// L'adresse du script qui la garde.
    pub script: &'a str,
    /// L'adresse de son icône.
    pub icon: Option<&'a str>,
}

/// Ce qui entoure l'écran.
#[derive(Debug, Clone)]
pub struct Page<'a> {
    /// Le titre de la page.
    pub title: &'a str,
    /// Ce qu'elle fait, en une phrase, ou rien.
    pub description: &'a str,
    /// Son adresse sur le Web, ou rien.
    pub site: &'a str,
    /// Le code de sa langue.
    pub language: &'a str,
    /// `light`, `dark`, ou rien pour suivre l'appareil.
    pub theme: Option<&'a str>,
    /// `light` ou `dark`, quand c'est l'application qui le choisit.
    pub mode: Option<&'a str>,
    /// La couleur choisie dans l'application, une de `style.accents`.
    pub accent: Option<&'a str>,
    /// L'application choisit-elle son verre ? Sinon, c'est `style.glass`.
    pub glass: Option<bool>,
    /// Ses couleurs, ses arrondis et sa police.
    pub style: Style,
    /// Les autres serveurs à qui elle parle.
    pub servers: &'a [String],
    /// Rien pour une application qui ne réagit pas : elle n'a aucun script.
    pub live: Option<Live<'a>>,
    /// Rien pour une application qui a besoin du réseau.
    pub kept: Option<Kept<'a>>,
}

/// Une page HTML entière.
pub fn page(document: &Document, page: &Page<'_>) -> String {
    let mut body = String::new();
    let mut writer = Writer {
        out: &mut body,
        titled: false,
        inputs: 0,
        begun: false,
        screens: page.live.is_some_and(|l| l.screens),
        mode: page.mode,
        accent: page.accent,
        plain: page.glass == Some(false),
    };
    writer.node(document.root());
    let script = match &page.live {
        Some(live) => {
            body = format!(
                "<facile-island data-component=\"app\" data-src=\"{}\" data-props=\"{{}}\">{body}</facile-island>",
                escape(live.program)
            );
            let early: String = live.engine.map_or(String::new(), |engine| {
                [live.program, engine].map(|a| format!("\n<link rel=\"preload\" as=\"fetch\" crossorigin href=\"{}\">", escape(a))).concat()
            });
            let glass = live.glass.map_or(String::new(), |g| format!("\n<script defer src=\"{}\"></script>", escape(g)));
            format!("\n<script type=\"module\" src=\"{}\"></script>{glass}{early}", escape(live.script))
        }
        None => String::new(),
    };
    let kept = page.kept.map_or(String::new(), |k| {
        let icon = k.icon.map(|i| format!("\n<link rel=\"icon\" href=\"{0}\">\n<link rel=\"apple-touch-icon\" href=\"{0}\">", escape(i)));
        format!(
            "\n<link rel=\"manifest\" href=\"{}\">{}\n<script type=\"module\" src=\"{}\"></script>",
            escape(k.manifest),
            icon.unwrap_or_default(),
            escape(k.script)
        )
    });
    let theme = page.theme.map(|t| format!(" data-theme=\"{}\"", escape(t))).unwrap_or_default();
    let plain = if page.glass.is_none() && page.style.glass == Some(false) { " data-glass=\"false\"" } else { "" };
    format!(
        "<!doctype html>\n<html lang=\"{}\"{theme}{plain}>\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1, viewport-fit=cover\">\n<meta http-equiv=\"content-security-policy\" content=\"{}\">\n<title>{}</title>{}\n<style>\n{}{}</style>{script}{kept}\n</head>\n<body>\n<main>\n{body}\n</main>\n</body>\n</html>\n",
        escape(page.language),
        policy(page.servers),
        escape(page.title),
        about(page),
        colors(&page.style),
        sheet(&page.style),
    )
}

/// Ce que lisent les moteurs de recherche, et ceux qui montrent un lien partagé.
fn about(page: &Page<'_>) -> String {
    let meta = |name: &str, text: &str| {
        let kind = if name.starts_with("og:") { "property" } else { "name" };
        if text.is_empty() { String::new() } else { format!("\n<meta {kind}=\"{name}\" content=\"{}\">", escape(text)) }
    };
    let icon = page.kept.and_then(|k| k.icon).filter(|_| !page.site.is_empty()).map(|i| format!("{}{i}", page.site)).unwrap_or_default();
    let mut text = [
        ("description", page.description),
        ("og:title", page.title),
        ("og:type", "website"),
        ("og:description", page.description),
        ("og:url", page.site),
        ("og:image", &icon),
    ]
    .map(|(name, text)| meta(name, text))
    .concat();
    if !page.site.is_empty() {
        text.push_str(&format!("\n<link rel=\"canonical\" href=\"{}\">", escape(page.site)));
    }
    text
}

/// Ce que la page a le droit de charger : elle-même, des images, des vidéos et des sons en https, et
/// les serveurs déclarés. `style=` sert aux réglages des composants.
fn policy(servers: &[String]) -> String {
    let servers: String = servers.iter().map(|s| format!(" https://{}", escape(s))).collect();
    format!(
        "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'unsafe-inline'; img-src 'self' https: data:; media-src 'self' https: data:; font-src 'self'; connect-src 'self'{servers}; manifest-src 'self'; worker-src 'self'; base-uri 'none'; form-action 'none'"
    )
}

/// Les couleurs d'un dessin qui suivent le thème.
const INKS: [(&str, &str); 6] = [
    ("text", "var(--encre)"),
    ("soft", "var(--doux)"),
    ("accent", "var(--accent)"),
    ("success", "var(--reussi)"),
    ("warning", "var(--alerte)"),
    ("danger", "var(--faute)"),
];

/// Un nombre d'un dessin, au centième.
fn round(value: &Value) -> f64 {
    (value.as_number().unwrap_or_default() * 100.0).round() / 100.0 + 0.0
}

/// Les points d'une forme, comme SVG les écrit.
fn corners(points: &Value) -> String {
    let Value::List(all) = points else { return String::new() };
    let pairs = all.iter().filter_map(|p| if let Value::List(xy) = p { Some(xy) } else { None });
    pairs.map(|xy| xy.iter().map(|n| round(n).to_string()).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join(" ")
}

/// Une ligne souple par ces points, fermée ou non. Entre deux points, elle part et
/// arrive dans la direction de leurs voisins.
fn smooth(points: &Value, closed: bool) -> String {
    let Value::List(all) = points else { return String::new() };
    let number = |v: Option<&Value>| v.and_then(Value::as_number).unwrap_or_default();
    let all: Vec<[f64; 2]> =
        all.iter().filter_map(|p| if let Value::List(xy) = p { Some([number(xy.first()), number(xy.get(1))]) } else { None }).collect();
    let count = all.len();
    let at = |i: usize| all[if closed { i % count } else { i.min(count - 1) }];
    let pair = |[x, y]: [f64; 2]| format!("{},{}", round(&x.into()), round(&y.into()));
    let mut path = all.first().map_or(String::new(), |p| format!("M{}", pair(*p)));
    for i in 0..if closed { count } else { count.saturating_sub(1) } {
        let before = if i > 0 {
            at(i - 1)
        } else if closed {
            at(count - 1)
        } else {
            at(0)
        };
        let (from, to, after) = (at(i), at(i + 1), at(i + 2));
        let near = |k: usize| from[k] + (to[k] - before[k]) / 6.0;
        let far = |k: usize| to[k] - (after[k] - from[k]) / 6.0;
        path.push_str(&format!(" C{} {} {}", pair([near(0), near(1)]), pair([far(0), far(1)]), pair(to)));
    }
    if closed { path + "Z" } else { path }
}

/// Une couleur du thème, ou celle qui est écrite.
fn ink(color: &Value) -> &str {
    color.as_text().map_or("", |name| INKS.iter().find(|(ink, _)| *ink == name).map_or(name, |(_, css)| css))
}

/// Les formes du fond. Elles restent en place : c'est l'écran qui glisse dessus.
const BACKDROP: &str = "body::before{content:\"\";position:fixed;z-index:-1;inset:0 0 auto;height:100lvh;pointer-events:none;background:radial-gradient(circle max(8rem,18vmax) at 4% 16%,var(--teinte-1) 99%,transparent),radial-gradient(circle max(10rem,24vmax) at 100% 48%,var(--teinte-2) 99%,transparent),radial-gradient(circle max(9rem,20vmax) at 16% 88%,var(--teinte-3) 99%,transparent)}\n@media (prefers-reduced-transparency:reduce),(prefers-contrast:more),(forced-colors:active){body::before{content:none}}\n:root:has([data-mode=contrast]) body::before{content:none}\n";

/// Toute la feuille de style d'une application, pour ce thème.
pub fn stylesheet(style: &Style) -> String {
    format!("{}{}", colors(style), sheet(style))
}

/// Les styles des composants. Un verre qui ne dit ni sa matière ni son ombre suit ici les
/// règles de celles du projet : ses attributs restent ceux que l'application a écrits.
fn sheet(style: &Style) -> String {
    let given = |sheet: String, name: &str, value: &str| {
        let written = format!("[data-{name}={value}]");
        sheet.replace(&written, &format!(":is({written},:not([data-{name}]))"))
    };
    let mut sheet = STYLE.to_string();
    if let Some(material) = style.material {
        sheet = given(sheet, "material", material.name());
    }
    if let Some(shadow) = style.shadow {
        sheet = given(sheet, "shadow", shadow.name());
    }
    sheet
}

/// Les couleurs, les arrondis, la police, la taille des textes et les espaces, en CSS.
fn colors(style: &Style) -> String {
    let font = match style.font {
        Font::System => "system-ui,sans-serif",
        Font::Rounded => "ui-rounded,\"SF Pro Rounded\",\"Arial Rounded MT Bold\",system-ui,sans-serif",
        Font::Serif => "ui-serif,\"New York\",Georgia,serif",
        Font::Mono => "ui-monospace,\"SF Mono\",Menlo,Consolas,monospace",
    };
    let size = style.text.map_or(String::new(), |n| format!(";font-size:{n}%"));
    let colorful = style.backdrop == Backdrop::Color;
    let set = |p: &Palette, line: &str| {
        let t = p.text;
        // Un reflet blanc sous un texte clair le rendrait illisible : il reste faible.
        let shine = if t.contrast(Color { red: 255, green: 255, blue: 255 }) > 4.5 { ".5" } else { ".1" };
        let (fault, night) =
            if shine == ".5" { ("#a3123a;--reussi:#0b5d33;--alerte:#7a4300", 0) } else { ("#ffb3c1;--reussi:#8fe3b0;--alerte:#ffcf8a", 1) };
        let [one, two, three] = p.tints();
        let tints = if colorful { format!(";--teinte-1:{one};--teinte-2:{two};--teinte-3:{three}") } else { String::new() };
        format!(
            "--fond:{};--encre:{t};--doux:{};--surface:{};--trait:rgb({} {} {}/{line});--accent:{};--sur-accent:{};--eclat:{shine};--faute:{fault};--nuit:{night}{tints}",
            p.background, p.muted, p.surface, t.red, t.green, t.blue, p.accent, p.on_accent
        )
    };
    let (day, night) = (style.light.palette(LIGHT), style.dark.palette(DARK));
    let (light, dark) = (set(&day, ".16"), set(&night, ".2"));
    // Le contraste choisi dans l'application suit encore le jour ou la nuit de l'appareil.
    let sharp = set(&day.contrasted(false), "1");
    let sharp_night = set(&night.contrasted(true), "1");
    // Chaque couleur que l'on peut choisir, déjà lisible en clair, en sombre et en contraste.
    let some = |p: &Palette| {
        let [one, two, three] = p.tints();
        let tints = if colorful { format!(";--teinte-1:{one};--teinte-2:{two};--teinte-3:{three}") } else { String::new() };
        format!("--accent:{};--sur-accent:{}{tints}", p.accent, p.on_accent)
    };
    let accents: String = style
        .accents
        .iter()
        .map(|(name, color)| {
            let (day, night) = (day.accented(*color), night.accented(*color));
            let (light, dark, sharp, sharp_night) =
                (some(&day), some(&night), some(&day.contrasted(false)), some(&night.contrasted(true)));
            let on = format!(":has([data-accent={name}])");
            format!(
                ":root{on}{{{light}}}\n@media (prefers-color-scheme:dark){{:root:not([data-theme=light],:has([data-mode=light])){on}{{{dark}}}}}\n:root[data-theme=dark]{on},:root:has([data-mode=dark]){on}{{{dark}}}\n:root:has([data-mode=contrast]){on}{{{sharp}}}\n@media (prefers-color-scheme:dark){{:root:has([data-mode=contrast]){on}{{{sharp_night}}}}}\n"
            )
        })
        .collect();
    format!(
        ":root{{{light};--coin:{};--air:{};--police:{font}{size}}}\n@media (prefers-color-scheme:dark){{:root:not([data-theme=light],:has([data-mode=light])){{{dark}}}}}\n:root[data-theme=dark],:root:has([data-mode=dark]){{{dark}}}\n:root:has([data-mode=contrast]){{{sharp}}}\n@media (prefers-color-scheme:dark){{:root:has([data-mode=contrast]){{{sharp_night}}}}}\n{accents}{}",
        style.radius.unwrap_or(32),
        f32::from(style.spacing.unwrap_or(100)) / 100.0,
        if colorful { BACKDROP } else { "" }
    )
}

/// Un texte sans danger dans du HTML, entre balises comme entre guillemets.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

struct Writer<'a> {
    out: &'a mut String,
    titled: bool,
    inputs: usize,
    screens: bool,
    /// Le premier composant est-il déjà commencé ?
    begun: bool,
    /// Pour le premier composant seulement.
    mode: Option<&'a str>,
    accent: Option<&'a str>,
    /// Sans verre.
    plain: bool,
}

impl Writer<'_> {
    fn node(&mut self, n: &Node) {
        let mut more = attributes(n);
        if let Some(mode) = self.mode.take() {
            let _ = write!(more, " data-mode=\"{}\"", escape(mode));
        }
        if let Some(accent) = self.accent.take() {
            let _ = write!(more, " data-accent=\"{}\"", escape(accent));
        }
        if std::mem::take(&mut self.plain) {
            more.push_str(" data-glass=\"false\"");
        }
        let text = |name: &str| escape(n.text(name));
        // Derrière une fenêtre, l'écran ne répond plus.
        let behind = !std::mem::replace(&mut self.begun, true) && n.dialog().is_some();
        match n.kind {
            _ if behind => self.behind(n, &more),
            Kind::Column => self.container("r-column", n, &more),
            Kind::Row => self.container("r-row", n, &more),
            Kind::Stack => self.container("r-stack", n, &more),
            Kind::Grid => self.container("r-grid", n, &more),
            Kind::Scroll => {
                let label = format!(" role=\"group\" aria-label=\"{}\" tabindex=\"0\"{more}", text("label"));
                self.container("r-scroll", n, &label);
            }
            Kind::GlassCard => self.container("r-glass", n, &more),
            Kind::NavBar => {
                let back = n.children.first().is_some_and(|c| c.kind == Kind::Link && c.text("icon") == "back");
                let (left, right) = n.children.split_at(usize::from(back));
                self.titled = true;
                self.put(&format!("<header class=\"r-nav\"{more}>"));
                left.iter().for_each(|c| self.node(c));
                self.put(&format!("<h1 tabindex=\"-1\">{}</h1>", text("title")));
                right.iter().for_each(|c| self.node(c));
                self.put("</header>");
            }
            Kind::TabBar => {
                self.put(&format!("<nav class=\"r-tabs\"{more}>"));
                n.children.iter().for_each(|c| self.node(c));
                self.put("</nav>");
            }
            Kind::Heading => {
                // Un seul titre principal par page : le premier.
                // Il reçoit le focus à l'arrivée sur un écran, pour les lecteurs d'écran.
                let first = !std::mem::replace(&mut self.titled, true);
                let (tag, focus) = if first { ("h1", " tabindex=\"-1\"") } else { ("h2", "") };
                self.put(&format!("<{tag}{focus}{more}>{}</{tag}>", text("text")));
            }
            Kind::Paragraph => self.put(&format!("<p{more}>{}</p>", text("text"))),
            Kind::RichText => {
                self.put(&format!("<p class=\"r-text\"{more}>"));
                n.children.iter().for_each(|c| self.node(c));
                self.put("</p>");
            }
            Kind::Span => {
                let tag = match n.text("style") {
                    "strong" => "strong",
                    "emphasis" => "em",
                    "mark" => "mark",
                    "code" => "code",
                    "strike" => "s",
                    _ => "span",
                };
                self.put(&format!("<{tag}{more}>{}</{tag}>", text("text")));
            }
            Kind::Badge => self.put(&format!("<span class=\"r-badge\"{more}>{}</span>", text("text"))),
            Kind::Avatar if n.props.contains_key("source") => {
                self.put(&format!("<img class=\"r-avatar\" src=\"{}\" alt=\"{}\"{more}>", text("source"), text("name")));
            }
            Kind::Avatar => {
                // La première lettre du premier mot et du dernier ; les styles les mettent en capitales.
                let words: Vec<&str> = n.text("name").split(' ').filter(|w| !w.is_empty()).collect();
                let last = if words.len() > 1 { words.last() } else { None };
                let letters: String = words.first().into_iter().chain(last).filter_map(|w| w.chars().next()).collect();
                self.put(&format!("<span class=\"r-avatar\" role=\"img\" aria-label=\"{}\"{more}>{}</span>", text("name"), escape(&letters)));
            }
            Kind::Button => self.put(&format!("<button type=\"button\"{more}{}>{}</button>", disabled(n), text("label"))),
            Kind::Link => {
                let inside = self.screens && n.text("to").starts_with('/');
                let mark = if inside { "#" } else { "" };
                // Le premier écran est à l'adresse `/`.
                let current = if inside && n.text("to").chars().all(|c| c == '/') { " aria-current=\"page\"" } else { "" };
                self.put(&format!("<a href=\"{mark}{}\"{current}{more}>{}</a>", text("to"), text("label")));
            }
            Kind::Image => self.put(&format!("<img src=\"{}\" alt=\"{}\"{more}>", text("source"), text("description"))),
            // Rien ne part tout seul : ni le son, ni le téléchargement.
            Kind::Video => {
                let poster = if n.props.contains_key("poster") { format!(" poster=\"{}\"", text("poster")) } else { String::new() };
                self.put(&format!(
                    "<video src=\"{}\"{poster} aria-label=\"{}\" controls playsinline preload=\"metadata\"{more}></video>",
                    text("source"),
                    text("description")
                ));
            }
            Kind::Audio => self.put(&format!(
                "<div class=\"r-audio\"{more}><span>{0}</span><audio src=\"{1}\" aria-label=\"{0}\" controls preload=\"metadata\"></audio></div>",
                text("label"),
                text("source")
            )),
            Kind::Field => {
                let name = self.name(n);
                let field = self.field(n, &name, &more);
                self.put(&if n.events.contains_key("submit") { format!("<form>{field}</form>") } else { field });
            }
            Kind::Toggle => {
                let on = if n.props.get("on") == Some(&Value::Bool(true)) { " checked" } else { "" };
                self.put(&format!(
                    "<label class=\"r-toggle\">{}<input type=\"checkbox\" role=\"switch\"{on}{more}{}></label>",
                    text("label"),
                    disabled(n)
                ));
            }
            Kind::Choice => self.choice(n, &more),
            Kind::Slider => {
                let name = self.name(n);
                let number = |prop: &str| n.number(prop).unwrap_or_default();
                let part = round(&((number("value") - number("low")) * 100.0 / (number("high") - number("low"))).into());
                let step = n.number("step").map_or(String::new(), |s| format!(" step=\"{s}\""));
                self.put(&format!(
                    "<label class=\"r-slider\"><span>{}<output aria-hidden=\"true\">{value}</output></span><input name=\"{name}\" type=\"range\" min=\"{}\" max=\"{}\"{step} value=\"{value}\" style=\"--part:{part}\"{more}{}></label>",
                    text("label"),
                    number("low"),
                    number("high"),
                    disabled(n),
                    value = number("value")
                ));
            }
            Kind::Progress => match n.number("value") {
                Some(value) => self.put(&format!(
                    "<label class=\"r-progress\"{more}>{}<progress max=\"1\" value=\"{value}\"></progress></label>",
                    text("label")
                )),
                None => self.put(&format!(
                    "<div class=\"r-progress\" role=\"progressbar\" aria-label=\"{0}\"{more}>{0}<i></i></div>",
                    text("label")
                )),
            },
            Kind::Chart => {
                let points = n.points();
                let most = points.iter().fold(0.0, |most: f64, (_, number)| most.max(*number));
                self.put(&format!("<figure class=\"r-chart\"{more}><figcaption>{}</figcaption><ul role=\"list\">", text("label")));
                for (name, number) in points {
                    // En millièmes de la plus longue barre.
                    let part = if most > 0.0 { (number * 1000.0 / most).floor() } else { 0.0 };
                    self.put(&format!("<li style=\"--part:{part}\"><span>{}</span><i></i><b>{number}</b></li>", escape(name)));
                }
                self.put("</ul></figure>");
            }
            Kind::Table => self.table(n, &more),
            Kind::Drawing => self.drawing(n, &more),
            Kind::Collection => {
                // Une vignette que rien n'écoute n'est pas un bouton.
                let (open, close) = if n.events.is_empty() { ("<div>", "</div>") } else { ("<button type=\"button\">", "</button>") };
                self.put(&format!("<ul class=\"r-collection\" role=\"list\" aria-label=\"{}\"{more}>", text("label")));
                for [_, title, words, image] in n.items() {
                    self.put(&format!("<li>{open}"));
                    if !image.is_empty() {
                        self.put(&format!("<img src=\"{}\" alt=\"\">", escape(image)));
                    }
                    self.put(&format!("<b>{}</b>", escape(title)));
                    if !words.is_empty() {
                        self.put(&format!("<span>{}</span>", escape(words)));
                    }
                    self.put(&format!("{close}</li>"));
                }
                self.put("</ul>");
            }
            Kind::Menu => {
                let name = self.name(n);
                self.put(&format!(
                    "<div class=\"r-menu\"><button type=\"button\" popovertarget=\"{name}_menu\"{more}{}>{label}</button><div id=\"{name}_menu\" popover=\"auto\" role=\"group\" aria-label=\"{label}\"><button type=\"button\" class=\"r-dehors\" popovertarget=\"{name}_menu\" popovertargetaction=\"hide\" aria-label=\"{label}\" tabindex=\"-1\"></button><div>",
                    disabled(n),
                    label = text("label")
                ));
                for (_, action) in n.answers() {
                    self.put(&format!(
                        "<button type=\"button\" popovertarget=\"{name}_menu\" popovertargetaction=\"hide\">{}</button>",
                        escape(action)
                    ));
                }
                self.put("</div></div></div>");
            }
            Kind::Popover => {
                let name = self.name(n);
                self.put(&format!(
                    "<div class=\"r-menu r-bulle\"><button type=\"button\" popovertarget=\"{name}_bulle\"{more}{}>{label}</button><div id=\"{name}_bulle\" popover=\"auto\" role=\"group\" aria-label=\"{label}\"><button type=\"button\" class=\"r-dehors\" popovertarget=\"{name}_bulle\" popovertargetaction=\"hide\" aria-label=\"{label}\" tabindex=\"-1\"></button><div><div class=\"r-column\">",
                    disabled(n),
                    label = text("label")
                ));
                n.children.iter().for_each(|c| self.node(c));
                self.put("</div></div></div></div>");
            }
            Kind::List => {
                self.put(&format!("<ul class=\"r-list\" role=\"list\"{more}>"));
                for child in &n.children {
                    self.put("<li>");
                    self.node(child);
                    self.put("</li>");
                }
                self.put("</ul>");
            }
            // Le navigateur fait glisser la ligne lui-même ; ses boutons restent atteignables au clavier.
            Kind::Swipe => {
                self.put(&format!("<div class=\"r-swipe\"{more}><div>"));
                n.children.iter().take(1).for_each(|c| self.node(c));
                self.put("</div><div>");
                n.children.iter().skip(1).for_each(|c| self.node(c));
                self.put("</div></div>");
            }
            Kind::Refresh | Kind::More => {
                let class = if n.kind == Kind::More { "r-more" } else { "r-refresh" };
                let busy = if n.props.get("busy") == Some(&Value::Bool(true)) { " aria-busy=\"true\"" } else { "" };
                self.put(&format!("<button type=\"button\" class=\"{class}\"{more}{busy}><span>{}</span></button>", text("label")));
            }
            // Un message : un lecteur d'écran le lit sans quitter ce qu'il lisait. Le toucher l'ôte.
            Kind::Toast => {
                self.put(&format!("<div class=\"r-toast\" role=\"status\"><button type=\"button\"{more}>{}</button></div>", text("text")));
            }
            Kind::Dialog => {
                self.put(&format!(
                    "<div class=\"r-voile\"{1}><div class=\"r-dehors\"></div><div class=\"r-dialog\" role=\"dialog\" aria-modal=\"true\" aria-label=\"{0}\" tabindex=\"-1\"{more}><h2>{0}</h2>",
                    text("title"),
                    // Une fenêtre qui se ferme se tire aussi vers le bas.
                    if n.events.contains_key("close") { " data-ferme=\"true\"" } else { "" }
                ));
                n.children.iter().for_each(|c| self.node(c));
                self.put("</div></div>");
            }
        }
    }

    /// Un champ, puis ce qui l'explique ou ce qui n'y va pas.
    fn field(&self, n: &Node, name: &str, more: &str) -> String {
        let value = escape(n.text("value"));
        let (label, kind) = (escape(n.text("label")), n.text("kind"));
        let given = if n.props.contains_key("value") { format!(" value=\"{value}\"") } else { String::new() };
        let error = !n.text("error").is_empty();
        let note = if error { escape(n.text("error")) } else { escape(n.text("hint")) };
        let mut state = if note.is_empty() { String::new() } else { format!(" aria-describedby=\"{name}_aide\"") };
        state.push_str(if error { " aria-invalid=\"true\"" } else { "" });
        state.push_str(disabled(n));
        let settings = FIELDS.iter().find(|(name, _)| *name == kind).map(|(_, settings)| *settings).unwrap_or_default();
        let input = if ["long", "code"].contains(&kind) {
            format!("<textarea name=\"{name}\"{settings}{given}{more}{state}>{value}</textarea>")
        } else {
            format!("<input name=\"{name}\"{settings}{given}{more}{state}>")
        };
        let role = if error { " role=\"alert\"" } else { "" };
        let note = if note.is_empty() { note } else { format!("<p id=\"{name}_aide\"{role}>{note}</p>") };
        format!("<div class=\"r-field\"><label>{label}{input}</label>{note}</div>")
    }

    /// Jusqu'à cinq réponses, toutes visibles ; au-delà, un menu.
    fn choice(&mut self, n: &Node, more: &str) {
        let name = self.name(n);
        let (label, chosen, answers) = (escape(n.text("label")), n.text("value"), n.answers());
        if answers.len() > 5 {
            self.put(&format!("<label>{label}<select name=\"{name}\"{more}{}>", disabled(n)));
            if !answers.iter().any(|(value, _)| *value == chosen) {
                self.put("<option value=\"\" selected disabled></option>");
            }
            for (value, text) in answers {
                let on = if value == chosen { " selected" } else { "" };
                self.put(&format!("<option value=\"{}\"{on}>{}</option>", escape(value), escape(text)));
            }
            self.put("</select></label>");
        } else {
            self.put(&format!("<fieldset class=\"r-choice\"{more}{}><legend>{label}</legend><div>", disabled(n)));
            for (value, text) in answers {
                let on = if value == chosen { " checked" } else { "" };
                self.put(&format!("<label><input type=\"radio\" name=\"{name}\" value=\"{}\"{on}>{}</label>", escape(value), escape(text)));
            }
            self.put("</div></fieldset>");
        }
    }

    /// Un dessin, en SVG : net à toutes les tailles.
    fn drawing(&mut self, n: &Node, more: &str) {
        let side = |name| round(&n.number(name).unwrap_or_default().into());
        self.put(&format!(
            "<svg class=\"r-drawing\" viewBox=\"0 0 {} {}\" role=\"img\" aria-label=\"{}\"{more}>",
            side("width"),
            side("height"),
            escape(n.text("description"))
        ));
        let name = self.name(n);
        let Some(Value::List(shapes)) = n.props.get("shapes") else { return self.put("</svg>") };
        for (i, shape) in shapes.iter().enumerate() {
            let Value::List(parts) = shape else { continue };
            let [Value::Text(kind), rest @ .., color] = &parts[..] else { continue };
            let mut fade = String::new();
            let color = match color {
                Value::List(parts) => {
                    let [_, from, to, way] = &parts[..] else { continue };
                    let (x, y) = if way.as_text() == Some("right") { (1, 0) } else { (0, 1) };
                    fade = format!(
                        "<linearGradient id=\"{name}_d{i}\" x2=\"{x}\" y2=\"{y}\"><stop offset=\"0\" style=\"stop-color:{}\"></stop><stop offset=\"1\" style=\"stop-color:{}\"></stop></linearGradient>",
                        ink(from),
                        ink(to)
                    );
                    format!("url(#{name}_d{i})")
                }
                _ => ink(color).to_string(),
            };
            self.put(&fade);
            self.put(&match (kind.as_str(), rest) {
                ("disc", [x, y, r]) => {
                    format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\" style=\"fill:{color}\"></circle>", round(x), round(y), round(r))
                }
                ("box", [x, y, w, h]) => format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" style=\"fill:{color}\"></rect>",
                    round(x),
                    round(y),
                    round(w),
                    round(h)
                ),
                ("stroke", [points, width]) => format!(
                    "<polyline points=\"{}\" stroke-width=\"{}\" style=\"stroke:{color}\"></polyline>",
                    corners(points),
                    round(width)
                ),
                ("curve", [points, width]) => format!(
                    "<path class=\"r-trait\" d=\"{}\" stroke-width=\"{}\" style=\"stroke:{color}\"></path>",
                    smooth(points, false),
                    round(width)
                ),
                ("blob", [points]) => format!("<path d=\"{}\" style=\"fill:{color}\"></path>", smooth(points, true)),
                ("polygon", [points]) => format!("<polygon points=\"{}\" style=\"fill:{color}\"></polygon>", corners(points)),
                _ => continue,
            });
        }
        self.put("</svg>");
    }

    /// Un tableau, qui glisse sur le côté quand il est plus large que l'écran.
    fn table(&mut self, n: &Node, more: &str) {
        let (label, rows) = (escape(n.text("label")), n.rows());
        self.put(&format!(
            "<div class=\"r-table\" role=\"group\" aria-label=\"{label}\" tabindex=\"0\"{more}><table><caption>{label}</caption><thead>"
        ));
        let is_text = |v: &Value| matches!(v, Value::Text(_));
        for (i, row) in rows.iter().enumerate() {
            self.put(if i == 1 { "</thead><tbody><tr>" } else { "<tr>" });
            for (j, cell) in row.iter().enumerate() {
                // Une colonne de nombres s'aligne à droite, son nom aussi.
                let right = if i == 0 { rows.get(1).is_some_and(|r| !is_text(&r[j])) } else { !is_text(cell) };
                let class = if right { " class=\"r-nombre\"" } else { "" };
                let text = cell.as_text().map_or_else(|| cell.as_number().unwrap_or_default().to_string(), escape);
                self.put(&match (i, j) {
                    (0, _) => format!("<th scope=\"col\"{class}>{text}</th>"),
                    (_, 0) => format!("<th scope=\"row\"{class}>{text}</th>"),
                    _ => format!("<td{class}>{text}</td>"),
                });
            }
            self.put("</tr>");
        }
        self.put(if rows.len() > 1 { "</tbody></table></div>" } else { "</thead></table></div>" });
    }

    /// Un premier composant sous une fenêtre : tout ce qui n'est pas elle est `inert`.
    fn behind(&mut self, n: &Node, more: &str) {
        let class = match n.kind {
            Kind::Row => "r-row",
            Kind::Stack => "r-stack",
            Kind::Grid => "r-grid",
            Kind::GlassCard => "r-glass",
            _ => "r-column",
        };
        self.put(&format!("<div class=\"{class}\"{more}>"));
        for child in &n.children {
            let start = self.out.len();
            self.node(child);
            // `escape` ne laisse aucun « > » dans un attribut.
            if let (true, Some(end)) = (child.kind != Kind::Dialog, self.out[start..].find('>')) {
                self.out.insert_str(start + end, " inert");
            }
        }
        self.put("</div>");
    }

    /// Un nom pour un champ qui n'en a pas.
    fn name(&mut self, n: &Node) -> String {
        self.inputs += 1;
        escape(&n.id.clone().unwrap_or_else(|| format!("champ_{}", self.inputs)))
    }

    fn put(&mut self, html: &str) {
        self.out.push_str(html);
    }

    fn container(&mut self, class: &str, n: &Node, more: &str) {
        self.put(&format!("<div class=\"{class}\"{more}>"));
        for child in &n.children {
            self.node(child);
        }
        self.put("</div>");
    }
}

/// Ce que chaque sorte de champ dit au clavier du téléphone. Un nombre reste un
/// texte : un vrai champ de nombre s'efface pendant qu'on y écrit « 1, ».
const FIELDS: [(&str, &str); 11] = [
    ("number", " inputmode=\"decimal\" autocomplete=\"off\""),
    ("date", " type=\"date\""),
    ("time", " type=\"time\""),
    ("email", " type=\"email\" autocomplete=\"email\""),
    ("password", " type=\"password\" autocomplete=\"current-password\""),
    ("phone", " type=\"tel\" autocomplete=\"tel\""),
    ("url", " type=\"url\" autocomplete=\"url\""),
    ("search", " type=\"search\" autocomplete=\"off\" enterkeyhint=\"search\""),
    ("name", " autocomplete=\"name\" autocapitalize=\"words\""),
    // Le code reçu par message : le téléphone le propose au-dessus du clavier.
    ("otp", " inputmode=\"numeric\" autocomplete=\"one-time-code\""),
    ("code", " class=\"r-code\" autocapitalize=\"off\" autocorrect=\"off\" autocomplete=\"off\" spellcheck=\"false\""),
];

fn disabled(n: &Node) -> &'static str {
    if n.props.get("disabled") == Some(&Value::Bool(true)) { " disabled" } else { "" }
}

/// Le nom et les réglages d'un composant.
fn attributes(n: &Node) -> String {
    let mut out = String::new();
    if let Some(id) = &n.id {
        let _ = write!(out, " id=\"{}\"", escape(id));
    }
    for name in ["align", "material", "shadow", "noise", "look", "tone", "ratio", "icon"] {
        if n.props.contains_key(name) {
            let _ = write!(out, " data-{name}=\"{}\"", escape(n.text(name)));
        }
    }
    if n.props.get("compact") == Some(&Value::Bool(true)) {
        out.push_str(" data-compact=\"true\"");
    }
    for name in ["animate", "trigger", "place"] {
        if n.props.contains_key(name) {
            let _ = write!(out, " data-{name}=\"{}\"", escape(n.text(name)));
        }
    }
    for (name, sign) in [("max_width", "large"), ("min_height", "haut")] {
        if n.props.contains_key(name) {
            let _ = write!(out, " data-{sign}=\"\"");
        }
    }
    if n.props.get("grow") == Some(&Value::Bool(true)) {
        out.push_str(" data-grow=\"\"");
    }
    let style: Vec<String> = [
        "min",
        "gap",
        "padding",
        "radius",
        "blur",
        "opacity",
        "reflection",
        "refraction",
        "dynamic_light",
        "delay",
        "duration",
        "max_width",
        "min_height",
    ]
    .iter()
    .filter_map(|name| match n.props.get(*name)? {
        Value::Bool(on) => Some(format!("--{name}:{}", u8::from(*on))),
        value => value.as_number().map(|v| format!("--{name}:{v}")),
    })
    .collect();
    if !style.is_empty() {
        let _ = write!(out, " style=\"{}\"", style.join(";"));
    }
    out
}
