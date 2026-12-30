//! Analyseur de compatibilité d'un projet Next.js (App Router), RFC 0003.
//!
//! Pour chaque route du dossier `app/`, il dit si la page peut être **embarquée** dans l'app
//! (générée au build, servie sans serveur), si elle doit rester **connectée** (rendue par le
//! serveur Next.js), ou si c'est une **route API** qui reste sur le serveur. Chaque verdict
//! « connectée » vient avec ses raisons, et chaque raison avec le fichier et la ligne.
//!
//! Le code est lu par un vrai parseur JavaScript/TypeScript (`oxc`) : un `cookies()` dans un
//! commentaire ou une chaîne ne compte pas. Les imports locaux sont suivis (chemins relatifs
//! et alias `@/`), pour trouver une action serveur ou un `cookies()` dans un composant.
//!
//! Le Pages Router (`pages/`), les alias de `tsconfig.json`, les paquets du monorepo et les
//! images de `next/image` (optimiseur du serveur) sont pris en compte.
//!
//! Limites connues (documentées dans `docs/guide/next.md`) : `searchParams` n'est repéré que
//! dans la déstructuration des paramètres ou `props.searchParams`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, Declaration, Expression, FunctionBody, ImportDeclaration,
    ImportDeclarationSpecifier, JSXAttributeItem, JSXAttributeName, JSXAttributeValue, JSXElementName, JSXExpression,
    JSXOpeningElement, ModuleExportName, ObjectPropertyKind, Program, PropertyKey, Statement, StaticMemberExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_parser::Parser;
use oxc_span::{SourceType, Span};
use resolve::Resolver;

mod convert;
mod env;
pub use convert::{
    convert_page, convert_route, env_module, fetch_calls, Conversion, FetchCall, FetchTarget, RouteConversion,
    ENV_BINDING, ENV_MODULE, SITE_DIR,
};
pub use env::{parse_env, read_public_env, PublicEnv, PublicVar, ENV_FILES};
mod native;
pub use native::{Rewrite, RewriteAt};

mod resolve;

/// Ce que l'app peut faire d'une route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Générée au build : ses fichiers sont mis dans l'app, sans serveur.
    Embarquee,
    /// Rendue par le serveur Next.js à chaque requête (ou régénérée) : l'app la charge en ligne.
    Connectee,
    /// Route API (`route.ts`) : du code serveur, qui reste sur le serveur.
    Serveur,
}

/// Pourquoi une route n'est pas embarquée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// `cookies()`, `headers()`, `draftMode()` (`next/headers`), `connection()` (`next/server`)
    /// ou `unstable_noStore()` (`next/cache`) : lit la requête ou refuse le pré-rendu.
    RequestApi(&'static str),
    /// La page lit `searchParams` (paramètres de l'adresse, connus seulement à la requête).
    SearchParams,
    /// Une action serveur (`"use server"`) : elle s'exécute sur le serveur Next.js.
    ServerAction,
    /// `export const dynamic = "force-dynamic"`.
    ForceDynamic,
    /// `export const revalidate = …` : régénération périodique (ISR), faite par le serveur.
    Revalidate(String),
    /// Segment dynamique (`[id]`, `[...slug]`) sans `generateStaticParams` : les valeurs ne
    /// sont pas connues au build.
    DynamicSegment(String),
    /// Route API (`route.ts`, `pages/api/…`).
    ApiRoute,
    /// Pages Router : `getServerSideProps`, rendu à chaque requête.
    GetServerSideProps,
    /// Pages Router : `getInitialProps` (dans la page ou dans `_app`), rendu par le serveur.
    GetInitialProps,
    /// Fichier que le parseur n'a pas pu lire : la route est classée connectée par prudence.
    Unreadable(String),
    /// Import vers un fichier hors du projet (ou du monorepo) : non lu, la route est classée
    /// connectée par prudence.
    OutsideProject(String),
    /// `<Image>` ou `getImageProps` de `next/image` avec le chargeur par défaut : l'image est
    /// redimensionnée par le serveur Next.js (`/_next/image`), absente des fichiers générés.
    ImageOptimizer,
}

/// Une raison, avec l'endroit où elle a été trouvée (chemin relatif au projet, ligne ≥ 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    pub cause: Cause,
    pub file: PathBuf,
    pub line: u32,
}

/// Une route de l'App Router.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// Adresse, avec ses segments dynamiques : `/produits/[id]`.
    pub path: String,
    /// `page.tsx` ou `route.ts`, relatif au projet.
    pub file: PathBuf,
    pub verdict: Verdict,
    /// Vide pour une route embarquée.
    pub reasons: Vec<Reason>,
    /// Portage natif (B-101) : ce qu'il faut réécrire dans les fichiers de la page (page,
    /// layouts et leurs imports locaux) pour qu'elle tourne avec `@naflow/ui`. Vide pour une
    /// route API.
    pub native: Vec<RewriteAt>,
}

/// Le rapport d'un projet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// Le dossier `app/` analysé (App Router), relatif au projet : `app` ou `src/app`.
    pub app_dir: Option<PathBuf>,
    /// Le dossier `pages/` analysé (Pages Router), relatif au projet : `pages` ou `src/pages`.
    pub pages_dir: Option<PathBuf>,
    /// Les routes, triées par adresse.
    pub routes: Vec<Route>,
    /// Remarques sur le projet (middleware, Pages Router…).
    pub notes: Vec<String>,
}

/// Erreur d'analyse.
#[derive(Debug)]
pub enum Error {
    /// Ni `app/` ni `pages/` (ni sous `src/`) dans le dossier.
    NoAppDir(PathBuf),
    Io(PathBuf, std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoAppDir(dir) => write!(
                f,
                "pas de dossier app/ ni pages/ (ni sous src/) dans {} : ce n'est pas un projet Next.js",
                dir.display()
            ),
            Error::Io(path, e) => write!(f, "lecture de {} impossible : {e}", path.display()),
        }
    }
}

impl std::error::Error for Error {}

/// Extensions des fichiers de route et de module, dans l'ordre où Next.js les cherche.
const EXTENSIONS: [&str; 4] = ["tsx", "ts", "jsx", "js"];

