//! Module `clipboard` (équivalent d'`expo-clipboard`) : lire et écrire du texte dans le
//! presse-papiers.
//!
//! ```
//! use naflow_modules::{clipboard, mock::MockBackend};
//!
//! # let simule = MockBackend::new();
//! # let _garde = simule.install();
//! clipboard::set_string("code promo : NAFLOW")?;
//! assert_eq!(clipboard::get_string()?.as_deref(), Some("code promo : NAFLOW"));
//! # Ok::<(), naflow_modules::Error>(())
//! ```
//!
//! | Plateforme | Presse-papiers |
//! |---|---|
//! | Android | pas encore branché (`ClipboardManager` passe par JNI) : [`Error::Unsupported`](crate::Error::Unsupported) |
//! | iOS | pas encore branché (les liaisons `UIPasteboard` d'`objc2` sont `unsafe`) : [`Error::Unsupported`](crate::Error::Unsupported) |
//! | bureau | presse-papiers **propre au programme**, pour le développement (pas celui du système) |

use crate::{backend, Result};

/// Le texte du presse-papiers ; `None` s'il est vide ou ne contient pas de texte.
pub fn get_string() -> Result<Option<String>> {
    backend().clipboard_get()
}

/// Remplace le contenu du presse-papiers par `text`.
pub fn set_string(text: &str) -> Result<()> {
    backend().clipboard_set(text)
}
