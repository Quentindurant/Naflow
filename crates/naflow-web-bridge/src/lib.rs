//! # naflow-web-bridge
//!
//! Le pont `window.naflow` d'une coque web (RFC 0002, B-064) : le site affiché dans l'app
//! appelle les modules natifs (haptique, presse-papiers, liens…) par messages JSON.
//!
//! Le site n'est pas du code de confiance : c'est une page web, qui peut contenir du contenu
//! de tiers. Le pont applique donc, **à chaque message** :
//! 1. **L'origine** : la page qui envoie le message doit être dans le périmètre de l'app
//!    ([`WebShell::is_in_scope`]). Une page d'un autre site, ouverte par un lien ou dans
//!    une iframe, n'a jamais accès au téléphone.
//! 2. **La taille** : un message de plus de [`MAX_MESSAGE`] octets est refusé sans être lu.
//! 3. **La forme** : `{"id": nombre, "method": "module.fonction", "params": …}`, rien d'autre.
//! 4. **La liste blanche** : seules les méthodes de [`Bridge::methods`] sont appelables.
//!    Par défaut [`DEFAULT_METHODS`] : rien qui lise des données de l'utilisateur.
//!
//! Le transport (l'interface Java de la WebView, le script injecté) n'est pas ici : ce module
//! ne voit que des chaînes, ce qui permet de tout tester sans téléphone.
//!
//! ```
//! use naflow_web::WebShell;
//! use naflow_web_bridge::Bridge;
//!
//! let pont = Bridge::new(WebShell::new("https://boulangerie.fr/").unwrap());
//! let reponse = pont.handle("https://pirate.example/", r#"{"id": 1, "method": "haptics.selection"}"#);
//! assert!(reponse.contains(r#""code":"origin""#));
//! ```

use naflow_modules::json as modules;
use naflow_web::WebShell;
use serde_json::{json, Map, Value};
use url::Url;

/// Script injecté par la coque dans chaque page du périmètre : il définit
/// `window.naflow.call(méthode, paramètres)` (une promesse) et `window.naflow.ready`, et
/// transporte les messages par le port que l'app donne à la page (`postWebMessage`, réservé
/// à l'origine du site). Il n'accepte qu'un port venu de l'app (`event.source === null`).
pub const SCRIPT: &str = include_str!("pont.js");

/// Repère ajouté au user-agent de la WebView : le site sait qu'il est dans l'app dès le
/// chargement (`@naflow/bridge`, `isNaflow()`).
pub const USER_AGENT_MARK: &str = " Naflow";

/// Message qui accompagne le port envoyé à la page.
pub const PORT_MESSAGE: &str = "naflow:port";

/// Taille maximale d'un message, en octets.
pub const MAX_MESSAGE: usize = 16 * 1024;

/// Méthodes ouvertes au site par défaut : elles agissent sur le téléphone sans rien révéler
/// de l'utilisateur. Ne sont **pas** ouvertes par défaut : la lecture du presse-papiers
/// (`clipboard.getString`) et les permissions (`permissions.*`), qui devront être déclarées
/// dans `naflow.toml`.
pub const DEFAULT_METHODS: &[&str] = &[
    "device.info",
    "application.info",
    "haptics.impact",
    "haptics.notification",
    "haptics.selection",
    "keepAwake.activate",
    "keepAwake.deactivate",
    "clipboard.setString",
    "linking.openURL",
    "linking.getInitialURL",
];

/// Pourquoi un message est refusé ; le code est stable, pour le JavaScript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// La page n'est pas dans le périmètre de l'app.
    Origin,
    /// Message trop gros.
    TooLarge,
    /// Message mal formé.
    Invalid,
    /// Méthode inconnue.
    UnknownMethod,
    /// Méthode connue mais pas ouverte au site.
    NotAllowed,
    /// Permission demandée sans être déclarée dans l'app (module absent de `[modules]`) :
    /// Android refuserait sans rien afficher.
    NotDeclared,
    /// La méthode a échoué (non disponible sur ce téléphone, argument refusé…).
    Failed,
}

