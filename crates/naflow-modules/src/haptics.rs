//! Module `haptics` (équivalent d'`expo-haptics`) : retour haptique (vibration courte).
//!
//! ```
//! use naflow_modules::{haptics, mock::MockBackend};
//!
//! # let simule = MockBackend::new();
//! # let _garde = simule.install();
//! haptics::impact(haptics::Impact::Medium)?;               // un bouton pressé
//! haptics::notification(haptics::Notification::Success)?; // une action réussie
//! haptics::selection()?;                                    // un cran de sélecteur
//! # Ok::<(), naflow_modules::Error>(())
//! ```
//!
//! Un appareil sans vibreur ignore l'appel sans erreur, comme le bureau.
//!
//! | Plateforme | Retour haptique |
//! |---|---|
//! | Android | `Vibrator` + `VibrationEffect` (JNI dans `naflow-android`) ; permission `VIBRATE` ajoutée par `[modules] haptics = true` |
//! | iOS | pas encore branché : [`Error::Unsupported`](crate::Error::Unsupported) |
//! | bureau | sans effet (pas de vibreur) |

use crate::{backend, Result};

/// Force d'un choc (bouton pressé, objet qui se pose).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Impact {
    /// Léger.
    Light,
    /// Moyen.
    Medium,
    /// Fort.
    Heavy,
}

/// Issue d'une action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Notification {
    /// Réussie.
    Success,
    /// À surveiller.
    Warning,
    /// Échouée.
    Error,
}

/// Un retour haptique.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Feedback {
    /// Un choc.
    Impact(Impact),
    /// L'issue d'une action.
    Notification(Notification),
    /// Le changement d'une sélection (un cran de sélecteur).
    Selection,
}

impl Feedback {
    /// Motif de vibration pour Android : durées en millisecondes (en commençant par une
    /// pause) et amplitudes (0 à 255) de chaque segment, comme
    /// `VibrationEffect.createWaveform(timings, amplitudes, -1)`.
    pub fn android_waveform(self) -> (&'static [i64], &'static [i32]) {
        match self {
            Feedback::Selection => (&[0, 8], &[0, 60]),
            Feedback::Impact(Impact::Light) => (&[0, 12], &[0, 90]),
            Feedback::Impact(Impact::Medium) => (&[0, 20], &[0, 160]),
            Feedback::Impact(Impact::Heavy) => (&[0, 30], &[0, 255]),
            Feedback::Notification(Notification::Success) => (&[0, 25, 80, 35], &[0, 150, 0, 255]),
            Feedback::Notification(Notification::Warning) => (&[0, 40, 100, 25], &[0, 255, 0, 150]),
            Feedback::Notification(Notification::Error) => (&[0, 30, 60, 30, 60, 40], &[0, 200, 0, 200, 0, 255]),
        }
    }
}

/// Un choc : bouton pressé, objet qui se pose.
pub fn impact(style: Impact) -> Result<()> {
    backend().haptic(Feedback::Impact(style))
}

/// L'issue d'une action : réussite, avertissement, erreur.
pub fn notification(kind: Notification) -> Result<()> {
    backend().haptic(Feedback::Notification(kind))
}

/// Le changement d'une sélection : un cran de sélecteur, une case cochée.
pub fn selection() -> Result<()> {
    backend().haptic(Feedback::Selection)
}
