//! # `naflow.toml` : la configuration d'une app Naflow
//!
//! Un seul fichier décrit l'app, comme `app.json` pour Expo
//! ([RFC 0005](https://github.com/Quentindurant/Naflow/blob/main/docs/rfc/0005-parite-expo-et-au-dela.md)).
//! Il contient l'identité de l'app, l'écran de lancement, les modules natifs (qui
//! décident des permissions), les liens profonds et la coque web. Cette crate le
//! **lit**, le **valide**, avec des erreurs en français qui disent quoi corriger, et
//! **génère** ce que chaque plateforme attend : métadonnées `cargo-apk` (manifeste
//! Android) et `Info.plist` (iOS).
//!
//! ```
//! let config = naflow_config::AppConfig::from_toml(r##"
//!     [app]
//!     nom = "Mon App"
//!     identifiant = "fr.exemple.monapp"
//!     version = "1.2.0"
//!     couleur = "#4F46E5"
//!
//!     [modules]
//!     camera = { raison = "Scanner les tickets de caisse" }
//!     haptics = true
//!
//!     [liens]
//!     schema = "monapp"
//! "##)?;
//!
//! assert_eq!(config.id(), "fr.exemple.monapp");
//! assert!(config.android_permissions().contains("android.permission.CAMERA"));
//! assert!(config.cargo_apk_metadata().contains("android.permission.CAMERA"));
//! assert!(config.ios_info_plist().contains("NSCameraUsageDescription"));
//! # Ok::<(), naflow_config::Errors>(())
//! ```
//!
//! Les noms de champs existent en français et en anglais (`nom`/`name`,
//! `identifiant`/`id`, `couleur`/`color`, `raison`/`reason`…). Un champ inconnu est une
//! erreur : une faute de frappe ne passe pas inaperçue.
//!
//! ## Sécurité
//! - Une permission n'est déclarée que si le module qui en a besoin est actif ; les
//!   modules sensibles (caméra, localisation, contacts…) exigent une `raison`.
//! - `naflow.toml` est versionné et embarqué : tout ce qui **ressemble à un secret**
//!   (clé d'API, jeton GitHub, clé privée, champ `token`/`password`…) est refusé.
//! - Le trafic HTTP non chiffré est interdit dans le manifeste Android, sauf si la coque
//!   web pointe vers un serveur de développement local.
//! - Les chemins (icône, image) doivent rester dans le projet.
#![forbid(unsafe_code)]

mod module;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use serde::Deserialize;

pub use module::Module;

/// Taille maximale acceptée pour `naflow.toml` (protection contre un fichier aberrant).
pub const MAX_FILE_SIZE: u64 = 256 * 1024;

/// Dossier de ressources Android généré depuis `naflow.toml` (icône de l'app), relatif au
/// projet. Écrit par `naflow sync` et `naflow build` ; à ne pas versionner.
pub const ANDROID_RES_DIR: &str = ".naflow/android/res";

/// Nom de la ressource de l'icône de l'app (`@mipmap/ic_launcher`).
pub const ANDROID_ICON_RESOURCE: &str = "@mipmap/ic_launcher";

// ---------------------------------------------------------------------------------------
// Erreurs
// ---------------------------------------------------------------------------------------

/// Une erreur de configuration, rattachée au champ concerné.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// Le champ (`app.identifiant`, `modules.camera`…), ou `naflow.toml` pour une
    /// erreur de syntaxe.
    pub field: String,
    /// Ce qui ne va pas, et comment corriger.
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} : {}", self.field, self.message)
    }
}

/// Toutes les erreurs trouvées dans `naflow.toml` (elles sont signalées en une fois).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Errors(pub Vec<Error>);

impl Errors {
    /// `true` si une erreur concerne `field`.
    pub fn concerns(&self, field: &str) -> bool {
        self.0.iter().any(|e| e.field == field)
    }
}

