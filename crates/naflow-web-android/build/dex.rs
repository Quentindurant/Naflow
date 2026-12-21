// Compilation des classes Java en dex, sans Gradle : `javac` puis `d8` (build-tools du SDK
// Android). Partagé par les `build.rs` de `naflow-web-android` et de `naflow-android` (copie
// identique, vérifiée par un test) et testé par `cargo test` (B-047).
//
// Deux sortes d'échec :
// - outil **absent** (pas de SDK, pas de javac) : le dex reste vide et la raison est transmise
//   au code, qui la journalise ; `cargo check` sans SDK doit marcher ;
// - outil **présent qui échoue** (erreur Java, plantage de d8) : la compilation échoue avec le
//   message de l'outil. Avant B-047, ce cas donnait aussi un dex vide, en silence.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Pourquoi le dex n'a pas été produit.
#[derive(Debug)]
pub enum DexError {
    /// Un outil manque : dex vide, raison transmise au code.
    Missing(String),
    /// Un outil présent a échoué : la compilation doit échouer.
    Failed(String),
}

/// Compile les sources `.java` de `java_dir` en `out/classes.dex`.
pub fn build_dex(java_dir: &Path, out: &Path) -> Result<(), DexError> {
    let missing = |m: &str| DexError::Missing(m.to_string());
    let sdk = android_sdk().ok_or_else(|| missing("SDK Android introuvable (ANDROID_HOME)"))?;
    let android_jar = newest(&sdk.join("platforms"), "android-", |d| d.join("android.jar"))
        .ok_or_else(|| missing("aucune plateforme du SDK Android (platforms/android-*/android.jar)"))?;
    let d8 = newest(&sdk.join("build-tools"), "", |d| d.join("d8"))
        .ok_or_else(|| missing("d8 introuvable (build-tools du SDK)"))?;
    let javac = env::var_os("JAVA_HOME")
        .map(|home| PathBuf::from(home).join("bin/javac"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("javac"));

    let sources: Vec<PathBuf> = walk(java_dir).into_iter().filter(|p| p.extension() == Some("java".as_ref())).collect();
    let classes = out.join("classes");
    let _ = fs::remove_dir_all(&classes);
    fs::create_dir_all(&classes).map_err(|e| DexError::Failed(e.to_string()))?;
    run(Command::new(&javac)
        .args(["-Xlint:-options", "-source", "8", "-target", "8", "-encoding", "UTF-8", "-bootclasspath"])
        .arg(&android_jar)
        .arg("-d")
        .arg(&classes)
        .args(&sources))?;
    let class_files: Vec<PathBuf> =
        walk(&classes).into_iter().filter(|p| p.extension() == Some("class".as_ref())).collect();
    run(Command::new(&d8)
        .args(["--release", "--min-api", "26", "--lib"])
        .arg(&android_jar)
        .arg("--output")
        .arg(out)
        .args(&class_files))?;
    // d8 peut réussir sans rien écrire : un dex absent ou vide est un échec, pas un succès.
    match fs::metadata(out.join("classes.dex")) {
        Ok(m) if m.len() > 0 => Ok(()),
        _ => Err(DexError::Failed("d8 n'a produit aucun dex".to_string())),
    }
}

/// Lance un outil : introuvable → [`DexError::Missing`] ; échec → [`DexError::Failed`] avec
/// sa sortie d'erreur (sans les lignes « Picked up … » de la JVM).
fn run(command: &mut Command) -> Result<(), DexError> {
    let program = command.get_program().to_owned();
    let output = command.output().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => DexError::Missing(format!("{program:?} introuvable")),
        _ => DexError::Failed(format!("{program:?} : {e}")),
    })?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let message: Vec<&str> = stderr.lines().chain(stdout.lines()).filter(|l| !l.starts_with("Picked up ")).collect();
    Err(DexError::Failed(format!("{program:?} a échoué :\n{}", message.join("\n"))))
}

fn android_sdk() -> Option<PathBuf> {
    let home = env::var_os("HOME").map(|h| PathBuf::from(h).join("Android/Sdk"));
    ["ANDROID_HOME", "ANDROID_SDK_ROOT"]
        .iter()
        .filter_map(|v| env::var_os(v).map(PathBuf::from))
        .chain(home)
        .chain(Some(PathBuf::from("/opt/android-sdk")))
        .find(|p| p.is_dir())
}

/// Le sous-dossier `prefix<version>` le plus récent qui contient `file`.
fn newest(dir: &Path, prefix: &str, file: impl Fn(&Path) -> PathBuf) -> Option<PathBuf> {
    let mut found: Vec<(Vec<u64>, PathBuf)> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let version = name.strip_prefix(prefix)?;
            let key = version.split(['.', '-']).map(|n| n.parse().unwrap_or(0)).collect();
            let path = file(&entry.path());
            path.is_file().then_some((key, path))
        })
        .collect();
    found.sort();
    found.pop().map(|(_, path)| path)
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                files.extend(walk(&path));
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}
