//! App d'essai des modules natifs sur un vrai téléphone (ou l'émulateur de la CI).
//!
//! Peu après le démarrage, chaque module est essayé ; une ligne par essai est écrite dans
//! les journaux, préfixée par `essai modules :` (`ok` ou `ÉCHEC`), puis
//! `essai modules : terminé`. La CI vérifie ces lignes dans logcat
//! (`scripts/essai-emulateur-retour-natif.sh` puis `grep`).
//!
//! Les essais attendent que la fenêtre soit affichée : depuis Android 10, seule l'app qui a
//! le focus peut lire le presse-papiers.

use naflow::modules::haptics::{self, Impact, Notification};
use naflow::modules::{clipboard, keep_awake, linking, permissions, Error, Permission};
use naflow::prelude::*;

/// Le site de test que la CI sert sur la machine hôte (`10.0.2.2` vu de l'émulateur).
#[cfg(not(target_os = "ios"))]
pub const SITE_ESSAI: &str = "http://10.0.2.2:8765/index.html";
/// Le texte que contient [`SITE_ESSAI`].
#[cfg(not(target_os = "ios"))]
pub const TEXTE_ESSAI: &str = "Accueil Naflow essai";

/// iOS (simulateur de la CI, B-106e2) : un vrai site en HTTPS, pour que la chaîne de
/// certificats soit jugée par le système (Security framework, ADR 0019).
#[cfg(target_os = "ios")]
pub const SITE_ESSAI: &str = "https://example.com/";
/// Le texte que contient [`SITE_ESSAI`].
#[cfg(target_os = "ios")]
pub const TEXTE_ESSAI: &str = "Example Domain";

/// iOS (B-106e3) : un serveur HTTPS au certificat autosigné, lancé par la CI sur le Mac (le
/// simulateur partage son réseau). `fetch` doit le refuser.
#[cfg(target_os = "ios")]
pub const SITE_AUTOSIGNE: &str = "https://127.0.0.1:8443/";

/// `fetch` vers un certificat qu'aucune autorité n'a signé : la requête doit échouer sur le
/// certificat (pas sur le réseau ni le délai). Le système en juge (ADR 0019).
#[cfg(target_os = "ios")]
fn refus_du_certificat_autosigne() -> Result<(), String> {
    use naflow::modules::fetch::{self, FetchError, Request};
    let (envoi, recu) = std::sync::mpsc::channel();
    fetch::fetch(Request::get(SITE_AUTOSIGNE), move |r| {
        let _ = envoi.send(r);
    });
    match recu.recv_timeout(std::time::Duration::from_secs(15)).map_err(|_| "pas de réponse en 15 s".to_string())? {
        Ok(r) => Err(format!("certificat autosigné accepté (statut {})", r.status)),
        Err(FetchError::Network(message)) if message.to_lowercase().contains("certificate") => {
            log::info!("essai modules : HTTPS autosigné refusé par le système : {message}");
            Ok(())
        }
        Err(autre) => Err(format!("refusé, mais pas sur le certificat : {autre}")),
    }
}

/// `fetch` (RFC 0007) : une requête vers le site de test de la CI. Elle passe par le vrai
/// client Rust (thread de travail, sockets du téléphone) ; les certificats racine du système
/// doivent aussi être lus (sans eux, aucune connexion HTTPS n'aboutirait).
fn reseau(site: &str, texte: &str) -> Result<(), String> {
    use naflow::modules::fetch::{self, Policy, Request};
    // App d'essai : mode développement explicite, pour joindre 10.0.2.2 en http (un build de
    // publication le refuse, comme il se doit).
    fetch::configure(Policy::new(&["example.com".into()], true));
    let (envoi, recu) = std::sync::mpsc::channel();
    fetch::fetch(Request::get(site), move |r| {
        let _ = envoi.send(r);
    });
    let reponse = recu
        .recv_timeout(std::time::Duration::from_secs(15))
        .map_err(|_| "pas de réponse en 15 s".to_string())?
        .map_err(|e| e.to_string())?;
    if reponse.status != 200 || !String::from_utf8_lossy(&reponse.body).contains(texte) {
        return Err(format!("réponse inattendue : statut {}", reponse.status));
    }
    if site.starts_with("https://") {
        log::info!("essai modules : HTTPS {site} : certificat accepté par le système");
    }
    #[cfg(not(target_os = "ios"))]
    {
        let racines = fetch::root_certificate_count();
        log::info!("essai modules : {racines} certificats racine du système");
        if cfg!(target_os = "android") && racines == 0 {
            return Err("aucun certificat racine du système lu".into());
        }
    }
    Ok(())
}

