//! Bout en bout : l'exemple `examples/typescript` (TSX, structure imposée) est compilé par
//! esbuild (comme le fait `naflow`), puis exécuté par QuickJS et rendu par le vrai noyau.
//!
//! Nécessite Node (`npx`) : lancé en CI par `cargo test -p naflow-js --release --test typescript -- --ignored`.

use std::path::{Path, PathBuf};
use std::process::Command;

use naflow::headless::Headless;

/// Version d'esbuild utilisée par la CLI (`naflow`), épinglée.
const ESBUILD: &str = "esbuild@0.28.2";

fn bundle() -> &'static str {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    let example = root.join("examples/typescript");
    let out = std::env::temp_dir().join(format!("naflow-js-ts-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    let entry = out.join("entry.tsx");
    let path = |p: PathBuf| p.to_string_lossy().replace('\\', "/");
    std::fs::write(
        &entry,
        format!(
            "import {{ mount }} from \"@naflow/ui\";\nimport Layout from \"{}\";\nimport Page from \"{}\";\nmount(() => Layout({{ children: Page({{}}) }}));\n",
            path(example.join("app/layout")),
            path(example.join("app/page"))
        ),
    )
    .unwrap();
    let bundle = out.join("bundle.js");
    let status = Command::new("npx")
        .args(["--yes", ESBUILD])
        .arg(&entry)
        .args(["--bundle", "--format=iife", "--target=es2020", "--jsx=automatic", "--jsx-import-source=@naflow/ui"])
        .arg(format!("--alias:@naflow/ui={}", path(root.join("packages/naflow-ui"))))
        .arg(format!("--outfile={}", path(bundle.clone())))
        .arg("--log-level=warning")
        .status()
        .expect("npx introuvable : ce test a besoin de Node");
    assert!(status.success(), "esbuild a échoué");
    Box::leak(std::fs::read_to_string(bundle).unwrap().into_boxed_str())
}

#[test]
#[ignore = "nécessite Node (npx esbuild) ; lancé en CI avec --ignored"]
fn exemple_typescript_de_bout_en_bout() {
    let js = bundle();
    let mut h = Headless::new(move || naflow_js::app(js), 390, 844, 2.0).expect("écran simulé");

    // app/layout.tsx + app/page.tsx + components/
    assert!(h.has_text("Naflow en TypeScript"), "le layout est rendu");
    assert!(h.has_text("Compteur : 0"));
    assert!(h.has_text("Rien à faire 🎉"));

    // Compteur : signaux, texte réactif, variante de bouton.
    h.tap_text("+1");
    h.tap_text("+1");
    h.tap_text("+1");
    assert!(h.has_text("Compteur : 3"));
    h.tap_text("Remettre à zéro");
    assert!(h.has_text("Compteur : 0"));

    // Tâches : saisie, Show, For.
    h.tap_label("nouvelle-tache");
    h.type_text("Acheter du pain");
    h.tap_text("Ajouter");
    assert!(h.has_text("1. Acheter du pain"), "For affiche la tâche");
    assert!(h.has_text("1 à faire"), "Show bascule sur le fallback");
    assert!(!h.has_text("Rien à faire 🎉"));

    h.tap_label("nouvelle-tache");
    h.type_text("Appeler Léa");
    h.tap_text("Ajouter");
    assert!(h.has_text("2. Appeler Léa"));
    assert!(h.has_text("2 à faire"));

    // Capture du rendu GPU réel (même pipeline que sur téléphone), si demandée.
    if let Some(dir) = std::env::var_os("NAFLOW_CAPTURES") {
        std::fs::create_dir_all(&dir).unwrap();
        h.settle(1.0);
        h.screenshot(Path::new(&dir).join("typescript.png")).expect("capture");
    }
}
