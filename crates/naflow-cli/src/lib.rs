//! # naflow-cli
//!
//! La commande `naflow` : de l'idée à l'app sur le téléphone, sans Gradle ni Android Studio
//! ([RFC 0001](https://github.com/Quentindurant/Naflow/blob/main/docs/rfc/0001-cli-naflow.md),
//! [RFC 0005](https://github.com/Quentindurant/Naflow/blob/main/docs/rfc/0005-parite-expo-et-au-dela.md)).
//!
//! ```text
//! naflow new mon-app        # un projet prêt à lancer et à tester
//! naflow web https://monsite.fr   # le site dans une app Android : projet + APK
//! naflow doctor             # ce qui manque pour Android, et comment le corriger
//! naflow run android        # compile, installe et lance sur le téléphone branché
//! naflow build android      # APK signé
//! ```
#![forbid(unsafe_code)]

pub mod add;
pub mod android;
pub mod doctor;
pub mod host;
pub mod icon;
pub mod init;
pub mod new;
pub mod project;
pub mod reseau;
pub mod site;
pub mod sync;
pub mod typescript;

use std::io::Write;
use std::path::{Path, PathBuf};

use naflow_config::AndroidAbi;

use crate::android::{BuildOptions, Signing};
use crate::host::Host;
use crate::sync::VersionSync;

/// Version de la CLI (celle de Naflow).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Erreur de la CLI, avec un message en français prêt à afficher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliError {
    message: String,
    /// Code de sortie : 1 pour un échec, 2 pour une commande mal écrite.
    pub code: i32,
}

impl CliError {
    /// Échec (code 1).
    pub fn new(message: impl Into<String>) -> Self {
        CliError { message: message.into(), code: 1 }
    }

    /// Commande mal écrite (code 2).
    pub fn usage(message: impl Into<String>) -> Self {
        CliError { message: message.into(), code: 2 }
    }
}

impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CliError {}

/// Aide affichée par `naflow aide`.
pub const HELP: &str = "\
naflow — créer, vérifier, construire et lancer une app Naflow

UTILISATION
  naflow <commande> [options]