/// Résultat d'un essai : nom et erreur éventuelle.
pub struct Essai {
    /// Nom de l'essai, par exemple `presse-papiers`.
    pub nom: &'static str,
    /// `None` si l'essai a réussi.
    pub erreur: Option<String>,
}

impl Essai {
    /// La ligne écrite à l'écran et dans les journaux.
    pub fn ligne(&self) -> String {
        match &self.erreur {
            None => format!("essai modules : {} ok", self.nom),
            Some(e) => format!("essai modules : {} ÉCHEC : {e}", self.nom),
        }
    }
}

/// Écrit dans le presse-papiers puis relit : le texte doit revenir identique (accents et
/// émoji compris, pour vérifier l'encodage entre Java et Rust).
fn presse_papiers() -> Result<(), String> {
    let texte = "Naflow 🎉 essai du presse-papiers, é à ç";
    clipboard::set_string(texte).map_err(|e| format!("écriture : {e}"))?;
    match clipboard::get_string().map_err(|e| format!("lecture : {e}"))? {
        Some(lu) if lu == texte => Ok(()),
        autre => Err(format!("relu {autre:?} au lieu de {texte:?}")),
    }
}

/// Joue chaque sorte de retour haptique : sur Android, vérifie les appels JNI et la
/// permission `VIBRATE` du manifeste (sans elle, le système lève une `SecurityException`).
fn retour_haptique() -> Result<(), String> {
    // Sans vibreur, `vibrate` n'est pas appelé (seuls le service et
    // `VibrationEffect.createWaveform`, qui vérifie les motifs, sont exercés) : on journalise
    // donc ce que l'appareil permet d'essayer. L'émulateur de la CI déclare un vibreur.
    #[cfg(target_os = "android")]
    match naflow_android::has_vibrator() {
        Ok(oui) => log::info!("essai modules : vibreur présent : {oui}"),
        Err(e) => return Err(format!("vibreur : {e}")),
    }
    haptics::selection().map_err(|e| format!("sélection : {e}"))?;
    for style in [Impact::Light, Impact::Medium, Impact::Heavy] {
        haptics::impact(style).map_err(|e| format!("choc {style:?} : {e}"))?;
    }
    for kind in [Notification::Success, Notification::Warning, Notification::Error] {
        haptics::notification(kind).map_err(|e| format!("notification {kind:?} : {e}"))?;
    }
    Ok(())
}

/// Ouvre un lien d'un schéma qu'aucune app ne traite : tout le chemin JNI est exercé
/// (`Uri.parse`, `Intent`, `startActivity`) et Android répond `ActivityNotFoundException`,
/// qui doit devenir [`Error::NoHandler`]. Un vrai lien ferait passer l'app en arrière-plan
/// et fausserait la suite de l'essai. Vérifie aussi qu'un lien dangereux est refusé.
fn liens() -> Result<(), String> {
    if linking::open_url("javascript:alert(1)").is_ok() {
        return Err("javascript: accepté".into());
    }
    // Ailleurs (bureau, tests), ouvrir un lien lancerait vraiment un programme : seul le
    // refus est essayé.
    if !cfg!(target_os = "android") {
        return Ok(());
    }
    // Lien de lancement : la CI lance l'app par une intention VIEW sur
    // `naflow-essai://ecran/42?x=1` (schéma déclaré dans naflow.toml) ; on le journalise.
    match linking::initial_url() {
        Ok(lien) => log::info!("essai modules : lien de lancement : {}", lien.as_deref().unwrap_or("aucun")),
        Err(e) => return Err(format!("lien de lancement : {e}")),
    }
    let url = "naflow-essai-sans-app://essai";
    match linking::open_url(url) {
        Err(Error::NoHandler(_)) => Ok(()),
        autre => Err(format!("{url} : {autre:?} au lieu de « aucune app »")),
    }
}

