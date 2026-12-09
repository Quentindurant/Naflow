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
    /// Commit git du code de l'app au moment du build (`3f2a9c1b7d04`, suivi de `-dirty` s'il
    /// y avait des modifications non commitées). Fourni par `naflow build`.
    pub commit: Option<String>,
    /// Date du build (`AAAA-MM-JJ`, UTC). Fournie par `naflow build`.
    pub build_date: Option<String>,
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

    /// Avec un commit git.
    pub fn with_commit(mut self, commit: impl Into<String>) -> Self {
        self.commit = Some(commit.into());
        self
    }

    /// Avec une date de build.
    pub fn with_build_date(mut self, date: impl Into<String>) -> Self {
        self.build_date = Some(date.into());
        self
    }

    /// Une ligne lisible pour les journaux et les rapports de bug :
    /// `dev.naflow.demo 1.2.0 (build 7, commit 3f2a9c1b7d04, 2026-12-09)`.
    pub fn summary(&self) -> String {
        let mut details: Vec<String> = Vec::new();
        if let Some(b) = &self.build {
            details.push(format!("build {b}"));
        }
        if let Some(c) = &self.commit {
            details.push(format!("commit {c}"));
        }
        if let Some(d) = &self.build_date {
            details.push(d.clone());
        }
        let head = [self.id.as_deref().or(self.name.as_deref()), self.version.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ");
        let head = if head.is_empty() { "app".to_string() } else { head };
        if details.is_empty() {
            head
        } else {
            format!("{head} ({})", details.join(", "))
        }
    }

    /// Complète les champs inconnus avec ceux de `fallback`.
    pub fn or(self, fallback: AppInfo) -> AppInfo {
        AppInfo {
            id: self.id.or(fallback.id),
            name: self.name.or(fallback.name),
            version: self.version.or(fallback.version),
            build: self.build.or(fallback.build),
            commit: self.commit.or(fallback.commit),
            build_date: self.build_date.or(fallback.build_date),
        }
    }
}

static BUILD_INFO: RwLock<AppInfo> =
    RwLock::new(AppInfo { id: None, name: None, version: None, build: None, commit: None, build_date: None });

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