COMMANDES
  new <nom>              Crée un projet prêt à lancer (bureau, Android) et à tester
      --id <identifiant>     identifiant de l'app (ex. fr.monentreprise.monapp)
      --nom-affiche <nom>    nom sous l'icône (par défaut : tiré du nom du projet)
      --naflow-local <dir>   utilise une copie locale de la crate naflow
      --web <url>            modèle « coque web » : l'app affiche ce site
      --typescript           modèle TypeScript/JSX, rendu en natif (app/page.tsx)
  web <url>              Le site dans une app Android en une commande : crée le projet
                         (coque web) puis construit l'APK signé
      --nom <nom>            nom du projet (par défaut : tiré de l'adresse)
      --sans-site            ne pas lire le site (sinon : nom, icône et couleur de lancement
                             pris dans son manifeste web, par curl)
      --id, --nom-affiche, --naflow-local   comme pour new
      --debug, --architecture <a>          comme pour build android
  init <url>             Dans le dépôt d'un site existant (Next.js…) : ajoute l'app mobile
                         (coque web dans mobile/) et le workflow « un APK à chaque push »,
                         puis montre les routes Next.js embarquables plus tard
      --sans-site, --id, --nom-affiche, --naflow-local   comme pour web
  init --natif [url]     Pareil, mais l'app est native (TypeScript, @naflow/ui) : un écran par
                         route embarquable du site Next.js, avec ce qu'il faut y réécrire
  add <module>           Active un module natif (camera, location, haptics…) et ses permissions
      --raison \"<texte>\"   pourquoi l'app en a besoin (obligatoire pour les données sensibles)
  doctor                 Vérifie l'installation (Rust, cibles, SDK/NDK Android, Java…)
      --corriger             installe ce qui peut l'être automatiquement
  check                  Valide naflow.toml et vérifie que Cargo.toml est à jour
  analyser [dossier]     Projet Next.js : quelles routes peuvent être embarquées dans l'app,
                         lesquelles restent connectées au serveur, et pourquoi
      --json                 rapport en JSON (format stable, pour les outils et la CI)
      --markdown             rapport en Markdown (résumé d'un job GitHub Actions)
      --natif                ce qu'il faut réécrire pour porter les pages en natif (@naflow/ui)
      --embarquee <route>    échoue si cette route n'est pas embarquée (répétable, pour la CI)
  sync                   Écrit dans Cargo.toml ce que naflow.toml décide
      --verifier             échoue si Cargo.toml n'est pas à jour (pour la CI)
  build android          Construit l'APK signé (release ; --debug pour un build de débogage)
      --architecture <a>     une seule architecture : arm64, armv7, x86_64, x86
  dev                    Lance l'app sur l'ordinateur (compile d'abord le TypeScript si besoin)
  bundle                 Compile le TypeScript de l'app en .naflow/bundle.js, sans lancer cargo
                         (pour une compilation à la main, comme iOS : scripts/build-ios.sh)
  run android            Construit, installe et lance l'app sur le téléphone branché
      --appareil <série>     choisit l'appareil (voir `adb devices`)
      --journaux             affiche ensuite les journaux de l'app
  version                Affiche la version
  aide                   Affiche cette aide

OPTION GÉNÉRALE
  -C, --dossier <dir>    travaille dans ce dossier plutôt que le dossier courant

Documentation : https://github.com/Quentindurant/Naflow/blob/main/docs/guide/cli.md
";

/// Commande analysée.
/// Format du rapport de `naflow analyser`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportFormat {
    Text,
    Json,
    Markdown,
    /// `--natif` : ce qu'il faut réécrire pour porter les routes embarquées en natif (B-101).
    Native,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `naflow new`.
    New(new::NewOptions),
    /// `naflow web <url>` : `new --web` puis `build android`.
    Web {
        /// Le projet à créer (avec `web` renseigné).
        new: new::NewOptions,
        /// Options de build.
        build: BuildOptions,
        /// Lire le site (manifeste, icône) pour remplir le projet ; `--sans-site` pour non.
        site: bool,
    },
    /// `naflow init <url>` : ajoute l'app mobile (coque web dans `mobile/`) et le workflow
    /// Android à un dépôt web existant.
    Init {
        /// La coque à créer (`web` renseigné).
        new: new::NewOptions,
        /// Lire le site (manifeste, icônes).
        site: bool,
        /// `--natif` : app TypeScript native, écrans repris des routes du site (B-101b).
        native: bool,
    },
    /// `naflow add`.
    Add {
        /// Nom du module.
        module: String,
        /// Raison montrée à l'utilisateur.
        reason: Option<String>,
    },
    /// `naflow doctor`.
    Doctor {
        /// Lancer les corrections automatiques.
        fix: bool,
    },
    /// `naflow check`.
    Check,
    /// `naflow sync`.
    Sync {
        /// Seulement vérifier.
        check_only: bool,
    },
    /// `naflow build android`.
    BuildAndroid(BuildOptions),
    /// `naflow run android`.
    RunAndroid {
        /// Options de build.
        build: BuildOptions,
        /// Numéro de série de l'appareil.
        device: Option<String>,
        /// Afficher les journaux après le lancement.
        logs: bool,
    },
    /// `naflow analyser [dossier]` : routes d'un projet Next.js embarquables ou connectées.
    Analyze {
        /// Le projet Next.js (par défaut : le dossier de travail).
        project: Option<PathBuf>,
        /// Texte, `--json` (format stable, pour les outils) ou `--markdown` (résumé de CI).
        format: ReportFormat,
        /// `--embarquee <route>` : routes qui doivent rester embarquées (échec sinon).
        embedded: Vec<String>,
    },
    /// `naflow dev`.
    Dev,
    /// `naflow bundle` : le TypeScript compilé, sans cargo (B-107b).
    Bundle,
    /// `naflow version`.
    Version,
    /// `naflow aide`.
    Help,
}

/// Commande et dossier de travail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    /// La commande.
    pub command: Command,
    /// `-C <dossier>`.
    pub dir: Option<PathBuf>,
}

fn value(args: &mut std::vec::IntoIter<String>, option: &str) -> Result<String, CliError> {
    args.next().filter(|v| !v.starts_with("--")).ok_or_else(|| CliError::usage(format!("{option} attend une valeur")))
}

fn platform(args: &mut std::vec::IntoIter<String>, command: &str) -> Result<(), CliError> {
    match args.next().as_deref() {
        Some("android") => Ok(()),
        Some("ios") => Err(CliError::new(format!(
            "`naflow {command} ios` arrive plus tard (il faut un Mac ou la CI macOS) : voir la RFC 0001"
        ))),
        Some(other) => Err(CliError::usage(format!("plateforme « {other} » inconnue : `naflow {command} android`"))),
        None => Err(CliError::usage(format!("précise la plateforme : `naflow {command} android`"))),
    }
}

fn abi(name: &str) -> Result<AndroidAbi, CliError> {
    AndroidAbi::from_name(name)
        .ok_or_else(|| CliError::usage(format!("architecture « {name} » inconnue : arm64, armv7, x86_64 ou x86")))
}

/// Analyse les arguments (sans le nom du programme).
pub fn parse(args: Vec<String>) -> Result<Invocation, CliError> {
    let mut dir = None;
    let mut rest = Vec::new();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-C" | "--dossier" | "--dir" => dir = Some(PathBuf::from(value(&mut it, &arg)?)),
            _ => rest.push(arg),
        }
    }
    let mut it = rest.into_iter();
    let Some(name) = it.next() else {
        return Ok(Invocation { command: Command::Help, dir });
    };
    let command = match name.as_str() {
        "new" | "nouveau" => {
            let mut options = new::NewOptions::default();
            while let Some(arg) = it.next() {
                match arg.as_str() {
                    "--id" | "--identifiant" => options.id = Some(value(&mut it, &arg)?),
                    "--nom-affiche" | "--display-name" => options.display_name = Some(value(&mut it, &arg)?),
                    "--naflow-local" | "--naflow-path" => {
                        options.naflow_path = Some(PathBuf::from(value(&mut it, &arg)?))
                    }
                    "--web" => options.web = Some(value(&mut it, &arg)?),
                    "--typescript" | "--ts" => options.typescript = true,
                    "--modele" | "--template" => match value(&mut it, &arg)?.as_str() {
                        "typescript" | "ts" | "tsx" => options.typescript = true,
                        "rust" => options.typescript = false,
                        "web" => {
                            return Err(CliError::usage("modèle web : `naflow new mon-app --web https://monsite.fr`"))
                        }
                        other => {
                            return Err(CliError::usage(format!(
                                "modèle « {other} » inconnu : rust (par défaut), typescript, ou --web <url>"
                            )))
                        }
                    },
                    a if a.starts_with('-') => return Err(CliError::usage(format!("option inconnue pour new : {a}"))),
                    a if options.name.is_empty() => options.name = a.to_string(),
                    a => return Err(CliError::usage(format!("argument en trop : {a}"))),
                }
            }
            if options.name.is_empty() {
                return Err(CliError::usage("donne un nom : `naflow new mon-app`"));
            }
            Command::New(options)
        }
        "web" => {
            let mut options = new::NewOptions::default();
            let mut build = BuildOptions::default();
            let mut name = None;
            let mut site = true;
            while let Some(arg) = it.next() {
                match arg.as_str() {
                    "--sans-site" | "--offline" => site = false,
                    "--nom" | "--name" => name = Some(value(&mut it, &arg)?),
                    "--id" | "--identifiant" => options.id = Some(value(&mut it, &arg)?),
                    "--nom-affiche" | "--display-name" => options.display_name = Some(value(&mut it, &arg)?),
                    "--naflow-local" | "--naflow-path" => {
                        options.naflow_path = Some(PathBuf::from(value(&mut it, &arg)?))
                    }
                    "--debug" => build.debug = true,
                    "--release" => build.debug = false,
                    "--architecture" | "--arch" | "--abi" => build.abi = Some(abi(&value(&mut it, &arg)?)?),
                    a if a.starts_with('-') => return Err(CliError::usage(format!("option inconnue pour web : {a}"))),
                    a if options.web.is_none() => options.web = Some(a.to_string()),
                    a => return Err(CliError::usage(format!("argument en trop : {a}"))),
                }
            }
            let url =
                options.web.clone().ok_or_else(|| CliError::usage("quel site ? `naflow web https://monsite.fr`"))?;
            options.name = match name {
                Some(name) => name,
                None => new::name_from_url(&url).ok_or_else(|| {
                    CliError::usage(format!("impossible de tirer un nom de « {url} » : précise-le avec --nom mon-app"))
                })?,
            };
            Command::Web { new: options, build, site }
        }
        "init" => {
            let mut options = new::NewOptions::default();
            let mut site = true;
            let mut native = false;
            while let Some(arg) = it.next() {
                match arg.as_str() {
                    "--sans-site" | "--offline" => site = false,
                    "--natif" | "--native" => native = true,
                    "--id" | "--identifiant" => options.id = Some(value(&mut it, &arg)?),
                    "--nom-affiche" | "--display-name" => options.display_name = Some(value(&mut it, &arg)?),
                    "--naflow-local" | "--naflow-path" => {
                        options.naflow_path = Some(PathBuf::from(value(&mut it, &arg)?))
                    }
                    a if a.starts_with('-') => return Err(CliError::usage(format!("option inconnue pour init : {a}"))),
                    a if options.web.is_none() => options.web = Some(a.to_string()),
                    a => return Err(CliError::usage(format!("argument en trop : {a}"))),
                }
            }
            if native {
                // Pas de coque : l'adresse du site, facultative, ne sert qu'au nom de l'app.
                let url = options.web.take();
                options.typescript = true;
                options.name = url.as_deref().and_then(new::name_from_url).unwrap_or_default();
                Command::Init { new: options, site: false, native }
            } else {
                let url = options.web.clone().ok_or_else(|| {
                    CliError::usage(
                        "l'adresse du site déployé ? `naflow init https://monsite.fr` (dans le dépôt du site)",
                    )
                })?;
                options.name = new::name_from_url(&url)
                    .ok_or_else(|| CliError::usage(format!("impossible de tirer un nom de « {url} »")))?;
                Command::Init { new: options, site, native }
            }
        }
        "add" | "ajouter" => {
            let mut module = None;
            let mut reason = None;
            while let Some(arg) = it.next() {
                match arg.as_str() {
                    "--raison" | "--reason" => reason = Some(value(&mut it, &arg)?),
                    a if a.starts_with('-') => return Err(CliError::usage(format!("option inconnue pour add : {a}"))),
                    a if module.is_none() => module = Some(a.to_string()),
                    a => return Err(CliError::usage(format!("un seul module à la fois (argument en trop : {a})"))),
                }
            }
            let module = module.ok_or_else(|| CliError::usage("quel module ? `naflow add camera --raison \"…\"`"))?;
            Command::Add { module, reason }
        }
        "doctor" | "docteur" => {
            let mut fix = false;
            for arg in it.by_ref() {
                match arg.as_str() {
                    "--corriger" | "--fix" => fix = true,
                    a => return Err(CliError::usage(format!("option inconnue pour doctor : {a}"))),
                }
            }
            Command::Doctor { fix }
        }
        "check" | "verifier" | "vérifier" => {
            if let Some(a) = it.next() {
                return Err(CliError::usage(format!("argument inconnu pour check : {a}")));
            }
            Command::Check
        }
        "sync" => {
            let mut check_only = false;
            for arg in it.by_ref() {
                match arg.as_str() {
                    "--verifier" | "--vérifier" | "--check" => check_only = true,
                    a => return Err(CliError::usage(format!("option inconnue pour sync : {a}"))),
                }
            }
            Command::Sync { check_only }
        }
        "build" | "construire" | "run" | "lancer" => {
            let run = matches!(name.as_str(), "run" | "lancer");
            platform(&mut it, if run { "run" } else { "build" })?;
            let mut build = BuildOptions::default();
            let mut device = None;
            let mut logs = false;
            while let Some(arg) = it.next() {
                match arg.as_str() {
                    "--debug" => build.debug = true,
                    "--release" => build.debug = false,
                    "--architecture" | "--arch" | "--abi" => build.abi = Some(abi(&value(&mut it, &arg)?)?),
                    "--appareil" | "--device" if run => device = Some(value(&mut it, &arg)?),
                    "--journaux" | "--logs" if run => logs = true,
                    a => return Err(CliError::usage(format!("option inconnue : {a}"))),
                }
            }
            if run {
                Command::RunAndroid { build, device, logs }
            } else {
                Command::BuildAndroid(build)
            }
        }
        "analyser" | "analyze" => {
            let mut project = None;
            let mut json = false;
            let mut markdown = false;
            let mut native = false;
            let mut embedded = Vec::new();
            while let Some(arg) = it.next() {
                match arg.as_str() {
                    "--json" => json = true,
                    "--markdown" => markdown = true,
                    "--natif" | "--native" => native = true,
                    "--embarquee" | "--embedded" => match it.next() {
                        Some(route) if route.starts_with('/') => embedded.push(route),
                        Some(route) => {
                            return Err(CliError::usage(format!(
                                "--embarquee attend une route qui commence par / (reçu : {route})"
                            )))
                        }
                        None => return Err(CliError::usage("--embarquee attend une route (ex. /produits/[id])")),
                    },
                    a if a.starts_with('-') => {
                        return Err(CliError::usage(format!("option inconnue pour analyser : {a}")))
                    }
                    a if project.is_none() => project = Some(PathBuf::from(a)),
                    a => return Err(CliError::usage(format!("un seul projet à la fois (argument en trop : {a})"))),
                }
            }
            if [json, markdown, native].iter().filter(|f| **f).count() > 1 {
                return Err(CliError::usage("--json, --markdown ou --natif : un seul à la fois"));
            }
            let format = if json {
                ReportFormat::Json
            } else if markdown {
                ReportFormat::Markdown
            } else if native {
                ReportFormat::Native
            } else {
                ReportFormat::Text
            };
            Command::Analyze { project, format, embedded }
        }
        "dev" => {
            if let Some(a) = it.next() {
                return Err(CliError::usage(format!("argument inconnu pour dev : {a}")));
            }
            Command::Dev
        }
        "bundle" => {
            if let Some(a) = it.next() {
                return Err(CliError::usage(format!("argument inconnu pour bundle : {a}")));
            }
            Command::Bundle
        }
        "version" | "--version" | "-V" => Command::Version,
        "aide" | "help" | "--help" | "-h" => Command::Help,
        other => {
            return Err(CliError::usage(format!("commande « {other} » inconnue (voir `naflow aide`)")));
        }
    };
    Ok(Invocation { command, dir })
}

