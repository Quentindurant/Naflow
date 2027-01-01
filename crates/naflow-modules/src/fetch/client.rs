//! Le client HTTP de `fetch` sur desktop (B-106b2a), Android (B-106e1) et iOS (B-106e2) :
//! `ureq` + `rustls` (`ring`). La confiance TLS vient du système : ses certificats racine sur
//! desktop et Android, le Security framework (`SecTrust`) sur iOS, qui ne donne pas la liste
//! de ses autorités (ADR 0019). Bloquant : il tourne sur un thread de travail, jamais sur
//! celui de l'interface.
//!
//! Les redirections ne sont **pas** suivies par `ureq` : chacune repasse par
//! [`Policy::check_redirect`] (hôte déclaré, pas de https→http, `Authorization` retiré au
//! changement d'origine, 303 en `GET`).

use std::io::Read;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use super::{FetchError, Policy, Request, Response, CONNECT_TIMEOUT, MAX_RESPONSE_HEADERS};

/// Les certificats racine du système, lus une fois. Un certificat illisible est ignoré ;
/// sans aucun, la connexion TLS échoue avec une erreur claire (pas de repli sur une liste
/// embarquée).
#[cfg(not(target_os = "ios"))]
pub(crate) fn root_certs() -> Arc<Vec<ureq::tls::Certificate<'static>>> {
    static ROOTS: OnceLock<Arc<Vec<ureq::tls::Certificate<'static>>>> = OnceLock::new();
    ROOTS
        .get_or_init(|| {
            Arc::new(system_roots().iter().map(|der| ureq::tls::Certificate::from_der(der).to_owned()).collect())
        })
        .clone()
}

/// Desktop : le magasin du système (`rustls-native-certs`).
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn system_roots() -> Vec<Vec<u8>> {
    rustls_native_certs::load_native_certs().certs.iter().map(|c| c.as_ref().to_vec()).collect()
}

/// Android : le magasin du système, un fichier PEM par autorité (ADR 0016). Depuis Android 14,
/// il est mis à jour par le module Conscrypt (`/apex/…`) ; avant, `/system/etc/security`. Les
/// autorités ajoutées par l'utilisateur ne sont pas lues (comme une app qui ne les déclare pas
/// dans sa configuration de sécurité réseau).
#[cfg(target_os = "android")]
fn system_roots() -> Vec<Vec<u8>> {
    android_roots(&["/apex/com.android.conscrypt/cacerts", "/system/etc/security/cacerts"])
}

/// Les certificats du premier dossier qui en contient (fichiers PEM, texte autour ignoré).
#[cfg(any(target_os = "android", test))]
fn android_roots(dirs: &[&str]) -> Vec<Vec<u8>> {
    use rustls_pki_types::pem::PemObject;
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        let mut certs = Vec::new();
        for entry in entries.flatten() {
            let Ok(data) = std::fs::read(entry.path()) else { continue };
            certs
                .extend(rustls_pki_types::CertificateDer::pem_slice_iter(&data).flatten().map(|c| c.as_ref().to_vec()));
        }
        if !certs.is_empty() {
            return certs;
        }
    }
    Vec::new()
}

/// `ring`, choisi par la RFC 0007 : ni cmake ni NASM pour compiler vers Android et iOS.
/// rustls 0.23.48 le marque obsolète car il n'offre pas d'échange de clés post-quantique
/// (`aws-lc-rs`, si) : à revoir en F2 (B-106 dans le backlog).
#[allow(deprecated)]
fn crypto() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// Desktop et Android : les certificats racine du système.
#[cfg(not(target_os = "ios"))]
fn trust() -> ureq::tls::RootCerts {
    ureq::tls::RootCerts::Specific(root_certs())
}

/// iOS : chaque chaîne est jugée par le système (Security framework, `SecTrust`), avec ses
/// autorités et celles qu'y a ajoutées un profil de gestion (ADR 0019).
#[cfg(target_os = "ios")]
fn trust() -> ureq::tls::RootCerts {
    ureq::tls::RootCerts::PlatformVerifier
}

