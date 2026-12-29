//! Le style d'une application : ses couleurs, ses arrondis et sa police.

use std::collections::BTreeMap;

use crate::{Error, Result};
use serde::{Deserialize, Serialize};

/// Une couleur, écrite `#1a56d6`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Color {
    /// Le rouge.
    pub red: u8,
    /// Le vert.
    pub green: u8,
    /// Le bleu.
    pub blue: u8,
}

impl Color {
    /// Une couleur, par ses trois parts.
    pub const fn new(red: u8, green: u8, blue: u8) -> Color {
        Color { red, green, blue }
    }

    /// La lumière que l'œil en reçoit, de 0 à 1 (WCAG 2).
    fn light(self) -> f64 {
        let part = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * part(self.red) + 0.7152 * part(self.green) + 0.0722 * part(self.blue)
    }

    /// Cette couleur, avec une part de `other`, de 0 à 1.
    fn mixed(self, other: Color, share: f64) -> Color {
        let part = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * share).round() as u8;
        Color::new(part(self.red, other.red), part(self.green, other.green), part(self.blue, other.blue))
    }

    /// Blanc ou noir : ce qui se lit le mieux sur cette couleur.
    fn opposite(self) -> Color {
        let (white, black) = (Color::new(255, 255, 255), Color::new(0, 0, 0));
        if white.contrast(self) >= black.contrast(self) { white } else { black }
    }

    /// Cette couleur, assombrie ou éclaircie juste assez pour un contraste de `least` sur `papers`.
    fn legible(self, papers: [Color; 2], least: f64) -> Color {
        let ink = papers[0].opposite();
        (0..=50)
            .map(|share| self.mixed(ink, f64::from(share) / 50.0))
            .find(|c| papers.iter().all(|paper| c.contrast(*paper) >= least))
            .unwrap_or(ink)
    }

    /// Le contraste de deux couleurs, de 1 à 21 (WCAG 2).
    pub fn contrast(self, other: Color) -> f64 {
        let (a, b) = (self.light(), other.light());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

impl TryFrom<String> for Color {
    type Error = Error;

    fn try_from(text: String) -> Result<Color> {
        let part = |at: usize| text.get(at..at + 2).and_then(|t| u8::from_str_radix(t, 16).ok());
        let plain = text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit());
        match (plain, part(1), part(3), part(5)) {
            (true, Some(red), Some(green), Some(blue)) => Ok(Color { red, green, blue }),
            _ => Err(Error::Invalid(format!("« {text} » n'est pas une couleur, comme #1a56d6"))),
        }
    }
}

impl From<Color> for String {
    fn from(c: Color) -> String {
        c.to_string()
    }
}

impl std::fmt::Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }
}

/// Le style d'une application, dans `[theme]` : tout y est facultatif.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Style {
    /// L'extension dont le thème sert de départ : ce qui est écrit ici passe avant.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// L'arrondi des boutons, de 0 à 32 ; les champs et les cartes le suivent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<u8>,
    /// La police.
    pub font: Font,
    /// Ce qu'il y a derrière l'application.
    #[serde(skip_serializing_if = "Backdrop::is_plain")]
    pub backdrop: Backdrop,
    /// La taille des textes, en pour cent, de 80 à 130 ; elle s'ajoute au choix de l'appareil.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<u8>,
    /// Les espaces entre les composants et dans les cartes, en pour cent, de 50 à 200.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spacing: Option<u8>,
    /// La matière des verres qui n'en disent pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub material: Option<Material>,
    /// L'ombre des verres qui n'en disent pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<Shadow>,
    /// `false` : une application classique, sans aucun verre.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glass: Option<bool>,
    /// Les couleurs en clair.
    pub light: Colors,
    /// Les couleurs en sombre.
    pub dark: Colors,
    /// Les couleurs que la personne peut choisir dans l'application, par leur nom.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub accents: BTreeMap<String, Color>,
}

