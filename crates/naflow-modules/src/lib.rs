//! # naflow-modules
//!
//! Les fonctionnalités natives du téléphone, l'équivalent des paquets `expo-*`
//! ([RFC 0005](https://github.com/Quentindurant/Naflow/blob/main/docs/rfc/0005-parite-expo-et-au-dela.md)) :
//! une API Rust unique par fonctionnalité, la même sur Android, iOS et le bureau.
//!
//! ```
//! use naflow_modules::{application, device};
//!
//! let appareil = device::info();
//! println!("{} {}", appareil.platform.name(), appareil.os_version.as_deref().unwrap_or("?"));
//!
//! let app = application::info();
//! println!("version {}", app.version.as_deref().unwrap_or("inconnue"));
//! ```
//!
//! ## Backends
//!
//! Chaque appel passe par un [`Backend`] : celui de la plateforme par défaut, ou un
//! [`mock::MockBackend`] installé pour les tests, qui rend les tests déterministes et les
//! fait tourner sans téléphone :
//!
//! ```
//! use naflow_modules::{device, mock::MockBackend, Platform};
//!
//! let simule = MockBackend::new();
//! let _garde = simule.install(); // pour ce thread seulement, jusqu'à la fin du bloc
//! assert_eq!(device::info().platform, Platform::Android);
//! ```
//!
//! Ce socle ne contient **aucun code `unsafe`** : Android passe par les propriétés système,
//! iOS par Foundation et UIKit (bindings `objc2` sûrs).
#![forbid(unsafe_code)]

pub mod application;
pub mod clipboard;
pub mod device;
pub mod fetch;
pub mod haptics;
#[cfg(feature = "json")]
pub mod json;
pub mod keep_awake;
pub mod linking;
pub mod mock;
pub mod permissions;
pub mod ui;

mod parse;
mod platform;

use std::cell::RefCell;
use std::fmt;
use std::marker::PhantomData;
use std::sync::{Arc, OnceLock, PoisonError, RwLock};

pub use application::AppInfo;
pub use device::DeviceInfo;
pub use permissions::{Permission, PermissionStatus};

/// Erreur renvoyée par un module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// La fonctionnalité n'existe pas (ou pas encore) sur cette plateforme.
    Unsupported {
        /// Ce qui a été demandé, par exemple `"permissions"`.
        feature: &'static str,
        /// La plateforme courante.
        platform: Platform,
    },
    /// L'utilisateur a refusé la permission nécessaire.
    PermissionDenied(Permission),
    /// Erreur renvoyée par le système.
    Platform(String),
    /// Argument refusé avant d'atteindre le système (lien interdit…), avec la raison.
    InvalidArgument(String),
    /// Aucune app du système ne sait traiter la demande (lien d'un schéma inconnu…).
    NoHandler(String),
}

impl Error {
    /// Fonctionnalité absente sur la plateforme courante.
    pub fn unsupported(feature: &'static str) -> Self {
        Error::Unsupported { feature, platform: Platform::current() }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unsupported { feature, platform } => {
                write!(f, "« {feature} » n'est pas disponible sur {}", platform.name())
            }
            Error::PermissionDenied(p) => write!(f, "permission refusée : {}", p.label()),
            Error::Platform(message) => write!(f, "erreur du système : {message}"),
            Error::InvalidArgument(message) => f.write_str(message),
            Error::NoHandler(what) => write!(f, "aucune app ne sait ouvrir « {what} »"),
        }
    }
}

impl std::error::Error for Error {}

/// Résultat d'un appel de module.
pub type Result<T> = std::result::Result<T, Error>;

/// Système d'exploitation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Platform {
    /// Android.
    Android,
    /// iOS et iPadOS.
    Ios,
    /// Linux (bureau).
    Linux,
    /// macOS.
    Macos,
    /// Windows.
    Windows,
    /// Autre système.
    Other,
}

impl Platform {
    /// La plateforme pour laquelle le programme a été compilé.
    pub const fn current() -> Self {
        if cfg!(target_os = "android") {
            Platform::Android
        } else if cfg!(target_os = "ios") {
            Platform::Ios
        } else if cfg!(target_os = "linux") {
            Platform::Linux
        } else if cfg!(target_os = "macos") {
            Platform::Macos
        } else if cfg!(target_os = "windows") {
            Platform::Windows
        } else {
            Platform::Other
        }
    }

    /// Android ou iOS.
    pub const fn is_mobile(self) -> bool {
        matches!(self, Platform::Android | Platform::Ios)
    }

    /// Nom lisible : « Android », « iOS »…
    pub const fn name(self) -> &'static str {
        match self {
            Platform::Android => "Android",
            Platform::Ios => "iOS",
            Platform::Linux => "Linux",
            Platform::Macos => "macOS",
            Platform::Windows => "Windows",
            Platform::Other => "un système inconnu",
        }
    }
}