/// Garde l'écran allumé, et le laisse ainsi : la CI lit ensuite le drapeau
/// `KEEP_SCREEN_ON` sur la fenêtre de l'app dans `dumpsys window`, avant de la fermer.
fn ecran_allume() -> Result<(), String> {
    keep_awake::deactivate().map_err(|e| format!("désactivation : {e}"))?;
    keep_awake::activate().map_err(|e| format!("activation : {e}"))
}

/// Lit l'état de deux permissions déclarées dans `naflow.toml`, sans rien demander
/// (`checkSelfPermission` sur Android). La CI accorde la position (`pm grant`) avant le
/// lancement et laisse la caméra : elle attend « position : Granted » et
/// « caméra : Undetermined ».
fn etat_des_permissions() -> Result<(), String> {
    for (permission, nom) in [(Permission::Location, "position"), (Permission::Camera, "caméra")] {
        let etat = permissions::status(permission).map_err(|e| format!("{nom} : {e}"))?;
        log::info!("essai modules : permission {nom} : {etat:?}");
    }
    Ok(())
}

/// Lance tous les essais et les journalise.
pub fn essais() -> Vec<Essai> {
    essais_vers(SITE_ESSAI, TEXTE_ESSAI)
}

/// Les essais, le réseau joignant `site` (une page qui contient `texte`).
pub fn essais_vers(site: &str, texte: &str) -> Vec<Essai> {
    let essais = vec![
        Essai { nom: "presse-papiers", erreur: presse_papiers().err() },
        Essai { nom: "haptique", erreur: retour_haptique().err() },
        Essai { nom: "liens", erreur: liens().err() },
        Essai { nom: "écran allumé", erreur: ecran_allume().err() },
        Essai { nom: "permissions", erreur: etat_des_permissions().err() },
        Essai { nom: "réseau", erreur: reseau(site, texte).err() },
        #[cfg(target_os = "ios")]
        Essai { nom: "certificat invalide", erreur: refus_du_certificat_autosigne().err() },
    ];
    for essai in &essais {
        match essai.erreur {
            None => log::info!("{}", essai.ligne()),
            Some(_) => log::error!("{}", essai.ligne()),
        }
    }
    essais
}

/// Demande la caméra **depuis le thread de l'interface**, comme une app, et attend la
/// réponse : la CI touche « Pendant l'utilisation de l'app » dans la fenêtre du système. La
/// demande part par la file de l'interface (réveil de la boucle) et la réponse y revient
/// (ADR 0014, ADR 0015). Seulement sur Android : ailleurs, personne ne répondrait.
#[cfg(target_os = "android")]
fn demander(
    interface: &naflow::core::ui::UiHandle,
    permission: Permission,
) -> Result<naflow::modules::PermissionStatus, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    interface.post(move || {
        let interface = std::thread::current().id();
        permissions::request(permission, move |reponse| {
            let sur_l_interface = std::thread::current().id() == interface;
            let _ = tx.send((reponse, sur_l_interface));
        });
    });
    match rx.recv_timeout(std::time::Duration::from_secs(90)) {
        Ok((Ok(etat), true)) => Ok(etat),
        Ok((Ok(_), false)) => Err("réponse reçue hors du thread de l'interface".into()),
        Ok((Err(e), _)) => Err(e.to_string()),
        Err(_) => Err("pas de réponse en 90 s".into()),
    }
}

#[cfg(target_os = "android")]
fn demande_camera(interface: naflow::core::ui::UiHandle) -> Essai {
    let erreur = match demander(&interface, Permission::Camera) {
        Ok(etat) => {
            log::info!("essai modules : demande caméra : {etat:?}");
            None
        }
        Err(e) => Some(e),
    };
    if let Ok(etat) = permissions::status(Permission::Camera) {
        log::info!("essai modules : permission caméra après la demande : {etat:?}");
    }
    // B-098e : la CI ferme la première fenêtre du micro sans choisir (retour), puis refuse
    // la seconde. Une fenêtre fermée n'est pas un refus : elle doit revenir.
    let erreur = erreur.or_else(|| match demander(&interface, Permission::Microphone) {
        Ok(etat) => {
            log::info!("essai modules : demande micro (fenêtre fermée) : {etat:?}");
            None
        }
        Err(e) => Some(format!("micro, fenêtre fermée : {e}")),
    });
    let erreur = erreur.or_else(|| match demander(&interface, Permission::Microphone) {
        Ok(etat) => {
            log::info!("essai modules : demande micro (refus) : {etat:?}");
            None
        }
        Err(e) => Some(format!("micro, refus : {e}")),
    });
    Essai { nom: "demande de permission", erreur }
}

