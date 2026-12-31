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
//! │   ├── page.tsx         écran d'accueil : `export default function Page()`
//! │   ├── not-found.tsx    adresse inconnue (facultatif)
//! │   └── produits/[id]/page.tsx   un écran par dossier, comme Next.js (RFC 0006)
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
const UI_FILES: [(&str, &str); 6] = [
    ("index.ts", include_str!("../../../packages/naflow-ui/index.ts")),
    ("jsx-runtime.ts", include_str!("../../../packages/naflow-ui/jsx-runtime.ts")),
    ("package.json", include_str!("../../../packages/naflow-ui/package.json")),
    // `next/link` et `next/navigation` y pointent : le code Next.js se compile tel quel.
    ("next-link.ts", include_str!("../../../packages/naflow-ui/next-link.ts")),
    ("next-navigation.ts", include_str!("../../../packages/naflow-ui/next-navigation.ts")),
    // `@naflow/bridge` y pointe (B-101c6) : l'API du pont du site, servie par @naflow/ui.
    ("bridge.ts", include_str!("../../../packages/naflow-ui/bridge.ts")),
];

/// Extensions d'un fichier de route, dans l'ordre de préférence.
const EXTENSIONS: [&str; 4] = ["tsx", "ts", "jsx", "js"];

/// Les routes de `app/`, comme l'App Router de Next.js : chaque dossier qui contient un
/// `page.tsx` est un écran, un `layout.tsx` enveloppe son dossier et ses sous-dossiers.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct AppRoutes {
    /// (adresse, fichier relatif au projet) : `("/produits/[id]", "app/produits/[id]/page.tsx")`.
    pub pages: Vec<(String, String)>,
    pub layouts: Vec<(String, String)>,
    /// `app/not-found.tsx`.
    pub not_found: Option<String>,
}

/// Le fichier `nom.{tsx,ts,jsx,js}` de ce dossier, s'il existe.
fn route_file(dir: &Path, name: &str) -> Option<String> {
    EXTENSIONS.iter().map(|ext| format!("{name}.{ext}")).find(|f| dir.join(f).is_file())
}

/// Lit les routes de `app/`. Comme Next.js, les dossiers `_privés` et les emplacements
/// parallèles `@nom` ne sont pas des routes ; les groupes `(nom)` sont gardés dans le motif
/// (le routeur les ignore dans l'adresse). Ordre stable (tri par chemin).
pub fn routes(project_dir: &Path) -> AppRoutes {
    fn walk(project: &Path, rel: &str, segments: &[String], out: &mut AppRoutes) {
        let dir = project.join(rel);
        let route = format!("/{}", segments.join("/"));
        if let Some(f) = route_file(&dir, "page") {
            out.pages.push((route.clone(), format!("{rel}/{f}")));
        }
        if let Some(f) = route_file(&dir, "layout") {
            out.layouts.push((route, format!("{rel}/{f}")));
        }
        let mut children: Vec<String> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| !n.starts_with('_') && !n.starts_with('@') && !n.starts_with('.') && n != "node_modules")
            .collect();
        children.sort();
        for name in children {
            let mut next = segments.to_vec();
            next.push(name.clone());
            walk(project, &format!("{rel}/{name}"), &next, out);
        }
    }
    let mut out = AppRoutes::default();
    if project_dir.join("app").is_dir() {
        walk(project_dir, "app", &[], &mut out);
        out.not_found = route_file(&project_dir.join("app"), "not-found").map(|f| format!("app/{f}"));
    }
    out
}

const PAGE_FILES: [&str; 4] = ["app/page.tsx", "app/page.ts", "app/page.jsx", "app/page.js"];

/// Le fichier de l'écran d'accueil, si le projet est une app TypeScript/JavaScript.
pub fn page(project_dir: &Path) -> Option<&'static str> {
    PAGE_FILES.into_iter().find(|f| project_dir.join(f).is_file())
}

/// `app/page.tsx` → `../app/page` (import depuis `.naflow/`).
fn import_path(file: &str) -> String {
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    format!("../{stem}")
}

