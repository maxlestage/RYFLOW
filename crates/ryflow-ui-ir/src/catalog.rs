use serde::{Deserialize, Serialize};

/// Les composants que RYFLOW connaît.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Des composants l'un sous l'autre.
    Column,
    /// Des composants côte à côte, qui passent à la ligne s'il le faut.
    Row,
    /// Des composants l'un sur l'autre.
    Stack,
    /// Des composants en colonnes égales, autant que la largeur en permet.
    Grid,
    /// Des composants sur une ligne, que l'on fait glisser du doigt.
    Scroll,
    /// Un panneau de verre, avec son repli opaque.
    GlassCard,
    /// Le titre d'un écran et ses actions, en haut.
    NavBar,
    /// Les écrans principaux, en bas de l'application.
    TabBar,
    /// Un titre.
    Heading,
    /// Un paragraphe.
    Paragraph,
    /// Un mot mis en valeur : un état, un nombre.
    Badge,
    /// Un bouton.
    Button,
    /// Un lien.
    Link,
    /// Une image et sa description.
    Image,
    /// Un champ de saisie et son étiquette.
    Field,
    /// Un interrupteur et son étiquette.
    Toggle,
    /// Une question et ses réponses, dont une seule est choisie.
    Choice,
    /// Un nombre que l'on règle en faisant glisser.
    Slider,
    /// Où en est un travail.
    Progress,
    /// Des nombres à comparer, en barres.
    Chart,
    /// Une vidéo, que l'on lance soi-même.
    Video,
    /// Un son, que l'on lance soi-même.
    Audio,
    /// Une personne : sa photo, ou ses initiales.
    Avatar,
    /// Un texte fait de morceaux et de liens.
    RichText,
    /// Un morceau de texte, avec son style.
    Span,
    /// Un dessin fait de formes.
    Drawing,
    /// Des textes et des nombres en lignes et en colonnes.
    Table,
    /// Des éléments en vignettes.
    Collection,
    /// Un bouton qui ouvre des actions.
    Menu,
    /// Un bouton qui montre d'autres composants.
    Popover,
    /// Des composants séparés par un trait.
    List,
    /// Une ligne que l'on fait glisser pour découvrir ce que l'on peut en faire.
    Swipe,
    /// Ce qui actualise l'écran quand on le tire vers le bas.
    Refresh,
    /// La fin d'une liste, qui demande la suite quand on y arrive.
    More,
    /// Un message qui passe, puis s'en va.
    Toast,
    /// Une fenêtre par-dessus l'écran, qui attend une réponse.
    Dialog,
}

/// Ce qu'une propriété accepte.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// Un texte d'au plus ce nombre de caractères, vide ou non.
    Text {
        /// Le plus long accepté.
        max: usize,
        /// Un texte vide est-il accepté ?
        empty: bool,
    },
    /// Une adresse : une page de l'application (`/profil`), un fichier du
    /// projet, ou une adresse https.
    Address,
    /// Une image : une adresse, ou une photo reçue de `device.photo`.
    Picture,
    /// Un son : une adresse, ou un son reçu de `device.record`.
    Sound,
    /// Un nombre entre ces deux bornes, comprises.
    Number(f64, f64),
    /// Vrai ou faux.
    Bool,
    /// Un de ces mots.
    Choice(&'static [&'static str]),
    /// Des réponses : `[["fr", "Français"], …]`, la valeur puis ce qu'on lit.
    Answers,
    /// Des éléments : `[["tarte", "Tarte", "45 minutes", "assets/tarte.webp"], …]`,
    /// la clé, le titre, puis un texte et une image, vides s'il n'y en a pas.
    Items,
    /// Des nombres et leur nom : `[["Lundi", 12], …]`.
    Points,
    /// Des formes : `["disc", 10, 10, 5, "accent"]`, `["polygon", [[0, 0], …], "#ff8800"]`…
    Shapes,
    /// Des lignes de même longueur, de textes et de nombres ; la première nomme les colonnes.
    Rows,
}

