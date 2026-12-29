//! Les modules appelés par leur nom, avec des arguments et des réponses JSON (fonctionnalité
//! `json`). C'est la table commune des couches JavaScript : `@naflow/ui` (moteur QuickJS,
//! `naflow-js`) et le pont `window.naflow` des sites (`naflow-web-bridge`).
//!
//! Les noms et les champs suivent les conventions JavaScript (`device.info`, `osVersion`,
//! `buildDate`…). Les erreurs sont des messages en français.

use serde_json::{json, Value};

use crate::haptics::{Impact, Notification};
use crate::{application, clipboard, device, haptics, keep_awake, linking, permissions};
use crate::{Permission, PermissionStatus, Platform};

/// Les méthodes à réponse immédiate, acceptées par [`call`].
pub const METHODS: &[&str] = &[
    "device.info",
    "application.info",
    "permissions.status",
    "haptics.impact",
    "haptics.notification",
    "haptics.selection",
    "keepAwake.activate",
    "keepAwake.deactivate",
    "clipboard.getString",
    "clipboard.setString",
    "linking.getInitialURL",
    "linking.openURL",
];

/// Les méthodes dont la réponse arrive plus tard (le système demande à l'utilisateur),
/// acceptées par [`call_async`] seulement.
pub const ASYNC_METHODS: &[&str] = &["permissions.request"];

/// Identifiant stable d'une plateforme, côté JavaScript.
pub fn platform_id(p: Platform) -> &'static str {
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
pub fn permission_from(name: &str) -> Option<Permission> {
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

/// Nom JavaScript d'un état de permission.
pub fn status_id(s: PermissionStatus) -> &'static str {
    match s {
        PermissionStatus::Undetermined => "undetermined",
        PermissionStatus::Granted => "granted",
        PermissionStatus::Denied => "denied",
        PermissionStatus::DeniedForever => "deniedForever",
    }
}

fn done(result: crate::Result<()>) -> Result<Value, String> {
    result.map(|()| Value::Null).map_err(|e| e.to_string())
}

/// Appelle la méthode `name` (une de [`METHODS`]) avec l'argument `arg`.
pub fn call(name: &str, arg: &Value) -> Result<Value, String> {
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
            done(haptics::impact(style))
        }
        "haptics.notification" => {
            let kind = match arg.as_str() {
                None | Some("success") => Notification::Success,
                Some("warning") => Notification::Warning,
                Some("error") => Notification::Error,
                Some(autre) => return Err(format!("notification « {autre} » inconnue (success, warning, error)")),
            };
            done(haptics::notification(kind))
        }
        "haptics.selection" => done(haptics::selection()),
        "keepAwake.activate" => done(keep_awake::activate()),
        "keepAwake.deactivate" => done(keep_awake::deactivate()),
        "clipboard.getString" => clipboard::get_string().map(|t| json!(t)).map_err(|e| e.to_string()),
        "clipboard.setString" => match arg.as_str() {
            Some(text) => done(clipboard::set_string(text)),
            None => Err("clipboard.setString attend du texte".into()),
        },
        "linking.getInitialURL" => linking::initial_url().map(|u| json!(u)).map_err(|e| e.to_string()),
        "linking.openURL" => match arg.as_str() {
            Some(url) => done(linking::open_url(url)),
            None => Err("linking.openURL attend un lien".into()),
        },
        _ => Err(format!("module natif « {name} » inconnu")),
    }
}

/// Comme [`call`], mais accepte aussi les [`ASYNC_METHODS`] ; `answer` reçoit la réponse
/// (tout de suite, ou plus tard sur le thread de l'interface).
pub fn call_async(name: &str, arg: &Value, answer: impl FnOnce(Result<Value, String>) + Send + 'static) {
    match name {
        "permissions.request" => {
            let Some(permission) = arg.as_str().and_then(permission_from) else {
                let name = arg.as_str().unwrap_or_default();
                return answer(Err(format!("permission « {name} » inconnue")));
            };
            permissions::request(permission, move |result| {
                answer(result.map(|s| json!(status_id(s))).map_err(|e| e.to_string()))
            });
        }
        _ => answer(call(name, arg)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mock::MockBackend;

    #[test]
    fn toutes_les_methodes_annoncees_existent() {
        let simule = MockBackend::new();
        let _garde = simule.install();
        for name in METHODS {
            let arg = match *name {
                "permissions.status" => json!("camera"),
                "clipboard.setString" => json!("texte"),
                "linking.openURL" => json!("https://exemple.fr"),
                _ => Value::Null,
            };
            let reponse = call(name, &arg);
            assert!(!matches!(&reponse, Err(e) if e.contains("inconnu")), "{name} : {reponse:?}");
        }
        assert!(call("permissions.request", &json!("camera")).unwrap_err().contains("inconnu"), "asynchrone");
        assert_eq!(call("device.info", &Value::Null).unwrap()["platform"], "android");
        assert!(call("haptics.impact", &json!("fort")).unwrap_err().contains("light, medium, heavy"));
        // `fetch` est réservé au moteur natif (naflow-js) : la coque web, qui s'appuie sur
        // METHODS et ASYNC_METHODS, ne doit pas offrir de mandataire réseau à un site.
        assert!(!METHODS.contains(&"fetch") && !ASYNC_METHODS.contains(&"fetch"));
        assert!(call("fetch", &json!({"url": "https://exemple.fr"})).unwrap_err().contains("inconnu"));
    }
}