impl fmt::Display for Errors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let n = self.0.len();
        writeln!(f, "naflow.toml contient {n} erreur{} :", if n > 1 { "s" } else { "" })?;
        for e in &self.0 {
            writeln!(f, "  - {e}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Errors {}

struct Collector(Vec<Error>);

impl Collector {
    fn push(&mut self, field: impl Into<String>, message: impl Into<String>) {
        self.0.push(Error { field: field.into(), message: message.into() });
    }
}

// ---------------------------------------------------------------------------------------
// Fichier brut (serde)
// ---------------------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    app: RawApp,
    #[serde(default, alias = "splash")]
    ecran_de_lancement: Option<RawSplash>,
    #[serde(default)]
    modules: BTreeMap<String, RawModule>,
    #[serde(default, alias = "links")]
    liens: Option<RawLinks>,
    #[serde(default)]
    web: Option<RawWeb>,
    #[serde(default)]
    android: Option<RawAndroid>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawApp {
    #[serde(alias = "name")]
    nom: String,
    #[serde(alias = "id")]
    identifiant: String,
    version: String,
    #[serde(default, alias = "icon")]
    icone: Option<String>,
    #[serde(default, alias = "adaptive_icon")]
    icone_adaptative: Option<String>,
    #[serde(default, alias = "icon_background")]
    fond_icone: Option<String>,
    #[serde(default, alias = "color")]
    couleur: Option<String>,
    #[serde(default)]
    orientation: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSplash {
    #[serde(default)]
    image: Option<String>,
    #[serde(default, alias = "background")]
    fond: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawModule {
    Enabled(bool),
    Details(RawModuleDetails),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawModuleDetails {
    #[serde(default, alias = "reason")]
    raison: Option<String>,
    /// `fetch` (RFC 0007) : hôtes autorisés.
    #[serde(default, alias = "hosts")]
    hotes: Option<Vec<String>>,
    /// `fetch` : taille maximale d'une réponse (`"20 Mio"`).
    #[serde(default, alias = "max_size")]
    taille_max: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLinks {
    #[serde(default, alias = "scheme")]
    schema: Option<String>,
    #[serde(default, alias = "domains")]
    domaines: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWeb {
    url: String,
    #[serde(default, alias = "scope")]
    perimetre: Option<String>,
    #[serde(default, alias = "bridge")]
    pont: Option<Vec<String>>,
}

/// Méthodes que le pont `window.naflow` peut ouvrir à un site (`[web] pont`). Doit rester
/// égal à `naflow_modules::json::METHODS` (vérifié par un test de `naflow-web-bridge`).
pub const BRIDGE_METHODS: &[&str] = &[
    "device.info",
    "application.info",
    "permissions.status",
    "haptics.impact",
    "haptics.notification",
    "haptics.selection",
    "keepAwake.activate",
    "keepAwake.deactivate",
    "clipboard.getString",
    "clipboard.setString",
    "linking.getInitialURL",
    "linking.openURL",
    "permissions.request",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAndroid {
    #[serde(default, alias = "min_sdk")]
    sdk_min: Option<u32>,
    #[serde(default, alias = "target_sdk")]
    sdk_cible: Option<u32>,
    #[serde(default, alias = "abis")]
    architectures: Option<Vec<String>>,
}

// ---------------------------------------------------------------------------------------
// Configuration validée
// ---------------------------------------------------------------------------------------

/// Version de l'app (`X.Y.Z`, chaque nombre ≤ 255 pour le `versionCode` Android).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    /// Majeure.
    pub major: u8,
    /// Mineure.
    pub minor: u8,
    /// Correctif.
    pub patch: u8,
}

impl Version {
    /// `versionCode` Android, même formule que `cargo-apk` :
    /// `1 << 24 | majeure << 16 | mineure << 8 | correctif`.
    pub fn android_version_code(self) -> u32 {
        1 << 24 | u32::from(self.major) << 16 | u32::from(self.minor) << 8 | u32::from(self.patch)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Couleur `#RRGGBB` ou `#RRGGBBAA`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    /// Rouge.
    pub r: u8,
    /// Vert.
    pub g: u8,
    /// Bleu.
    pub b: u8,
    /// Opacité (255 = opaque).
    pub a: u8,
}

impl Color {
    /// Forme `#RRGGBBAA`.
    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
    }

    /// Entier ARGB 32 bits, le format des couleurs Android (`android.graphics.Color`).
    pub fn to_argb(self) -> u32 {
        u32::from(self.a) << 24 | u32::from(self.r) << 16 | u32::from(self.g) << 8 | u32::from(self.b)
    }
}

/// Orientation autorisée de l'app.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Orientation {
    /// Suit l'appareil (par défaut).
    #[default]
    Auto,
    /// Portrait uniquement.
    Portrait,
    /// Paysage uniquement.
    Landscape,
}

/// Écran de lancement.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Splash {
    /// Image centrée (chemin relatif au projet, PNG).
    pub image: Option<String>,
    /// Couleur de fond.
    pub background: Option<Color>,
}

/// Réglages d'un module actif.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ModuleConfig {
    /// Pourquoi l'app demande cet accès (affiché à l'utilisateur ; obligatoire pour les
    /// modules sensibles).
    pub reason: Option<String>,
    /// `fetch` (RFC 0007) : hôtes que l'app peut joindre (`api.x.fr`, `*.x.fr`). Rien
    /// n'est autorisé par défaut.
    pub hosts: Vec<String>,
    /// `fetch` : taille maximale d'une réponse, en octets (10 Mio par défaut).
    pub max_response: Option<u64>,
}

/// Liens profonds.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Links {
    /// Schéma personnalisé : `monapp` pour `monapp://…`.
    pub scheme: Option<String>,
    /// Domaines dont les liens `https://` ouvrent l'app (App Links / Universal Links).
    pub domains: Vec<String>,
}

/// Architecture de processeur Android pour laquelle l'app est compilée.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AndroidAbi {
    /// ARM 64 bits (`arm64-v8a`) : la quasi-totalité des téléphones récents.
    Arm64,
    /// ARM 32 bits (`armeabi-v7a`) : anciens téléphones d'entrée de gamme.
    Armv7,
    /// x86 64 bits : émulateurs sur PC (Intel / AMD).
    X86_64,
    /// x86 32 bits : anciens émulateurs.
    X86,
}

impl AndroidAbi {
    /// Toutes les architectures, dans l'ordre d'importance.
    pub const ALL: [AndroidAbi; 4] = [AndroidAbi::Arm64, AndroidAbi::Armv7, AndroidAbi::X86_64, AndroidAbi::X86];

    /// Nom court utilisé dans `naflow.toml` : `"arm64"`, `"armv7"`, `"x86_64"`, `"x86"`.
    pub const fn name(self) -> &'static str {
        match self {
            AndroidAbi::Arm64 => "arm64",
            AndroidAbi::Armv7 => "armv7",
            AndroidAbi::X86_64 => "x86_64",
            AndroidAbi::X86 => "x86",
        }
    }

    /// Cible Rust correspondante.
    pub const fn rust_target(self) -> &'static str {
        match self {
            AndroidAbi::Arm64 => "aarch64-linux-android",
            AndroidAbi::Armv7 => "armv7-linux-androideabi",
            AndroidAbi::X86_64 => "x86_64-linux-android",
            AndroidAbi::X86 => "i686-linux-android",
        }
    }

    /// Reconnaît le nom court, le nom Android (`arm64-v8a`) ou la cible Rust.
    pub fn from_name(name: &str) -> Option<AndroidAbi> {
        let name = name.trim().to_ascii_lowercase();
        AndroidAbi::ALL.into_iter().find(|abi| {
            let android = match abi {
                AndroidAbi::Arm64 => "arm64-v8a",
                AndroidAbi::Armv7 => "armeabi-v7a",
                AndroidAbi::X86_64 => "x86_64",
                AndroidAbi::X86 => "x86",
            };
            name == abi.name() || name == android || name == abi.rust_target()
        })
    }
}

