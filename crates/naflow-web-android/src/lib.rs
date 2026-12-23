//! # Coque web Android de Naflow
//!
//! Étape B-004b de la [RFC 0002](https://github.com/Quentindurant/Naflow/blob/main/docs/rfc/0002-site-web-vers-app.md) :
//! une app Android qui affiche un site dans une **WebView plein écran**, et qui confie
//! chaque navigation à la politique de [`naflow_web::WebShell::decide`] (écrite et testée
//! en Rust) : les pages du périmètre restent dans l'app, le reste du web et les liens
//! `tel:`, `mailto:`… partent vers le navigateur ou l'app du système, les schémas
//! dangereux sont refusés.
//!
//! ```ignore
//! use naflow_web::WebShell;
//!
//! #[no_mangle]
//! fn android_main(app: android_activity::AndroidApp) {
//!     let coque = WebShell::new("https://monsite.fr/").expect("URL valide");
//!     naflow_web_android::run(app, coque);
//! }
//! ```
//!
//! ## Fonctionnement ([ADR 0011](https://github.com/Quentindurant/Naflow/blob/main/docs/adr/0011-coque-web-android-dex-embarque.md))
//! La WebView n'existe qu'en Java et doit être créée sur le thread UI. Une petite classe
//! Java (`java/dev/naflow/web/WebShell.java`, ~80 lignes) est compilée en dex au build
//! (`javac` + `d8` du SDK Android, **sans Gradle**), embarquée dans la bibliothèque Rust et
//! chargée en mémoire (`InMemoryDexClassLoader`, Android 8+). Sa méthode native `decide`
//! est implémentée ici.
//!
//! C'est l'une des **deux crates de Naflow qui contiennent du code `unsafe`** (avec
//! `naflow-android`, ADR 0011) : deux appels JNI, justifiés un par un (voir
//! `src/android.rs`). Le reste du projet garde `#![forbid(unsafe_code)]`.
#![deny(unsafe_code)]

use naflow_web::Navigation;

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
pub use android::{run, run_with, set_bridge_methods, start, start_with, StartError};
/// Réexporté pour écrire `android_main` sans dépendre directement d'`android-activity`.
#[cfg(target_os = "android")]
pub use android_activity::AndroidApp;

/// Code renvoyé à Java pour une navigation refusée. Vaut 0 : si l'implémentation native
/// échoue ou panique, JNI renvoie 0, donc la navigation est refusée (on échoue fermé).
pub const BLOCKED: i32 = 0;
/// Code renvoyé à Java pour une page qui reste dans l'app.
pub const IN_APP: i32 = 1;
/// Code renvoyé à Java pour un lien confié au système.
pub const EXTERNAL: i32 = 2;

/// Traduit une décision de navigation en code pour la classe Java.
pub fn navigation_code(navigation: Navigation) -> i32 {
    match navigation {
        Navigation::InApp => IN_APP,
        Navigation::External => EXTERNAL,
        Navigation::Blocked => BLOCKED,
    }
}

/// Apparence de la coque.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShellOptions {
    /// Couleur de lancement (ARGB, comme `android.graphics.Color`) : fond de la fenêtre et
    /// de la WebView avant le premier rendu de la page. `None` : thème clair du système.
    /// Avec `naflow.toml` : `AppConfig::launch_background()` puis `Color::to_argb()`.
    pub background_argb: Option<u32>,
}

impl ShellOptions {
    /// Arguments `(int, boolean)` passés à `WebShell.start` en Java : la couleur (bits
    /// ARGB réinterprétés en `int` signé) et sa présence.
    pub fn java_background(self) -> (i32, bool) {
        match self.background_argb {
            Some(argb) => (i32::from_ne_bytes(argb.to_ne_bytes()), true),
            None => (0, false),
        }
    }
}

/// Le pont `window.naflow` de `shell` pour les méthodes `methods` (`[web] pont` de
/// `naflow.toml`, voir `AppConfig::web_bridge_methods`) : `None` = liste par défaut ;
/// liste vide = pont coupé (`Ok(None)` : aucun script injecté).
pub fn bridge_for(
    shell: naflow_web::WebShell,
    methods: Option<&[String]>,
) -> Result<Option<naflow_web_bridge::Bridge>, String> {
    let bridge = naflow_web_bridge::Bridge::new(shell);
    match methods {
        None => Ok(Some(bridge)),
        Some([]) => Ok(None),
        Some(list) => bridge.with_methods(list).map(Some),
    }
}

