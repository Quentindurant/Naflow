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
}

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
/// `com.example`).
pub fn default_id(name: &str) -> String {
    let last: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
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

/// Les fichiers du nouveau projet, chemins relatifs à son dossier.
pub fn files(options: &NewOptions) -> Result<Vec<(PathBuf, String)>, CliError> {
    check_name(&options.name)?;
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
    let config = AppConfig::from_toml(&naflow_toml).map_err(|errors| {
        let lines: Vec<String> = errors.0.iter().map(|e| format!("  ✗ {} : {}", e.field, e.message)).collect();
        CliError::new(format!("configuration refusée :\n{}", lines.join("\n")))
    })?;

    let dependency = match &options.naflow_path {
        Some(path) => format!("{{ path = {} }}", toml_quoted(&path.to_string_lossy())),
        None => format!("{{ git = {} }}", toml_quoted(NAFLOW_GIT)),
    };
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
"#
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

/// Crée le projet dans `parent/<nom>` ; refuse d'écraser un dossier non vide.
pub fn create(parent: &Path, options: &NewOptions) -> Result<PathBuf, CliError> {
    let files = files(options)?;
    let dir = parent.join(&options.name);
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
    fn nom_affiche_et_identifiant_par_defaut() {
        assert_eq!(display_name_from("mon-app_2"), "Mon App 2");
        assert_eq!(display_name_from("caisse"), "Caisse");
        assert_eq!(default_id("mon-app_2"), "com.example.monapp2");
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
}