/// Réglages propres à Android.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AndroidConfig {
    /// Version minimale d'Android (API). Par défaut 26 (Android 8).
    pub min_sdk: u32,
    /// Version cible (API). Par défaut 34.
    pub target_sdk: u32,
    /// Architectures compilées. Par défaut ARM 64 bits seulement.
    pub abis: Vec<AndroidAbi>,
}

impl Default for AndroidConfig {
    fn default() -> Self {
        Self { min_sdk: 26, target_sdk: 34, abis: vec![AndroidAbi::Arm64] }
    }
}

/// Icône adaptative Android (8.0 et plus) : un avant-plan « maskable » et une couleur de fond.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdaptiveIcon {
    /// Avant-plan : PNG carré plein cadre, contenu utile dans le cercle central de 80 %
    /// (icône « maskable » du web), chemin relatif au projet.
    pub foreground: String,
    /// Fond, derrière l'avant-plan (blanc par défaut).
    pub background: Color,
}

/// Une configuration d'app lue et validée.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppConfig {
    name: String,
    id: String,
    version: Version,
    icon: Option<String>,
    adaptive_icon: Option<AdaptiveIcon>,
    color: Option<Color>,
    orientation: Orientation,
    splash: Option<Splash>,
    modules: BTreeMap<Module, ModuleConfig>,
    links: Links,
    web: Option<naflow_web::WebShell>,
    /// Méthodes du pont `window.naflow` (`[web] pont`) : `None` = liste par défaut du pont,
    /// vide = pont coupé.
    web_bridge: Option<Vec<String>>,
    android: AndroidConfig,
}

