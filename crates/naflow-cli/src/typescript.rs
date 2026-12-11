//! Apps en TypeScript/JSX : structure imposée, préparation de `.naflow/` et compilation du
//! code (esbuild) avant chaque lancement ou build ([ADR 0012](../../../docs/adr/0012-typescript-quickjs-reactivite-cote-js.md)).
//!
//! Structure d'un projet (calquée sur l'App Router de Next.js) :
//!
//! ```text
//! mon-app/
//! ├── naflow.toml          configuration (nom, identifiant, version, modules…)
//! ├── app/
//! │   ├── layout.tsx       cadre commun à tous les écrans (facultatif)
//! │   └── page.tsx         écran d'accueil : `export default function Page()`
//! ├── components/          composants réutilisables
//! ├── lib/                 logique, appels d'API (TypeScript pur)
//! ├── assets/              icône, images
//! ├── package.json · tsconfig.json
//! ├── Cargo.toml           généré : le moteur natif (ne pas modifier)
//! └── .naflow/             généré : @naflow/ui, point d'entrée, bundle (ne pas modifier)
//! ```

use std::path::{Path, PathBuf};

use crate::host::CommandSpec;
use crate::CliError;

/// esbuild, épinglé : compile et rassemble le TypeScript en un seul fichier.
pub const ESBUILD: &str = "esbuild@0.28.2";

/// Le paquet `@naflow/ui` embarqué dans la CLI (écrit dans `.naflow/ui/` de chaque projet,
/// donc toujours accordé à cette version de Naflow, sans publication npm).
const UI_FILES: [(&str, &str); 3] = [
    ("index.ts", include_str!("../../../packages/naflow-ui/index.ts")),
    ("jsx-runtime.ts", include_str!("../../../packages/naflow-ui/jsx-runtime.ts")),
    ("package.json", include_str!("../../../packages/naflow-ui/package.json")),
];

const PAGE_FILES: [&str; 4] = ["app/page.tsx", "app/page.ts", "app/page.jsx", "app/page.js"];
const LAYOUT_FILES: [&str; 4] = ["app/layout.tsx", "app/layout.ts", "app/layout.jsx", "app/layout.js"];

/// Le fichier de l'écran d'accueil, si le projet est une app TypeScript/JavaScript.
pub fn page(project_dir: &Path) -> Option<&'static str> {
    PAGE_FILES.into_iter().find(|f| project_dir.join(f).is_file())
}

fn layout(project_dir: &Path) -> Option<&'static str> {
    LAYOUT_FILES.into_iter().find(|f| project_dir.join(f).is_file())
}

/// `app/page.tsx` → `../app/page` (import depuis `.naflow/`).
fn import_path(file: &str) -> String {
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    format!("../{stem}")
}

/// Le point d'entrée généré : `mount(Layout(Page))`.
pub fn entry(page: &str, layout: Option<&str>) -> String {
    let mut s = String::from("// Généré par naflow (ne pas modifier) : démarre l'app décrite dans app/.\n");
    s.push_str("import { mount } from \"@naflow/ui\";\n");
    s.push_str(&format!("import Page from \"{}\";\n", import_path(page)));
    match layout {
        Some(l) => {
            s.push_str(&format!("import Layout from \"{}\";\n", import_path(l)));
            s.push_str("mount(() => Layout({ children: Page({}) }));\n");
        }
        None => s.push_str("mount(() => Page({}));\n"),
    }
    s
}

/// `src/lib.rs` du moteur natif : exécute le bundle avec le noyau Rust.
pub fn native_lib(display_name: &str) -> String {
    format!(
        "// Généré par naflow (ne pas modifier) : le moteur natif de l'app TypeScript de app/.\n\
         fn app() -> naflow::core::view::AnyView {{\n    naflow_js::app(include_str!(\"bundle.js\"))\n}}\n\n\
         naflow::main!(app, {display_name:?});\n"
    )
}

/// `src/main.rs` : l'app sur le bureau.
pub fn native_main(lib_name: &str) -> String {
    format!(
        "// Généré par naflow (ne pas modifier) : l'app sur le bureau.\nfn main() {{\n    {lib_name}::start();\n}}\n"
    )
}