/// Analyse le projet Next.js du dossier `project` (celui qui contient `app/` ou `pages/`,
/// éventuellement sous `src/`). Les deux routeurs peuvent coexister.
pub fn analyze(project: &Path) -> Result<Report, Error> {
    // Chemin canonique : la racine de lecture est comparée à des chemins canoniques.
    let canonical = std::fs::canonicalize(project).map_err(|e| Error::Io(project.to_path_buf(), e))?;
    let project = canonical.as_path();
    let find = |names: [&str; 2]| names.into_iter().map(PathBuf::from).find(|p| project.join(p).is_dir());
    let app_rel = find(["app", "src/app"]);
    let pages_rel = find(["pages", "src/pages"]);
    let Some(base) = app_rel.clone().or_else(|| pages_rel.clone()) else {
        return Err(Error::NoAppDir(project.to_path_buf()));
    };
    let resolver = Resolver::new(project);
    let image_optimizer = !image_loader_bypassed(project, &resolver);
    let mut analyzer = Analyzer { project, resolver, modules: HashMap::new(), image_optimizer };
    let mut routes = Vec::new();
    let mut notes = Vec::new();
    if let Some(app) = &app_rel {
        walk_app(&mut analyzer, &project.join(app), &[], &mut Vec::new(), &mut routes, &mut notes)?;
    }
    if let Some(pages) = &pages_rel {
        let dir = project.join(pages);
        let app = find_with_extension(&dir, "_app");
        walk_pages(&mut analyzer, &dir, &[], app.as_deref(), &mut routes, &mut notes)?;
    }
    routes.sort_by(|a, b| a.path.cmp(&b.path));

    let src_root = base.parent().map(|p| project.join(p)).unwrap_or_else(|| project.to_path_buf());
    for name in ["middleware", "proxy"] {
        if let Some(file) = find_with_extension(&src_root, name) {
            notes.push(format!(
                "{} : s'exécute sur le serveur avant chaque requête ; il ne s'applique pas aux pages embarquées",
                relative(project, &file).display()
            ));
        }
    }
    Ok(Report { app_dir: app_rel, pages_dir: pages_rel, routes, notes })
}

/// Fichiers spéciaux du Pages Router, qui ne sont pas des routes.
const PAGES_SPECIAL: [&str; 3] = ["_app", "_document", "_error"];

/// Parcourt `pages/` (Pages Router) : chaque fichier est une route ; `api/` contient les
/// routes API ; `app` est le `_app` éventuel (son `getInitialProps` vaut pour toutes les pages).
fn walk_pages(
    analyzer: &mut Analyzer,
    dir: &Path,
    parts: &[String],
    app: Option<&Path>,
    routes: &mut Vec<Route>,
    notes: &mut Vec<String>,
) -> Result<(), Error> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| Error::Io(dir.to_path_buf(), e))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
        if std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) && path.is_dir() {
            // Dossier en lien symbolique : peut sortir du dépôt ou boucler, non suivi.
            notes.push(format!("{} : lien symbolique, non suivi", relative(analyzer.project, &path).display()));
            continue;
        }
        if path.is_dir() {
            let mut next = parts.to_vec();
            next.push(name);
            walk_pages(analyzer, &path, &next, app, routes, notes)?;
            continue;
        }
        let Some((stem, ext)) = name.rsplit_once('.') else { continue };
        if !EXTENSIONS.contains(&ext) || (parts.is_empty() && PAGES_SPECIAL.contains(&stem)) {
            continue;
        }
        let mut segments = parts.to_vec();
        if stem != "index" {
            segments.push(stem.to_string());
        }
        let path_url = format!("/{}", segments.join("/"));
        let file = relative(analyzer.project, &path);
        if parts.first().is_some_and(|p| p == "api") {
            let reasons = vec![Reason { cause: Cause::ApiRoute, file: file.clone(), line: 1 }];
            routes.push(Route { path: path_url, file, verdict: Verdict::Serveur, reasons, native: Vec::new() });
            continue;
        }
        let route = analyzer.pages_route(&path, app);
        routes.push(Route { path: path_url, ..route });
    }
    Ok(())
}

/// Un segment de dossier de `app/` tel qu'il compte pour la route.
fn segment_kind(name: &str) -> Option<Segment> {
    if name.starts_with('_') || name.starts_with('@') || name.starts_with("(.") {
        // Dossier privé, emplacement parallèle, route d'interception : pas une adresse.
        None
    } else if name.starts_with('(') && name.ends_with(')') {
        Some(Segment::Group)
    } else if name.starts_with('[') && name.ends_with(']') {
        Some(Segment::Dynamic(name.to_string()))
    } else {
        Some(Segment::Static(name.to_string()))
    }
}

#[derive(Clone)]
enum Segment {
    Group,
    Static(String),
    Dynamic(String),
}

/// Un dossier parcouru : son segment et son `layout` éventuel.
struct Level {
    segment: Option<Segment>,
    layout: Option<PathBuf>,
}

fn walk_app(
    analyzer: &mut Analyzer,
    dir: &Path,
    segments: &[Segment],
    levels: &mut Vec<Level>,
    routes: &mut Vec<Route>,
    notes: &mut Vec<String>,
) -> Result<(), Error> {
    levels.push(Level { segment: segments.last().cloned(), layout: find_with_extension(dir, "layout") });
    if let Some(page) = find_with_extension(dir, "page") {
        routes.push(analyzer.page_route(&page, segments, levels));
    }
    if let Some(handler) = find_with_extension(dir, "route") {
        routes.push(Route {
            path: url(segments),
            file: relative(analyzer.project, &handler),
            verdict: Verdict::Serveur,
            reasons: vec![Reason { cause: Cause::ApiRoute, file: relative(analyzer.project, &handler), line: 1 }],
            native: Vec::new(),
        });
    }
    let mut children: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| Error::Io(dir.to_path_buf(), e))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    children.sort();
    // Un dossier en lien symbolique peut sortir du dépôt ou boucler : il n'est pas suivi.
    children.retain(|child| {
        let link = std::fs::symlink_metadata(child).is_ok_and(|m| m.file_type().is_symlink());
        if link {
            notes.push(format!("{} : lien symbolique, non suivi", relative(analyzer.project, child).display()));
        }
        !link
    });
    for child in children {
        let name = child.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
        match segment_kind(&name) {
            Some(segment) => {
                let mut next = segments.to_vec();
                next.push(segment);
                walk_app(analyzer, &child, &next, levels, routes, notes)?;
            }
            None if name.starts_with('@') => notes
                .push(format!("{} : emplacement parallèle, non analysé", relative(analyzer.project, &child).display())),
            None => {}
        }
    }
    levels.pop();
    Ok(())
}

