//! `naflow add <module>` : active un module natif dans `naflow.toml` (l'équivalent de
//! `npx expo install expo-camera`), puis met `Cargo.toml` à jour (permissions Android).

use naflow_config::{AppConfig, Module};

use crate::CliError;

/// Le module demandé, ou une erreur avec une suggestion.
pub fn find_module(name: &str) -> Result<Module, CliError> {
    let normalized = name.trim().to_ascii_lowercase().replace('-', "_");
    Module::from_name(&normalized).ok_or_else(|| {
        let hint = Module::suggest(&normalized)
            .map(|m| format!(" (vouliez-vous dire « {} » ?)", m.name()))
            .unwrap_or_default();
        CliError::new(format!("module « {name} » inconnu{hint} ; la liste : docs/guide/naflow-toml.md"))
    })
}

fn header_name(line: &str) -> Option<String> {
    let t = line.trim_start();
    if !t.starts_with('[') {
        return None;
    }
    let inner = t.trim_start_matches('[');
    let end = inner.find(']')?;
    Some(inner[..end].trim().to_string())
}

/// La valeur TOML du module : `true` ou `{ raison = "…" }`.
fn module_value(reason: Option<&str>) -> String {
    match reason {
        Some(r) => format!("{{ raison = {} }}", toml::Value::String(r.trim().to_string())),
        None => "true".to_string(),
    }
}

/// Le nouveau `naflow.toml` avec le module activé. Le texte du reste du fichier est gardé
/// tel quel (commentaires compris) ; le résultat est revalidé par `naflow-config`.
pub fn add_module(text: &str, module: Module, reason: Option<&str>) -> Result<String, CliError> {
    if module.requires_reason() && reason.is_none_or(|r| r.trim().is_empty()) {
        return Err(CliError::new(format!(
            "« {} » accède à des données sensibles : précise pourquoi, par exemple\n  naflow add {} --raison \"…\"\n\
             (ce texte est montré à l'utilisateur quand l'app demande la permission)",
            module.name(),
            module.name()
        )));
    }
    if module == Module::Fetch {
        // RFC 0007 : rien n'est autorisé par défaut, les hôtes s'écrivent à la main.
        return Err(CliError::new(
            "« fetch » demande la liste des hôtes que l'app joint (rien n'est autorisé par défaut) : \
             ajoute dans naflow.toml, section [modules] :\n  fetch = { hotes = [\"api.monsite.fr\"] }",
        ));
    }
    set_module(text, module, &module_value(reason))
}

/// `naflow.toml` avec `fetch = { hotes = [...] }` (RFC 0007) : écrit par `naflow init --natif`
/// avec les hôtes trouvés dans le code converti.
pub fn set_fetch_hosts(text: &str, hosts: &[String]) -> Result<String, CliError> {
    let list: Vec<String> = hosts.iter().map(|h| toml::Value::String(h.clone()).to_string()).collect();
    set_module(text, Module::Fetch, &format!("{{ hotes = [{}] }}", list.join(", ")))
}