impl Refusal {
    /// Code envoyé au JavaScript (`error.code`).
    pub fn code(self) -> &'static str {
        match self {
            Refusal::Origin => "origin",
            Refusal::TooLarge => "too_large",
            Refusal::Invalid => "invalid",
            Refusal::UnknownMethod => "unknown_method",
            Refusal::NotAllowed => "not_allowed",
            Refusal::NotDeclared => "not_declared",
            Refusal::Failed => "failed",
        }
    }
}

/// Le pont d'une coque web.
#[derive(Debug, Clone)]
pub struct Bridge {
    shell: WebShell,
    methods: Vec<String>,
    /// Permissions Android déclarées dans le manifeste de l'app ; `None` : inconnues, pas de
    /// contrôle.
    declared: Option<Vec<String>>,
}

impl Bridge {
    /// Pont de la coque `shell`, avec les méthodes [`DEFAULT_METHODS`].
    pub fn new(shell: WebShell) -> Self {
        Bridge { shell, methods: DEFAULT_METHODS.iter().map(|m| m.to_string()).collect(), declared: None }
    }

    /// Remplace la liste blanche. Une méthode inconnue est refusée ; les méthodes
    /// asynchrones (`permissions.request`) demandent [`Bridge::handle_async`].
    pub fn with_methods<S: AsRef<str>>(mut self, methods: &[S]) -> Result<Self, String> {
        let mut list = Vec::new();
        for method in methods {
            let method = method.as_ref();
            if !modules::METHODS.contains(&method) && !modules::ASYNC_METHODS.contains(&method) {
                return Err(format!("méthode « {method} » inconnue du pont"));
            }
            list.push(method.to_string());
        }
        self.methods = list;
        Ok(self)
    }

    /// Les permissions Android déclarées dans le manifeste de l'app
    /// (`"android.permission.CAMERA"`…) : `permissions.request` refuse alors tout de suite
    /// ([`Refusal::NotDeclared`]) une permission absente, au lieu d'une demande qui
    /// n'afficherait rien.
    pub fn with_declared_permissions(mut self, declared: Vec<String>) -> Self {
        self.declared = Some(declared);
        self
    }

    /// Les méthodes ouvertes au site.
    pub fn methods(&self) -> &[String] {
        &self.methods
    }

    /// Traite le message `message` envoyé par la page `page_url` ; renvoie la réponse JSON :
    /// `{"id": n, "ok": valeur}` ou `{"id": n, "error": {"code": …, "message": …}}`
    /// (`id` vaut `null` si le message est illisible).
    ///
    /// Une méthode asynchrone (`permissions.request`) n'est pas traitée ici : elle répond
    /// [`Refusal::Failed`] ; le transport doit appeler [`Bridge::handle_async`].
    pub fn handle(&self, page_url: &str, message: &str) -> String {
        match self.check(page_url, message) {
            Err((id, refusal)) => reply_json(id, Err(refusal)),
            Ok(call) if modules::ASYNC_METHODS.contains(&call.method.as_str()) => reply_json(
                call.id,
                Err((Refusal::Failed, format!("méthode « {} » asynchrone : handle_async", call.method))),
            ),
            Ok(call) => {
                let result = modules::call(&call.method, &call.params).map_err(|e| (Refusal::Failed, e));
                reply_json(call.id, result)
            }
        }
    }

    /// Comme [`Bridge::handle`], pour toutes les méthodes : renvoie la réponse tout de suite
    /// (`Some`), ou `None` pour une méthode asynchrone dont la réponse sera donnée plus tard
    /// à `reply` (sur un autre thread, quand l'utilisateur aura répondu). `reply` n'est
    /// appelé que dans ce second cas, une seule fois.
    pub fn handle_async(
        &self,
        page_url: &str,
        message: &str,
        reply: impl FnOnce(String) + Send + 'static,
    ) -> Option<String> {
        match self.check(page_url, message) {
            Err((id, refusal)) => Some(reply_json(id, Err(refusal))),
            Ok(call) if modules::ASYNC_METHODS.contains(&call.method.as_str()) => {
                if let Some(refusal) = self.undeclared(&call) {
                    return Some(reply_json(call.id, Err(refusal)));
                }
                let id = call.id;
                modules::call_async(&call.method, &call.params, move |result| {
                    reply(reply_json(id, result.map_err(|e| (Refusal::Failed, e))))
                });
                None
            }
            Ok(call) => {
                let result = modules::call(&call.method, &call.params).map_err(|e| (Refusal::Failed, e));
                Some(reply_json(call.id, result))
            }
        }
    }

