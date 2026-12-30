//! `naflow init <url>` : ajouter l'app mobile à un dépôt web existant (RFC 0003, B-014b).
//!
//! Le code web ne change pas. On ajoute à côté :
//! - `mobile/` : une coque web Naflow qui affiche le site déployé ;
//! - `.github/workflows/naflow-android.yml` : un APK à chaque push (action Naflow).

use std::path::{Path, PathBuf};

use crate::new::ANDROID_WORKFLOW;
use crate::CliError;

/// Dossier de l'app mobile, à la racine du dépôt.
pub const MOBILE_DIR: &str = "mobile";
/// Dossier où `naflow init --natif` prépare l'app avant de la renommer en [`MOBILE_DIR`] :
/// une erreur ne laisse pas d'app à moitié créée (B-106d1b).
pub const MOBILE_STAGING_DIR: &str = ".naflow-init-mobile";
/// Workflow ajouté à la racine du dépôt.
pub const WORKFLOW_PATH: &str = ".github/workflows/naflow-android.yml";

/// Ce que le dépôt contient côté web.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct WebRepo {
    /// Dossier de l'app Next.js, relatif au dépôt (vide : la racine), si elle existe.
    pub next_app: Option<PathBuf>,
}

/// Vérifie que `root` est un projet web (un `package.json`) et y cherche l'app Next.js : à la
/// racine, ou dans un des espaces de travail npm (`"workspaces": ["apps/*"]`).
pub fn detect(root: &Path) -> Result<WebRepo, CliError> {
    let manifest = root.join("package.json");
    let text = std::fs::read_to_string(&manifest).map_err(|_| {
        CliError::new(format!(
            "pas de package.json dans {} : lance `naflow init` à la racine du dépôt du site \
             (ou `naflow web <url>` pour un site sans dépôt)",
            root.display()
        ))
    })?;
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| CliError::new(format!("{} illisible : {e}", manifest.display())))?;
    if uses_next(&json) {
        return Ok(WebRepo { next_app: Some(PathBuf::new()) });
    }
    // `workspaces` : un tableau, ou `{ "packages": [...] }` (Yarn).
    let patterns = json
        .get("workspaces")
        .and_then(|w| w.as_array().or_else(|| w.get("packages").and_then(|p| p.as_array())))
        .into_iter()
        .flatten()
        .filter_map(|p| p.as_str());
    for pattern in patterns {
        for dir in expand(root, pattern) {
            let package = std::fs::read_to_string(root.join(&dir).join("package.json")).ok();
            let package = package.and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
            if package.is_some_and(|p| uses_next(&p)) {
                return Ok(WebRepo { next_app: Some(dir) });
            }
        }
    }
    Ok(WebRepo::default())
}

fn uses_next(package: &serde_json::Value) -> bool {
    ["dependencies", "devDependencies"].iter().any(|k| package.get(k).and_then(|d| d.get("next")).is_some())
}

/// `apps/web` → `[apps/web]` ; `apps/*` → les sous-dossiers de `apps`, triés. Les motifs
/// sortant du dépôt sont ignorés.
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
                .filter(|e| e.path().is_dir())
                .map(|e| Path::new(parent).join(e.file_name()))
                .collect();
            dirs.sort();
            dirs
        }
        _ if !pattern.contains('*') => vec![PathBuf::from(pattern)],
        _ => Vec::new(),
    }
}

/// Le workflow de la racine du dépôt : celui de `naflow new`, pour le dossier `mobile/`.
/// Avec l'app Next.js `next` (relative au dépôt), l'action ajoute aussi le rapport de
/// `naflow analyser` au résumé du job.
pub fn workflow(next: Option<&Path>) -> String {
    let next = match next {
        Some(dir) if dir.as_os_str().is_empty() => "\n          next: .".to_string(),
        Some(dir) => {
            let parts: Vec<_> = dir.components().map(|c| c.as_os_str().to_string_lossy()).collect();
            format!("\n          next: {}", parts.join("/"))
        }
        None => String::new(),
    };
    ANDROID_WORKFLOW.replacen(
        "        with:\n          keystore-base64:",
        &format!("        with:\n          project: {MOBILE_DIR}{next}\n          keystore-base64:"),
        1,
    )
}

