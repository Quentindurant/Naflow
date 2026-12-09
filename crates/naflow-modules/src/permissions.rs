//! Permissions typées, demandées **au moment de l'usage** (RFC 0005).
//!
//! ```
//! use naflow_modules::{mock::MockBackend, permissions, Permission, PermissionStatus};
//!
//! # let simule = MockBackend::new();
//! # let _garde = simule.install();
//! permissions::request(Permission::Camera, |reponse| match reponse {
//!     Ok(statut) if statut.is_granted() => println!("on peut filmer"),
//!     Ok(PermissionStatus::DeniedForever) => println!("à réactiver dans les réglages"),
//!     Ok(_) => println!("refusée, on pourra redemander"),
//!     Err(e) => println!("{e}"),
//! });
//! ```
//!
//! Une permission n'est déclarée dans le manifeste Android ou le `Info.plist` que si le
//! module correspondant est listé dans `naflow.toml` (crate `naflow-config`).

use crate::{backend, Result};

/// Fonction appelée avec la réponse de l'utilisateur.
pub type Callback = Box<dyn FnOnce(Result<PermissionStatus>) + Send + 'static>;

/// Une permission que l'utilisateur doit accorder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Permission {
    /// Caméra.
    Camera,
    /// Micro.
    Microphone,
    /// Position pendant l'utilisation de l'app.
    Location,
    /// Position en arrière-plan.
    LocationBackground,
    /// Afficher des notifications.
    Notifications,
    /// Lire les contacts.
    Contacts,
    /// Lire et écrire le calendrier.
    Calendar,
    /// Lire la galerie photo et vidéo.
    MediaLibrary,
}

impl Permission {
    /// Toutes les permissions connues.
    pub const ALL: [Permission; 8] = [
        Permission::Camera,
        Permission::Microphone,
        Permission::Location,
        Permission::LocationBackground,
        Permission::Notifications,
        Permission::Contacts,
        Permission::Calendar,
        Permission::MediaLibrary,
    ];

    /// Nom en français, pour les messages : « la caméra ».
    pub const fn label(self) -> &'static str {
        match self {
            Permission::Camera => "la caméra",
            Permission::Microphone => "le micro",
            Permission::Location => "la position",
            Permission::LocationBackground => "la position en arrière-plan",
            Permission::Notifications => "les notifications",
            Permission::Contacts => "les contacts",
            Permission::Calendar => "le calendrier",
            Permission::MediaLibrary => "la galerie",
        }
    }

    /// Permissions Android à demander à l'exécution (identiques à celles que `naflow-config`
    /// écrit dans le manifeste).
    pub const fn android_permissions(self) -> &'static [&'static str] {
        match self {
            Permission::Camera => &["android.permission.CAMERA"],
            Permission::Microphone => &["android.permission.RECORD_AUDIO"],
            Permission::Location => {
                &["android.permission.ACCESS_COARSE_LOCATION", "android.permission.ACCESS_FINE_LOCATION"]
            }
            Permission::LocationBackground => &["android.permission.ACCESS_BACKGROUND_LOCATION"],
            Permission::Notifications => &["android.permission.POST_NOTIFICATIONS"],
            Permission::Contacts => &["android.permission.READ_CONTACTS"],
            Permission::Calendar => &["android.permission.READ_CALENDAR", "android.permission.WRITE_CALENDAR"],
            Permission::MediaLibrary => {
                &["android.permission.READ_MEDIA_IMAGES", "android.permission.READ_MEDIA_VIDEO"]
            }
        }
    }
}

/// Où en est une permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PermissionStatus {
    /// Jamais demandée : la demander affichera la fenêtre du système.
    Undetermined,
    /// Accordée.
    Granted,
    /// Refusée, mais on peut redemander.
    Denied,
    /// Refusée définitivement : seul l'utilisateur peut la réactiver, dans les réglages.
    DeniedForever,
}

impl PermissionStatus {
    /// `true` si l'app peut utiliser la fonctionnalité.
    pub const fn is_granted(self) -> bool {
        matches!(self, PermissionStatus::Granted)
    }

    /// `true` si une demande peut encore afficher la fenêtre du système.
    pub const fn can_ask_again(self) -> bool {
        matches!(self, PermissionStatus::Undetermined | PermissionStatus::Denied)
    }
}

/// État d'une permission, sans rien demander.
pub fn status(permission: Permission) -> Result<PermissionStatus> {
    backend().permission_status(permission)
}

/// Demande une permission ; `done` reçoit la réponse **sur le thread de l'interface**.
/// Si elle est déjà accordée ou refusée définitivement, aucune fenêtre ne s'affiche et
/// `done` est appelé tout de suite.
pub fn request(permission: Permission, done: impl FnOnce(Result<PermissionStatus>) + Send + 'static) {
    backend().request_permission(permission, Box::new(done));
}
