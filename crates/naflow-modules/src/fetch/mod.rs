//! `fetch` (RFC 0007) : la **politique** de sécurité, vérifiée avant tout envoi et à chaque
//! redirection (B-106b1), et le **client** qui l'applique (B-106b2a, desktop ; Android et iOS
//! en phase F2). La politique est pure, sans réseau, testable seule.
//!
//! Rien n'est autorisé par défaut :
//! - HTTPS seulement, vers un hôte **déclaré** (`[modules] fetch = { hotes = [...] }`) ;
//!   `*.domaine` autorise ses sous-domaines, pas le domaine lui-même ;
//! - `localhost`, `127.0.0.1` et `10.0.2.2` (l'hôte vu de l'émulateur Android) sont permis
//!   en développement seulement, même en `http://` ;
//! - en-têtes posés par le client ou dangereux interdits (`Host`, `Cookie`, `Proxy-*`,
//!   `Sec-*`…), corps envoyé et réponse bornés ;
//! - redirections : 5 au plus, jamais de `https` vers `http` ni vers un hôte non déclaré.
//!   Au changement d'origine, `Authorization` est retiré ; une 303 (ou une 301/302 à un
//!   `POST`) se suit en `GET` sans corps, comme le standard fetch.

use std::time::Duration;

use url::Url;

pub(crate) mod client;

/// Nombre de certificats racine du système chargés pour TLS (diagnostic ; 0 : aucune
/// connexion HTTPS ne peut aboutir). Pas sur iOS, qui ne donne pas la liste de ses autorités :
/// c'est le système qui juge chaque chaîne (ADR 0019).
#[cfg(not(target_os = "ios"))]
pub fn root_certificate_count() -> usize {
    client::root_certs().len()
}

/// Délai pour établir la connexion.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Délai pour la réponse complète (redirections comprises).
pub const TOTAL_TIMEOUT: Duration = Duration::from_secs(30);
/// Taille maximale des en-têtes d'une réponse (64 Kio).
pub const MAX_RESPONSE_HEADERS: usize = 64 * 1024;

/// Une requête.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

impl Request {
    /// `GET url`, sans en-tête.
    pub fn get(url: impl Into<String>) -> Self {
        Request { method: "GET".into(), url: url.into(), headers: Vec::new(), body: None }
    }
}

/// Une réponse (un statut 404 ou 500 n'est pas une erreur, comme dans le navigateur).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    /// Noms en minuscules.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// L'adresse finale, après les redirections.
    pub url: String,
}

impl Response {
    /// Valeur d'un en-tête (nom sans casse).
    pub fn header(&self, name: &str) -> Option<&str> {
        let name = name.to_ascii_lowercase();
        self.headers.iter().find(|(n, _)| *n == name).map(|(_, v)| v.as_str())
    }
}

/// Pourquoi une requête n'a pas abouti.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FetchError {
    /// Refusée par la politique, avant tout envoi (ou à une redirection).
    Policy(PolicyError),
    /// Le délai est écoulé.
    Timeout,
    /// La réponse dépasse la taille maximale.
    TooLarge(u64),
    /// Réseau, TLS, réponse illisible…
    Network(String),
    /// Pas de client sur cette plateforme (encore).
    Unsupported,
    /// Le module n'est pas déclaré dans `naflow.toml` (aucune politique installée).
    NotDeclared,
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::Policy(e) => e.fmt(f),
            FetchError::Timeout => write!(f, "délai écoulé"),
            FetchError::TooLarge(max) => {
                write!(f, "réponse trop grosse ({max} octets au maximum : taille_max de naflow.toml)")
            }
            FetchError::Network(e) => write!(f, "réseau : {e}"),
            FetchError::Unsupported => write!(f, "fetch n'est pas encore disponible sur cette plateforme"),
            FetchError::NotDeclared => {
                write!(f, "fetch n'est pas déclaré : ajoute [modules] fetch = {{ hotes = [...] }} à naflow.toml")
            }
        }
    }
}

impl std::error::Error for FetchError {}

impl From<PolicyError> for FetchError {
    fn from(e: PolicyError) -> Self {
        FetchError::Policy(e)
    }
}

/// Ce qui reçoit la réponse, **sur le thread de l'interface**.
pub type Callback = Box<dyn FnOnce(Result<Response, FetchError>) + Send>;