/// L'adresse d'une suite de segments : `/produits/[id]`.
fn url(segments: &[Segment]) -> String {
    let parts: Vec<&str> = segments
        .iter()
        .filter_map(|s| match s {
            Segment::Group => None,
            Segment::Static(n) | Segment::Dynamic(n) => Some(n.as_str()),
        })
        .collect();
    format!("/{}", parts.join("/"))
}

fn find_with_extension(dir: &Path, stem: &str) -> Option<PathBuf> {
    EXTENSIONS.iter().map(|ext| dir.join(format!("{stem}.{ext}"))).find(|p| p.is_file())
}

fn relative(project: &Path, path: &Path) -> PathBuf {
    resolve::relative_to(project, path)
}

/// Ce qu'un fichier contient d'utile pour le verdict.
#[derive(Default)]
struct ModuleInfo {
    use_server: bool,
    use_client: bool,
    /// API de requête appelées (nom, ligne).
    request_calls: Vec<(&'static str, u32)>,
    /// Actions serveur déclarées dans le fichier (`"use server"` dans une fonction).
    inline_actions: Vec<u32>,
    search_params: Option<u32>,
    /// Imports locaux résolus (fichier, ligne de l'import).
    local_imports: Vec<(PathBuf, u32)>,
    /// Imports vers des fichiers hors de la racine (texte de l'import, ligne) : non lus.
    outside_imports: Vec<(String, u32)>,
    /// Configuration du segment (`export const dynamic`, `revalidate`…).
    dynamic: Option<(String, u32)>,
    revalidate: Option<(String, u32)>,
    /// Noms exportés par le module, et la ligne de l'export.
    exports: BTreeMap<String, u32>,
    /// Pages Router : une propriété `revalidate` (hors `false`), retournée par `getStaticProps`.
    revalidate_property: Option<(String, u32)>,
    /// Pages Router : `getInitialProps` affecté ou déclaré en méthode statique.
    initial_props: Option<u32>,
    /// Images de `next/image` passées par l'optimiseur (sans `unoptimized`, hors SVG), lignes.
    images: Vec<u32>,
    /// Portage natif : ce qui ne passe pas tel quel (une entrée par occurrence).
    native: Vec<(Rewrite, u32)>,
    /// `export default async function` : ligne.
    async_default: Option<u32>,
    parse_error: Option<String>,
}

impl ModuleInfo {
    fn export_line(&self, name: &str) -> Option<u32> {
        self.exports.get(name).copied()
    }

    fn generate_static_params(&self) -> bool {
        self.exports.contains_key("generateStaticParams")
    }
}

struct Analyzer<'p> {
    project: &'p Path,
    resolver: Resolver,
    modules: HashMap<PathBuf, ModuleInfo>,
    /// Les images de `next/image` passent par l'optimiseur du serveur (chargeur par défaut,
    /// sans `images.unoptimized` dans `next.config`).
    image_optimizer: bool,
}

impl Analyzer<'_> {
    fn module(&mut self, path: &Path) -> &ModuleInfo {
        if !self.modules.contains_key(path) {
            let info = if self.resolver.contains(path) {
                analyze_module(&self.resolver, path)
            } else {
                // Fichier de route qui est un lien vers l'extérieur : jamais lu.
                ModuleInfo { parse_error: Some("hors du projet, non lu".into()), ..Default::default() }
            };
            self.modules.insert(path.to_path_buf(), info);
        }
        &self.modules[path]
    }

    fn page_route(&mut self, page: &Path, segments: &[Segment], levels: &[Level]) -> Route {
        let project = self.project;
        let rel = |p: &Path| relative(project, p);
        let mut reasons = Vec::new();

        // Fichiers qui rendent la page : layouts des dossiers parents, puis la page.
        let mut roots: Vec<PathBuf> = levels.iter().filter_map(|l| l.layout.clone()).collect();
        roots.push(page.to_path_buf());

        // Configuration du segment : lue dans la page et ses layouts seulement.
        let mut force_static = false;
        for root in &roots {
            let info = self.module(root);
            if let Some((value, line)) = info.dynamic.clone() {
                match value.as_str() {
                    "force-dynamic" => reasons.push(Reason { cause: Cause::ForceDynamic, file: rel(root), line }),
                    "force-static" | "error" => force_static = true,
                    _ => {}
                }
            }
            if let Some((value, line)) = info.revalidate.clone() {
                if value != "false" {
                    reasons.push(Reason { cause: Cause::Revalidate(value), file: rel(root), line });
                }
            }
        }

        // Segments dynamiques : il faut `generateStaticParams` dans la page, ou dans un layout
        // du segment ou d'un segment plus profond.
        let page_has_params = self.module(page).generate_static_params();
        for (depth, level) in levels.iter().enumerate() {
            if let Some(Segment::Dynamic(name)) = &level.segment {
                let covered = page_has_params
                    || levels[depth..]
                        .iter()
                        .filter_map(|l| l.layout.as_ref())
                        .any(|layout| self.module(layout).generate_static_params());
                if !covered {
                    reasons.push(Reason { cause: Cause::DynamicSegment(name.clone()), file: rel(page), line: 1 });
                }
            }
        }

        // Le code exécuté au rendu : ces fichiers et leurs imports locaux.
        let image_optimizer = self.image_optimizer;
        let mut seen = HashSet::new();
        let mut queue = roots.clone();
        while let Some(file) = queue.pop() {
            if !seen.insert(file.clone()) {
                continue;
            }
            let info = self.module(&file);
            if let Some(error) = &info.parse_error {
                reasons.push(Reason { cause: Cause::Unreadable(error.clone()), file: rel(&file), line: 1 });
                continue;
            }
            for line in &info.inline_actions {
                reasons.push(Reason { cause: Cause::ServerAction, file: rel(&file), line: *line });
            }
            for (spec, line) in &info.outside_imports {
                reasons.push(Reason { cause: Cause::OutsideProject(spec.clone()), file: rel(&file), line: *line });
            }
            // Les composants client comptent aussi : leurs images sont rendues dans le HTML.
            if image_optimizer {
                for line in &info.images {
                    reasons.push(Reason { cause: Cause::ImageOptimizer, file: rel(&file), line: *line });
                }
            }
            if !info.use_client && !force_static {
                for (name, line) in &info.request_calls {
                    reasons.push(Reason { cause: Cause::RequestApi(name), file: rel(&file), line: *line });
                }
                if roots.contains(&file) {
                    if let Some(line) = info.search_params {
                        reasons.push(Reason { cause: Cause::SearchParams, file: rel(&file), line });
                    }
                }
            }
            let imports = info.local_imports.clone();
            for (target, line) in imports {
                if self.module(&target).use_server {
                    // Un module d'actions serveur : son code ne s'exécute pas au rendu, mais
                    // la page l'appelle.
                    reasons.push(Reason { cause: Cause::ServerAction, file: rel(&file), line });
                } else {
                    queue.push(target);
                }
            }
        }
        reasons.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
        reasons.dedup();
        let verdict = if reasons.is_empty() { Verdict::Embarquee } else { Verdict::Connectee };
        let native = self.native_rewrites(&roots);
        Route { path: url(segments), file: rel(page), verdict, reasons, native }
    }
}

