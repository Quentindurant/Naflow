//! `naflow new` : un projet prêt à lancer (bureau, Android) et à tester.

use std::path::{Path, PathBuf};

use naflow_config::AppConfig;

use crate::sync::sync_manifest;
use crate::CliError;

/// Dépôt de Naflow, utilisé comme dépendance tant que Naflow n'est pas publié sur crates.io.
pub const NAFLOW_GIT: &str = "https://github.com/Quentindurant/Naflow";

/// Workflow GitHub Actions du projet créé : un APK à chaque push (action Naflow).
pub const ANDROID_WORKFLOW: &str = r#"# APK Android à chaque push, téléchargeable dans l'onglet Actions (artefact « apk-… »).
# Pour signer avec ta clé de publication, ajoute les secrets ANDROID_KEYSTORE_BASE64
# (base64 -w0 cle.jks) et ANDROID_KEYSTORE_PASSWORD (Settings › Secrets and variables ›
# Actions). Sans eux, l'APK est signé avec une clé de développement jetable.
name: Android

on:
  push:
  workflow_dispatch:

permissions:
  contents: read

jobs:
  apk:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      # Pour figer le build, remplace « main » par une version publiée de Naflow (ex. v0.2.0).
      - id: naflow
        uses: Quentindurant/Naflow@main
        with:
          keystore-base64: ${{ secrets.ANDROID_KEYSTORE_BASE64 }}
          keystore-password: ${{ secrets.ANDROID_KEYSTORE_PASSWORD }}
      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
        with:
          name: apk-${{ github.sha }}
          path: ${{ steps.naflow.outputs.apk }}
"#;

/// Options de `naflow new`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewOptions {
    /// Nom du paquet Cargo (`mon-app`).
    pub name: String,
    /// Identifiant de l'app (`fr.monentreprise.monapp`).
    pub id: Option<String>,
    /// Nom affiché sous l'icône.
    pub display_name: Option<String>,
    /// Utiliser une copie locale de Naflow (dossier de la crate `naflow`) plutôt que le dépôt git.
    pub naflow_path: Option<PathBuf>,
    /// Modèle « coque web » : l'app affiche ce site (`naflow new --web <url>`, `naflow web <url>`).
    pub web: Option<String>,
    /// Modèle TypeScript/JSX : l'app est écrite dans `app/`, rendue en natif (`--typescript`).
    pub typescript: bool,
    /// Icône de l'app (PNG carré vérifié), écrite dans `assets/icone.png` (coque web : prise
    /// sur le site par `naflow web`).
    pub icon: Option<Vec<u8>>,
    /// Avant-plan de l'icône adaptative Android (PNG carré vérifié, l'icône « maskable » du
    /// site), écrit dans `assets/icone-adaptative.png`.
    pub adaptive_icon: Option<Vec<u8>>,
    /// Couleur de lancement `#RRGGBB` (coque web : `background_color` du manifeste du site).
    pub splash: Option<String>,
}

/// Chemin de l'icône dans un projet créé avec [`NewOptions::icon`].
pub const ICON_PATH: &str = "assets/icone.png";
/// Chemin de l'avant-plan de l'icône adaptative, avec [`NewOptions::adaptive_icon`].
pub const ADAPTIVE_ICON_PATH: &str = "assets/icone-adaptative.png";

const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn",
    "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "static",
    "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "test", "core", "std", "naflow",
];

/// Vérifie le nom du paquet : minuscules, chiffres, `-` ou `_`, commence par une lettre.
pub fn check_name(name: &str) -> Result<(), CliError> {
    let valid = name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && name.len() <= 64;
    if !valid {
        return Err(CliError::new(format!(
            "nom « {name} » invalide : minuscules, chiffres, - ou _, en commençant par une lettre (ex. : mon-app)"
        )));
    }
    if RUST_KEYWORDS.contains(&name.replace('-', "_").as_str()) {
        return Err(CliError::new(format!("« {name} » est un nom réservé : choisis-en un autre")));
    }
    Ok(())
}