thread_local! {
    /// La politique de l'app (lue dans `naflow.toml`), pour le thread de l'interface.
    static POLICY: std::cell::RefCell<Option<Policy>> = const { std::cell::RefCell::new(None) };
}

/// Envoie une requête par un client réseau.
type Transport = fn(&Policy, Request, Callback);

/// Le client réseau, installé par [`configure`]. Seule `configure` le nomme : une app qui ne
/// déclare pas `fetch` ne l'appelle pas, et l'éditeur de liens retire `ureq`, `rustls` et
/// `ring` de son binaire (mesuré : +0,9 Mo sur l'APK de la démo sinon).
static TRANSPORT: std::sync::OnceLock<Transport> = std::sync::OnceLock::new();

/// Installe la politique de l'app pour le thread courant (celui de l'interface), et le client
/// réseau de la plateforme. Sans elle, `fetch` refuse tout : le module n'est pas déclaré dans
/// `naflow.toml`.
pub fn configure(policy: Policy) {
    let _ = TRANSPORT.set(client::spawn);
    POLICY.with(|p| *p.borrow_mut() = Some(policy));
}

/// Le client réseau installé par [`configure`], ou `Unsupported` s'il ne l'est pas.
pub(crate) fn send(policy: &Policy, request: Request, done: Callback) {
    match TRANSPORT.get() {
        Some(transport) => transport(policy, request, done),
        None => done(Err(FetchError::Unsupported)),
    }
}

/// La politique installée sur ce thread, s'il y en a une.
pub fn policy() -> Option<Policy> {
    POLICY.with(|p| p.borrow().clone())
}

/// Envoie `request` ; `done` reçoit la réponse **sur le thread de l'interface** (par la file
/// de l'ADR 0014), à la frame suivante. Une requête refusée par la politique ne part pas :
/// `done` est appelé tout de suite.
pub fn fetch(request: Request, done: impl FnOnce(Result<Response, FetchError>) + Send + 'static) {
    let Some(policy) = policy() else {
        return done(Err(FetchError::NotDeclared));
    };
    if let Err(e) = policy.check_request(&request.method, &request.url, &request.headers, request.body.as_deref()) {
        return done(Err(e.into()));
    }
    crate::backend().fetch(&policy, request, Box::new(done));
}

/// Taille maximale d'un corps de réponse, par défaut (10 Mio).
pub const DEFAULT_MAX_RESPONSE: u64 = 10 * 1024 * 1024;
/// Taille maximale d'un corps envoyé (1 Mio).
pub const MAX_REQUEST_BODY: usize = 1024 * 1024;
/// Redirections suivies au plus.
pub const MAX_REDIRECTS: u8 = 5;
/// Hôtes de développement : la machine elle-même, et l'hôte vu de l'émulateur Android.
pub const DEV_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "10.0.2.2"];

/// En-têtes qu'une app ne pose pas elle-même (comparés sans tenir compte de la casse) :
/// posés par le client, ou qui contourneraient la politique.
const FORBIDDEN_HEADERS: [&str; 9] =
    ["host", "cookie", "cookie2", "connection", "content-length", "transfer-encoding", "keep-alive", "upgrade", "te"];
/// Préfixes interdits : `Proxy-Authorization`… et les en-têtes `Sec-*` du navigateur.
const FORBIDDEN_PREFIXES: [&str; 2] = ["proxy-", "sec-"];
/// En-têtes qui portent un secret : retirés quand une redirection change d'origine.
const CREDENTIAL_HEADERS: [&str; 1] = ["authorization"];

/// Méthodes permises.
const METHODS: [&str; 7] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];

/// Une règle d'hôte déclarée : nom exact, ou sous-domaines (`*.domaine`).
#[derive(Clone, Debug, PartialEq, Eq)]
enum HostRule {
    Exact(String),
    Subdomains(String),
}

impl HostRule {
    fn matches(&self, host: &str) -> bool {
        match self {
            HostRule::Exact(h) => host == h,
            HostRule::Subdomains(domain) => host.strip_suffix(domain.as_str()).is_some_and(|p| p.ends_with('.')),
        }
    }
}

/// La politique d'une app : ses hôtes déclarés, et le mode (développement ou publication).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Policy {
    rules: Vec<HostRule>,
    dev: bool,
    max_response: u64,
    timeout: Duration,
}

