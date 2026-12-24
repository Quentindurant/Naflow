use std::sync::mpsc;
use std::sync::Arc;

use crate::mock::MockBackend;
use crate::{
    application, backend, clipboard, device, haptics, keep_awake, linking, native_backend, permissions,
    set_thread_backend, AppInfo, DeviceInfo, Error, Permission, PermissionStatus, Platform,
};
use permissions::{
    android_request_outcome, android_status, android_status_after_request, android_status_known, refused_flag_after,
    AndroidState,
};

/// Réponse d'une demande de permission (le backend simulé répond tout de suite).
fn demander(permission: Permission) -> crate::Result<PermissionStatus> {
    let (tx, rx) = mpsc::channel();
    permissions::request(permission, move |r| tx.send(r).unwrap());
    rx.try_recv().expect("le backend simulé répond immédiatement")
}

#[test]
fn le_backend_simule_fournit_appareil_et_application() {
    let simule = MockBackend::new();
    let _garde = simule.install();
    assert_eq!(backend().name(), "simulé");

    let appareil = device::info();
    assert_eq!(appareil.platform, Platform::Android);
    assert_eq!(appareil.os_version.as_deref(), Some("14"));
    assert_eq!(appareil.android_api_level, Some(34));
    assert_eq!(appareil.is_emulator, Some(true));
    assert_eq!(appareil.display_name(), "Naflow Téléphone simulé");
    assert_eq!(device::platform(), Platform::Android);

    let app = application::info();
    assert_eq!(app.id.as_deref(), Some("dev.naflow.test"));
    assert_eq!(app.version.as_deref(), Some("1.0.0"));
}

#[test]
fn un_iphone_simule() {
    let mut iphone = DeviceInfo::new(Platform::Ios);
    iphone.os_version = Some("17.2".into());
    iphone.manufacturer = Some("Apple".into());
    iphone.model = Some("iPhone16,1".into());
    let simule = MockBackend::new()
        .with_device(iphone.clone())
        .with_app(AppInfo::new().with_id("com.exemple.app").with_version("2.3.0").with_build("42"));
    let _garde = simule.install();

    assert_eq!(device::info(), iphone);
    assert!(device::platform().is_mobile());
    assert_eq!(device::info().display_name(), "Apple iPhone16,1");
    assert_eq!(application::info().build.as_deref(), Some("42"));
    assert_eq!(application::info().name, None);
}

#[test]
fn nom_lisible_de_l_appareil() {
    let mut d = DeviceInfo::new(Platform::Android);
    assert_eq!(d.display_name(), "appareil Android");
    d.manufacturer = Some("Google".into());
    assert_eq!(d.display_name(), "appareil Google");
    d.model = Some("Pixel 8".into());
    assert_eq!(d.display_name(), "Google Pixel 8");
    // Le modèle répète déjà le fabricant : pas de doublon.
    d.model = Some("google Pixel 8".into());
    assert_eq!(d.display_name(), "google Pixel 8");
}

#[test]
fn demande_de_permission_accordee() {
    let simule = MockBackend::new();
    let _garde = simule.install();

    assert_eq!(permissions::status(Permission::Camera), Ok(PermissionStatus::Undetermined));
    assert_eq!(demander(Permission::Camera), Ok(PermissionStatus::Granted));
    assert_eq!(permissions::status(Permission::Camera), Ok(PermissionStatus::Granted));

    // Déjà accordée : pas de nouvelle fenêtre.
    assert_eq!(demander(Permission::Camera), Ok(PermissionStatus::Granted));
    assert_eq!(simule.requests(), vec![Permission::Camera]);
}

