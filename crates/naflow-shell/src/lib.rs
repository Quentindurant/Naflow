//! # naflow-shell
//!
//! Intégration plateforme via `winit` : une seule base de code pour Android, iOS,
//! macOS, Windows et Linux. Gère la fenêtre, la surface GPU, le cycle de vie mobile
//! (mise en arrière-plan / retour), le tactile, la souris, le clavier et l'IME.
//!
//! La boucle est **pilotée par les événements** : sans animation ni interaction,
//! l'application ne dessine rien et ne consomme pas de batterie.
#![forbid(unsafe_code)]

use naflow_core::app::App;
use naflow_core::event::{Event, Key, PointerKind};
use naflow_core::geom::Point;
use naflow_core::tree::with_tree;
use naflow_core::view::View;
use naflow_render::Renderer;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key as WKey, NamedKey};
use winit::window::{Window, WindowId};

#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

/// Options de lancement.
#[derive(Clone, Debug)]
pub struct Config {
    pub title: String,
    /// Taille initiale de la fenêtre sur desktop (pixels logiques). Ignorée sur mobile.
    pub width: f64,
    pub height: f64,
}

impl Default for Config {
    fn default() -> Self {
        // Format « téléphone » par défaut pour développer sur desktop.
        Self { title: "Naflow".into(), width: 400.0, height: 820.0 }
    }
}

struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Renderer,
    format: wgpu::TextureFormat,
}