/// Une matière du verre, comme `material` dans `ui.glass_card`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[allow(missing_docs)]
pub enum Material {
    Clear,
    Frosted,
    Ultra,
    Liquid,
    Dynamic,
    Vibrant,
    Adaptive,
    Solid,
}

impl Material {
    /// Son nom, tel qu'il s'écrit.
    pub fn name(self) -> &'static str {
        match self {
            Material::Clear => "clear",
            Material::Frosted => "frosted",
            Material::Ultra => "ultra",
            Material::Liquid => "liquid",
            Material::Dynamic => "dynamic",
            Material::Vibrant => "vibrant",
            Material::Adaptive => "adaptive",
            Material::Solid => "solid",
        }
    }

    /// Cette matière courbe-t-elle ce qui est derrière elle ?
    pub fn bends(self) -> bool {
        matches!(self, Material::Ultra | Material::Liquid | Material::Vibrant)
    }
}

/// L'ombre d'un verre, comme `shadow` dans `ui.glass_card`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[allow(missing_docs)]
pub enum Shadow {
    None,
    Soft,
    Deep,
}

impl Shadow {
    /// Son nom, tel qu'il s'écrit.
    pub fn name(self) -> &'static str {
        match self {
            Shadow::None => "none",
            Shadow::Soft => "soft",
            Shadow::Deep => "deep",
        }
    }
}

/// Une police de l'appareil : rien à télécharger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Font {
    /// Celle du système.
    #[default]
    System,
    /// Arrondie.
    Rounded,
    /// Avec empattements.
    Serif,
    /// À chasse fixe.
    Mono,
}

/// Le fond d'une application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Backdrop {
    /// La couleur `background`, unie.
    #[default]
    Plain,
    /// De grandes formes de couleur, tirées de `accent` : ce que montre le verre.
    Color,
}

impl Backdrop {
    fn is_plain(&self) -> bool {
        *self == Backdrop::Plain
    }
}

/// Les couleurs choisies ; les autres restent celles de RYFLOW.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Colors {
    /// Le fond.
    pub background: Option<Color>,
    /// Le texte.
    pub text: Option<Color>,
    /// Les contours et ce qui compte moins.
    pub muted: Option<Color>,
    /// Les cartes et les champs.
    pub surface: Option<Color>,
    /// Les boutons et les liens.
    pub accent: Option<Color>,
    /// Le texte des boutons ; sans lui, blanc ou noir, le plus lisible.
    pub on_accent: Option<Color>,
}

/// Des couleurs complètes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Le fond.
    pub background: Color,
    /// Le texte.
    pub text: Color,
    /// Les contours et ce qui compte moins.
    pub muted: Color,
    /// Les cartes et les champs.
    pub surface: Color,
    /// Les boutons et les liens.
    pub accent: Color,
    /// Le texte des boutons.
    pub on_accent: Color,
}

/// Les couleurs de RYFLOW en clair.
pub const LIGHT: Palette = Palette {
    background: Color::new(0xe3, 0xeb, 0xe9),
    text: Color::new(0x04, 0x22, 0x2a),
    muted: Color::new(0x45, 0x60, 0x67),
    surface: Color::new(0xf6, 0xfa, 0xf9),
    accent: Color::new(0x1a, 0x56, 0xd6),
    on_accent: Color::new(0xff, 0xff, 0xff),
};
/// Les couleurs de RYFLOW en sombre.
pub const DARK: Palette = Palette {
    background: Color::new(0x04, 0x22, 0x2a),
    text: Color::new(0xe9, 0xf5, 0xf2),
    muted: Color::new(0xa3, 0xc0, 0xbe),
    surface: Color::new(0x0c, 0x3a, 0x46),
    accent: Color::new(0x8d, 0xb6, 0xff),
    on_accent: Color::new(0x04, 0x22, 0x2a),
};