impl AppConfig {
    /// Lit et valide un fichier `naflow.toml`.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, Errors> {
        let path = path.as_ref();
        let fail = |message: String| Errors(vec![Error { field: path.display().to_string(), message }]);
        let size = std::fs::metadata(path).map_err(|e| fail(format!("fichier illisible ({e})")))?.len();
        if size > MAX_FILE_SIZE {
            return Err(fail(format!("fichier trop gros ({size} octets, maximum {MAX_FILE_SIZE})")));
        }
        let text = std::fs::read_to_string(path).map_err(|e| fail(format!("fichier illisible ({e})")))?;
        Self::from_toml(&text)
    }

    /// Lit et valide le contenu d'un `naflow.toml`.
    pub fn from_toml(text: &str) -> Result<Self, Errors> {
        let syntax = |e: toml::de::Error| {
            let line = e.span().and_then(|span| text.get(..span.start)).map(|before| before.matches('\n').count() + 1);
            Errors(vec![Error {
                field: match line {
                    Some(l) => format!("naflow.toml, ligne {l}"),
                    None => "naflow.toml".into(),
                },
                message: translate_serde_message(e.message()),
            }])
        };
        // 1. Aucun secret, où qu'il soit (avant même de vérifier la structure).
        let table: toml::Table = toml::from_str(text).map_err(syntax)?;
        let mut errors = Collector(Vec::new());
        find_secrets(&toml::Value::Table(table), "", &mut errors);
        if !errors.0.is_empty() {
            return Err(Errors(errors.0));
        }
        // 2. Structure (champs inconnus, types).
        let raw: RawConfig = toml::from_str(text).map_err(syntax)?;
        // 3. Valeurs.
        let config = validate(raw, &mut errors);
        if errors.0.is_empty() {
            Ok(config)
        } else {
            Err(Errors(errors.0))
        }
    }

    /// Nom affiché de l'app.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Identifiant unique (package Android, bundle id iOS), ex. `fr.exemple.monapp`.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Version de l'app.
    pub fn version(&self) -> Version {
        self.version
    }

    /// Icône (chemin relatif au projet).
    pub fn icon(&self) -> Option<&str> {
        self.icon.as_deref()
    }

    /// Icône adaptative Android (`app.icone_adaptative`, `app.fond_icone`).
    pub fn adaptive_icon(&self) -> Option<&AdaptiveIcon> {
        self.adaptive_icon.as_ref()
    }

    /// `true` si l'app a une icône (simple ou adaptative) : la CLI génère alors les
    /// ressources Android.
    pub fn has_icon(&self) -> bool {
        self.icon.is_some() || self.adaptive_icon.is_some()
    }

    /// Couleur principale.
    pub fn color(&self) -> Option<Color> {
        self.color
    }

    /// Orientation autorisée.
    pub fn orientation(&self) -> Orientation {
        self.orientation
    }

    /// Écran de lancement.
    pub fn splash(&self) -> Option<&Splash> {
        self.splash.as_ref()
    }

    /// Couleur affichée au lancement, avant le premier rendu : `[ecran_de_lancement] fond`.
    /// La coque web en peint sa fenêtre et sa WebView, pour éviter un flash blanc.
    pub fn launch_background(&self) -> Option<Color> {
        self.splash.as_ref().and_then(|s| s.background)
    }

    /// Modules actifs et leurs réglages.
    pub fn modules(&self) -> &BTreeMap<Module, ModuleConfig> {
        &self.modules
    }

    /// `true` si le module est actif.
    pub fn has_module(&self, module: Module) -> bool {
        self.modules.contains_key(&module)
    }

    /// Liens profonds.
    pub fn links(&self) -> &Links {
        &self.links
    }

    /// Coque web (si l'app est un site web empaqueté, RFC 0002).
    pub fn web(&self) -> Option<&naflow_web::WebShell> {
        self.web.as_ref()
    }

    /// Méthodes du pont `window.naflow` ouvertes au site (`[web] pont`) : `None` si la clé est
    /// absente (liste par défaut du pont), une liste vide si le pont est coupé.
    pub fn web_bridge_methods(&self) -> Option<&[String]> {
        self.web_bridge.as_deref()
    }

    /// Réglages Android.
    pub fn android(&self) -> &AndroidConfig {
        &self.android
    }

    /// Permissions Android à déclarer : celles des modules actifs, plus `INTERNET` pour
    /// une coque web.
    pub fn android_permissions(&self) -> BTreeSet<&'static str> {
        let mut perms: BTreeSet<&'static str> =
            self.modules.keys().flat_map(|m| m.android_permissions().iter().copied()).collect();
        if self.web.is_some() {
            perms.insert("android.permission.INTERNET");
        }
        perms
    }

    /// `true` seulement si la coque web pointe vers un serveur de développement local en
    /// `http://` (seul cas où le trafic non chiffré est autorisé).
    pub fn uses_cleartext_traffic(&self) -> bool {
        self.web.as_ref().is_some_and(|w| w.start_url().scheme() == "http")
    }

    /// Métadonnées `[package.metadata.android]` pour `cargo-apk`, à placer dans le
    /// `Cargo.toml` de l'app.
    ///
    /// La version n'y figure pas : `cargo-apk` la prend dans la version du paquet Cargo
    /// (et refuse qu'on la fixe ici). Gardez donc `version` de `Cargo.toml` égale à celle
    /// de `naflow.toml` (la CLI `naflow` le fera pour vous).
    pub fn cargo_apk_metadata(&self) -> String {
        use toml::{Table, Value};
        let s = |v: &str| Value::String(v.to_string());

        let mut sdk = Table::new();
        sdk.insert("min_sdk_version".into(), Value::Integer(self.android.min_sdk.into()));
        sdk.insert("target_sdk_version".into(), Value::Integer(self.android.target_sdk.into()));

        let mut activity = Table::new();
        activity.insert(
            "config_changes".into(),
            s("orientation|screenSize|screenLayout|keyboardHidden|keyboard|uiMode|density"),
        );
        activity.insert(
            "orientation".into(),
            s(match self.orientation {
                Orientation::Auto => "unspecified",
                Orientation::Portrait => "portrait",
                Orientation::Landscape => "landscape",
            }),
        );
        let mut filters = Vec::new();
        let view_filter = |data: Vec<Value>| {
            let mut f = Table::new();
            f.insert("actions".into(), Value::Array(vec![s("android.intent.action.VIEW")]));
            f.insert(
                "categories".into(),
                Value::Array(vec![s("android.intent.category.DEFAULT"), s("android.intent.category.BROWSABLE")]),
            );
            f.insert("data".into(), Value::Array(data));
            Value::Table(f)
        };
        if let Some(scheme) = &self.links.scheme {
            let mut d = Table::new();
            d.insert("scheme".into(), s(scheme));
            filters.push(view_filter(vec![Value::Table(d)]));
        }
        if !self.links.domains.is_empty() {
            let data = self
                .links
                .domains
                .iter()
                .map(|host| {
                    let mut d = Table::new();
                    d.insert("scheme".into(), s("https"));
                    d.insert("host".into(), s(host));
                    Value::Table(d)
                })
                .collect();
            filters.push(view_filter(data));
        }
        if !filters.is_empty() {
            activity.insert("intent_filter".into(), Value::Array(filters));
        }

        let mut application = Table::new();
        application.insert("label".into(), s(&self.name));
        application.insert("theme".into(), s("@android:style/Theme.DeviceDefault.Light.NoActionBar"));
        application.insert("uses_cleartext_traffic".into(), Value::Boolean(self.uses_cleartext_traffic()));
        if self.has_icon() {
            application.insert("icon".into(), s(ANDROID_ICON_RESOURCE));
        }
        application.insert("activity".into(), Value::Table(activity));

        let mut android = Table::new();
        android.insert("package".into(), s(&self.id));
        android.insert(
            "build_targets".into(),
            Value::Array(self.android.abis.iter().map(|abi| s(abi.rust_target())).collect()),
        );
        android.insert("sdk".into(), Value::Table(sdk));
        if self.has_icon() {
            // Ressources générées par la CLI depuis `app.icone` (mipmap/ic_launcher.png) et
            // `app.icone_adaptative` (mipmap-anydpi-v26/ic_launcher.xml).
            android.insert("resources".into(), s(ANDROID_RES_DIR));
        }
        let perms: Vec<Value> = self
            .android_permissions()
            .into_iter()
            .map(|p| {
                let mut t = Table::new();
                t.insert("name".into(), s(p));
                Value::Table(t)
            })
            .collect();
        if !perms.is_empty() {
            android.insert("uses_permission".into(), Value::Array(perms));
        }
        android.insert("application".into(), Value::Table(application));

        let mut metadata = Table::new();
        metadata.insert("android".into(), Value::Table(android));
        let mut package = Table::new();
        package.insert("metadata".into(), Value::Table(metadata));
        let mut root = Table::new();
        root.insert("package".into(), Value::Table(package));
        toml::to_string(&root).unwrap_or_default()
    }

    /// Contenu d'un `Info.plist` iOS : identité, version, orientations, textes des
    /// permissions, schéma d'URL.
    ///
    /// Les domaines des Universal Links vont dans les *entitlements*
    /// (`com.apple.developer.associated-domains`), pas dans ce fichier.
    pub fn ios_info_plist(&self) -> String {
        let mut entries: Vec<(String, String)> = Vec::new();
        let string = |v: &str| format!("<string>{}</string>", xml_escape(v));
        entries.push(("CFBundleIdentifier".into(), string(&self.id)));
        entries.push(("CFBundleName".into(), string(&self.name)));
        entries.push(("CFBundleDisplayName".into(), string(&self.name)));
        entries.push(("CFBundleShortVersionString".into(), string(&self.version.to_string())));
        entries.push(("CFBundleVersion".into(), string("1")));
        entries.push(("CFBundleExecutable".into(), string("$(EXECUTABLE_NAME)")));
        entries.push(("CFBundlePackageType".into(), string("APPL")));
        entries.push(("LSRequiresIPhoneOS".into(), "<true/>".into()));
        let orientations: &[&str] = match self.orientation {
            Orientation::Auto => &[
                "UIInterfaceOrientationPortrait",
                "UIInterfaceOrientationLandscapeLeft",
                "UIInterfaceOrientationLandscapeRight",
            ],
            Orientation::Portrait => &["UIInterfaceOrientationPortrait"],
            Orientation::Landscape => &["UIInterfaceOrientationLandscapeLeft", "UIInterfaceOrientationLandscapeRight"],
        };
        entries.push((
            "UISupportedInterfaceOrientations".into(),
            format!("<array>{}</array>", orientations.iter().map(|o| string(o)).collect::<String>()),
        ));
        for (module, settings) in &self.modules {
            if let Some(reason) = &settings.reason {
                for key in module.ios_usage_keys() {
                    entries.push(((*key).into(), string(reason)));
                }
            }
        }
        if let Some(scheme) = &self.links.scheme {
            entries.push((
                "CFBundleURLTypes".into(),
                format!(
                    "<array><dict><key>CFBundleURLName</key>{}<key>CFBundleURLSchemes</key><array>{}</array></dict></array>",
                    string(&self.id),
                    string(scheme)
                ),
            ));
        }
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\">\n<dict>\n",
        );
        for (key, value) in entries {
            out.push_str(&format!("  <key>{}</key>{}\n", xml_escape(&key), value));
        }
        out.push_str("</dict>\n</plist>\n");
        out
    }
}

