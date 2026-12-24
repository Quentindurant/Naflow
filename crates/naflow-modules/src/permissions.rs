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

    /// Le module de `naflow.toml` qui déclare cette permission (`camera = { raison = "…" }`
    /// sous `[modules]`) ; `None` si aucun ne la déclare encore (position en arrière-plan).
    pub const fn module(self) -> Option<&'static str> {
        match self {
            Permission::Camera => Some("camera"),
            Permission::Microphone => Some("microphone"),
            Permission::Location => Some("location"),
            Permission::LocationBackground => None,
            Permission::Notifications => Some("notifications"),
            Permission::Contacts => Some("contacts"),
            Permission::Calendar => Some("calendar"),
            Permission::MediaLibrary => Some("media_library"),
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

impl Permission {
    /// Les permissions Android **à l'exécution** qui décident de l'état sur un téléphone de
    /// niveau d'API `api` ; liste vide : rien à accorder à ce niveau, la permission est
    /// acquise (notifications avant Android 13).
    ///
    /// Limite : la galerie avant Android 13 dépend de `READ_EXTERNAL_STORAGE`, que le
    /// manifeste ne déclare pas encore ; elle y est donc vue comme non accordée.
    pub fn android_runtime_permissions(self, api: u32) -> &'static [&'static str] {
        match self {
            // POST_NOTIFICATIONS n'existe qu'à partir d'Android 13 (API 33).
            Permission::Notifications if api < 33 => &[],
            // Arrière-plan : permission à part depuis Android 10 ; avant, la position suffit.
            Permission::LocationBackground if api < 29 => Permission::Location.android_permissions(),
            _ => self.android_permissions(),
        }
    }

    /// La position est accordée dès que la position approximative l'est (l'utilisateur peut
    /// refuser la position précise) ; les autres exigent toutes leurs permissions Android.
    const fn granted_with_any(self) -> bool {
        matches!(self, Permission::Location)
    }
}

/// Ce qu'Android dit d'une permission : accordée (`checkSelfPermission`), et faut-il
/// expliquer avant de redemander (`shouldShowRequestPermissionRationale`, vrai après un
/// premier refus).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AndroidState {
    pub granted: bool,
    pub rationale: bool,
}

/// L'état de `permission` d'après les réponses d'Android, une par nom de
/// [`Permission::android_runtime_permissions`].
///
/// Android ne distingue pas « jamais demandée » de « refusée définitivement » : les deux
/// répondent « non accordée, pas d'explication ». Sans trace des demandes faites (qui
/// viendra avec la demande elle-même, B-098b), c'est [`PermissionStatus::Undetermined`].
pub fn android_status(permission: Permission, states: &[AndroidState]) -> PermissionStatus {
    let granted =
        if permission.granted_with_any() { states.iter().any(|s| s.granted) } else { states.iter().all(|s| s.granted) };
    if granted {
        PermissionStatus::Granted
    } else if states.iter().any(|s| !s.granted && s.rationale) {
        PermissionStatus::Denied
    } else {
        PermissionStatus::Undetermined
    }
}

/// L'état de `permission` juste **après une demande**, en supposant que l'utilisateur a
/// choisi : sans explication attendue, une permission non accordée ne peut plus être
/// redemandée ([`PermissionStatus::DeniedForever`]).
///
/// Attention : une fenêtre **fermée sans choix** donne le même état sans être un refus
/// (B-098e). Le backend Android utilise [`android_request_outcome`], qui tient compte des
/// refus déjà connus.
pub fn android_status_after_request(permission: Permission, states: &[AndroidState]) -> PermissionStatus {
    match android_status(permission, states) {
        PermissionStatus::Undetermined => PermissionStatus::DeniedForever,
        other => other,
    }
}

/// L'état de `permission` quand l'app sait si elle a **déjà été refusée** (repère gardé
/// d'une session à l'autre, B-098c) : non accordée, sans explication attendue et déjà
/// refusée, elle l'est définitivement.
pub fn android_status_known(permission: Permission, states: &[AndroidState], refused_before: bool) -> PermissionStatus {
    match android_status(permission, states) {
        PermissionStatus::Undetermined if refused_before => PermissionStatus::DeniedForever,
        other => other,
    }
}

/// L'état après une demande. Seul un refus déjà connu permet de conclure au refus
/// définitif, que la fenêtre du système se soit affichée ou non :
/// - sans fenêtre, Android a pu répondre seul, ou la fenêtre est très lente (B-098d) ;
/// - avec fenêtre, « non accordée, sans explication attendue » est aussi l'état d'une fenêtre
///   **fermée sans choix** (retour, toucher à côté), qu'Android ne compte pas comme un refus
///   (B-098e). Un premier vrai refus, lui, laisse toujours une explication attendue : il
///   rend `Denied`, et pose le repère.
///
/// `dialog_seen` ne change donc pas le résultat ; il est gardé pour les journaux et la suite.
pub fn android_request_outcome(
    permission: Permission,
    states: &[AndroidState],
    dialog_seen: bool,
    refused_before: bool,
) -> PermissionStatus {
    let _ = dialog_seen;
    android_status_known(permission, states, refused_before)
}

/// Le repère « déjà refusée » à garder après avoir vu `status` : effacé quand elle est
/// accordée (si l'utilisateur la retire ensuite dans les réglages, la fenêtre pourra de
/// nouveau s'afficher), posé quand elle est refusée, inchangé sinon.
pub fn refused_flag_after(status: PermissionStatus) -> Option<bool> {
    match status {
        PermissionStatus::Granted => Some(false),
        PermissionStatus::Denied | PermissionStatus::DeniedForever => Some(true),
        PermissionStatus::Undetermined => None,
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