/// Le point d'entrée généré : un `Router` avec les écrans et les layouts de `app/`.
pub fn entry(routes: &AppRoutes) -> String {
    let mut s = String::from("// Généré par naflow (ne pas modifier) : démarre l'app décrite dans app/.\n");
    s.push_str("import { Router, mount } from \"@naflow/ui\";\n");
    let import = |s: &mut String, name: &str, file: &str| {
        s.push_str(&format!("import {name} from {};\n", js_string(&import_path(file))));
    };
    for (i, (_, file)) in routes.pages.iter().enumerate() {
        import(&mut s, &format!("Page{i}"), file);
    }
    for (i, (_, file)) in routes.layouts.iter().enumerate() {
        import(&mut s, &format!("Layout{i}"), file);
    }
    if let Some(file) = &routes.not_found {
        import(&mut s, "NotFound", file);
    }
    let list = |items: &[(String, String)], prefix: &str, key: &str| -> String {
        items
            .iter()
            .enumerate()
            .map(|(i, (path, _))| format!("      {{ path: {}, {key}: {prefix}{i} }},\n", js_string(path)))
            .collect()
    };
    s.push_str("mount(() =>\n  Router({\n");
    s.push_str(&format!("    pages: [\n{}    ],\n", list(&routes.pages, "Page", "page")));
    s.push_str(&format!("    layouts: [\n{}    ],\n", list(&routes.layouts, "Layout", "layout")));
    if routes.not_found.is_some() {
        s.push_str("    notFound: NotFound,\n");
    }
    s.push_str("  }),\n);\n");
    s
}

/// Chaîne JavaScript entre guillemets (un nom de dossier peut contenir `"` ou `\\`).
fn js_string(text: &str) -> String {
    serde_json::to_string(text).expect("chaîne JSON")
}