/// Évènement du cycle de vie Android transmis à la WebView.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lifecycle {
    /// L'app passe en arrière-plan : la WebView suspend JavaScript, minuteries et médias.
    Pause,
    /// L'app revient au premier plan.
    Resume,
    /// L'activité est détruite : fenêtre fermée, WebView libérée.
    Destroy,
}

impl Lifecycle {
    /// Méthode statique Java (`()V`) appelée pour cet évènement.
    pub fn java_method(self) -> &'static str {
        match self {
            Lifecycle::Pause => "pause",
            Lifecycle::Resume => "resume",
            Lifecycle::Destroy => "destroy",
        }
    }
}

/// La compilation Java → dex du `build.rs`, testée ici (B-047).
#[cfg(test)]
#[path = "../build/dex.rs"]
#[allow(dead_code)]
mod dex;

#[cfg(test)]
mod dex_tests {
    use super::dex::{build_dex, DexError};
    use std::path::PathBuf;

    /// En CI (`CI` défini), le SDK Android et `javac` doivent être là : pas de test qui passe
    /// sans rien vérifier.
    fn outils_obligatoires() -> bool {
        std::env::var_os("CI").is_some()
    }

    fn dossier(nom: &str, source: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("naflow-dex-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let java = base.join("java/dev/naflow/essai");
        std::fs::create_dir_all(&java).unwrap();
        std::fs::write(java.join("Essai.java"), source).unwrap();
        let out = base.join("out");
        std::fs::create_dir_all(&out).unwrap();
        (base.join("java"), out)
    }

    #[test]
    fn java_valide_donne_un_dex() {
        let (java, out) = dossier(
            "valide",
            "package dev.naflow.essai;\npublic final class Essai { static int un() { return 1; } }\n",
        );
        match build_dex(&java, &out) {
            Ok(()) => {
                let dex = std::fs::read(out.join("classes.dex")).unwrap();
                assert!(dex.starts_with(b"dex\n"), "en-tête dex");
            }
            Err(DexError::Missing(raison)) if !outils_obligatoires() => eprintln!("outils absents : {raison}"),
            autre => panic!("{autre:?}"),
        }
    }

    #[test]
    fn java_invalide_fait_echouer_avec_le_message_de_javac() {
        let (java, out) = dossier("invalide", "package dev.naflow.essai;\npublic final class Essai { int x = ; }\n");
        match build_dex(&java, &out) {
            Err(DexError::Failed(message)) => {
                assert!(message.contains("javac") && message.contains("Essai.java"), "{message}");
                assert!(!message.contains("Picked up "), "lignes de la JVM retirées : {message}");
            }
            Err(DexError::Missing(raison)) if !outils_obligatoires() => eprintln!("outils absents : {raison}"),
            autre => panic!("une erreur Java doit faire échouer la compilation : {autre:?}"),
        }
    }

    #[test]
    fn meme_compilation_dans_naflow_android() {
        assert_eq!(include_str!("../build/dex.rs"), include_str!("../../naflow-android/build/dex.rs"));
    }
}

/// Source Java de la coque, embarquée pour les tests de cohérence avec ce fichier.
#[cfg(test)]
const JAVA_SOURCE: &str = include_str!("../java/dev/naflow/web/WebShell.java");

#[cfg(test)]
mod tests {
    use super::*;
    use naflow_web::WebShell;

    /// Valeur d'une constante `static final int NOM = valeur;` du source Java.
    fn java_constant(name: &str) -> i32 {
        let prefix = format!("static final int {name} = ");
        let line = JAVA_SOURCE.lines().find_map(|l| l.trim().strip_prefix(prefix.as_str())).unwrap_or_else(|| {
            panic!("constante {name} absente de WebShell.java");
        });
        line.trim_end_matches(';').trim().parse().expect("entier")
    }

