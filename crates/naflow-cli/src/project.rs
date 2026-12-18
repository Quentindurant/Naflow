//! Un projet Naflow : un dossier avec `naflow.toml` et `Cargo.toml`.

use std::path::{Path, PathBuf};

use naflow_config::AppConfig;

use crate::icon;
use crate::sync::{self, Synced, VersionSync};
use crate::CliError;

/// Projet chargé et validé.
#[derive(Debug, Clone)]
pub struct Project {
    /// Dossier du projet.
    pub dir: PathBuf,
    /// Configuration lue dans `naflow.toml`.
    pub config: AppConfig,
    /// Nom du paquet Cargo.
    pub package: String,
    /// Contenu de `Cargo.toml`.
    pub manifest: String,
}

/// Remonte depuis `start` jusqu'au dossier qui contient `naflow.toml`.
pub fn find_dir(start: &Path) -> Option<PathBuf> {
    start.ancestors().find(|dir| dir.join("naflow.toml").is_file()).map(Path::to_path_buf)
}

/// Charge le projet de `dir` (ou du premier dossier parent qui a un `naflow.toml`).
pub fn load(dir: &Path) -> Result<Project, CliError> {
    let dir = find_dir(dir).ok_or_else(|| {
        CliError::new(format!(
            "aucun naflow.toml dans {} ni dans ses dossiers parents (crée un projet avec `naflow new mon-app`)",
            dir.display()
        ))
    })?;
    let config = AppConfig::load(dir.join("naflow.toml")).map_err(|errors| {
        let lines: Vec<String> = errors.0.iter().map(|e| format!("  ✗ {} : {}", e.field, e.message)).collect();
        CliError::new(format!("naflow.toml contient {} erreur(s) :\n{}", errors.0.len(), lines.join("\n")))
    })?;
    let manifest_path = dir.join("Cargo.toml");
    let manifest = std::fs::read_to_string(&manifest_path)
        .map_err(|e| CliError::new(format!("lecture de {} impossible : {e}", manifest_path.display())))?;
    let table: toml::Table =
        toml::from_str(&manifest).map_err(|e| CliError::new(format!("Cargo.toml illisible : {}", e.message())))?;
    let package = table
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(|n| n.as_str())
        .ok_or_else(|| CliError::new("Cargo.toml : il manque [package] et son nom"))?
        .to_string();
    Ok(Project { dir, config, package, manifest })
}

impl Project {
    /// Ce que `naflow sync` écrirait dans `Cargo.toml`, version de l'espace de travail
    /// vérifiée.
    pub fn synced(&self) -> Result<Synced, CliError> {
        let synced = sync::sync_manifest(&self.manifest, &self.config).map_err(|e| CliError::new(e.0))?;
        if synced.version == VersionSync::Workspace {
            let wanted = self.config.version().to_string();
            let problem = match self.workspace_version() {
                Some(v) if v == wanted => None,
                Some(v) => Some(format!(
                    "la version de l'espace de travail ({v}) diffère de celle de naflow.toml ({wanted}) : aligne-les"
                )),
                None => Some(
                    "Cargo.toml hérite sa version de l'espace de travail (version.workspace = true), \
                     mais [workspace.package] version est introuvable"
                        .to_string(),
                ),
            };
            if let Some(problem) = problem {
                return Err(CliError::new(problem));
            }
        }
        Ok(synced)
    }

    /// Version déclarée dans `[workspace.package]` du premier `Cargo.toml` parent qui a une
    /// section `[workspace]`.
    fn workspace_version(&self) -> Option<String> {
        self.dir.ancestors().skip(1).find_map(|dir| {
            let text = std::fs::read_to_string(dir.join("Cargo.toml")).ok()?;
            text.contains("[workspace").then(|| sync::workspace_version(&text)).flatten()
        })
    }

    /// Écrit `Cargo.toml` si `sync` le modifie ; renvoie ce qui a été fait.
    pub fn write_synced(&mut self) -> Result<Synced, CliError> {
        let synced = self.synced()?;
        if synced.changed {
            let path = self.dir.join("Cargo.toml");
            std::fs::write(&path, &synced.manifest)
                .map_err(|e| CliError::new(format!("écriture de {} impossible : {e}", path.display())))?;
            self.manifest = synced.manifest.clone();
        }
        self.write_android_resources()?;
        Ok(synced)
    }

    /// Icône de l'app (`app.icone`), lue et vérifiée ; `None` sans icône.
    pub fn icon(&self) -> Result<Option<icon::Icon>, CliError> {
        self.config.icon().map(|path| icon::load(&self.dir, path)).transpose()
    }

    /// Avant-plan de l'icône adaptative (`app.icone_adaptative`), lu et vérifié, et sa
    /// couleur de fond ; `None` sans icône adaptative.
    pub fn adaptive_icon(&self) -> Result<Option<(icon::Icon, naflow_config::Color)>, CliError> {
        self.config
            .adaptive_icon()
            .map(|a| Ok((icon::load_adaptive(&self.dir, &a.foreground)?, a.background)))
            .transpose()
    }

    /// Écrit les ressources Android générées depuis `naflow.toml` (icônes), référencées par
    /// le bloc Android de `Cargo.toml`. Renvoie les fichiers écrits (aucun sans icône).
    pub fn write_android_resources(&self) -> Result<Vec<PathBuf>, CliError> {
        let (icon, adaptive) = (self.icon()?, self.adaptive_icon()?);
        if icon.is_none() && adaptive.is_none() {
            return Ok(Vec::new());
        }
        icon::write_android_resources(&self.dir, icon.as_ref(), adaptive.as_ref().map(|(i, c)| (i, *c)))
    }
}
