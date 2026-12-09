//! Module `device` (équivalent d'`expo-device`) : modèle, système, version.
//!
//! ```
//! use naflow_modules::device;
//!
//! let appareil = device::info();
//! if appareil.is_emulator == Some(true) {
//!     println!("lancé dans un émulateur");
//! }
//! ```

use crate::{backend, Platform};

/// Informations sur l'appareil. Un champ vaut `None` quand le système ne le fournit pas.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DeviceInfo {
    /// Système d'exploitation.
    pub platform: Platform,
    /// Version du système : `"14"` (Android), `"17.2"` (iOS).
    pub os_version: Option<String>,
    /// Niveau d'API Android (`34` pour Android 14). `None` ailleurs.
    pub android_api_level: Option<u32>,
    /// Fabricant : `"Google"`, `"samsung"`, `"Apple"`.
    pub manufacturer: Option<String>,
    /// Modèle : `"Pixel 8"`, `"SM-S918B"`, `"iPhone16,1"`.
    pub model: Option<String>,
    /// Architecture du processeur : `"aarch64"`, `"x86_64"`, `"arm"`.
    pub arch: &'static str,
    /// `true` dans un émulateur ou un simulateur. `None` si la question n'a pas de sens
    /// (bureau) ou si la réponse est inconnue.
    pub is_emulator: Option<bool>,
}

impl DeviceInfo {
    /// Fiche vide pour une plateforme, architecture du programme courant ; à compléter
    /// champ par champ (utile pour [`MockBackend`](crate::mock::MockBackend)).
    pub fn new(platform: Platform) -> Self {
        DeviceInfo {
            platform,
            os_version: None,
            android_api_level: None,
            manufacturer: None,
            model: None,
            arch: std::env::consts::ARCH,
            is_emulator: None,
        }
    }

    /// Nom lisible de l'appareil : « Google Pixel 8 », « iPhone16,1 »…
    pub fn display_name(&self) -> String {
        match (self.manufacturer.as_deref(), self.model.as_deref()) {
            (Some(fabricant), Some(modele)) if !modele.to_lowercase().starts_with(&fabricant.to_lowercase()) => {
                format!("{fabricant} {modele}")
            }
            (_, Some(modele)) => modele.to_string(),
            (Some(fabricant), None) => format!("appareil {fabricant}"),
            (None, None) => format!("appareil {}", self.platform.name()),
        }
    }
}

/// Informations sur l'appareil courant.
pub fn info() -> DeviceInfo {
    backend().device()
}

/// Le système de l'appareil courant (raccourci de `info().platform`).
pub fn platform() -> Platform {
    backend().device().platform
}
