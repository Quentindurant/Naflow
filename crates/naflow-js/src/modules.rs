//! Modules natifs depuis TypeScript (B-100) : `device`, `application`, `permissions`,
//! `clipboard`, `haptics`, `linking` et `keepAwake` de
//! `@naflow/ui` appellent `__naflow.native(nom, argument)`, qui passe par `naflow-modules`
//! (le même code que pour une app en Rust, et le même téléphone simulé dans les tests).
//!
//! Réponse en JSON : `{"ok": valeur}` ou `{"error": "message en français"}` (le TypeScript
//! lève alors une exception). Les noms des champs suivent les conventions JavaScript
//! (`osVersion`, `buildDate`…).

use naflow::modules::haptics::{Impact, Notification};
use naflow::modules::{
    application, clipboard, device, haptics, keep_awake, linking, permissions, Permission, PermissionStatus, Platform,
};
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
        "haptics.impact" => {
            let style = match arg.as_str() {
                None | Some("medium") => Impact::Medium,
                Some("light") => Impact::Light,
                Some("heavy") => Impact::Heavy,
                Some(autre) => return Err(format!("choc « {autre} » inconnu (light, medium, heavy)")),
            };
            haptics::impact(style).map(|()| Value::Null).map_err(|e| e.to_string())
        }
        "haptics.notification" => {
            let kind = match arg.as_str() {
                None | Some("success") => Notification::Success,
                Some("warning") => Notification::Warning,
                Some("error") => Notification::Error,
                Some(autre) => return Err(format!("notification « {autre} » inconnue (success, warning, error)")),
            };
            haptics::notification(kind).map(|()| Value::Null).map_err(|e| e.to_string())
        }
        "haptics.selection" => haptics::selection().map(|()| Value::Null).map_err(|e| e.to_string()),
        "keepAwake.activate" => keep_awake::activate().map(|()| Value::Null).map_err(|e| e.to_string()),
        "keepAwake.deactivate" => keep_awake::deactivate().map(|()| Value::Null).map_err(|e| e.to_string()),
        _ => Err(format!("module natif « {name} » inconnu")),
    }
}

/// Réponse JSON d'un appel : `{"ok": …}` ou `{"error": …}`.
fn reply(result: Result<Value, String>) -> String {
    match result {
        Ok(value) => json!({ "ok": value }).to_string(),
        Err(message) => json!({ "error": message }).to_string(),
    }
}

/// Point d'entrée de `__naflow.nativeAsync` : la réponse (même format que [`native`])
/// arrive plus tard, par le rappel JavaScript `callback`, sur le thread de l'interface.
pub(crate) fn native_async(name: &str, arg_json: &str, callback: u32) {
    let arg: Value = serde_json::from_str(arg_json).unwrap_or(Value::Null);
    let answer = move |result: Result<Value, String>| crate::engine::dispatch(callback, Some(reply(result)));
    match name {
        "permissions.request" => {
            let Some(permission) = arg.as_str().and_then(permission_from) else {
                let name = arg.as_str().unwrap_or_default().to_string();
                return answer(Err(format!("permission « {name} » inconnue")));
            };
            // `naflow-modules` rappelle sur le thread de l'interface, celui du moteur.
            permissions::request(permission, move |result| {
                answer(result.map(|s| json!(status_id(s))).map_err(|e| e.to_string()))
            });
        }
        // Réponse immédiate aujourd'hui ; asynchrone côté JavaScript (comme
        // `navigator.clipboard` et `expo-clipboard`) pour que les backends natifs puissent
        // attendre le système sans changer l'API.
        "clipboard.getString" => answer(clipboard::get_string().map(|t| json!(t)).map_err(|e| e.to_string())),
        "clipboard.setString" => match arg.as_str() {
            Some(text) => answer(clipboard::set_string(text).map(|()| Value::Null).map_err(|e| e.to_string())),
            None => answer(Err("clipboard.setString attend du texte".into())),
        },
        "linking.getInitialURL" => answer(linking::initial_url().map(|u| json!(u)).map_err(|e| e.to_string())),
        "linking.openURL" => match arg.as_str() {
            Some(url) => answer(linking::open_url(url).map(|()| Value::Null).map_err(|e| e.to_string())),
            None => answer(Err("linking.openURL attend un lien".into())),
        },
        _ => answer(Err(format!("module natif « {name} » inconnu"))),
    }
}

/// Point d'entrée de `__naflow.native` : nom de l'appel, argument en JSON ; réponse en JSON.
pub(crate) fn native(name: &str, arg_json: &str) -> String {
    let arg: Value = serde_json::from_str(arg_json).unwrap_or(Value::Null);
    reply(call(name, &arg))
}
