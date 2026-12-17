//! Le catalogue des modules natifs ([RFC 0005](https://github.com/Quentindurant/Naflow/blob/main/docs/rfc/0005-parite-expo-et-au-dela.md)) :
//! leur nom dans `naflow.toml`, les permissions Android qu'ils déclarent et les textes
//! d'explication qu'iOS exige.
//!
//! Une permission n'est déclarée **que** si le module qui en a besoin est listé dans
//! `naflow.toml` : une app n'a jamais plus de droits que nécessaire.

use std::fmt;

macro_rules! modules {
    ($(
        $(#[$doc:meta])*
        $variant:ident => $name:literal,
            android: [$($perm:literal),* $(,)?],
            ios: [$($key:literal),* $(,)?];
    )*) => {
        /// Un module natif activable dans la section `[modules]` de `naflow.toml`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Module {
            $( $(#[$doc])* $variant, )*
        }

        impl Module {
            /// Tous les modules connus, dans l'ordre du catalogue.
            pub const ALL: &'static [Module] = &[$(Module::$variant),*];

            /// Le nom du module dans `naflow.toml` (`camera`, `secure_store`…).
            pub fn name(self) -> &'static str {
                match self { $(Module::$variant => $name,)* }
            }

            /// Les permissions Android déclarées dans le manifeste quand le module est actif.
            pub fn android_permissions(self) -> &'static [&'static str] {
                match self { $(Module::$variant => &[$($perm),*],)* }
            }

            /// Les clés `Info.plist` qu'iOS exige (texte expliquant pourquoi l'app demande
            /// l'accès). Une clé présente ⇒ la `raison` est obligatoire dans `naflow.toml`.
            pub fn ios_usage_keys(self) -> &'static [&'static str] {
                match self { $(Module::$variant => &[$($key),*],)* }
            }
        }
    };
}

modules! {
    // --- Système ---
    /// Modèle, système, langue de l'appareil.
    Device => "device", android: [], ios: [];
    /// Version et numéro de build de l'app.
    Application => "application", android: [], ios: [];
    /// Ouvrir une URL, recevoir les liens profonds.
    Linking => "linking", android: [], ios: [];
    /// Presse-papiers.
    Clipboard => "clipboard", android: [], ios: [];
    /// Retour haptique (vibrations courtes).
    Haptics => "haptics", android: ["android.permission.VIBRATE"], ios: [];
    /// Empêcher la mise en veille de l'écran (drapeau de la fenêtre : aucune permission).
    KeepAwake => "keep_awake", android: [], ios: [];
    /// Niveau et état de la batterie.
    Battery => "battery", android: [], ios: [];
    /// État de la connexion réseau.
    Network => "network", android: ["android.permission.ACCESS_NETWORK_STATE"], ios: [];
    /// Langue, région, fuseau horaire.
    Localization => "localization", android: [], ios: [];
    // --- Interface système ---
    /// Couleur et style de la barre d'état.
    StatusBar => "status_bar", android: [], ios: [];
    /// Écran de lancement (maintien, masquage).
    SplashScreen => "splash_screen", android: [], ios: [];
    /// Verrouillage de l'orientation.
    ScreenOrientation => "screen_orientation", android: [], ios: [];
    /// Couleurs des barres système.
    SystemUi => "system_ui", android: [], ios: [];
    /// Luminosité de l'écran pour l'app.
    Brightness => "brightness", android: [], ios: [];
    // --- Stockage ---
    /// Stockage clé-valeur persistant.
    Storage => "storage", android: [], ios: [];
    /// Secrets chiffrés (Android Keystore, iOS Keychain).
    SecureStore => "secure_store", android: [], ios: [];
    /// Fichiers de l'app (documents, cache).
    FileSystem => "file_system", android: [], ios: [];
    /// Base SQLite locale.
    Sqlite => "sqlite", android: [], ios: [];
    // --- Réseau et identité ---
    /// Requêtes HTTP(S).
    Fetch => "fetch", android: ["android.permission.INTERNET"], ios: [];
    /// WebSocket.
    WebSocket => "websocket", android: ["android.permission.INTERNET"], ios: [];
    /// Connexion OAuth 2 + PKCE dans le navigateur système.
    AuthSession => "auth_session", android: ["android.permission.INTERNET"], ios: [];
    /// Ouvrir une page dans un navigateur intégré (Custom Tabs, SFSafariViewController).
    WebBrowser => "web_browser", android: [], ios: [];
    /// Hachage, aléa cryptographique.
    Crypto => "crypto", android: [], ios: [];
    /// Biométrie (empreinte, Face ID).
    LocalAuthentication => "local_authentication",
        android: ["android.permission.USE_BIOMETRIC"],
        ios: ["NSFaceIDUsageDescription"];
    // --- Capteurs ---
    /// Position GPS.
    Location => "location",
        android: ["android.permission.ACCESS_COARSE_LOCATION", "android.permission.ACCESS_FINE_LOCATION"],
        ios: ["NSLocationWhenInUseUsageDescription"];
    /// Accéléromètre.
    Accelerometer => "accelerometer", android: [], ios: [];
    /// Gyroscope.
    Gyroscope => "gyroscope", android: [], ios: [];
    /// Magnétomètre (boussole).
    Magnetometer => "magnetometer", android: [], ios: [];
    /// Baromètre.
    Barometer => "barometer", android: [], ios: [];
    /// Podomètre.
    Pedometer => "pedometer",
        android: ["android.permission.ACTIVITY_RECOGNITION"],
        ios: ["NSMotionUsageDescription"];
    // --- Médias ---
    /// Caméra.
    Camera => "camera", android: ["android.permission.CAMERA"], ios: ["NSCameraUsageDescription"];
    /// Choisir une photo ou une vidéo (sélecteur du système, sans permission).
    ImagePicker => "image_picker", android: [], ios: [];
    /// Lire et enregistrer dans la galerie.
    MediaLibrary => "media_library",
        android: ["android.permission.READ_MEDIA_IMAGES", "android.permission.READ_MEDIA_VIDEO"],
        ios: ["NSPhotoLibraryUsageDescription", "NSPhotoLibraryAddUsageDescription"];
    /// Lecture audio.
    Audio => "audio", android: [], ios: [];
    /// Enregistrement audio.
    Microphone => "microphone",
        android: ["android.permission.RECORD_AUDIO"],
        ios: ["NSMicrophoneUsageDescription"];
    /// Lecture vidéo.
    Video => "video", android: [], ios: [];
    /// Redimensionner, recadrer, compresser des images.
    ImageManipulator => "image_manipulator", android: [], ios: [];
    // --- Communication ---
    /// Notifications locales et push.
    Notifications => "notifications", android: ["android.permission.POST_NOTIFICATIONS"], ios: [];
    /// Partager du contenu vers une autre app.
    Sharing => "sharing", android: [], ios: [];
    /// Contacts.
    Contacts => "contacts", android: ["android.permission.READ_CONTACTS"], ios: ["NSContactsUsageDescription"];
    /// Calendrier.
    Calendar => "calendar",
        android: ["android.permission.READ_CALENDAR", "android.permission.WRITE_CALENDAR"],
        ios: ["NSCalendarsUsageDescription", "NSCalendarsFullAccessUsageDescription"];
    /// Préparer un SMS.
    Sms => "sms", android: [], ios: [];
    /// Préparer un e-mail.
    MailComposer => "mail_composer", android: [], ios: [];
    /// Imprimer.
    Print => "print", android: [], ios: [];
}

