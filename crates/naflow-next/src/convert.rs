//! Conversion automatique d'une page Next.js simple en écran `@naflow/ui` (B-101c1).
//!
//! Seules les balises HTML sont converties : conteneurs (`<main>`, `<div>`, `<ul>`…) en
//! `Col`, textes (`<h1>`, `<p>`…) en `Text`, `<a>` en `Link`, `<button>` en `Button`,
//! `<hr>` en `Divider`. Les attributs de style (`className`, `style`…) sont retirés et
//! listés.
//!
//! B-101c2 : `const [x, setX] = useState(v)` devient `const x = signal(v)`. Une lecture
//! de `x` devient `x.get()`, `setX(v)` devient `x.set(v)` et `setX(p => …)` devient
//! `x.update(p => …)`. Le composant ne s'exécute qu'une fois : une expression du JSX qui lit
//! l'état est enveloppée dans une fonction (`{() => (…)}`) pour se mettre à jour seule. Une
//! lecture hors du JSX et hors d'une fonction (`const double = x * 2`) n'est pas convertie.
//!
//! B-101c4 : `useEffect(f, [a, b])` devient `effect(() => { a.get(); b.get(); untrack(f') })`.
//! Seuls les états listés relancent l'effet, comme dans React ; une dépendance qui n'est pas
//! un état (une propriété, une constante) ne change jamais en natif. Le `return () => …`
//! de nettoyage devient `onCleanup(…)`. `useMemo(f, [..])` devient `memo(f)`, lu `x()`.
//! `useCallback(f, [..])` devient `f` (le composant ne s'exécute qu'une fois). Les API du
//! navigateur absentes de l'app native (`setTimeout`, `window`…) sont refusées.
//!
//! B-106d1 : `fetch` est gardé (RFC 0007). Les hôtes des adresses écrites en dur
//! (`fetch("https://api.x.fr/…")`, ou le début d'un gabarit) sont relevés, pour être
//! déclarés dans `naflow.toml`. Une adresse construite à l'exécution est signalée.
//!
//! Une page qui demande plus (autres hooks de React, `async`, import d'un autre fichier,
//! balise sans équivalent…) n'est pas convertie : la raison est rendue, et `naflow init`
//! garde alors l'écran-ébauche. Le code converti garde la mise en page du site.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::env::{PublicEnv, PublicVar};

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, BindingIdentifier, BindingPattern, CallExpression, Expression, Function,
    IdentifierReference, ImportDeclaration, ImportDeclarationSpecifier, JSXAttribute, JSXAttributeItem,
    JSXAttributeName, JSXAttributeValue, JSXChild, JSXElement, JSXElementName, JSXExpression, JSXExpressionContainer,
    ObjectProperty, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};
use oxc_syntax::scope::ScopeFlags;

/// Une page convertie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conversion {
    /// Le code de l'écran natif.
    pub source: String,
    /// Les attributs de style retirés, avec leur nombre (`className` ×3).
    pub dropped: BTreeMap<String, u32>,
    /// Les attributs de **comportement** retirés (`onSubmit`, `required`, `type="submit"`…) :
    /// l'écran converti ne fait plus ce que faisait la page (B-105a). À signaler.
    pub lost: BTreeMap<String, u32>,
    /// Une mise en forme en ligne (`<strong>` dans un `<p>`) a été retirée : un texte natif
    /// n'a qu'un style.
    pub inline_removed: bool,
    /// `fetch` vers ces hôtes, en `https://` (à déclarer dans `naflow.toml`).
    pub fetch_hosts: BTreeSet<String>,
    /// `fetch` vers ces hôtes en `http://` : refusé en publication.
    pub insecure_hosts: BTreeSet<String>,
    /// Un `fetch` dont l'adresse est construite à l'exécution : son hôte se déclare à la main.
    pub dynamic_fetch: bool,
    /// `fetch` vers une adresse dont l'hôte ne peut pas se déclarer (une IP, une adresse mal
    /// formée) : l'hôte tel qu'écrit, et la raison. À signaler, pas à déclarer (B-106d1b).
    pub rejected_fetch: BTreeMap<String, String>,
    /// Variables `process.env.*` lues par le fichier (B-101c5), à mettre dans [`ENV_MODULE`] :
    /// nom → valeur, `None` si aucun fichier `.env` ne la définit (elle vaut alors
    /// `undefined`, comme sur le site). `NODE_ENV` vaut `"production"`.
    pub env_used: BTreeMap<String, Option<String>>,
}

/// Conteneurs : une colonne.
const CONTAINERS: [&str; 14] =
    ["div", "main", "section", "article", "header", "footer", "nav", "aside", "ul", "ol", "li", "form", "figure", "dl"];
/// Textes de bloc.
const TEXTS: [&str; 6] = ["p", "label", "pre", "blockquote", "figcaption", "dd"];
/// Mise en forme en ligne : retirée dans un texte, un texte à elle seule ailleurs.
const INLINE: [&str; 9] = ["span", "strong", "em", "b", "i", "small", "code", "u", "mark"];
/// Attributs gardés : le reste n'a pas d'équivalent direct.
const KEPT: [&str; 3] = ["key", "onClick", "disabled"];
/// Attributs retirés sans changer le comportement : l'apparence et l'identification.
const COSMETIC: [&str; 7] = ["className", "class", "style", "id", "title", "role", "tabIndex"];
/// Hooks de React convertis.
const REACT_HOOKS: [&str; 4] = ["useState", "useEffect", "useMemo", "useCallback"];
/// Noms globaux du navigateur absents de l'app native : un code qui les utilise planterait.
const BROWSER: [&str; 15] = [
    "window",
    "document",
    "localStorage",
    "sessionStorage",
    "navigator",
    "location",
    "history",
    "XMLHttpRequest",
    "setTimeout",
    "setInterval",
    "clearTimeout",
    "clearInterval",
    "requestAnimationFrame",
    "alert",
    "WebSocket",
];
/// Ce que `@naflow/ui` fournit pour `next/navigation`.
const NAVIGATION: [&str; 3] = ["useRouter", "useParams", "usePathname"];

/// Convertit le code d'une page (`page.tsx`) seule : un import d'un autre fichier du site
/// est refusé. `Err` : pourquoi elle reste à réécrire.
pub fn convert_page(source: &str, path: &Path) -> Result<Conversion, String> {
    let spec = format!("./{ENV_MODULE}");
    convert_with(source, path, &|_| LocalImport::NotLocal, &PublicEnv::new(), &spec).map(|(c, _)| c)
}

