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