// ---------------------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------------------

fn validate(raw: RawConfig, errors: &mut Collector) -> AppConfig {
    let name = raw.app.nom.trim().to_string();
    if name.is_empty() {
        errors.push("app.nom", "le nom de l'app est vide");
    } else if name.chars().count() > 50 {
        errors.push("app.nom", "50 caractères au maximum (le nom s'affiche sous l'icône)");
    } else if name.chars().any(char::is_control) {
        errors.push("app.nom", "caractère de contrôle interdit");
    }

    let id = raw.app.identifiant.trim().to_string();
    if let Err(why) = check_app_id(&id) {
        errors.push("app.identifiant", format!("« {id} » {why} (exemple valide : fr.exemple.monapp)"));
    }

    let version = parse_version(raw.app.version.trim()).unwrap_or_else(|why| {
        errors.push("app.version", format!("« {} » {why} (exemple : 1.2.0)", raw.app.version));
        Version { major: 0, minor: 0, patch: 0 }
    });

    let icon = raw.app.icone.inspect(|p| check_asset_path("app.icone", p, errors));
    let icon_background = raw.app.fond_icone.as_deref().and_then(|c| parse_color("app.fond_icone", c, errors));
    let adaptive_icon = match raw.app.icone_adaptative {
        Some(p) => {
            check_asset_path("app.icone_adaptative", &p, errors);
            Some(AdaptiveIcon {
                foreground: p,
                background: icon_background.unwrap_or(Color { r: 255, g: 255, b: 255, a: 255 }),
            })
        }
        None => {
            if raw.app.fond_icone.is_some() {
                errors.push("app.fond_icone", "n'a d'effet qu'avec app.icone_adaptative".to_string());
            }
            None
        }
    };
    let color = raw.app.couleur.as_deref().and_then(|c| parse_color("app.couleur", c, errors));
    let orientation = match raw.app.orientation.as_deref().map(str::trim) {
        None | Some("auto") | Some("any") => Orientation::Auto,
        Some("portrait") => Orientation::Portrait,
        Some("paysage") | Some("landscape") => Orientation::Landscape,
        Some(other) => {
            errors.push("app.orientation", format!("« {other} » inconnue : « auto », « portrait » ou « paysage »"));
            Orientation::Auto
        }
    };

    let splash = raw.ecran_de_lancement.map(|s| {
        if let Some(p) = &s.image {
            check_asset_path("ecran_de_lancement.image", p, errors);
        }
        Splash {
            image: s.image,
            background: s.fond.as_deref().and_then(|c| parse_color("ecran_de_lancement.fond", c, errors)),
        }
    });

    let mut modules = BTreeMap::new();
    for (key, value) in raw.modules {
        let field = format!("modules.{key}");
        let Some(module) = Module::from_name(&key) else {
            let hint = Module::suggest(&key).map(|m| format!(" (vouliez-vous dire « {m} » ?)")).unwrap_or_default();
            errors.push(field, format!("module inconnu « {key} »{hint}"));
            continue;
        };
        let (reason, hosts, max_size) = match value {
            RawModule::Enabled(false) => continue,
            RawModule::Enabled(true) => (None, None, None),
            RawModule::Details(d) => (d.raison.map(|r| r.trim().to_string()), d.hotes, d.taille_max),
        };
        let mut settings = ModuleConfig::default();
        if module == Module::Fetch {
            match hosts {
                None => errors.push(
                    field.clone(),
                    "rien n'est autorisé par défaut : déclarez les hôtes que l'app joint, ex. fetch = { hotes = [\"api.monsite.fr\"] }",
                ),
                Some(hosts) => settings.hosts = check_fetch_hosts(&field, hosts, errors),
            }
            if let Some(size) = max_size {
                settings.max_response = parse_size(&format!("{field}.taille_max"), &size, errors);
            }
        } else if hosts.is_some() || max_size.is_some() {
            errors.push(field.clone(), "`hotes` et `taille_max` ne concernent que le module fetch");
        }
        match &reason {
            Some(r) if r.is_empty() => errors.push(field, "la raison est vide"),
            Some(r) if r.chars().count() > 200 => {
                errors.push(field, "raison trop longue (200 caractères au maximum)")
            }
            None if module.requires_reason() => errors.push(
                field,
                format!(
                    "ce module accède à des données sensibles : indiquez pourquoi, ex. {key} = {{ raison = \"…\" }} (texte affiché à l'utilisateur)"
                ),
            ),
            _ => {}
        }
        settings.reason = reason;
        modules.insert(module, settings);
    }

    let links = raw
        .liens
        .map(|l| {
            if let Some(scheme) = &l.schema {
                check_scheme(scheme, errors);
            }
            let mut seen = BTreeSet::new();
            for d in &l.domaines {
                if !is_valid_domain(d) {
                    errors.push(
                        "liens.domaines",
                        format!("« {d} » n'est pas un nom de domaine (ex. monapp.exemple.fr, sans https://)"),
                    );
                } else if !seen.insert(d.as_str()) {
                    errors.push("liens.domaines", format!("« {d} » est en double"));
                }
            }
            Links { scheme: l.schema, domains: l.domaines }
        })
        .unwrap_or_default();

    let web_bridge = raw.web.as_ref().and_then(|w| w.pont.clone());
    if let Some(methods) = &web_bridge {
        let mut seen = std::collections::BTreeSet::new();
        for method in methods {
            if !BRIDGE_METHODS.contains(&method.as_str()) {
                errors.push(
                    "web.pont",
                    format!("méthode « {method} » inconnue ; possibles : {}", BRIDGE_METHODS.join(", ")),
                );
            } else if !seen.insert(method.as_str()) {
                errors.push("web.pont", format!("« {method} » est en double"));
            } else if method.starts_with("haptics.") && !modules.contains_key(&Module::Haptics) {
                errors.push(
                    "web.pont",
                    format!("« {method} » fait vibrer le téléphone : ajoute `haptics = true` sous [modules]"),
                );
            }
        }
    }
    let web = raw.web.and_then(|w| {
        let shell = naflow_web::WebShell::new(&w.url).and_then(|shell| match &w.perimetre {
            Some(scope) => shell.with_scope(scope),
            None => Ok(shell),
        });
        match shell {
            Ok(shell) => Some(shell),
            Err(e) => {
                errors.push("web", e.to_string());
                None
            }
        }
    });

    let mut android = AndroidConfig::default();
    if let Some(a) = raw.android {
        if let Some(min) = a.sdk_min {
            if !(21..=36).contains(&min) {
                errors.push("android.sdk_min", "entre 21 (Android 5) et 36");
            }
            android.min_sdk = min;
        }
        if let Some(target) = a.sdk_cible {
            if !(26..=36).contains(&target) {
                errors.push("android.sdk_cible", "entre 26 et 36 (Google Play exige une cible récente)");
            }
            android.target_sdk = target;
        }
        if android.target_sdk < android.min_sdk {
            errors.push("android.sdk_cible", "doit être supérieur ou égal à sdk_min");
        }
        if let Some(names) = a.architectures {
            let mut abis = Vec::new();
            for name in &names {
                match AndroidAbi::from_name(name) {
                    Some(abi) if abis.contains(&abi) => {
                        errors.push("android.architectures", format!("« {name} » apparaît deux fois"));
                    }
                    Some(abi) => abis.push(abi),
                    None => errors.push(
                        "android.architectures",
                        format!("« {name} » inconnue : choisir parmi arm64, armv7, x86_64, x86"),
                    ),
                }
            }
            if names.is_empty() {
                errors.push("android.architectures", "au moins une architecture (arm64 conseillé)");
            }
            if !abis.is_empty() {
                android.abis = abis;
            }
        }
    }

    // L'icône adaptative n'existe qu'à partir d'Android 8 (API 26) : en dessous, il faut aussi
    // l'icône classique, sinon le lanceur ne trouverait pas @mipmap/ic_launcher.
    if adaptive_icon.is_some() && icon.is_none() && android.min_sdk < 26 {
        errors.push(
            "app.icone_adaptative",
            format!("seule, demande android.sdk_min ≥ 26 (ici {}) : ajoute aussi app.icone", android.min_sdk),
        );
    }

    AppConfig {
        name,
        id,
        version,
        icon,
        adaptive_icon,
        color,
        orientation,
        splash,
        modules,
        links,
        web,
        web_bridge,
        android,
    }
}