/// `mon-app` → `Mon App`.
pub fn display_name_from(name: &str) -> String {
    name.split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect::<String>()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `mon-app` → `com.example.monapp` (à remplacer avant publication : Google Play refuse
/// `com.example`). Le dernier segment est toujours valide pour Android : un mot réservé de
/// Java (`class` → `classapp`), un nom vide ou qui commence par un chiffre (`1site` →
/// `app1site`) est complété par `app` (B-103).
pub fn default_id(name: &str) -> String {
    let mut last: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
    if !last.starts_with(|c: char| c.is_ascii_alphabetic()) {
        last.insert_str(0, "app");
    }
    if naflow_config::is_java_keyword(&last) {
        last.push_str("app");
    }
    format!("com.example.{last}")
}

/// Chaîne TOML entre guillemets, correctement échappée.
fn toml_quoted(text: &str) -> String {
    toml::Value::String(text.to_string()).to_string()
}

/// Chaîne Rust entre guillemets, correctement échappée.
fn rust_quoted(text: &str) -> String {
    format!("{text:?}")
}

/// Nom de projet tiré de l'adresse d'un site : `https://www.ma-boulangerie.fr/app` →
/// `ma-boulangerie-fr`. `None` si l'adresse n'a pas d'hôte exploitable.
pub fn name_from_url(url: &str) -> Option<String> {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = if host.starts_with('[') { "" } else { host.split(':').next().unwrap_or("") };
    let host = host.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let mut name = String::new();
    for c in host.chars() {
        match c {
            'a'..='z' | '0'..='9' => name.push(c),
            '.' | '-' | '_' if !name.is_empty() && !name.ends_with('-') => name.push('-'),
            _ => {}
        }
    }
    let name = name.trim_end_matches('-');
    if name.is_empty() {
        return None;
    }
    // Une adresse IP ou un hôte qui commence par un chiffre : le nom doit commencer par une lettre.
    let name = if name.starts_with(|c: char| c.is_ascii_digit()) { format!("site-{name}") } else { name.to_string() };
    let name: String = name.chars().take(64).collect();
    let name = name.trim_end_matches('-').to_string();
    check_name(&name).ok().map(|()| name)
}

/// Dépendance vers une crate de Naflow : la copie locale (dossier voisin de la crate `naflow`)
/// ou le dépôt git.
fn naflow_dependency(options: &NewOptions, krate: &str) -> String {
    match &options.naflow_path {
        Some(path) if krate == "naflow" => format!("{{ path = {} }}", toml_quoted(&path.to_string_lossy())),
        Some(path) => {
            let sibling = path.parent().map_or_else(|| PathBuf::from(krate), |p| p.join(krate));
            format!("{{ path = {} }}", toml_quoted(&sibling.to_string_lossy()))
        }
        None => format!("{{ git = {} }}", toml_quoted(NAFLOW_GIT)),
    }
}

/// `[patch.crates-io]` de `wgpu-hal` vers la copie corrigée du dépôt de Naflow (ADR 0018) :
/// sans elle, l'app avorte sur le simulateur iOS. Un `[patch]` ne vaut que pour l'espace de
/// travail qui compile : chaque app le porte donc elle-même. Copie locale : `vendor/` à la
/// racine du dépôt (deux niveaux au-dessus de `crates/naflow`) ; sinon le dépôt git, où cargo
/// trouve le paquet `wgpu-hal` dans `vendor/`.
fn wgpu_hal_patch(options: &NewOptions) -> String {
    let source = match &options.naflow_path {
        Some(path) => {
            let root = path.parent().and_then(Path::parent).map_or_else(|| PathBuf::from(".."), Path::to_path_buf);
            format!("{{ path = {} }}", toml_quoted(&root.join("vendor/wgpu-hal").to_string_lossy()))
        }
        None => format!("{{ git = {} }}", toml_quoted(NAFLOW_GIT)),
    };
    format!(
        "\n# wgpu-hal corrigé pour le simulateur iOS (ADR 0018 de Naflow) ; à retirer quand wgpu le corrige.\n\
         [patch.crates-io]\nwgpu-hal = {source}\n"
    )
}

fn validate(naflow_toml: &str) -> Result<AppConfig, CliError> {
    AppConfig::from_toml(naflow_toml).map_err(|errors| {
        let lines: Vec<String> = errors.0.iter().map(|e| format!("  ✗ {} : {}", e.field, e.message)).collect();
        CliError::new(format!("configuration refusée :\n{}", lines.join("\n")))
    })
}

/// Les fichiers du nouveau projet, chemins relatifs à son dossier.
pub fn files(options: &NewOptions) -> Result<Vec<(PathBuf, String)>, CliError> {
    check_name(&options.name)?;
    if let Some(url) = &options.web {
        return web_files(options, url);
    }
    if options.typescript {
        return ts_files(options);
    }
    let name = options.name.as_str();
    let lib = name.replace('-', "_");
    let display = options.display_name.clone().unwrap_or_else(|| display_name_from(name));
    let id = options.id.clone().unwrap_or_else(|| default_id(name));

    let naflow_toml = format!(
        r#"# Configuration de l'app : nom, identifiant, version, modules natifs, liens…
# Référence : {NAFLOW_GIT}/blob/main/docs/guide/naflow-toml.md
# Après une modification : `naflow sync` (fait aussi par `naflow build`).

[app]
nom = {display_q}
identifiant = {id_q}      # unique sur les stores ; Google Play refuse com.example
version = "0.1.0"
orientation = "auto"
# icone = "assets/icone.png"   # PNG carré, 512 × 512 recommandé

# Fonctionnalités natives utilisées : chacune déclare ses permissions.
# [modules]
# camera = {{ raison = "Scanner des documents" }}   # la raison est montrée à l'utilisateur sur iOS
# haptics = true

[android]
sdk_min = 26
architectures = ["arm64"]   # ajoute "x86_64" pour un émulateur sur PC
"#,
        display_q = toml_quoted(&display),
        id_q = toml_quoted(&id),
    );
    // Validation complète (identifiant, nom…) par naflow-config, avant d'écrire quoi que ce soit.
    let config = validate(&naflow_toml)?;

    let dependency = naflow_dependency(options, "naflow");
    let cargo_toml = format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2021"
publish = false

# Bibliothèque : chargée par Android. Binaire : l'app sur le bureau (cargo run).
[lib]
name = "{lib}"
crate-type = ["cdylib", "rlib"]

[[bin]]
name = "{name}"
path = "src/main.rs"

[dependencies]
naflow = {dependency}

# Projet autonome (pas membre d'un espace de travail parent).
[workspace]
{patch}"#,
        patch = wgpu_hal_patch(options),
    );
    let cargo_toml = sync_manifest(&cargo_toml, &config).map_err(|e| CliError::new(e.0))?.manifest;

    let lib_rs = format!(
        r#"//! {display} : une app Naflow.

use naflow::prelude::*;

/// L'interface de l'app. Elle se reconstruit toute seule quand un signal change.
pub fn app() -> impl View {{
    let compteur = signal(0);
    col((
        text({welcome}).font_size(22.0).bold(),
        text(move || format!("Compteur : {{}}", compteur.get())).font_size(32.0),
        button("+1").on_click(move || compteur.update(|c| *c += 1)),
    ))
    .gap(16.0)
    .center()
}}

naflow::main!(app, {display_q});
"#,
        welcome = rust_quoted(&format!("Bienvenue dans {display} 👋")),
        display_q = rust_quoted(&display),
    );
    let main_rs = format!("//! L'app sur le bureau : `cargo run`.\n\nfn main() {{\n    {lib}::start();\n}}\n");
    let test_rs = format!(
        r#"//! Tests d'interface sans téléphone ni fenêtre : `cargo test`.

use naflow::headless::Headless;

#[test]
fn le_compteur_augmente_a_chaque_tap() {{
    let mut ecran = Headless::new({lib}::app, 390, 844, 2.0).expect("écran simulé");
    assert!(ecran.has_text("Compteur : 0"));
    ecran.tap_text("+1");
    ecran.tap_text("+1");
    assert!(ecran.has_text("Compteur : 2"));
}}
"#
    );
    let readme = format!(
        r#"# {display}

App mobile écrite avec [Naflow]({NAFLOW_GIT}).

```bash
cargo run                  # sur le bureau
cargo test                 # tests d'interface, sans téléphone
naflow doctor              # vérifie l'installation (SDK Android, cibles Rust…)
naflow run android         # compile, installe et lance sur le téléphone branché
naflow build android       # APK signé dans target/release/apk/
```

La configuration (nom, identifiant, version, modules natifs) est dans `naflow.toml`.
Sur GitHub, chaque push produit un APK (onglet Actions) : `.github/workflows/android.yml`.
"#
    );
    Ok(vec![
        (PathBuf::from("Cargo.toml"), cargo_toml),
        (PathBuf::from("naflow.toml"), naflow_toml),
        (PathBuf::from("src/lib.rs"), lib_rs),
        (PathBuf::from("src/main.rs"), main_rs),
        (PathBuf::from("tests/interface.rs"), test_rs),
        (PathBuf::from("README.md"), readme),
        (PathBuf::from(".gitignore"), "/target\n".to_string()),
        (PathBuf::from(".github/workflows/android.yml"), ANDROID_WORKFLOW.to_string()),
    ])
}

/// Les fichiers d'un projet « coque web » : l'app affiche le site `url` dans une WebView
/// plein écran ([RFC 0002](https://github.com/Quentindurant/Naflow/blob/main/docs/rfc/0002-site-web-vers-app.md)).
fn web_files(options: &NewOptions, url: &str) -> Result<Vec<(PathBuf, String)>, CliError> {
    let name = options.name.as_str();
    let lib = name.replace('-', "_");
    let display = options.display_name.clone().unwrap_or_else(|| display_name_from(name));
    let id = options.id.clone().unwrap_or_else(|| default_id(name));

    let naflow_toml = format!(
        r##"# Coque web : l'app affiche ce site dans une WebView plein écran. Les pages du périmètre
# restent dans l'app ; le reste du web s'ouvre dans le navigateur.
# Référence : {NAFLOW_GIT}/blob/main/docs/guide/naflow-toml.md
# Après une modification : `naflow sync` (fait aussi par `naflow build`).

[app]
nom = {display_q}
identifiant = {id_q}      # unique sur les stores ; Google Play refuse com.example
version = "0.1.0"
orientation = "auto"
{icon_line}

[web]
url = {url_q}
perimetre = "/"           # pages gardées dans l'app (ici : tout le site)

# Couleur peinte avant le premier rendu du site (pas de flash blanc au lancement).
{splash_lines}

[android]
sdk_min = 26
architectures = ["arm64"]   # ajoute "x86_64" pour un émulateur sur PC
"##,
        display_q = toml_quoted(&display),
        id_q = toml_quoted(&id),
        url_q = toml_quoted(url),
        icon_line = if options.icon.is_some() {
            format!("icone = \"{ICON_PATH}\"   # prise sur le site ; PNG carré, 512 × 512 recommandé")
        } else {
            "# icone = \"assets/icone.png\"   # PNG carré, 512 × 512 recommandé".to_string()
        } + &match &options.adaptive_icon {
            // Fond de l'icône adaptative : la couleur de lancement du site, sinon blanc.
            Some(_) => format!(
                "\nicone_adaptative = \"{ADAPTIVE_ICON_PATH}\"   # icône « maskable » du site (Android 8 et plus)\n\
                 fond_icone = {}",
                toml_quoted(options.splash.as_deref().unwrap_or("#FFFFFF"))
            ),
            None => String::new(),
        },
        splash_lines = match &options.splash {
            Some(color) => format!("[ecran_de_lancement]\nfond = {}   # background_color du site", toml_quoted(color)),
            None => "# [ecran_de_lancement]\n# fond = \"#FFFFFF\"".to_string(),
        },
    );
    // L'adresse (https, ou http pour le développement local) est validée par naflow-config,
    // avant d'écrire quoi que ce soit.
    let config = validate(&naflow_toml)?;
    let start_url = config.web().map(|w| w.start_url().to_string()).unwrap_or_else(|| url.to_string());

    let cargo_toml = format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2021"
publish = false

# Bibliothèque chargée par Android (pas de version bureau pour une coque web).
[lib]
name = "{lib}"
crate-type = ["cdylib", "rlib"]

[dependencies]
naflow-config = {config_dep}
naflow-web = {web_dep}

[target.'cfg(target_os = "android")'.dependencies]
naflow-web-android = {android_dep}
android_logger = "0.15"
log = "0.4"

# Projet autonome (pas membre d'un espace de travail parent).
[workspace]
"#,
        config_dep = naflow_dependency(options, "naflow-config"),
        web_dep = naflow_dependency(options, "naflow-web"),
        android_dep = naflow_dependency(options, "naflow-web-android"),
    );
    let cargo_toml = sync_manifest(&cargo_toml, &config).map_err(|e| CliError::new(e.0))?.manifest;

    let lib_rs = format!(
        r#"//! {display} : un site dans une app Android (coque web Naflow), configuré par `naflow.toml`.

use naflow_config::AppConfig;
use naflow_web::WebShell;

/// Le `naflow.toml` de l'app, embarqué à la compilation.
pub const NAFLOW_TOML: &str = include_str!("../naflow.toml");

fn config() -> AppConfig {{
    AppConfig::from_toml(NAFLOW_TOML).expect("naflow.toml valide")
}}

/// La coque décrite par la section `[web]` de `naflow.toml`.
pub fn web_shell() -> WebShell {{
    config().web().cloned().expect("section [web] présente dans naflow.toml")
}}

/// Couleur de lancement (ARGB) : `[ecran_de_lancement] fond` de `naflow.toml`.
pub fn launch_background() -> Option<u32> {{
    config().launch_background().map(|c| c.to_argb())
}}

/// Point d'entrée Android.
#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: naflow_web_android::AndroidApp) {{
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("naflow"),
    );
    let options = naflow_web_android::ShellOptions {{ background_argb: launch_background() }};
    // Méthodes du pont window.naflow ouvertes au site : `[web] pont` de naflow.toml.
    naflow_web_android::set_bridge_methods(config().web_bridge_methods());
    naflow_web_android::run_with(app, web_shell(), options);
}}