fn agent(remaining: std::time::Duration) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .unversioned_rustls_crypto_provider(crypto())
        .root_certs(trust())
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        // Chaque redirection repasse par la politique.
        .max_redirects(0)
        // Un 404 ou un 500 est une réponse, pas une erreur.
        .http_status_as_error(false)
        .timeout_connect(Some(CONNECT_TIMEOUT.min(remaining)))
        .timeout_global(Some(remaining))
        .max_response_header_size(MAX_RESPONSE_HEADERS)
        .user_agent(format!("Naflow/{} ({})", env!("CARGO_PKG_VERSION"), std::env::consts::OS))
        // Pas de proxy implicite : le trafic va où la politique l'a permis.
        .proxy(None)
        .build()
        .new_agent()
}

/// Exécute la requête, en appliquant la politique avant l'envoi et à chaque redirection.
pub(crate) fn perform(policy: &Policy, request: Request) -> Result<Response, FetchError> {
    let start = Instant::now();
    let Request { mut method, url, mut headers, mut body } = request;
    let mut url = policy.check_request(&method, &url, &headers, body.as_deref())?;
    let mut redirects = 0u8;
    loop {
        let remaining = policy.timeout().checked_sub(start.elapsed()).ok_or(FetchError::Timeout)?;
        let mut builder = ureq::http::Request::builder().method(method.as_str()).uri(url.as_str());
        for (name, value) in &headers {
            builder = builder.header(name.as_str(), value.as_str());
        }
        let sent = match &body {
            Some(b) => agent(remaining).run(builder.body(b.clone()).map_err(network)?),
            None => agent(remaining).run(builder.body(ureq::SendBody::none()).map_err(network)?),
        };
        let mut response = sent.map_err(ureq_error)?;
        let status = response.status().as_u16();
        let location = response.headers().get("location").and_then(|v| v.to_str().ok()).map(str::to_string);
        if let (true, Some(location)) = ((300..400).contains(&status) && status != 304, location) {
            redirects += 1;
            let next = policy.check_redirect(&url, &location, status, &method, redirects)?;
            headers.retain(|(name, _)| !next.strip.contains(&name.to_ascii_lowercase()));
            if !next.keep_body {
                body = None;
                headers.retain(|(name, _)| !name.eq_ignore_ascii_case("content-type"));
            }
            method = next.method;
            url = next.url;
            continue;
        }
        let response_headers = response
            .headers()
            .iter()
            .filter_map(|(n, v)| Some((n.as_str().to_ascii_lowercase(), v.to_str().ok()?.to_string())))
            .collect();
        let max = policy.max_response();
        let mut data = Vec::new();
        // Un octet de plus que la limite : dépassée, la réponse est refusée.
        response.body_mut().as_reader().take(max + 1).read_to_end(&mut data).map_err(|e| {
            if e.kind() == std::io::ErrorKind::TimedOut {
                FetchError::Timeout
            } else {
                network(e)
            }
        })?;
        if data.len() as u64 > max {
            return Err(FetchError::TooLarge(max));
        }
        return Ok(Response { status, headers: response_headers, body: data, url: url.to_string() });
    }
}

/// Requêtes simultanées au plus ; les suivantes attendent leur tour.
pub(crate) const MAX_CONCURRENT: usize = 6;

/// Lance la requête sur un thread de travail ; `done` est appelé sur le thread de
/// l'interface (par le messager pris maintenant), ou sur le thread de travail hors d'une app.
pub(crate) fn spawn(policy: &Policy, request: Request, done: super::Callback) {
    use std::sync::{Condvar, Mutex};
    static SLOTS: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());
    let poster = crate::ui::poster();
    let policy = policy.clone();
    std::thread::spawn(move || {
        let (lock, free) = &SLOTS;
        {
            let mut busy = lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            while *busy >= MAX_CONCURRENT {
                busy = free.wait(busy).unwrap_or_else(std::sync::PoisonError::into_inner);
            }
            *busy += 1;
        }
        let result = perform(&policy, request);
        *lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner) -= 1;
        free.notify_one();
        match poster {
            Some(post) => post(Box::new(move || done(result))),
            None => done(result),
        }
    });
}

