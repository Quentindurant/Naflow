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
//! Limites connues (documentées dans `docs/guide/next.md`) : le dossier `pages/` (Pages
//! Router) n'est pas analysé ; les alias de `tsconfig.json` autres que `@/` ne sont pas
//! suivis ; `searchParams` n'est repéré que dans la déstructuration des paramètres ou
//! `props.searchParams`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Declaration, Expression, FunctionBody, ImportDeclaration,
    ImportDeclarationSpecifier, ModuleExportName, Program, PropertyKey, Statement, StaticMemberExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_parser::Parser;
use oxc_span::{SourceType, Span};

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
    /// Route API (`route.ts`).
    ApiRoute,
    /// Fichier que le parseur n'a pas pu lire : la route est classée connectée par prudence.
    Unreadable(String),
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
}

/// Le rapport d'un projet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// Le dossier `app/` analysé, relatif au projet (`app` ou `src/app`).
    pub app_dir: PathBuf,
    /// Les routes, triées par adresse.
    pub routes: Vec<Route>,
    /// Remarques sur le projet (middleware, Pages Router…).
    pub notes: Vec<String>,
}

/// Erreur d'analyse.
#[derive(Debug)]
pub enum Error {
    /// Ni `app/` ni `src/app/` dans le dossier.
    NoAppDir(PathBuf),
    Io(PathBuf, std::io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoAppDir(dir) => write!(
                f,
                "pas de dossier app/ ni src/app/ dans {} : ce n'est pas un projet Next.js (App Router)",
                dir.display()
            ),
            Error::Io(path, e) => write!(f, "lecture de {} impossible : {e}", path.display()),
        }
    }
}

impl std::error::Error for Error {}

/// Extensions des fichiers de route et de module, dans l'ordre où Next.js les cherche.
const EXTENSIONS: [&str; 4] = ["tsx", "ts", "jsx", "js"];

/// Analyse le projet Next.js du dossier `project` (celui qui contient `app/` ou `src/app/`).
pub fn analyze(project: &Path) -> Result<Report, Error> {
    let app_rel = [PathBuf::from("app"), PathBuf::from("src/app")]
        .into_iter()
        .find(|p| project.join(p).is_dir())
        .ok_or_else(|| Error::NoAppDir(project.to_path_buf()))?;
    let mut analyzer = Analyzer { project, modules: HashMap::new() };
    let mut routes = Vec::new();
    let mut notes = Vec::new();
    walk_app(&mut analyzer, &project.join(&app_rel), &[], &mut Vec::new(), &mut routes, &mut notes)?;
    routes.sort_by(|a, b| a.path.cmp(&b.path));

    let src_root = app_rel.parent().map(|p| project.join(p)).unwrap_or_else(|| project.to_path_buf());
    for name in ["middleware", "proxy"] {
        if let Some(file) = find_with_extension(&src_root, name) {
            notes.push(format!(
                "{} : s'exécute sur le serveur avant chaque requête ; il ne s'applique pas aux pages embarquées",
                relative(project, &file).display()
            ));
        }
    }
    for pages in ["pages", "src/pages"] {
        if project.join(pages).is_dir() {
            notes.push(format!("{pages}/ (Pages Router) : pas encore analysé, seules les routes de app/ le sont"));
        }
    }
    Ok(Report { app_dir: app_rel, routes, notes })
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
        });
    }
    let mut children: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| Error::Io(dir.to_path_buf(), e))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    children.sort();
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
    path.strip_prefix(project).unwrap_or(path).to_path_buf()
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
    /// Configuration du segment (`export const dynamic`, `revalidate`…).
    dynamic: Option<(String, u32)>,
    revalidate: Option<(String, u32)>,
    generate_static_params: bool,
    parse_error: Option<String>,
}

struct Analyzer<'p> {
    project: &'p Path,
    modules: HashMap<PathBuf, ModuleInfo>,
}

impl Analyzer<'_> {
    fn module(&mut self, path: &Path) -> &ModuleInfo {
        if !self.modules.contains_key(path) {
            let info = analyze_module(self.project, path);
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
        let page_has_params = self.module(page).generate_static_params;
        for (depth, level) in levels.iter().enumerate() {
            if let Some(Segment::Dynamic(name)) = &level.segment {
                let covered = page_has_params
                    || levels[depth..]
                        .iter()
                        .filter_map(|l| l.layout.as_ref())
                        .any(|layout| self.module(layout).generate_static_params);
                if !covered {
                    reasons.push(Reason { cause: Cause::DynamicSegment(name.clone()), file: rel(page), line: 1 });
                }
            }
        }

        // Le code exécuté au rendu : ces fichiers et leurs imports locaux.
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
        Route { path: url(segments), file: rel(page), verdict, reasons }
    }
}