/// Le module des variables `NEXT_PUBLIC_*` de l'app native, à sa racine (B-101c5) :
/// `public-env.ts`, qui exporte [`ENV_BINDING`].
pub const ENV_MODULE: &str = "public-env";
/// Le nom exporté par [`ENV_MODULE`] : `process.env.X` devient `publicEnv.X`.
pub const ENV_BINDING: &str = "publicEnv";

/// Le contenu de [`ENV_MODULE`] (`public-env.ts`) pour ces variables (B-101c5).
pub fn env_module(vars: &BTreeMap<String, Option<String>>) -> String {
    let mut out = String::from(
        "// Variables publiques du site (process.env.NEXT_PUBLIC_*), avec les valeurs du build de\n\
         // production lues par `naflow init --natif` (.env.production.local, .env.local,\n\
         // .env.production, .env). Elles sont dans l'app comme dans le JavaScript du site :\n\
         // jamais de secret ici.\n",
    );
    let fields: Vec<String> = vars.keys().map(|name| format!("  readonly {name}: string | undefined;\n")).collect();
    out.push_str(&format!("export const {ENV_BINDING}: {{\n{}}} = {{\n", fields.concat()));
    for (name, value) in vars {
        let value = value.as_ref().map_or("undefined".to_string(), |v| serde_json::to_string(v).unwrap_or_default());
        out.push_str(&format!("  {name}: {value},\n"));
    }
    out.push_str("};\n");
    out
}

/// Une route convertie avec les fichiers du dépôt qu'elle importe (B-101c3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteConversion {
    /// La page.
    pub page: Conversion,
    /// Les fichiers importés, convertis : chemin dans l'app mobile (`site/lib/produits.ts`,
    /// à l'image du dépôt), et ce chemin dans le dépôt (`lib/produits.ts`).
    pub modules: Vec<(PathBuf, PathBuf, Conversion)>,
}

/// Dossier de l'app mobile où vont les fichiers du site importés par les écrans.
pub const SITE_DIR: &str = "site";

/// Convertit la page `page` (relative au projet Next.js `project`) qui ira en `screen`
/// (relatif à l'app mobile, `app/produits/page.tsx`), avec les fichiers du dépôt qu'elle
/// importe, de proche en proche (chemins relatifs, alias de `tsconfig.json`, paquets du
/// monorepo). Chaque fichier repris va en `site/<chemin dans le dépôt>` ; ses imports sont
/// réécrits en chemins relatifs. Rien n'est lu hors du dépôt. `Err` : la première raison,
/// avec le fichier en cause s'il n'est pas la page.
pub fn convert_route(project: &Path, page: &Path, screen: &Path) -> Result<RouteConversion, String> {
    use crate::resolve::{read_capped, Resolved, Resolver, MAX_SOURCE};
    let project = std::fs::canonicalize(project).map_err(|_| "projet illisible".to_string())?;
    let resolver = Resolver::new(&project);
    let root = resolver.root().to_path_buf();
    // Les valeurs du build de production du site (B-101c5).
    let env = crate::env::read_public_env(&project);
    let shown = |file: &Path| crate::slash_path(file.strip_prefix(&root).unwrap_or(file));
    let mut queue: Vec<(PathBuf, PathBuf)> = vec![(project.join(page), screen.to_path_buf())];
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut result: Option<Conversion> = None;
    let mut modules = Vec::new();
    // Dans l'ordre des imports : la première raison donnée est la première rencontrée.
    while !queue.is_empty() {
        let (file, target) = queue.remove(0);
        if seen.contains(&file) {
            continue;
        }
        seen.push(file.clone());
        let is_page = result.is_none() && modules.is_empty() && seen.len() == 1;
        let context = |e: String| if is_page { e } else { format!("{} : {e}", shown(&file)) };
        let source = read_capped(&file, MAX_SOURCE).ok_or_else(|| context("fichier illisible".into()))?;
        let from = target.parent().map(Path::to_path_buf).unwrap_or_default();
        let local = |spec: &str| match resolver.resolve(&file, spec) {
            Resolved::Inside(real) => {
                let inside = real.strip_prefix(&root).map(Path::to_path_buf).unwrap_or_default();
                let new_place = Path::new(SITE_DIR).join(&inside).with_extension("");
                let spec = import_path(&from, &new_place);
                LocalImport::Inside { spec, file: real }
            }
            Resolved::Outside => LocalImport::Outside,
            Resolved::NotFound => LocalImport::NotLocal,
        };
        let env_spec = import_path(&from, Path::new(ENV_MODULE));
        let (conversion, deps) = convert_with(&source, &file, &local, &env, &env_spec).map_err(context)?;
        for dep in deps {
            let inside = dep.strip_prefix(&root).map(Path::to_path_buf).unwrap_or_default();
            queue.push((dep, Path::new(SITE_DIR).join(inside)));
        }
        if is_page {
            result = Some(conversion);
        } else {
            let inside = file.strip_prefix(&root).map(Path::to_path_buf).unwrap_or_default();
            modules.push((target, inside, conversion));
        }
    }
    modules.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(RouteConversion { page: result.ok_or("page illisible")?, modules })
}