/// Écrit `module = valeur` dans la section `[modules]` (créée au besoin), puis revalide.
fn set_module(text: &str, module: Module, value: &str) -> Result<String, CliError> {
    let line = format!("{} = {value}", module.name());
    let lines: Vec<&str> = text.lines().collect();
    let section = lines.iter().position(|l| header_name(l).as_deref() == Some("modules"));
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    match section {
        Some(start) => {
            let end =
                lines[start + 1..].iter().position(|l| header_name(l).is_some()).map_or(lines.len(), |p| start + 1 + p);
            let existing = (start + 1..end).find(|&i| {
                let t = lines[i].trim_start();
                t.strip_prefix(module.name()).is_some_and(|rest| rest.trim_start().starts_with('='))
            });
            match existing {
                Some(i) => out[i] = line,
                None => {
                    // Après la dernière ligne non vide de la section.
                    let last = (start..end).rev().find(|&i| !lines[i].trim().is_empty()).unwrap_or(start);
                    out.insert(last + 1, line);
                }
            }
        }
        None => {
            while out.last().is_some_and(|l| l.trim().is_empty()) {
                out.pop();
            }
            out.push(String::new());
            out.push("[modules]".to_string());
            out.push(line);
        }
    }
    let result = format!("{}\n", out.join("\n"));
    let config = AppConfig::from_toml(&result).map_err(|errors| {
        let lines: Vec<String> = errors.0.iter().map(|e| format!("  ✗ {} : {}", e.field, e.message)).collect();
        CliError::new(format!("naflow.toml serait invalide, rien n'a été modifié :\n{}", lines.join("\n")))
    })?;
    if !config.has_module(module) {
        return Err(CliError::new(
            "naflow.toml trop inhabituel pour être modifié automatiquement : ajoute le module à la main",
        ));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "# Mon app\n[app]\nnom = \"App\"\nidentifiant = \"fr.exemple.app\"\nversion = \"1.0.0\"\n\n\
                        # [modules]\n# camera = { raison = \"…\" }\n\n[android]\nsdk_min = 26\n";

    #[test]
    fn cree_la_section_modules() {
        let t = add_module(BASE, Module::Haptics, None).unwrap();
        assert!(t.starts_with(BASE.trim_end()), "le reste est intact :\n{t}");
        assert!(t.ends_with("\n\n[modules]\nhaptics = true\n"), "{t}");
        assert!(AppConfig::from_toml(&t).unwrap().has_module(Module::Haptics));
    }

    #[test]
    fn ajoute_dans_la_section_existante_et_garde_les_commentaires() {
        let base = BASE.replace("[android]", "[modules]\nhaptics = true   # vibrations\n\n[android]");
        let t = add_module(&base, Module::Camera, Some("Scanner les tickets")).unwrap();
        assert!(
            t.contains(
                "[modules]\nhaptics = true   # vibrations\ncamera = { raison = \"Scanner les tickets\" }\n\n[android]"
            ),
            "{t}"
        );
        let c = AppConfig::from_toml(&t).unwrap();
        assert!(c.has_module(Module::Camera) && c.has_module(Module::Haptics));
        assert!(c.android_permissions().contains("android.permission.CAMERA"));
    }

    #[test]
    fn remplace_un_module_deja_declare() {
        let base = BASE.replace("[android]", "[modules]\ncamera = false\nhaptics = true\n\n[android]");
        let t = add_module(&base, Module::Camera, Some("Photos de profil")).unwrap();
        assert!(t.contains("[modules]\ncamera = { raison = \"Photos de profil\" }\nhaptics = true\n"), "{t}");
        assert_eq!(t.matches("camera =").count(), 1 + 1, "une ligne active + l'exemple commenté");
    }

    #[test]
    fn fetch_demande_ses_hotes() {
        let e = add_module(BASE, Module::Fetch, None).unwrap_err().to_string();
        assert!(e.contains("fetch = { hotes = [\"api.monsite.fr\"] }"), "{e}");
        // `init --natif` écrit les hôtes trouvés ; un hôte invalide est refusé par la validation.
        let t = set_fetch_hosts(BASE, &["api.boulangerie.fr".into(), "*.cdn.boulangerie.fr".into()]).unwrap();
        assert!(
            t.contains("[modules]\nfetch = { hotes = [\"api.boulangerie.fr\", \"*.cdn.boulangerie.fr\"] }\n"),
            "{t}"
        );
        assert!(set_fetch_hosts(BASE, &["https://x.fr".into()]).is_err());
    }

    #[test]
    fn raison_obligatoire_pour_les_donnees_sensibles() {
        let e = add_module(BASE, Module::Location, None).unwrap_err().to_string();
        assert!(e.contains("naflow add location --raison"), "{e}");
        assert!(add_module(BASE, Module::Location, Some("  ")).is_err());
        // Guillemets et accents correctement échappés.
        let t = add_module(BASE, Module::Location, Some("Trouver le \"meilleur\" magasin")).unwrap();
        assert!(t.contains(r#"Trouver le "meilleur" magasin"#), "{t}");
        assert!(AppConfig::from_toml(&t).unwrap().has_module(Module::Location));
    }

    #[test]
    fn noms_de_modules() {
        assert_eq!(find_module("camera").unwrap(), Module::Camera);
        assert_eq!(find_module(" Secure-Store ").unwrap(), Module::SecureStore);
        let e = find_module("camra").unwrap_err().to_string();
        assert!(e.contains("vouliez-vous dire « camera »"), "{e}");
        assert!(find_module("teleportation").unwrap_err().to_string().contains("inconnu"));
    }

    #[test]
    fn fichier_invalide_non_modifie() {
        let e = add_module("[app]\nnom = \"A\"\n", Module::Haptics, None).unwrap_err().to_string();
        assert!(e.contains("rien n'a été modifié"), "{e}");
    }
}
