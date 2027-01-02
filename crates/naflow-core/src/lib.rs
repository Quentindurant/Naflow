//! # naflow-core
//!
//! Le cœur indépendant de la plateforme : arbre de widgets retenu, layout flexbox
//! (taffy), texte (cosmic-text), gestes, animations et production de la scène GPU.
#![forbid(unsafe_code)]

pub mod a11y;
pub mod anim;
pub mod app;
pub mod back;
pub mod event;
pub mod geom;
pub mod prop;
pub mod safe_area;
pub mod scene;
pub mod text;
pub mod theme;
pub mod tree;
pub mod ui;
pub mod view;
pub mod widgets;

pub use cosmic_text;
pub use taffy;