struct Surface {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

struct Shell<F> {
    config: Config,
    build: Option<F>,
    app: Option<App>,
    gpu: Option<Gpu>,
    surface: Option<Surface>,
    start: Instant,
    cursor: Point,
    mouse_down: bool,
    primary_touch: Option<u64>,
    ime_on: bool,
    /// Lecteurs d'écran (TalkBack ; ADR 0020).
    a11y: accessibilite::Lecteur,
}

impl<F, V> Shell<F>
where
    F: FnOnce() -> V,
    V: View,
{
    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    fn create_surface(&mut self, event_loop: &ActiveEventLoop) {
        let attrs = Window::default_attributes().with_title(self.config.title.clone());
        // La taille de `Config` est celle de la fenêtre sur desktop. Sur iOS, winit l'appliquait
        // à la fenêtre de l'app : 400×820 points sur un iPhone de 402×874, avec une bande noire
        // en bas (vu sur le simulateur, ADR 0017). Sur mobile, la fenêtre prend tout l'écran.
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        let attrs = attrs.with_inner_size(LogicalSize::new(self.config.width, self.config.height));
        let window = Arc::new(event_loop.create_window(attrs).expect("création de la fenêtre"));
        self.a11y.installer(event_loop, &window);

        if self.gpu.is_none() {
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
            let surface = instance.create_surface(window.clone()).expect("surface GPU");
            let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: Some(&surface),
                ..Default::default()
            }))
            .expect("aucun GPU compatible");
            log::info!("naflow {}: GPU = {:?}", env!("CARGO_PKG_VERSION"), adapter.get_info());
            let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("naflow"),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
                ..Default::default()
            }))
            .expect("device GPU");
            let caps = surface.get_capabilities(&adapter);
            let format = Renderer::pick_format(&caps.formats);
            let renderer = Renderer::new(&device, format);
            self.gpu = Some(Gpu { instance, adapter, device, queue, renderer, format });
            self.finish_surface(window, surface);
        } else {
            let gpu = self.gpu.as_ref().unwrap();
            let surface = gpu.instance.create_surface(window.clone()).expect("surface GPU");
            self.finish_surface(window, surface);
        }
    }

    fn finish_surface(&mut self, window: Arc<Window>, surface: wgpu::Surface<'static>) {
        let gpu = self.gpu.as_ref().unwrap();
        let size = surface_size(&window);
        let caps = surface.get_capabilities(&gpu.adapter);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: gpu.format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&gpu.device, &config);

        // L'interface est construite une seule fois et survit aux mises en arrière-plan.
        if self.app.is_none() {
            let build = self.build.take().expect("vue racine");
            self.app = Some(App::new(build));
        }
        let app = self.app.as_mut().unwrap();
        app.resize(size.width, size.height, window.scale_factor() as f32);
        if let Some(insets) = safe_area_of(&window) {
            app.set_safe_area(insets);
        }
        apply_text_scale(app);
        naflow_core::anim::reset_clock();
        window.request_redraw();
        self.surface = Some(Surface { window, surface, config });
    }

    fn redraw(&mut self) {
        let now = self.now();
        let (Some(app), Some(gpu), Some(s)) = (self.app.as_mut(), self.gpu.as_mut(), self.surface.as_mut()) else {
            return;
        };
        let frame = match s.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                s.surface.configure(&gpu.device, &s.config);
                s.window.request_redraw();
                return;
            }
            _ => {
                s.window.request_redraw();
                return;
            }
        };
        let scene = app.frame(now);
        with_tree(|t| gpu.renderer.prepare(&gpu.device, &gpu.queue, scene, &mut t.text.font_system, &t.images));
        let view = frame.texture.create_view(&Default::default());
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        gpu.renderer.render(&mut enc, &view, scene.clear);
        gpu.queue.submit([enc.finish()]);
        s.window.pre_present_notify();
        gpu.queue.present(frame);
        self.a11y.mettre_a_jour();
        // Repère observable par la CI (journal du simulateur iOS, logcat) : l'app a dessiné.
        static FIRST_FRAME: std::sync::Once = std::sync::Once::new();
        FIRST_FRAME.call_once(|| {
            log::info!("naflow : première image affichée ({}×{} px)", s.config.width, s.config.height);
        });
        self.after_input();
    }

    /// Demande une frame si nécessaire et synchronise le clavier virtuel.
    fn after_input(&mut self) {
        let (Some(app), Some(s)) = (self.app.as_ref(), self.surface.as_ref()) else { return };
        let focused = app.focused_input();
        if focused.is_some() != self.ime_on {
            self.ime_on = focused.is_some();
            s.window.set_ime_allowed(self.ime_on);
        }
        if let Some(r) = focused {
            s.window.set_ime_cursor_area(
                winit::dpi::LogicalPosition::new(r.x as f64, r.y as f64),
                LogicalSize::new(r.w as f64, r.h as f64),
            );
        }
        if app.needs_frame() {
            s.window.request_redraw();
        }
    }

    fn send(&mut self, e: Event) {
        if let Some(app) = self.app.as_mut() {
            app.handle(e);
        }
        self.after_input();
    }

    fn logical(&self, x: f64, y: f64) -> Point {
        let scale = self.surface.as_ref().map(|s| s.window.scale_factor()).unwrap_or(1.0);
        Point::new((x / scale) as f32, (y / scale) as f32)
    }
}