/// Chemin d'import de `to` depuis le dossier `from`, tous deux relatifs à l'app mobile :
/// `../../site/lib/produits`, `./carte`.
fn import_path(from: &Path, to: &Path) -> String {
    let from: Vec<_> = from.components().collect();
    let to: Vec<_> = to.components().collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = vec!["..".into(); from.len() - common];
    parts.extend(to[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    let path = parts.join("/");
    if path.starts_with("..") {
        path
    } else {
        format!("./{path}")
    }
}

/// Ce que désigne un import pour la conversion.
pub(crate) enum LocalImport {
    /// Paquet npm, module de Next.js…
    NotLocal,
    /// Un fichier du dépôt, repris : son nouveau chemin d'import et son chemin réel.
    Inside { spec: String, file: PathBuf },
    /// Hors du dépôt : pas lu.
    Outside,
}

/// Convertit un fichier ; `local` dit où mènent ses imports. Rend aussi les fichiers du
/// dépôt importés, à convertir à leur tour.
pub(crate) fn convert_with(
    source: &str,
    path: &Path,
    local: &dyn Fn(&str) -> LocalImport,
    env: &PublicEnv,
    env_spec: &str,
) -> Result<(Conversion, Vec<PathBuf>), String> {
    let source_type = SourceType::from_path(path).unwrap_or_else(|_| SourceType::tsx());
    // Next.js accepte le JSX dans les fichiers `.js`.
    let source_type = if source_type.is_typescript() { source_type } else { source_type.with_jsx(true) };
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        return Err("le fichier ne se lit pas".into());
    }
    let program = parsed.program;
    let mut c = Converter::new(source, local, env, env_spec);
    let mut counts = Counts::default();
    counts.visit_program(&program);
    c.binding_counts = counts.0;
    c.visit_program(&program);
    if let Some(e) = c.error {
        return Err(e);
    }
    // Les noms ajoutés ne doivent masquer rien de la page.
    let link = c.link.clone();
    let mut import: Vec<&str> = Vec::new();
    for name in &c.needed {
        if Some(*name) == link.as_deref() && c.link_imported {
            continue;
        }
        if c.bound.contains(*name) {
            return Err(format!("le nom {name} est déjà pris dans la page"));
        }
        import.push(name);
    }
    let mut line = if import.is_empty() {
        String::new()
    } else {
        format!("import {{ {} }} from \"@naflow/ui\";\n", import.join(", "))
    };
    if !c.env_used.is_empty() {
        if c.bound.contains(ENV_BINDING) {
            return Err(format!("le nom {ENV_BINDING} est déjà pris dans la page"));
        }
        line.push_str(&format!(
            "import {{ {ENV_BINDING} }} from {};\n",
            serde_json::to_string(c.env_spec).unwrap_or_default()
        ));
    }
    if let Some((start, end)) = c.react_import {
        // `@naflow/ui` remplace `react`, à sa place.
        c.edits.push((start, end, line));
    } else if !line.is_empty() {
        match program.directives.last() {
            // Après `"use client"` : une directive reste en tête.
            Some(d) => c.edits.push((d.span.end, d.span.end, format!("\n{line}"))),
            None => c.edits.push((0, 0, line)),
        }
    }
    c.edits.sort_by_key(|e| (e.0, e.1));
    let mut out = String::with_capacity(source.len() + 64);
    let mut at = 0usize;
    for (start, end, text) in &c.edits {
        let (start, end) = (*start as usize, *end as usize);
        if start < at {
            return Err("conversion ambiguë (balises dans un attribut retiré)".into());
        }
        out.push_str(&source[at..start]);
        out.push_str(text);
        at = end;
    }
    out.push_str(&source[at..]);
    Ok((
        Conversion {
            source: out,
            dropped: c.dropped,
            lost: c.lost,
            inline_removed: c.inline_removed,
            fetch_hosts: c.fetch_hosts,
            insecure_hosts: c.insecure_hosts,
            dynamic_fetch: c.dynamic_fetch,
            rejected_fetch: c.rejected_fetch,
            env_used: c.env_used,
        },
        c.deps,
    ))
}

struct Converter<'s> {
    src: &'s str,
    /// Où mènent les imports (fichiers du dépôt repris ou non).
    local: &'s dyn Fn(&str) -> LocalImport,
    /// Fichiers du dépôt importés, à convertir aussi.
    deps: Vec<PathBuf>,
    edits: Vec<(u32, u32, String)>,
    needed: BTreeSet<&'static str>,
    dropped: BTreeMap<String, u32>,
    lost: BTreeMap<String, u32>,
    inline_removed: bool,
    /// Profondeur dans un texte (`Text`, `Button`) : seuls des textes y sont permis.
    text_depth: u32,
    /// Éléments enfants directs d'un texte : leur balise peut être retirée.
    unwrap_ok: HashSet<u32>,
    /// Nom local de `Link` (`next/link`), ou `Link` ajouté depuis `@naflow/ui`.
    link: Option<String>,
    link_imported: bool,
    /// Tous les noms déclarés dans la page.
    bound: HashSet<String>,
    error: Option<String>,
    /// Nombre de déclarations de chaque nom : un état n'est converti que si son nom est
    /// unique dans la page (pas de masquage possible).
    binding_counts: HashMap<String, u32>,
    /// États (`useState`, `useMemo`) : nom → profondeur de fonction de la déclaration, et
    /// lecture (`.get()` pour un signal, `()` pour un memo).
    states: HashMap<String, (u32, &'static str)>,
    /// Profondeur de fonction du corps des effets en cours (son `return` est le nettoyage).
    effect_depths: Vec<u32>,
    /// Fonctions de mise à jour (`setX`) → nom de l'état.
    setters: HashMap<String, String>,
    /// Profondeur de fonctions imbriquées.
    fn_depth: u32,
    /// Expressions du JSX ouvertes : profondeur de fonction, à envelopper ou non.
    containers: Vec<(u32, bool)>,
    /// Attribut dont la valeur est visitée.
    attribute: Option<String>,
    /// L'import de `react` (avec sa fin de ligne) : remplacé par celui de `@naflow/ui`.
    react_import: Option<(u32, u32)>,
    fetch_hosts: BTreeSet<String>,
    insecure_hosts: BTreeSet<String>,
    dynamic_fetch: bool,
    rejected_fetch: BTreeMap<String, String>,
    /// Les variables `NEXT_PUBLIC_*` du site (B-101c5), et l'import de [`ENV_MODULE`] depuis
    /// ce fichier.
    env: &'s PublicEnv,
    env_spec: &'s str,
    env_used: BTreeMap<String, Option<String>>,
}

/// Compte les déclarations de chaque nom.
#[derive(Default)]
struct Counts(HashMap<String, u32>);

impl<'a> Visit<'a> for Counts {
    fn visit_binding_identifier(&mut self, it: &BindingIdentifier<'a>) {
        *self.0.entry(it.name.as_str().to_string()).or_default() += 1;
    }
}

impl<'s> Converter<'s> {
    fn new(src: &'s str, local: &'s dyn Fn(&str) -> LocalImport, env: &'s PublicEnv, env_spec: &'s str) -> Self {
        Converter {
            src,
            local,
            deps: Vec::new(),
            edits: Vec::new(),
            needed: BTreeSet::new(),
            dropped: BTreeMap::new(),
            lost: BTreeMap::new(),
            inline_removed: false,
            text_depth: 0,
            unwrap_ok: HashSet::new(),
            link: None,
            link_imported: false,
            bound: HashSet::new(),
            error: None,
            binding_counts: HashMap::new(),
            states: HashMap::new(),
            effect_depths: Vec::new(),
            setters: HashMap::new(),
            fn_depth: 0,
            containers: Vec::new(),
            attribute: None,
            react_import: None,
            fetch_hosts: BTreeSet::new(),
            insecure_hosts: BTreeSet::new(),
            dynamic_fetch: false,
            rejected_fetch: BTreeMap::new(),
            env,
            env_spec,
            env_used: BTreeMap::new(),
        }
    }

    fn fail(&mut self, reason: String) {
        self.error.get_or_insert(reason);
    }

    /// Retire les attributs sans équivalent ; `href` est gardé pour un lien.
    fn filter_attributes(&mut self, items: &[JSXAttributeItem], link: bool, src_hint: &mut Vec<(u32, u32)>) {
        for item in items {
            match item {
                JSXAttributeItem::SpreadAttribute(_) => self.fail("attributs étalés ({...props})".into()),
                JSXAttributeItem::Attribute(a) => {
                    let name = match &a.name {
                        JSXAttributeName::Identifier(i) => i.name.as_str().to_string(),
                        JSXAttributeName::NamespacedName(n) => format!("{}:{}", n.namespace.name, n.name.name),
                    };
                    if KEPT.contains(&name.as_str()) || (link && (name == "href" || name == "replace")) {
                        continue;
                    }
                    src_hint.push((a.span.start, a.span.end));
                    // `type="button"` ne change rien (pas de formulaire en natif) ; `type="submit"`, si.
                    let plain_button = name == "type"
                        && matches!(&a.value, Some(JSXAttributeValue::StringLiteral(v)) if v.value == "button");
                    let cosmetic = COSMETIC.contains(&name.as_str())
                        || name.starts_with("data-")
                        || name.starts_with("aria-")
                        || plain_button;
                    let list = if cosmetic { &mut self.dropped } else { &mut self.lost };
                    *list.entry(name).or_default() += 1;
                }
            }
        }
    }

    /// Les enfants directs d'un texte : texte, expression, mise en forme en ligne, `<br>`.
    fn allow_text_children(&mut self, children: &[JSXChild]) {
        for child in children {
            match child {
                JSXChild::Element(e) => {
                    self.unwrap_ok.insert(e.span.start);
                }
                JSXChild::Fragment(_) | JSXChild::Spread(_) => self.fail("fragment dans un texte".into()),
                JSXChild::Text(_) | JSXChild::ExpressionContainer(_) => {}
            }
        }
    }
}

impl<'a> Visit<'a> for Converter<'_> {
    fn visit_binding_identifier(&mut self, it: &BindingIdentifier<'a>) {
        self.bound.insert(it.name.as_str().to_string());
    }

    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        if it.import_kind.is_type() {
            return;
        }
        let module = it.source.value.as_str().unwrap_or_default();
        match module {
            "next/link" => {
                for s in it.specifiers.iter().flatten() {
                    if let ImportDeclarationSpecifier::ImportDefaultSpecifier(d) = s {
                        self.link = Some(d.local.name.as_str().to_string());
                        self.link_imported = true;
                    }
                }
            }
            "next/navigation" => {
                for s in it.specifiers.iter().flatten() {
                    match s {
                        ImportDeclarationSpecifier::ImportSpecifier(s) if s.import_kind.is_type() => {}
                        ImportDeclarationSpecifier::ImportSpecifier(s)
                            if NAVIGATION.contains(&crate::module_export_name(&s.imported)) => {}
                        _ => self.fail(format!("{} de next/navigation", s.local().name)),
                    }
                }
            }
            // Le pont du site : servi dans l'app par @naflow/ui (alias de `naflow`, B-101c6).
            "@naflow/bridge" => {}
            "react" => {
                // Les hooks convertis ; l'import disparaît.
                for s in it.specifiers.iter().flatten() {
                    match s {
                        ImportDeclarationSpecifier::ImportSpecifier(s) if s.import_kind.is_type() => {}
                        ImportDeclarationSpecifier::ImportSpecifier(s)
                            if REACT_HOOKS.contains(&crate::module_export_name(&s.imported)) => {}
                        _ => self.fail(format!("{} de react (conversion à venir)", s.local().name)),
                    }
                }
                let end = it.span.end as usize;
                let end = if self.src[end..].starts_with('\n') { end + 1 } else { end };
                self.react_import = Some((it.span.start, end as u32));
            }
            other => match (self.local)(other) {
                LocalImport::Inside { spec, file } => {
                    // Le fichier est repris : l'import suit sa nouvelle place.
                    let literal = serde_json::to_string(&spec).unwrap_or_default();
                    self.edits.push((it.source.span.start, it.source.span.end, literal));
                    if !self.deps.contains(&file) {
                        self.deps.push(file);
                    }
                }
                LocalImport::Outside => self.fail(format!("import de « {other} », hors du dépôt")),
                LocalImport::NotLocal => self.fail(format!("import de « {other} » (fichier non repris)")),
            },
        }
        walk::walk_import_declaration(self, it);
    }

    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        // Un composant `async` n'a pas d'équivalent ; un gestionnaire `async`, si.
        if it.r#async && self.fn_depth == 0 {
            self.fail("fonction async (params est un objet en natif)".into());
        }
        self.fn_depth += 1;
        walk::walk_function(self, it, flags);
        self.fn_depth -= 1;
    }

    fn visit_arrow_function_expression(&mut self, it: &ArrowFunctionExpression<'a>) {
        if it.r#async && self.fn_depth == 0 {
            self.fail("fonction async".into());
        }
        self.fn_depth += 1;
        walk::walk_arrow_function_expression(self, it);
        self.fn_depth -= 1;
    }

    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        let Some(Expression::CallExpression(call)) = &it.init else {
            return walk::walk_variable_declarator(self, it);
        };
        if matches!(&call.callee, Expression::Identifier(id) if id.name == "useMemo") {
            return self.convert_memo(it, call);
        }
        if !matches!(&call.callee, Expression::Identifier(id) if id.name == "useState") {
            return walk::walk_variable_declarator(self, it);
        }
        // `const [x, setX] = useState(v)` → `const x = signal(v)`.
        let BindingPattern::ArrayPattern(pattern) = &it.id else {
            return self.fail("useState sans `const [x, setX] = …`".into());
        };
        let names: Vec<Option<&str>> = pattern
            .elements
            .iter()
            .map(|e| match e {
                Some(BindingPattern::BindingIdentifier(id)) => Some(id.name.as_str()),
                _ => None,
            })
            .collect();
        let (value, setter) = match names.as_slice() {
            [Some(v)] => (*v, None),
            [Some(v), Some(s)] => (*v, Some(*s)),
            _ => return self.fail("useState sans `const [x, setX] = …`".into()),
        };
        if pattern.rest.is_some() {
            return self.fail("useState sans `const [x, setX] = …`".into());
        }
        for name in std::iter::once(value).chain(setter) {
            self.bound.insert(name.to_string());
            if self.binding_counts.get(name).copied().unwrap_or(0) > 1 {
                return self.fail(format!("{name} est déclaré plusieurs fois"));
            }
        }
        if call.arguments.len() > 1
            || matches!(
                call.arguments.first(),
                Some(Argument::ArrowFunctionExpression(_) | Argument::FunctionExpression(_))
            )
        {
            return self.fail("useState avec une fonction d'initialisation".into());
        }
        self.states.insert(value.to_string(), (self.fn_depth, ".get()"));
        if let Some(setter) = setter {
            self.setters.insert(setter.to_string(), value.to_string());
        }
        self.needed.insert("signal");
        let id = it.id.span();
        self.edits.push((id.start, id.end, value.to_string()));
        let callee = call.callee.span();
        self.edits.push((callee.start, callee.end, "signal".into()));
        if call.arguments.is_empty() {
            // `useState()` : `signal(undefined)`, avant la parenthèse fermante.
            self.edits.push((call.span.end - 1, call.span.end - 1, "undefined".into()));
        }
        for argument in &call.arguments {
            self.visit_argument(argument);
        }
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        let name = it.name.as_str();
        if self.setters.contains_key(name) {
            return self.fail(format!("{name} utilisé sans être appelé"));
        }
        if BROWSER.contains(&name) && !self.binding_counts.contains_key(name) {
            return self.fail(format!("{name} (API du navigateur, absente de l'app native)"));
        }
        let Some(&(depth, read)) = self.states.get(name) else { return };
        match self.containers.last_mut() {
            // Lue directement dans une expression du JSX : l'expression devient réactive.
            Some((d, wrap)) if *d == self.fn_depth => *wrap = true,
            // Dans une fonction (gestionnaire d'événement…) : lue au moment de l'appel.
            _ if self.fn_depth > depth => {}
            _ => return self.fail(format!("lecture de {name} hors du JSX (à réécrire avec memo)")),
        }
        self.edits.push((it.span.start, it.span.end, format!("{name}{read}")));
    }

    fn visit_return_statement(&mut self, it: &oxc_ast::ast::ReturnStatement<'a>) {
        // Le `return` du corps d'un effet : son nettoyage, `onCleanup(…)`.
        if self.effect_depths.last() == Some(&self.fn_depth) {
            if let Some(argument) = &it.argument {
                if !matches!(
                    argument,
                    Expression::ArrowFunctionExpression(_)
                        | Expression::FunctionExpression(_)
                        | Expression::Identifier(_)
                ) {
                    return self.fail("useEffect qui rend autre chose qu'une fonction de nettoyage".into());
                }
                self.needed.insert("onCleanup");
                let span = argument.span();
                self.edits.push((it.span.start, span.start, "{ onCleanup(".into()));
                self.edits.push((span.end, it.span.end, "); return; }".into()));
            }
        }
        walk::walk_return_statement(self, it);
    }

    fn visit_static_member_expression(&mut self, it: &oxc_ast::ast::StaticMemberExpression<'a>) {
        let global = |name: &str, e: &Expression| {
            matches!(e, Expression::Identifier(id) if id.name == name) && !self.binding_counts.contains_key(name)
        };
        if let Expression::StaticMemberExpression(inner) = &it.object {
            if global("process", &inner.object) && inner.property.name == "env" {
                return self.inline_env(it.property.name.as_str(), it.span);
            }
        }
        if global("process", &it.object) {
            return self.fail(
                "process (seules les variables process.env.NEXT_PUBLIC_* écrites en entier sont reprises)".into(),
            );
        }
        walk::walk_static_member_expression(self, it);
    }

    fn visit_simple_assignment_target(&mut self, it: &oxc_ast::ast::SimpleAssignmentTarget<'a>) {
        if let oxc_ast::ast::SimpleAssignmentTarget::StaticMemberExpression(m) = it {
            if matches!(&m.object, Expression::StaticMemberExpression(inner)
                if matches!(&inner.object, Expression::Identifier(id) if id.name == "process"))
            {
                return self.fail("process.env modifié".into());
            }
        }
        walk::walk_simple_assignment_target(self, it);
    }

    fn visit_object_property(&mut self, it: &ObjectProperty<'a>) {
        if it.shorthand {
            if let Expression::Identifier(id) = &it.value {
                if self.states.contains_key(id.name.as_str()) || self.setters.contains_key(id.name.as_str()) {
                    return self.fail(format!("{} en propriété abrégée", id.name));
                }
            }
        }
        walk::walk_object_property(self, it);
    }

    fn visit_jsx_attribute(&mut self, it: &JSXAttribute<'a>) {
        if let JSXAttributeName::Identifier(name) = &it.name {
            self.attribute = Some(name.name.as_str().to_string());
        }
        walk::walk_jsx_attribute(self, it);
        self.attribute = None;
    }

    fn visit_jsx_expression_container(&mut self, it: &JSXExpressionContainer<'a>) {
        let attribute = self.attribute.take();
        if matches!(it.expression, JSXExpression::EmptyExpression(_)) {
            return;
        }
        // `{x}` seul : le signal lui-même, que `@naflow/ui` suit.
        if let JSXExpression::Identifier(id) = &it.expression {
            if self.states.contains_key(id.name.as_str()) {
                if matches!(attribute.as_deref(), Some("href" | "key" | "replace")) {
                    return self.fail(format!("état lu dans {}", attribute.unwrap_or_default()));
                }
                return;
            }
        }
        self.containers.push((self.fn_depth, false));
        walk::walk_jsx_expression_container(self, it);
        let (_, wrap) = self.containers.pop().unwrap_or_default();
        if wrap {
            if matches!(attribute.as_deref(), Some("href" | "key" | "replace")) {
                return self.fail(format!("état lu dans {}", attribute.unwrap_or_default()));
            }
            let span = it.expression.span();
            // Un objet littéral garde ses parenthèses (`() => ({…})`).
            let object = matches!(it.expression, JSXExpression::ObjectExpression(_));
            self.edits.push((span.start, span.start, if object { "() => (" } else { "() => " }.into()));
            if object {
                self.edits.push((span.end, span.end, ")".into()));
            }
        }
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if let Expression::Identifier(id) = &it.callee {
            if let Some(value) = self.setters.get(id.name.as_str()).cloned() {
                // `setX(v)` → `x.set(v)` ; `setX(p => …)` → `x.update(p => …)`.
                if it.arguments.len() != 1 {
                    return self.fail(format!("{} appelé sans une seule valeur", id.name));
                }
                let update =
                    matches!(it.arguments[0], Argument::ArrowFunctionExpression(_) | Argument::FunctionExpression(_));
                let method = if update { "update" } else { "set" };
                self.edits.push((id.span.start, id.span.end, format!("{value}.{method}")));
                for argument in &it.arguments {
                    self.visit_argument(argument);
                }
                return;
            }
            let name = id.name.as_str();
            match name {
                "useState" => return self.fail("useState sans `const [x, setX] = …`".into()),
                "useMemo" => return self.fail("useMemo sans `const x = useMemo(…)`".into()),
                "useEffect" | "useLayoutEffect" => return self.convert_effect(it),
                "fetch" if !self.binding_counts.contains_key("fetch") => self.note_fetch(it),
                "useCallback" => {
                    // Le composant ne s'exécute qu'une fois : la fonction suffit.
                    let Some(callback) = it.arguments.first().filter(|a| is_function(a)) else {
                        return self.fail("useCallback sans fonction".into());
                    };
                    let span = callback.span();
                    self.edits.push((it.span.start, span.start, String::new()));
                    self.edits.push((span.end, it.span.end, String::new()));
                    return self.visit_argument(callback);
                }
                _ => {}
            }
            let hook = name.len() > 3 && name.starts_with("use") && name[3..].starts_with(|c: char| c.is_uppercase());
            if hook && !NAVIGATION.contains(&name) {
                self.fail(format!("hook {name} (conversion à venir)"));
            }
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_jsx_element(&mut self, it: &JSXElement<'a>) {
        let opening = &it.opening_element;
        match &opening.name {
            JSXElementName::Identifier(tag) => {
                let tag = tag.name.as_str();
                if self.text_depth > 0 {
                    if !self.unwrap_ok.contains(&it.span.start) {
                        return self.fail(format!("<{tag}> dans une expression à l'intérieur d'un texte"));
                    }
                    if tag == "br" {
                        self.edits.push((it.span.start, it.span.end, "{\"\\n\"}".into()));
                        return;
                    }
                    if !INLINE.contains(&tag) {
                        return self.fail(format!("<{tag}> dans un texte"));
                    }
                    let mut removed = Vec::new();
                    self.filter_attributes(&opening.attributes, false, &mut removed);
                    if opening.attributes.iter().any(|a| matches!(a, JSXAttributeItem::Attribute(a) if matches!(&a.name, JSXAttributeName::Identifier(i) if i.name == "onClick")))
                    {
                        return self.fail(format!("<{tag} onClick> dans un texte"));
                    }
                    // La balise disparaît, son texte reste.
                    self.inline_removed = true;
                    self.edits.push((opening.span.start, opening.span.end, String::new()));
                    if let Some(closing) = &it.closing_element {
                        self.edits.push((closing.span.start, closing.span.end, String::new()));
                    }
                    self.allow_text_children(&it.children);
                    for child in &it.children {
                        self.visit_jsx_child(child);
                    }
                    return;
                }
                let (name, extra): (&'static str, &str) = match tag {
                    t if CONTAINERS.contains(&t) => ("Col", ""),
                    "h1" => ("Text", " size={28} bold"),
                    "h2" => ("Text", " size={24} bold"),
                    "h3" => ("Text", " size={20} bold"),
                    "h4" | "h5" | "h6" => ("Text", " semibold"),
                    "strong" | "b" => ("Text", " bold"),
                    t if TEXTS.contains(&t) || INLINE.contains(&t) => ("Text", ""),
                    "button" => ("Button", ""),
                    "hr" => ("Divider", ""),
                    "a" => ("Link", ""),
                    "br" => return self.fail("<br> hors d'un texte".into()),
                    other => return self.fail(format!("balise <{other}> sans équivalent simple")),
                };
                let link = tag == "a";
                if link && !opening.attributes.iter().any(|a| matches!(a, JSXAttributeItem::Attribute(a) if matches!(&a.name, JSXAttributeName::Identifier(i) if i.name == "href")))
                {
                    return self.fail("<a> sans href".into());
                }
                let local = if link {
                    if self.link.is_none() {
                        self.link = Some("Link".into());
                    }
                    let l = self.link.clone().unwrap_or_default();
                    if !self.link_imported {
                        self.needed.insert("Link");
                    }
                    l
                } else {
                    self.needed.insert(name);
                    name.to_string()
                };
                let name_span = opening.name.span();
                self.edits.push((name_span.start, name_span.end, format!("{local}{extra}")));
                if let Some(closing) = &it.closing_element {
                    let s = closing.name.span();
                    self.edits.push((s.start, s.end, local.clone()));
                }
                let mut removed = Vec::new();
                self.filter_attributes(&opening.attributes, link, &mut removed);
                self.remove_spans(&removed);
                for item in &opening.attributes {
                    if let JSXAttributeItem::Attribute(a) = item {
                        if !removed.iter().any(|r| r.0 == a.span.start) {
                            self.visit_jsx_attribute(a);
                        }
                    }
                }
                let textual = matches!(name, "Text" | "Button");
                if textual {
                    self.text_depth += 1;
                    self.allow_text_children(&it.children);
                }
                for child in &it.children {
                    self.visit_jsx_child(child);
                }
                if textual {
                    self.text_depth -= 1;
                }
            }
            JSXElementName::IdentifierReference(r)
                if self.link_imported && Some(r.name.as_str()) == self.link.as_deref() =>
            {
                let mut removed = Vec::new();
                self.filter_attributes(&opening.attributes, true, &mut removed);
                self.remove_spans(&removed);
                walk::walk_jsx_element(self, it);
            }
            _ => {
                if self.text_depth > 0 {
                    return self.fail("composant dans un texte".into());
                }
                walk::walk_jsx_element(self, it);
            }
        }
    }
}

/// L'hôte d'une adresse écrite en dur, lu par le parseur d'URL du WHATWG (celui de `fetch`) :
/// `Some(Ok((schéma, hôte)))`, l'hôte en minuscules et en punycode ; `Some(Err((écrit,
/// raison)))` si l'hôte ne peut pas se déclarer (une IP, une adresse mal formée) ; `None` si
/// l'adresse n'est pas une URL `http(s)` complète. `complete` : le texte est l'adresse
/// entière (sinon, c'est le début d'un gabarit et l'hôte doit être suivi de `/`, `?` ou `#`
/// pour être sûr).
fn url_host(text: &str, complete: bool) -> Option<Result<(String, String), (String, String)>> {
    let (scheme, rest) = text.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "https" && scheme != "http" {
        return None;
    }
    let end = rest.find(['/', '?', '#', '\\']);
    if end.is_none() && !complete {
        return None;
    }
    let authority = &rest[..end.unwrap_or(rest.len())];
    let rejected = |reason: &str| Some(Err((authority.to_string(), reason.to_string())));
    // Le parseur retire en silence tabulations et retours à la ligne : on refuse avant.
    if authority.is_empty() || authority.chars().any(char::is_control) {
        return rejected("adresse mal formée");
    }
    let Ok(url) = url::Url::parse(&format!("{scheme}://{authority}/")) else {
        return rejected("adresse mal formée");
    };
    match url.host() {
        // `*` est permis par le parseur, mais ferait déclarer un joker.
        Some(url::Host::Domain(domain)) if domain.contains('*') => rejected("adresse mal formée"),
        Some(url::Host::Domain(domain)) => Some(Ok((scheme, domain.trim_end_matches('.').to_string()))),
        Some(url::Host::Ipv4(ip)) if DEV_HOSTS.contains(&ip.to_string().as_str()) => Some(Ok((scheme, ip.to_string()))),
        Some(url::Host::Ipv4(_) | url::Host::Ipv6(_)) => {
            rejected("une adresse IP ne se déclare pas : appelle l'API par un nom de domaine")
        }
        None => rejected("adresse mal formée"),
    }
}

/// Où va un `fetch`, d'après son adresse écrite en dur (RFC 0007).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchTarget {
    /// `https://hôte/…` : l'hôte (minuscules, punycode) doit être déclaré dans `naflow.toml`.
    Https(String),
    /// `http://hôte/…` hors développement : refusé dans un build de publication.
    Http(String),
    /// `localhost`, `127.0.0.1`, `10.0.2.2` : permis en développement sans être déclaré.
    Dev,
    /// Un hôte qui ne peut pas se déclarer (une IP, une adresse mal formée) : tel qu'écrit, et
    /// la raison.
    Undeclarable { written: String, reason: String },
    /// Une adresse construite à l'exécution ou relative : pas vérifiable avant.
    Dynamic,
}