fn analyze_module(project: &Path, path: &Path) -> ModuleInfo {
    let source = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => return ModuleInfo { parse_error: Some(e.to_string()), ..Default::default() },
    };
    let source_type = SourceType::from_path(path).unwrap_or_else(|_| SourceType::tsx());
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, source_type).parse();
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        let message =
            parsed.diagnostics.iter().next().map(|d| d.to_string()).unwrap_or_else(|| "erreur de syntaxe".into());
        return ModuleInfo { parse_error: Some(message), ..Default::default() };
    }
    let lines = LineIndex::new(&source);
    let mut collector =
        Collector { lines: &lines, info: ModuleInfo::default(), tracked: BTreeMap::new(), imports: Vec::new() };
    collector.read_program(&parsed.program);
    collector.visit_program(&parsed.program);
    let mut info = collector.info;
    info.local_imports = collector
        .imports
        .into_iter()
        .filter_map(|(spec, line)| resolve_import(project, path, &spec).map(|p| (p, line)))
        .collect();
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
            let declaration = match statement {
                Statement::ExportDeclaration(export) => &export.declaration,
                Statement::ExportNamedDeclaration(export) => {
                    // `export { generateStaticParams }` (fonction déclarée plus haut).
                    if export.specifiers.iter().any(|s| module_export_name(&s.exported) == "generateStaticParams") {
                        self.info.generate_static_params = true;
                    }
                    continue;
                }
                Statement::ExportFromDeclaration(export) => {
                    if export.specifiers.iter().any(|s| module_export_name(&s.exported) == "generateStaticParams") {
                        self.info.generate_static_params = true;
                    }
                    continue;
                }
                _ => continue,
            };
            match declaration {
                Declaration::FunctionDeclaration(f) => {
                    if f.id.as_ref().is_some_and(|id| id.name.as_str() == "generateStaticParams") {
                        self.info.generate_static_params = true;
                    }
                }
                Declaration::VariableDeclaration(declaration) => {
                    for declarator in &declaration.declarations {
                        let BindingPattern::BindingIdentifier(id) = &declarator.id else { continue };
                        let line = self.line(declarator.span);
                        let value = declarator.init.as_ref().and_then(literal_text);
                        match id.name.as_str() {
                            "generateStaticParams" => self.info.generate_static_params = true,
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
        if source.starts_with('.') || source.starts_with("@/") {
            self.imports.push((source.to_string(), line));
        }
        for specifier in it.specifiers.iter().flatten() {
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
        }
        walk::walk_call_expression(self, it);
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

/// Résout un import local (`./x`, `../x`, `@/x`) vers un fichier du projet.
fn resolve_import(project: &Path, from: &Path, spec: &str) -> Option<PathBuf> {
    let bases: Vec<PathBuf> = if let Some(rest) = spec.strip_prefix("@/") {
        vec![project.join(rest), project.join("src").join(rest)]
    } else {
        vec![from.parent()?.join(spec)]
    };
    for base in bases {
        if base.is_file() && EXTENSIONS.iter().any(|e| base.extension().is_some_and(|x| x == *e)) {
            return Some(normalize(&base));
        }
        for ext in EXTENSIONS {
            let with_ext = PathBuf::from(format!("{}.{ext}", base.display()));
            if with_ext.is_file() {
                return Some(normalize(&with_ext));
            }
        }
        if let Some(index) = find_with_extension(&base, "index") {
            return Some(normalize(&index));
        }
    }
    None
}

/// Retire les `.` et `..` d'un chemin, sans toucher au disque.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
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
            Cause::ApiRoute => write!(f, "route API"),
            Cause::Unreadable(e) => write!(f, "fichier illisible ({e}), classé connecté par prudence"),
        }
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} — {}:{}", self.cause, self.file.display(), self.line)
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
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let width = self.routes.iter().map(|r| r.path.chars().count()).max().unwrap_or(0);
        for route in &self.routes {
            let (mark, label) = match route.verdict {
                Verdict::Embarquee => ("✅", "embarquée"),
                Verdict::Connectee => ("🌐", "connectée"),
                Verdict::Serveur => ("🔌", "serveur (route API)"),
            };
            let pad = width - route.path.chars().count();
            writeln!(f, "{mark} {}{} {label}", route.path, " ".repeat(pad))?;
            if route.verdict == Verdict::Connectee {
                for reason in &route.reasons {
                    writeln!(f, "     ↳ {reason}")?;
                }
            }
        }
        for note in &self.notes {
            writeln!(f, "ℹ️  {note}")?;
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