#[test]
fn refus_puis_refus_definitif() {
    let simule = MockBackend::new();
    simule.answer_requests_with(Permission::Location, PermissionStatus::Denied);
    let _garde = simule.install();

    assert_eq!(demander(Permission::Location), Ok(PermissionStatus::Denied));
    assert!(PermissionStatus::Denied.can_ask_again());

    // Second refus : définitif, comme sur Android 11+.
    simule.answer_requests_with(Permission::Location, PermissionStatus::DeniedForever);
    assert_eq!(demander(Permission::Location), Ok(PermissionStatus::DeniedForever));

    // Plus aucune fenêtre ne s'affiche ensuite.
    assert_eq!(demander(Permission::Location), Ok(PermissionStatus::DeniedForever));
    assert_eq!(simule.requests(), vec![Permission::Location, Permission::Location]);
    assert!(!PermissionStatus::DeniedForever.can_ask_again());
}

#[test]
fn le_rappel_peut_rappeler_le_backend() {
    // Le verrou du backend simulé est relâché avant le rappel : pas d'interblocage.
    let simule = MockBackend::new();
    simule.set_permission(Permission::Microphone, PermissionStatus::Granted);
    let _garde = simule.install();
    let (tx, rx) = mpsc::channel();
    permissions::request(Permission::Microphone, move |r| {
        assert_eq!(r, Ok(PermissionStatus::Granted));
        tx.send(device::info().platform).unwrap();
    });
    assert_eq!(rx.try_recv(), Ok(Platform::Android));
    assert!(simule.requests().is_empty());
}

#[test]
fn chaque_thread_a_son_backend() {
    let android = MockBackend::new();
    let _garde = android.install();

    let autre = std::thread::spawn(|| {
        let mut d = DeviceInfo::new(Platform::Ios);
        d.model = Some("iPhone".into());
        let ios = MockBackend::new().with_device(d);
        let _garde = ios.install();
        device::platform()
    })
    .join()
    .unwrap();

    assert_eq!(autre, Platform::Ios);
    assert_eq!(device::platform(), Platform::Android);
}

#[test]
fn le_garde_remet_le_backend_precedent() {
    let natif = backend().name().to_string();
    {
        let _premier = MockBackend::new().install();
        assert_eq!(backend().name(), "simulé");
        {
            let ios = MockBackend::new().with_device(DeviceInfo::new(Platform::Ios));
            let _second = set_thread_backend(Arc::new(ios));
            assert_eq!(device::platform(), Platform::Ios);
        }
        assert_eq!(device::platform(), Platform::Android);
    }
    assert_eq!(backend().name(), natif);
}

#[test]
fn backend_natif_du_bureau() {
    // Ce test tourne sur la machine de développement ou en CI : jamais sur un téléphone.
    let natif = crate::native_backend();
    assert_eq!(natif.name(), "bureau");
    let appareil = natif.device();
    assert_eq!(appareil.platform, Platform::current());
    assert!(!appareil.platform.is_mobile());
    assert_eq!(appareil.arch, std::env::consts::ARCH);
    assert_eq!(appareil.is_emulator, None);
    if cfg!(any(target_os = "linux", target_os = "windows")) {
        assert_eq!(natif.permission_status(Permission::Camera), Ok(PermissionStatus::Granted));
    }
}

#[test]
fn version_enregistree_a_la_compilation() {
    // Seul test qui écrit les informations de compilation (état global du processus).
    application::register_build_info(AppInfo::new().with_version("3.1.4"));
    let app = crate::native_backend().application();
    assert_eq!(app.version.as_deref(), Some("3.1.4"));
    assert_eq!(app.id, None);
    // Le backend simulé n'en tient pas compte.
    let _garde = MockBackend::new().install();
    assert_eq!(application::info().version.as_deref(), Some("1.0.0"));
}

#[test]
fn completer_une_fiche_d_application() {
    let systeme = AppInfo::new().with_id("dev.naflow.demo");
    let compilation = AppInfo::new().with_id("ignoré").with_version("0.1.0").with_build("7");
    let fiche = systeme.or(compilation);
    assert_eq!(fiche, AppInfo::new().with_id("dev.naflow.demo").with_version("0.1.0").with_build("7"));
}