impl Analyzer<'_> {
    /// Verdict d'une page du Pages Router : exports de la page et `getInitialProps` de `_app`.
    fn pages_route(&mut self, page: &Path, app: Option<&Path>) -> Route {
        let project = self.project;
        let rel = |p: &Path| relative(project, p);
        let mut reasons = Vec::new();
        if let Some(app) = app {
            if let Some(line) = self.module(app).initial_props {
                reasons.push(Reason { cause: Cause::GetInitialProps, file: rel(app), line });
            }
        }
        let info = self.module(page);
        if let Some(error) = &info.parse_error {
            reasons.push(Reason { cause: Cause::Unreadable(error.clone()), file: rel(page), line: 1 });
        } else {
            if let Some(line) = info.export_line("getServerSideProps") {
                reasons.push(Reason { cause: Cause::GetServerSideProps, file: rel(page), line });
            }
            if let Some(line) = info.initial_props {
                reasons.push(Reason { cause: Cause::GetInitialProps, file: rel(page), line });
            }
            if info.export_line("getStaticProps").is_some() {
                if let Some((value, line)) = info.revalidate_property.clone() {
                    reasons.push(Reason { cause: Cause::Revalidate(value), file: rel(page), line });
                }
            }
            // Pas de règle pour les segments dynamiques : sans `getStaticProps`, Next.js génère
            // la page au build (optimisation statique automatique, paramètres lus par le client) ;
            // avec, il exige `getStaticPaths`. Vérifié avec `next build` 16.5.
        }
        let roots: Vec<PathBuf> = app.into_iter().map(Path::to_path_buf).chain([page.to_path_buf()]).collect();
        for (file, line) in self.optimized_images(&roots) {
            reasons.push(Reason { cause: Cause::ImageOptimizer, file: rel(&file), line });
        }
        reasons.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
        let verdict = if reasons.is_empty() { Verdict::Embarquee } else { Verdict::Connectee };
        let native = self.native_rewrites(&roots);
        Route { path: String::new(), file: rel(page), verdict, reasons, native }
    }
}

impl Analyzer<'_> {
    /// Portage natif : ce qu'il faut réécrire dans `roots` (page, layouts) et leurs imports
    /// locaux, un par fichier et par sorte (première ligne, nombre). Les modules d'actions
    /// serveur ne sont pas suivis (ils restent sur le serveur) ; `async` ne compte que pour
    /// les composants de `roots`.
    fn native_rewrites(&mut self, roots: &[PathBuf]) -> Vec<RewriteAt> {
        let project = self.project;
        // (première ligne, nombre, ordre d'apparition) : à ligne égale, l'ordre du source.
        let mut found: BTreeMap<(PathBuf, Rewrite), (u32, u32, usize)> = BTreeMap::new();
        let mut seen = HashSet::new();
        let mut queue = roots.to_vec();
        while let Some(file) = queue.pop() {
            if !seen.insert(file.clone()) {
                continue;
            }
            let info = self.module(&file);
            let rel = relative(project, &file);
            let async_root = roots.contains(&file).then_some(info.async_default).flatten();
            for (rewrite, line) in info.native.iter().cloned().chain(async_root.map(|l| (Rewrite::AsyncComponent, l))) {
                let order = found.len();
                let entry = found.entry((rel.clone(), rewrite)).or_insert((line, 0, order));
                entry.0 = entry.0.min(line);
                entry.1 += 1;
            }
            let imports = info.local_imports.clone();
            for (target, _) in imports {
                if !self.module(&target).use_server {
                    queue.push(target);
                }
            }
        }
        let mut list: Vec<(usize, RewriteAt)> = found
            .into_iter()
            .map(|((file, rewrite), (line, count, order))| (order, RewriteAt { rewrite, file, line, count }))
            .collect();
        list.sort_by(|(oa, a), (ob, b)| (&a.file, a.line, oa).cmp(&(&b.file, b.line, ob)));
        list.into_iter().map(|(_, r)| r).collect()
    }

    /// Images passées par l'optimiseur dans `roots` et leurs imports locaux (fichier, ligne).
    fn optimized_images(&mut self, roots: &[PathBuf]) -> Vec<(PathBuf, u32)> {
        let mut found = Vec::new();
        if !self.image_optimizer {
            return found;
        }
        let mut seen = HashSet::new();
        let mut queue = roots.to_vec();
        while let Some(file) = queue.pop() {
            if !seen.insert(file.clone()) {
                continue;
            }
            let info = self.module(&file);
            found.extend(info.images.iter().map(|line| (file.clone(), *line)));
            queue.extend(info.local_imports.iter().map(|(target, _)| target.clone()));
        }
        found
    }
}

/// Fichiers de configuration de Next.js, dans l'ordre où il les cherche.
const NEXT_CONFIGS: [&str; 5] =
    ["next.config.js", "next.config.mjs", "next.config.ts", "next.config.mts", "next.config.cjs"];

/// `next.config` sort les images de l'optimiseur du serveur : `images.unoptimized: true`, ou
/// un autre chargeur (`loader: "custom"`, `loaderFile`, Cloudinary…), dont les adresses ne
/// passent pas par `/_next/image`. Vérifié avec `next build` 16.5.
fn image_loader_bypassed(project: &Path, resolver: &Resolver) -> bool {
    let Some(path) = NEXT_CONFIGS.iter().map(|name| project.join(name)).find(|p| p.is_file()) else {
        return false;
    };
    if !resolver.contains(&path) {
        // Lien symbolique vers l'extérieur : non lu, l'optimiseur est supposé actif.
        return false;
    }
    let Some(source) = resolve::read_capped(&path, resolve::MAX_CONFIG) else { return false };
    let source_type = SourceType::from_path(&path).unwrap_or_else(|_| SourceType::mjs());
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, source_type).parse();
    if parsed.fatal_error {
        return false;
    }
    let mut finder = ImagesConfig::default();
    finder.visit_program(&parsed.program);
    finder.bypassed
}

