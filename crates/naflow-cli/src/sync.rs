//! `naflow sync` : écrit dans `Cargo.toml` ce que `naflow.toml` décide.
//!
//! `cargo-apk` lit sa configuration dans `[package.metadata.android]` de `Cargo.toml`.
//! Ce bloc est **généré** depuis `naflow.toml` : on ne le modifie jamais à la main.
//! La version du paquet est aussi alignée sur celle de `naflow.toml` (le `versionCode`
//! Android en dépend).
//!
//! La mise à jour se fait sur le texte, pour garder les commentaires et la mise en forme du
//! reste du fichier, puis elle est **vérifiée** : le fichier obtenu doit se relire, contenir
//! exactement le bloc généré, et tout le reste doit être identique à l'original.

use naflow_config::AppConfig;
use toml::{Table, Value};

/// Ligne qui précède le bloc généré.
pub const MARKER: &str =
    "# --- Android : bloc généré par `naflow sync` depuis naflow.toml (modifie naflow.toml, pas ce bloc) ---";

const ANDROID: &str = "package.metadata.android";

/// Ce que `sync` a fait de la version du paquet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionSync {
    /// Déjà égale à celle de `naflow.toml`.
    Unchanged,
    /// Mise à jour.
    Updated { from: String, to: String },
    /// Héritée de l'espace de travail (`version.workspace = true`) : vérifiée ailleurs.
    Workspace,
}

/// Résultat d'une synchronisation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Synced {
    /// Nouveau contenu de `Cargo.toml`.
    pub manifest: String,
    /// `true` si le contenu a changé.
    pub changed: bool,
    /// Ce qui est arrivé à la version.
    pub version: VersionSync,
}

/// Le bloc `[package.metadata.android]` à placer dans `Cargo.toml`, précédé de [`MARKER`].
pub fn android_block(config: &AppConfig, package_name: &str) -> String {
    let mut table: Table = toml::from_str(&config.cargo_apk_metadata()).expect("naflow-config génère du TOML valide");
    if let Some(android) = android_table_mut(&mut table) {
        // Nom stable du fichier APK (sinon cargo-apk prend le nom de la bibliothèque).
        android.insert("apk_name".into(), Value::String(package_name.to_string()));
    }
    format!("{MARKER}\n{}", toml::to_string(&table).expect("table TOML sérialisable"))
}

fn android_table_mut(root: &mut Table) -> Option<&mut Table> {
    root.get_mut("package")?.get_mut("metadata")?.get_mut("android")?.as_table_mut()
}

fn android_table(root: &Table) -> Option<&Value> {
    root.get("package")?.get("metadata")?.get("android")
}

/// Nom d'un en-tête de table (`[a.b]`, `[[a.b]]`) sans espaces ni guillemets, ou `None`
/// si la ligne n'est pas un en-tête.
fn header_name(line: &str) -> Option<String> {
    let line = line.trim_start();
    if !line.starts_with('[') {
        return None;
    }
    let inner = line.trim_start_matches('[');
    let end = inner.find(']')?;
    let name: String = inner[..end].chars().filter(|c| !c.is_whitespace() && *c != '"' && *c != '\'').collect();
    (!name.is_empty()).then_some(name)
}

fn is_android_header(name: &str) -> bool {
    name == ANDROID || name.starts_with("package.metadata.android.")
}

fn is_comment_or_blank(line: &str) -> bool {
    let t = line.trim();
    t.is_empty() || t.starts_with('#')
}

/// Retire du texte le bloc `[package.metadata.android*]` (et le marqueur), en gardant les
/// commentaires qui introduisent la section suivante.
fn remove_android_sections(text: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut in_android = false;
    // Commentaires et lignes vides vus dans le bloc Android depuis sa dernière valeur :
    // s'ils précèdent directement une autre section, ils lui appartiennent.
    let mut pending: Vec<&str> = Vec::new();
    for line in text.lines() {
        if line.trim() == MARKER {
            continue;
        }
        if let Some(name) = header_name(line) {
            if is_android_header(&name) {
                if !in_android {
                    // Les commentaires collés au-dessus de l'en-tête présentent le bloc :
                    // ils partent avec lui.
                    while out.last().is_some_and(|l| l.trim_start().starts_with('#')) {
                        out.pop();
                    }
                }
                in_android = true;
                pending.clear();
                continue;
            }
            if in_android {
                in_android = false;
                out.append(&mut pending);
            }
            out.push(line);
            continue;
        }
        if in_android {
            if is_comment_or_blank(line) {
                pending.push(line);
            } else {
                pending.clear();
            }
        } else {
            out.push(line);
        }
    }
    let mut result = out.join("\n");
    let trimmed = result.trim_end().len();
    result.truncate(trimmed);
    result
}

