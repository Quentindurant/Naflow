//! Module `application` (équivalent d'`expo-application`) : identifiant, nom, version.
//!
//! ```
//! use naflow_modules::application;
//!
//! let app = application::info();
//! println!("{} {}", app.id.as_deref().unwrap_or("?"), app.version.as_deref().unwrap_or("?"));
//! ```
//!
//! D'où viennent les valeurs :
//! - **iOS** : le `Info.plist` de l'app (identifiant du bundle, version, build, nom affiché) ;
//! - **Android** : l'identifiant vient du nom du processus (c'est le nom du paquet) ; la
//!   version vient de la compilation (voir [`register_build_info`]) ;
//! - **bureau** : la compilation seulement.

use std::sync::{PoisonError, RwLock};

use crate::backend;

/// Informations sur l'application. Un champ vaut `None` quand il est inconnu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct AppInfo {
    /// Identifiant unique : `"dev.naflow.demo"` (paquet Android, bundle iOS).
    pub id: Option<String>,
    /// Nom affiché sous l'icône.
    pub name: Option<String>,
    /// Version lisible (SemVer) : `"1.4.0"`.
    pub version: Option<String>,
    /// Numéro de build (`versionCode` Android, `CFBundleVersion` iOS).
    pub build: Option<String>,
}

impl AppInfo {
    /// Fiche vide.
    pub fn new() -> Self {
        Self::default()
    }

    /// Avec un identifiant.
    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Avec un nom affiché.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Avec une version.
    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    /// Avec un numéro de build.
    pub fn with_build(mut self, build: impl Into<String>) -> Self {
        self.build = Some(build.into());
        self
    }

    /// Complète les champs inconnus avec ceux de `fallback`.
    pub fn or(self, fallback: AppInfo) -> AppInfo {
        AppInfo {
            id: self.id.or(fallback.id),
            name: self.name.or(fallback.name),
            version: self.version.or(fallback.version),
            build: self.build.or(fallback.build),
        }
    }
}

static BUILD_INFO: RwLock<AppInfo> = RwLock::new(AppInfo { id: None, name: None, version: None, build: None });

/// Enregistre ce que la compilation sait de l'application. `naflow::main!` le fait pour
/// toi avec la version de ton `Cargo.toml`. Les backends natifs s'en servent pour
/// compléter ce que le système ne fournit pas ; le backend simulé l'ignore.
pub fn register_build_info(info: AppInfo) {
    *BUILD_INFO.write().unwrap_or_else(PoisonError::into_inner) = info;
}

/// Ce qui a été enregistré par [`register_build_info`].
pub fn build_info() -> AppInfo {
    BUILD_INFO.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Informations sur l'application courante.
pub fn info() -> AppInfo {
    backend().application()
}
