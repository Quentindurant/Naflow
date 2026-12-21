//! Compile les classes Java de `java/` en dex, sans Gradle : `javac` puis `d8` (build-tools
//! du SDK Android), comme `naflow-web-android` (ADR 0011). Seulement pour une cible Android ;
//! ailleurs, le dex est vide et la raison est transmise au code (voir `src/android.rs`).
//! La compilation elle-même est dans `build/dex.rs` (testée par `cargo test`, B-047). Un outil
//! absent donne un dex vide et une raison transmise au code ; un outil présent qui échoue
//! fait échouer la compilation, avec son message.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[path = "build/dex.rs"]
mod dex;

fn main() {
    println!("cargo:rerun-if-changed=java");
    println!("cargo:rerun-if-changed=build/dex.rs");
    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT", "JAVA_HOME"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let dex = out.join("classes.dex");
    let error = if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        match dex::build_dex(Path::new("java"), &out) {
            Ok(()) => String::new(),
            Err(dex::DexError::Missing(reason)) => reason,
            // Le Java ne compile pas, ou d8 plante : jamais de dex vide en silence (B-047).
            Err(dex::DexError::Failed(reason)) => panic!("classes Java de naflow-android : {reason}"),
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
