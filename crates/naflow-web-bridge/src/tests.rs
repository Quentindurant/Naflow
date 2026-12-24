use super::*;
use naflow_modules::haptics::{Feedback, Impact};
use naflow_modules::mock::MockBackend;

const SITE: &str = "https://boulangerie.fr/";

fn pont() -> Bridge {
    Bridge::new(WebShell::new(SITE).unwrap())
}

fn reponse(page: &str, message: &str) -> Value {
    serde_json::from_str(&pont().handle(page, message)).unwrap()
}

fn code(v: &Value) -> &str {
    v["error"]["code"].as_str().unwrap_or("aucune erreur")
}

#[test]
fn appel_autorise_depuis_le_site() {
    let simule = MockBackend::new();
    let _garde = simule.install();
    let r =
        reponse("https://boulangerie.fr/produits?x=1", r#"{"id": 7, "method": "haptics.impact", "params": "light"}"#);
    assert_eq!(r, json!({ "id": 7, "ok": null }));
    assert_eq!(simule.haptics(), [Feedback::Impact(Impact::Light)]);
    let r = reponse(SITE, r#"{"id": 8, "method": "device.info"}"#);
    assert_eq!(r["id"], 8);
    assert_eq!(r["ok"]["platform"], "android");
}

#[test]
fn origine_hors_perimetre_refusee_sans_rien_appeler() {
    let simule = MockBackend::new();
    let _garde = simule.install();
    let message = r#"{"id": 1, "method": "haptics.selection"}"#;
    for page in [
        "https://pirate.example/",
        "http://boulangerie.fr/",       // autre schéma
        "https://boulangerie.fr:8443/", // autre port
        "https://evil.boulangerie.fr/", // sous-domaine
        "https://boulangerie.fr.evil.com/",
        "data:text/html,<script>",
        "about:blank",
        "",
        "pas une adresse",
    ] {
        let r = reponse(page, message);
        assert_eq!(code(&r), "origin", "{page}");
        assert_eq!(r["id"], Value::Null, "{page} : même l'id n'est pas renvoyé");
    }
    assert!(simule.haptics().is_empty(), "aucun appel");

    // Périmètre restreint à /boutique : le reste du site n'a pas accès.
    let shell = WebShell::new("https://boulangerie.fr/boutique/").unwrap().with_scope("/boutique/").unwrap();
    let pont = Bridge::new(shell);
    assert!(pont.handle("https://boulangerie.fr/blog/", message).contains(r#""origin""#));
    assert!(pont.handle("https://boulangerie.fr/boutique/panier", message).contains(r#""ok""#));
}

#[test]
fn messages_mal_formes_ou_trop_gros() {
    let cas = [
        ("pas du json", "invalid"),
        ("[1, 2]", "invalid"),
        (r#"{"method": "device.info"}"#, "invalid"),
        (r#"{"id": -1, "method": "device.info"}"#, "invalid"),
        (r#"{"id": 1.5, "method": "device.info"}"#, "invalid"),
        (r#"{"id": "1", "method": "device.info"}"#, "invalid"),
        (r#"{"id": 9007199254740993, "method": "device.info"}"#, "invalid"),
        (r#"{"id": 1}"#, "invalid"),
        (r#"{"id": 1, "method": 3}"#, "invalid"),
        (r#"{"id": 1, "method": "device.info", "__proto__": {}}"#, "invalid"),
        (r#"{"id": 1, "method": "fichiers.lire"}"#, "unknown_method"),
        (r#"{"id": 1, "method": "clipboard.getString"}"#, "not_allowed"),
        (r#"{"id": 1, "method": "permissions.request", "params": "camera"}"#, "not_allowed"),
        (r#"{"id": 1, "method": "haptics.impact", "params": "fort"}"#, "failed"),
        (r#"{"id": 1, "method": "linking.openURL", "params": "javascript:alert(1)"}"#, "failed"),
    ];
    let simule = MockBackend::new();
    let _garde = simule.install();
    for (message, attendu) in cas {
        assert_eq!(code(&reponse(SITE, message)), attendu, "{message}");
    }
    // L'id est rendu dès qu'il est lisible, pour que le JavaScript rejette la bonne promesse.
    assert_eq!(reponse(SITE, r#"{"id": 4, "method": "fichiers.lire"}"#)["id"], 4);

    let gros = format!(r#"{{"id": 1, "method": "clipboard.setString", "params": "{}"}}"#, "a".repeat(MAX_MESSAGE));
    assert_eq!(code(&reponse(SITE, &gros)), "too_large");
    assert_eq!(simule.clipboard(), None, "rien d'écrit");
}

#[test]
fn liste_blanche_configurable() {
    let simule = MockBackend::new();
    let _garde = simule.install();
    simule.set_clipboard(Some("code promo"));
    let pont = pont().with_methods(&["clipboard.getString"]).unwrap();
    assert_eq!(pont.methods(), ["clipboard.getString"]);
    let r: Value = serde_json::from_str(&pont.handle(SITE, r#"{"id": 2, "method": "clipboard.getString"}"#)).unwrap();
    assert_eq!(r, json!({ "id": 2, "ok": "code promo" }));
    let r: Value = serde_json::from_str(&pont.handle(SITE, r#"{"id": 3, "method": "haptics.selection"}"#)).unwrap();
    assert_eq!(code(&r), "not_allowed", "plus dans la liste");

    assert!(pont.clone().with_methods(&["fichiers.lire"]).unwrap_err().contains("inconnue"));
    assert_eq!(pont.with_methods(&["permissions.request"]).unwrap().methods(), ["permissions.request"]);
}

#[test]
fn demande_de_permission_par_le_pont() {
    let simule = MockBackend::new();
    let _garde = simule.install();
    simule.answer_requests_with(naflow_modules::Permission::Camera, naflow_modules::PermissionStatus::Granted);
    let pont = pont().with_methods(&["permissions.request", "device.info"]).unwrap();
    let message = r#"{"id": 5, "method": "permissions.request", "params": "camera"}"#;

    // Réponse différée : donnée au rappel (le téléphone simulé répond tout de suite).
    let (tx, rx) = std::sync::mpsc::channel();
    assert_eq!(pont.handle_async(SITE, message, move |r| tx.send(r).unwrap()), None);
    let r: Value = serde_json::from_str(&rx.recv().unwrap()).unwrap();
    assert_eq!(r, json!({ "id": 5, "ok": "granted" }));
    assert_eq!(simule.requests(), [naflow_modules::Permission::Camera], "la fenêtre s'est affichée");

    // Une méthode synchrone répond tout de suite, sans le rappel.
    let r = pont.handle_async(SITE, r#"{"id": 6, "method": "device.info"}"#, |_| panic!("pas de rappel"));
    assert_eq!(serde_json::from_str::<Value>(&r.unwrap()).unwrap()["id"], 6);

    // Les refus aussi, et rien n'est demandé.
    let r = pont.handle_async("https://pirate.example/", message, |_| panic!("pas de rappel")).unwrap();
    assert_eq!(code(&serde_json::from_str(&r).unwrap()), "origin");
    let r = pont.handle_async(SITE, r#"{"id": 7, "method": "permissions.request", "params": "fusée"}"#, |r| {
        assert!(r.contains("inconnue"), "{r}");
    });
    assert_eq!(r, None, "erreur du module rendue par le rappel");
    let defaut = self::pont();
    let r = defaut.handle_async(SITE, message, |_| panic!("pas de rappel")).unwrap();
    assert_eq!(code(&serde_json::from_str(&r).unwrap()), "not_allowed", "pas ouverte par défaut");
    assert_eq!(simule.requests().len(), 1);

    // `handle` (synchrone) ne traite pas une méthode asynchrone.
    let r: Value = serde_json::from_str(&pont.handle(SITE, message)).unwrap();
    assert_eq!(code(&r), "failed");
    assert!(r["error"]["message"].as_str().unwrap().contains("handle_async"));
}

#[test]
fn methodes_par_defaut_ne_lisent_rien_de_l_utilisateur() {
    for m in DEFAULT_METHODS {
        assert!(naflow_modules::json::METHODS.contains(m), "{m} existe");
        assert!(!m.starts_with("permissions.") && *m != "clipboard.getString", "{m}");
    }
}

/// Le script `window.naflow` dans Node (`tests/pont.test.mjs`). Node requis : lancé en CI
/// par `cargo test -p naflow-web-bridge --release -- --ignored`.
#[test]
#[ignore = "demande Node"]
fn script_du_pont_dans_node() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let sortie = std::process::Command::new("node")
        .args(["--test", "--test-timeout=10000", "tests/pont.test.mjs"])
        .current_dir(dir)
        .output()
        .expect("node introuvable");
    let texte = String::from_utf8_lossy(&sortie.stdout);
    assert!(sortie.status.success(), "{texte}\n{}", String::from_utf8_lossy(&sortie.stderr));
    assert!(texte.contains("# pass 3") && texte.contains("# fail 0"), "{texte}");
}

#[test]
fn script_et_message_du_port_coherents() {
    assert!(SCRIPT.contains(&format!("event.data !== \"{PORT_MESSAGE}\"")));
    assert!(SCRIPT.contains("event.source !== null"), "seul un port venu de l'app est accepté");
}

#[test]
fn naflow_toml_accepte_exactement_les_methodes_du_pont() {
    let modules: Vec<&str> =
        naflow_modules::json::METHODS.iter().chain(naflow_modules::json::ASYNC_METHODS).copied().collect();
    assert_eq!(naflow_config::BRIDGE_METHODS, modules.as_slice());
}

#[test]
fn permission_non_declaree_refusee_tout_de_suite() {
    let simule = MockBackend::new();
    let _garde = simule.install();
    let pont = pont()
        .with_methods(&["permissions.request"])
        .unwrap()
        .with_declared_permissions(vec!["android.permission.INTERNET".into(), "android.permission.CAMERA".into()]);
    let demande = |permission: &str| {
        let message = format!(r#"{{"id": 1, "method": "permissions.request", "params": "{permission}"}}"#);
        let (tx, rx) = std::sync::mpsc::channel();
        match pont.handle_async(SITE, &message, move |r| tx.send(r).unwrap()) {
            Some(immediate) => serde_json::from_str::<Value>(&immediate).unwrap(),
            None => serde_json::from_str::<Value>(&rx.recv().unwrap()).unwrap(),
        }
    };
    // Déclarée : demandée normalement.
    assert_eq!(demande("camera")["ok"], "granted");
    // Non déclarée : refus immédiat, sans fenêtre, avec le module à ajouter.
    let r = demande("microphone");
    assert_eq!(code(&r), "not_declared");
    let message = r["error"]["message"].as_str().unwrap();
    assert!(message.contains("microphone = { raison = \"…\" }") && message.contains("[modules]"), "{message}");
    let r = demande("locationBackground");
    assert_eq!(code(&r), "not_declared");
    assert!(r["error"]["message"].as_str().unwrap().contains("aucun module"));
    assert_eq!(simule.requests(), [naflow_modules::Permission::Camera], "aucune demande pour les non déclarées");
    // Permission inconnue : erreur du module, comme avant.
    assert!(demande("fusée")["error"]["message"].as_str().unwrap().contains("inconnue"));
    // Sans liste du manifeste (hors Android, tests) : pas de contrôle.
    let sans_liste = self::pont().with_methods(&["permissions.request"]).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let m = r#"{"id": 2, "method": "permissions.request", "params": "microphone"}"#;
    assert_eq!(sans_liste.handle_async(SITE, m, move |r| tx.send(r).unwrap()), None);
    assert!(rx.recv().unwrap().contains("\"ok\""));
}