#[test]
fn messages_d_erreur_en_francais() {
    let e = Error::Unsupported { feature: "permissions", platform: Platform::Ios };
    assert_eq!(e.to_string(), "« permissions » n'est pas disponible sur iOS");
    assert_eq!(Error::PermissionDenied(Permission::Camera).to_string(), "permission refusée : la caméra");
    assert_eq!(Error::Platform("délai dépassé".into()).to_string(), "erreur du système : délai dépassé");
}

#[test]
fn permissions_android_coherentes() {
    for p in Permission::ALL {
        assert!(!p.android_permissions().is_empty(), "{p:?}");
        for nom in p.android_permissions() {
            assert!(nom.starts_with("android.permission."), "{nom}");
        }
        assert!(!p.label().is_empty());
    }
}

#[test]
fn memes_permissions_que_le_manifeste_de_naflow_config() {
    use naflow_config::Module;
    let modules = [
        (Permission::Camera, "camera"),
        (Permission::Microphone, "microphone"),
        (Permission::Location, "location"),
        (Permission::Notifications, "notifications"),
        (Permission::Contacts, "contacts"),
        (Permission::Calendar, "calendar"),
        (Permission::MediaLibrary, "media_library"),
    ];
    for (permission, nom) in modules {
        let module = Module::from_name(nom).unwrap_or_else(|| panic!("module « {nom} » inconnu de naflow-config"));
        assert_eq!(permission.android_permissions(), module.android_permissions(), "{nom}");
        assert_eq!(permission.module(), Some(nom), "module nommé dans le message « not_declared »");
    }
    // Aucun module ne déclare encore la position en arrière-plan.
    assert_eq!(Permission::LocationBackground.module(), None);
}

#[test]
fn resume_lisible_d_une_fiche() {
    let fiche = AppInfo::new()
        .with_id("dev.naflow.demo")
        .with_version("1.2.0")
        .with_build("7")
        .with_commit("3f2a9c1b7d04-dirty")
        .with_build_date("2026-12-09");
    assert_eq!(fiche.summary(), "dev.naflow.demo 1.2.0 (build 7, commit 3f2a9c1b7d04-dirty, 2026-12-09)");
    assert_eq!(AppInfo::new().with_version("0.1.0").summary(), "0.1.0");
    assert_eq!(AppInfo::new().summary(), "app");
    // Le commit et la date de compilation complètent ce que le système fournit.
    let complete = AppInfo::new().with_id("x.y").or(AppInfo::new().with_commit("abc").with_build_date("2026-01-01"));
    assert_eq!(complete.commit.as_deref(), Some("abc"));
    assert_eq!(complete.build_date.as_deref(), Some("2026-01-01"));
}

#[test]
fn presse_papiers_simule() {
    let simule = MockBackend::new();
    let _garde = simule.install();
    assert_eq!(clipboard::get_string(), Ok(None), "vide au départ");

    simule.set_clipboard(Some("copié dans une autre app"));
    assert_eq!(clipboard::get_string().unwrap().as_deref(), Some("copié dans une autre app"));

    clipboard::set_string("Bonjour 👋").unwrap();
    assert_eq!(simule.clipboard().as_deref(), Some("Bonjour 👋"), "le test voit ce que l'app a copié");
    assert_eq!(clipboard::get_string().unwrap().as_deref(), Some("Bonjour 👋"));
}

#[test]
fn presse_papiers_du_bureau() {
    let _garde = set_thread_backend(native_backend());
    clipboard::set_string("depuis le bureau").unwrap();
    assert_eq!(clipboard::get_string().unwrap().as_deref(), Some("depuis le bureau"));
}

/// Un backend qui ne sait rien faire de plus que le minimum.
struct Minimal;

impl crate::Backend for Minimal {
    fn name(&self) -> &str {
        "minimal"
    }
    fn device(&self) -> DeviceInfo {
        DeviceInfo::new(Platform::Ios)
    }
    fn application(&self) -> AppInfo {
        AppInfo::new()
    }
}