    #[test]
    fn codes_identiques_en_rust_et_en_java() {
        assert_eq!(java_constant("BLOCKED"), BLOCKED);
        assert_eq!(java_constant("IN_APP"), IN_APP);
        assert_eq!(java_constant("EXTERNAL"), EXTERNAL);
    }

    #[test]
    fn pont_reserve_aux_pages_du_perimetre_et_a_leur_origine() {
        // Même message d'accompagnement du port en Java et dans le script Rust.
        let line = JAVA_SOURCE
            .lines()
            .find_map(|l| l.trim().strip_prefix("static final String PORT_MESSAGE = "))
            .expect("PORT_MESSAGE en Java");
        assert_eq!(line.trim_end_matches(';'), format!("\"{}\"", naflow_web_bridge::PORT_MESSAGE));
        // Branché après chaque page, seulement dans le périmètre ; port envoyé à l'origine
        // de la page (jamais « * »), après l'injection du script.
        assert!(JAVA_SOURCE
            .contains("public void onPageFinished(WebView v, String url) {\n                connectBridge(v, url);"));
        assert!(JAVA_SOURCE.contains("decide(url) != IN_APP"));
        assert!(JAVA_SOURCE
            .contains("view.postWebMessage(new WebMessage(PORT_MESSAGE, new WebMessagePort[] { port }), origin);"));
        assert!(JAVA_SOURCE.contains("v.evaluateJavascript(bridgeScript, new PortSender(v, ports[1], origin));"));
        assert!(!JAVA_SOURCE.contains("Uri.parse(\"*\")"));
        // Chaque message est jugé en Rust avec l'URL de la page affichée, sur le thread UI.
        assert!(JAVA_SOURCE.contains("new Handler(Looper.getMainLooper())"));
        assert!(
            JAVA_SOURCE.contains("bridge(current != null ? current : \"\", data != null ? data : \"\", generation)")
        );
        // Réponse différée : seulement au port de la page qui l'a demandée, sur le thread UI.
        assert!(JAVA_SOURCE.contains("final int generation = ++bridgeGeneration;"));
        assert!(JAVA_SOURCE.contains("if (generation == bridgeGeneration && bridgePort != null) {"));
        // Repère du user-agent : le même en Java, en Rust et dans @naflow/bridge.
        let mark = JAVA_SOURCE
            .lines()
            .find_map(|l| l.trim().strip_prefix("static final String USER_AGENT_MARK = "))
            .expect("USER_AGENT_MARK en Java");
        assert_eq!(mark.trim_end_matches(';'), format!("\"{}\"", naflow_web_bridge::USER_AGENT_MARK));
        assert!(JAVA_SOURCE.contains("settings.setUserAgentString(settings.getUserAgentString() + USER_AGENT_MARK);"));
        let paquet = include_str!("../../../packages/naflow-bridge/index.js");
        assert!(paquet.contains(&format!("const USER_AGENT_MARK = \"{}\";", naflow_web_bridge::USER_AGENT_MARK)));
        // d8 8.2 plante sur une classe qui implémente une interface générique (dex vide).
        assert!(!JAVA_SOURCE.contains("ValueCallback<"), "type brut obligatoire");
        // Pas d'interface Java exposée à tous les cadres de la page.
        assert!(!JAVA_SOURCE.contains("addJavascriptInterface"));
    }

    #[test]
    fn methodes_du_pont_choisies_dans_naflow_toml() {
        let shell = || WebShell::new("https://monsite.fr/").unwrap();
        // Sans liste : méthodes par défaut ; liste vide : pont coupé.
        let defaut = bridge_for(shell(), None).unwrap().unwrap();
        assert_eq!(defaut.methods().len(), naflow_web_bridge::DEFAULT_METHODS.len());
        assert!(bridge_for(shell(), Some(&[])).unwrap().is_none());
        let choix = vec!["clipboard.getString".to_string(), "device.info".to_string()];
        let pont = bridge_for(shell(), Some(&choix)).unwrap().unwrap();
        assert_eq!(pont.methods(), choix.as_slice());
        assert!(bridge_for(shell(), Some(&["fichiers.lire".to_string()])).unwrap_err().contains("inconnue"));
    }