/// Lance la CLI ; renvoie le code de sortie. `out` reçoit les messages, `err` les erreurs.
pub fn run(args: Vec<String>, host: &dyn Host, cwd: &Path, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let result = parse(args).and_then(|invocation| {
        let dir = match &invocation.dir {
            Some(d) if d.is_absolute() => d.clone(),
            Some(d) => cwd.join(d),
            None => cwd.to_path_buf(),
        };
        execute(invocation.command, host, &dir, out)
    });
    match result {
        Ok(()) => 0,
        Err(e) => {
            let _ = writeln!(err, "erreur : {e}");
            if e.code == 2 {
                let _ = writeln!(err, "(aide : `naflow aide`)");
            }
            e.code
        }
    }
}

fn io(e: std::io::Error) -> CliError {
    CliError::new(format!("écriture impossible : {e}"))
}

fn execute(command: Command, host: &dyn Host, dir: &Path, out: &mut dyn Write) -> Result<(), CliError> {
    match command {
        Command::Help => out.write_all(HELP.as_bytes()).map_err(io),
        Command::Version => writeln!(out, "naflow {VERSION}").map_err(io),
        Command::New(options) => cmd_new(&options, dir, out),
        Command::Dev => cmd_dev(host, dir, out),
        Command::Bundle => cmd_bundle(host, dir, out),
        Command::Analyze { project, format, embedded } => {
            cmd_analyze(&project.map_or_else(|| dir.to_path_buf(), |p| dir.join(p)), format, &embedded, out)
        }
        Command::Web { new, build, site } => cmd_web(&new, &build, site, host, dir, out),
        Command::Init { new, native: true, .. } => cmd_init_native(&new, dir, out),
        Command::Init { new, site, native: false } => cmd_init(&new, site, host, dir, out),
        Command::Add { module, reason } => cmd_add(&module, reason.as_deref(), dir, out),
        Command::Doctor { fix } => cmd_doctor(fix, host, dir, out),
        Command::Check => cmd_check(dir, out),
        Command::Sync { check_only } => cmd_sync(check_only, dir, out),
        Command::BuildAndroid(options) => cmd_build_android(&options, host, dir, out).map(|_| ()),
        Command::RunAndroid { build, device, logs } => cmd_run_android(&build, device.as_deref(), logs, host, dir, out),
    }
}