/// Délai entre les essais et la demande de permission (Android).
#[cfg(target_os = "android")]
const DELAI_DEMANDE: std::time::Duration = std::time::Duration::from_secs(12);

/// Délai avant les essais, le temps que la fenêtre soit affichée et ait le focus.
const DELAI: std::time::Duration = std::time::Duration::from_secs(3);

/// L'écran ; les essais tournent sur un fil à part, après [`DELAI`], et leurs résultats
/// vont dans les journaux.
pub fn app() -> impl View {
    #[cfg(target_os = "android")]
    let interface = naflow::core::ui::handle();
    std::thread::spawn(move || {
        std::thread::sleep(DELAI);
        essais();
        #[cfg(target_os = "android")]
        {
            // La fenêtre de permission passe devant l'app : on attend que la CI ait vérifié
            // que l'app est au premier plan (10 s après le lancement).
            std::thread::sleep(DELAI_DEMANDE);
            let essai = demande_camera(interface);
            match essai.erreur {
                None => log::info!("{}", essai.ligne()),
                Some(_) => log::error!("{}", essai.ligne()),
            }
        }
        log::info!("essai modules : terminé");
    });
    safe_area(
        col((
            text("Essai des modules natifs").font_size(22.0).weight(FontWeight::Bold),
            text("Résultats dans les journaux : lignes « essai modules : »."),
        ))
        .gap(8.0)
        .padding(16.0),
    )
}

naflow::main!(app, "Naflow Essai modules");

#[cfg(test)]
mod tests {
    use super::*;
    use naflow::modules::mock::MockBackend;

    #[test]
    fn essais_reussis_avec_le_telephone_simule() {
        let telephone = MockBackend::new();
        let _garde = telephone.install();
        telephone.answer_fetch(
            SITE_ESSAI,
            naflow::modules::fetch::Response {
                status: 200,
                headers: Vec::new(),
                body: b"<h1>Accueil Naflow essai</h1>".to_vec(),
                url: SITE_ESSAI.into(),
            },
        );
        for essai in essais() {
            assert_eq!(essai.erreur, None, "{}", essai.ligne());
        }
        assert!(telephone.clipboard().unwrap().contains("🎉"));
        assert_eq!(telephone.haptics().len(), 7, "les 7 retours haptiques sont joués");
        assert!(telephone.keep_awake(), "l'écran reste allumé pour le contrôle de la CI");
    }

    #[test]
    fn essais_reussis_sur_le_bureau() {
        // Le site de test, servi ici par un serveur local d'une requête (sur l'émulateur, la
        // CI le sert sur la machine hôte).
        let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let site = format!("http://127.0.0.1:{}/index.html", ecoute.local_addr().unwrap().port());
        std::thread::spawn(move || {
            use std::io::{BufRead, BufReader, Write};
            let (flux, _) = ecoute.accept().unwrap();
            let mut lecteur = BufReader::new(flux.try_clone().unwrap());
            let mut ligne = String::new();
            while lecteur.read_line(&mut ligne).unwrap() > 2 {
                ligne.clear();
            }
            let corps = "<h1>Accueil Naflow essai</h1>";
            let mut flux = flux;
            write!(flux, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}", corps.len())
                .unwrap();
        });
        for essai in essais_vers(&site, "Accueil Naflow essai") {
            assert_eq!(essai.erreur, None, "{}", essai.ligne());
        }
    }

    #[test]
    fn un_echec_est_lisible() {
        let essai = Essai { nom: "presse-papiers", erreur: Some("lecture : refusée".into()) };
        assert_eq!(essai.ligne(), "essai modules : presse-papiers ÉCHEC : lecture : refusée");
    }
}
