//! Résolution des imports d'un projet Next.js vers ses fichiers : chemins relatifs, alias
//! de `tsconfig.json` (ou `jsconfig.json`, `paths` et `baseUrl`, `extends` suivi) et
//! paquets d'un monorepo (espaces de travail npm ou Yarn).
//!
//! Sans `paths` déclarés, l'alias `@/` de `create-next-app` est supposé (racine, puis `src/`).

use std::path::{Component, Path, PathBuf};

use crate::EXTENSIONS;

/// Un alias de `paths` : `"~/*": ["./src/*"]` ou `"@lib": ["./lib/index.ts"]`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Alias {
    /// Avant l'étoile (ou le motif entier sans étoile).
    prefix: String,
    /// Après l'étoile (vide sans étoile).
    suffix: String,
    wildcard: bool,
    /// Cibles absolues, avec `*` à remplacer.
    targets: Vec<String>,
}

/// Résout les imports d'un projet.
#[derive(Debug, Clone)]
pub(crate) struct Resolver {
    aliases: Vec<Alias>,
    /// Paquets du monorepo : nom (`@acme/ui`) et dossier.
    packages: Vec<(String, PathBuf)>,
}

impl Resolver {
    pub(crate) fn new(project: &Path) -> Self {
        let aliases = ["tsconfig.json", "jsconfig.json"]
            .iter()
            .map(|name| project.join(name))
            .find(|p| p.is_file())
            .and_then(|config| aliases_from(&config, 0))
            .unwrap_or_else(|| {
                // Convention de create-next-app : `@/x` à la racine du projet ou dans `src/`.
                vec![Alias {
                    prefix: "@/".into(),
                    suffix: String::new(),
                    wildcard: true,
                    targets: vec![format!("{}/*", project.display()), format!("{}/*", project.join("src").display())],
                }]
            });
        Resolver { aliases, packages: workspace_packages(project) }
    }

    /// Le fichier du projet (ou du monorepo) importé par `spec` depuis `from`, s'il y en a un.
    pub(crate) fn resolve(&self, from: &Path, spec: &str) -> Option<PathBuf> {
        if spec == "." || spec.starts_with("./") || spec.starts_with("../") {
            return file_for(&from.parent()?.join(spec));
        }
        for alias in &self.aliases {
            let matched = if alias.wildcard {
                spec.strip_prefix(alias.prefix.as_str())
                    .and_then(|rest| rest.strip_suffix(alias.suffix.as_str()))
                    .map(str::to_string)
            } else {
                (spec == alias.prefix).then(String::new)
            };
            if let Some(star) = matched {
                if let Some(file) = alias.targets.iter().find_map(|t| file_for(Path::new(&t.replace('*', &star)))) {
                    return Some(file);
                }
            }
        }
        for (name, dir) in &self.packages {
            if spec == name {
                return package_entry(dir);
            }
            if let Some(sub) = spec.strip_prefix(name.as_str()).and_then(|r| r.strip_prefix('/')) {
                return file_for(&dir.join(sub));
            }
        }
        None
    }
}

/// Le fichier désigné par `base` : `base` lui-même, `base.tsx`…, ou `base/index.tsx`….
fn file_for(base: &Path) -> Option<PathBuf> {
    if base.is_file() && EXTENSIONS.iter().any(|e| base.extension().is_some_and(|x| x == *e)) {
        return Some(normalize(base));
    }
    for ext in EXTENSIONS {
        let with_ext = PathBuf::from(format!("{}.{ext}", base.display()));
        if with_ext.is_file() {
            return Some(normalize(&with_ext));
        }
    }
    EXTENSIONS.iter().map(|ext| base.join(format!("index.{ext}"))).find(|p| p.is_file()).map(|p| normalize(&p))
}

/// Les alias d'un fichier de configuration TypeScript (`extends` suivi, 5 niveaux au plus).
fn aliases_from(config: &Path, depth: usize) -> Option<Vec<Alias>> {
    if depth > 5 {
        return None;
    }
    let text = std::fs::read_to_string(config).ok()?;
    let json: serde_json::Value = serde_json::from_str(&strip_jsonc(&text)).ok()?;
    let dir = config.parent()?;
    let options = json.get("compilerOptions");
    if let Some(paths) = options.and_then(|o| o.get("paths")).and_then(|p| p.as_object()) {
        let base = match options.and_then(|o| o.get("baseUrl")).and_then(|b| b.as_str()) {
            Some(base_url) => dir.join(base_url),
            None => dir.to_path_buf(),
        };
        let mut aliases: Vec<Alias> = paths
            .iter()
            .map(|(pattern, targets)| {
                let (prefix, suffix, wildcard) = match pattern.split_once('*') {
                    Some((p, s)) => (p.to_string(), s.to_string(), true),
                    None => (pattern.clone(), String::new(), false),
                };
                let targets = targets
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|t| t.as_str())
                    .map(|t| base.join(t).display().to_string())
                    .collect();
                Alias { prefix, suffix, wildcard, targets }
            })
            .collect();
        // Le motif le plus précis d'abord (comme TypeScript).
        aliases.sort_by_key(|a| std::cmp::Reverse(a.prefix.len()));
        return Some(aliases);
    }
    let parent = json.get("extends").and_then(|e| e.as_str())?;
    if !(parent.starts_with("./") || parent.starts_with("../")) {
        return None; // Configuration d'un paquet npm (`@tsconfig/next`) : pas d'alias du projet.
    }
    // `./tsconfig.base` désigne `./tsconfig.base.json` : `.json` est ajouté si besoin.
    let path = dir.join(parent);
    let path = if path.is_file() { path } else { PathBuf::from(format!("{}.json", path.display())) };
    aliases_from(&path, depth + 1)
}