/// `naflow analyser` : le rapport de compatibilité d'un projet Next.js (RFC 0003).
///
/// Le rapport est toujours écrit en entier ; ensuite, une route de `embedded` qui n'est pas
/// embarquée fait échouer la commande (code 1), pour qu'une CI le voie.
fn cmd_analyze(project: &Path, format: ReportFormat, embedded: &[String], out: &mut dyn Write) -> Result<(), CliError> {
    let report = naflow_next::analyze(project).map_err(|e| CliError::new(e.to_string()))?;
    write_report(project, &report, format, out)?;
    let missing = report.not_embedded(embedded);
    if missing.is_empty() {
        return Ok(());
    }
    Err(CliError::new(format!(
        "{} route(s) attendue(s) embarquée(s) ne le sont pas :\n  {}",
        missing.len(),
        missing.join("\n  ")
    )))
}

fn write_report(
    project: &Path,
    report: &naflow_next::Report,
    format: ReportFormat,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    match format {
        ReportFormat::Json => {
            let text = serde_json::to_string_pretty(&report.to_json()).map_err(|e| CliError::new(e.to_string()))?;
            return writeln!(out, "{text}").map_err(io);
        }
        ReportFormat::Markdown => return write!(out, "{}", report.to_markdown()).map_err(io),
        ReportFormat::Native => return write!(out, "{}", report.native_text()).map_err(io),
        ReportFormat::Text => {}
    }
    let routers: Vec<String> = [(&report.app_dir, "App Router"), (&report.pages_dir, "Pages Router")]
        .into_iter()
        .filter_map(|(dir, name)| dir.as_ref().map(|d| format!("{}/ ({name})", d.display())))
        .collect();
    writeln!(out, "🔎 Routes Next.js de {} : {}\n", project.display(), routers.join(", ")).map_err(io)?;
    writeln!(out, "{report}").map_err(io)?;
    writeln!(
        out,
        "\nEmbarquée : générée au build, dans l'app, sans serveur. Connectée : rendue par le serveur Next.js, \
         l'app la charge en ligne."
    )
    .map_err(io)
}

fn cmd_new(options: &new::NewOptions, dir: &Path, out: &mut dyn Write) -> Result<(), CliError> {
    let project = new::create(dir, options)?;
    let name = &options.name;
    if options.typescript {
        writeln!(
            out,
            "✅ Projet TypeScript créé dans {}\n\n  cd {name}\n  naflow dev               # l'app sur le bureau\n  \
             naflow doctor            # prêt pour Android ? (Node, SDK…)\n  naflow run android       # sur le \
             téléphone branché\n\nLe code est dans app/ (page.tsx, layout.tsx) et components/ ; la configuration \
             dans naflow.toml.",
            project.display()
        )
        .map_err(io)?;
    } else if options.web.is_some() {
        writeln!(
            out,
            "✅ Projet « coque web » créé dans {}\n\n  cd {name}\n  cargo test               # vérifie la \
             configuration de la coque\n  naflow doctor            # prêt pour Android ?\n  naflow run android       \
             # sur le téléphone branché\n\nLa configuration de l'app (adresse du site, nom…) est dans naflow.toml.",
            project.display()
        )
        .map_err(io)?;
    } else {
        writeln!(
            out,
            "✅ Projet créé dans {}\n\n  cd {name}\n  cargo run                # l'app sur le bureau\n  cargo test               # \
         ses tests d'interface\n  naflow doctor            # prêt pour Android ?\n  naflow run android       # \
         sur le téléphone branché\n\nLa configuration de l'app est dans naflow.toml.",
            project.display()
        )
        .map_err(io)?;
    }
    if options.id.is_none() {
        writeln!(
            out,
            "\n⚠️  Identifiant provisoire « {} » : remplace-le dans naflow.toml avant de publier (Google Play refuse com.example).",
            new::default_id(name)
        )
        .map_err(io)?;
    }
    Ok(())
}

/// Options d'une coque web, complétées par ce que le site fournit (nom, icônes, couleur).
/// L'adresse est vérifiée avant toute requête : un site refusé n'est même pas contacté.
fn with_site(
    options: &new::NewOptions,
    site: bool,
    host: &dyn Host,
    out: &mut dyn Write,
) -> Result<new::NewOptions, CliError> {
    new::files(options)?;
    let mut options = options.clone();
    if site {
        let url = options.web.clone().unwrap_or_default();
        writeln!(out, "🌐 Lecture du site {url} (nom, icône, couleur)…").map_err(io)?;
        let info = site::discover(host, &url);
        for note in &info.notes {
            writeln!(out, "   {note}").map_err(io)?;
        }
        if options.display_name.is_none() {
            options.display_name = info.name;
        }
        options.icon = info.icon.map(|(bytes, _)| bytes);
        options.adaptive_icon = info.adaptive_icon.map(|(bytes, _)| bytes);
        options.splash = info.background;
    }
    Ok(options)
}

