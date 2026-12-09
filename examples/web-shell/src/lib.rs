//! Exemple de coque web : un site dans une app Android, configuré par `naflow.toml`.
//!
//! ```bash
//! naflow -C examples/web-shell build android
//! ```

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
    fn coque_lue_depuis_naflow_toml() {
        let coque = web_shell();
        assert_eq!(coque.start_url().as_str(), "https://example.com/");
        assert_eq!(coque.decide("https://example.com/une-page"), Navigation::InApp);
        assert_eq!(coque.decide("https://www.iana.org/"), Navigation::External);
    }

    #[test]
    fn permission_internet_declaree() {
        let config = AppConfig::from_toml(NAFLOW_TOML).unwrap();
        assert!(config.android_permissions().contains("android.permission.INTERNET"));
    }
}