#[cfg(test)]
mod tests {{
    use super::*;
    use naflow_web::Navigation;

    #[test]
    fn le_site_s_ouvre_dans_l_app() {{
        let coque = web_shell();
        assert_eq!(coque.start_url().as_str(), {start_q});
        assert_eq!(coque.decide(coque.start_url().as_str()), Navigation::InApp);
    }}

    #[test]
    fn les_autres_sites_partent_dans_le_navigateur() {{
        assert_eq!(web_shell().decide("https://autre-site.example/"), Navigation::External);
    }}

    #[test]
    fn permission_internet_declaree() {{
        assert!(config().android_permissions().contains("android.permission.INTERNET"));
    }}
}}
"#,
        start_q = rust_quoted(&start_url),
    );
    let readme = format!(
        r#"# {display}

Le site {start_url} dans une app Android, avec la coque web de [Naflow]({NAFLOW_GIT}).

```bash
cargo test                 # vérifie la configuration de la coque
naflow doctor              # vérifie l'installation (SDK Android, cibles Rust…)
naflow run android         # compile, installe et lance sur le téléphone branché
naflow build android       # APK signé dans target/release/apk/
```

Tout se règle dans `naflow.toml` : adresse et périmètre du site (`[web]`), nom, identifiant,
couleur de lancement. Les pages du périmètre restent dans l'app ; les autres liens s'ouvrent
dans le navigateur. Sur GitHub, chaque push produit un APK (onglet Actions) :
`.github/workflows/android.yml`.
"#
    );
    Ok(vec![
        (PathBuf::from("Cargo.toml"), cargo_toml),
        (PathBuf::from("naflow.toml"), naflow_toml),
        (PathBuf::from("src/lib.rs"), lib_rs),
        (PathBuf::from("README.md"), readme),
        (PathBuf::from(".gitignore"), "/target\n".to_string()),
        (PathBuf::from(".github/workflows/android.yml"), ANDROID_WORKFLOW.to_string()),
    ])
}

