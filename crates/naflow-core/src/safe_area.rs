//! Zone sûre de l'écran : ce que l'encoche, la barre d'état, la barre de navigation ou le
//! coin arrondi cachent. La plateforme fournit ces marges (**insets**), l'app les lit dans
//! un signal ou laisse le widget [`safe_area`] les appliquer.
//!
//! ```ignore
//! // Tout l'écran utile, sans passer sous la barre d'état ni la barre de navigation :
//! safe_area(col((titre(), contenu())))
//!
//! // Ou à la main : un fond qui va jusqu'au bord, un contenu qui ne s'y cache pas.
//! col(barre_du_haut()).padding_top(move || insets().top).bg(theme::PRIMARY)
//! ```
//!
//! Les marges sont en pixels logiques et se mettent à jour d'elles-mêmes (rotation,
//! clavier, mode multi-fenêtre) : ce qui les lit est recalculé.

use crate::view::{Element, View};
use crate::widgets::stack;
use naflow_reactive::{create_root, signal, Signal};
use std::cell::Cell;

/// Marges de la zone sûre, en pixels logiques.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Insets {
    /// Mêmes marges sur les quatre bords.
    pub const fn all(v: f32) -> Self {
        Insets { top: v, right: v, bottom: v, left: v }
    }

    /// Marges déduites d'un rectangle de contenu (`gauche`, `haut`, `droite`, `bas`) dans
    /// une fenêtre de `largeur` × `hauteur` : tout est en pixels **physiques**, `scale` est la
    /// densité de l'écran. Les valeurs aberrantes (négatives) sont ramenées à zéro.
    pub fn from_content_rect(
        (left, top, right, bottom): (i32, i32, i32, i32),
        width: u32,
        height: u32,
        scale: f32,
    ) -> Self {
        let s = scale.max(0.5);
        let px = |v: i64| (v.max(0) as f32) / s;
        Insets {
            top: px(top as i64),
            left: px(left as i64),
            right: px(width as i64 - right as i64),
            bottom: px(height as i64 - bottom as i64),
        }
    }

    /// Marges déduites de deux cadres en pixels **physiques**, chacun
    /// `(x, y, largeur, hauteur)` : la fenêtre entière (`outer`) et sa zone sûre (`inner`).
    /// C'est ce que donne iOS (winit : `outer_position`/`outer_size` et
    /// `inner_position`/`inner_size`). Les valeurs aberrantes sont ramenées à zéro.
    pub fn from_frames(outer: (i32, i32, u32, u32), inner: (i32, i32, u32, u32), scale: f32) -> Self {
        let s = scale.max(0.5);
        let px = |v: i64| (v.max(0) as f32) / s;
        let (ox, oy, ow, oh) = (outer.0 as i64, outer.1 as i64, outer.2 as i64, outer.3 as i64);
        let (ix, iy, iw, ih) = (inner.0 as i64, inner.1 as i64, inner.2 as i64, inner.3 as i64);
        Insets {
            top: px(iy - oy),
            left: px(ix - ox),
            right: px((ox + ow) - (ix + iw)),
            bottom: px((oy + oh) - (iy + ih)),
        }
    }
}

thread_local! {
    static INSETS: Cell<Option<Signal<Insets>>> = const { Cell::new(None) };
}

fn insets_signal() -> Signal<Insets> {
    INSETS.with(|c| {
        c.get().unwrap_or_else(|| {
            // Une seule fois par thread, hors de toute portée d'app : le signal survit aux
            // écrans et aux apps successives (sa valeur est remise à zéro par `reset`).
            let (s, _owner) = create_root(|| signal(Insets::default()));
            c.set(Some(s));
            s
        })
    })
}

/// Marges actuelles de la zone sûre (suivies : un effet ou un texte qui les lit est mis à
/// jour quand elles changent).
pub fn insets() -> Insets {
    insets_signal().get()
}

/// Change les marges (appelé par la plateforme, ou par les tests).
pub(crate) fn set(insets: Insets) {
    insets_signal().set_if_changed(insets);
}

/// Remet les marges à zéro (entre deux apps dans le même thread).
pub(crate) fn reset() {
    if let Some(s) = INSETS.with(Cell::get) {
        s.set_untracked(Insets::default());
    }
}

/// Le contenu, décalé des bords que la plateforme cache (encoche, barres système). Occupe
/// la place qu'on lui donne et y étire son contenu : à utiliser comme racine d'un écran.
pub fn safe_area(child: impl View) -> Element {
    stack(child)
        .grow(1.0)
        .padding_top(move || insets().top)
        .padding_right(move || insets().right)
        .padding_bottom(move || insets().bottom)
        .padding_left(move || insets().left)
}
