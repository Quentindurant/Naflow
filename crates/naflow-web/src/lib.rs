//! # Coque web de Naflow
//!
//! Première brique de la [RFC 0002](https://github.com/Quentindurant/Naflow/blob/main/docs/rfc/0002-site-web-vers-app.md) :
//! transformer un site web en application mobile. Cette crate contient la partie
//! **indépendante de la plateforme** de la coque : la configuration (URL de départ,
//! périmètre) et la **politique de navigation**, c'est-à-dire la décision prise à chaque
//! lien suivi dans la WebView :
//!
//! - rester dans l'app ([`Navigation::InApp`]) ;
//! - confier le lien au système, navigateur ou autre app ([`Navigation::External`]) ;
//! - refuser ([`Navigation::Blocked`]).
//!
//! Les coques Android (WebView) et iOS (WKWebView) appelleront [`WebShell::decide`] depuis
//! leurs rappels natifs (`shouldOverrideUrlLoading`, `decidePolicyFor`) : la règle est
//! écrite et testée une seule fois, en Rust.
//!
//! ```
//! use naflow_web::{Navigation, WebShell};
//!
//! let coque = WebShell::new("https://monsite.fr/app/")?;
//! assert_eq!(coque.decide("https://monsite.fr/app/panier"), Navigation::InApp);
//! assert_eq!(coque.decide("https://monsite.fr/blog/"), Navigation::External);
//! assert_eq!(coque.decide("https://autre-site.fr/"), Navigation::External);
//! assert_eq!(coque.decide("tel:+33123456789"), Navigation::External);
//! assert_eq!(coque.decide("javascript:alert(1)"), Navigation::Blocked);
//! # Ok::<(), naflow_web::ConfigError>(())
//! ```
//!
//! ## Périmètre (`scope`)
//! La règle est celle du [Web App Manifest](https://www.w3.org/TR/appmanifest/#dfn-within-scope),
//! pour qu'une app se comporte comme la PWA du même site : une URL est **dans le
//! périmètre** si elle a la même origine (schéma, hôte, port) que le périmètre et si son
//! chemin **commence par** celui du périmètre. Comme dans le standard, c'est une
//! comparaison de chaînes : le périmètre `/app` contient aussi `/application` ; terminez-le
//! par `/` pour l'éviter. Par défaut, le périmètre est le « dossier » de l'URL de départ.
#![forbid(unsafe_code)]

use std::fmt;

pub use url::Url;

/// Ce que la coque doit faire d'une navigation demandée par la page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Navigation {
    /// La page s'ouvre dans l'app (WebView).
    InApp,
    /// Le lien est confié au système : navigateur pour le web hors périmètre, téléphone
    /// pour `tel:`, messagerie pour `mailto:`, autre app pour un schéma personnalisé.
    External,
    /// La navigation est refusée (schéma dangereux ou URL illisible).
    Blocked,
}

/// Erreur de configuration de la coque web.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// L'URL ne peut pas être lue.
    InvalidUrl {
        /// L'URL fournie.
        url: String,
        /// La raison donnée par l'analyseur d'URL.
        reason: String,
    },
    /// Seules les URL `http` et `https` peuvent servir d'URL de départ ou de périmètre.
    UnsupportedScheme {
        /// L'URL fournie.
        url: String,
    },
    /// `http://` (non chiffré) n'est accepté que pour le développement local : `localhost`,
    /// `*.localhost`, `*.local`, adresses de bouclage ou de réseau privé (dont `10.0.2.2`,
    /// l'ordinateur vu depuis l'émulateur Android). En production, utilisez `https://`.
    InsecureUrl {
        /// L'URL fournie.
        url: String,
    },
    /// L'URL de départ doit être dans le périmètre, sinon l'app s'ouvrirait sur une page
    /// qu'elle enverrait aussitôt au navigateur.
    StartUrlOutOfScope {
        /// L'URL de départ.
        start_url: String,
        /// Le périmètre demandé.
        scope: String,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::InvalidUrl { url, reason } => {
                write!(f, "URL illisible « {url} » : {reason}")
            }
            ConfigError::UnsupportedScheme { url } => {
                write!(f, "« {url} » doit commencer par http:// ou https://")
            }
            ConfigError::InsecureUrl { url } => write!(
                f,
                "« {url} » n'est pas chiffrée : utilisez https:// (http:// est réservé au développement local)"
            ),
            ConfigError::StartUrlOutOfScope { start_url, scope } => write!(
                f,
                "l'URL de départ « {start_url} » n'est pas dans le périmètre « {scope} »"
            ),
        }
    }
}