#[test]
fn presse_papiers_absent_de_la_plateforme() {
    let _garde = set_thread_backend(Arc::new(Minimal));
    let attendu = Err(Error::Unsupported { feature: "presse-papiers", platform: Platform::current() });
    assert_eq!(clipboard::get_string(), attendu);
    assert_eq!(clipboard::set_string("x"), attendu.map(|_: Option<String>| ()));
}

#[test]
fn retours_haptiques_simules() {
    use haptics::{Feedback, Impact, Notification};
    let simule = MockBackend::new();
    let _garde = simule.install();
    haptics::impact(Impact::Heavy).unwrap();
    haptics::notification(Notification::Error).unwrap();
    haptics::selection().unwrap();
    assert_eq!(
        simule.haptics(),
        vec![Feedback::Impact(Impact::Heavy), Feedback::Notification(Notification::Error), Feedback::Selection]
    );
}

#[test]
fn retour_haptique_sans_effet_sur_le_bureau() {
    let _garde = set_thread_backend(native_backend());
    assert_eq!(haptics::impact(haptics::Impact::Light), Ok(()));
}

#[test]
fn retour_haptique_absent_de_la_plateforme() {
    let _garde = set_thread_backend(Arc::new(Minimal));
    assert_eq!(
        haptics::selection(),
        Err(Error::Unsupported { feature: "retour haptique", platform: Platform::current() })
    );
}

#[test]
fn motifs_de_vibration_android_valides() {
    use haptics::{Feedback, Impact, Notification};
    let tous = [
        Feedback::Selection,
        Feedback::Impact(Impact::Light),
        Feedback::Impact(Impact::Medium),
        Feedback::Impact(Impact::Heavy),
        Feedback::Notification(Notification::Success),
        Feedback::Notification(Notification::Warning),
        Feedback::Notification(Notification::Error),
    ];
    for f in tous {
        let (durees, amplitudes) = f.android_waveform();
        assert_eq!(durees.len(), amplitudes.len(), "{f:?}");
        assert_eq!((durees[0], amplitudes[0]), (0, 0), "{f:?} commence sans pause ni vibration");
        assert!(durees.iter().all(|&d| d >= 0) && durees.iter().sum::<i64>() <= 300, "{f:?} reste bref");
        assert!(amplitudes.iter().all(|a| (0..=255).contains(a)), "{f:?}");
        assert!(amplitudes.iter().any(|&a| a > 0), "{f:?} vibre");
    }
    // Plus fort = plus intense.
    let max = |f: Feedback| *f.android_waveform().1.iter().max().unwrap();
    assert!(max(Feedback::Impact(Impact::Light)) < max(Feedback::Impact(Impact::Medium)));
    assert!(max(Feedback::Impact(Impact::Medium)) < max(Feedback::Impact(Impact::Heavy)));
}

#[test]
fn liens_verifies_avant_le_systeme() {
    for ok in [
        "https://naflow.dev/docs?x=1#ancre",
        "http://localhost:8080/",
        "mailto:contact@exemple.fr",
        "tel:+33123456789",
        "sms:0612345678",
        "geo:48.85,2.35",
        "whatsapp://send?text=Bonjour",
        "HTTPS://EXEMPLE.FR/",
        "mon-app+test.v2://ecran",
    ] {
        assert!(linking::check_url(ok).is_ok(), "{ok} devrait être accepté");
    }
    assert_eq!(linking::check_url("HTTPS://EXEMPLE.FR/").unwrap(), "https");
    for refuse in [
        "",
        "javascript:alert(1)",
        "JavaScript:alert(1)",
        "vbscript:x",
        "data:text/html,<b>x</b>",
        "file:///data/data/dev.naflow/secret",
        "content://com.android.contacts/data",
        "intent://scan#Intent;scheme=zxing;end",
        "android-app://com.example",
        "about:blank",
        "blob:https://exemple.fr/1",
        "exemple.fr",
        "https:",
        "1http://x",
        "ht tp://x",
        "https://exemple.fr/ espace",
        "https://exemple.fr/\nligne",
    ] {
        assert!(matches!(linking::check_url(refuse), Err(Error::InvalidArgument(_))), "{refuse:?} devrait être refusé");
    }
    assert!(linking::check_url(&format!("https://x.fr/{}", "a".repeat(linking::MAX_URL_LEN))).is_err());
}