/// Mots réservés de Java/Kotlin, interdits comme segment d'un package Android.
const JAVA_KEYWORDS: &[&str] = &[
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "void",
    "volatile",
    "while",
];

/// Identifiant valide **à la fois** comme package Android et comme bundle id iOS : au
/// moins deux segments, chacun commençant par une lettre et ne contenant que des lettres
/// ASCII et des chiffres (Android refuse `-`, iOS refuse `_`).
/// `true` si `word` est un mot réservé de Java/Kotlin, interdit comme partie d'un
/// identifiant Android (`class`, `new`, `int`…).
pub fn is_java_keyword(word: &str) -> bool {
    JAVA_KEYWORDS.contains(&word)
}

fn check_app_id(id: &str) -> Result<(), &'static str> {
    if id.len() > 150 {
        return Err("est trop long");
    }
    let segments: Vec<&str> = id.split('.').collect();
    if segments.len() < 2 {
        return Err("doit avoir au moins deux parties séparées par un point");
    }
    for seg in segments {
        let mut chars = seg.chars();
        match chars.next() {
            None => return Err("contient une partie vide"),
            Some(c) if !c.is_ascii_alphabetic() => return Err(": chaque partie doit commencer par une lettre"),
            _ => {}
        }
        if !chars.all(|c| c.is_ascii_alphanumeric()) {
            return Err(": lettres et chiffres uniquement (ni espace, ni tiret, ni accent)");
        }
        if JAVA_KEYWORDS.contains(&seg) {
            return Err("contient un mot réservé de Java (interdit par Android)");
        }
    }
    Ok(())
}

