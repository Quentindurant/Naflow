//! Compile les classes Java de `java/` en dex, sans Gradle : `javac` puis `d8` (build-tools
//! du SDK Android), comme `naflow-web-android` (ADR 0011). Seulement pour une cible Android ;
//! ailleurs, et si les outils manquent, le dex est vide et la raison est transmise au code
//! (voir `src/android.rs`), qui la renvoie en erreur au lieu de planter.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=java");
    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT", "JAVA_HOME"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let dex = out.join("classes.dex");
    let error = if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        match build_dex(&out) {
            Ok(()) => String::new(),
            Err(reason) => reason,
        }
    } else {
        "les classes Java de naflow-android n'existent que sur Android".to_string()
    };
    if !error.is_empty() {
        fs::write(&dex, []).expect("écriture du dex vide");
    }
    fs::write(out.join("dex-erreur.txt"), &error).expect("écriture de la raison");
    println!("cargo:rustc-env=NAFLOW_ANDROID_DEX={}", dex.display());
    println!("cargo:rustc-env=NAFLOW_ANDROID_DEX_ERREUR={}", out.join("dex-erreur.txt").display());
}

fn build_dex(out: &Path) -> Result<(), String> {
    let sdk = android_sdk().ok_or("SDK Android introuvable (ANDROID_HOME)")?;
    let android_jar = newest(&sdk.join("platforms"), "android-", |d| d.join("android.jar"))
        .ok_or("aucune plateforme du SDK Android (platforms/android-*/android.jar)")?;
    let d8 = newest(&sdk.join("build-tools"), "", |d| d.join("d8")).ok_or("d8 introuvable (build-tools du SDK)")?;
    let javac = env::var_os("JAVA_HOME")
        .map(|home| PathBuf::from(home).join("bin/javac"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("javac"));

    let sources: Vec<PathBuf> =
        walk(Path::new("java")).into_iter().filter(|p| p.extension() == Some("java".as_ref())).collect();
    let classes = out.join("classes");
    let _ = fs::remove_dir_all(&classes);
    fs::create_dir_all(&classes).map_err(|e| e.to_string())?;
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
        .args(&class_files))
}

fn run(command: &mut Command) -> Result<(), String> {
    let output = command.output().map_err(|e| format!("{:?} : {e}", command.get_program()))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!("{:?} a échoué : {}", command.get_program(), String::from_utf8_lossy(&output.stderr)))
    }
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