/// Une propriété d'un composant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PropSpec {
    /// Son nom.
    pub name: &'static str,
    /// Ce qu'elle accepte.
    pub shape: Shape,
    /// Doit-elle être donnée ? Les propriétés obligatoires sont, dans cet
    /// ordre, les arguments de la fonction RYTHME du composant ; celles d'un
    /// composant sans enfants suivent, au choix.
    pub required: bool,
    /// Se donne-t-elle après le composant, avec la fonction de son nom,
    /// comme `|> ui.hint("…")` ?
    pub after: bool,
}

/// Un événement d'un composant.
pub type EventSpec = &'static str;

/// Le contrat d'un composant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KindSpec {
    /// Le nom de sa fonction RYTHME.
    pub name: &'static str,
    /// Ses propriétés.
    pub props: &'static [PropSpec],
    /// Ses événements.
    pub events: &'static [EventSpec],
    /// Peut-il contenir d'autres composants ?
    pub children: bool,
}

const fn needed(name: &'static str, shape: Shape) -> PropSpec {
    PropSpec { name, shape, required: true, after: false }
}

const fn optional(name: &'static str, shape: Shape) -> PropSpec {
    PropSpec { name, shape, required: false, after: false }
}

const fn after(name: &'static str, shape: Shape) -> PropSpec {
    PropSpec { name, shape, required: false, after: true }
}

/// Une étiquette : c'est aussi ce que lit un lecteur d'écran, elle ne peut pas être vide.
const LABEL: Shape = Shape::Text { max: 200, empty: false };
const GAP: PropSpec = optional("gap", Shape::Number(0.0, 400.0));
const PADDING: PropSpec = optional("padding", Shape::Number(0.0, 400.0));
const ALIGN: PropSpec = optional("align", Shape::Choice(&["start", "center", "end", "stretch"]));
/// L'allure d'un bouton : principale ou discrète. Un lien qui en a une prend cette forme.
const LOOK: PropSpec = optional("look", Shape::Choice(&["main", "quiet"]));
/// Ce que l'on ne peut pas toucher pour le moment.
const DISABLED: PropSpec = after("disabled", Shape::Bool);
/// Les icônes, dessinées par la feuille de style.
pub const ICONS: &[&str] = &[
    "plus", "minus", "check", "close", "trash", "edit", "search", "settings", "home", "list", "star", "heart", "share", "copy", "play",
    "pause", "back", "next", "up", "down", "refresh", "download", "user", "calendar", "camera", "clock", "bell", "info", "lock", "mail",
    "sun", "moon", "more",
];
const ICON: PropSpec = after("icon", Shape::Choice(ICONS));
/// Les mouvements : ceux qui amènent un composant, ceux qui attirent l'œil, ceux qui durent.
pub const ANIMATIONS: &[&str] = &["fade", "rise", "drop", "left", "right", "zoom", "flip", "bounce", "shake", "pulse", "float", "spin"];
/// Où se met un composant dans un `stack`.
const PLACES: &[&str] = &["center", "top", "bottom", "start", "end", "top-start", "top-end", "bottom-start", "bottom-end", "fill"];
/// Ce que tout composant accepte : son mouvement, et quand il commence ; sa place
/// et sa taille dans ce qui le contient.
pub const COMMON: &[PropSpec] = &[
    after("animate", Shape::Choice(ANIMATIONS)),
    after("delay", Shape::Number(0.0, 10.0)),
    after("duration", Shape::Number(0.05, 20.0)),
    after("trigger", Shape::Choice(&["now", "view"])),
    after("place", Shape::Choice(PLACES)),
    after("max_width", Shape::Number(40.0, 2000.0)),
    after("min_height", Shape::Number(0.0, 2000.0)),
    after("grow", Shape::Bool),
];
const COMPACT: PropSpec = after("compact", Shape::Bool);
/// Le style d'un morceau de texte ; ordinaire sans rien dire.
const STYLES: &[&str] = &["strong", "emphasis", "mark", "code", "strike"];
/// Ce que contient un champ ; un texte sur une ligne sans rien dire.
const FIELDS: &[&str] = &["number", "date", "time", "email", "password", "phone", "url", "search", "long", "code", "name", "otp"];
const NOTE: Shape = Shape::Text { max: 500, empty: true };
const AMOUNT: Shape = Shape::Number(-1_000_000.0, 1_000_000.0);
/// Ce qu'un badge veut dire ; rien de particulier sans rien dire.
const TONES: &[&str] = &["accent", "success", "warning", "danger"];
/// Les proportions d'une image : la place est prise avant qu'elle arrive.
const RATIOS: &[&str] = &["1:1", "4:3", "3:4", "3:2", "2:3", "16:9", "9:16"];
const MATERIALS: &[&str] = &["clear", "frosted", "ultra", "liquid", "dynamic", "vibrant", "adaptive", "solid"];