fn parse_version(v: &str) -> Result<Version, &'static str> {
    let parts: Vec<&str> = v.split('.').collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())) {
        return Err("doit être de la forme X.Y.Z");
    }
    let n = |p: &str| p.parse::<u8>().map_err(|_| "chaque nombre doit être ≤ 255");
    Ok(Version { major: n(parts[0])?, minor: n(parts[1])?, patch: n(parts[2])? })
}

fn parse_color(field: &str, c: &str, errors: &mut Collector) -> Option<Color> {
    let hex = c.trim().strip_prefix('#').unwrap_or("");
    let ok = (hex.len() == 6 || hex.len() == 8) && hex.bytes().all(|b| b.is_ascii_hexdigit());
    if !ok {
        errors.push(field, format!("« {c} » n'est pas une couleur #RRGGBB ou #RRGGBBAA"));
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0);
    Some(Color { r: byte(0), g: byte(2), b: byte(4), a: if hex.len() == 8 { byte(6) } else { 255 } })
}

/// Un chemin de ressource reste dans le projet : relatif, sans `..`, en PNG.
fn check_asset_path(field: &str, p: &str, errors: &mut Collector) {
    let path = Path::new(p);
    if p.trim().is_empty() {
        errors.push(field, "chemin vide");
    } else if path.is_absolute() || p.starts_with('/') || p.starts_with('\\') || p.contains(':') {
        errors.push(field, format!("« {p} » doit être un chemin relatif au projet (ex. assets/icone.png)"));
    } else if path.components().any(|c| matches!(c, std::path::Component::ParentDir)) || p.contains("..") {
        errors.push(field, format!("« {p} » sort du projet (« .. » interdit)"));
    } else if !p.to_ascii_lowercase().ends_with(".png") {
        errors.push(field, format!("« {p} » doit être une image PNG"));
    }
}

/// Schémas réservés au système ou dangereux : interdits comme schéma d'app.
const RESERVED_SCHEMES: &[&str] = &[
    "http",
    "https",
    "file",
    "javascript",
    "data",
    "content",
    "intent",
    "about",
    "blob",
    "ftp",
    "mailto",
    "tel",
    "sms",
    "market",
    "geo",
    "ws",
    "wss",
];

/// Les hôtes de `fetch` (RFC 0007) : noms DNS en minuscules, ou `*.domaine` pour ses
/// sous-domaines. Ni schéma, ni port, ni chemin, ni adresse IP ; `localhost` est permis en
/// développement sans être déclaré.
fn check_fetch_hosts(field: &str, hosts: Vec<String>, errors: &mut Collector) -> Vec<String> {
    let field = format!("{field}.hotes");
    if hosts.is_empty() {
        errors.push(field.clone(), "liste vide : déclarez au moins un hôte, ex. [\"api.monsite.fr\"]");
    }
    let mut seen: Vec<String> = Vec::new();
    for host in hosts {
        let shown = host.escape_debug().to_string();
        let problem = fetch_host_problem(&host);
        if let Some(problem) = problem {
            errors.push(field.clone(), format!("« {shown} » : {problem}"));
        } else if seen.contains(&host) {
            errors.push(field.clone(), format!("« {shown} » déclaré deux fois"));
        } else {
            seen.push(host);
        }
    }
    seen
}

/// Ce qui ne va pas dans un hôte de `fetch` (`[modules] fetch = { hotes = [...] }`), s'il y
/// a lieu : la règle de `naflow check`, reprise par `naflow init --natif` (B-106d1b).
pub fn fetch_host_problem(host: &str) -> Option<String> {
    if let Some((scheme, _)) = host.split_once("://") {
        return Some(format!(
            "sans schéma (`{}` est imposé en https) : écrivez seulement le nom",
            scheme.escape_debug()
        ));
    }
    if host.contains(['/', ':', '?', '#', '@']) {
        return Some("le nom seul, sans port ni chemin".into());
    }
    if host != host.to_lowercase() {
        return Some(format!("en minuscules : « {} »", host.to_lowercase().escape_debug()));
    }
    let name = host.strip_prefix("*.").unwrap_or(host);
    if ["localhost", "127.0.0.1", "10.0.2.2"].contains(&name) {
        return Some("permis en développement sans être déclaré (et refusé en publication)".into());
    }
    if name.split('.').all(|l| !l.is_empty() && l.bytes().all(|b| b.is_ascii_digit())) {
        return Some("une adresse IP n'est pas permise : déclarez un nom de domaine".into());
    }
    let labels: Vec<&str> = name.split('.').collect();
    let valid = name.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        });
    if !valid {
        return Some("nom de domaine invalide (ex. « api.monsite.fr » ou « *.monsite.fr »)".into());
    }
    None
}