impl Module {
    /// Retrouve un module par son nom dans `naflow.toml`.
    pub fn from_name(name: &str) -> Option<Module> {
        Module::ALL.iter().copied().find(|m| m.name() == name)
    }

    /// `true` si le module accède à des données personnelles ou à un capteur sensible :
    /// une `raison` (affichée à l'utilisateur) est alors obligatoire.
    pub fn requires_reason(self) -> bool {
        !self.ios_usage_keys().is_empty()
    }

    /// Le nom connu le plus proche (au plus 2 lettres d'écart), pour suggérer une correction.
    pub fn suggest(name: &str) -> Option<Module> {
        Module::ALL
            .iter()
            .copied()
            .map(|m| (edit_distance(name, m.name()), m))
            .filter(|(d, _)| *d <= 2)
            .min_by_key(|(d, _)| *d)
            .map(|(_, m)| m)
    }
}

impl fmt::Display for Module {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Distance de Levenshtein (petites chaînes).
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            cur[j + 1] = (prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_uniques_et_retrouvables() {
        for m in Module::ALL {
            assert_eq!(Module::from_name(m.name()), Some(*m));
            assert_eq!(Module::ALL.iter().filter(|o| o.name() == m.name()).count(), 1);
        }
        assert_eq!(Module::from_name("inconnu"), None);
    }

    #[test]
    fn permissions_sensibles_exigent_une_raison() {
        assert!(Module::Camera.requires_reason());
        assert!(Module::Location.requires_reason());
        assert!(Module::Microphone.requires_reason());
        assert!(!Module::Clipboard.requires_reason());
        assert!(!Module::Notifications.requires_reason());
        // La lecture audio ne demande pas le micro (permissions minimales).
        assert!(Module::Audio.android_permissions().is_empty());
    }

    #[test]
    fn suggestion_de_correction() {
        assert_eq!(Module::suggest("camra"), Some(Module::Camera));
        assert_eq!(Module::suggest("secure_stor"), Some(Module::SecureStore));
        assert_eq!(Module::suggest("zzzzzzzz"), None);
    }
}