/// Un appel à `fetch` dans un fichier : sa ligne (à partir de 1) et où il va.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchCall {
    pub line: usize,
    pub target: FetchTarget,
}

fn fetch_target(it: &CallExpression) -> FetchTarget {
    match it.arguments.first() {
        Some(Argument::StringLiteral(s)) => s.value.as_str().map_or(FetchTarget::Dynamic, |u| classify_url(u, true)),
        Some(Argument::TemplateLiteral(t)) => t
            .quasis
            .first()
            .map_or(FetchTarget::Dynamic, |q| classify_url(q.value.raw.as_str(), t.expressions.is_empty())),
        _ => FetchTarget::Dynamic,
    }
}

/// Où va une adresse (voir [`url_host`]) ; `Dynamic` si ce n'est pas une URL `http(s)`.
fn classify_url(text: &str, complete: bool) -> FetchTarget {
    match url_host(text, complete) {
        Some(Ok((_, host))) if DEV_HOSTS.contains(&host.as_str()) => FetchTarget::Dev,
        Some(Ok((scheme, host))) if scheme == "https" => FetchTarget::Https(host),
        Some(Ok((_, host))) => FetchTarget::Http(host),
        Some(Err((written, reason))) => FetchTarget::Undeclarable { written, reason },
        None => FetchTarget::Dynamic,
    }
}