fn network(e: impl std::fmt::Display) -> FetchError {
    FetchError::Network(e.to_string())
}

fn ureq_error(e: ureq::Error) -> FetchError {
    match e {
        ureq::Error::Timeout(_) => FetchError::Timeout,
        ureq::Error::Io(io) if io.kind() == std::io::ErrorKind::TimedOut => FetchError::Timeout,
        other => network(other),
    }
}

#[cfg(test)]
mod tests {
    //! Contre un serveur HTTP local (`127.0.0.1`, `localhost`), en mode développement : sans
    //! Internet, sans certificat.

    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;
    use crate::fetch::PolicyError;

    /// Une requête reçue par le serveur de test.
    #[derive(Debug)]
    struct Recue {
        ligne: String,
        en_tetes: Vec<(String, String)>,
        corps: Vec<u8>,
    }

    impl Recue {
        fn en_tete(&self, nom: &str) -> Option<&str> {
            self.en_tetes.iter().find(|(n, _)| n.eq_ignore_ascii_case(nom)).map(|(_, v)| v.as_str())
        }
    }

    /// Un serveur qui répond, dans l'ordre, les réponses brutes données, et renvoie les
    /// requêtes reçues. Rend son port.
    fn serveur(reponses: Vec<Vec<u8>>) -> (u16, mpsc::Receiver<Recue>) {
        let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = ecoute.local_addr().unwrap().port();
        let (envoi, recu) = mpsc::channel();
        std::thread::spawn(move || {
            for reponse in reponses {
                let Ok((flux, _)) = ecoute.accept() else { return };
                let mut lecteur = BufReader::new(flux.try_clone().unwrap());
                let mut ligne = String::new();
                lecteur.read_line(&mut ligne).unwrap();
                let mut en_tetes = Vec::new();
                loop {
                    let mut l = String::new();
                    lecteur.read_line(&mut l).unwrap();
                    let l = l.trim_end();
                    if l.is_empty() {
                        break;
                    }
                    let (n, v) = l.split_once(':').unwrap();
                    en_tetes.push((n.trim().to_string(), v.trim().to_string()));
                }
                let taille: usize = en_tetes
                    .iter()
                    .find(|(n, _)| n.eq_ignore_ascii_case("content-length"))
                    .map(|(_, v)| v.parse().unwrap())
                    .unwrap_or(0);
                let mut corps = vec![0; taille];
                lecteur.read_exact(&mut corps).unwrap();
                let _ = envoi.send(Recue { ligne: ligne.trim_end().to_string(), en_tetes, corps });
                let mut flux = flux;
                if !reponse.is_empty() {
                    let _ = flux.write_all(&reponse);
                } else {
                    // Réponse vide : le serveur se tait (délai).
                    std::thread::sleep(Duration::from_secs(3));
                }
            }
        });
        (port, recu)
    }

    fn reponse(statut: &str, en_tetes: &[(&str, &str)], corps: &[u8]) -> Vec<u8> {
        let mut r = format!("HTTP/1.1 {statut}\r\nContent-Length: {}\r\nConnection: close\r\n", corps.len());
        for (n, v) in en_tetes {
            r.push_str(&format!("{n}: {v}\r\n"));
        }
        r.push_str("\r\n");
        let mut r = r.into_bytes();
        r.extend_from_slice(corps);
        r
    }

    fn dev() -> Policy {
        Policy::new(&[], true)
    }

