//! La scène : une liste d'affichage plate, en pixels physiques, dans l'ordre du peintre.
//!
//! Le moteur de rendu GPU la transforme en **un seul** appel de dessin instancié.

use crate::geom::{Color, Radii, Rect};

/// Zone de découpe (rectangle à coins arrondis), en pixels physiques.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clip {
    pub rect: Rect,
    pub radius: f32,
}

impl Clip {
    pub const NONE: Clip = Clip { rect: Rect::INFINITE, radius: 0.0 };

    pub fn intersect(&self, rect: Rect, radius: f32) -> Clip {
        let r = self.rect.intersect(&rect);
        // On garde le rayon du clip le plus intérieur.
        let radius = if rect.w * rect.h <= self.rect.w * self.rect.h { radius } else { self.radius };
        Clip { rect: r, radius }
    }
}

/// Identifiant d'une image chargée (voir `Tree::load_image`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImageId(pub u32);

#[derive(Clone, Debug)]
pub enum Primitive {
    /// Rectangle plein à coins arrondis, avec bordure optionnelle.
    Rect {
        rect: Rect,
        color: Color,
        radii: Radii,
        border_width: f32,
        border_color: Color,
        clip: Clip,
    },
    /// Ombre portée floue (approximation gaussienne analytique, sans passe de flou).
    Shadow {
        rect: Rect,
        radii: Radii,
        color: Color,
        blur: f32,
        clip: Clip,
    },
    /// Un glyphe de texte : rasterisé à la demande dans l'atlas du GPU.
    Glyph {
        key: cosmic_text::CacheKey,
        x: i32,
        y: i32,
        color: Color,
        clip: Clip,
    },
    /// Une image RGBA.
    Image {
        rect: Rect,
        image: ImageId,
        radii: Radii,
        opacity: f32,
        clip: Clip,
    },
}

/// Données d'une image à téléverser sur le GPU.
#[derive(Clone, Debug)]
pub struct ImageData {
    pub width: u32,
    pub height: u32,
    /// Pixels RGBA8 non prémultipliés.
    pub rgba: std::sync::Arc<Vec<u8>>,
}

#[derive(Default, Debug)]
pub struct Scene {
    pub primitives: Vec<Primitive>,
    /// Couleur de fond de la fenêtre.
    pub clear: Color,
    /// Taille de la cible, en pixels physiques.
    pub width: u32,
    pub height: u32,
}

impl Scene {
    pub fn clear(&mut self) {
        self.primitives.clear();
    }
    pub fn push(&mut self, p: Primitive) {
        self.primitives.push(p);
    }
}
