//! Motifs de routes, avec la syntaxe de l'App Router de Next.js, et leur correspondance
//! avec une adresse. Fonctions pures : aucune dépendance à l'interface.

use std::cmp::Ordering;
use std::fmt;

/// Un segment de motif.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Segment {
    /// `produits` : ce texte exactement.
    Static(String),
    /// `[id]` : un segment quelconque.
    Dynamic(String),
    /// `[...slug]` : un segment ou plus.
    CatchAll(String),
    /// `[[...slug]]` : zéro segment ou plus.
    OptionalCatchAll(String),
}

impl Segment {
    /// Rang de spécificité, comme Next.js : le plus petit gagne.
    fn rank(&self) -> u8 {
        match self {
            Segment::Static(_) => 0,
            Segment::Dynamic(_) => 1,
            Segment::CatchAll(_) => 2,
            Segment::OptionalCatchAll(_) => 3,
        }
    }
}

/// Motif de route invalide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternError {
    pub pattern: String,
    pub message: String,
}

impl fmt::Display for PatternError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "route « {} » invalide : {}", self.pattern, self.message)
    }
}

impl std::error::Error for PatternError {}

/// Un motif de route : `/`, `/produits/[id]`, `/docs/[...slug]`, `/(boutique)/panier`.
///
/// Les groupes `(nom)` ne comptent pas dans l'adresse, comme dans Next.js.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    source: String,
    segments: Vec<Segment>,
}

impl Pattern {
    /// Lit un motif. Erreur si un segment est mal formé, si un nom de paramètre est vide,
    /// invalide ou répété, ou si un segment « attrape-tout » n'est pas le dernier.
    pub fn parse(source: &str) -> Result<Pattern, PatternError> {
        let err = |message: String| PatternError { pattern: source.to_string(), message };
        if !source.starts_with('/') {
            return Err(err("une route commence par /".into()));
        }
        let mut segments = Vec::new();
        let mut names: Vec<String> = Vec::new();
        for raw in source.split('/').filter(|s| !s.is_empty()) {
            if raw.starts_with('(') && raw.ends_with(')') && raw.len() > 2 {
                continue; // groupe : invisible dans l'adresse
            }
            if let Some(last) = segments.last() {
                if matches!(last, Segment::CatchAll(_) | Segment::OptionalCatchAll(_)) {
                    return Err(err(format!("« {raw} » après un segment attrape-tout, qui doit être le dernier")));
                }
            }
            let (segment, name) = if let Some(inner) = raw.strip_prefix("[[...").and_then(|r| r.strip_suffix("]]")) {
                (Segment::OptionalCatchAll(inner.to_string()), Some(inner))
            } else if let Some(inner) = raw.strip_prefix("[...").and_then(|r| r.strip_suffix(']')) {
                (Segment::CatchAll(inner.to_string()), Some(inner))
            } else if let Some(inner) = raw.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
                (Segment::Dynamic(inner.to_string()), Some(inner))
            } else if raw.contains(['[', ']', '?', '#']) {
                return Err(err(format!("segment « {raw} » mal formé")));
            } else {
                (Segment::Static(raw.to_string()), None)
            };
            if let Some(name) = name {
                let valid = !name.is_empty()
                    && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')
                    && !name.starts_with(|c: char| c.is_ascii_digit());
                if !valid {
                    return Err(err(format!("nom de paramètre « {name} » invalide (lettres, chiffres, _ ou -)")));
                }
                if names.iter().any(|n| n == name) {
                    return Err(err(format!("paramètre « {name} » répété")));
                }
                names.push(name.to_string());
            }
            segments.push(segment);
        }
        Ok(Pattern { source: source.to_string(), segments })
    }

    /// Nombre de segments comptés dans l'adresse (`/` : 0, `/(groupe)/a/[b]` : 2).
    pub fn depth(&self) -> usize {
        self.segments.len()
    }

    /// Le motif tel qu'écrit.
    pub fn as_str(&self) -> &str {
        &self.source
    }

    /// Les paramètres si `path` correspond à ce motif.
    pub fn matches(&self, path: &str) -> Option<Params> {
        self.match_parts(&split_path(path), false)
    }

    /// Les paramètres si `path` est sous ce motif (`/produits` couvre `/produits` et
    /// `/produits/42`) : c'est la règle d'un layout.
    pub fn matches_prefix(&self, path: &str) -> Option<Params> {
        self.match_parts(&split_path(path), true)
    }

    fn match_parts(&self, parts: &[String], prefix: bool) -> Option<Params> {
        let mut params = Vec::new();
        let mut i = 0;
        for segment in &self.segments {
            match segment {
                Segment::Static(s) => {
                    if parts.get(i) != Some(s) {
                        return None;
                    }
                    i += 1;
                }
                Segment::Dynamic(name) => {
                    params.push((name.clone(), vec![parts.get(i)?.clone()]));
                    i += 1;
                }
                Segment::CatchAll(name) | Segment::OptionalCatchAll(name) => {
                    let rest = parts[i.min(parts.len())..].to_vec();
                    if rest.is_empty() && matches!(segment, Segment::CatchAll(_)) {
                        return None;
                    }
                    i = parts.len();
                    params.push((name.clone(), rest));
                }
            }
        }
        (prefix || i == parts.len()).then_some(Params(params))
    }

    /// Ordre de priorité de Next.js : à chaque niveau, segment fixe, puis `[id]`, puis
    /// `[...slug]`, puis `[[...slug]]`. `Less` : `self` passe avant `other`.
    pub fn priority(&self, other: &Pattern) -> Ordering {
        let ranks = |p: &Pattern| p.segments.iter().map(Segment::rank).collect::<Vec<_>>();
        ranks(self).cmp(&ranks(other))
    }

    /// `true` si les deux motifs acceptent exactement les mêmes adresses
    /// (`/a/[x]` et `/a/[y]`, ou `/(groupe)/a` et `/a`).
    pub fn same_as(&self, other: &Pattern) -> bool {
        self.segments.len() == other.segments.len()
            && self.segments.iter().zip(&other.segments).all(|(a, b)| match (a, b) {
                (Segment::Static(x), Segment::Static(y)) => x == y,
                _ => a.rank() == b.rank(),
            })
    }
}