/// Les appels à `fetch` (le `fetch` global : pas un nom déclaré dans le fichier) d'un fichier
/// TypeScript ou JavaScript, pour `naflow check` (B-106d2). `Err` : le fichier ne se lit pas.
pub fn fetch_calls(source: &str, path: &Path) -> Result<Vec<FetchCall>, String> {
    let source_type = SourceType::from_path(path).unwrap_or_else(|_| SourceType::tsx());
    let source_type = if source_type.is_typescript() { source_type } else { source_type.with_jsx(true) };
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        return Err("le fichier ne se lit pas".into());
    }
    let mut counts = Counts::default();
    counts.visit_program(&parsed.program);
    if counts.0.contains_key("fetch") {
        return Ok(Vec::new());
    }
    struct Calls<'s>(&'s str, Vec<FetchCall>);
    impl<'a> Visit<'a> for Calls<'_> {
        fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
            if let Expression::Identifier(id) = &it.callee {
                if id.name == "fetch" {
                    let start = (it.span.start as usize).min(self.0.len());
                    let line = self.0.as_bytes()[..start].iter().filter(|b| **b == b'\n').count() + 1;
                    self.1.push(FetchCall { line, target: fetch_target(it) });
                }
            }
            walk::walk_call_expression(self, it);
        }
    }
    let mut calls = Calls(source, Vec::new());
    calls.visit_program(&parsed.program);
    Ok(calls.1)
}