/// Résultat de [`write_workflow`].
#[derive(Debug, PartialEq, Eq)]
pub enum Workflow {
    Written(PathBuf),
    /// Un fichier du même nom existait : il n'est pas touché.
    Kept(PathBuf),
}

/// Écrit le workflow à la racine du dépôt, sans jamais écraser un fichier existant.
pub fn write_workflow(root: &Path, next: Option<&Path>) -> Result<Workflow, CliError> {
    let path = root.join(WORKFLOW_PATH);
    if path.exists() {
        return Ok(Workflow::Kept(PathBuf::from(WORKFLOW_PATH)));
    }
    let parent = path.parent().expect("chemin du workflow avec un dossier");
    std::fs::create_dir_all(parent)
        .map_err(|e| CliError::new(format!("création de {} impossible : {e}", parent.display())))?;
    std::fs::write(&path, workflow(next))
        .map_err(|e| CliError::new(format!("écriture de {} impossible : {e}", path.display())))?;
    Ok(Workflow::Written(PathBuf::from(WORKFLOW_PATH)))
}

/// Chaîne JavaScript entre guillemets (un nom de route peut contenir `"` ou `\\`).
fn js(text: &str) -> String {
    serde_json::to_string(text).expect("chaîne JSON")
}

/// Texte venu du dépôt analysé (nom de fichier ou de dossier, import, adresse), rendu sûr
/// pour un commentaire `//` : un saut de ligne en sortirait et injecterait du code dans le
/// fichier généré (B-102). Les caractères de contrôle, les fins de ligne de JavaScript
/// (U+2028, U+2029) et les marques bidirectionnelles (« Trojan Source ») sont écrits `\u{…}`.
fn comment_safe(text: &str) -> String {
    // Même règle que l'affichage (B-104) : contrôle, fins de ligne, marques bidirectionnelles.
    naflow_next::display_safe(text)
}

/// Début d'un écran converti (B-101c1).
pub const CONVERTED: &str = "// Écran natif de";

/// Les fichiers de `naflow init --natif`, et les avertissements à afficher.
pub struct NativeScreens {
    /// Chemin relatif à l'app mobile, contenu.
    pub files: Vec<(PathBuf, String)>,
    /// Une ligne par écran converti qui a perdu un comportement (B-105a), sûre pour le
    /// terminal.
    pub warnings: Vec<String>,
    /// Hôtes des `fetch` écrits en dur dans le code converti (B-106d1), à déclarer dans
    /// `naflow.toml` : seulement ceux que `naflow check` accepte (B-106d1b).
    pub fetch_hosts: std::collections::BTreeSet<String>,
}

/// `className ×3, id`, sûr pour un commentaire.
fn attribute_list(list: &std::collections::BTreeMap<String, u32>) -> String {
    let names: Vec<String> = list
        .iter()
        .map(|(name, n)| if *n > 1 { format!("{} ×{n}", comment_safe(name)) } else { comment_safe(name) })
        .collect();
    names.join(", ")
}

/// L'écran d'une page convertie (B-101c1) : un en-tête qui dit d'où il vient et ce qui a
/// été retiré, puis le code converti.
fn converted_screen(path: &str, source: &str, c: &naflow_next::Conversion) -> String {
    let head = format!(
        "{CONVERTED} « {} », converti par `naflow init --natif` depuis {}.\n\
         // Balises HTML remplacées par les composants de @naflow/ui : vérifie le rendu.\n",
        comment_safe(path),
        comment_safe(source)
    );
    head + &conversion_notes(c) + "\n" + &c.source
}

/// Un fichier du site importé par un écran (B-101c3), converti.
fn converted_module(origin: &str, c: &naflow_next::Conversion) -> String {
    let head = format!(
        "// Repris du site ({}) par `naflow init --natif`, importé par un écran converti.\n",
        comment_safe(origin)
    );
    head + &conversion_notes(c) + "\n" + &c.source
}