/// Les paramètres d'une route : `[id]` → `get("id")`, `[...slug]` → `all("slug")`.
/// Les valeurs sont décodées (`%20` → espace) et **ne sont pas fiables** : c'est à
/// l'écran de les valider (elles peuvent venir d'un lien profond).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Params(pub(crate) Vec<(String, Vec<String>)>);

impl Params {
    /// La valeur de `[name]` (ou le premier segment d'un attrape-tout).
    pub fn get(&self, name: &str) -> Option<&str> {
        self.all(name).first().map(String::as_str)
    }

    /// Tous les segments de `[...name]` ou `[[...name]]` (vide si absent).
    pub fn all(&self, name: &str) -> &[String] {
        self.0.iter().find(|(n, _)| n == name).map_or(&[], |(_, v)| v.as_slice())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Chaque paramètre et ses valeurs (une seule pour `[id]`), dans l'ordre du motif.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &[String])> {
        self.0.iter().map(|(n, v)| (n.as_str(), v.as_slice()))
    }
}

/// `/produits/42/?tri=prix#haut` → `["produits", "42"]`, segments décodés.
pub fn split_path(path: &str) -> Vec<String> {
    let path = path.split(['?', '#']).next().unwrap_or("");
    path.split('/').filter(|s| !s.is_empty()).map(percent_decode).collect()
}

/// L'adresse normalisée : `/produits/42` (sans requête, ancre ni `/` final).
pub fn normalize(path: &str) -> String {
    let path = path.split(['?', '#']).next().unwrap_or("");
    let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    format!("/{}", parts.join("/"))
}

/// Décode `%XX` (UTF-8) ; une séquence invalide est gardée telle quelle.
fn percent_decode(segment: &str) -> String {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| segment.to_string())
}
