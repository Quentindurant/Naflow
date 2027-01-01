//! Système de texte : polices, mise en forme (shaping HarfBuzz-like via rustybuzz),
//! retour à la ligne et mesure. Basé sur `cosmic-text`, 100 % Rust.

use crate::geom::Color;
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Weight, Wrap};
use std::sync::Arc;

static INTER_REGULAR: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.otf");
static INTER_MEDIUM: &[u8] = include_bytes!("../../../assets/fonts/Inter-Medium.otf");
static INTER_SEMIBOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-SemiBold.otf");
static INTER_BOLD: &[u8] = include_bytes!("../../../assets/fonts/Inter-Bold.otf");

/// Police par défaut embarquée dans le binaire : rendu identique sur toutes les plateformes.
pub const DEFAULT_FAMILY: &str = "Inter";

pub struct TextSystem {
    pub font_system: FontSystem,
}

impl TextSystem {
    pub fn new() -> Self {
        let mut db = cosmic_text::fontdb::Database::new();
        for data in [INTER_REGULAR, INTER_MEDIUM, INTER_SEMIBOLD, INTER_BOLD] {
            db.load_font_source(cosmic_text::fontdb::Source::Binary(Arc::new(data)));
        }
        // Polices système en secours (emojis, CJK, arabe...) quand la plateforme les expose.
        #[cfg(any(target_os = "android", target_os = "linux", target_os = "macos", target_os = "windows"))]
        if std::env::var_os("NAFLOW_NO_SYSTEM_FONTS").is_none() {
            #[cfg(target_os = "android")]
            db.load_fonts_dir("/system/fonts");
            #[cfg(not(target_os = "android"))]
            db.load_system_fonts();
        }
        #[cfg(target_os = "ios")]
        db.load_fonts_dir("/System/Library/Fonts");

        db.set_sans_serif_family(DEFAULT_FAMILY);
        let locale = std::env::var("LANG")
            .ok()
            .and_then(|l| l.split('.').next().map(|s| s.replace('_', "-")))
            .filter(|l| !l.is_empty() && l != "C")
            .unwrap_or_else(|| "fr-FR".to_string());
        Self { font_system: FontSystem::new_with_locale_and_db(locale, db) }
    }

    /// Charge une police supplémentaire (TTF/OTF) depuis des octets.
    pub fn load_font(&mut self, data: Vec<u8>) {
        self.font_system.db_mut().load_font_data(data);
    }
}

impl Default for TextSystem {
    fn default() -> Self {
        Self::new()
    }
}

/// Graisse de police.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontWeight {
    Regular,
    Medium,
    SemiBold,
    Bold,
}

impl FontWeight {
    pub fn to_cosmic(self) -> Weight {
        match self {
            FontWeight::Regular => Weight::NORMAL,
            FontWeight::Medium => Weight::MEDIUM,
            FontWeight::SemiBold => Weight::SEMIBOLD,
            FontWeight::Bold => Weight::BOLD,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Start,
    Center,
    End,
}

/// Style de texte, hérité des ancêtres comme en CSS (`None` = hériter).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextStyle {
    pub size: Option<f32>,
    pub weight: Option<FontWeight>,
    pub color: Option<Color>,
    pub align: Option<TextAlign>,
    pub line_height: Option<f32>,
}

impl TextStyle {
    /// Complète les champs vides avec ceux de `parent`.
    pub fn inherit(&self, parent: &TextStyle) -> TextStyle {
        TextStyle {
            size: self.size.or(parent.size),
            weight: self.weight.or(parent.weight),
            color: self.color.or(parent.color),
            align: self.align.or(parent.align),
            line_height: self.line_height.or(parent.line_height),
        }
    }
}

/// Style entièrement résolu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResolvedText {
    pub size: f32,
    pub weight: FontWeight,
    pub align: TextAlign,
    pub line_height: f32,
}

impl ResolvedText {
    pub fn from_style(s: &TextStyle) -> Self {
        let size = s.size.unwrap_or(16.0);
        ResolvedText {
            size,
            weight: s.weight.unwrap_or(FontWeight::Regular),
            align: s.align.unwrap_or(TextAlign::Start),
            line_height: s.line_height.unwrap_or(1.3),
        }
    }

    /// Le même style, avec la taille multipliée par le facteur d'accessibilité du système
    /// (l'interligne, relatif à la taille, suit).
    pub fn scaled(self, factor: f32) -> Self {
        ResolvedText { size: self.size * factor, ..self }
    }
}

/// Texte mis en forme d'un nœud, avec son cache de shaping.
pub struct TextLayout {
    pub buffer: Buffer,
    pub resolved: Option<ResolvedText>,
    pub text: String,
    pub single_line: bool,
    shaped_for: Option<(String, ResolvedText)>,
}

impl TextLayout {
    pub fn new(single_line: bool) -> Self {
        Self {
            buffer: Buffer::new_empty(Metrics::new(16.0, 20.8)),
            resolved: None,
            text: String::new(),
            single_line,
            shaped_for: None,
        }
    }

    /// Met à jour le texte et le style ; ne refait le shaping que si nécessaire.
    pub fn update(&mut self, fs: &mut FontSystem, text: &str, style: ResolvedText) {
        if self.shaped_for.as_ref().map(|(t, s)| t == text && *s == style).unwrap_or(false) {
            return;
        }
        self.text = text.to_string();
        self.resolved = Some(style);
        let metrics = Metrics::new(style.size, (style.size * style.line_height).round());
        let mut b = self.buffer.borrow_with(fs);
        b.set_metrics(metrics);
        b.set_wrap(if self.single_line { Wrap::None } else { Wrap::WordOrGlyph });
        let attrs = Attrs::new().family(Family::Name(DEFAULT_FAMILY)).weight(style.weight.to_cosmic());
        let align = match style.align {
            TextAlign::Start => None,
            TextAlign::Center => Some(cosmic_text::Align::Center),
            TextAlign::End => Some(cosmic_text::Align::End),
        };
        b.set_text(text, &attrs, Shaping::Advanced, align);
        self.shaped_for = Some((text.to_string(), style));
    }

    /// Mesure le texte pour une largeur maximale donnée (`None` = illimitée).
    pub fn measure(&mut self, fs: &mut FontSystem, max_width: Option<f32>) -> (f32, f32) {
        let mut b = self.buffer.borrow_with(fs);
        b.set_size(max_width, None);
        b.shape_until_scroll(false);
        let mut w: f32 = 0.0;
        let mut h: f32 = 0.0;
        for run in b.layout_runs() {
            w = w.max(run.line_w);
            h = h.max(run.line_top + run.line_height);
        }
        if h == 0.0 {
            // Texte vide : une ligne de haut quand même (curseur, placeholder).
            h = self.buffer.metrics().line_height;
        }
        (w.ceil(), h.ceil())
    }

    /// Position x (logique) du curseur à l'octet `index`.
    pub fn caret_x(&self, index: usize) -> f32 {
        let mut last_end = 0.0;
        for run in self.buffer.layout_runs() {
            for g in run.glyphs.iter() {
                if g.start >= index {
                    return g.x;
                }
                last_end = g.x + g.w;
            }
        }
        last_end
    }

    /// Index (octet) le plus proche de la position x (logique).
    pub fn hit_index(&self, x: f32) -> usize {
        let mut best = 0;
        for run in self.buffer.layout_runs() {
            for g in run.glyphs.iter() {
                if x >= g.x + g.w * 0.5 {
                    best = g.end;
                }
            }
        }
        best
    }
}
