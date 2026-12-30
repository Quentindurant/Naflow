//! `naflow check` sur les adresses de `fetch` écrites en dur dans le code TypeScript de
//! l'app (B-106d2, RFC 0007 § 3.4) : un hôte non déclaré dans `naflow.toml`, du `http://`
//! hors développement ou un hôte qui ne peut pas se déclarer sont signalés avant le build.
//! Une adresse construite à l'exécution n'est pas vérifiable : la politique la juge alors.

use std::path::{Path, PathBuf};

use naflow_next::FetchTarget;

/// Ce que `naflow check` a trouvé dans le code de l'app.
#[derive(Debug, Default)]
pub struct FetchReport {
    /// Une ligne par adresse refusée (`app/page.tsx:3 : …`), sûre pour le terminal.
    pub refused: Vec<String>,
    /// Adresses en dur acceptées (hôte déclaré, ou de développement).
    pub checked: usize,
    /// Adresses construites à l'exécution : vérifiées par la politique, pas ici.
    pub dynamic: usize,
    /// Fichiers qui ne se lisent pas (le bundle les signalera).
    pub unreadable: Vec<String>,
}

/// Les extensions du code de l'app (les déclarations `.d.ts` n'ont pas d'appel).
const SOURCES: [&str; 8] = ["ts", "tsx", "js", "jsx", "mjs", "cjs", "mts", "cts"];

/// Vérifie les `fetch` des fichiers du projet, hors `node_modules`, `target` et dossiers
/// cachés (dont `.naflow`, généré). `declared` : les hôtes de `[modules] fetch`.
pub fn check_fetch(project: &Path, declared: &[String]) -> FetchReport {
    let mut files = Vec::new();
    collect(project, &mut files);
    files.sort();
    let mut report = FetchReport::default();
    for file in files {
        let shown = file.strip_prefix(project).unwrap_or(&file).display().to_string().replace('\\', "/");
        let shown = naflow_next::display_safe(&shown);
        let Ok(source) = std::fs::read_to_string(&file) else {
            report.unreadable.push(shown);
            continue;
        };
        let calls = match naflow_next::fetch_calls(&source, &file) {
            Ok(calls) => calls,
            Err(_) => {
                report.unreadable.push(shown);
                continue;
            }
        };
        for call in calls {
            let place = format!("{shown}:{}", call.line);
            let refused = match call.target {
                FetchTarget::Dynamic => {
                    report.dynamic += 1;
                    continue;
                }
                FetchTarget::Dev => None,
                FetchTarget::Https(host) if naflow_config::fetch_host_declared(&host, declared) => None,
                // Un nom que naflow.toml refuserait (sans point…) : inutile de proposer de le déclarer.
                FetchTarget::Https(host) if naflow_config::fetch_host_problem(&host).is_some() => Some(format!(
                    "{place} : hôte « {} » non déclarable ({})",
                    naflow_next::display_safe(&host),
                    naflow_next::display_safe(&naflow_config::fetch_host_problem(&host).unwrap_or_default())
                )),
                FetchTarget::Https(host) => Some(format!(
                    "{place} : hôte « {0} » non déclaré : ajoute-le à `[modules] fetch = {{ hotes = [\"{0}\"] }}` \
                     de naflow.toml",
                    naflow_next::display_safe(&host)
                )),
                FetchTarget::Http(host) => Some(format!(
                    "{place} : « http://{} » est refusé dans un build de publication : passe en https",
                    naflow_next::display_safe(&host)
                )),
                FetchTarget::Undeclarable { written, reason } => Some(format!(
                    "{place} : hôte « {} » non déclarable ({})",
                    naflow_next::display_safe(&written),
                    naflow_next::display_safe(&reason)
                )),
            };
            match refused {
                Some(line) => report.refused.push(line),
                None => report.checked += 1,
            }
        }
    }
    report
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            if !name.starts_with('.') && name != "node_modules" && name != "target" {
                collect(&path, out);
            }
        } else if kind.is_file()
            && !name.ends_with(".d.ts")
            && path.extension().and_then(|e| e.to_str()).is_some_and(|e| SOURCES.contains(&e))
        {
            out.push(path);
        }
    }
}
