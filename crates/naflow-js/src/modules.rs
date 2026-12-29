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
    if name == "fetch" {
        return fetch(&arg, callback);
    }
    json::call_async(name, &arg, move |result| crate::engine::dispatch(callback, Some(reply(result))));
}

/// Point d'entrée de `__naflow.native` : nom de l'appel, argument en JSON ; réponse en JSON.
pub(crate) fn native(name: &str, arg_json: &str) -> String {
    let arg: Value = serde_json::from_str(arg_json).unwrap_or(Value::Null);
    reply(json::call(name, &arg))
}

/// `fetch` de `@naflow/ui` (RFC 0007, B-106b2b) : `{method, url, headers: [[nom, valeur]],
/// body: texte | null}` → `{status, url, headers: [[nom, valeur]], body: texte}`. Réservé au
/// moteur natif : la coque web (`naflow-web-bridge`) ne passe pas par ici, un site n'a donc
/// pas de mandataire réseau. La politique de `naflow.toml` s'applique dans `naflow-modules`.
fn fetch(arg: &Value, callback: u32) {
    let request = match fetch_request(arg) {
        Ok(r) => r,
        Err(e) => return crate::engine::dispatch(callback, Some(reply(Err(e)))),
    };
    naflow_modules::fetch::fetch(request, move |result| {
        let result = result
            .map(|r| {
                json!({
                    "status": r.status,
                    "url": r.url,
                    "headers": r.headers,
                    "body": String::from_utf8_lossy(&r.body),
                })
            })
            .map_err(|e| e.to_string());
        crate::engine::dispatch(callback, Some(reply(result)));
    });
}

fn fetch_request(arg: &Value) -> Result<naflow_modules::fetch::Request, String> {
    let text = |v: &Value| v.as_str().map(str::to_string);
    let url = arg.get("url").and_then(text).ok_or("fetch : adresse manquante")?;
    let method = arg.get("method").and_then(text).unwrap_or_else(|| "GET".into());
    let mut headers = Vec::new();
    for pair in arg.get("headers").and_then(Value::as_array).into_iter().flatten() {
        match pair.as_array().map(Vec::as_slice) {
            Some([name, value]) => headers.push((
                text(name).ok_or("fetch : nom d'en-tête invalide")?,
                text(value).ok_or("fetch : valeur d'en-tête invalide")?,
            )),
            _ => return Err("fetch : en-têtes invalides".into()),
        }
    }
    let body = match arg.get("body") {
        None | Some(Value::Null) => None,
        Some(Value::String(b)) => Some(b.clone().into_bytes()),
        Some(_) => return Err("fetch : corps attendu en texte (JSON.stringify)".into()),
    };
    Ok(naflow_modules::fetch::Request { method, url, headers, body })
}