/// Projet TypeScript/JSX : structure imposée (comme l'App Router de Next.js), rendu natif.
fn ts_files(options: &NewOptions) -> Result<Vec<(PathBuf, String)>, CliError> {
    let name = options.name.as_str();
    let lib = name.replace('-', "_");
    let display = options.display_name.clone().unwrap_or_else(|| display_name_from(name));
    let id = options.id.clone().unwrap_or_else(|| default_id(name));

    let naflow_toml = format!(
        r#"# Configuration de l'app : nom, identifiant, version, modules natifs, liens…
# Référence : {NAFLOW_GIT}/blob/main/docs/guide/naflow-toml.md
# Le code de l'app est dans app/ (TypeScript/JSX), rendu en natif par le noyau Rust.

[app]
nom = {display_q}
identifiant = {id_q}      # unique sur les stores ; Google Play refuse com.example
version = "0.1.0"
orientation = "auto"
# icone = "assets/icone.png"   # PNG carré, 512 × 512 recommandé

# Fonctionnalités natives utilisées : chacune déclare ses permissions.
# [modules]
# haptics = true

[android]
sdk_min = 26
architectures = ["arm64"]   # ajoute "x86_64" pour un émulateur sur PC
"#,
        display_q = toml_quoted(&display),
        id_q = toml_quoted(&id),
    );
    let config = validate(&naflow_toml)?;

    let cargo_toml = format!(
        r#"# Généré par naflow : le moteur natif de l'app. Le code de l'app est dans app/ (TypeScript).
[package]
name = "{name}"
version = "0.1.0"
edition = "2021"
publish = false

[lib]
name = "{lib}"
path = ".naflow/lib.rs"
crate-type = ["cdylib", "rlib"]

[[bin]]
name = "{name}"
path = ".naflow/main.rs"

[dependencies]
naflow = {naflow_dep}
naflow-js = {js_dep}

# Projet autonome (pas membre d'un espace de travail parent).
[workspace]
{patch}"#,
        naflow_dep = naflow_dependency(options, "naflow"),
        js_dep = naflow_dependency(options, "naflow-js"),
        patch = wgpu_hal_patch(options),
    );
    let cargo_toml = sync_manifest(&cargo_toml, &config).map_err(|e| CliError::new(e.0))?.manifest;

    let package_json = format!(
        r#"{{
  "name": {name_q},
  "private": true,
  "scripts": {{
    "dev": "naflow dev",
    "android": "naflow run android",
    "build:android": "naflow build android",
    "typecheck": "tsc -p ."
  }},
  "devDependencies": {{
    "typescript": "^5.9.0"
  }}
}}
"#,
        name_q = rust_quoted(name),
    );
    let tsconfig = r#"{
  "compilerOptions": {
    "target": "ES2020",
    "module": "ESNext",
    "moduleResolution": "Bundler",
    "strict": true,
    "jsx": "react-jsx",
    "jsxImportSource": "@naflow/ui",
    "noEmit": true,
    "skipLibCheck": true,
    "lib": ["ES2020"],
    "paths": {
      "@naflow/ui": ["./.naflow/ui/index.ts"],
      "@naflow/ui/*": ["./.naflow/ui/*"],
      "next/link": ["./.naflow/ui/next-link.ts"],
      "next/navigation": ["./.naflow/ui/next-navigation.ts"],
      "@naflow/bridge": ["./.naflow/ui/bridge.ts"]
    }
  },
  "include": ["app", "components", "lib"]
}
"#;
    let layout = format!(
        r#"import {{ Col, Text, type Child }} from "@naflow/ui";

// Cadre commun à tous les écrans (comme app/layout.tsx de Next.js).
export default function Layout({{ children }}: {{ children?: Child }}) {{
  return (
    <Col fill padding={{24}} gap={{20}}>
      <Text size={{26}} bold>
        {title}
      </Text>
      {{children}}
    </Col>
  );
}}
"#,
        title = display.replace(['{', '}', '<', '>'], ""),
    );
    let page = r#"import { Col, Text } from "@naflow/ui";
