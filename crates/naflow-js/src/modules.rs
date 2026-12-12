//! Modules natifs depuis TypeScript (B-100) : `device`, `application` et `permissions` de
//! `@naflow/ui` appellent `__naflow.native(nom, argument)`, qui passe par `naflow-modules`
//! (le même code que pour une app en Rust, et le même téléphone simulé dans les tests).
//!
//! Réponse en JSON : `{"ok": valeur}` ou `{"error": "message en français"}` (le TypeScript
//! lève alors une exception). Les noms des champs suivent les conventions JavaScript
//! (`osVersion`, `buildDate`…).

use naflow::modules::{application, device, permissions, Permission, PermissionStatus, Platform};
use serde_json::{json, Value};

/// Identifiant stable d'une plateforme, côté JavaScript.
fn platform_id(p: Platform) -> &'static str {
    match p {
        Platform::Android => "android",
        Platform::Ios => "ios",
        Platform::Linux => "linux",
        Platform::Macos => "macos",
        Platform::Windows => "windows",
        _ => "other",
    }
}

/// Nom JavaScript d'une permission.
fn permission_from(name: &str) -> Option<Permission> {
    Some(match name {
        "camera" => Permission::Camera,
        "microphone" => Permission::Microphone,
        "location" => Permission::Location,
        "locationBackground" => Permission::LocationBackground,
        "notifications" => Permission::Notifications,
        "contacts" => Permission::Contacts,
        "calendar" => Permission::Calendar,
        "mediaLibrary" => Permission::MediaLibrary,
        _ => return None,
    })
}

fn status_id(s: PermissionStatus) -> &'static str {
    match s {
        PermissionStatus::Undetermined => "undetermined",
        PermissionStatus::Granted => "granted",
        PermissionStatus::Denied => "denied",
        PermissionStatus::DeniedForever => "deniedForever",
    }
}

fn call(name: &str, arg: &Value) -> Result<Value, String> {
    match name {
        "device.info" => {
            let d = device::info();
            Ok(json!({
                "platform": platform_id(d.platform),
                "osVersion": d.os_version,
                "androidApiLevel": d.android_api_level,
                "manufacturer": d.manufacturer,
                "model": d.model,
                "arch": d.arch,
                "isEmulator": d.is_emulator,
                "displayName": d.display_name(),
            }))
        }
        "application.info" => {
            let a = application::info();
            Ok(json!({
                "id": a.id,
                "name": a.name,
                "version": a.version,
                "build": a.build,
                "commit": a.commit,
                "buildDate": a.build_date,
            }))
        }
        "permissions.status" => {
            let name = arg.as_str().ok_or("permissions.status attend le nom d'une permission (« camera »…)")?;
            let permission = permission_from(name).ok_or_else(|| format!("permission « {name} » inconnue"))?;
            permissions::status(permission).map(|s| json!(status_id(s))).map_err(|e| e.to_string())
        }
        _ => Err(format!("module natif « {name} » inconnu")),
    }
}

/// Point d'entrée de `__naflow.native` : nom de l'appel, argument en JSON ; réponse en JSON.
pub(crate) fn native(name: &str, arg_json: &str) -> String {
    let arg: Value = serde_json::from_str(arg_json).unwrap_or(Value::Null);
    match call(name, &arg) {
        Ok(value) => json!({ "ok": value }).to_string(),
        Err(message) => json!({ "error": message }).to_string(),
    }
}