    #[test]
    fn erreur_native_vaut_refus() {
        // Valeur par défaut d'un jint renvoyée par JNI après une erreur ou une panique.
        assert_eq!(BLOCKED, 0);
        assert_ne!(IN_APP, 0);
        assert_ne!(EXTERNAL, 0);
    }

    #[test]
    fn decisions_traduites() {
        let coque = WebShell::new("https://monsite.fr/").unwrap();
        assert_eq!(navigation_code(coque.decide("https://monsite.fr/panier")), IN_APP);
        assert_eq!(navigation_code(coque.decide("https://autre.fr/")), EXTERNAL);
        assert_eq!(navigation_code(coque.decide("tel:+33100000000")), EXTERNAL);
        assert_eq!(navigation_code(coque.decide("javascript:alert(1)")), BLOCKED);
    }

    #[test]
    fn signatures_java_attendues_par_rust() {
        // Les noms et signatures utilisés côté Rust (src/android.rs) existent bien en Java.
        assert!(JAVA_SOURCE.contains("package dev.naflow.web;"));
        assert!(JAVA_SOURCE.contains("public final class WebShell"));
        assert!(JAVA_SOURCE.contains("private static native int decide(String url);"));
        assert!(JAVA_SOURCE
            .contains("private static native String bridge(String pageUrl, String message, int generation);"));
        assert!(JAVA_SOURCE.contains("static void repondre(final int generation, final String reply)"));
        // Focus de la fenêtre de la WebView, lu pour suivre une demande de permission.
        assert!(JAVA_SOURCE.contains("static boolean aLeFocus()"));
        assert!(JAVA_SOURCE.contains(
            "public static void start(final Activity owner, final String startUrl, final int background, final boolean withBackground, final String script)"
        ));
        for event in [Lifecycle::Pause, Lifecycle::Resume, Lifecycle::Destroy] {
            let signature = format!("public static void {}(final Activity owner)", event.java_method());
            assert!(JAVA_SOURCE.contains(&signature), "méthode Java absente : {signature}");
        }
    }

    #[test]
    fn plusieurs_instances_de_l_activite_dans_le_meme_processus() {
        // Une nouvelle instance de l'activité (app rouverte dans le même processus) rappelle
        // `start` : l'ancienne WebView est fermée, et le cycle de vie ne touche que la WebView
        // de l'activité concernée.
        assert!(JAVA_SOURCE.contains("if (activity == owner && webView != null) {\n            return;"));
        assert!(JAVA_SOURCE.contains("if (activity == owner) {\n                    close();"));
        assert_eq!(JAVA_SOURCE.matches("activity == owner").count(), 4, "start, pause, resume, destroy");
        // Une instance revenue au premier plan sans WebView la retrouve (pas d'écran noir).
        assert!(JAVA_SOURCE.contains("show(owner, currentStartUrl);"));
    }

    #[test]
    fn webview_dans_sa_propre_fenetre() {
        // La fenêtre de la NativeActivity appartient au code natif (takeSurface,
        // takeInputQueue) : la WebView ne doit jamais y être posée.
        assert!(!JAVA_SOURCE.contains("activity.setContentView") && !JAVA_SOURCE.contains("owner.setContentView"));
        assert!(JAVA_SOURCE.contains("new Dialog(owner"));
        // Le bouton retour remonte l'historique avant de fermer l'app.
        assert!(JAVA_SOURCE.contains("webView.canGoBack()"));
        assert!(JAVA_SOURCE.contains("KeyEvent.KEYCODE_BACK"));
    }

    #[test]
    fn couleur_de_lancement_passee_a_java() {
        assert_eq!(ShellOptions::default().java_background(), (0, false));
        let opaque = ShellOptions { background_argb: Some(0xFF12_3456) };
        // 0xFF123456 dépasse i32::MAX : Java reçoit le même motif de bits, négatif.
        assert_eq!(opaque.java_background(), (0xFF12_3456_u32 as i32, true));
        assert!(opaque.java_background().0 < 0);
        // La fenêtre et la WebView sont peintes avant le premier rendu.
        assert!(JAVA_SOURCE.contains("view.setBackgroundColor(currentBackground);"));
        assert!(JAVA_SOURCE.contains("w.setBackgroundDrawable(new ColorDrawable(currentBackground));"));
    }
}