fn write(path: PathBuf, content: &str) -> Result<(), CliError> {
    if std::fs::read_to_string(&path).is_ok_and(|old| old == content) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| CliError::new(format!("création de {} impossible : {e}", parent.display())))?;
    }
    std::fs::write(&path, content)
        .map_err(|e| CliError::new(format!("écriture de {} impossible : {e}", path.display())))
}

/// Écrit `.naflow/` (paquet `@naflow/ui`, point d'entrée, moteur natif) ; ne réécrit que ce
/// qui a changé (pas de recompilation inutile).
pub fn prepare(project_dir: &Path, package: &str, display_name: &str) -> Result<(), CliError> {
    let page = page(project_dir).ok_or_else(|| {
        CliError::new("app/page.tsx introuvable : c'est l'écran d'accueil de l'app (voir docs/guide/typescript.md)")
    })?;
    let dir = project_dir.join(".naflow");
    for (name, content) in UI_FILES {
        write(dir.join("ui").join(name), content)?;
    }
    write(dir.join("entry.tsx"), &entry(page, layout(project_dir)))?;
    write(dir.join("lib.rs"), &native_lib(display_name))?;
    write(dir.join("main.rs"), &native_main(&package.replace('-', "_")))?;
    Ok(())
}

/// La commande qui compile `app/` en `.naflow/bundle.js` (Node requis).
pub fn bundle_command(project_dir: &Path) -> CommandSpec {
    CommandSpec::new(
        "npx",
        &[
            "--yes",
            ESBUILD,
            ".naflow/entry.tsx",
            "--bundle",
            "--format=iife",
            "--target=es2020",
            "--jsx=automatic",
            "--jsx-import-source=@naflow/ui",
            "--alias:@naflow/ui=./.naflow/ui",
            "--outfile=.naflow/bundle.js",
            "--log-level=warning",
        ],
    )
    .in_dir(project_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_d_entree() {
        let e = entry("app/page.tsx", Some("app/layout.tsx"));
        assert!(e.contains("import Page from \"../app/page\";"));
        assert!(e.contains("import Layout from \"../app/layout\";"));
        assert!(e.contains("mount(() => Layout({ children: Page({}) }));"));
        assert!(entry("app/page.js", None).contains("mount(() => Page({}));"));
    }

    #[test]
    fn moteur_natif_genere() {
        let lib = native_lib("Mon \"App\"");
        assert!(lib.contains("naflow_js::app(include_str!(\"bundle.js\"))"));
        assert!(lib.contains(r#"naflow::main!(app, "Mon \"App\"");"#));
        assert!(native_main("mon_app").contains("mon_app::start();"));
    }

    #[test]
    fn commande_esbuild_epinglee() {
        let c = bundle_command(Path::new("/p"));
        assert_eq!(c.program, "npx");
        assert!(c.args.contains(&"esbuild@0.28.2".to_string()));
        assert!(c.args.contains(&"--alias:@naflow/ui=./.naflow/ui".to_string()));
        assert_eq!(c.cwd.as_deref(), Some(Path::new("/p")));
    }

    #[test]
    fn ui_embarque_complet() {
        let index = UI_FILES[0].1;
        for api in ["export function signal", "export function mount", "export const Col", "export function For"] {
            assert!(index.contains(api), "{api}");
        }
        assert!(UI_FILES[1].1.contains("export function jsx"));
    }

    #[test]
    fn preparation_sur_le_disque() {
        let dir = std::env::temp_dir().join(format!("naflow-ts-prep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(prepare(&dir, "a", "A").unwrap_err().to_string().contains("app/page.tsx"));
        std::fs::create_dir_all(dir.join("app")).unwrap();
        std::fs::write(dir.join("app/page.tsx"), "export default () => null;").unwrap();
        prepare(&dir, "mon-app", "Mon App").unwrap();
        for f in ["ui/index.ts", "ui/jsx-runtime.ts", "entry.tsx", "lib.rs", "main.rs"] {
            assert!(dir.join(".naflow").join(f).is_file(), "{f}");
        }
        assert_eq!(page(&dir), Some("app/page.tsx"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