/// Remplace la version littérale de `[package]` ; renvoie l'ancienne.
fn replace_package_version(text: &str, new_version: &str) -> (String, Option<String>) {
    let mut section = String::new();
    let mut old = None;
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        if let Some(name) = header_name(line) {
            section = name;
        } else if section == "package" && old.is_none() {
            let t = line.trim_start();
            if let Some(rest) = t.strip_prefix("version") {
                let rest = rest.trim_start();
                if let Some(value) = rest.strip_prefix('=') {
                    let value = value.trim();
                    if let Some((current, tail)) = value.strip_prefix('"').and_then(|v| v.split_once('"')) {
                        old = Some(current.to_string());
                        let indent = &line[..line.len() - t.len()];
                        let comment = tail.find('#').map(|i| format!(" {}", tail[i..].trim_end())).unwrap_or_default();
                        lines.push(format!("{indent}version = \"{new_version}\"{comment}"));
                        continue;
                    }
                }
            }
        }
        lines.push(line.to_string());
    }
    (lines.join("\n"), old)
}

/// Table sans le bloc Android ni la version du paquet (ce que `sync` a le droit de changer).
fn without_managed(mut table: Table) -> Table {
    if let Some(Value::Table(package)) = table.get_mut("package") {
        package.remove("version");
        if let Some(Value::Table(metadata)) = package.get_mut("metadata") {
            metadata.remove("android");
            if metadata.is_empty() {
                package.remove("metadata");
            }
        }
    }
    table
}

/// Erreur de synchronisation (en français, prête à afficher).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncError(pub String);

impl std::fmt::Display for SyncError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Calcule le nouveau `Cargo.toml` pour `config`.
pub fn sync_manifest(manifest: &str, config: &AppConfig) -> Result<Synced, SyncError> {
    let original: Table =
        toml::from_str(manifest).map_err(|e| SyncError(format!("Cargo.toml illisible : {}", e.message())))?;
    let package = original
        .get("package")
        .and_then(Value::as_table)
        .ok_or_else(|| SyncError("Cargo.toml n'a pas de section [package]".into()))?;
    let name = package
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| SyncError("Cargo.toml : [package] n'a pas de nom".into()))?
        .to_string();
    let wanted_version = config.version().to_string();

    let block = android_block(config, &name);
    let mut text = remove_android_sections(manifest);

    let version = match package.get("version") {
        Some(Value::String(current)) if *current == wanted_version => VersionSync::Unchanged,
        Some(Value::String(current)) => {
            let (replaced, old) = replace_package_version(&text, &wanted_version);
            if old.is_none() {
                return Err(SyncError(
                    "impossible de retrouver la ligne `version = \"…\"` de [package] : mets-la à jour à la main".into(),
                ));
            }
            text = replaced;
            VersionSync::Updated { from: current.clone(), to: wanted_version.clone() }
        }
        Some(Value::Table(t)) if t.get("workspace") == Some(&Value::Boolean(true)) => VersionSync::Workspace,
        _ => {
            return Err(SyncError(format!(
                "ajoute `version = \"{wanted_version}\"` dans la section [package] de Cargo.toml"
            )))
        }
    };

    let result = format!("{text}\n\n{block}");

    // Vérification : relecture, bloc exact, reste inchangé.
    let relu: Table = toml::from_str(&result).map_err(|e| {
        SyncError(format!(
            "Cargo.toml trop inhabituel pour être mis à jour automatiquement ({}) ; remplace à la main \
             la section [package.metadata.android] par :\n\n{block}",
            e.message()
        ))
    })?;
    let expected: Table = toml::from_str(&block).expect("bloc généré valide");
    let mismatch = android_table(&relu) != android_table(&expected)
        || without_managed(relu.clone()) != without_managed(original.clone())
        || (version != VersionSync::Workspace
            && relu.get("package").and_then(|p| p.get("version")).and_then(Value::as_str)
                != Some(wanted_version.as_str()));
    if mismatch {
        return Err(SyncError(format!(
            "Cargo.toml trop inhabituel pour être mis à jour automatiquement (bloc Android défini autrement \
             qu'en sections [package.metadata.android…]) ; remplace-le à la main par :\n\n{block}"
        )));
    }

    let manifest_out = format!("{}\n", result.trim_end());
    let changed = manifest_out != manifest;
    Ok(Synced { manifest: manifest_out, changed, version })
}