impl<F, V> ApplicationHandler for Shell<F>
where
    F: FnOnce() -> V,
    V: View,
{
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.surface.is_none() {
            self.create_surface(event_loop);
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        // Android/iOS : la surface est détruite en arrière-plan, l'état UI est conservé.
        self.surface = None;
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let Some(s) = self.surface.as_ref() {
            self.a11y.evenement(&s.window, &event);
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let (Some(s), Some(gpu)) = (self.surface.as_mut(), self.gpu.as_ref()) {
                    s.config.width = size.width.max(1);
                    s.config.height = size.height.max(1);
                    s.surface.configure(&gpu.device, &s.config);
                    let scale = s.window.scale_factor() as f32;
                    let insets = safe_area_of(&s.window);
                    if let Some(app) = self.app.as_mut() {
                        app.resize(size.width, size.height, scale);
                        if let Some(insets) = insets {
                            app.set_safe_area(insets);
                        }
                    }
                    s.window.request_redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let (Some(s), Some(app)) = (self.surface.as_ref(), self.app.as_mut()) {
                    let size = surface_size(&s.window);
                    app.resize(size.width, size.height, scale_factor as f32);
                    s.window.request_redraw();
                }
            }
            WindowEvent::Focused(true) => {
                if let (Some(s), Some(app)) = (self.surface.as_ref(), self.app.as_mut()) {
                    apply_text_scale(app);
                    s.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = self.logical(position.x, position.y);
                self.send(Event::PointerMove { pos: self.cursor, kind: PointerKind::Mouse });
            }
            WindowEvent::CursorLeft { .. } => {
                if !self.mouse_down {
                    self.send(Event::PointerLeave);
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let pos = self.cursor;
                self.mouse_down = state == ElementState::Pressed;
                self.send(match state {
                    ElementState::Pressed => Event::PointerDown { pos, kind: PointerKind::Mouse },
                    ElementState::Released => Event::PointerUp { pos, kind: PointerKind::Mouse },
                });
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(x, y) => Point::new(-x * 40.0, -y * 40.0),
                    MouseScrollDelta::PixelDelta(p) => {
                        let l = self.logical(p.x, p.y);
                        Point::new(-l.x, -l.y)
                    }
                };
                self.send(Event::Wheel { pos: self.cursor, delta: d });
            }
            WindowEvent::Touch(t) => {
                // Un doigt principal pilote les gestes ; les autres sont ignorés (pour l'instant).
                let pos = self.logical(t.location.x, t.location.y);
                match t.phase {
                    TouchPhase::Started if self.primary_touch.is_none() => {
                        self.primary_touch = Some(t.id);
                        self.send(Event::PointerDown { pos, kind: PointerKind::Touch });
                    }
                    TouchPhase::Moved if self.primary_touch == Some(t.id) => {
                        self.send(Event::PointerMove { pos, kind: PointerKind::Touch });
                    }
                    TouchPhase::Ended if self.primary_touch == Some(t.id) => {
                        self.primary_touch = None;
                        self.send(Event::PointerUp { pos, kind: PointerKind::Touch });
                    }
                    TouchPhase::Cancelled if self.primary_touch == Some(t.id) => {
                        self.primary_touch = None;
                        self.send(Event::PointerCancel);
                    }
                    _ => {}
                }
            }
            // Bouton / geste retour d'Android (winit le traduit en « BrowserBack »).
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && event.logical_key == WKey::Named(NamedKey::BrowserBack) =>
            {
                if event.repeat {
                    return;
                }
                self.send(Event::Back);
                let exit = self.app.as_mut().is_some_and(|app| app.take_exit_request());
                // Personne ne l'a traité : on ferme l'app, comme une app Android native (la
                // fin de la boucle termine l'activité). Sur ordinateur, la touche « précédent »
                // d'un clavier ne ferme pas la fenêtre.
                if exit && cfg!(target_os = "android") {
                    event_loop.exit();
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let key = match &event.logical_key {
                    WKey::Named(NamedKey::Backspace) => Some(Key::Backspace),
                    WKey::Named(NamedKey::Delete) => Some(Key::Delete),
                    WKey::Named(NamedKey::ArrowLeft) => Some(Key::Left),
                    WKey::Named(NamedKey::ArrowRight) => Some(Key::Right),
                    WKey::Named(NamedKey::ArrowUp) => Some(Key::Up),
                    WKey::Named(NamedKey::ArrowDown) => Some(Key::Down),
                    WKey::Named(NamedKey::Home) => Some(Key::Home),
                    WKey::Named(NamedKey::End) => Some(Key::End),
                    WKey::Named(NamedKey::Enter) => Some(Key::Enter),
                    WKey::Named(NamedKey::Escape) => Some(Key::Escape),
                    WKey::Named(NamedKey::Tab) => Some(Key::Tab),
                    _ => None,
                };
                if let Some(k) = key {
                    self.send(Event::Key(k));
                } else if let Some(text) = event.text.as_ref() {
                    if !self.ime_composing() {
                        self.send(Event::Text(text.to_string()));
                    }
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => self.send(Event::Text(text)),
            _ => {}
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, (): ()) {
        // Réveil par `naflow_core::ui` : les tâches s'exécutent au début de la frame.
        if let Some(s) = self.surface.as_ref() {
            s.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::Wait);
        if let (Some(app), Some(s)) = (self.app.as_ref(), self.surface.as_ref()) {
            if app.needs_frame() {
                s.window.request_redraw();
            }
        }
    }
}

impl<F> Shell<F> {
    fn ime_composing(&self) -> bool {
        false
    }
}

/// Marges de la zone sûre fournies par la plateforme, en pixels logiques ; `None` si elle
/// n'en fournit pas.
#[cfg(target_os = "android")]
fn safe_area_of(window: &Window) -> Option<naflow_core::safe_area::Insets> {
    use winit::platform::android::WindowExtAndroid;
    // Le « rectangle de contenu » d'Android : la partie de la fenêtre que les barres système
    // ne recouvrent pas.
    let r = window.content_rect();
    let size = window.inner_size();
    let insets = naflow_core::safe_area::Insets::from_content_rect(
        (r.left, r.top, r.right, r.bottom),
        size.width,
        size.height,
        window.scale_factor() as f32,
    );
    log::info!(
        "zone sûre : haut {}, droite {}, bas {}, gauche {} (fenêtre {}×{} px)",
        insets.top,
        insets.right,
        insets.bottom,
        insets.left,
        size.width,
        size.height
    );
    Some(insets)
}

/// iOS : winit donne la fenêtre entière (`outer_*`) et sa zone sûre (`inner_*`, d'après
/// `safeAreaInsets` de UIKit) ; les marges sont la différence. Doit être appelé sur le
/// thread principal, comme tous les rappels de la boucle d'évènements.
#[cfg(target_os = "ios")]
fn safe_area_of(window: &Window) -> Option<naflow_core::safe_area::Insets> {
    let (outer_pos, inner_pos) = (window.outer_position().ok()?, window.inner_position().ok()?);
    let (outer, inner) = (window.outer_size(), window.inner_size());
    let insets = naflow_core::safe_area::Insets::from_frames(
        (outer_pos.x, outer_pos.y, outer.width, outer.height),
        (inner_pos.x, inner_pos.y, inner.width, inner.height),
        window.scale_factor() as f32,
    );
    log::info!(
        "zone sûre : haut {}, droite {}, bas {}, gauche {} (fenêtre {}×{} px)",
        insets.top,
        insets.right,
        insets.bottom,
        insets.left,
        outer.width,
        outer.height
    );
    Some(insets)
}

/// Bureau : pas de zone cachée.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn safe_area_of(_window: &Window) -> Option<naflow_core::safe_area::Insets> {
    None
}

/// Facteur de taille du texte choisi dans les réglages d'accessibilité du système ; `None`
/// si la plateforme n'en fournit pas (ou si la lecture échoue : le texte garde sa taille).
#[cfg(target_os = "android")]
fn text_scale_of() -> Option<f32> {
    match naflow_android::font_scale() {
        Ok(s) => Some(s),
        Err(e) => {
            log::warn!("taille du texte du système illisible : {e}");
            None
        }
    }
}

/// iOS : Dynamic Type. `UIFontMetrics` agrandit une taille de référence selon la catégorie
/// choisie dans Réglages > Accessibilité ; 17 pt est la taille du corps de texte par défaut.
#[cfg(target_os = "ios")]
fn text_scale_of() -> Option<f32> {
    const CORPS: f64 = 17.0;
    let metrics = objc2_ui_kit::UIFontMetrics::defaultMetrics();
    Some((metrics.scaledValueForValue(CORPS) / CORPS) as f32)
}

/// Bureau : le texte garde sa taille.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn text_scale_of() -> Option<f32> {
    None
}

/// Lit la taille du texte du système et l'applique (au démarrage, et à chaque retour au
/// premier plan : l'utilisateur a pu la changer dans les réglages entre-temps).
fn apply_text_scale(app: &mut App) {
    if let Some(scale) = text_scale_of() {
        if with_tree(|t| t.text_scale) != scale {
            log::info!("taille du texte du système : {:.0} %", scale * 100.0);
        }
        app.set_text_scale(scale);
    }
}

/// Lecteurs d'écran : l'arbre d'accessibilité du noyau ([`naflow_core::a11y`]) transmis au
/// système par l'adaptateur d'AccessKit ([ADR 0020]).
///
/// Le système interroge l'accessibilité depuis son propre thread (le thread UI de Java sur
/// Android), alors que l'arbre appartient au thread de l'interface. Les rappels ne touchent
/// donc jamais à l'arbre : l'activation répond « pas encore » (AccessKit affiche une racine
/// provisoire) et demande une frame ; après chaque frame, la coque envoie l'arbre complet
/// (`update_if_active` : rien à faire tant qu'aucun service d'accessibilité n'est actif).
/// Les actions (double appui) passent par la file de l'ADR 0014.
///
/// [ADR 0020]: https://github.com/Quentindurant/Naflow/blob/main/docs/adr/0020-accessibilite-accesskit.md
mod accessibilite {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    use naflow_core::a11y::accesskit;
    use winit::event::WindowEvent;
    use winit::event_loop::ActiveEventLoop;
    use winit::window::Window;

    #[derive(Default)]
    pub(crate) struct Lecteur {
        #[cfg(target_os = "android")]
        adaptateur: Option<naflow_android::AccessibilityAdapter>,
        /// iOS : `accesskit_winit` pose `accesskit_ios` sur la `UIView` de winit.
        #[cfg(target_os = "ios")]
        adaptateur: Option<accesskit_winit::Adapter>,
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    struct Activation(naflow_core::ui::UiHandle);

    #[cfg(any(target_os = "android", target_os = "ios"))]
    impl accesskit::ActivationHandler for Activation {
        fn request_initial_tree(&mut self) -> Option<accesskit::TreeUpdate> {
            log::info!("accessibilité : service actif, envoi de l'arbre");
            // Une frame suivra : l'arbre complet part après elle.
            self.0.post(|| naflow_core::tree::with_tree(|t| t.needs_paint = true));
            None
        }
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    struct Actions(naflow_core::ui::UiHandle);

    #[cfg(any(target_os = "android", target_os = "ios"))]
    impl accesskit::ActionHandler for Actions {
        fn do_action(&mut self, request: accesskit::ActionRequest) {
            let (cible, action) = (request.target_node, request.action);
            self.0.post(move || {
                let fait = naflow_core::a11y::node_id(cible).is_some_and(|id| naflow_core::a11y::perform(id, action));
                log::info!("accessibilité : action {action:?} {}", if fait { "faite" } else { "ignorée" });
            });
        }
    }

    #[cfg(target_os = "ios")]
    struct Desactivation;

    #[cfg(target_os = "ios")]
    impl accesskit::DeactivationHandler for Desactivation {
        fn deactivate_accessibility(&mut self) {
            log::info!("accessibilité : service arrêté");
        }
    }

    impl Lecteur {
        /// Pose l'adaptateur sur la fenêtre qui vient d'être créée, sur le thread de
        /// l'interface. Android : une fois par app (la vue de NativeActivity ne change pas) ;
        /// iOS : une fois par fenêtre, avant qu'elle ne soit affichée.
        #[allow(unused_variables)]
        pub(crate) fn installer(&mut self, event_loop: &ActiveEventLoop, window: &Window) {
            #[cfg(target_os = "android")]
            if self.adaptateur.is_none() {
                let ui = naflow_core::ui::handle();
                match naflow_android::install_accessibility(Activation(ui.clone()), Actions(ui)) {
                    Ok(a) => self.adaptateur = Some(a),
                    Err(e) => log::error!("accessibilité indisponible : {e}"),
                }
            }
            #[cfg(target_os = "ios")]
            {
                let ui = naflow_core::ui::handle();
                self.adaptateur = Some(accesskit_winit::Adapter::with_direct_handlers(
                    event_loop,
                    window,
                    Activation(ui.clone()),
                    Actions(ui),
                    Desactivation,
                ));
                log::info!("accessibilité : adaptateur posé sur la UIView de winit");
            }
        }

        /// Chaque évènement de la fenêtre passe d'abord par l'adaptateur (exigé par
        /// `accesskit_winit`).
        #[allow(unused_variables)]
        pub(crate) fn evenement(&mut self, window: &Window, event: &WindowEvent) {
            #[cfg(target_os = "ios")]
            if let Some(a) = self.adaptateur.as_mut() {
                a.process_event(window, event);
            }
        }

        /// Après une frame : envoie l'arbre si un service d'accessibilité l'écoute.
        pub(crate) fn mettre_a_jour(&mut self) {
            #[cfg(any(target_os = "android", target_os = "ios"))]
            if let Some(a) = self.adaptateur.as_mut() {
                a.update_if_active(|| naflow_core::tree::with_tree(|t| t.accesskit_update()));
            }
        }
    }
}

/// Taille de la surface de rendu, en pixels physiques : toute la fenêtre. Sur iOS,
/// `inner_size` ne donne que la zone sûre ; l'app dessine sur tout l'écran (comme les
/// évènements `Resized` d'iOS, qui portent la taille de la fenêtre entière) et `safe_area`
/// décale le contenu.
fn surface_size(window: &Window) -> winit::dpi::PhysicalSize<u32> {
    #[cfg(target_os = "ios")]
    return window.outer_size();
    #[cfg(not(target_os = "ios"))]
    return window.inner_size();
}

fn run_with_event_loop<F, V>(event_loop: EventLoop<()>, config: Config, build: F)
where
    F: FnOnce() -> V,
    V: View,
{
    event_loop.set_control_flow(ControlFlow::Wait);
    // Une tâche confiée au thread de l'interface depuis un autre thread réveille la boucle
    // (`user_event`), qui demande une frame : la tâche s'y exécute (ADR 0014).
    let proxy = std::sync::Mutex::new(event_loop.create_proxy());
    naflow_core::ui::set_waker(move || {
        let _ = proxy.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send_event(());
    });
    let mut shell = Shell {
        config,
        build: Some(build),
        app: None,
        gpu: None,
        surface: None,
        start: Instant::now(),
        cursor: Point::ZERO,
        mouse_down: false,
        primary_touch: None,
        ime_on: false,
        a11y: accessibilite::Lecteur::default(),
    };
    event_loop.run_app(&mut shell).expect("boucle d'événements");
}

/// iOS : le journal va sur la sortie d'erreur, que `xcrun simctl launch --stderr=…` et
/// Xcode récupèrent (ADR 0017). Sans lui, `log::info!` ne serait écrit nulle part.
#[cfg(target_os = "ios")]
mod ios_log {
    struct Stderr;

    impl log::Log for Stderr {
        fn enabled(&self, metadata: &log::Metadata) -> bool {
            metadata.level() <= log::Level::Info
        }

        fn log(&self, record: &log::Record) {
            if self.enabled(record.metadata()) {
                eprintln!("{} {}: {}", record.level(), record.target(), record.args());
            }
        }

        fn flush(&self) {}
    }

    pub fn init() {
        static LOGGER: Stderr = Stderr;
        if log::set_logger(&LOGGER).is_ok() {
            log::set_max_level(log::LevelFilter::Info);
        }
    }
}

/// Lance l'application (desktop et iOS).
#[cfg(not(target_os = "android"))]
pub fn run<F, V>(config: Config, build: F)
where
    F: FnOnce() -> V,
    V: View,
{
    #[cfg(target_os = "ios")]
    ios_log::init();
    let event_loop = EventLoop::new().expect("boucle d'événements");
    run_with_event_loop(event_loop, config, build);
}

/// Lance l'application sur Android (appelé depuis `android_main`).
#[cfg(target_os = "android")]
pub fn run_android<F, V>(android_app: AndroidApp, config: Config, build: F)
where
    F: FnOnce() -> V,
    V: View,
{
    use winit::platform::android::EventLoopBuilderExtAndroid;
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info));
    // Les modules natifs agissent sur la fenêtre de cette activité (écran allumé…).
    naflow_android::set_activity(&android_app);
    let event_loop = EventLoop::builder().with_android_app(android_app).build().expect("boucle d'événements");
    run_with_event_loop(event_loop, config, build);
}