    /// `permissions.request` d'une permission que le manifeste ne déclare pas : le refus, avec
    /// le module à ajouter.
    fn undeclared(&self, call: &Call) -> Option<(Refusal, String)> {
        let declared = self.declared.as_ref()?;
        if call.method != "permissions.request" {
            return None;
        }
        let name = call.params.as_str()?;
        let permission = modules::permission_from(name)?;
        if permission.android_permissions().iter().any(|p| declared.iter().any(|d| d == p)) {
            return None;
        }
        let fix = match permission.module() {
            Some(module) => format!("ajoute `{module} = {{ raison = \"…\" }}` sous [modules] dans naflow.toml"),
            None => "aucun module de naflow.toml ne la déclare encore".to_string(),
        };
        Some((Refusal::NotDeclared, format!("permission « {name} » non déclarée dans l'app : {fix}")))
    }

    /// Vérifie le message (origine, taille, forme, liste blanche) ; renvoie l'appel à faire,
    /// ou l'`id` (`null` si illisible) et le refus.
    fn check(&self, page_url: &str, message: &str) -> Result<Call, (Value, (Refusal, String))> {
        let (id, result) = self.process(page_url, message);
        match result {
            Ok((method, params)) => Ok(Call { id, method, params }),
            Err(refusal) => Err((id, refusal)),
        }
    }

    #[allow(clippy::type_complexity)]
    fn process(&self, page_url: &str, message: &str) -> (Value, Result<(String, Value), (Refusal, String)>) {
        // L'origine d'abord : une page hors périmètre n'obtient même pas l'analyse du message.
        let in_scope = Url::parse(page_url).is_ok_and(|url| self.shell.is_in_scope(&url));
        if !in_scope {
            return (Value::Null, Err((Refusal::Origin, "cette page n'a pas accès au téléphone".into())));
        }
        if message.len() > MAX_MESSAGE {
            return (Value::Null, Err((Refusal::TooLarge, format!("message de plus de {MAX_MESSAGE} octets"))));
        }
        let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(message) else {
            return (Value::Null, Err((Refusal::Invalid, "message JSON attendu : {id, method, params}".into())));
        };
        let id = match fields.get("id") {
            Some(Value::Number(n)) if n.as_u64().is_some_and(|n| n < (1 << 53)) => Value::Number(n.clone()),
            _ => return (Value::Null, Err((Refusal::Invalid, "`id` : entier positif attendu".into()))),
        };
        if let Some(extra) = fields.keys().find(|k| !matches!(k.as_str(), "id" | "method" | "params")) {
            return (id, Err((Refusal::Invalid, format!("champ « {extra} » inattendu"))));
        }
        let Some(method) = fields.get("method").and_then(Value::as_str) else {
            return (id, Err((Refusal::Invalid, "`method` : texte attendu".into())));
        };
        if !modules::METHODS.contains(&method) && !modules::ASYNC_METHODS.contains(&method) {
            return (id, Err((Refusal::UnknownMethod, format!("méthode « {method} » inconnue"))));
        }
        if !self.methods.iter().any(|m| m == method) {
            return (id, Err((Refusal::NotAllowed, format!("méthode « {method} » non ouverte au site"))));
        }
        let params = fields.get("params").cloned().unwrap_or(Value::Null);
        (id, Ok((method.to_string(), params)))
    }
}

/// Un appel accepté par la liste blanche.
struct Call {
    id: Value,
    method: String,
    params: Value,
}

/// La réponse JSON : `{"id": n, "ok": valeur}` ou `{"id": n, "error": {"code", "message"}}`.
fn reply_json(id: Value, result: Result<Value, (Refusal, String)>) -> String {
    let mut reply = Map::new();
    reply.insert("id".into(), id);
    match result {
        Ok(value) => reply.insert("ok".into(), value),
        Err((refusal, text)) => reply.insert("error".into(), json!({ "code": refusal.code(), "message": text })),
    };
    Value::Object(reply).to_string()
}

#[cfg(test)]
mod tests;