/// Ce que la conversion a retiré : styles, comportements, mise en forme en ligne.
fn conversion_notes(c: &naflow_next::Conversion) -> String {
    let mut head = String::new();
    if !c.dropped.is_empty() {
        head.push_str(&format!(
            "// Attributs de style retirés (ils se refont avec bg, padding, color… de @naflow/ui) : {}.\n",
            attribute_list(&c.dropped)
        ));
    }
    if !c.lost.is_empty() {
        head.push_str(&format!(
            "// ⚠️ Comportements perdus, à réécrire (l'écran ne fait plus ce que faisait la page) : {}.\n",
            attribute_list(&c.lost)
        ));
    }
    if c.inline_removed {
        head.push_str("// Mise en forme en ligne (<strong>, <em>…) retirée : un texte natif a un seul style.\n");
    }
    if !c.env_used.is_empty() {
        let list: Vec<String> = c
            .env_used
            .iter()
            .map(|(name, value)| match value {
                Some(_) => comment_safe(name),
                None => format!("{} (définie dans aucun fichier : undefined)", comment_safe(name)),
            })
            .collect();
        head.push_str(&format!(
            "// Variables process.env lues dans {}.ts (valeurs du build de production du site) : {}.\n",
            naflow_next::ENV_MODULE,
            list.join(", ")
        ));
    }
    let rejected = undeclarable_hosts(c);
    if !rejected.is_empty() {
        let list: Vec<String> =
            rejected.iter().map(|(host, why)| format!("{} ({})", comment_safe(host), comment_safe(why))).collect();
        head.push_str(&format!(
            "// ⚠️ fetch vers des hôtes non déclarables, donc refusés à l'exécution : {}.\n",
            list.join(", ")
        ));
    }
    head
}

/// Les hôtes de `fetch` qui ne peuvent pas aller dans `naflow.toml` (B-106d1b) : ceux que la
/// conversion a écartés (une IP, une adresse mal formée), et ceux que `naflow check`
/// refuserait (un nom sans point, un caractère interdit). Hôte tel qu'écrit, raison.
fn undeclarable_hosts(c: &naflow_next::Conversion) -> Vec<(String, String)> {
    let mut list: Vec<(String, String)> = c.rejected_fetch.iter().map(|(h, r)| (h.clone(), r.clone())).collect();
    for host in &c.fetch_hosts {
        if let Some(problem) = naflow_config::fetch_host_problem(host) {
            list.push((host.clone(), problem));
        }
    }
    list
}

/// Les hôtes de `fetch` à déclarer : ceux que `naflow check` acceptera.
fn declarable_hosts(c: &naflow_next::Conversion) -> impl Iterator<Item = &String> {
    c.fetch_hosts.iter().filter(|h| naflow_config::fetch_host_problem(h).is_none())
}