#[test]
fn liens_ouverts_avec_le_telephone_simule() {
    let simule = MockBackend::new();
    let _garde = simule.install();
    linking::open_url("https://naflow.dev").unwrap();
    linking::open_url("tel:+33123456789").unwrap();
    assert!(linking::open_url("javascript:alert(1)").is_err());
    assert_eq!(
        simule.opened_urls(),
        vec!["https://naflow.dev", "tel:+33123456789"],
        "le lien refusé n'atteint pas le système"
    );

    simule.set_url_handlers(false);
    let e = linking::open_url("whatsapp://send").unwrap_err();
    assert_eq!(e, Error::NoHandler("whatsapp://send".into()));
    assert_eq!(e.to_string(), "aucune app ne sait ouvrir « whatsapp://send »");
    assert_eq!(linking::open_url("file:///x").unwrap_err().to_string(), "lien « file:///x » refusé : schéma interdit");
}

#[test]
fn liens_absents_de_la_plateforme() {
    let _garde = set_thread_backend(Arc::new(Minimal));
    assert_eq!(
        linking::open_url("https://naflow.dev"),
        Err(Error::Unsupported { feature: "ouverture de liens", platform: Platform::current() })
    );
}

#[test]
fn ecran_allume_simule() {
    let simule = MockBackend::new();
    let _garde = simule.install();
    assert!(!simule.keep_awake());
    keep_awake::activate().unwrap();
    assert!(simule.keep_awake());
    keep_awake::deactivate().unwrap();
    assert!(!simule.keep_awake());
}

#[test]
fn ecran_allume_sans_effet_sur_le_bureau() {
    let _garde = set_thread_backend(native_backend());
    assert_eq!(keep_awake::activate(), Ok(()));
    assert_eq!(keep_awake::deactivate(), Ok(()));
}

#[test]
fn ecran_allume_absent_de_la_plateforme() {
    let _garde = set_thread_backend(Arc::new(Minimal));
    assert_eq!(
        keep_awake::activate(),
        Err(Error::Unsupported { feature: "écran allumé", platform: Platform::current() })
    );
}

#[test]
fn lien_de_lancement() {
    let simule = MockBackend::new();
    let _garde = simule.install();
    assert_eq!(linking::initial_url(), Ok(None), "ouverte normalement");
    simule.set_initial_url(Some("monapp://commande/42"));
    assert_eq!(linking::initial_url().unwrap().as_deref(), Some("monapp://commande/42"));

    let _bureau = set_thread_backend(native_backend());
    assert_eq!(linking::initial_url(), Ok(None), "pas de lien sur le bureau");
    let _minimal = set_thread_backend(Arc::new(Minimal));
    assert_eq!(
        linking::initial_url(),
        Err(Error::Unsupported { feature: "lien de lancement", platform: Platform::current() })
    );
}

#[test]
fn permissions_android_selon_la_version() {
    // Notifications : rien à accorder avant Android 13.
    assert!(Permission::Notifications.android_runtime_permissions(32).is_empty());
    assert_eq!(Permission::Notifications.android_runtime_permissions(33), ["android.permission.POST_NOTIFICATIONS"]);
    // Arrière-plan : la position suffit avant Android 10.
    assert_eq!(
        Permission::LocationBackground.android_runtime_permissions(28),
        Permission::Location.android_permissions()
    );
    assert_eq!(
        Permission::LocationBackground.android_runtime_permissions(29),
        ["android.permission.ACCESS_BACKGROUND_LOCATION"]
    );
    assert_eq!(Permission::Camera.android_runtime_permissions(26), ["android.permission.CAMERA"]);
}