/// `host` est-il couvert par les hôtes déclarés de `fetch` ? Un nom exact, ou `*.domaine`
/// pour ses sous-domaines (pas le domaine lui-même) : la règle de la politique de
/// `naflow_modules::fetch`, reprise par `naflow check` (B-106d2).
pub fn fetch_host_declared(host: &str, declared: &[String]) -> bool {
    declared.iter().any(|d| match d.strip_prefix("*.") {
        Some(domain) => host.strip_suffix(domain).is_some_and(|p| p.ends_with('.')),
        None => host == d,
    })
}

/// `"20 Mio"`, `"512 Kio"`, `"1000000"` (octets) : au plus 100 Mio.
fn parse_size(field: &str, text: &str, errors: &mut Collector) -> Option<u64> {
    let text = text.trim();
    let split = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let factor: u64 = match unit.trim() {
        "" | "o" | "B" => 1,
        "Kio" | "KiB" => 1024,
        "Mio" | "MiB" => 1024 * 1024,
        _ => {
            errors
                .push(field, format!("taille « {} » : écrivez par ex. « 20 Mio » ou « 512 Kio »", text.escape_debug()));
            return None;
        }
    };
    match number.parse::<u64>().ok().and_then(|n| n.checked_mul(factor)) {
        Some(0) | None => {
            errors.push(field, format!("taille « {} » invalide", text.escape_debug()));
            None
        }
        Some(n) if n > 100 * 1024 * 1024 => {
            errors.push(field, "100 Mio au maximum");
            None
        }
        Some(n) => Some(n),
    }
}

fn check_scheme(scheme: &str, errors: &mut Collector) {
    let mut chars = scheme.chars();
    let valid = scheme.len() <= 64
        && chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '.' | '-'));
    if !valid {
        errors.push(
            "liens.schema",
            format!(
                "« {scheme} » : minuscules, chiffres, « + », « . » ou « - », en commençant par une lettre (ex. monapp)"
            ),
        );
    } else if RESERVED_SCHEMES.contains(&scheme) {
        errors.push("liens.schema", format!("« {scheme} » est réservé au système"));
    }
}

fn is_valid_domain(d: &str) -> bool {
    let d = d.strip_prefix("*.").unwrap_or(d);
    d.len() <= 253
        && d.contains('.')
        && d.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

// ---------------------------------------------------------------------------------------
// Détection de secrets
// ---------------------------------------------------------------------------------------

/// Noms de champs qui annoncent un secret.
const SECRET_KEY_WORDS: &[&str] = &[
    "token",
    "secret",
    "password",
    "passwd",
    "mot_de_passe",
    "motdepasse",
    "api_key",
    "apikey",
    "cle_api",
    "private_key",
    "cle_privee",
    "client_secret",
    "credential",
];

/// `true` si la valeur ressemble à un secret connu (jeton GitHub, clé Stripe, AWS,
/// Google, Slack, clé privée PEM).
fn looks_like_secret(v: &str) -> bool {
    let v = v.trim();
    let prefixed = |prefix: &str, min_len: usize| v.starts_with(prefix) && v.len() >= min_len;
    prefixed("ghp_", 20)
        || prefixed("gho_", 20)
        || prefixed("ghu_", 20)
        || prefixed("ghs_", 20)
        || prefixed("github_pat_", 30)
        || prefixed("sk_live_", 16)
        || prefixed("sk_test_", 16)
        || prefixed("rk_live_", 16)
        || prefixed("xoxb-", 16)
        || prefixed("xoxp-", 16)
        || (v.len() == 20 && v.starts_with("AKIA") && v.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()))
        || (v.len() == 39 && v.starts_with("AIza"))
        || (v.contains("-----BEGIN") && v.contains("PRIVATE KEY"))
}

fn find_secrets(value: &toml::Value, path: &str, errors: &mut Collector) {
    const ADVICE: &str = "naflow.toml est versionné et embarqué dans l'app : n'y mettez jamais de secret. Utilisez le module secure_store, ou les secrets de la CI pour la signature";
    match value {
        toml::Value::Table(t) => {
            for (k, v) in t {
                let field = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
                let lower = k.to_ascii_lowercase();
                if SECRET_KEY_WORDS.iter().any(|w| lower.contains(w)) {
                    errors.push(&field, format!("ce champ annonce un secret. {ADVICE}"));
                    continue;
                }
                find_secrets(v, &field, errors);
            }
        }
        toml::Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                find_secrets(v, &format!("{path}[{i}]"), errors);
            }
        }
        toml::Value::String(s) if looks_like_secret(s) => {
            errors.push(path, format!("cette valeur ressemble à un secret. {ADVICE}"));
        }
        _ => {}
    }
}

/// Traduit les messages les plus courants de serde/toml.
fn translate_serde_message(msg: &str) -> String {
    let msg = msg.trim();
    let quoted = |s: &str| s.replace('`', "« ").replace("« ,", "»,");
    if let Some(rest) = msg.strip_prefix("unknown field `") {
        let (field, expected) = rest.split_once('`').unwrap_or((rest, ""));
        let expected =
            expected.trim_start_matches(", expected one of ").trim_start_matches(", expected ").replace('`', "");
        return format!("champ inconnu « {field} » (champs possibles : {expected})");
    }
    if let Some(rest) = msg.strip_prefix("missing field `") {
        let field = rest.trim_end_matches('`');
        return format!("champ obligatoire manquant : « {field} »");
    }
    if let Some(rest) = msg.strip_prefix("invalid type: ") {
        return format!("type incorrect : {}", quoted(rest));
    }
    msg.to_string()
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests;
