//! # Naflow 🦀
//!
//! Framework d'applications mobiles **multiplateformes** en Rust, pensé pour la
//! performance : une seule base de code pour **Android, iOS**, macOS, Windows et Linux.
//!
//! ```ignore
//! use naflow::prelude::*;
//!
//! fn app() -> impl View {
//!     let count = signal(0);
//!     col((
//!         text(move || format!("Compteur : {}", count.get())).font_size(32.0).bold(),
//!         button("+1").on_click(move || count.update(|c| *c += 1)),
//!     ))
//!     .gap(16.0)
//!     .center()
//! }
//!
//! naflow::main!(app);
//! ```
//!
//! ## Architecture
//! - **Réactivité à grain fin** (signaux) : pas de DOM virtuel ni de re-rendu de composants ;
//!   seule la propriété concernée est mise à jour.
//! - **Layout flexbox** (taffy), le même modèle que React Native.
//! - **Rendu GPU propre** (wgpu : Vulkan / Metal / DX12 / GLES) façon Flutter : pixel-identique
//!   sur toutes les plateformes, un seul draw call par frame.
//! - **Zéro runtime** : pas de JavaScript, pas de VM, pas de ramasse-miettes.
#![forbid(unsafe_code)]

pub mod headless;

/// Version de Naflow (SemVer), identique pour toutes les crates du projet.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub use naflow_core as core;
/// Fonctionnalités natives (équivalents des `expo-*`) : `device`, `application`, `permissions`…
pub use naflow_modules as modules;
pub use naflow_reactive as reactive;
pub use naflow_render as render;
pub use naflow_shell as shell;
pub use naflow_shell::Config;

#[cfg(target_os = "android")]
pub use naflow_shell::AndroidApp;

pub mod prelude {
    pub use naflow_core::anim::{animated, Transition};
    pub use naflow_core::geom::{Color, Point, Radii, Rect, Size};
    pub use naflow_core::scene::ImageId;
    pub use naflow_core::text::{FontWeight, TextAlign};
    pub use naflow_core::theme;
    pub use naflow_core::tree::Shadow;
    pub use naflow_core::view::{AnyView, Element, View, ViewSeq};
    pub use naflow_core::widgets::*;
    pub use naflow_reactive::{batch, effect, memo, on_cleanup, signal, untrack, Memo, Signal};
}

/// Lance l'application sur desktop / iOS.
#[cfg(not(target_os = "android"))]
pub fn run<V: naflow_core::view::View>(config: Config, build: impl FnOnce() -> V) {
    naflow_shell::run(config, build);
}

/// Lance l'application sur Android.
#[cfg(target_os = "android")]
pub fn run_android<V: naflow_core::view::View>(app: AndroidApp, config: Config, build: impl FnOnce() -> V) {
    naflow_shell::run_android(app, config, build);
}

/// Charge une image PNG/JPEG et la rend disponible pour `image(id)`.
/// Les images de plus de 1024 px de côté sont réduites (atlas GPU partagé).
pub fn load_image(bytes: &[u8]) -> Result<naflow_core::scene::ImageId, String> {
    let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let img = if img.width().max(img.height()) > 1024 {
        img.resize(1024, 1024, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let data = naflow_core::scene::ImageData { width: w, height: h, rgba: std::sync::Arc::new(rgba.into_raw()) };
    Ok(naflow_core::tree::with_tree(|t| t.load_image(data)))
}

/// Génère les points d'entrée pour toutes les plateformes à partir d'une fonction de vue.
///
/// ```ignore
/// naflow::main!(app);                       // titre par défaut
/// naflow::main!(app, "Mon application");    // titre personnalisé
/// ```
///
/// À placer dans `lib.rs` (Android charge une bibliothèque `cdylib`) ; le binaire
/// desktop/iOS appelle simplement `ma_crate::start()`.
#[macro_export]
macro_rules! main {
    ($app:path) => {
        $crate::main!($app, "Naflow");
    };
    ($app:path, $title:expr) => {
        /// Point d'entrée desktop / iOS.
        #[cfg(not(target_os = "android"))]
        pub fn start() {
            $crate::register_build_info!();
            $crate::run($crate::Config { title: $title.into(), ..Default::default() }, $app);
        }

        /// Sur Android, le point d'entrée est `android_main` (appelé par le système).
        #[cfg(target_os = "android")]
        pub fn start() {}

        /// Point d'entrée Android (NativeActivity).
        #[cfg(target_os = "android")]
        #[no_mangle]
        fn android_main(app: $crate::AndroidApp) {
            $crate::register_build_info!();
            $crate::run_android(app, $crate::Config { title: $title.into(), ..Default::default() }, $app);
        }
    };
}

/// Enregistre la version du `Cargo.toml` de l'app pour `naflow::modules::application::info()`
/// (appelé par [`main!`] ; utile seulement si tu écris tes propres points d'entrée).
#[macro_export]
macro_rules! register_build_info {
    () => {
        $crate::modules::application::register_build_info(
            $crate::modules::application::AppInfo::new().with_version(env!("CARGO_PKG_VERSION")),
        )
    };
}
