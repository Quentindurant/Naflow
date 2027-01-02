//! Mode sans écran : pilote une application avec de vrais gestes simulés et rend
//! ses frames sur le GPU (ou un GPU logiciel). Idéal pour les tests d'interface,
//! les captures pour les stores et l'intégration continue.
//!
//! ```ignore
//! let mut h = Headless::new(app, 390, 844, 3.0)?;
//! h.tap_label("plus");
//! h.screenshot("compteur.png")?;
//! ```

use naflow_core::app::App;
use naflow_core::event::{Event, Key, PointerKind};
use naflow_core::geom::Point;
use naflow_core::tree::with_tree;
use naflow_core::view::View;
use naflow_render::Offscreen;

pub struct Headless {
    pub app: App,
    gpu: Option<Offscreen>,
    /// Horloge simulée (secondes).
    pub time: f64,
    pub last_frame_ms: f64,
}

impl Headless {
    /// `width`/`height` en points logiques (ex. iPhone 14 : 390×844 à 3×).
    pub fn new<V: View>(build: impl FnOnce() -> V, width: u32, height: u32, scale: f32) -> Result<Self, String> {
        crate::connect_modules_to_ui();
        let mut app = App::new(build);
        app.resize((width as f32 * scale) as u32, (height as f32 * scale) as u32, scale);
        let mut h = Self { app, gpu: None, time: 0.0, last_frame_ms: 0.0 };
        h.frame();
        Ok(h)
    }

    /// Initialise le GPU (appelé automatiquement par `render`).
    pub fn gpu(&mut self) -> Result<&mut Offscreen, String> {
        if self.gpu.is_none() {
            self.gpu = Some(Offscreen::new()?);
        }
        Ok(self.gpu.as_mut().unwrap())
    }

    /// Avance l'horloge d'une frame (60 Hz) et recalcule layout + scène.
    pub fn frame(&mut self) {
        self.time += 1.0 / 60.0;
        let t0 = std::time::Instant::now();
        self.app.frame(self.time);
        self.last_frame_ms = t0.elapsed().as_secs_f64() * 1000.0;
    }

    /// Laisse les animations et l'inertie se terminer (au plus `max_secs` simulées).
    pub fn settle(&mut self, max_secs: f64) {
        let end = self.time + max_secs;
        self.frame();
        while self.app.needs_frame() && self.time < end {
            self.frame();
        }
    }

    /// Avance le temps simulé de `secs`, frame par frame.
    pub fn advance(&mut self, secs: f64) {
        let end = self.time + secs;
        while self.time < end {
            self.frame();
        }
    }

    pub fn send(&mut self, e: Event) {
        self.app.handle(e);
    }

    /// Appui bref au point donné (pixels logiques).
    pub fn tap(&mut self, p: Point) {
        self.send(Event::PointerDown { pos: p, kind: PointerKind::Touch });
        self.frame();
        self.send(Event::PointerUp { pos: p, kind: PointerKind::Touch });
        self.frame();
    }

    /// Appui sur l'élément portant `.label(label)`.
    pub fn tap_label(&mut self, label: &str) {
        let p = self.center_of_label(label).unwrap_or_else(|| panic!("aucun élément « {label} » visible"));
        self.tap(p);
    }

    /// Appui sur le texte affiché `text`.
    pub fn tap_text(&mut self, text: &str) {
        let p = with_tree(|t| t.find_text(text).and_then(|id| t.painted_center(id)))
            .unwrap_or_else(|| panic!("aucun texte « {text} » visible"));
        self.tap(p);
    }

    pub fn center_of_label(&self, label: &str) -> Option<Point> {
        with_tree(|t| t.find_by_label(label).and_then(|id| t.painted_center(id)))
    }

    /// Glissement du doigt de `from` à `to` en `secs` secondes (lâcher = inertie).
    pub fn swipe(&mut self, from: Point, to: Point, secs: f64) {
        self.send(Event::PointerDown { pos: from, kind: PointerKind::Touch });
        self.frame();
        let steps = ((secs * 60.0).ceil() as usize).max(2);
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let p = Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
            self.send(Event::PointerMove { pos: p, kind: PointerKind::Touch });
            self.frame();
        }
        self.send(Event::PointerUp { pos: to, kind: PointerKind::Touch });
        self.frame();
    }

    /// Tape du texte dans le champ qui a le focus.
    pub fn type_text(&mut self, s: &str) {
        self.send(Event::Text(s.to_string()));
        self.frame();
    }

    pub fn key(&mut self, k: Key) {
        self.send(Event::Key(k));
        self.frame();
    }

    /// Simule les marges de la zone sûre d'un téléphone (encoche, barres système).
    pub fn set_safe_area(&mut self, insets: naflow_core::safe_area::Insets) {
        self.app.set_safe_area(insets);
        self.frame();
    }

    /// Simule la taille du texte choisie dans les réglages d'accessibilité du téléphone.
    pub fn set_text_scale(&mut self, scale: f32) {
        self.app.set_text_scale(scale);
        self.frame();
    }

    /// L'arbre d'accessibilité de l'écran : ce que TalkBack et VoiceOver liraient.
    pub fn accessibility_tree(&self) -> naflow_core::a11y::A11yTree {
        with_tree(|t| t.accessibility_tree())
    }

    /// Double appui d'un lecteur d'écran sur l'élément de ce rôle et de ce libellé (l'action
    /// `Click` d'AccessKit). `false` si l'élément ne réagit pas ; panique s'il n'existe pas.
    pub fn accessibility_click(&mut self, role: naflow_core::a11y::Role, label: &str) -> bool {
        let id = self
            .accessibility_tree()
            .find(role, label)
            .map(|n| n.id)
            .unwrap_or_else(|| panic!("aucun élément accessible {role:?} « {label} »"));
        let done = self.app.accessibility_action(id, naflow_core::a11y::accesskit::Action::Click);
        self.frame();
        done
    }

    /// Appui sur le bouton retour d'Android ; `true` s'il a été traité, `false` si l'app
    /// se serait fermée.
    pub fn back(&mut self) -> bool {
        self.send(Event::Back);
        self.frame();
        !self.app.take_exit_request()
    }

    /// `true` si un texte exactement égal à `text` est affiché.
    pub fn has_text(&self, text: &str) -> bool {
        with_tree(|t| t.find_text(text).map(|id| t.paint_order.contains(&id)).unwrap_or(false))
    }

    /// Rend la frame courante sur le GPU et renvoie (largeur, hauteur, RGBA8).
    pub fn render(&mut self) -> Result<(u32, u32, Vec<u8>), String> {
        self.gpu()?;
        let gpu = self.gpu.as_mut().unwrap();
        let scene = self.app.scene();
        let (w, h) = (scene.width, scene.height);
        let pixels = with_tree(|t| gpu.render(scene, &mut t.text.font_system, &t.images));
        Ok((w, h, pixels))
    }

    /// Enregistre une capture PNG de la frame courante.
    pub fn screenshot(&mut self, path: impl AsRef<std::path::Path>) -> Result<(), String> {
        let (w, h, px) = self.render()?;
        image::save_buffer(path, &px, w, h, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())
    }
}