/// Pourquoi une requête est refusée : le message dit quoi faire.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PolicyError {
    /// L'adresse ne se lit pas.
    BadUrl(String),
    /// Autre schéma que `https` (ou `http` vers un hôte de développement, en développement).
    Scheme(String),
    /// Hôte non déclaré dans `naflow.toml`.
    Host(String),
    /// Hôte de développement hors du mode développement.
    DevHost(String),
    /// Méthode inconnue.
    Method(String),
    /// En-tête interdit.
    Header(String),
    /// Corps envoyé trop gros.
    Body(usize),
    /// Trop de redirections.
    Redirects,
    /// Redirection de `https` vers `http`.
    Downgrade(String),
}

impl std::fmt::Display for PolicyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PolicyError::BadUrl(u) => write!(f, "adresse illisible : {u}"),
            PolicyError::Scheme(s) => {
                write!(f, "schéma « {s} » refusé : https seulement (http vers localhost en développement)")
            }
            PolicyError::Host(h) => {
                write!(f, "hôte « {h} » non déclaré : ajoute-le à [modules] fetch = {{ hotes = [...] }} de naflow.toml")
            }
            PolicyError::DevHost(h) => write!(f, "« {h} » n'est permis qu'en développement"),
            PolicyError::Method(m) => write!(f, "méthode « {m} » refusée"),
            PolicyError::Header(h) => write!(f, "en-tête « {h} » interdit (posé par le client, ou dangereux)"),
            PolicyError::Body(n) => write!(f, "corps envoyé trop gros ({n} octets, {MAX_REQUEST_BODY} au maximum)"),
            PolicyError::Redirects => write!(f, "plus de {MAX_REDIRECTS} redirections"),
            PolicyError::Downgrade(u) => write!(f, "redirection de https vers http refusée : {u}"),
        }
    }
}

impl std::error::Error for PolicyError {}

/// Ce qu'il faut faire d'une redirection permise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Redirect {
    /// L'adresse suivante.
    pub url: Url,
    /// La méthode à utiliser (`GET` après une 303, ou une 301/302 à un `POST`).
    pub method: String,
    /// `false` : le corps n'est pas renvoyé.
    pub keep_body: bool,
    /// En-têtes à retirer (l'origine change : plus de secret).
    pub strip: Vec<String>,
}

impl Policy {
    /// La politique de ces hôtes déclarés (déjà validés par `naflow check` : `api.x.fr`,
    /// `*.x.fr`). `dev` : build de développement (`naflow run`, débogage).
    pub fn new(hosts: &[String], dev: bool) -> Self {
        let rules = hosts
            .iter()
            .map(|h| {
                let h = h.trim().to_ascii_lowercase();
                match h.strip_prefix("*.") {
                    Some(domain) => HostRule::Subdomains(domain.to_string()),
                    None => HostRule::Exact(h),
                }
            })
            .collect();
        Policy { rules, dev, max_response: DEFAULT_MAX_RESPONSE, timeout: TOTAL_TIMEOUT }
    }

    /// Change la taille maximale d'une réponse (`taille_max` de `naflow.toml`).
    pub fn with_max_response(mut self, bytes: u64) -> Self {
        self.max_response = bytes;
        self
    }

    /// Taille maximale d'un corps de réponse.
    pub fn max_response(&self) -> u64 {
        self.max_response
    }

    /// Change le délai total (tests).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Délai total d'une requête, redirections comprises.
    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    /// L'adresse est-elle permise ? Rend l'adresse lue.
    pub fn check_url(&self, url: &str) -> Result<Url, PolicyError> {
        let parsed = Url::parse(url).map_err(|_| PolicyError::BadUrl(url.to_string()))?;
        if !parsed.username().is_empty() || parsed.password().is_some() {
            // Un secret dans l'adresse finirait dans les journaux : `Authorization` est fait pour ça.
            return Err(PolicyError::BadUrl("identifiants dans l'adresse (utilise l'en-tête Authorization)".into()));
        }
        let host = parsed.host_str().unwrap_or_default().trim_end_matches('.').to_ascii_lowercase();
        let dev_host = DEV_HOSTS.contains(&host.trim_start_matches('[').trim_end_matches(']'));
        match parsed.scheme() {
            "https" => {}
            "http" if dev_host && self.dev => {}
            other => return Err(PolicyError::Scheme(other.to_string())),
        }
        if dev_host {
            return if self.dev { Ok(parsed) } else { Err(PolicyError::DevHost(host)) };
        }
        if self.rules.iter().any(|r| r.matches(&host)) {
            Ok(parsed)
        } else {
            Err(PolicyError::Host(host))
        }
    }

