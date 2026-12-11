//! Événements d'entrée, indépendants de la plateforme.

use crate::geom::Point;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerKind {
    Mouse,
    Touch,
}

/// Touches d'édition et de navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Enter,
    Escape,
    Tab,
}

/// Toutes les positions sont en pixels logiques (indépendants de la densité de l'écran).
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    PointerDown {
        pos: Point,
        kind: PointerKind,
    },
    PointerMove {
        pos: Point,
        kind: PointerKind,
    },
    PointerUp {
        pos: Point,
        kind: PointerKind,
    },
    /// Le geste a été interrompu par le système (appel entrant, geste système...).
    PointerCancel,
    /// Le pointeur a quitté la fenêtre.
    PointerLeave,
    /// Molette / pavé tactile (delta en pixels logiques, positif = vers le bas).
    Wheel {
        pos: Point,
        delta: Point,
    },
    Key(Key),
    /// Texte saisi (clavier physique, clavier virtuel ou IME).
    Text(String),
    /// Bouton ou geste retour (Android). Voir [`crate::back`].
    Back,
}
