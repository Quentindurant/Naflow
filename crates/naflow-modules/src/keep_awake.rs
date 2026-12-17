//! Module `keep_awake` (équivalent d'`expo-keep-awake`) : garder l'écran allumé, pendant
//! une vidéo, une recette, un itinéraire…
//!
//! ```
//! use naflow_modules::{keep_awake, mock::MockBackend};
//!
//! # let simule = MockBackend::new();
//! # let _garde = simule.install();
//! keep_awake::activate()?;   // l'écran ne s'éteint plus tant que l'app est affichée
//! keep_awake::deactivate()?; // le système reprend la main
//! # Ok::<(), naflow_modules::Error>(())
//! ```
//!
//! Seul l'écran de l'app est concerné : quand elle passe en arrière-plan, le système
//! éteint l'écran normalement. Aucune permission n'est nécessaire.
//!
//! | Plateforme | Écran allumé |
//! |---|---|
//! | Android | `FLAG_KEEP_SCREEN_ON` posé sur le thread UI Java (`Window.addFlags`, classe Java de `naflow-android`), réappliqué si l'activité est recréée. Pas `AndroidApp::set_window_flags`, qui se bloque sous winit |
//! | iOS | pas encore branché : [`Error::Unsupported`](crate::Error::Unsupported) |
//! | bureau | sans effet |

use crate::{backend, Result};

/// Garde l'écran allumé tant que l'app est au premier plan.
pub fn activate() -> Result<()> {
    backend().keep_awake(true)
}

/// Laisse de nouveau le système éteindre l'écran.
pub fn deactivate() -> Result<()> {
    backend().keep_awake(false)
}