/// `naflow init <url>` : l'app mobile d'un dépôt web existant (B-014b).
fn cmd_init(
    options: &new::NewOptions,
    site: bool,
    host: &dyn Host,
    dir: &Path,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let web = init::detect(dir)?;
    let mobile = dir.join(init::MOBILE_DIR);
    if mobile.exists() {
        return Err(CliError::new(format!(
            "{} existe déjà : l'app mobile est déjà là (`naflow -C {} check`)",
            mobile.display(),
            init::MOBILE_DIR
        )));
    }
    let options = with_site(options, site, host, out)?;
    let project = new::create_in(&mobile, &options)?;
    // Le workflow du projet créé ne servirait à rien dans un sous-dossier : GitHub ne lit que
    // celui de la racine du dépôt.
    let _ = std::fs::remove_dir_all(project.join(".github"));
    writeln!(out, "✅ App mobile (coque web) créée dans {}/", init::MOBILE_DIR).map_err(io)?;
    match init::write_workflow(dir, web.next_app.as_deref())? {
        init::Workflow::Written(path) => {
            writeln!(out, "✅ {} : un APK à chaque push (onglet Actions)", path.display()).map_err(io)?
        }
        init::Workflow::Kept(path) => writeln!(
            out,
            "ℹ️  {} existe déjà : gardé tel quel (le projet à construire est `project: {}`)",
            path.display(),
            init::MOBILE_DIR
        )
        .map_err(io)?,
    }
    if options.id.is_none() {
        writeln!(
            out,
            "⚠️  Identifiant provisoire « {} » : remplace-le dans {}/naflow.toml avant de publier.",
            new::default_id(&options.name),
            init::MOBILE_DIR
        )
        .map_err(io)?;
    }
    match web.next_app {
        Some(next) => {
            let shown = if next.as_os_str().is_empty() { ".".into() } else { next.display().to_string() };
            writeln!(out, "\n🔎 Projet Next.js trouvé ({shown}). L'app affiche le site déployé ; voici ce qui pourra y être embarqué plus tard :\n").map_err(io)?;
            match naflow_next::analyze(&dir.join(&next)) {
                Ok(report) => {
                    writeln!(out, "{report}").map_err(io)?;
                    writeln!(
                        out,
                        "\nPour en faire des écrans natifs : naflow analyser {shown} --natif (ce qu'il faut réécrire)."
                    )
                    .map_err(io)?
                }
                Err(e) => writeln!(out, "   analyse impossible : {e}").map_err(io)?,
            }
        }
        None => writeln!(out, "\nℹ️  Pas d'app Next.js trouvée dans package.json : l'app affiche le site déployé.")
            .map_err(io)?,
    }
    writeln!(
        out,
        "\nEnsuite :\n  git add {0} .github && git commit -m \"feat: app mobile (Naflow)\" && git push\n  \
         naflow -C {0} run android      # sur le téléphone branché",
        init::MOBILE_DIR
    )
    .map_err(io)
}

/// `naflow init --natif` : l'app mobile native d'un dépôt Next.js (B-101b). Les écrans
/// reprennent les routes embarquables du site, chacun avec ce qu'il faut y réécrire.
fn cmd_init_native(options: &new::NewOptions, dir: &Path, out: &mut dyn Write) -> Result<(), CliError> {
    let web = init::detect(dir)?;
    let next = web.next_app.ok_or_else(|| {
        CliError::new("--natif reprend les routes d'une app Next.js : aucune trouvée dans package.json")
    })?;
    let mobile = dir.join(init::MOBILE_DIR);
    if mobile.exists() {
        return Err(CliError::new(format!(
            "{} existe déjà : l'app mobile est déjà là (`naflow -C {} check`)",
            mobile.display(),
            init::MOBILE_DIR
        )));
    }
    let shown =
        if next.as_os_str().is_empty() { ".".to_string() } else { next.display().to_string().replace('\\', "/") };
    let report = naflow_next::analyze(&dir.join(&next)).map_err(|e| CliError::new(e.to_string()))?;
    let mut options = options.clone();
    if options.name.is_empty() {
        // Sans adresse : le nom du dossier du dépôt.
        let folder =
            std::fs::canonicalize(dir).ok().and_then(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()));
        options.name = folder.as_deref().and_then(new::name_from_url).unwrap_or_else(|| "app".to_string());
    }
    let display = options.display_name.clone().unwrap_or_else(|| new::display_name_from(&options.name));
    let screens = init::native_screens(&report, if shown == "." { "" } else { &shown }, &display, &dir.join(&next));
    let converted = screens.files.iter().filter(|(_, code)| code.starts_with(init::CONVERTED)).count();
    // Tout s'écrit dans un dossier temporaire, renommé en `mobile/` à la fin : une erreur en
    // cours de route ne laisse pas d'app à moitié créée (B-106d1b).
    staged(&dir.join(init::MOBILE_STAGING_DIR), &mobile, |project| {
        write_native_app(project, &options, &display, &screens)
    })?;
    let routes: Vec<String> = report
        .routes
        .iter()
        .filter(|r| r.verdict == naflow_next::Verdict::Embarquee)
        .map(|r| naflow_next::display_safe(&r.path))
        .collect();
    writeln!(
        out,
        "✅ App mobile native (TypeScript) créée dans {}/ : {} écran(s) repris du site ({})",
        init::MOBILE_DIR,
        routes.len(),
        routes.join(", ")
    )
    .map_err(io)?;
    if converted > 0 {
        writeln!(
            out,
            "   {converted} écran(s) converti(s) automatiquement (balises HTML → @naflow/ui) : vérifie le rendu."
        )
        .map_err(io)?;
    }
    if !screens.fetch_hosts.is_empty() {
        let hosts: Vec<String> = screens.fetch_hosts.iter().map(|h| naflow_next::display_safe(h)).collect();
        writeln!(
            out,
            "   🌐 fetch : hôtes déclarés dans {}/naflow.toml ({}) ; les autres seront refusés",
            init::MOBILE_DIR,
            hosts.join(", ")
        )
        .map_err(io)?;
    }
    for warning in &screens.warnings {
        writeln!(out, "   ⚠️  {warning} : à réécrire, voir l'en-tête de l'écran").map_err(io)?;
    }
    writeln!(
        out,
        "   Les autres écrans de {}/app/ listent, en commentaire, ce qu'il faut réécrire depuis le site.",
        init::MOBILE_DIR
    )
    .map_err(io)?;
    let elsewhere: Vec<String> = report
        .routes
        .iter()
        .filter(|r| r.verdict != naflow_next::Verdict::Embarquee)
        .map(|r| naflow_next::display_safe(&r.path))
        .collect();
    if !elsewhere.is_empty() {
        writeln!(out, "   Restent sur le site : {}", elsewhere.join(", ")).map_err(io)?;
    }
    match init::write_workflow(dir, Some(&next))? {
        init::Workflow::Written(path) => {
            writeln!(out, "✅ {} : un APK à chaque push (onglet Actions)", path.display()).map_err(io)?
        }
        init::Workflow::Kept(path) => writeln!(
            out,
            "ℹ️  {} existe déjà : gardé tel quel (le projet à construire est `project: {}`)",
            path.display(),
            init::MOBILE_DIR
        )
        .map_err(io)?,
    }
    if options.id.is_none() {
        writeln!(
            out,
            "⚠️  Identifiant provisoire « {} » : remplace-le dans {}/naflow.toml avant de publier.",
            new::default_id(&options.name),
            init::MOBILE_DIR
        )
        .map_err(io)?;
    }
    writeln!(
        out,
        "\nEnsuite :\n  naflow -C {0} dev              # les écrans sur le bureau\n  \
         naflow analyser {shown} --natif    # le détail de ce qu'il faut réécrire\n  \
         git add {0} .github && git commit -m \"feat: app mobile native (Naflow)\" && git push",
        init::MOBILE_DIR
    )
    .map_err(io)
}