/// Cherche `images: { unoptimized: true }` ou `images: { loader: … }` dans `next.config`.
#[derive(Default)]
struct ImagesConfig {
    bypassed: bool,
}

impl<'a> Visit<'a> for ImagesConfig {
    fn visit_object_property(&mut self, it: &oxc_ast::ast::ObjectProperty<'a>) {
        if property_name(&it.key) == Some("images") {
            if let Expression::ObjectExpression(images) = it.value.without_parentheses() {
                for property in images.properties.iter() {
                    let ObjectPropertyKind::ObjectProperty(property) = property else { continue };
                    let value = literal_text(&property.value);
                    let bypass = match property_name(&property.key) {
                        Some("unoptimized") => value.as_deref() == Some("true"),
                        Some("loader") => value.as_deref() != Some("default"),
                        Some("loaderFile") => true,
                        _ => false,
                    };
                    self.bypassed |= bypass;
                }
            }
        }
        walk::walk_object_property(self, it);
    }
}

/// Nom d'une clé d'objet écrite en clair (`images`, `"images"`).
fn property_name<'b>(key: &'b PropertyKey) -> Option<&'b str> {
    match key {
        PropertyKey::StaticIdentifier(id) => Some(id.name.as_str()),
        PropertyKey::StringLiteral(s) => s.value.as_str(),
        _ => None,
    }
}

/// Modules de Next.js qui exportent le composant `Image` et `getImageProps`.
const IMAGE_MODULES: [&str; 2] = ["next/image", "next/legacy/image"];

/// Une source d'image écrite en clair qui ne passe pas par l'optimiseur : Next.js sert les
/// SVG tels quels (`dangerouslyAllowSVG` désactivé par défaut).
fn is_svg(src: &str) -> bool {
    src.split(['?', '#']).next().is_some_and(|path| path.to_ascii_lowercase().ends_with(".svg"))
}

fn analyze_module(resolver: &Resolver, path: &Path) -> ModuleInfo {
    let source = match resolve::read_capped(path, resolve::MAX_SOURCE) {
        Some(s) => s,
        None => {
            let error = match std::fs::metadata(path) {
                Ok(m) if m.len() > resolve::MAX_SOURCE => format!("plus de {} Mio", resolve::MAX_SOURCE >> 20),
                Ok(_) => "lecture impossible".to_string(),
                Err(e) => e.to_string(),
            };
            return ModuleInfo { parse_error: Some(error), ..Default::default() };
        }
    };
    let source_type = SourceType::from_path(path).unwrap_or_else(|_| SourceType::tsx());
    // Next.js accepte le JSX dans les fichiers `.js` (pas dans les `.ts`).
    let source_type = if source_type.is_typescript() { source_type } else { source_type.with_jsx(true) };
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, source_type).parse();
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        let message =
            parsed.diagnostics.iter().next().map(|d| d.to_string()).unwrap_or_else(|| "erreur de syntaxe".into());
        return ModuleInfo { parse_error: Some(message), ..Default::default() };
    }
    let lines = LineIndex::new(&source);
    let mut collector = Collector {
        lines: &lines,
        info: ModuleInfo::default(),
        tracked: BTreeMap::new(),
        imports: Vec::new(),
        image_components: HashSet::new(),
        image_props: HashSet::new(),
    };
    collector.read_program(&parsed.program);
    collector.visit_program(&parsed.program);
    let mut info = collector.info;
    for (spec, line) in collector.imports {
        match resolver.resolve(path, &spec) {
            resolve::Resolved::Inside(file) => info.local_imports.push((file, line)),
            resolve::Resolved::Outside => info.outside_imports.push((spec, line)),
            resolve::Resolved::NotFound => {}
        }
    }
    info
}

/// Fonctions de Next.js qui empêchent le pré-rendu : (module, fonction).
const REQUEST_APIS: [(&str, &str); 5] = [
    ("next/headers", "cookies"),
    ("next/headers", "headers"),
    ("next/headers", "draftMode"),
    ("next/server", "connection"),
    ("next/cache", "unstable_noStore"),
];

struct Collector<'l> {
    lines: &'l LineIndex,
    info: ModuleInfo,
    /// Nom local → nom de la fonction de Next.js (`import { cookies as c }`).
    tracked: BTreeMap<String, &'static str>,
    /// Imports non résolus (spécificateur, ligne).
    imports: Vec<(String, u32)>,
    /// Noms locaux du composant `Image` de `next/image`.
    image_components: HashSet<String>,
    /// Noms locaux de `getImageProps`.
    image_props: HashSet<String>,
}