impl std::error::Error for ConfigError {}

/// Configuration de la coque web : URL de départ et périmètre de l'app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebShell {
    start_url: Url,
    scope: Url,
}

impl WebShell {
    /// Crée une coque qui s'ouvre sur `start_url` (absolue, `http` ou `https`).
    ///
    /// Le périmètre par défaut est le « dossier » de l'URL de départ, comme pour une PWA
    /// sans `scope` : `https://site.fr/app/index.html` → `https://site.fr/app/`.
    pub fn new(start_url: &str) -> Result<Self, ConfigError> {
        let start_url = parse_http(start_url, None)?;
        let scope = default_scope(&start_url);
        Ok(Self { start_url, scope })
    }

    /// Remplace le périmètre. `scope` peut être relatif à l'URL de départ (`"/"` pour tout
    /// le site). La requête et le fragment du périmètre sont ignorés, comme dans le standard.
    pub fn with_scope(mut self, scope: &str) -> Result<Self, ConfigError> {
        let mut scope = parse_http(scope, Some(&self.start_url))?;
        scope.set_query(None);
        scope.set_fragment(None);
        if !within_scope(&scope, &self.start_url) {
            return Err(ConfigError::StartUrlOutOfScope {
                start_url: self.start_url.to_string(),
                scope: scope.to_string(),
            });
        }
        self.scope = scope;
        Ok(self)
    }

    /// L'URL sur laquelle l'app s'ouvre.
    pub fn start_url(&self) -> &Url {
        &self.start_url
    }

    /// Le périmètre de l'app.
    pub fn scope(&self) -> &Url {
        &self.scope
    }

    /// `true` si `url` est dans le périmètre de l'app.
    pub fn is_in_scope(&self, url: &Url) -> bool {
        within_scope(&self.scope, url)
    }

    /// Décide du sort d'une navigation vers `target`.
    ///
    /// `target` est normalement absolue (c'est ce que transmettent les WebView) ; une URL
    /// relative est résolue par rapport à l'URL de départ.
    ///
    /// | Cible | Décision |
    /// |---|---|
    /// | `http`/`https` dans le périmètre | [`Navigation::InApp`] |
    /// | `http`/`https` hors périmètre (autre site, autre schéma, autre port) | [`Navigation::External`] |
    /// | `about:blank`, `about:srcdoc` | [`Navigation::InApp`] |
    /// | `blob:` de la même origine que le périmètre | [`Navigation::InApp`] |
    /// | `javascript:`, `data:`, `file:`, `content:`, `intent:`, autres `about:`, `blob:` d'une autre origine, URL illisible | [`Navigation::Blocked`] |
    /// | tout autre schéma (`tel:`, `mailto:`, `sms:`, `geo:`, schéma d'une app…) | [`Navigation::External`] |
    ///
    /// `data:` et `file:` sont refusés parce qu'ils permettent d'afficher dans l'app une page
    /// qui ne vient pas du site (hameçonnage, lecture de fichiers locaux) ; `intent:` parce
    /// qu'il peut lancer n'importe quel composant Android (il sera traité par des règles
    /// dédiées plus tard).
    pub fn decide(&self, target: &str) -> Navigation {
        let Ok(url) = Url::options()
            .base_url(Some(&self.start_url))
            .parse(target.trim())
        else {
            return Navigation::Blocked;
        };
        match url.scheme() {
            "http" | "https" => {
                if self.is_in_scope(&url) {
                    Navigation::InApp
                } else {
                    Navigation::External
                }
            }
            "about" => match url.path() {
                "blank" | "srcdoc" => Navigation::InApp,
                _ => Navigation::Blocked,
            },
            "blob" => {
                if url.origin() == self.scope.origin() {
                    Navigation::InApp
                } else {
                    Navigation::Blocked
                }
            }
            "javascript" | "data" | "file" | "content" | "intent" | "filesystem"
            | "view-source" | "chrome" | "ws" | "wss" => Navigation::Blocked,
            _ => Navigation::External,
        }
    }
}