/// Écrit un dossier par `build` dans `staging`, puis le renomme en `target` : si `build`
/// échoue en cours de route, `staging` est effacé et `target` n'existe pas (B-106d1b).
fn staged(staging: &Path, target: &Path, build: impl FnOnce(&Path) -> Result<(), CliError>) -> Result<(), CliError> {
    if staging.exists() {
        // Reste d'une commande interrompue : il porte notre nom, il est à nous.
        std::fs::remove_dir_all(staging)
            .map_err(|e| CliError::new(format!("{} : suppression impossible : {e}", staging.display())))?;
    }
    let built = build(staging).and_then(|()| {
        std::fs::rename(staging, target)
            .map_err(|e| CliError::new(format!("{} : création impossible : {e}", target.display())))
    });
    if let Err(e) = built {
        let _ = std::fs::remove_dir_all(staging);
        return Err(CliError::new(format!("{e}\n(rien n'a été écrit : {} n'a pas été créé)", target.display())));
    }
    Ok(())
}

/// L'app de `naflow init --natif`, écrite dans `project` (un dossier temporaire) : le modèle
/// TypeScript sans son exemple, les écrans du site, les hôtes de `fetch` (RFC 0007) déclarés
/// dans `naflow.toml` avant `prepare`, qui installe la politique dans l'app.
fn write_native_app(
    project: &Path,
    options: &new::NewOptions,
    display: &str,
    screens: &init::NativeScreens,
) -> Result<(), CliError> {
    let project = new::create_in(project, options)?;
    let _ = std::fs::remove_dir_all(project.join(".github"));
    // L'exemple du modèle laisse la place aux écrans du site.
    let _ = std::fs::remove_dir_all(project.join("components"));
    let _ = std::fs::remove_dir_all(project.join("app"));
    for (path, content) in &screens.files {
        let path = project.join(path);
        std::fs::create_dir_all(path.parent().expect("dossier de l'écran"))
            .and_then(|_| std::fs::write(&path, content))
            .map_err(|e| CliError::new(format!("écriture de {} impossible : {e}", path.display())))?;
    }
    if !screens.fetch_hosts.is_empty() {
        let hosts: Vec<String> = screens.fetch_hosts.iter().cloned().collect();
        let config = project.join("naflow.toml");
        let text = std::fs::read_to_string(&config).map_err(|e| CliError::new(format!("naflow.toml : {e}")))?;
        let text = add::set_fetch_hosts(&text, &hosts)?;
        std::fs::write(&config, text).map_err(|e| CliError::new(format!("naflow.toml : {e}")))?;
    }
    typescript::prepare(&project, &options.name, display)
}

fn cmd_web(
    options: &new::NewOptions,
    build: &BuildOptions,
    site: bool,
    host: &dyn Host,
    dir: &Path,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let options = &with_site(options, site, host, out)?;
    let project = new::create(dir, options)?;
    writeln!(out, "✅ Projet « coque web » créé dans {}", project.display()).map_err(io)?;
    if options.id.is_none() {
        writeln!(
            out,
            "⚠️  Identifiant provisoire « {} » : remplace-le dans naflow.toml avant de publier (Google Play refuse com.example).",
            new::default_id(&options.name)
        )
        .map_err(io)?;
    }
    let (_, _, apk) = cmd_build_android(build, host, &project, out).map_err(|e| {
        CliError::new(format!(
            "{e}\nLe projet est créé : corrige le problème puis relance `naflow -C {} build android`.",
            project.display()
        ))
    })?;
    writeln!(
        out,
        "\nLe site est dans l'app : {}\n\n  cd {}\n  naflow run android       # sur le téléphone branché\n\n\
         Réglages (adresse, périmètre, nom, couleur de lancement) : naflow.toml",
        apk.display(),
        project.display()
    )
    .map_err(io)
}

fn cmd_add(name: &str, reason: Option<&str>, dir: &Path, out: &mut dyn Write) -> Result<(), CliError> {
    let module = add::find_module(name)?;
    let project = project::load(dir)?;
    let path = project.dir.join("naflow.toml");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| CliError::new(format!("lecture de {} impossible : {e}", path.display())))?;
    let before: std::collections::BTreeSet<&str> = project.config.android_permissions();
    let updated = add::add_module(&text, module, reason)?;
    std::fs::write(&path, &updated)
        .map_err(|e| CliError::new(format!("écriture de {} impossible : {e}", path.display())))?;
    writeln!(out, "✅ Module « {} » activé dans naflow.toml", module.name()).map_err(io)?;

    let mut project = project::load(dir)?;
    let added: Vec<&str> = project.config.android_permissions().difference(&before).copied().collect();
    if !added.is_empty() {
        writeln!(out, "   Permissions Android ajoutées : {}", added.join(", ")).map_err(io)?;
    }
    if !module.ios_usage_keys().is_empty() {
        writeln!(out, "   iOS : la raison sera affichée avec la demande ({})", module.ios_usage_keys().join(", "))
            .map_err(io)?;
    }
    let synced = project.write_synced()?;
    if synced.changed {
        writeln!(out, "✅ Cargo.toml mis à jour").map_err(io)?;
    }
    writeln!(out, "   Utilisation : docs/guide/modules.md").map_err(io)
}

/// Projet TypeScript : prépare `.naflow/` et compile `app/` en `.naflow/bundle.js`.
fn compile_typescript(project: &project::Project, host: &dyn Host, out: &mut dyn Write) -> Result<(), CliError> {
    if typescript::page(&project.dir).is_none() {
        return Ok(());
    }
    typescript::prepare(&project.dir, &project.package, project.config.name())?;
    let command = typescript::bundle_command(&project.dir);
    writeln!(out, "▶ Compilation du TypeScript ({})", typescript::ESBUILD).map_err(io)?;
    out.flush().map_err(io)?;
    let ok = host.run(&command).map_err(|e| {
        CliError::new(format!(
            "Node.js introuvable ({e}) : installe Node 18 ou plus récent (https://nodejs.org), il compile le TypeScript"
        ))
    })?;
    if !ok {
        return Err(CliError::new(
            "la compilation du TypeScript a échoué (erreur ci-dessus, avec le fichier et la ligne)",
        ));
    }
    Ok(())
}

/// `naflow bundle` : Cargo.toml à jour, `.naflow/` préparé et le TypeScript compilé, sans
/// lancer cargo. Pour les plateformes que la CLI ne construit pas encore (iOS, B-107b).
fn cmd_bundle(host: &dyn Host, dir: &Path, out: &mut dyn Write) -> Result<(), CliError> {
    let mut project = project::load(dir)?;
    if typescript::page(&project.dir).is_none() {
        return Err(CliError::new(
            "pas d'app TypeScript ici (app/page.tsx introuvable) : `naflow bundle` compile le TypeScript d'une app",
        ));
    }
    project.write_synced()?;
    compile_typescript(&project, host, out)?;
    writeln!(out, "✅ .naflow/bundle.js à jour").map_err(io)
}

