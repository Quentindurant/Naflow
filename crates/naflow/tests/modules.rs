//! Les modules natifs sont accessibles depuis la façade `naflow`.

#[test]
fn informations_de_compilation_enregistrees() {
    // Ce que fait `naflow::main!` au démarrage de l'app.
    naflow::register_build_info!();
    let compilation = naflow::modules::application::build_info();
    assert_eq!(compilation.version.as_deref(), Some(env!("CARGO_PKG_VERSION")));
    // Le backend natif du bureau la renvoie.
    assert_eq!(naflow::modules::native_backend().application().version.as_deref(), Some(naflow::VERSION));

    // Seul test qui écrit les informations de compilation (état global du processus) : la
    // suite est ici plutôt que dans un test parallèle.
    // Ce que fait `naflow build` : il fournit NAFLOW_GIT_COMMIT et NAFLOW_BUILD_DATE à la
    // compilation ; ici on les passe directement.
    let info = naflow::register_build(
        naflow::modules::application::AppInfo::new().with_version("2.0.0"),
        Some("3f2a9c1b7d04"),
        Some("2026-12-09"),
    );
    assert_eq!(info.commit.as_deref(), Some("3f2a9c1b7d04"));
    assert_eq!(info.build_date.as_deref(), Some("2026-12-09"));
    let enregistre = naflow::modules::application::build_info();
    assert_eq!(enregistre.commit.as_deref(), Some("3f2a9c1b7d04"));
    // Valeurs vides : ignorées.
    let info = naflow::register_build(naflow::modules::application::AppInfo::new(), Some(""), None);
    assert_eq!((info.commit, info.build_date), (None, None));
}

#[test]
fn telephone_simule_depuis_la_facade() {
    use naflow::modules::{device, mock::MockBackend, permissions, Permission, PermissionStatus, Platform};
    let telephone = MockBackend::new();
    let _garde = telephone.install();
    assert_eq!(device::platform(), Platform::Android);
    permissions::request(Permission::Notifications, |r| assert_eq!(r, Ok(PermissionStatus::Granted)));
    assert_eq!(telephone.requests(), vec![Permission::Notifications]);
}