import Compteur from "../components/Compteur";

// L'écran d'accueil (comme app/page.tsx de Next.js).
export default function Page() {
  return (
    <Col gap={16}>
      <Text>Modifie app/page.tsx, puis relance `naflow dev`.</Text>
      <Compteur />
    </Col>
  );
}
"#;
    let compteur = r#"import { Button, Card, Row, Text, signal } from "@naflow/ui";

// Un composant s'exécute une seule fois ; ce qui change à l'écran s'écrit avec une fonction.
export default function Compteur() {
  const total = signal(0);
  return (
    <Card padding={16} gap={12}>
      <Text size={32} bold>
        {() => `Compteur : ${total.get()}`}
      </Text>
      <Row gap={12}>
        <Button onClick={() => total.update((n) => n + 1)}>+1</Button>
        <Button variant="tonal" onClick={() => total.set(0)}>
          Remettre à zéro
        </Button>
      </Row>
    </Card>
  );
}
"#;
    let readme = format!(
        r#"# {display}

App mobile écrite en **TypeScript/JSX** et rendue **en natif** par [Naflow]({NAFLOW_GIT})
(pas de WebView) : le noyau Rust dessine l'interface, le JavaScript ne tourne que quand un
état change.

```bash
naflow dev                 # l'app sur le bureau
naflow doctor              # vérifie l'installation (Node, SDK Android, cibles Rust…)
naflow run android         # compile, installe et lance sur le téléphone branché
naflow build android       # APK signé dans target/release/apk/
npx tsc -p .               # vérification des types
```

| Dossier | Contenu |
|---|---|
| `app/page.tsx` | L'écran d'accueil |
| `app/layout.tsx` | Le cadre commun à tous les écrans |
| `components/` | Les composants réutilisables |
| `lib/` | La logique et les appels d'API (TypeScript pur) |
| `assets/` | Icône et images |
| `naflow.toml` | Nom, identifiant, version, modules natifs |

`Cargo.toml` et `.naflow/` sont générés par `naflow` : ne les modifie pas. Guide :
{NAFLOW_GIT}/blob/main/docs/guide/typescript.md
"#
    );
    Ok(vec![
        (PathBuf::from("naflow.toml"), naflow_toml),
        (PathBuf::from("Cargo.toml"), cargo_toml),
        (PathBuf::from("package.json"), package_json),
        (PathBuf::from("tsconfig.json"), tsconfig.to_string()),
        (PathBuf::from("app/layout.tsx"), layout),
        (PathBuf::from("app/page.tsx"), page.to_string()),
        (PathBuf::from("components/Compteur.tsx"), compteur.to_string()),
        (PathBuf::from("README.md"), readme),
        (PathBuf::from(".gitignore"), "/target\n/.naflow/\n/node_modules/\n".to_string()),
        (PathBuf::from(".github/workflows/android.yml"), ANDROID_WORKFLOW.to_string()),
    ])
}