impl Collector<'_> {
    fn line(&self, span: Span) -> u32 {
        self.lines.line(span.start)
    }

    /// Ce qui se lit au niveau du fichier : directives et exports de configuration.
    fn read_program(&mut self, program: &Program) {
        for directive in &program.directives {
            match directive.directive.as_str() {
                "use server" => self.info.use_server = true,
                "use client" => self.info.use_client = true,
                _ => {}
            }
        }
        for statement in &program.body {
            if let Statement::ExportDefaultDeclaration(export) = statement {
                let is_async = match &export.declaration {
                    oxc_ast::ast::ExportDefaultDeclarationKind::FunctionDeclaration(f) => f.r#async,
                    oxc_ast::ast::ExportDefaultDeclarationKind::ArrowFunctionExpression(f) => f.r#async,
                    oxc_ast::ast::ExportDefaultDeclarationKind::FunctionExpression(f) => f.r#async,
                    _ => false,
                };
                if is_async {
                    self.info.async_default = Some(self.line(export.span));
                }
            }
            let declaration = match statement {
                Statement::ExportDeclaration(export) => &export.declaration,
                // `export { getServerSideProps }`, `export { x } from "./y"` : noms seulement.
                Statement::ExportNamedDeclaration(export) => {
                    let line = self.line(export.span);
                    for specifier in &export.specifiers {
                        self.info.exports.insert(module_export_name(&specifier.exported).to_string(), line);
                    }
                    continue;
                }
                Statement::ExportFromDeclaration(export) => {
                    let line = self.line(export.span);
                    for specifier in &export.specifiers {
                        self.info.exports.insert(module_export_name(&specifier.exported).to_string(), line);
                    }
                    // Le module réexporté est chargé avec celui-ci (`index.ts` d'un paquet).
                    if let Some(source) = export.source.value.as_str() {
                        self.imports.push((source.to_string(), line));
                    }
                    continue;
                }
                Statement::ExportAllDeclaration(export) => {
                    if let Some(source) = export.source.value.as_str() {
                        let line = self.line(export.span);
                        self.imports.push((source.to_string(), line));
                    }
                    continue;
                }
                _ => continue,
            };
            match declaration {
                Declaration::FunctionDeclaration(f) => {
                    if let Some(id) = &f.id {
                        let line = self.line(f.span);
                        self.info.exports.insert(id.name.as_str().to_string(), line);
                    }
                }
                Declaration::VariableDeclaration(declaration) => {
                    for declarator in &declaration.declarations {
                        let BindingPattern::BindingIdentifier(id) = &declarator.id else { continue };
                        let line = self.line(declarator.span);
                        self.info.exports.insert(id.name.as_str().to_string(), line);
                        let value = declarator.init.as_ref().and_then(literal_text);
                        match id.name.as_str() {
                            "dynamic" => self.info.dynamic = value.map(|v| (v, line)),
                            "revalidate" => self.info.revalidate = value.map(|v| (v, line)),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        let Some(source) = it.source.value.as_str() else { return };
        let line = self.line(it.span);
        // Tous les imports : le résolveur ne garde que ceux du projet (relatifs, alias de
        // tsconfig.json, paquets du monorepo).
        self.imports.push((source.to_string(), line));
        native::read_import(&mut self.info, it, source, line);
        let image_module = IMAGE_MODULES.contains(&source);
        for specifier in it.specifiers.iter().flatten() {
            if image_module {
                let (imported, local) = match specifier {
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => ("default", &s.local),
                    ImportDeclarationSpecifier::ImportSpecifier(s) => (module_export_name(&s.imported), &s.local),
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => continue,
                };
                match imported {
                    "default" => self.image_components.insert(local.name.as_str().to_string()),
                    "getImageProps" => self.image_props.insert(local.name.as_str().to_string()),
                    _ => false,
                };
            }
            let ImportDeclarationSpecifier::ImportSpecifier(s) = specifier else { continue };
            let imported = module_export_name(&s.imported);
            if let Some((_, name)) = REQUEST_APIS.iter().find(|(m, n)| *m == source && *n == imported) {
                self.tracked.insert(s.local.name.as_str().to_string(), name);
            }
        }
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if let Expression::Identifier(id) = &it.callee {
            if let Some(name) = self.tracked.get(id.name.as_str()) {
                let line = self.line(it.span);
                self.info.request_calls.push((name, line));
            }
            if self.image_props.contains(id.name.as_str()) && !image_props_bypass(it) {
                let line = self.line(it.span);
                self.info.images.push(line);
            }
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_jsx_opening_element(&mut self, it: &JSXOpeningElement<'a>) {
        // `<div>` (minuscule) : une balise HTML ; `<Produit>` : un composant.
        if let JSXElementName::Identifier(tag) = &it.name {
            let line = self.line(it.span);
            self.info.native.push((Rewrite::HtmlTag(tag.name.as_str().to_string()), line));
        }
        if let JSXElementName::IdentifierReference(name) = &it.name {
            if self.image_components.contains(name.name.as_str()) && !image_element_bypass(it) {
                let line = self.line(it.span);
                self.info.images.push(line);
            }
        }
        walk::walk_jsx_opening_element(self, it);
    }

    fn visit_function_body(&mut self, it: &FunctionBody<'a>) {
        if it.directives.iter().any(|d| d.directive.as_str() == "use server") {
            let line = self.line(it.span);
            self.info.inline_actions.push(line);
        }
        walk::walk_function_body(self, it);
    }

    fn visit_binding_property(&mut self, it: &oxc_ast::ast::BindingProperty<'a>) {
        if let PropertyKey::StaticIdentifier(key) = &it.key {
            if key.name.as_str() == "searchParams" && self.info.search_params.is_none() {
                self.info.search_params = Some(self.line(it.span));
            }
        }
        walk::walk_binding_property(self, it);
    }

    fn visit_object_property(&mut self, it: &oxc_ast::ast::ObjectProperty<'a>) {
        // `return { props, revalidate: 60 }` (getStaticProps du Pages Router).
        if let PropertyKey::StaticIdentifier(key) = &it.key {
            if key.name.as_str() == "revalidate" && self.info.revalidate_property.is_none() {
                let value = literal_text(&it.value).unwrap_or_else(|| "…".into());
                if value != "false" {
                    self.info.revalidate_property = Some((value, self.line(it.span)));
                }
            }
        }
        walk::walk_object_property(self, it);
    }

    fn visit_assignment_expression(&mut self, it: &oxc_ast::ast::AssignmentExpression<'a>) {
        // `Page.getInitialProps = async () => …`
        if let oxc_ast::ast::AssignmentTarget::StaticMemberExpression(member) = &it.left {
            if member.property.name.as_str() == "getInitialProps" && self.info.initial_props.is_none() {
                self.info.initial_props = Some(self.line(it.span));
            }
        }
        walk::walk_assignment_expression(self, it);
    }

    fn visit_method_definition(&mut self, it: &oxc_ast::ast::MethodDefinition<'a>) {
        // `static async getInitialProps()` d'un composant classe (dont `_app`).
        if it.r#static {
            if let PropertyKey::StaticIdentifier(key) = &it.key {
                if key.name.as_str() == "getInitialProps" && self.info.initial_props.is_none() {
                    self.info.initial_props = Some(self.line(it.span));
                }
            }
        }
        walk::walk_method_definition(self, it);
    }

    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        if it.property.name.as_str() == "searchParams" && self.info.search_params.is_none() {
            if let Expression::Identifier(object) = &it.object {
                if object.name.as_str() == "props" {
                    self.info.search_params = Some(self.line(it.span));
                }
            }
        }
        walk::walk_static_member_expression(self, it);
    }
}

/// `<Image unoptimized …>`, `unoptimized={true}`, ou `src="….svg"` : l'image ne passe pas
/// par l'optimiseur.
fn image_element_bypass(element: &JSXOpeningElement) -> bool {
    element.attributes.iter().any(|attribute| {
        let JSXAttributeItem::Attribute(attribute) = attribute else { return false };
        let JSXAttributeName::Identifier(name) = &attribute.name else { return false };
        match (name.name.as_str(), &attribute.value) {
            ("unoptimized", None) => true,
            ("unoptimized", Some(JSXAttributeValue::ExpressionContainer(c))) => {
                matches!(&c.expression, JSXExpression::BooleanLiteral(b) if b.value)
            }
            ("src", Some(JSXAttributeValue::StringLiteral(s))) => s.value.as_str().is_some_and(is_svg),
            _ => false,
        }
    })
}

/// `getImageProps({ unoptimized: true, … })` ou `src: "….svg"`.
fn image_props_bypass(call: &CallExpression) -> bool {
    let Some(Argument::ObjectExpression(object)) = call.arguments.first() else { return false };
    object.properties.iter().any(|property| {
        let ObjectPropertyKind::ObjectProperty(property) = property else { return false };
        let value = literal_text(&property.value);
        match property_name(&property.key) {
            Some("unoptimized") => value.as_deref() == Some("true"),
            Some("src") => value.as_deref().is_some_and(is_svg),
            _ => false,
        }
    })
}

fn module_export_name<'b>(name: &'b ModuleExportName) -> &'b str {
    match name {
        ModuleExportName::IdentifierName(n) => n.name.as_str(),
        ModuleExportName::IdentifierReference(n) => n.name.as_str(),
        ModuleExportName::StringLiteral(s) => s.value.as_str().unwrap_or_default(),
    }
}

/// Valeur d'un littéral simple (`"force-dynamic"`, `60`, `false`), en texte.
fn literal_text(expression: &Expression) -> Option<String> {
    match expression {
        Expression::StringLiteral(s) => s.value.as_str().map(str::to_string),
        Expression::NumericLiteral(n) => Some(n.value.to_string()),
        Expression::BooleanLiteral(b) => Some(b.value.to_string()),
        Expression::TSAsExpression(e) => literal_text(&e.expression),
        Expression::TSSatisfiesExpression(e) => literal_text(&e.expression),
        _ => None,
    }
}

/// Position (octet) → numéro de ligne.
struct LineIndex(Vec<u32>);

impl LineIndex {
    fn new(source: &str) -> Self {
        let starts = std::iter::once(0)
            .chain(source.bytes().enumerate().filter(|(_, b)| *b == b'\n').map(|(i, _)| i as u32 + 1))
            .collect();
        LineIndex(starts)
    }

    fn line(&self, offset: u32) -> u32 {
        self.0.partition_point(|start| *start <= offset) as u32
    }
}

impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cause::RequestApi(name) => write!(f, "`{name}()` dépend de la requête"),
            Cause::SearchParams => write!(f, "lit `searchParams` (paramètres de l'adresse)"),
            Cause::ServerAction => write!(f, "action serveur (`\"use server\"`)"),
            Cause::ForceDynamic => write!(f, "`dynamic = \"force-dynamic\"`"),
            Cause::Revalidate(v) => write!(f, "`revalidate = {v}` : régénérée par le serveur (ISR)"),
            Cause::DynamicSegment(s) => {
                write!(f, "segment `{s}` sans `generateStaticParams` : valeurs inconnues au build")
            }
            Cause::GetServerSideProps => write!(f, "`getServerSideProps` : rendue à chaque requête"),
            Cause::GetInitialProps => write!(f, "`getInitialProps` : rendue par le serveur"),
            Cause::ApiRoute => write!(f, "route API"),
            Cause::Unreadable(e) => write!(f, "fichier illisible ({e}), classé connecté par prudence"),
            Cause::OutsideProject(spec) => {
                write!(f, "import « {spec} » hors du projet, non lu : classé connecté par prudence")
            }
            Cause::ImageOptimizer => write!(
                f,
                "image de `next/image` redimensionnée par le serveur (`/_next/image`) ; \
                 `images: {{ unoptimized: true }}` dans `next.config` permet d'embarquer"
            ),
        }
    }
}