fn cmd_dev(host: &dyn Host, dir: &Path, out: &mut dyn Write) -> Result<(), CliError> {
    let mut project = project::load(dir)?;
    project.write_synced()?;
    compile_typescript(&project, host, out)?;
    let command = host::CommandSpec::new("cargo", &["run", "--release"]).in_dir(&project.dir);
    writeln!(out, "▶ {} (l'app sur le bureau ; ferme la fenêtre pour arrêter)", command.display()).map_err(io)?;
    out.flush().map_err(io)?;
    if !host.run(&command).map_err(|e| CliError::new(format!("cargo : {e}")))? {
        return Err(CliError::new("l'app n'a pas pu être lancée (voir ci-dessus)"));
    }
    Ok(())
}

fn cmd_doctor(fix: bool, host: &dyn Host, dir: &Path, out: &mut dyn Write) -> Result<(), CliError> {
    // Dans un projet, on vérifie ce que son naflow.toml demande ; sinon, les valeurs par défaut.
    let (abis, target_sdk) = match project::find_dir(dir).and_then(|_| project::load(dir).ok()) {
        Some(p) => (p.config.android().abis.clone(), p.config.android().target_sdk),
        None => (vec![AndroidAbi::Arm64], naflow_config::AndroidConfig::default().target_sdk),
    };
    let typescript = project::find_dir(dir).is_some_and(|d| typescript::page(&d).is_some());
    let diagnose = || {
        let mut checks = doctor::diagnose(host, &abis, target_sdk);
        if typescript {
            checks.extend(doctor::typescript_checks(host));
        }
        checks
    };
    let mut checks = diagnose();
    if fix {
        let fixes: Vec<_> =
            checks.iter().filter(|c| c.status != doctor::Status::Ok).filter_map(|c| c.auto_fix.clone()).collect();
        for command in &fixes {
            writeln!(out, "▶ {}", command.display()).map_err(io)?;
            if !host.run(command).map_err(|e| CliError::new(format!("{} : {e}", command.program)))? {
                writeln!(out, "  ✗ échec").map_err(io)?;
            }
        }
        if !fixes.is_empty() {
            writeln!(out).map_err(io)?;
            checks = diagnose();
        }
    }
    out.write_all(doctor::report(&checks).as_bytes()).map_err(io)?;
    if checks.iter().any(|c| c.status == doctor::Status::Missing) {
        return Err(CliError::new("installation incomplète (voir ci-dessus)"));
    }
    Ok(())
}

fn cmd_check(dir: &Path, out: &mut dyn Write) -> Result<(), CliError> {
    let project = project::load(dir)?;
    let c = &project.config;
    writeln!(out, "✅ naflow.toml valide : « {} » ({}) version {}", c.name(), c.id(), c.version()).map_err(io)?;
    if let Some(page) = typescript::page(&project.dir) {
        writeln!(out, "   Langage : TypeScript/JSX ({page}), rendu en natif").map_err(io)?;
    }
    let modules: Vec<&str> = c.modules().keys().map(|m| m.name()).collect();
    writeln!(out, "   Modules : {}", if modules.is_empty() { "aucun".to_string() } else { modules.join(", ") })
        .map_err(io)?;
    let permissions: Vec<&str> = c.android_permissions().into_iter().collect();
    writeln!(
        out,
        "   Permissions Android : {}",
        if permissions.is_empty() { "aucune".to_string() } else { permissions.join(", ") }
    )
    .map_err(io)?;
    let abis: Vec<&str> = c.android().abis.iter().map(|a| a.name()).collect();
    writeln!(out, "   Architectures Android : {}", abis.join(", ")).map_err(io)?;
    match project.icon()? {
        Some(icon) => {
            writeln!(out, "   Icône : {} ({} × {} px)", icon.path, icon.side, icon.side).map_err(io)?;
            if icon.side < icon::RECOMMENDED_SIDE {
                writeln!(
                    out,
                    "⚠️  Icône de moins de {0} × {0} px : floue sur les écrans les plus denses, et Google Play \
                     demande {0} × {0}.",
                    icon::RECOMMENDED_SIDE
                )
                .map_err(io)?;
            }
        }
        None if c.adaptive_icon().is_some() => {}
        None => {
            writeln!(out, "   Icône : celle d'Android par défaut (ajoute `icone = \"assets/icone.png\"` dans [app])")
                .map_err(io)?
        }
    }
    if let Some((avant_plan, fond)) = project.adaptive_icon()? {
        writeln!(
            out,
            "   Icône adaptative (Android 8 et plus) : {} ({} × {} px) sur fond #{:06X}",
            avant_plan.path,
            avant_plan.side,
            avant_plan.side,
            fond.to_argb() & 0xFF_FFFF
        )
        .map_err(io)?;
    }
    if c.id().starts_with("com.example.") {
        writeln!(
            out,
            "⚠️  L'identifiant {} est refusé par Google Play : choisis le tien (ex. fr.monentreprise.monapp).",
            c.id()
        )
        .map_err(io)?;
    }
    let asks_permissions = c.web_bridge_methods().is_some_and(|m| m.iter().any(|m| m == "permissions.request"));
    if asks_permissions && !modules.iter().any(|m| PERMISSION_MODULES.contains(m)) {
        writeln!(
            out,
            "⚠️  web.pont ouvre permissions.request, mais aucun module à permission n'est déclaré sous [modules] \
             ({}) : toute demande du site sera refusée (not_declared).",
            PERMISSION_MODULES.join(", ")
        )
        .map_err(io)?;
    }
    let synced = project.synced()?;
    if synced.changed {
        writeln!(out, "⚠️  Cargo.toml n'est pas à jour : lance `naflow sync` (fait aussi par `naflow build`).")
            .map_err(io)?;
    } else {
        writeln!(out, "✅ Cargo.toml à jour").map_err(io)?;
    }
    if typescript::page(&project.dir).is_some() {
        check_fetch_addresses(&project, out)?;
    }
    Ok(())
}

/// `naflow check`, app TypeScript : les adresses de `fetch` écrites en dur (B-106d2).
fn check_fetch_addresses(project: &project::Project, out: &mut dyn Write) -> Result<(), CliError> {
    let declared =
        project.config.modules().get(&naflow_config::Module::Fetch).map(|m| m.hosts.clone()).unwrap_or_default();
    let report = reseau::check_fetch(&project.dir, &declared);
    for file in &report.unreadable {
        writeln!(out, "⚠️  {file} ne se lit pas : ses fetch ne sont pas vérifiés").map_err(io)?;
    }
    if report.dynamic > 0 {
        writeln!(
            out,
            "ℹ️  fetch : {} adresse(s) construite(s) à l'exécution, vérifiée(s) par la politique à l'exécution",
            report.dynamic
        )
        .map_err(io)?;
    }
    if !report.refused.is_empty() {
        let lines: Vec<String> = report.refused.iter().map(|l| format!("  ✗ {l}")).collect();
        return Err(CliError::new(format!(
            "fetch : {} adresse(s) écrite(s) en dur refusée(s) à l'exécution :\n{}",
            report.refused.len(),
            lines.join("\n")
        )));
    }
    if report.checked > 0 {
        writeln!(out, "✅ fetch : {} adresse(s) écrite(s) en dur, hôtes déclarés", report.checked).map_err(io)?;
    }
    Ok(())
}