/// `src/lib.rs` du moteur natif : exécute le bundle avec le noyau Rust. `fetch` : les
/// réglages du module `fetch` de `naflow.toml` (RFC 0007), installés au démarrage ; le mode
/// développement est celui du build (`cfg!(debug_assertions)` : `naflow run`, débogage).
pub fn native_lib(display_name: &str, fetch: Option<&naflow_config::ModuleConfig>) -> String {
    let policy = match fetch {
        None => String::new(),
        Some(m) => {
            let hosts: Vec<String> = m.hosts.iter().map(|h| format!("{h:?}.to_string()")).collect();
            let max = m.max_response.map(|n| format!(".with_max_response({n})")).unwrap_or_default();
            format!(
                "    // [modules] fetch de naflow.toml : seuls ces hôtes sont joints (RFC 0007).\n    \
                 naflow::modules::fetch::configure(\n        \
                 naflow::modules::fetch::Policy::new(&[{}], cfg!(debug_assertions)){max},\n    );\n",
                hosts.join(", ")
            )
        }
    };
    format!(
        "// Généré par naflow (ne pas modifier) : le moteur natif de l'app TypeScript de app/.\n\
         fn app() -> naflow::core::view::AnyView {{\n{policy}    naflow_js::app(include_str!(\"bundle.js\"))\n}}\n\n\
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
    let _ = page; // l'écran d'accueil est obligatoire ; les routes viennent de tout `app/`.
    write(dir.join("entry.tsx"), &entry(&routes(project_dir)))?;
    // Les hôtes de `fetch` : lus dans naflow.toml (déjà validé par `naflow check` et le build).
    let config = std::fs::read_to_string(project_dir.join("naflow.toml"))
        .ok()
        .map(|text| naflow_config::AppConfig::from_toml(&text))
        .transpose()
        .map_err(|e| CliError::new(format!("naflow.toml : {e}")))?;
    let fetch = config.as_ref().and_then(|c| c.modules().get(&naflow_config::Module::Fetch));
    write(dir.join("lib.rs"), &native_lib(display_name, fetch))?;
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
            "--alias:next/link=./.naflow/ui/next-link.ts",
            "--alias:next/navigation=./.naflow/ui/next-navigation.ts",
            "--alias:@naflow/bridge=./.naflow/ui/bridge.ts",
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
    fn routes_lues_dans_app_comme_next() {
        let dir = std::env::temp_dir().join(format!("naflow-ts-routes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for f in [
            "app/page.tsx",
            "app/layout.tsx",
            "app/not-found.tsx",
            "app/produits/page.ts",
            "app/produits/[id]/page.tsx",
            "app/produits/[id]/layout.jsx",
            "app/(boutique)/panier/page.tsx",
            "app/docs/[...slug]/page.js",
            "app/_composants/page.tsx",
            "app/@modal/page.tsx",
            "app/vide/rien.ts",
        ] {
            std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
            std::fs::write(dir.join(f), "export default () => null;").unwrap();
        }
        let r = routes(&dir);
        let pages: Vec<(&str, &str)> = r.pages.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        assert_eq!(
            pages,
            [
                ("/", "app/page.tsx"),
                ("/(boutique)/panier", "app/(boutique)/panier/page.tsx"),
                ("/docs/[...slug]", "app/docs/[...slug]/page.js"),
                ("/produits", "app/produits/page.ts"),
                ("/produits/[id]", "app/produits/[id]/page.tsx"),
            ],
            "dossiers _privés et @parallèles ignorés"
        );
        let layouts: Vec<&str> = r.layouts.iter().map(|(a, _)| a.as_str()).collect();
        assert_eq!(layouts, ["/", "/produits/[id]"]);
        assert_eq!(r.not_found.as_deref(), Some("app/not-found.tsx"));

        let e = entry(&r);
        assert!(e.contains("import { Router, mount } from \"@naflow/ui\";"), "{e}");
        assert!(e.contains("import Page4 from \"../app/produits/[id]/page\";"), "{e}");
        assert!(e.contains("import Layout1 from \"../app/produits/[id]/layout\";"), "{e}");
        assert!(e.contains("      { path: \"/produits/[id]\", page: Page4 },\n"), "{e}");
        assert!(e.contains("      { path: \"/\", layout: Layout0 },\n"), "{e}");
        assert!(e.contains("    notFound: NotFound,\n"), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();

        // Une seule page, sans layout : un routeur à un écran.
        let seule = AppRoutes { pages: vec![("/".into(), "app/page.js".into())], ..Default::default() };
        let e = entry(&seule);
        assert!(e.contains("import Page0 from \"../app/page\";") && e.contains("    layouts: [\n    ],\n"), "{e}");
        assert!(!e.contains("notFound"));
    }

    #[test]
    fn moteur_natif_genere() {
        let lib = native_lib("Mon \"App\"", None);
        assert!(lib.contains("naflow_js::app(include_str!(\"bundle.js\"))"));
        assert!(lib.contains(r#"naflow::main!(app, "Mon \"App\"");"#));
        assert!(native_main("mon_app").contains("mon_app::start();"));
    }

    /// RFC 0007 : la politique de `fetch` de `naflow.toml` est installée au démarrage.
    #[test]
    fn moteur_natif_installe_la_politique_de_fetch() {
        let config = naflow_config::AppConfig::from_toml(
            "[app]\nnom = \"A\"\nidentifiant = \"fr.a.app\"\nversion = \"1.0.0\"\n\
             [modules]\nfetch = { hotes = [\"api.boulangerie.fr\", \"*.cdn.boulangerie.fr\"], taille_max = \"1 Mio\" }\n",
        )
        .unwrap();
        let lib = native_lib("A", config.modules().get(&naflow_config::Module::Fetch));
        assert!(
            lib.contains(
                "naflow::modules::fetch::Policy::new(&[\"api.boulangerie.fr\".to_string(), \"*.cdn.boulangerie.fr\".to_string()], cfg!(debug_assertions)).with_max_response(1048576),"
            ),
            "{lib}"
        );
        assert!(!native_lib("A", None).contains("fetch"), "sans le module, rien n'est installé : fetch refuse tout");
        // prepare lit naflow.toml du projet.
        let dir = std::env::temp_dir().join(format!("naflow-ts-fetch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        std::fs::write(dir.join("app/page.tsx"), "export default function P() { return null; }\n").unwrap();
        std::fs::write(
            dir.join("naflow.toml"),
            "[app]\nnom = \"A\"\nidentifiant = \"fr.a.app\"\nversion = \"1.0.0\"\n[modules]\nfetch = { hotes = [\"api.a.fr\"] }\n",
        )
        .unwrap();
        prepare(&dir, "a", "A").unwrap();
        let lib = std::fs::read_to_string(dir.join(".naflow/lib.rs")).unwrap();
        assert!(lib.contains("Policy::new(&[\"api.a.fr\".to_string()], cfg!(debug_assertions)),"), "{lib}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn commande_esbuild_epinglee() {
        let c = bundle_command(Path::new("/p"));
        assert_eq!(c.program, "npx");
        assert!(c.args.contains(&"esbuild@0.28.2".to_string()));
        assert!(c.args.contains(&"--alias:@naflow/ui=./.naflow/ui".to_string()));
        assert!(c.args.contains(&"--alias:next/link=./.naflow/ui/next-link.ts".to_string()));
        assert!(c.args.contains(&"--alias:next/navigation=./.naflow/ui/next-navigation.ts".to_string()));
        assert!(c.args.contains(&"--alias:@naflow/bridge=./.naflow/ui/bridge.ts".to_string()));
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
        for f in [
            "ui/index.ts",
            "ui/jsx-runtime.ts",
            "ui/next-link.ts",
            "ui/next-navigation.ts",
            "entry.tsx",
            "lib.rs",
            "main.rs",
        ] {
            assert!(dir.join(".naflow").join(f).is_file(), "{f}");
        }
        assert_eq!(page(&dir), Some("app/page.tsx"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