impl Cause {
    /// Code stable de la cause, pour le rapport JSON (`request_api`, `image_optimizer`…).
    pub fn code(&self) -> &'static str {
        match self {
            Cause::RequestApi(_) => "request_api",
            Cause::SearchParams => "search_params",
            Cause::ServerAction => "server_action",
            Cause::ForceDynamic => "force_dynamic",
            Cause::Revalidate(_) => "revalidate",
            Cause::DynamicSegment(_) => "dynamic_segment",
            Cause::ApiRoute => "api_route",
            Cause::GetServerSideProps => "get_server_side_props",
            Cause::GetInitialProps => "get_initial_props",
            Cause::Unreadable(_) => "unreadable",
            Cause::OutsideProject(_) => "outside_project",
            Cause::ImageOptimizer => "image_optimizer",
        }
    }

    /// La précision qui accompagne certaines causes : la fonction (`cookies`), la valeur de
    /// `revalidate`, le segment (`[id]`), l'erreur de lecture ou l'import hors du projet.
    pub fn detail(&self) -> Option<&str> {
        match self {
            Cause::RequestApi(name) => Some(name),
            Cause::Revalidate(value) => Some(value),
            Cause::DynamicSegment(segment) => Some(segment),
            Cause::Unreadable(error) => Some(error),
            Cause::OutsideProject(spec) => Some(spec),
            _ => None,
        }
    }
}

impl Verdict {
    /// Code stable du verdict, pour le rapport JSON.
    pub fn code(self) -> &'static str {
        match self {
            Verdict::Embarquee => "embarquee",
            Verdict::Connectee => "connectee",
            Verdict::Serveur => "serveur",
        }
    }
}

/// Version du format de [`Report::to_json`] : changée seulement si un champ change de sens
/// ou disparaît (un champ ajouté ne la change pas).
pub const JSON_VERSION: u32 = 1;

