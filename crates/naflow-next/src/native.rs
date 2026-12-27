//! Portage natif (B-101) : ce qu'il faut réécrire pour qu'une page Next.js tourne en natif
//! avec `@naflow/ui` (RFC 0004, RFC 0006), fichier par fichier, avec ce qui la remplace.
//!
//! Un composant Next.js est du React rendu en HTML ; une app Naflow est rendue par le noyau
//! Rust, avec des signaux (comme SolidJS). Les routes, `next/link` et `useRouter`,
//! `useParams`, `usePathname` de `next/navigation` passent tels quels ; le reste se réécrit.

use std::fmt;
use std::path::PathBuf;

use oxc_ast::ast::{ImportDeclaration, ImportDeclarationSpecifier, ImportOrExportKind};

use crate::{display_safe, module_export_name, slash_path, ModuleInfo, Report, Verdict};

/// Ce qui ne passe pas tel quel en natif.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rewrite {
    /// Balise HTML (`<div>`) : pas de DOM en natif.
    HtmlTag(String),
    /// Hook de React (`useState`…) : `@naflow/ui` utilise des signaux.
    ReactHook(String),
    /// Module de Next.js sans équivalent natif (`next/image`, `next/head`…).
    NextModule(String),
    /// Fonction d'un module de Next.js pris en charge mais absente de `@naflow/ui`
    /// (`notFound` de `next/navigation`).
    NextApi(String, String),
    /// Feuille de style importée (`./page.module.css`).
    Stylesheet(String),
    /// Composant `async` (page ou layout) : en natif, un composant rend sa vue tout de suite
    /// et `params` est un objet, pas une promesse.
    AsyncComponent,
}

/// Une réécriture, à l'endroit où elle a été trouvée (première occurrence) et le nombre
/// d'occurrences dans le fichier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewriteAt {
    pub rewrite: Rewrite,
    pub file: PathBuf,
    pub line: u32,
    pub count: u32,
}

/// Ce que `@naflow/ui` fournit pour `next/navigation` (voir `packages/naflow-ui/next-navigation.ts`).
const NAVIGATION: [&str; 3] = ["useRouter", "useParams", "usePathname"];

impl Rewrite {
    /// Code stable, pour le rapport JSON.
    pub fn code(&self) -> &'static str {
        match self {
            Rewrite::HtmlTag(_) => "html_tag",
            Rewrite::ReactHook(_) => "react_hook",
            Rewrite::NextModule(_) => "next_module",
            Rewrite::NextApi(..) => "next_api",
            Rewrite::Stylesheet(_) => "stylesheet",
            Rewrite::AsyncComponent => "async_component",
        }
    }

    /// Précision : la balise, le hook, le module, la fonction ou le fichier.
    pub fn detail(&self) -> Option<String> {
        match self {
            Rewrite::HtmlTag(t) | Rewrite::ReactHook(t) | Rewrite::NextModule(t) | Rewrite::Stylesheet(t) => {
                Some(t.clone())
            }
            Rewrite::NextApi(module, name) => Some(format!("{module}#{name}")),
            Rewrite::AsyncComponent => None,
        }
    }

    /// Par quoi le remplacer dans une app Naflow.
    pub fn suggestion(&self) -> &'static str {
        match self {
            Rewrite::HtmlTag(tag) => match tag.as_str() {
                "p" | "span" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "label" | "strong" | "em" | "b" | "i"
                | "small" | "code" | "pre" | "blockquote" => "Text",
                "a" => "Link de next/link",
                "button" => "Button",
                "input" | "textarea" => "TextInput",
                "img" | "picture" | "svg" => "une image (à venir, B-091)",
                "html" | "body" | "head" => "rien : le layout racine est un Col",
                "hr" => "Divider",
                _ => "Col ou Row",
            },
            Rewrite::ReactHook(hook) => match hook.as_str() {
                "useState" | "useReducer" => "signal",
                "useEffect" | "useLayoutEffect" => "effect (et onCleanup)",
                "useMemo" => "memo",
                "useCallback" => "une fonction simple (le composant s'exécute une fois)",
                "useRef" => "une variable (le composant s'exécute une fois)",
                _ => "pas d'équivalent direct",
            },
            Rewrite::NextModule(module) => match module.as_str() {
                "next/image" | "next/legacy/image" => "une image (à venir, B-091)",
                "next/head" => "le nom de l'app dans naflow.toml",
                m if m.starts_with("next/font") => "les polices de naflow.toml (à venir, B-091)",
                "next/router" => "useRouter de next/navigation",
                "next/script" => "rien : pas de navigateur",
                _ => "pas d'équivalent sans serveur",
            },
            Rewrite::NextApi(_, name) => match name.as_str() {
                "notFound" => "afficher « introuvable » dans l'écran (pas encore de notFound())",
                "redirect" | "permanentRedirect" => "router.replace",
                "useSearchParams" => "pas encore d'équivalent",
                _ => "pas d'équivalent",
            },
            Rewrite::Stylesheet(_) => "les styles de @naflow/ui (bg, padding, color…)",
            Rewrite::AsyncComponent => "un composant synchrone (params est un objet)",
        }
    }
}

impl fmt::Display for Rewrite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rewrite::HtmlTag(t) => write!(f, "balise HTML `<{t}>`"),
            Rewrite::ReactHook(h) => write!(f, "`{h}` de React"),
            Rewrite::NextModule(m) => write!(f, "module `{m}`"),
            Rewrite::NextApi(m, n) => write!(f, "`{n}` de `{m}`"),
            Rewrite::Stylesheet(s) => write!(f, "feuille de style `{s}`"),
            Rewrite::AsyncComponent => write!(f, "composant `async`"),
        }
    }
}

