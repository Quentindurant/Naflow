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
//! | Android | pas encore branché : [`Error::Unsupported`](crate::Error::Unsupported). `AndroidApp::set_window_flags` se bloque tant que winit attend des évènements (verrou tenu par `poll_events`) ; il faudra `Window.addFlags` sur le thread UI Java (B-073f2) |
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
