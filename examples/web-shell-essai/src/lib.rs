//! App d'essai de la coque web : affiche le site de test de `site/` (servi sur la machine
//! hôte, vue par l'émulateur Android à l'adresse 10.0.2.2). Lancée par la CI ; voir
//! `scripts/essai-emulateur-coque-web.sh`.

use naflow_config::AppConfig;
use naflow_web::WebShell;

/// Le `naflow.toml` de l'app, embarqué à la compilation.
pub const NAFLOW_TOML: &str = include_str!("../naflow.toml");

/// La coque décrite par la section `[web]` de `naflow.toml`.
pub fn web_shell() -> WebShell {
    let config = AppConfig::from_toml(NAFLOW_TOML).expect("naflow.toml valide");
    config.web().cloned().expect("section [web] présente dans naflow.toml")
}

/// Point d'entrée Android (NativeActivity).
#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: naflow_web_android::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("naflow"),
    );
    naflow_web_android::run(app, web_shell());
}

#[cfg(test)]
mod tests {
    use super::*;
    use naflow_web::Navigation;

    #[test]
    fn site_de_test_et_liens_attendus_par_l_essai() {
        let coque = web_shell();
        assert_eq!(coque.start_url().as_str(), "http://10.0.2.2:8765/");
        // Le lien vers la page 2 reste dans l'app ; le « lien extérieur » (autre port, donc
        // autre origine) doit en sortir : c'est ce que l'essai sur émulateur vérifie.
        assert_eq!(coque.decide("http://10.0.2.2:8765/page2.html"), Navigation::InApp);
        assert_eq!(coque.decide("http://10.0.2.2:8766/exterieur.html"), Navigation::External);
        let accueil = include_str!("../site/index.html");
        assert!(accueil.contains(r#"href="page2.html""#));
        assert!(accueil.contains(r#"href="http://10.0.2.2:8766/exterieur.html""#));
    }

    #[test]
    fn http_local_autorise_seulement_pour_cette_app() {
        let config = AppConfig::from_toml(NAFLOW_TOML).unwrap();
        assert!(config.uses_cleartext_traffic());
        assert!(config.android_permissions().contains("android.permission.INTERNET"));
    }
}