/// Chemin relatif écrit avec des `/`, sur tous les systèmes.
pub(crate) fn slash_path(path: &Path) -> String {
    path.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

/// Un texte venu du dépôt analysé (nom de fichier, import, adresse, message du parseur),
/// rendu sûr pour un terminal ou un résumé de CI (B-104). Les caractères de contrôle
/// (dont ESC et CSI, qui pilotent un terminal), les sauts de ligne et les marques de
/// direction bidirectionnelles (« Trojan Source », qui réordonnent un texte à l'affichage)
/// sont écrits `\u{…}`.
pub fn display_safe(text: &str) -> String {
    text.chars()
        .map(|c| {
            let bidi = matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
            if c.is_control() || bidi || c == '\u{2028}' || c == '\u{2029}' {
                format!("\\u{{{:x}}}", c as u32)
            } else {
                c.to_string()
            }
        })
        .collect()
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let file = self.file.display().to_string();
        write!(f, "{} — {}:{}", display_safe(&self.cause.to_string()), display_safe(&file), self.line)
    }
}

impl Report {
    /// Nombre de routes ayant ce verdict.
    pub fn count(&self, verdict: Verdict) -> usize {
        self.routes.iter().filter(|r| r.verdict == verdict).count()
    }

    /// La route d'une adresse.
    pub fn route(&self, path: &str) -> Option<&Route> {
        self.routes.iter().find(|r| r.path == path)
    }

    /// Les routes attendues embarquées qui ne le sont pas (`naflow analyser --embarquee`) :
    /// une phrase par route, avec la première raison. Vide si toutes le sont. Sert à faire
    /// échouer la CI quand une modification du site rend une route connectée sans le vouloir.
    pub fn not_embedded(&self, expected: &[String]) -> Vec<String> {
        expected
            .iter()
            .filter_map(|path| match self.route(path) {
                None => Some(format!("{} : route introuvable", display_safe(path))),
                Some(route) if route.verdict == Verdict::Embarquee => None,
                Some(route) if route.verdict == Verdict::Serveur => {
                    Some(format!("{} : route API, sur le serveur", display_safe(path)))
                }
                Some(route) => Some(match route.reasons.first() {
                    Some(reason) => format!("{} : connectée ({reason})", display_safe(path)),
                    None => format!("{} : connectée", display_safe(path)),
                }),
            })
            .collect()
    }

    /// Le rapport en Markdown, pour le résumé d'un job GitHub Actions
    /// (`naflow analyser --markdown >> "$GITHUB_STEP_SUMMARY"`) : un titre avec les totaux,
    /// un tableau des routes et de leurs raisons, puis les remarques.
    pub fn to_markdown(&self) -> String {
        // Dans un tableau GitHub, `|` coupe la cellule même entre accents graves.
        let cell = |text: &str| display_safe(text).replace('|', "\\|");
        let mut md = format!(
            "### 🔎 Next.js : {} embarquée(s), {} connectée(s), {} route(s) API\n\n\
             | Route | Verdict | Raisons |\n|---|---|---|\n",
            self.count(Verdict::Embarquee),
            self.count(Verdict::Connectee),
            self.count(Verdict::Serveur)
        );
        for route in &self.routes {
            let verdict = match route.verdict {
                Verdict::Embarquee => "✅ embarquée",
                Verdict::Connectee => "🌐 connectée",
                Verdict::Serveur => "🔌 serveur",
            };
            let reasons: Vec<String> = if route.verdict == Verdict::Connectee {
                route
                    .reasons
                    .iter()
                    .map(|r| format!("{} (`{}:{}`)", cell(&r.cause.to_string()), cell(&slash_path(&r.file)), r.line))
                    .collect()
            } else {
                Vec::new()
            };
            md.push_str(&format!("| `{}` | {verdict} | {} |\n", cell(&route.path), reasons.join("<br>")));
        }
        if !self.notes.is_empty() {
            md.push('\n');
            for note in &self.notes {
                md.push_str(&format!("- ℹ️ {}\n", cell(note)));
            }
        }
        md
    }

    /// Le rapport en JSON, pour les outils (`naflow analyser --json`, l'Action GitHub). Le
    /// format est décrit dans `docs/guide/next.md` ; sa version est [`JSON_VERSION`].
    pub fn to_json(&self) -> serde_json::Value {
        use serde_json::json;
        let routes: Vec<_> = self
            .routes
            .iter()
            .map(|route| {
                let reasons: Vec<_> = route
                    .reasons
                    .iter()
                    .map(|reason| {
                        json!({
                            "code": reason.cause.code(),
                            "detail": reason.cause.detail(),
                            "message": reason.cause.to_string(),
                            "file": slash_path(&reason.file),
                            "line": reason.line,
                        })
                    })
                    .collect();
                let native: Vec<_> = route
                    .native
                    .iter()
                    .map(|r| {
                        json!({
                            "code": r.rewrite.code(),
                            "detail": r.rewrite.detail(),
                            "message": r.rewrite.to_string(),
                            "suggestion": r.suggestion(),
                            "file": slash_path(&r.file),
                            "line": r.line,
                            "count": r.count,
                        })
                    })
                    .collect();
                json!({
                    "path": route.path,
                    "file": slash_path(&route.file),
                    "verdict": route.verdict.code(),
                    "reasons": reasons,
                    "native": native,
                })
            })
            .collect();
        json!({
            "version": JSON_VERSION,
            "appDir": self.app_dir.as_deref().map(slash_path),
            "pagesDir": self.pages_dir.as_deref().map(slash_path),
            "routes": routes,
            "notes": self.notes,
            "summary": {
                "embarquee": self.count(Verdict::Embarquee),
                "connectee": self.count(Verdict::Connectee),
                "serveur": self.count(Verdict::Serveur),
            },
        })
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let width = self.routes.iter().map(|r| display_safe(&r.path).chars().count()).max().unwrap_or(0);
        for route in &self.routes {
            let path = display_safe(&route.path);
            let (mark, label) = match route.verdict {
                Verdict::Embarquee => ("✅", "embarquée"),
                Verdict::Connectee => ("🌐", "connectée"),
                Verdict::Serveur => ("🔌", "serveur (route API)"),
            };
            let pad = width - path.chars().count();
            writeln!(f, "{mark} {path}{} {label}", " ".repeat(pad))?;
            if route.verdict == Verdict::Connectee {
                for reason in &route.reasons {
                    writeln!(f, "     ↳ {reason}")?;
                }
            }
        }
        for note in &self.notes {
            writeln!(f, "ℹ️  {}", display_safe(note))?;
        }
        write!(
            f,
            "{} embarquée(s), {} connectée(s), {} route(s) API sur le serveur",
            self.count(Verdict::Embarquee),
            self.count(Verdict::Connectee),
            self.count(Verdict::Serveur)
        )
    }
}

#[cfg(test)]
mod tests;