/// Les modules qui déclarent une permission demandée à l'exécution (`permissions.request`).
const PERMISSION_MODULES: [&str; 7] =
    ["camera", "microphone", "location", "notifications", "contacts", "calendar", "media_library"];

fn cmd_sync(check_only: bool, dir: &Path, out: &mut dyn Write) -> Result<(), CliError> {
    let mut project = project::load(dir)?;
    if check_only {
        return if project.synced()?.changed {
            Err(CliError::new("Cargo.toml n'est pas à jour avec naflow.toml : lance `naflow sync`"))
        } else {
            writeln!(out, "✅ Cargo.toml à jour").map_err(io)
        };
    }
    let synced = project.write_synced()?;
    report_sync(&synced, out)
}

fn report_sync(synced: &sync::Synced, out: &mut dyn Write) -> Result<(), CliError> {
    if let VersionSync::Updated { from, to } = &synced.version {
        writeln!(out, "✅ Version de Cargo.toml : {from} → {to}").map_err(io)?;
    }
    if synced.changed {
        writeln!(out, "✅ Cargo.toml mis à jour depuis naflow.toml").map_err(io)
    } else {
        writeln!(out, "✅ Cargo.toml déjà à jour").map_err(io)
    }
}

fn cmd_build_android(
    options: &BuildOptions,
    host: &dyn Host,
    dir: &Path,
    out: &mut dyn Write,
) -> Result<(project::Project, android::Sdk, PathBuf), CliError> {
    let mut project = project::load(dir)?;
    let synced = project.write_synced()?;
    if synced.changed {
        report_sync(&synced, out)?;
    }
    compile_typescript(&project, host, out)?;
    let sdk = android::find_sdk(host)
        .ok_or_else(|| CliError::new("SDK Android introuvable : lance `naflow doctor` pour savoir quoi installer"))?;
    if sdk.ndk.is_none() {
        return Err(CliError::new("NDK Android introuvable : lance `naflow doctor` pour savoir quoi installer"));
    }
    let signing = if options.debug { None } else { Some(android::release_signing(host)?) };
    if let Some(Signing::Dev { path, create }) = &signing {
        if let Some(create) = create {
            writeln!(out, "▶ Création d'une clé de signature de développement : {}", path.display()).map_err(io)?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| CliError::new(format!("création de {} impossible : {e}", parent.display())))?;
            }
            if !host.run(create).map_err(|e| CliError::new(format!("keytool : {e} (Java est-il installé ?)")))? {
                return Err(CliError::new("keytool a échoué : impossible de créer la clé de développement"));
            }
        }
        writeln!(
            out,
            "ℹ️  Signature avec la clé de développement. Pour Google Play, utilise ta propre clé : \
             CARGO_APK_RELEASE_KEYSTORE et CARGO_APK_RELEASE_KEYSTORE_PASSWORD."
        )
        .map_err(io)?;
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let stamp = android::build_stamp(host, &project.dir, now);
    let commit = stamp.iter().find(|(k, _)| k == "NAFLOW_GIT_COMMIT").map_or("hors git", |(_, v)| v.as_str());
    let date = stamp.iter().find(|(k, _)| k == "NAFLOW_BUILD_DATE").map_or("", |(_, v)| v.as_str());
    writeln!(out, "ℹ️  Traçabilité : commit {commit}, build du {date} (lisibles dans l'app et ses journaux)")
        .map_err(io)?;
    let command = android::build_command(&project.dir, &project.package, &sdk, options, signing.as_ref(), &stamp);
    writeln!(out, "▶ {}", command.display()).map_err(io)?;
    out.flush().map_err(io)?;
    if !host.run(&command).map_err(|e| CliError::new(format!("cargo : {e}")))? {
        return Err(CliError::new("la compilation Android a échoué (voir ci-dessus ; `naflow doctor` peut aider)"));
    }
    let apk = android::apk_path(&android::target_dir(host, &project.dir), &project.package, options.debug);
    writeln!(out, "✅ APK : {}", apk.display()).map_err(io)?;
    Ok((project, sdk, apk))
}

fn cmd_run_android(
    options: &BuildOptions,
    device: Option<&str>,
    logs: bool,
    host: &dyn Host,
    dir: &Path,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let (project, sdk, apk) = cmd_build_android(options, host, dir, out)?;
    let adb = sdk.adb();
    let listed = host
        .capture(&adb, &["devices"])
        .ok_or_else(|| CliError::new("adb introuvable : installe les platform-tools (voir `naflow doctor`)"))?;
    let devices = android::devices(&listed);
    let serial = match device {
        Some(wanted) if devices.iter().any(|d| d == wanted) => wanted.to_string(),
        Some(wanted) => {
            return Err(CliError::new(format!(
                "appareil « {wanted} » non connecté (appareils : {})",
                devices.join(", ")
            )))
        }
        None => devices.first().cloned().ok_or_else(|| {
            CliError::new(
                "aucun téléphone prêt : branche-le en USB avec le « débogage USB » activé (Options pour les \
                 développeurs), accepte l'autorisation sur l'écran, ou lance un émulateur",
            )
        })?,
    };
    if device.is_none() && devices.len() > 1 {
        writeln!(out, "ℹ️  Plusieurs appareils : j'utilise {serial} (choisis avec --appareil)").map_err(io)?;
    }
    for command in android::install_and_start(&adb, &serial, &apk, project.config.id()) {
        writeln!(out, "▶ {}", command.display()).map_err(io)?;
        if !host.run(&command).map_err(|e| CliError::new(format!("adb : {e}")))? {
            return Err(CliError::new(format!("`{}` a échoué", command.display())));
        }
    }
    writeln!(out, "✅ « {} » est lancée sur {serial}", project.config.name()).map_err(io)?;
    if logs {
        let id = project.config.id();
        let pid = (0..10).find_map(|attempt| {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
            host.capture(&adb, &["-s", &serial, "shell", "pidof", "-s", id])
                .map(|p| p.trim().to_string())
                .filter(|p| !p.is_empty())
        });
        match pid {
            Some(pid) => {
                writeln!(out, "▶ Journaux de l'app (Ctrl+C pour arrêter)").map_err(io)?;
                out.flush().map_err(io)?;
                let command = host::CommandSpec::new(&adb, &["-s", &serial, "logcat", &format!("--pid={pid}")]);
                host.run(&command).map_err(|e| CliError::new(format!("adb : {e}")))?;
            }
            None => writeln!(out, "⚠️  Processus introuvable : regarde `adb logcat` pour comprendre.").map_err(io)?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