/// `naflow init --natif` (B-101b) : les écrans natifs de l'app, un par route embarquée du
/// site Next.js (`app/<route>/page.tsx`, comme le site), et le layout qui les relie.
/// Une page simple (balises HTML et texte, B-101c1) est convertie
/// ([`naflow_next::convert_route`]), avec les fichiers du dépôt qu'elle importe, repris
/// dans `site/` (B-101c3). Les autres écrans sont des ébauches : ils nomment le fichier
/// d'origine, la raison, et listent en commentaire ce qu'il faut y réécrire
/// (`naflow analyser --natif`). `site` : le dossier de l'app Next.js. Les routes connectées
/// et les routes API restent sur le site. `next_dir` : l'app Next.js, relative au dépôt (`apps/web`).
pub fn native_screens(report: &naflow_next::Report, next_dir: &str, display: &str, site: &Path) -> NativeScreens {
    use naflow_next::Verdict;
    let prefix = if next_dir.is_empty() { String::new() } else { format!("{next_dir}/") };
    let embedded: Vec<&naflow_next::Route> = report.routes.iter().filter(|r| r.verdict == Verdict::Embarquee).collect();
    let mut files = Vec::new();
    let mut warnings = Vec::new();
    let mut fetch_hosts = std::collections::BTreeSet::new();
    // Les variables `process.env` des écrans convertis, pour `public-env.ts` (B-101c5).
    let mut env_used = std::collections::BTreeMap::new();
    // Les layouts du site servent à toutes leurs pages : leurs réécritures vont dans le layout
    // natif, une seule fois.
    let is_layout = |r: &naflow_next::RewriteAt| r.file.file_stem().is_some_and(|s| s == "layout");
    let line = |r: &naflow_next::RewriteAt| {
        let count = if r.count > 1 { format!(" ×{}", r.count) } else { String::new() };
        let file = format!("{prefix}{}", r.file.display().to_string().replace('\\', "/"));
        format!(
            "//   - {}:{} : {}{count} → {}\n",
            comment_safe(&file),
            r.line,
            comment_safe(&r.rewrite.to_string()),
            r.suggestion()
        )
    };
    let mut layout_todo: Vec<String> = Vec::new();
    for r in embedded.iter().flat_map(|route| &route.native).filter(|r| is_layout(r)) {
        let l = line(r);
        if !layout_todo.contains(&l) {
            layout_todo.push(l);
        }
    }
    for route in &embedded {
        let source = format!("{prefix}{}", route.file.display().to_string().replace('\\', "/"));
        let dir = route.path.trim_start_matches('/');
        let file =
            if dir.is_empty() { PathBuf::from("app/page.tsx") } else { Path::new("app").join(dir).join("page.tsx") };
        let reason = match naflow_next::convert_route(site, &route.file, &file) {
            Ok(r) => {
                let mut lost = |c: &naflow_next::Conversion, place: &str| {
                    if !c.lost.is_empty() {
                        let names: Vec<&str> = c.lost.keys().map(String::as_str).collect();
                        warnings.push(format!(
                            "{place} : comportements perdus ({})",
                            naflow_next::display_safe(&names.join(", "))
                        ));
                    }
                };
                lost(&r.page, &naflow_next::display_safe(&route.path));
                for (target, origin, c) in &r.modules {
                    // Un fichier partagé par plusieurs écrans n'est écrit qu'une fois.
                    if files.iter().any(|(f, _)| f == target) {
                        continue;
                    }
                    let origin = origin.display().to_string().replace('\\', "/");
                    lost(c, &naflow_next::display_safe(&origin));
                    files.push((target.clone(), converted_module(&origin, c)));
                }
                // fetch (RFC 0007) : hôtes à déclarer, adresses en clair ou construites.
                let shown_route = naflow_next::display_safe(&route.path);
                for c in std::iter::once(&r.page).chain(r.modules.iter().map(|(_, _, c)| c)) {
                    env_used.extend(c.env_used.iter().map(|(n, v)| (n.clone(), v.clone())));
                    fetch_hosts.extend(declarable_hosts(c).cloned());
                    for (host, why) in undeclarable_hosts(c) {
                        warnings.push(format!(
                            "{shown_route} : fetch vers « {} », hôte non déclarable, refusé à l'exécution ({})",
                            naflow_next::display_safe(&host),
                            naflow_next::display_safe(&why)
                        ));
                    }
                    for host in &c.insecure_hosts {
                        warnings.push(format!(
                            "{shown_route} : fetch en http:// vers {} (refusé en publication : passe en https)",
                            naflow_next::display_safe(host)
                        ));
                    }
                }
                let missing: std::collections::BTreeSet<&String> = std::iter::once(&r.page)
                    .chain(r.modules.iter().map(|(_, _, c)| c))
                    .flat_map(|c| c.env_used.iter().filter(|(_, v)| v.is_none()).map(|(n, _)| n))
                    .collect();
                for name in missing {
                    warnings.push(format!(
                        "{shown_route} : {} n'est définie dans aucun fichier .env du site (elle vaut undefined)",
                        naflow_next::display_safe(name)
                    ));
                }
                if std::iter::once(&r.page).chain(r.modules.iter().map(|(_, _, c)| c)).any(|c| c.dynamic_fetch) {
                    warnings.push(format!(
                        "{shown_route} : adresse de fetch construite à l'exécution ou relative au site (déclare son hôte dans mobile/naflow.toml)"
                    ));
                }
                files.push((file, converted_screen(&route.path, &source, &r.page)));
                continue;
            }
            Err(reason) => reason,
        };
        let dynamic = route.path.contains('[');
        let mut todo: String = route.native.iter().filter(|r| !is_layout(r)).map(line).collect();
        if todo.is_empty() {
            todo.push_str("//   (rien de signalé : recopie le contenu de la page)\n");
        }
        let (import, signature, params) = if dynamic {
            (
                "import { Col, Text, type PageProps } from \"@naflow/ui\";",
                "export default function Ecran({ params }: PageProps)",
                "      <Text>{`Paramètres : ${JSON.stringify(params)}`}</Text>\n",
            )
        } else {
            ("import { Col, Text } from \"@naflow/ui\";", "export default function Ecran()", "")
        };
        let content = format!(
            "{import}\n\n\
             // Écran natif de « {path} », créé par `naflow init --natif` depuis {source}.\n\
             // Conversion automatique impossible : {reason}.\n\
             // À compléter : le site reste la référence. À réécrire depuis le site\n\
             // (`naflow analyser {next} --natif`) :\n\
             {todo}\
             {signature} {{\n  return (\n    <Col gap={{12}}>\n      <Text size={{22}} bold>\n        {{{path_js}}}\n      </Text>\n\
             {params}      <Text>{{{todo_js}}}</Text>\n    </Col>\n  );\n}}\n",
            path = comment_safe(&route.path),
            source = comment_safe(&source),
            next = comment_safe(if next_dir.is_empty() { "." } else { next_dir }),
            reason = comment_safe(&reason),
            path_js = js(&route.path),
            todo_js = js(&format!("À compléter depuis {source}")),
        );
        files.push((file, content));
    }
    // L'écran d'accueil est obligatoire : si `/` reste sur le site, une ébauche le remplace.
    if !embedded.iter().any(|r| r.path == "/") {
        files.push((
            PathBuf::from("app/page.tsx"),
            "import { Text } from \"@naflow/ui\";\n\n// Écran d'accueil : la page « / » du site reste connectée au serveur (voir\n// `naflow analyser`). À écrire en natif.\nexport default function Accueil() {\n  return <Text>Accueil</Text>;\n}\n".to_string(),
        ));
    }
    let links: String = embedded
        .iter()
        .filter(|r| !r.path.contains('['))
        .map(|r| {
            let label = r.path.rsplit('/').find(|s| !s.is_empty()).unwrap_or("Accueil");
            format!("        <Link href={{{}}}>{{{}}}</Link>\n", js(&r.path), js(label))
        })
        .collect();
    let elsewhere: Vec<&str> =
        report.routes.iter().filter(|r| r.verdict != Verdict::Embarquee).map(|r| r.path.as_str()).collect();
    let elsewhere = if elsewhere.is_empty() {
        String::new()
    } else {
        format!(
            "// Restent sur le site (connectées au serveur ou routes API) : {}.\n",
            comment_safe(&elsewhere.join(", "))
        )
    };
    files.push((
        PathBuf::from("app/layout.tsx"),
        format!(
            "import {{ Col, Row, Text, type LayoutProps }} from \"@naflow/ui\";\nimport Link from \"next/link\";\n\n\
             // Cadre commun aux écrans natifs, créé par `naflow init --natif`. Le layout du site\n\
             // est à reporter ici ; à y réécrire :\n{layout_todo}{elsewhere}\
             export default function Layout({{ children }}: LayoutProps) {{\n  return (\n    <Col fill padding={{24}} gap={{16}}>\n\
             \x20     <Text size={{26}} bold>\n        {{{title}}}\n      </Text>\n      <Row gap={{12}} wrap>\n{links}      </Row>\n\
             \x20     {{children}}\n    </Col>\n  );\n}}\n",
            title = js(display),
            layout_todo = if layout_todo.is_empty() {
                "//   (rien de signalé)\n".to_string()
            } else {
                layout_todo.concat()
            },
        ),
    ));
    if !env_used.is_empty() {
        files.push((PathBuf::from(format!("{}.ts", naflow_next::ENV_MODULE)), naflow_next::env_module(&env_used)));
    }
    NativeScreens { files, warnings, fetch_hosts }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn depot(nom: &str, fichiers: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("naflow-init-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (chemin, contenu) in fichiers {
            let chemin = dir.join(chemin);
            std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
            std::fs::write(chemin, contenu).unwrap();
        }
        dir
    }

    #[test]
    fn next_a_la_racine_ou_dans_un_espace_de_travail() {
        let racine = depot("racine", &[("package.json", r#"{"dependencies": {"next": "16.5.3"}}"#)]);
        assert_eq!(detect(&racine).unwrap().next_app, Some(PathBuf::new()));
        std::fs::remove_dir_all(&racine).unwrap();

        let mono = depot(
            "mono",
            &[
                ("package.json", r#"{"workspaces": ["apps/*", "../hors-depot"]}"#),
                ("apps/api/package.json", r#"{"dependencies": {"@nestjs/core": "12"}}"#),
                ("apps/web/package.json", r#"{"devDependencies": {"next": "16"}}"#),
            ],
        );
        assert_eq!(detect(&mono).unwrap().next_app, Some(PathBuf::from("apps/web")));
        std::fs::remove_dir_all(&mono).unwrap();

        let yarn = depot(
            "yarn",
            &[
                ("package.json", r#"{"workspaces": {"packages": ["site"]}}"#),
                ("site/package.json", r#"{"dependencies": {"next": "15"}}"#),
            ],
        );
        assert_eq!(detect(&yarn).unwrap().next_app, Some(PathBuf::from("site")));
        std::fs::remove_dir_all(&yarn).unwrap();

        let vite = depot("vite", &[("package.json", r#"{"dependencies": {"vite": "7"}}"#)]);
        assert_eq!(detect(&vite).unwrap(), WebRepo::default());
        std::fs::remove_dir_all(&vite).unwrap();
    }

    #[test]
    fn projet_de_reference_et_erreurs() {
        let exemple = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/next-nest");
        assert_eq!(detect(&exemple).unwrap().next_app, Some(PathBuf::from("apps/web")));

        let vide = depot("vide", &[("README.md", "")]);
        assert!(detect(&vide).unwrap_err().to_string().contains("pas de package.json"));
        std::fs::write(vide.join("package.json"), "{ pas du json").unwrap();
        assert!(detect(&vide).unwrap_err().to_string().contains("illisible"));
        std::fs::remove_dir_all(&vide).unwrap();
    }

    #[test]
    fn workflow_pour_le_dossier_mobile_jamais_ecrase() {
        let w = workflow(None);
        assert!(w.contains("          project: mobile\n          keystore-base64:"), "{w}");
        assert!(w.contains("persist-credentials: false") && w.contains("contents: read"));
        assert!(!w.contains("next:"), "{w}");
        // App Next.js : son rapport va dans le résumé du job.
        let w = workflow(Some(Path::new("apps/web")));
        assert!(w.contains("          project: mobile\n          next: apps/web\n          keystore-base64:"), "{w}");
        assert!(workflow(Some(Path::new(""))).contains("          next: .\n"));
        let dir = depot("workflow", &[]);
        assert_eq!(write_workflow(&dir, None).unwrap(), Workflow::Written(PathBuf::from(WORKFLOW_PATH)));
        std::fs::write(dir.join(WORKFLOW_PATH), "# à moi").unwrap();
        assert_eq!(write_workflow(&dir, None).unwrap(), Workflow::Kept(PathBuf::from(WORKFLOW_PATH)));
        assert_eq!(std::fs::read_to_string(dir.join(WORKFLOW_PATH)).unwrap(), "# à moi");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