/// Implémentation des modules pour une plateforme.
///
/// Les méthodes ont une implémentation par défaut qui renvoie [`Error::Unsupported`] : un
/// backend n'implémente que ce que sa plateforme sait faire, et chaque nouveau module
/// ajoute ses méthodes ici sans casser les backends existants.
pub trait Backend: Send + Sync {
    /// Nom du backend (`"android"`, `"ios"`, `"bureau"`, `"simulé"`).
    fn name(&self) -> &str;

    /// Informations sur l'appareil.
    fn device(&self) -> DeviceInfo;

    /// Informations sur l'application.
    fn application(&self) -> AppInfo;

    /// État d'une permission, sans rien demander à l'utilisateur.
    fn permission_status(&self, permission: Permission) -> Result<PermissionStatus> {
        let _ = permission;
        Err(Error::unsupported("permissions"))
    }

    /// Demande une permission à l'utilisateur. `done` est appelé **sur le thread de
    /// l'interface** quand il a répondu (tout de suite si la réponse est déjà connue).
    fn request_permission(&self, permission: Permission, done: permissions::Callback) {
        let _ = permission;
        done(Err(Error::unsupported("permissions")));
    }

    /// Envoie une requête déjà vérifiée par `policy` ([`fetch::fetch`]) ; `done` est appelé
    /// sur le thread de l'interface. Par défaut : le client réseau installé par
    /// [`fetch::configure`] (le téléphone simulé, lui, répond sans réseau).
    fn fetch(&self, policy: &fetch::Policy, request: fetch::Request, done: fetch::Callback) {
        fetch::send(policy, request, done);
    }

    /// Texte du presse-papiers (`None` s'il est vide ou sans texte).
    fn clipboard_get(&self) -> Result<Option<String>> {
        Err(Error::unsupported("presse-papiers"))
    }

    /// Écrit du texte dans le presse-papiers.
    fn clipboard_set(&self, text: &str) -> Result<()> {
        let _ = text;
        Err(Error::unsupported("presse-papiers"))
    }

    /// Ouvre un lien déjà vérifié par [`linking::check_url`] dans l'app qui sait le traiter.
    fn open_url(&self, url: &str) -> Result<()> {
        let _ = url;
        Err(Error::unsupported("ouverture de liens"))
    }

    /// Le lien qui a lancé l'app, s'il y en a un.
    fn initial_url(&self) -> Result<Option<String>> {
        Err(Error::unsupported("lien de lancement"))
    }

    /// Garde l'écran allumé (`true`) ou rend la main au système (`false`).
    fn keep_awake(&self, on: bool) -> Result<()> {
        let _ = on;
        Err(Error::unsupported("écran allumé"))
    }

    /// Joue un retour haptique ; un appareil sans vibreur l'ignore sans erreur.
    fn haptic(&self, feedback: haptics::Feedback) -> Result<()> {
        let _ = feedback;
        Err(Error::unsupported("retour haptique"))
    }
}

static GLOBAL: OnceLock<RwLock<Arc<dyn Backend>>> = OnceLock::new();

thread_local! {
    static LOCAL: RefCell<Option<Arc<dyn Backend>>> = const { RefCell::new(None) };
}

fn global() -> &'static RwLock<Arc<dyn Backend>> {
    GLOBAL.get_or_init(|| RwLock::new(platform::native_backend()))
}

/// Le backend utilisé par le thread courant : celui installé pour ce thread
/// ([`set_thread_backend`]), sinon celui de l'application.
pub fn backend() -> Arc<dyn Backend> {
    LOCAL
        .with(|local| local.borrow().clone())
        .unwrap_or_else(|| global().read().unwrap_or_else(PoisonError::into_inner).clone())
}

/// Le backend natif de la plateforme courante (celui utilisé par défaut).
pub fn native_backend() -> Arc<dyn Backend> {
    platform::native_backend()
}

/// Remplace le backend de toute l'application (tous les threads sans backend propre).
pub fn set_backend(backend: Arc<dyn Backend>) {
    *global().write().unwrap_or_else(PoisonError::into_inner) = backend;
}

/// Remplace le backend pour le thread courant seulement, jusqu'à la destruction du
/// [`BackendGuard`] renvoyé. Les tests s'en servent : chacun tourne dans son thread.
#[must_use = "le backend est retiré dès que le garde est détruit"]
pub fn set_thread_backend(backend: Arc<dyn Backend>) -> BackendGuard {
    let previous = LOCAL.with(|local| local.borrow_mut().replace(backend));
    BackendGuard { previous, _same_thread: PhantomData }
}

/// Remet le backend précédent du thread quand il est détruit.
pub struct BackendGuard {
    previous: Option<Arc<dyn Backend>>,
    // Le garde doit être détruit sur le thread qui l'a créé.
    _same_thread: PhantomData<*const ()>,
}

impl Drop for BackendGuard {
    fn drop(&mut self) {
        let previous = self.previous.take();
        LOCAL.with(|local| *local.borrow_mut() = previous);
    }
}

#[cfg(test)]
mod tests;