/// Hôtes de développement : permis sans être déclarés (RFC 0007).
const DEV_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "10.0.2.2"];

/// `() => …` ou `function () {…}`.
fn is_function(argument: &Argument) -> bool {
    matches!(argument, Argument::ArrowFunctionExpression(_) | Argument::FunctionExpression(_))
}

impl Converter<'_> {
    /// `fetch(adresse, …)` : relève l'hôte d'une adresse écrite en dur.
    fn note_fetch(&mut self, it: &CallExpression) {
        self.note_target(fetch_target(it));
    }

    /// `process.env.NOM` (B-101c5) : lu dans [`ENV_MODULE`], qui porte les valeurs du build
    /// de production du site, comme Next.js les remplace (`publicEnv.NOM`, de type
    /// `string | undefined`, comme `process.env.NOM`). `NODE_ENV` vaut `"production"` ; une
    /// variable du serveur (sans `NEXT_PUBLIC_`) est refusée : elle n'a rien à faire dans
    /// l'app. L'hôte d'une adresse est déclaré pour `fetch` (RFC 0007 § 3.4).
    fn inline_env(&mut self, name: &str, span: oxc_span::Span) {
        let value = if name == "NODE_ENV" {
            Some("production".to_string())
        } else if !name.starts_with("NEXT_PUBLIC_") {
            return self
                .fail(format!("process.env.{name} : variable du serveur (seules les NEXT_PUBLIC_* vont dans l'app)"));
        } else {
            match self.env.get(name) {
                Some(PublicVar { value: Ok(value), .. }) => {
                    match classify_url(value, true) {
                        FetchTarget::Dynamic => {}
                        target => self.note_target(target),
                    }
                    Some(value.clone())
                }
                Some(PublicVar { value: Err(reason), file }) => {
                    return self.fail(format!("{name} ({file}) : {reason}"));
                }
                None => None,
            }
        };
        self.env_used.insert(name.to_string(), value);
        self.edits.push((span.start, span.end, format!("{ENV_BINDING}.{name}")));
    }

    fn note_target(&mut self, target: FetchTarget) {
        match target {
            FetchTarget::Dev => {}
            FetchTarget::Https(host) => {
                self.fetch_hosts.insert(host);
            }
            FetchTarget::Http(host) => {
                self.insecure_hosts.insert(host);
            }
            FetchTarget::Undeclarable { written, reason } => {
                self.rejected_fetch.insert(written, reason);
            }
            FetchTarget::Dynamic => self.dynamic_fetch = true,
        }
    }

    /// Le tableau de dépendances d'un hook : la lecture des états qu'il liste (`a.get(); `).
    /// `None` : un élément qui n'est pas un simple nom.
    fn dependency_reads(&self, deps: &oxc_ast::ast::ArrayExpression) -> Option<String> {
        let mut reads = String::new();
        for element in &deps.elements {
            let oxc_ast::ast::ArrayExpressionElement::Identifier(id) = element else { return None };
            // Une propriété ou une constante ne change pas : le composant ne s'exécute qu'une fois.
            if let Some((_, read)) = self.states.get(id.name.as_str()) {
                reads.push_str(&format!("{}{read}; ", id.name));
            }
        }
        Some(reads)
    }

    /// `useEffect(f, [a])` → `effect(() => { a.get(); untrack(f) })`, nettoyage compris.
    fn convert_effect(&mut self, it: &CallExpression) {
        let [callback, Argument::ArrayExpression(deps)] = it.arguments.as_slice() else {
            return self
                .fail("useEffect sans tableau de dépendances (à chaque rendu : pas d'équivalent en natif)".into());
        };
        let reads = match callback {
            Argument::ArrowFunctionExpression(f) if f.params.items.is_empty() && !f.r#async => {
                self.dependency_reads(deps)
            }
            Argument::FunctionExpression(f) if f.params.items.is_empty() && !f.r#async => self.dependency_reads(deps),
            _ => return self.fail("useEffect sans fonction simple (sans paramètre, pas async)".into()),
        };
        let Some(reads) = reads else {
            return self.fail("useEffect avec une dépendance qui n'est pas un simple nom".into());
        };
        for name in ["effect", "untrack"] {
            self.needed.insert(name);
        }
        // Avant la fin de `untrack(…)`, à la même position : le corps se ferme d'abord.
        if let Argument::ArrowFunctionExpression(f) = callback {
            if !matches!(f.body, oxc_ast::ast::ArrowFunctionBody::FunctionBody(_)) {
                // `() => abonner()` : la valeur rendue, si c'est une fonction, est le nettoyage.
                {
                    let e = f.body.span();
                    self.needed.insert("onCleanup");
                    self.edits.push((e.start, e.start, "{ const __nettoyage = (".into()));
                    self.edits.push((
                        e.end,
                        e.end,
                        "); if (typeof __nettoyage === \"function\") onCleanup(__nettoyage); }".into(),
                    ));
                }
            }
        }
        let callee = it.callee.span();
        self.edits.push((callee.start, callee.end, "effect".into()));
        let span = callback.span();
        self.edits.push((span.start, span.start, format!("() => {{ {reads}untrack(")));
        self.edits.push((span.end, span.end, "); }".into()));
        // Les dépendances disparaissent : les états qu'elles listent sont lus plus haut.
        self.edits.push((span.end, it.span.end - 1, String::new()));
        self.effect_depths.push(self.fn_depth + 1);
        self.visit_argument(callback);
        self.effect_depths.pop();
    }

    /// `const t = useMemo(f, [..])` → `const t = memo(f)`, lu `t()`.
    fn convert_memo(&mut self, it: &VariableDeclarator, call: &CallExpression) {
        let BindingPattern::BindingIdentifier(id) = &it.id else {
            return self.fail("useMemo sans `const x = useMemo(…)`".into());
        };
        let name = id.name.as_str();
        if self.binding_counts.get(name).copied().unwrap_or(0) > 1 {
            return self.fail(format!("{name} est déclaré plusieurs fois"));
        }
        let [callback, Argument::ArrayExpression(_)] = call.arguments.as_slice() else {
            return self.fail("useMemo sans tableau de dépendances".into());
        };
        if !is_function(callback) {
            return self.fail("useMemo sans fonction".into());
        }
        self.bound.insert(name.to_string());
        self.needed.insert("memo");
        let callee = call.callee.span();
        self.edits.push((callee.start, callee.end, "memo".into()));
        let span = callback.span();
        // Les dépendances disparaissent : `memo` suit seul les signaux qu'il lit.
        self.edits.push((span.end, call.span.end - 1, String::new()));
        self.visit_argument(callback);
        self.states.insert(name.to_string(), (self.fn_depth, "()"));
    }

    /// Retire des attributs, avec l'espace qui les précède.
    fn remove_spans(&mut self, spans: &[(u32, u32)]) {
        for &(start, end) in spans {
            let before = &self.src[..start as usize];
            let start = before.trim_end().len() as u32;
            self.edits.push((start, end, String::new()));
        }
    }
}