/// Lit une URL `http`/`https`, éventuellement relative à `base`.
fn parse_http(input: &str, base: Option<&Url>) -> Result<Url, ConfigError> {
    let url = Url::options()
        .base_url(base)
        .parse(input.trim())
        .map_err(|e| ConfigError::InvalidUrl {
            url: input.to_string(),
            reason: e.to_string(),
        })?;
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err(ConfigError::UnsupportedScheme {
            url: input.to_string(),
        });
    }
    if url.scheme() == "http" && !is_local_dev_host(&url) {
        return Err(ConfigError::InsecureUrl {
            url: input.to_string(),
        });
    }
    Ok(url)
}

/// `true` pour un hôte de développement local, le seul cas où `http://` est accepté.
fn is_local_dev_host(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(d)) => {
            let d = d.trim_end_matches('.');
            d == "localhost" || d.ends_with(".localhost") || d.ends_with(".local")
        }
        Some(url::Host::Ipv4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        // Bouclage (::1) ou adresse locale unique (fc00::/7).
        Some(url::Host::Ipv6(ip)) => ip.is_loopback() || (ip.segments()[0] & 0xfe00) == 0xfc00,
        None => false,
    }
}

/// Périmètre par défaut du Web App Manifest : l'URL de départ privée de son dernier
/// segment de chemin, de sa requête et de son fragment.
fn default_scope(start_url: &Url) -> Url {
    let mut scope = start_url.join(".").unwrap_or_else(|_| start_url.clone());
    scope.set_query(None);
    scope.set_fragment(None);
    scope
}