impl Kind {
    /// Tous les composants, dans l'ordre du catalogue.
    pub const ALL: [Kind; 36] = [
        Kind::Column,
        Kind::Row,
        Kind::Stack,
        Kind::Grid,
        Kind::Scroll,
        Kind::GlassCard,
        Kind::NavBar,
        Kind::TabBar,
        Kind::Heading,
        Kind::Paragraph,
        Kind::RichText,
        Kind::Span,
        Kind::Badge,
        Kind::Avatar,
        Kind::Button,
        Kind::Link,
        Kind::Image,
        Kind::Video,
        Kind::Audio,
        Kind::Drawing,
        Kind::Field,
        Kind::Toggle,
        Kind::Choice,
        Kind::Slider,
        Kind::Progress,
        Kind::Chart,
        Kind::Table,
        Kind::Collection,
        Kind::Menu,
        Kind::Popover,
        Kind::List,
        Kind::Swipe,
        Kind::Refresh,
        Kind::More,
        Kind::Toast,
        Kind::Dialog,
    ];

    /// Le contrat de ce composant.
    pub const fn spec(self) -> KindSpec {
        const fn leaf(name: &'static str, props: &'static [PropSpec], events: &'static [EventSpec]) -> KindSpec {
            KindSpec { name, props, events, children: false }
        }
        match self {
            Kind::Column => KindSpec { name: "column", props: &[GAP, PADDING, ALIGN], events: &[], children: true },
            Kind::Row => KindSpec { name: "row", props: &[GAP, PADDING, ALIGN], events: &[], children: true },
            Kind::Stack => KindSpec { name: "stack", props: &[PADDING, ALIGN], events: &[], children: true },
            Kind::Grid => KindSpec {
                name: "grid",
                props: const { &[optional("min", Shape::Number(40.0, 1000.0)), GAP, PADDING] },
                events: &[],
                children: true,
            },
            // Une zone qui glisse se parcourt au clavier : elle a donc un nom.
            Kind::Scroll => KindSpec { name: "scroll", props: const { &[needed("label", LABEL)] }, events: &[], children: true },
            Kind::GlassCard => KindSpec {
                name: "glass_card",
                props: const {
                    &[
                        GAP,
                        PADDING,
                        optional("material", Shape::Choice(MATERIALS)),
                        optional("blur", Shape::Number(0.0, 80.0)),
                        optional("opacity", Shape::Number(0.0, 1.0)),
                        optional("radius", Shape::Number(0.0, 200.0)),
                        optional("reflection", Shape::Bool),
                        optional("refraction", Shape::Bool),
                        optional("dynamic_light", Shape::Bool),
                        optional("shadow", Shape::Choice(&["none", "soft", "deep"])),
                        optional("noise", Shape::Choice(&["none", "soft", "strong"])),
                    ]
                },
                events: &[],
                children: true,
            },
            Kind::NavBar => KindSpec { name: "nav_bar", props: const { &[needed("title", LABEL)] }, events: &[], children: true },
            Kind::TabBar => KindSpec { name: "tab_bar", props: &[], events: &[], children: true },
            Kind::Heading => leaf("heading", const { &[needed("text", LABEL)] }, &[]),
            Kind::Paragraph => leaf("paragraph", const { &[needed("text", Shape::Text { max: 10_000, empty: true })] }, &[]),
            Kind::RichText => KindSpec { name: "rich_text", props: &[], events: &[], children: true },
            Kind::Span => leaf(
                "span",
                const { &[needed("text", Shape::Text { max: 10_000, empty: true }), optional("style", Shape::Choice(STYLES))] },
                &[],
            ),
            Kind::Badge => leaf("badge", const { &[needed("text", LABEL), optional("tone", Shape::Choice(TONES))] }, &[]),
            Kind::Avatar => leaf("avatar", const { &[needed("name", LABEL), optional("source", Shape::Picture)] }, &[]),
            Kind::Button => leaf("button", const { &[needed("label", LABEL), LOOK, ICON, COMPACT, DISABLED] }, &["press"]),
            Kind::Link => leaf("link", const { &[needed("label", LABEL), needed("to", Shape::Address), LOOK, ICON, COMPACT] }, &[]),
            // Une description vide est permise : elle dit que l'image est décorative.
            Kind::Image => leaf(
                "image",
                const {
                    &[
                        needed("source", Shape::Picture),
                        needed("description", Shape::Text { max: 500, empty: true }),
                        after("ratio", Shape::Choice(RATIOS)),
                    ]
                },
                &[],
            ),
            Kind::Video => leaf(
                "video",
                const {
                    &[
                        needed("source", Shape::Address),
                        needed("description", LABEL),
                        after("poster", Shape::Picture),
                        after("ratio", Shape::Choice(RATIOS)),
                    ]
                },
                &[],
            ),
            Kind::Audio => leaf("audio", const { &[needed("label", LABEL), needed("source", Shape::Sound)] }, &[]),
            Kind::Drawing => leaf(
                "drawing",
                const {
                    &[
                        needed("description", LABEL),
                        needed("width", Shape::Number(1.0, 10_000.0)),
                        needed("height", Shape::Number(1.0, 10_000.0)),
                        needed("shapes", Shape::Shapes),
                    ]
                },
                &[],
            ),
            Kind::Field => leaf(
                "field",
                const {
                    &[
                        needed("label", LABEL),
                        optional("value", Shape::Text { max: 10_000, empty: true }),
                        after("kind", Shape::Choice(FIELDS)),
                        after("hint", NOTE),
                        after("error", NOTE),
                        DISABLED,
                    ]
                },
                &["change", "submit"],
            ),
            Kind::Toggle => leaf("toggle", const { &[needed("label", LABEL), needed("on", Shape::Bool), DISABLED] }, &["change"]),
            Kind::Choice => leaf(
                "choice",
                const {
                    &[
                        needed("label", LABEL),
                        needed("options", Shape::Answers),
                        needed("value", Shape::Text { max: 200, empty: true }),
                        DISABLED,
                    ]
                },
                &["change"],
            ),
            Kind::Slider => leaf(
                "slider",
                const {
                    &[
                        needed("label", LABEL),
                        needed("value", AMOUNT),
                        needed("low", AMOUNT),
                        needed("high", AMOUNT),
                        after("step", Shape::Number(0.001, 1_000_000.0)),
                        DISABLED,
                    ]
                },
                &["change"],
            ),
            // Sans `value`, on ne sait pas quand le travail finira.
            Kind::Progress => leaf("progress", const { &[needed("label", LABEL), optional("value", Shape::Number(0.0, 1.0))] }, &[]),
            Kind::Chart => leaf("chart", const { &[needed("label", LABEL), needed("points", Shape::Points)] }, &[]),
            Kind::Table => leaf("table", const { &[needed("label", LABEL), needed("rows", Shape::Rows)] }, &[]),
            Kind::Collection => leaf("collection", const { &[needed("label", LABEL), needed("items", Shape::Items)] }, &["change"]),
            Kind::Menu => leaf(
                "menu",
                const { &[needed("label", LABEL), needed("options", Shape::Answers), LOOK, ICON, COMPACT, DISABLED] },
                &["change"],
            ),
            Kind::Popover => KindSpec {
                name: "popover",
                props: const { &[needed("label", LABEL), ICON, COMPACT, DISABLED] },
                events: &[],
                children: true,
            },
            Kind::List => KindSpec { name: "list", props: &[], events: &[], children: true },
            Kind::Swipe => KindSpec { name: "swipe", props: &[], events: &[], children: true },
            Kind::More => leaf("more", const { &[needed("label", LABEL), optional("busy", Shape::Bool)] }, &["press"]),
            Kind::Toast => leaf("toast", const { &[needed("text", LABEL), optional("tone", Shape::Choice(TONES))] }, &["close"]),
            Kind::Refresh => leaf("refresh", const { &[needed("label", LABEL), optional("busy", Shape::Bool)] }, &["press"]),
            Kind::Dialog => KindSpec { name: "dialog", props: const { &[needed("title", LABEL)] }, events: &["close"], children: true },
        }
    }
}