    /// B-106e3 : un serveur HTTPS au certificat autosigné (généré pendant le test, aucune clé
    /// dans le dépôt) est refusé, car aucune autorité du système ne l'a signé. La requête
    /// échoue avec une erreur de certificat, sans rien recevoir.
    #[test]
    fn certificat_autosigne_refuse() {
        use std::io::Read;
        let autosigne = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        let cert = autosigne.cert.der().clone();
        let cle = rustls_pki_types::PrivateKeyDer::Pkcs8(autosigne.signing_key.serialize_der().into());
        let config = rustls::ServerConfig::builder_with_provider(crypto())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![cert], cle)
            .unwrap();
        let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = ecoute.local_addr().unwrap().port();
        let (recu, recus) = mpsc::channel();
        std::thread::spawn(move || {
            let (tcp, _) = ecoute.accept().unwrap();
            let connexion = rustls::ServerConnection::new(Arc::new(config)).unwrap();
            let mut tls = rustls::StreamOwned::new(connexion, tcp);
            let mut octet = [0u8; 1];
            // Le client abandonne la poignée de main : rien ne doit arriver.
            let _ = recu.send(tls.read(&mut octet).map(|n| n > 0).unwrap_or(false));
        });
        let r = perform(&dev(), Request::get(format!("https://localhost:{port}/")));
        match r {
            Err(FetchError::Network(message)) => {
                assert!(message.to_lowercase().contains("certificate"), "erreur de certificat attendue : {message}")
            }
            autre => panic!("le certificat autosigné devait être refusé : {autre:?}"),
        }
        assert!(!recus.recv_timeout(Duration::from_secs(5)).unwrap_or(false), "aucune requête n'est partie");
    }

    #[test]
    fn get_json_et_statuts() {
        let (port, recu) = serveur(vec![
            reponse("200 OK", &[("Content-Type", "application/json")], br#"{"prix":420}"#),
            reponse("404 Not Found", &[], b"introuvable"),
        ]);
        let mut requete = Request::get(format!("http://127.0.0.1:{port}/produits/42"));
        requete.headers.push(("Accept".into(), "application/json".into()));
        let r = perform(&dev(), requete).unwrap();
        assert_eq!(r.status, 200);
        assert_eq!(r.header("Content-Type"), Some("application/json"));
        assert_eq!(r.body, br#"{"prix":420}"#);
        let vue = recu.recv().unwrap();
        assert_eq!(vue.ligne, "GET /produits/42 HTTP/1.1");
        assert_eq!(vue.en_tete("accept"), Some("application/json"));
        assert!(vue.en_tete("user-agent").unwrap().starts_with("Naflow/"));
        assert_eq!(vue.en_tete("cookie"), None, "pas de cookies");

        let r = perform(&dev(), Request::get(format!("http://127.0.0.1:{port}/rien"))).unwrap();
        assert_eq!((r.status, r.body.as_slice()), (404, &b"introuvable"[..]), "un 404 est une réponse");
    }

    #[test]
    fn post_avec_corps() {
        let (port, recu) = serveur(vec![reponse("201 Created", &[], b"ok")]);
        let requete = Request {
            method: "POST".into(),
            url: format!("http://localhost:{port}/commandes"),
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: Some(br#"{"article":"baguette"}"#.to_vec()),
        };
        assert_eq!(perform(&dev(), requete).unwrap().status, 201);
        let vue = recu.recv().unwrap();
        assert_eq!(vue.ligne, "POST /commandes HTTP/1.1");
        assert_eq!(vue.corps, br#"{"article":"baguette"}"#);
    }

    /// La règle de la RFC 0007 (§ 3.2) : au changement d'origine, `Authorization` est retiré ;
    /// une 303 se suit en `GET` sans corps.
    #[test]
    fn redirection_vers_une_autre_origine_sans_authorization() {
        let (port2, recu2) = serveur(vec![reponse("200 OK", &[], b"cdn")]);
        let (port1, recu1) =
            serveur(vec![reponse("303 See Other", &[("Location", &format!("http://127.0.0.1:{port2}/fichier"))], b"")]);
        let requete = Request {
            method: "POST".into(),
            url: format!("http://localhost:{port1}/envoi"),
            headers: vec![
                ("Authorization".into(), "Bearer secret".into()),
                ("Content-Type".into(), "application/json".into()),
                ("X-Suivi".into(), "1".into()),
            ],
            body: Some(b"{}".to_vec()),
        };
        let r = perform(&dev(), requete).unwrap();
        assert_eq!((r.status, r.url.as_str()), (200, format!("http://127.0.0.1:{port2}/fichier").as_str()));
        let premiere = recu1.recv().unwrap();
        assert_eq!(premiere.en_tete("authorization"), Some("Bearer secret"), "même origine : gardé");
        let seconde = recu2.recv().unwrap();
        assert_eq!(seconde.ligne, "GET /fichier HTTP/1.1", "303 : GET");
        assert_eq!(seconde.en_tete("authorization"), None, "autre origine : pas de jeton");
        assert_eq!(seconde.en_tete("content-type"), None);
        assert!(seconde.corps.is_empty(), "sans corps");
        assert_eq!(seconde.en_tete("x-suivi"), Some("1"), "les autres en-têtes suivent");
    }

    #[test]
    fn redirection_refusee_par_la_politique() {
        let (port, _recu) = serveur(vec![reponse("302 Found", &[("Location", "http://evil.example/vol")], b"")]);
        let r = perform(&dev(), Request::get(format!("http://127.0.0.1:{port}/")));
        assert_eq!(r, Err(FetchError::Policy(PolicyError::Scheme("http".into()))));
        // Une boucle de redirections s'arrête à 5.
        let boucle: Vec<Vec<u8>> = (0..7).map(|_| reponse("302 Found", &[("Location", "/encore")], b"")).collect();
        let (port, _recu) = serveur(boucle);
        let r = perform(&dev(), Request::get(format!("http://127.0.0.1:{port}/")));
        assert_eq!(r, Err(FetchError::Policy(PolicyError::Redirects)));
    }

    #[test]
    fn taille_et_delai_bornes() {
        let (port, _recu) = serveur(vec![reponse("200 OK", &[], &[b'x'; 2048])]);
        let petite = dev().with_max_response(1024);
        assert_eq!(
            perform(&petite, Request::get(format!("http://127.0.0.1:{port}/"))),
            Err(FetchError::TooLarge(1024))
        );

        let (port, _recu) = serveur(vec![Vec::new()]);
        let presse = dev().with_timeout(Duration::from_millis(300));
        let debut = Instant::now();
        assert_eq!(perform(&presse, Request::get(format!("http://127.0.0.1:{port}/"))), Err(FetchError::Timeout));
        assert!(debut.elapsed() < Duration::from_secs(2), "le délai est tenu");
    }

    #[test]
    fn rien_n_est_envoye_si_la_politique_refuse() {
        let (port, recu) = serveur(vec![reponse("200 OK", &[], b"")]);
        let mut requete = Request::get(format!("http://127.0.0.1:{port}/"));
        requete.headers.push(("Cookie".into(), "session=1".into()));
        assert_eq!(perform(&dev(), requete), Err(FetchError::Policy(PolicyError::Header("Cookie".into()))));
        let publication = Policy::new(&["api.x.fr".into()], false);
        assert!(matches!(
            perform(&publication, Request::get(format!("http://127.0.0.1:{port}/"))),
            Err(FetchError::Policy(_))
        ));
        assert!(recu.recv_timeout(Duration::from_millis(200)).is_err(), "aucune connexion");
    }

    /// Le magasin d'Android : un fichier par autorité, PEM suivi d'un texte descriptif ; le
    /// premier dossier qui contient des certificats est pris.
    #[test]
    fn certificats_racine_au_format_d_android() {
        let racine = std::env::temp_dir().join(format!("naflow-cacerts-{}", std::process::id()));
        let (vide, plein) = (racine.join("apex"), racine.join("system"));
        std::fs::create_dir_all(&vide).unwrap();
        std::fs::create_dir_all(&plein).unwrap();
        // Un certificat de test (DER quelconque : la lecture ne le valide pas).
        let pem = "-----BEGIN CERTIFICATE-----\nAAECAwQF\n-----END CERTIFICATE-----\nCertificate:\n    Data: …\n";
        std::fs::write(plein.join("5ed36f99.0"), pem).unwrap();
        std::fs::write(plein.join("a1b2c3d4.0"), pem).unwrap();
        std::fs::write(plein.join("illisible.0"), "pas un certificat").unwrap();
        let certs = android_roots(&[vide.to_str().unwrap(), plein.to_str().unwrap()]);
        assert_eq!(certs, [vec![0, 1, 2, 3, 4, 5], vec![0, 1, 2, 3, 4, 5]]);
        assert!(android_roots(&["/nulle/part"]).is_empty());
        std::fs::remove_dir_all(&racine).unwrap();
    }
}