/// Règle « within scope » du Web App Manifest.
fn within_scope(scope: &Url, url: &Url) -> bool {
    url.origin() == scope.origin() && url.path().starts_with(scope.path())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coque() -> WebShell {
        WebShell::new("https://monsite.fr/app/index.html?source=pwa#haut").unwrap()
    }

    #[test]
    fn perimetre_par_defaut_est_le_dossier_de_l_url_de_depart() {
        let c = coque();
        assert_eq!(c.scope().as_str(), "https://monsite.fr/app/");
        assert_eq!(
            c.start_url().as_str(),
            "https://monsite.fr/app/index.html?source=pwa#haut"
        );
        assert_eq!(
            WebShell::new("https://monsite.fr")
                .unwrap()
                .scope()
                .as_str(),
            "https://monsite.fr/"
        );
    }

    #[test]
    fn pages_du_perimetre_restent_dans_l_app() {
        let c = coque();
        for cible in [
            "https://monsite.fr/app/",
            "https://monsite.fr/app/panier?id=3#total",
            "https://MONSITE.fr:443/app/profil",
            "/app/reglages",
            "profil",
            "?onglet=2",
            "#ancre",
            "about:blank",
            "about:srcdoc",
            "blob:https://monsite.fr/0b8f5c1e-1d2a-4c3b-9e8f-123456789abc",
        ] {
            assert_eq!(c.decide(cible), Navigation::InApp, "{cible}");
        }
    }

    #[test]
    fn web_hors_perimetre_part_dans_le_navigateur() {
        let c = coque();
        for cible in [
            "https://monsite.fr/blog/",
            "https://monsite.fr/",
            "http://monsite.fr/app/",       // autre schéma = autre origine
            "https://monsite.fr:8443/app/", // autre port
            "https://api.monsite.fr/app/",  // autre sous-domaine
            "https://autre-site.fr/app/",
            "https://monsite.fr@pirate.fr/app/", // l'hôte réel est pirate.fr
            "https://monsite.fr.pirate.fr/app/",
        ] {
            assert_eq!(c.decide(cible), Navigation::External, "{cible}");
        }
    }

    #[test]
    fn schemas_systeme_confies_au_systeme() {
        let c = coque();
        for cible in [
            "tel:+33123456789",
            "mailto:contact@monsite.fr",
            "sms:+33123456789",
            "geo:48.8566,2.3522",
            "market://details?id=fr.monsite",
            "whatsapp://send?text=bonjour",
        ] {
            assert_eq!(c.decide(cible), Navigation::External, "{cible}");
        }
    }

    #[test]
    fn schemas_dangereux_et_urls_illisibles_bloques() {
        let c = coque();
        for cible in [
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "  javascript:alert(1)",
            "data:text/html,<h1>faux</h1>",
            "file:///data/data/fr.monsite/shared_prefs/secrets.xml",
            "content://com.android.contacts/contacts",
            "intent://scan/#Intent;scheme=zxing;package=com.google.zxing.client.android;end",
            "about:config",
            "blob:https://pirate.fr/0b8f5c1e-1d2a-4c3b-9e8f-123456789abc",
            "view-source:https://monsite.fr/app/",
            "wss://monsite.fr/app/socket",
            "https://[::1",
        ] {
            assert_eq!(c.decide(cible), Navigation::Blocked, "{cible}");
        }
    }

    #[test]
    fn perimetre_explicite() {
        let tout_le_site = coque().with_scope("/").unwrap();
        assert_eq!(tout_le_site.scope().as_str(), "https://monsite.fr/");
        assert_eq!(
            tout_le_site.decide("https://monsite.fr/blog/"),
            Navigation::InApp
        );

        let absolu = coque().with_scope("https://monsite.fr/app/?x=1#y").unwrap();
        assert_eq!(absolu.scope().as_str(), "https://monsite.fr/app/");

        // Comme dans le standard : comparaison de chaînes sur le chemin.
        let sans_barre = WebShell::new("https://monsite.fr/app")
            .unwrap()
            .with_scope("/app")
            .unwrap();
        assert_eq!(
            sans_barre.decide("https://monsite.fr/application"),
            Navigation::InApp
        );
        assert_eq!(
            sans_barre.decide("https://monsite.fr/blog"),
            Navigation::External
        );
    }

    #[test]
    fn http_reserve_au_developpement_local() {
        for url in [
            "http://monsite.fr/",
            "http://8.8.8.8/",
            "http://monsite.fr.localhost.evil.com/",
            "http://[2001:db8::1]/",
        ] {
            assert!(
                matches!(WebShell::new(url), Err(ConfigError::InsecureUrl { .. })),
                "{url} devrait être refusée"
            );
        }
        for url in [
            "http://localhost:3000/",
            "http://app.localhost/",
            "http://mon-mac.local:8080/",
            "http://127.0.0.1:5173/",
            "http://10.0.2.2:3000/",
            "http://192.168.1.20:3000/",
            "http://[::1]:3000/",
        ] {
            assert!(WebShell::new(url).is_ok(), "{url} devrait être acceptée");
        }
        // Un périmètre en http:// sur un site public est refusé lui aussi.
        assert!(matches!(
            WebShell::new("http://localhost/").unwrap().with_scope("http://monsite.fr/"),
            Err(ConfigError::InsecureUrl { .. })
        ));
    }

    #[test]
    fn configurations_invalides_refusees() {
        assert!(matches!(
            WebShell::new("monsite.fr"),
            Err(ConfigError::InvalidUrl { .. })
        ));
        assert!(matches!(
            WebShell::new("ftp://monsite.fr/"),
            Err(ConfigError::UnsupportedScheme { .. })
        ));
        assert!(matches!(
            WebShell::new("file:///index.html"),
            Err(ConfigError::UnsupportedScheme { .. })
        ));
        assert!(matches!(
            coque().with_scope("/boutique/"),
            Err(ConfigError::StartUrlOutOfScope { .. })
        ));
        assert!(matches!(
            coque().with_scope("https://autre-site.fr/"),
            Err(ConfigError::StartUrlOutOfScope { .. })
        ));
        let message = coque().with_scope("/boutique/").unwrap_err().to_string();
        assert!(message.contains("n'est pas dans le périmètre"), "{message}");
    }
}