/// Crée le projet dans `parent/<nom>` ; refuse d'écraser un dossier non vide.
pub fn create(parent: &Path, options: &NewOptions) -> Result<PathBuf, CliError> {
    create_in(&parent.join(&options.name), options)
}

/// Comme [`create`], dans le dossier `dir` choisi (`naflow init` : `mobile/`).
pub fn create_in(dir: &Path, options: &NewOptions) -> Result<PathBuf, CliError> {
    let files = files(options)?;
    let dir = dir.to_path_buf();
    if dir.exists() && std::fs::read_dir(&dir).map(|mut d| d.next().is_some()).unwrap_or(true) {
        return Err(CliError::new(format!("{} existe déjà et n'est pas vide", dir.display())));
    }
    for (path, content) in files {
        let path = dir.join(path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| CliError::new(format!("création de {} impossible : {e}", parent.display())))?;
        }
        std::fs::write(&path, content)
            .map_err(|e| CliError::new(format!("écriture de {} impossible : {e}", path.display())))?;
    }
    for (bytes, path) in [(&options.icon, ICON_PATH), (&options.adaptive_icon, ADAPTIVE_ICON_PATH)] {
        let Some(bytes) = bytes else { continue };
        let path = dir.join(path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| CliError::new(format!("création de {} impossible : {e}", parent.display())))?;
        }
        std::fs::write(&path, bytes)
            .map_err(|e| CliError::new(format!("écriture de {} impossible : {e}", path.display())))?;
    }
    if options.typescript {
        // `.naflow/ui` tout de suite : l'éditeur connaît les types de @naflow/ui dès l'ouverture.
        let display = options.display_name.clone().unwrap_or_else(|| display_name_from(&options.name));
        crate::typescript::prepare(&dir, &options.name, &display)?;
    }
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(name: &str) -> NewOptions {
        NewOptions { name: name.into(), ..Default::default() }
    }

    fn file<'a>(files: &'a [(PathBuf, String)], name: &str) -> &'a str {
        &files.iter().find(|(p, _)| p == Path::new(name)).unwrap().1
    }

    #[test]
    fn projet_complet_et_coherent() {
        let files = files(&options("mon-app")).unwrap();
        let names: Vec<_> = files.iter().map(|(p, _)| p.to_string_lossy().into_owned()).collect();
        assert_eq!(
            names,
            [
                "Cargo.toml",
                "naflow.toml",
                "src/lib.rs",
                "src/main.rs",
                "tests/interface.rs",
                "README.md",
                ".gitignore",
                ".github/workflows/android.yml"
            ]
        );
        // Le workflow utilise l'action Naflow, épingle les actions tierces et ne garde pas le jeton.
        let workflow = file(&files, ".github/workflows/android.yml");
        assert!(workflow.contains("uses: Quentindurant/Naflow@main"));
        assert!(workflow.contains("persist-credentials: false") && workflow.contains("contents: read"));
        assert!(workflow.contains("actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1"));

        let config = AppConfig::from_toml(file(&files, "naflow.toml")).unwrap();
        assert_eq!(config.name(), "Mon App");
        assert_eq!(config.id(), "com.example.monapp");

        let cargo = file(&files, "Cargo.toml");
        assert!(cargo.contains("naflow = { git = \"https://github.com/Quentindurant/Naflow\" }"));
        assert!(cargo.contains("name = \"mon_app\""));
        // Le bloc Android est déjà là, et `naflow sync` n'y changerait rien.
        assert!(cargo.contains("package = \"com.example.monapp\""));
        assert!(!sync_manifest(cargo, &config).unwrap().changed);

        assert!(file(&files, "src/main.rs").contains("mon_app::start();"));
        assert!(file(&files, "tests/interface.rs").contains("Headless::new(mon_app::app"));
        assert!(file(&files, "src/lib.rs").contains("naflow::main!(app, \"Mon App\");"));
    }

    #[test]
    fn options_personnalisees() {
        let o = NewOptions {
            name: "caisse".into(),
            id: Some("fr.boulangerie.caisse".into()),
            display_name: Some("La \"Caisse\"".into()),
            naflow_path: Some("/src/naflow/crates/naflow".into()),
            web: None,
            typescript: false,
            icon: None,
            adaptive_icon: None,
            splash: None,
        };
        let files = files(&o).unwrap();
        let config = AppConfig::from_toml(file(&files, "naflow.toml")).unwrap();
        assert_eq!(config.name(), "La \"Caisse\"");
        assert_eq!(config.id(), "fr.boulangerie.caisse");
        assert!(file(&files, "Cargo.toml").contains("naflow = { path = \"/src/naflow/crates/naflow\" }"));
        assert!(file(&files, "src/lib.rs").contains(r#"naflow::main!(app, "La \"Caisse\"");"#));
    }

    #[test]
    fn noms_et_identifiants_refuses() {
        for nom in ["Mon-App", "1app", "mon app", "", "fn", "test", "naflow", "café"] {
            assert!(files(&options(nom)).is_err(), "{nom}");
        }
        let mauvais_id = NewOptions { id: Some("pasunidentifiant".into()), ..options("app") };
        let e = files(&mauvais_id).unwrap_err().to_string();
        assert!(e.contains("app.identifiant"), "{e}");
    }

    #[test]
    fn projet_coque_web() {
        let o = NewOptions { web: Some("https://monsite.fr/app/".into()), ..options("vitrine") };
        let files = files(&o).unwrap();
        let names: Vec<_> = files.iter().map(|(p, _)| p.to_string_lossy().into_owned()).collect();
        assert_eq!(
            names,
            ["Cargo.toml", "naflow.toml", "src/lib.rs", "README.md", ".gitignore", ".github/workflows/android.yml"]
        );
        let config = AppConfig::from_toml(file(&files, "naflow.toml")).unwrap();
        let coque = config.web().unwrap();
        assert_eq!(coque.start_url().as_str(), "https://monsite.fr/app/");
        assert_eq!(coque.scope().as_str(), "https://monsite.fr/", "tout le site reste dans l'app");
        assert!(config.android_permissions().contains("android.permission.INTERNET"));

        let cargo = file(&files, "Cargo.toml");
        for dep in ["naflow-config", "naflow-web"] {
            assert!(
                cargo.contains(&format!("{dep} = {{ git = \"https://github.com/Quentindurant/Naflow\" }}")),
                "{dep}"
            );
        }
        assert!(cargo.contains("[target.'cfg(target_os = \"android\")'.dependencies]\nnaflow-web-android = { git"));
        assert!(cargo.contains("uses_cleartext_traffic = false"));
        assert!(!sync_manifest(cargo, &config).unwrap().changed, "déjà synchronisé");

        let lib = file(&files, "src/lib.rs");
        assert!(lib.contains("naflow_web_android::run_with(app, web_shell(), options);"));
        assert!(lib.contains("naflow_web_android::set_bridge_methods(config().web_bridge_methods());"));
        assert!(lib.contains(r#"assert_eq!(coque.start_url().as_str(), "https://monsite.fr/app/");"#));
        assert!(file(&files, "README.md").contains("https://monsite.fr/app/"));
    }

    #[test]
    fn coque_web_locale_et_http_de_developpement() {
        let o = NewOptions {
            web: Some("http://10.0.2.2:8765/".into()),
            naflow_path: Some("/src/naflow/crates/naflow".into()),
            ..options("essai")
        };
        let files = files(&o).unwrap();
        let cargo = file(&files, "Cargo.toml");
        // Les crates de la coque sont les voisines de crates/naflow.
        assert!(cargo.contains("naflow-web = { path = \"/src/naflow/crates/naflow-web\" }"));
        assert!(cargo.contains("naflow-web-android = { path = \"/src/naflow/crates/naflow-web-android\" }"));
        assert!(cargo.contains("uses_cleartext_traffic = true"), "http local : trafic en clair autorisé");

        // http:// vers un vrai site, ou une adresse invalide : refusé.
        for url in ["http://monsite.fr/", "pas une adresse", "ftp://monsite.fr/"] {
            let e = super::files(&NewOptions { web: Some(url.into()), ..options("app") }).unwrap_err().to_string();
            assert!(e.contains("✗ web"), "{url} : {e}");
        }
    }

    #[test]
    fn nom_tire_de_l_adresse() {
        for (url, nom) in [
            ("https://www.ma-boulangerie.fr/carte?x=1", Some("ma-boulangerie-fr")),
            ("https://App.MonSite.com", Some("app-monsite-com")),
            ("http://localhost:3000/", Some("localhost")),
            ("http://10.0.2.2:8765/", Some("site-10-0-2-2")),
            ("https://user:mdp@exemple.org/", Some("exemple-org")),
            ("monsite.fr", Some("monsite-fr")),
            ("https://[::1]:8080/", None),
            ("://", None),
            ("https://test/", None),
        ] {
            assert_eq!(name_from_url(url).as_deref(), nom, "{url}");
        }
    }

    #[test]
    fn nom_affiche_et_identifiant_par_defaut() {
        assert_eq!(display_name_from("mon-app_2"), "Mon App 2");
        assert_eq!(display_name_from("caisse"), "Caisse");
        assert_eq!(default_id("mon-app_2"), "com.example.monapp2");
        // B-103 : toujours un identifiant accepté par Android (et par naflow.toml).
        for (nom, id) in [
            ("class", "com.example.classapp"),
            ("new", "com.example.newapp"),
            ("int", "com.example.intapp"),
            ("1site", "com.example.app1site"),
            ("---", "com.example.app"),
            ("Mon-App", "com.example.monapp"),
        ] {
            assert_eq!(default_id(nom), id, "{nom}");
            let toml = format!("[app]\nnom = \"A\"\nidentifiant = \"{id}\"\nversion = \"1.0.0\"\n");
            assert!(naflow_config::AppConfig::from_toml(&toml).is_ok(), "{id} refusé");
        }
    }

    #[test]
    fn creation_sur_le_disque() {
        let parent = std::env::temp_dir().join(format!("naflow-new-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&parent);
        std::fs::create_dir_all(&parent).unwrap();
        let dir = create(&parent, &options("essai")).unwrap();
        assert!(dir.join("src/lib.rs").is_file());
        assert!(dir.join("tests/interface.rs").is_file());
        // Pas d'écrasement.
        let e = create(&parent, &options("essai")).unwrap_err().to_string();
        assert!(e.contains("existe déjà"), "{e}");
        // Le projet créé se recharge et est déjà synchronisé.
        let projet = crate::project::load(&dir).unwrap();
        assert_eq!(projet.package, "essai");
        assert!(!projet.synced().unwrap().changed);
        std::fs::remove_dir_all(&parent).unwrap();
    }

    #[test]
    fn projet_typescript_structure_imposee() {
        let o = NewOptions { name: "caisse".into(), typescript: true, ..Default::default() };
        let files = files(&o).unwrap();
        let names: Vec<_> = files.iter().map(|(p, _)| p.to_string_lossy().into_owned()).collect();
        for attendu in [
            "naflow.toml",
            "Cargo.toml",
            "package.json",
            "tsconfig.json",
            "app/layout.tsx",
            "app/page.tsx",
            "components/Compteur.tsx",
        ] {
            assert!(names.iter().any(|n| n == attendu), "{attendu} manquant : {names:?}");
        }
        let cargo = file(&files, "Cargo.toml");
        assert!(cargo.contains("path = \".naflow/lib.rs\"") && cargo.contains("naflow-js = { git ="), "{cargo}");
        assert!(cargo.contains("package = \"com.example.caisse\""), "bloc Android généré");
        assert!(file(&files, "tsconfig.json").contains("\"jsxImportSource\": \"@naflow/ui\""));
        assert!(file(&files, "tsconfig.json").contains("\"next/link\": [\"./.naflow/ui/next-link.ts\"]"));
        assert!(file(&files, ".gitignore").contains("/.naflow/"));
        let local = NewOptions { naflow_path: Some("/src/naflow/crates/naflow".into()), ..o };
        assert!(
            file(&files_of(&local), "Cargo.toml").contains("naflow-js = { path = \"/src/naflow/crates/naflow-js\" }")
        );
    }

    fn files_of(o: &NewOptions) -> Vec<(PathBuf, String)> {
        files(o).unwrap()
    }
}