impl fmt::Display for RewriteAt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = if self.count > 1 { format!(" ×{}", self.count) } else { String::new() };
        let file = self.file.display().to_string();
        write!(
            f,
            "{}{count} — {}:{} → {}",
            display_safe(&self.rewrite.to_string()),
            display_safe(&file),
            self.line,
            self.suggestion()
        )
    }
}

impl RewriteAt {
    pub fn suggestion(&self) -> &'static str {
        self.rewrite.suggestion()
    }
}

/// Ce qu'un import apporte au portage natif (les imports de type sont effacés à la
/// compilation : ils ne comptent pas).
pub(crate) fn read_import(info: &mut ModuleInfo, it: &ImportDeclaration, source: &str, line: u32) {
    if it.import_kind == ImportOrExportKind::Type {
        return;
    }
    if [".css", ".scss", ".sass", ".less"].iter().any(|ext| source.ends_with(ext)) {
        info.native.push((Rewrite::Stylesheet(source.to_string()), line));
        return;
    }
    let names = || {
        it.specifiers.iter().flatten().filter_map(|s| match s {
            ImportDeclarationSpecifier::ImportSpecifier(s) if s.import_kind != ImportOrExportKind::Type => {
                Some(module_export_name(&s.imported).to_string())
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => Some("default".to_string()),
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => Some("*".to_string()),
            _ => None,
        })
    };
    match source {
        "react" => {
            for name in names().filter(|n| n.starts_with("use")) {
                info.native.push((Rewrite::ReactHook(name), line));
            }
        }
        "next/link" => {
            for name in names().filter(|n| n != "default") {
                info.native.push((Rewrite::NextApi(source.to_string(), name), line));
            }
        }
        "next/navigation" => {
            for name in names().filter(|n| !NAVIGATION.contains(&n.as_str())) {
                info.native.push((Rewrite::NextApi(source.to_string(), name), line));
            }
        }
        s if s == "next" || s.starts_with("next/") => {
            // Un import dont tous les noms sont des types (`import { type Metadata }`) ne
            // reste pas après compilation.
            let only_types = !it.specifiers.as_ref().is_none_or(|s| s.is_empty()) && names().next().is_none();
            if !only_types {
                info.native.push((Rewrite::NextModule(s.to_string()), line));
            }
        }
        _ => {}
    }
}

impl Report {
    /// Le portage natif des routes embarquées, fichier par fichier (`naflow analyser
    /// --natif`) : ce qu'il faut réécrire, où, et par quoi. Les routes connectées et les
    /// routes API restent sur le site et le serveur.
    pub fn native_text(&self) -> String {
        let embedded: Vec<&crate::Route> = self.routes.iter().filter(|r| r.verdict == Verdict::Embarquee).collect();
        // Un fichier se réécrit une fois, même s'il sert à plusieurs routes (layout).
        let mut files: std::collections::BTreeMap<String, Vec<&RewriteAt>> = std::collections::BTreeMap::new();
        for r in embedded.iter().flat_map(|route| &route.native) {
            let list = files.entry(slash_path(&r.file)).or_default();
            if !list.iter().any(|x| x.rewrite == r.rewrite) {
                list.push(r);
            }
        }
        let paths =
            |routes: &[&crate::Route]| routes.iter().map(|r| display_safe(&r.path)).collect::<Vec<_>>().join(", ");
        let mut out = format!(
            "📱 Portage natif (@naflow/ui) : {} route(s) embarquée(s) ({}), {} fichier(s) à réécrire\n",
            embedded.len(),
            paths(&embedded),
            files.len()
        );
        for (file, list) in &files {
            out.push_str(&format!("\n{}\n", display_safe(file)));
            for r in list {
                let count = if r.count > 1 { format!(" ×{}", r.count) } else { String::new() };
                let rewrite = display_safe(&r.rewrite.to_string());
                out.push_str(&format!("  ↳ {rewrite}{count} — ligne {} → {}\n", r.line, r.suggestion()));
            }
        }
        let connected: Vec<&crate::Route> = self.routes.iter().filter(|r| r.verdict == Verdict::Connectee).collect();
        let api: Vec<&crate::Route> = self.routes.iter().filter(|r| r.verdict == Verdict::Serveur).collect();
        if !connected.is_empty() {
            out.push_str(&format!("\nRestent sur le site (connectées au serveur) : {}\n", paths(&connected)));
        }
        if !api.is_empty() {
            out.push_str(&format!("Routes API (sur le serveur) : {}\n", paths(&api)));
        }
        let total = |code: &str| -> u32 {
            files.values().flatten().filter(|r| r.rewrite.code() == code).map(|r| r.count).sum()
        };
        out.push_str(&format!(
            "\nÀ réécrire : {} balise(s) HTML, {} hook(s) React, {} module(s) Next.js, {} fonction(s) de \
             next/navigation ou next/link, {} feuille(s) de style, {} composant(s) async.\n\
             Sans changement : les routes de app/, `next/link` et useRouter, useParams, usePathname de \
             `next/navigation` (docs/guide/typescript.md).\n",
            total("html_tag"),
            total("react_hook"),
            total("next_module"),
            total("next_api"),
            total("stylesheet"),
            total("async_component"),
        ));
        out
    }
}