/// JSON avec commentaires (`//`, `/* */`) et virgules finales, comme `tsconfig.json`.
pub(crate) fn strip_jsonc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut in_string = false;
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            if c == '\\' {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match (c, chars.peek()) {
            ('"', _) => {
                in_string = true;
                out.push(c);
            }
            ('/', Some('/')) => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            ('/', Some('*')) => {
                chars.next();
                let mut previous = ' ';
                for c in chars.by_ref() {
                    if previous == '*' && c == '/' {
                        break;
                    }
                    previous = c;
                }
            }
            _ => out.push(c),
        }
    }
    // Virgules finales : `,` suivie seulement d'espaces avant `}` ou `]`.
    let mut cleaned = String::with_capacity(out.len());
    let bytes: Vec<char> = out.chars().collect();
    let mut in_string = false;
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if in_string {
            cleaned.push(c);
            if c == '\\' && i + 1 < bytes.len() {
                cleaned.push(bytes[i + 1]);
                i += 1;
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
            cleaned.push(c);
        } else if c == ',' {
            let next = bytes[i + 1..].iter().find(|c| !c.is_whitespace());
            if !matches!(next, Some('}') | Some(']')) {
                cleaned.push(c);
            }
        } else {
            cleaned.push(c);
        }
        i += 1;
    }
    cleaned
}

/// Les paquets des espaces de travail du monorepo qui contient `project` (le premier
/// `package.json` avec `workspaces`, en remontant de 6 dossiers au plus).
fn workspace_packages(project: &Path) -> Vec<(String, PathBuf)> {
    let mut dir = Some(project);
    for _ in 0..6 {
        let Some(current) = dir else { break };
        let manifest = current.join("package.json");
        if let Some(json) = read_json(&manifest) {
            let patterns: Vec<String> = json
                .get("workspaces")
                .and_then(|w| w.as_array().or_else(|| w.get("packages").and_then(|p| p.as_array())))
                .into_iter()
                .flatten()
                .filter_map(|p| p.as_str().map(str::to_string))
                .collect();
            if !patterns.is_empty() {
                let mut packages = Vec::new();
                for pattern in patterns {
                    for package_dir in expand(current, &pattern) {
                        let name = read_json(&package_dir.join("package.json"))
                            .and_then(|p| p.get("name").and_then(|n| n.as_str()).map(str::to_string));
                        if let Some(name) = name {
                            packages.push((name, package_dir));
                        }
                    }
                }
                // Le nom le plus long d'abord (`@acme/ui-kit` avant `@acme/ui`).
                packages.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
                return packages;
            }
        }
        dir = current.parent();
    }
    Vec::new()
}

fn read_json(path: &Path) -> Option<serde_json::Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// `packages/ui` → ce dossier ; `packages/*` → ses sous-dossiers. Les motifs sortant du
/// monorepo sont ignorés.
fn expand(root: &Path, pattern: &str) -> Vec<PathBuf> {
    let pattern = pattern.trim_start_matches("./");
    if pattern.split('/').any(|c| c == "..") || Path::new(pattern).is_absolute() {
        return Vec::new();
    }
    match pattern.strip_suffix("/*") {
        Some(parent) if !parent.contains('*') => {
            let mut dirs: Vec<PathBuf> = std::fs::read_dir(root.join(parent))
                .into_iter()
                .flatten()
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            dirs.sort();
            dirs
        }
        _ if !pattern.contains('*') => vec![root.join(pattern)],
        _ => Vec::new(),
    }
}

/// Le fichier d'entrée d'un paquet du monorepo : `exports["."]`, `module`, `main`, sinon
/// `index` ou `src/index`. Un point d'entrée compilé absent (`dist/`) est ignoré.
fn package_entry(dir: &Path) -> Option<PathBuf> {
    let manifest = read_json(&dir.join("package.json"));
    let mut declared = Vec::new();
    if let Some(m) = &manifest {
        let exports = m.get("exports");
        let dot = exports.and_then(|e| e.get(".")).or(exports.filter(|e| e.is_string()));
        match dot {
            Some(serde_json::Value::String(s)) => declared.push(s.clone()),
            Some(conditions) => {
                for key in ["source", "import", "default", "require", "types"] {
                    if let Some(s) = conditions.get(key).and_then(|v| v.as_str()) {
                        declared.push(s.to_string());
                    }
                }
            }
            None => {}
        }
        for key in ["source", "module", "main"] {
            if let Some(s) = m.get(key).and_then(|v| v.as_str()) {
                declared.push(s.to_string());
            }
        }
    }
    declared
        .iter()
        .find_map(|entry| file_for(&dir.join(entry)))
        .or_else(|| file_for(&dir.join("index")))
        .or_else(|| file_for(&dir.join("src/index")))
}

/// Retire les `.` et `..` d'un chemin, sans toucher au disque.
pub(crate) fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// Chemin de `path` vu depuis `base` (`../packages/ui/x.tsx` hors du projet).
pub(crate) fn relative_to(base: &Path, path: &Path) -> PathBuf {
    if let Ok(inside) = path.strip_prefix(base) {
        return inside.to_path_buf();
    }
    let (base, path) = (normalize(base), normalize(path));
    let base: Vec<Component> = base.components().collect();
    let target: Vec<Component> = path.components().collect();
    let common = base.iter().zip(&target).take_while(|(a, b)| a == b).count();
    if common == 0 {
        return path.to_path_buf();
    }
    let mut out = PathBuf::new();
    for _ in common..base.len() {
        out.push("..");
    }
    for c in &target[common..] {
        out.push(c);
    }
    out
}