#[test]
fn etat_android_d_une_permission() {
    let oui = AndroidState { granted: true, rationale: false };
    let jamais = AndroidState { granted: false, rationale: false };
    let refusee = AndroidState { granted: false, rationale: true };
    assert_eq!(android_status(Permission::Camera, &[oui]), PermissionStatus::Granted);
    assert_eq!(android_status(Permission::Camera, &[jamais]), PermissionStatus::Undetermined);
    assert_eq!(android_status(Permission::Camera, &[refusee]), PermissionStatus::Denied);
    // Rien à accorder (notifications avant Android 13) : acquise.
    assert_eq!(android_status(Permission::Notifications, &[]), PermissionStatus::Granted);
    // Position : l'approximative suffit ; le calendrier exige lecture et écriture.
    assert_eq!(android_status(Permission::Location, &[oui, jamais]), PermissionStatus::Granted);
    assert_eq!(android_status(Permission::Calendar, &[oui, jamais]), PermissionStatus::Undetermined);
    assert_eq!(android_status(Permission::Calendar, &[oui, refusee]), PermissionStatus::Denied);
}

#[test]
fn etat_android_apres_une_demande() {
    let oui = AndroidState { granted: true, rationale: false };
    let non = AndroidState { granted: false, rationale: false };
    let refusee = AndroidState { granted: false, rationale: true };
    assert_eq!(android_status_after_request(Permission::Camera, &[oui]), PermissionStatus::Granted);
    // Refusée, Android propose d'expliquer : on pourra redemander.
    assert_eq!(android_status_after_request(Permission::Camera, &[refusee]), PermissionStatus::Denied);
    // Refusée sans explication après une demande : plus de fenêtre possible.
    assert_eq!(android_status_after_request(Permission::Camera, &[non]), PermissionStatus::DeniedForever);
    assert_eq!(android_status_after_request(Permission::Location, &[oui, non]), PermissionStatus::Granted);
}

#[test]
fn refus_garde_d_une_session_a_l_autre() {
    use PermissionStatus::*;
    let oui = AndroidState { granted: true, rationale: false };
    let non = AndroidState { granted: false, rationale: false };
    let refusee = AndroidState { granted: false, rationale: true };
    let camera = Permission::Camera;
    // État : « jamais demandée » et « refusée définitivement » se ressemblent pour Android ;
    // le repère les sépare.
    assert_eq!(android_status_known(camera, &[non], false), Undetermined);
    assert_eq!(android_status_known(camera, &[non], true), DeniedForever);
    assert_eq!(android_status_known(camera, &[refusee], true), Denied);
    assert_eq!(android_status_known(camera, &[oui], true), Granted);
    // Demande sans fenêtre : refus définitif seulement si déjà refusée (sinon rien de conclu).
    assert_eq!(android_request_outcome(camera, &[non], false, true), DeniedForever);
    assert_eq!(android_request_outcome(camera, &[non], false, false), Undetermined);
    // Demande avec fenêtre : un vrai premier refus laisse une explication attendue.
    assert_eq!(android_request_outcome(camera, &[refusee], true, false), Denied);
    // Fenêtre fermée sans choix (retour, toucher à côté) : Android ne compte pas de refus,
    // la fenêtre reviendra (B-098e) ; pas de refus définitif, pas de repère.
    assert_eq!(android_request_outcome(camera, &[non], true, false), Undetermined);
    assert_eq!(refused_flag_after(android_request_outcome(camera, &[non], true, false)), None);
    // Second refus (« ne plus demander ») : explication plus attendue, refus déjà connu.
    assert_eq!(android_request_outcome(camera, &[non], true, true), DeniedForever);
    assert_eq!(android_request_outcome(camera, &[oui], true, true), Granted);
    // Repère : effacé si accordée (retirée ensuite dans les réglages, elle pourra être
    // redemandée), posé si refusée, inchangé sinon.
    assert_eq!(refused_flag_after(Granted), Some(false));
    assert_eq!(refused_flag_after(Denied), Some(true));
    assert_eq!(refused_flag_after(DeniedForever), Some(true));
    assert_eq!(refused_flag_after(Undetermined), None);
}
