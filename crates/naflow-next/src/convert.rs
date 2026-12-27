//! Conversion automatique d'une page Next.js simple en écran `@naflow/ui` (B-101c1).
//!
//! Seules les balises HTML sont converties : conteneurs (`<main>`, `<div>`, `<ul>`…) en
//! `Col`, textes (`<h1>`, `<p>`…) en `Text`, `<a>` en `Link`, `<button>` en `Button`,
//! `<hr>` en `Divider`. Les attributs de style (`className`, `style`…) sont retirés et
//! listés. Une page qui demande plus (hooks de React, `async`, import d'un autre fichier,
//! balise sans équivalent…) n'est pas convertie : la raison est rendue, et `naflow init`
//! garde alors l'écran-ébauche. Le code converti garde la mise en page du site.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    BindingIdentifier, CallExpression, Expression, Function, ImportDeclaration, ImportDeclarationSpecifier,
    JSXAttributeItem, JSXAttributeName, JSXChild, JSXElement, JSXElementName,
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
    /// Les attributs retirés, avec leur nombre (`className` ×3).
    pub dropped: BTreeMap<String, u32>,
    /// Une mise en forme en ligne (`<strong>` dans un `<p>`) a été retirée : un texte natif
    /// n'a qu'un style.
    pub inline_removed: bool,
}

/// Conteneurs : une colonne.
const CONTAINERS: [&str; 14] =
    ["div", "main", "section", "article", "header", "footer", "nav", "aside", "ul", "ol", "li", "form", "figure", "dl"];
/// Textes de bloc.
const TEXTS: [&str; 6] = ["p", "label", "pre", "blockquote", "figcaption", "dd"];
/// Mise en forme en ligne : retirée dans un texte, un texte à elle seule ailleurs.
const INLINE: [&str; 9] = ["span", "strong", "em", "b", "i", "small", "code", "u", "mark"];
/// Attributs gardés : le reste (styles, `id`, `aria-*`…) n'a pas d'équivalent direct.
const KEPT: [&str; 2] = ["key", "onClick"];
/// Ce que `@naflow/ui` fournit pour `next/navigation`.
const NAVIGATION: [&str; 3] = ["useRouter", "useParams", "usePathname"];

/// Convertit le code d'une page (`page.tsx`). `Err` : pourquoi elle reste à réécrire.
pub fn convert_page(source: &str, path: &Path) -> Result<Conversion, String> {
    let source_type = SourceType::from_path(path).unwrap_or_else(|_| SourceType::tsx());
    // Next.js accepte le JSX dans les fichiers `.js`.
    let source_type = if source_type.is_typescript() { source_type } else { source_type.with_jsx(true) };
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        return Err("le fichier ne se lit pas".into());
    }
    let program = parsed.program;
    let mut c = Converter::new(source);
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
    if !import.is_empty() {
        let line = format!("import {{ {} }} from \"@naflow/ui\";\n", import.join(", "));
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
    Ok(Conversion { source: out, dropped: c.dropped, inline_removed: c.inline_removed })
}

struct Converter<'s> {
    src: &'s str,
    edits: Vec<(u32, u32, String)>,
    needed: BTreeSet<&'static str>,
    dropped: BTreeMap<String, u32>,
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
}

impl<'s> Converter<'s> {
    fn new(src: &'s str) -> Self {
        Converter {
            src,
            edits: Vec::new(),
            needed: BTreeSet::new(),
            dropped: BTreeMap::new(),
            inline_removed: false,
            text_depth: 0,
            unwrap_ok: HashSet::new(),
            link: None,
            link_imported: false,
            bound: HashSet::new(),
            error: None,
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
                    *self.dropped.entry(name).or_default() += 1;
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
            other => self.fail(format!("import de « {other} » (fichier non repris)")),
        }
        walk::walk_import_declaration(self, it);
    }

    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        if it.r#async {
            self.fail("fonction async (params est un objet en natif)".into());
        }
        walk::walk_function(self, it, flags);
    }

    fn visit_arrow_function_expression(&mut self, it: &oxc_ast::ast::ArrowFunctionExpression<'a>) {
        if it.r#async {
            self.fail("fonction async".into());
        }
        walk::walk_arrow_function_expression(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if let Expression::Identifier(id) = &it.callee {
            let name = id.name.as_str();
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
                            if let Some(v) = &a.value {
                                self.visit_jsx_attribute_value(v);
                            }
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

impl Converter<'_> {
    /// Retire des attributs, avec l'espace qui les précède.
    fn remove_spans(&mut self, spans: &[(u32, u32)]) {
        for &(start, end) in spans {
            let before = &self.src[..start as usize];
            let start = before.trim_end().len() as u32;
            self.edits.push((start, end, String::new()));
        }
    }
}
