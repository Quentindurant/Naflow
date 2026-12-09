//! Les modules natifs sont accessibles depuis la façade `naflow`.

#[test]
fn register_build_info_enregistre_la_version_du_cargo_toml() {
    // Ce que fait `naflow::main!` au démarrage de l'app.
    naflow::register_build_info!();
    let compilation = naflow::modules::application::build_info();
    assert_eq!(compilation.version.as_deref(), Some(env!("CARGO_PKG_VERSION")));
    // Le backend natif du bureau la renvoie.
    assert_eq!(naflow::modules::native_backend().application().version.as_deref(), Some(naflow::VERSION));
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
