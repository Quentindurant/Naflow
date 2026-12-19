//! Modules natifs depuis TypeScript (B-100) : `device`, `application`, `permissions`,
//! `clipboard`, `haptics`, `linking` et `keepAwake` de
//! `@naflow/ui` appellent `__naflow.native(nom, argument)`, qui passe par `naflow-modules`
//! (le même code que pour une app en Rust, et le même téléphone simulé dans les tests).
//!
//! Réponse en JSON : `{"ok": valeur}` ou `{"error": "message en français"}` (le TypeScript
//! lève alors une exception). Les noms des champs suivent les conventions JavaScript
//! (`osVersion`, `buildDate`…).

use naflow_modules::json;
use serde_json::{json, Value};

/// Réponse JSON d'un appel : `{"ok": …}` ou `{"error": …}`.
fn reply(result: Result<Value, String>) -> String {
    match result {
        Ok(value) => json!({ "ok": value }).to_string(),
        Err(message) => json!({ "error": message }).to_string(),
    }
}

/// Point d'entrée de `__naflow.nativeAsync` : la réponse (même format que [`native`])
/// arrive plus tard, par le rappel JavaScript `callback`, sur le thread de l'interface.
/// `permissions.request` attend l'utilisateur ; les autres (presse-papiers, liens…) répondent
/// tout de suite, mais restent asynchrones côté JavaScript (comme `navigator.clipboard` et
/// `expo-clipboard`) pour que les backends natifs puissent attendre le système sans changer
/// l'API.
pub(crate) fn native_async(name: &str, arg_json: &str, callback: u32) {
    let arg: Value = serde_json::from_str(arg_json).unwrap_or(Value::Null);
    json::call_async(name, &arg, move |result| crate::engine::dispatch(callback, Some(reply(result))));
}

/// Point d'entrée de `__naflow.native` : nom de l'appel, argument en JSON ; réponse en JSON.
pub(crate) fn native(name: &str, arg_json: &str) -> String {
    let arg: Value = serde_json::from_str(arg_json).unwrap_or(Value::Null);
    reply(json::call(name, &arg))
}