/// Version de `[workspace.package]` dans un `Cargo.toml` d'espace de travail.
pub fn workspace_version(workspace_manifest: &str) -> Option<String> {
    let table: Table = toml::from_str(workspace_manifest).ok()?;
    table.get("workspace")?.get("package")?.get("version")?.as_str().map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(extra: &str) -> AppConfig {
        AppConfig::from_toml(&format!(
            "[app]\nnom = \"Mon App\"\nidentifiant = \"fr.exemple.monapp\"\nversion = \"1.2.0\"\n{extra}"
        ))
        .unwrap()
    }

    const MANIFESTE: &str = r#"# Mon application
[package]
name = "mon-app"
version = "0.1.0" # la version publiée
edition = "2021"

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
naflow = { git = "https://github.com/Quentindurant/Naflow" }
"#;

    #[test]
    fn ajoute_le_bloc_et_aligne_la_version() {
        let s = sync_manifest(MANIFESTE, &config("")).unwrap();
        assert!(s.changed);
        assert_eq!(s.version, VersionSync::Updated { from: "0.1.0".into(), to: "1.2.0".into() });
        assert!(s.manifest.starts_with(
            "# Mon application\n[package]\nname = \"mon-app\"\nversion = \"1.2.0\" # la version publiée\n"
        ));
        assert!(s.manifest.contains(MARKER));
        assert!(s.manifest.contains("package = \"fr.exemple.monapp\""));
        assert!(s.manifest.contains("apk_name = \"mon-app\""));
        assert!(s.manifest.contains("build_targets = [\"aarch64-linux-android\"]"));
        // Le reste du fichier est intact.
        assert!(s
            .manifest
            .contains("[dependencies]\nnaflow = { git = \"https://github.com/Quentindurant/Naflow\" }\n"));
    }

    #[test]
    fn deux_fois_de_suite_ne_change_rien() {
        let premier = sync_manifest(MANIFESTE, &config("[modules]\ncamera = { raison = \"Scanner\" }")).unwrap();
        let second = sync_manifest(&premier.manifest, &config("[modules]\ncamera = { raison = \"Scanner\" }")).unwrap();
        assert!(!second.changed, "{}", second.manifest);
        assert_eq!(second.manifest, premier.manifest);
        assert_eq!(second.version, VersionSync::Unchanged);
    }

    #[test]
    fn remplace_un_ancien_bloc_ecrit_a_la_main() {
        let manifeste = format!(
            "{MANIFESTE}\n# --- Android ---\n[package.metadata.android]\npackage = \"ancien.id\"\napk_name = \"x\"\n\n\
             [package.metadata.android.sdk]\nmin_sdk_version = 21\n# commentaire interne\n\n\
             [[package.metadata.android.uses_permission]]\nname = \"android.permission.CAMERA\"\n\n\
             # --- iOS (plus tard) ---\n[package.metadata.ios]\nbundle = \"x\"\n"
        );
        let s = sync_manifest(&manifeste, &config("")).unwrap();
        assert!(!s.manifest.contains("ancien.id"));
        assert!(!s.manifest.contains("min_sdk_version = 21"));
        assert!(!s.manifest.contains("commentaire interne"));
        assert!(!s.manifest.contains("# --- Android ---"), "le commentaire qui présentait l'ancien bloc part avec lui");
        assert!(s.manifest.ends_with("target_sdk_version = 34\n") && !s.manifest.ends_with("\n\n"));
        assert!(!s.manifest.contains("android.permission.CAMERA"), "plus de module caméra");
        // La section suivante garde son commentaire et son contenu.
        assert!(s.manifest.contains("# --- iOS (plus tard) ---\n[package.metadata.ios]\nbundle = \"x\""));
        assert_eq!(s.manifest.matches("[package.metadata.android]").count(), 1);
    }

    #[test]
    fn version_heritee_de_l_espace_de_travail() {
        let manifeste = MANIFESTE.replace("version = \"0.1.0\" # la version publiée", "version.workspace = true");
        let s = sync_manifest(&manifeste, &config("")).unwrap();
        assert_eq!(s.version, VersionSync::Workspace);
        assert!(s.manifest.contains("version.workspace = true"));
        assert_eq!(
            workspace_version("[workspace]\n[workspace.package]\nversion = \"1.2.0\"\n").as_deref(),
            Some("1.2.0")
        );
        assert_eq!(workspace_version("[workspace]\n"), None);
    }

    #[test]
    fn manifestes_refuses_avec_une_explication() {
        let sans_package = sync_manifest("[workspace]\nmembers = []\n", &config("")).unwrap_err();
        assert!(sans_package.0.contains("[package]"), "{sans_package}");

        let sans_version = sync_manifest("[package]\nname = \"a\"\nedition = \"2021\"\n", &config("")).unwrap_err();
        assert!(sans_version.0.contains("version = \"1.2.0\""), "{sans_version}");

        // Bloc Android écrit en table en ligne : on ne sait pas le retirer sans risque.
        let en_ligne = format!("{MANIFESTE}\n[package.metadata]\nandroid = {{ package = \"x\" }}\n");
        let e = sync_manifest(&en_ligne, &config("")).unwrap_err();
        assert!(e.0.contains("remplace") && e.0.contains(MARKER), "{e}");

        assert!(sync_manifest("[package\n", &config("")).unwrap_err().0.contains("illisible"));
    }

    #[test]
    fn en_tetes_reconnus() {
        assert_eq!(header_name("[package.metadata.android]").as_deref(), Some("package.metadata.android"));
        assert_eq!(
            header_name("  [[ package . metadata.\"android\".x ]] # c").as_deref(),
            Some("package.metadata.android.x")
        );
        assert_eq!(header_name("name = \"[x]\""), None);
        assert!(is_android_header("package.metadata.android.sdk"));
        assert!(!is_android_header("package.metadata.androidx"));
    }
}