impl Colors {
    /// Ces couleurs, complétées par celles de `base`.
    pub fn palette(&self, base: Palette) -> Palette {
        let accent = self.accent.unwrap_or(base.accent);
        Palette {
            background: self.background.unwrap_or(base.background),
            text: self.text.unwrap_or(base.text),
            muted: self.muted.unwrap_or(base.muted),
            surface: self.surface.unwrap_or(base.surface),
            accent,
            on_accent: self.on_accent.unwrap_or(if self.accent.is_some() { accent.opposite() } else { base.on_accent }),
        }
    }
}

impl Palette {
    /// Les mêmes, au contraste le plus fort : noir sur blanc, ou blanc sur noir.
    /// `accent` reste s'il se lit très bien (WCAG 2, niveau AAA) ; sinon il est assombri ou éclairci.
    pub fn contrasted(self, dark: bool) -> Self {
        let (white, black) = (Color::new(255, 255, 255), Color::new(0, 0, 0));
        let (paper, ink) = if dark { (black, white) } else { (white, black) };
        let accent = self.accent.legible([paper; 2], 7.0);
        Self { background: paper, text: ink, muted: ink, surface: paper, accent, on_accent: paper }
    }

    /// Les mêmes, avec `accent` choisi dans l'application, assombri ou éclairci
    /// s'il se lit mal sur le fond ou sur les cartes (WCAG 2, niveau AA).
    pub fn accented(self, accent: Color) -> Self {
        // Un peu plus que le nécessaire : les formes du fond en ont besoin pour se voir.
        let accent = accent.legible([self.background, self.surface], 5.0);
        Self { accent, on_accent: accent.opposite(), ..self }
    }

    /// Les couleurs des formes du fond : `accent` et ses deux voisines, aussi
    /// vives que le permet la lecture du texte et des liens posés dessus.
    pub fn tints(&self) -> [Color; 3] {
        let Color { red, green, blue } = self.accent;
        let hues = [self.accent, Color::new(blue, red, green), Color::new(green, blue, red)];
        let white = Color::new(255, 255, 255);
        let start = if self.text.contrast(white) > 4.5 { white } else { self.background };
        // La même force pour les trois : aucune ne crie plus fort que les autres.
        (1..=50)
            .rev()
            .map(|share| hues.map(|hue| start.mixed(hue, f64::from(share) / 100.0)))
            .find(|tints| tints.iter().all(|t| self.reads_on(*t)))
            .unwrap_or([self.background; 3])
    }

    /// Le texte, les liens et les contours se lisent-ils sur `tint`, ou au
    /// moins aussi bien que sur le fond ?
    fn reads_on(&self, tint: Color) -> bool {
        [(self.text, 4.5), (self.accent, 4.5), (self.muted, 3.0)]
            .into_iter()
            .all(|(color, least)| color.contrast(tint) >= f64::min(least, color.contrast(self.background)))
    }
}

impl Style {
    /// Les couleurs trop proches pour être bien lues : 4,5 au moins pour un
    /// texte, 3 pour un contour (WCAG 2, niveau AA).
    pub fn advice(&self) -> Vec<String> {
        let mut advice = Vec::new();
        for (name, p) in [("light", self.light.palette(LIGHT)), ("dark", self.dark.palette(DARK))] {
            for (a, first, b, second, least) in [
                ("text", p.text, "background", p.background, 4.5),
                ("text", p.text, "surface", p.surface, 4.5),
                ("accent", p.accent, "background", p.background, 4.5),
                ("accent", p.accent, "surface", p.surface, 4.5),
                ("on_accent", p.on_accent, "accent", p.accent, 4.5),
                ("muted", p.muted, "background", p.background, 3.0),
                ("muted", p.muted, "surface", p.surface, 3.0),
            ] {
                let found = first.contrast(second);
                if found < least {
                    advice.push(format!(
                        "project.ryflow, [theme.{name}] : `{a}` {first} se lit mal sur `{b}` {second} : contraste de {found:.1}, il en faut {least}"
                    ));
                }
            }
        }
        advice
    }
}