    /// La requête entière est-elle permise : adresse, méthode, en-têtes, corps ?
    pub fn check_request(
        &self,
        method: &str,
        url: &str,
        headers: &[(String, String)],
        body: Option<&[u8]>,
    ) -> Result<Url, PolicyError> {
        let parsed = self.check_url(url)?;
        let method = method.to_ascii_uppercase();
        if !METHODS.contains(&method.as_str()) {
            return Err(PolicyError::Method(method));
        }
        for (name, value) in headers {
            let lower = name.to_ascii_lowercase();
            let invalid = name.is_empty()
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
                || value.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0);
            if invalid
                || FORBIDDEN_HEADERS.contains(&lower.as_str())
                || FORBIDDEN_PREFIXES.iter().any(|p| lower.starts_with(p))
            {
                return Err(PolicyError::Header(name.clone()));
            }
        }
        match body {
            Some(b) if b.len() > MAX_REQUEST_BODY => Err(PolicyError::Body(b.len())),
            _ => Ok(parsed),
        }
    }

    /// La redirection numéro `count` (1 pour la première), de `from` vers `location`
    /// (relative ou absolue), après la réponse `status` à `method` : permise, et comment la
    /// suivre ?
    pub fn check_redirect(
        &self,
        from: &Url,
        location: &str,
        status: u16,
        method: &str,
        count: u8,
    ) -> Result<Redirect, PolicyError> {
        if count > MAX_REDIRECTS {
            return Err(PolicyError::Redirects);
        }
        let next = from.join(location).map_err(|_| PolicyError::BadUrl(location.to_string()))?;
        if from.scheme() == "https" && next.scheme() == "http" {
            return Err(PolicyError::Downgrade(next.to_string()));
        }
        let next = self.check_url(next.as_str())?;
        let method = method.to_ascii_uppercase();
        // Comme le standard fetch : 303 → GET (sauf HEAD) ; 301/302 → GET pour un POST.
        let to_get = (status == 303 && method != "HEAD") || (matches!(status, 301 | 302) && method == "POST");
        let same_origin = from.origin() == next.origin();
        Ok(Redirect {
            method: if to_get { "GET".into() } else { method },
            keep_body: !to_get,
            strip: if same_origin { Vec::new() } else { CREDENTIAL_HEADERS.iter().map(|h| h.to_string()).collect() },
            url: next,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn politique(dev: bool) -> Policy {
        Policy::new(&["api.boulangerie.fr".into(), "*.cdn.boulangerie.fr".into()], dev)
    }

    #[test]
    fn https_vers_un_hote_declare_seulement() {
        let p = politique(false);
        assert!(p.check_url("https://api.boulangerie.fr/produits").is_ok());
        assert!(p.check_url("https://API.Boulangerie.fr./produits").is_ok(), "casse et point final");
        assert!(p.check_url("https://api.boulangerie.fr:8443/x").is_ok(), "le port est celui de l'URL");
        assert_eq!(
            p.check_url("http://api.boulangerie.fr/x"),
            Err(PolicyError::Scheme("http".into())),
            "pas de trafic en clair"
        );
        assert_eq!(p.check_url("https://evil.fr/x"), Err(PolicyError::Host("evil.fr".into())));
        assert_eq!(
            p.check_url("https://api.boulangerie.fr.evil.fr/x"),
            Err(PolicyError::Host("api.boulangerie.fr.evil.fr".into())),
            "un suffixe ne trompe pas la liste"
        );
        assert_eq!(p.check_url("ftp://api.boulangerie.fr/"), Err(PolicyError::Scheme("ftp".into())));
        assert_eq!(p.check_url("file:///etc/passwd"), Err(PolicyError::Scheme("file".into())));
        assert!(matches!(p.check_url("pas une adresse"), Err(PolicyError::BadUrl(_))));
        assert!(matches!(p.check_url("https://moi:secret@api.boulangerie.fr/"), Err(PolicyError::BadUrl(_))));
        assert!(PolicyError::Host("x.fr".into())
            .to_string()
            .contains("ajoute-le à [modules] fetch = { hotes = [...] }"));
    }

    #[test]
    fn sous_domaines_avec_l_etoile() {
        let p = politique(false);
        assert!(p.check_url("https://img.cdn.boulangerie.fr/a.png").is_ok());
        assert!(p.check_url("https://a.b.cdn.boulangerie.fr/").is_ok(), "à toute profondeur");
        assert_eq!(
            p.check_url("https://cdn.boulangerie.fr/"),
            Err(PolicyError::Host("cdn.boulangerie.fr".into())),
            "`*.domaine` n'autorise pas le domaine lui-même"
        );
        assert_eq!(
            p.check_url("https://xcdn.boulangerie.fr/"),
            Err(PolicyError::Host("xcdn.boulangerie.fr".into())),
            "un sous-domaine, pas un suffixe de nom"
        );
    }

    #[test]
    fn hotes_de_developpement() {
        let dev = politique(true);
        for url in
            ["http://localhost:3000/api", "http://127.0.0.1:4000/", "http://10.0.2.2:4000/", "https://localhost/"]
        {
            assert!(dev.check_url(url).is_ok(), "{url} en développement");
        }
        let publication = politique(false);
        assert_eq!(publication.check_url("https://localhost/"), Err(PolicyError::DevHost("localhost".into())));
        assert_eq!(publication.check_url("http://127.0.0.1:4000/"), Err(PolicyError::Scheme("http".into())));
        assert_eq!(
            dev.check_url("http://192.168.1.20:4000/"),
            Err(PolicyError::Scheme("http".into())),
            "seuls les hôtes de développement connus passent en clair"
        );
    }

    #[test]
    fn methodes_en_tetes_et_corps() {
        let p = politique(false);
        let url = "https://api.boulangerie.fr/commandes";
        let ok = |headers: &[(&str, &str)]| {
            let headers: Vec<(String, String)> = headers.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
            p.check_request("post", url, &headers, Some(b"{}"))
        };
        assert!(ok(&[("Content-Type", "application/json"), ("Authorization", "Bearer x")]).is_ok());
        for interdit in
            ["Host", "cookie", "Content-Length", "Transfer-Encoding", "Proxy-Authorization", "Sec-Fetch-Mode"]
        {
            assert_eq!(ok(&[(interdit, "x")]), Err(PolicyError::Header(interdit.into())), "{interdit}");
        }
        assert!(
            matches!(ok(&[("X-Ok", "a\r\nHost: evil.fr")]), Err(PolicyError::Header(_))),
            "pas d'injection d'en-tête"
        );
        assert!(matches!(ok(&[("Mauvais nom", "x")]), Err(PolicyError::Header(_))));
        assert_eq!(p.check_request("TRACE", url, &[], None), Err(PolicyError::Method("TRACE".into())));
        let gros = vec![0u8; MAX_REQUEST_BODY + 1];
        assert_eq!(p.check_request("POST", url, &[], Some(&gros)), Err(PolicyError::Body(MAX_REQUEST_BODY + 1)));
        assert_eq!(p.max_response(), DEFAULT_MAX_RESPONSE);
        assert_eq!(politique(false).with_max_response(42).max_response(), 42);
    }

    #[test]
    fn redirections() {
        let p = politique(true);
        let api = Url::parse("https://api.boulangerie.fr/commandes").unwrap();
        // Même origine : tout est gardé.
        let r = p.check_redirect(&api, "/commandes/2", 307, "POST", 1).unwrap();
        assert_eq!(
            (r.url.as_str(), r.method.as_str(), r.keep_body),
            ("https://api.boulangerie.fr/commandes/2", "POST", true)
        );
        assert!(r.strip.is_empty());
        // Autre hôte déclaré : Authorization retiré (un sous-domaine mal configuré ne reçoit pas le jeton).
        let r = p.check_redirect(&api, "https://img.cdn.boulangerie.fr/a", 302, "GET", 1).unwrap();
        assert_eq!(r.strip, ["authorization"]);
        // Autre port : autre origine.
        let r = p.check_redirect(&api, "https://api.boulangerie.fr:8443/a", 307, "GET", 1).unwrap();
        assert_eq!(r.strip, ["authorization"]);
        // 303 → GET sans corps ; 301/302 → GET pour un POST ; 307/308 gardent tout.
        let r = p.check_redirect(&api, "/ok", 303, "PUT", 1).unwrap();
        assert_eq!((r.method.as_str(), r.keep_body), ("GET", false));
        let r = p.check_redirect(&api, "/ok", 303, "HEAD", 1).unwrap();
        assert_eq!(r.method, "HEAD");
        let r = p.check_redirect(&api, "/ok", 301, "POST", 1).unwrap();
        assert_eq!((r.method.as_str(), r.keep_body), ("GET", false));
        let r = p.check_redirect(&api, "/ok", 302, "PUT", 1).unwrap();
        assert_eq!((r.method.as_str(), r.keep_body), ("PUT", true));
        let r = p.check_redirect(&api, "/ok", 308, "POST", 1).unwrap();
        assert_eq!((r.method.as_str(), r.keep_body), ("POST", true));
        // Refus : https → http (même vers localhost en développement), hôte non déclaré, trop de sauts.
        assert!(matches!(p.check_redirect(&api, "http://localhost/", 302, "GET", 1), Err(PolicyError::Downgrade(_))));
        assert_eq!(p.check_redirect(&api, "https://evil.fr/", 302, "GET", 1), Err(PolicyError::Host("evil.fr".into())));
        assert_eq!(p.check_redirect(&api, "/ok", 302, "GET", MAX_REDIRECTS + 1), Err(PolicyError::Redirects));
        // localhost → 127.0.0.1 (deux hôtes de développement) : autre origine.
        let local = Url::parse("http://localhost:4000/a").unwrap();
        let r = p.check_redirect(&local, "http://127.0.0.1:4000/b", 302, "GET", 1).unwrap();
        assert_eq!(r.strip, ["authorization"]);
    }

    /// Les hôtes acceptés par `naflow.toml` sont ceux que la politique de `fetch` sait lire.
    #[test]
    fn hotes_de_fetch_lus_par_la_politique() {
        let c = naflow_config::AppConfig::from_toml("[app]\nnom = \"App\"\nidentifiant = \"fr.exemple.app\"\nversion = \"1.0.0\"\n[modules]\nfetch = { hotes = [\"api.x.fr\", \"*.cdn.x.fr\"] }\n").unwrap();
        let politique = Policy::new(&c.modules()[&naflow_config::Module::Fetch].hosts, false);
        assert!(politique.check_url("https://api.x.fr/a").is_ok());
        assert!(politique.check_url("https://img.cdn.x.fr/a").is_ok());
        assert!(politique.check_url("https://x.fr/a").is_err());
    }

    /// L'API asynchrone, avec le téléphone simulé : sans déclaration, rien ne part ; une
    /// requête refusée par la politique n'atteint pas le backend.
    #[test]
    fn fetch_passe_par_la_politique_puis_le_backend() {
        use std::sync::mpsc;
        let telephone = crate::mock::MockBackend::new();
        let _garde = telephone.install();
        let appel = |request: Request| {
            let (envoi, recu) = mpsc::channel();
            super::fetch(request, move |r| envoi.send(r).unwrap());
            recu.recv().unwrap()
        };
        assert_eq!(appel(Request::get("https://api.x.fr/a")), Err(FetchError::NotDeclared));
        assert!(FetchError::NotDeclared.to_string().contains("[modules] fetch = { hotes = [...] }"));

        configure(Policy::new(&["api.x.fr".into()], false));
        let reponse = Response { status: 200, headers: vec![], body: b"[]".to_vec(), url: "https://api.x.fr/a".into() };
        telephone.answer_fetch("https://api.x.fr/a", reponse.clone());
        assert_eq!(appel(Request::get("https://api.x.fr/a")), Ok(reponse));
        assert_eq!(
            appel(Request::get("https://evil.fr/")),
            Err(FetchError::Policy(PolicyError::Host("evil.fr".into())))
        );
        assert!(matches!(appel(Request::get("https://api.x.fr/autre")), Err(FetchError::Network(_))));
        let vues: Vec<String> = telephone.fetched().into_iter().map(|r| r.url).collect();
        assert_eq!(
            vues,
            ["https://api.x.fr/a", "https://api.x.fr/autre"],
            "la requête refusée n'a pas atteint le backend"
        );
    }
}
