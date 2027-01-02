//! Le pilote d'application indépendant de la plateforme : reçoit les événements,
//! fait avancer animations et défilements, calcule le layout et produit la scène.
//!
//! Le shell (winit) et le mode headless (tests, captures) l'utilisent de la même façon.

use crate::anim;
use crate::event::{Event, Key, PointerKind};
use crate::geom::{Point, Rect, Size};
use crate::scene::Scene;
use crate::tree::{with_tree, Axis, Callback, Kind, NodeId, Tree};
use crate::view::View;
use crate::widgets::ScrollMetrics;
use naflow_reactive::{batch, create_root, Owner, Signal};
use std::collections::VecDeque;
use std::rc::Rc;

/// Distance (px logiques) avant qu'un appui devienne un glissement.
const TOUCH_SLOP: f32 = 8.0;
/// Décélération de l'inertie (1/s). ~2 = glisse longue façon iOS.
const FLING_FRICTION: f32 = 2.2;
const SPRING_BACK_STIFFNESS: f32 = 220.0;

struct Press {
    kind: PointerKind,
    start: Point,
    last: Point,
    pressable: Option<NodeId>,
    scroll: Option<NodeId>,
    dragging: bool,
    samples: VecDeque<(f64, Point)>,
}

/// Rappel de survol (`on_hover_change`).
type HoverCallback = Rc<dyn Fn(bool)>;

pub struct App {
    owner: Owner,
    scene: Scene,
    press: Option<Press>,
    hovered: Vec<NodeId>,
    animating: bool,
    /// Retour non traité : la plateforme doit fermer l'app.
    exit_requested: bool,
    last_frame: Option<f64>,
    now: f64,
    /// Nombre de frames produites.
    pub frames: u64,
}

impl App {
    /// Construit l'application à partir de la vue racine.
    pub fn new<V: View>(root: impl FnOnce() -> V) -> Self {
        let ((), owner) = create_root(|| {
            let user = root().build();
            with_tree(|t| {
                let style = taffy::Style {
                    display: taffy::Display::Flex,
                    flex_direction: taffy::FlexDirection::Column,
                    size: taffy::Size { width: taffy::Dimension::percent(1.0), height: taffy::Dimension::percent(1.0) },
                    ..Default::default()
                };
                let r = t.create(Kind::Container, style, Default::default());
                t.update_style(user, |s| {
                    s.flex_grow = 1.0;
                    s.flex_shrink = 1.0;
                    s.flex_basis = taffy::Dimension::length(0.0);
                });
                t.set_children(r, vec![user]);
                t.root = Some(r);
            });
        });
        Self {
            owner,
            scene: Scene::default(),
            press: None,
            hovered: Vec::new(),
            animating: true,
            exit_requested: false,
            last_frame: None,
            now: 0.0,
            frames: 0,
        }
    }

    /// Taille de la fenêtre en pixels **physiques** et densité de l'écran.
    pub fn resize(&mut self, width_px: u32, height_px: u32, scale: f32) {
        with_tree(|t| {
            t.scale = scale.max(0.5);
            t.viewport = Size::new(width_px as f32 / t.scale, height_px as f32 / t.scale);
            t.needs_paint = true;
        });
    }

    pub fn viewport(&self) -> Size {
        with_tree(|t| t.viewport)
    }

    /// `true` s'il faut produire une nouvelle frame (sinon l'app dort : 0 % CPU).
    pub fn needs_frame(&self) -> bool {
        self.animating
            || anim::is_animating()
            || crate::ui::has_pending()
            || with_tree(|t| t.needs_paint || !t.dirty_text.is_empty())
    }

    /// Rectangle (px logiques) du champ de saisie actif, pour placer le clavier virtuel / l'IME.
    pub fn focused_input(&self) -> Option<Rect> {
        with_tree(|t| {
            let id = t.focused?;
            let n = t.nodes.get(id)?;
            let s = t.scale;
            Some(Rect::new(n.painted.x / s, n.painted.y / s, n.painted.w / s, n.painted.h / s))
        })
    }

    /// Produit la frame à l'instant `now` (secondes, horloge monotone).
    pub fn frame(&mut self, now: f64) -> &Scene {
        // Les réponses arrivées d'autres threads (modules natifs…), avant le layout : leurs
        // changements de signaux sont dans cette frame.
        crate::ui::run_pending();
        self.now = now;
        let dt = self.last_frame.map(|l| (now - l) as f32).unwrap_or(1.0 / 60.0).clamp(0.0, 1.0 / 20.0);
        self.last_frame = Some(now);

        let anim_active = anim::tick(now);
        let (scroll_active, metrics) = with_tree(|t| step_scrolls(t, dt));
        publish_metrics(metrics);

        with_tree(|t| t.compute_layout());
        // Le layout peut changer la taille des zones défilantes (listes virtualisées) :
        // on republie les métriques et on refait le layout si besoin (au plus une fois).
        let metrics = with_tree(collect_metrics);
        if publish_metrics(metrics) {
            with_tree(|t| t.compute_layout());
        }
        with_tree(|t| t.paint(&mut self.scene));
        self.animating = anim_active || scroll_active;
        self.frames += 1;
        &self.scene
    }

    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Accès direct à l'arbre (tests, intégration plateforme).
    pub fn with_tree<R>(&self, f: impl FnOnce(&mut Tree) -> R) -> R {
        with_tree(f)
    }

    // ------------------------------------------------------------------ événements

    pub fn handle(&mut self, event: Event) {
        match event {
            Event::PointerDown { pos, kind } => self.pointer_down(pos, kind),
            Event::PointerMove { pos, kind } => self.pointer_move(pos, kind),
            Event::PointerUp { pos, kind } => self.pointer_up(pos, kind),
            Event::PointerCancel => self.cancel_press(),
            Event::PointerLeave => {
                self.set_hover(Vec::new());
            }
            Event::Wheel { pos, delta } => self.wheel(pos, delta),
            Event::Key(k) => self.key(k),
            Event::Text(s) => self.insert_text(&s),
            Event::Back => {
                if !self.back() {
                    self.exit_requested = true;
                }
            }
        }
    }

    /// Traite le bouton retour ; `true` s'il a été traité (sinon l'app devrait se fermer).
    ///
    /// D'abord le champ de saisie actif perd le focus, puis les gestionnaires
    /// [`on_back`](crate::back::on_back) sont essayés du plus récent au plus ancien.
    pub fn back(&mut self) -> bool {
        if with_tree(|t| t.focused.is_some()) {
            self.blur();
            return true;
        }
        let handled = crate::back::dispatch();
        if handled {
            with_tree(|t| t.needs_paint = true);
        }
        handled
    }

    /// Marges de la zone sûre (encoche, barres système), en pixels logiques. Appelé par la
    /// plateforme à chaque changement ; voir [`crate::safe_area`].
    pub fn set_safe_area(&mut self, insets: crate::safe_area::Insets) {
        crate::safe_area::set(insets);
        with_tree(|t| t.needs_paint = true);
    }

    /// Facteur de taille du texte choisi dans les réglages d'accessibilité du système
    /// (1,0 = normal, 1,3 = « grand »…). Appelé par la plateforme au démarrage et à chaque
    /// changement ; tous les textes suivent.
    pub fn set_text_scale(&mut self, scale: f32) {
        with_tree(|t| t.set_text_scale(scale));
    }

    /// Exécute une action demandée par un lecteur d'écran (double appui de TalkBack ou de
    /// VoiceOver : `Click` ; passage sur un champ : `Focus`). `true` si elle a été traitée.
    /// Comme un appui au doigt, elle est ignorée si l'élément (ou un parent) est désactivé.
    pub fn accessibility_action(&mut self, target: NodeId, action: crate::a11y::accesskit::Action) -> bool {
        use crate::a11y::accesskit::Action;
        let click = with_tree(|t| {
            if !t.nodes.contains_key(target) || t.ancestors(target).iter().any(|a| t.nodes[*a].visual.disabled) {
                return None;
            }
            let n = &t.nodes[target];
            match (action, &n.kind) {
                (Action::Click | Action::Focus, Kind::Input(_)) => {
                    t.focused = Some(target);
                    t.needs_paint = true;
                    Some(None)
                }
                (Action::Click, _) => n.handlers.on_click.clone().map(Some),
                _ => None,
            }
        });
        match click {
            Some(Some(c)) => {
                batch(|| c());
                with_tree(|t| t.needs_paint = true);
                true
            }
            Some(None) => true,
            None => false,
        }
    }

    /// `true` (une seule fois) si un retour n'a été traité par personne : la plateforme
    /// ferme alors l'app.
    pub fn take_exit_request(&mut self) -> bool {
        std::mem::take(&mut self.exit_requested)
    }

    fn pointer_down(&mut self, pos: Point, kind: PointerKind) {
        let mut press_cb = None;
        let mut caught_fling = false;
        let (pressable, scroll) = with_tree(|t| {
            let hit = t.hit_test(pos);
            let chain = hit.map(|h| t.ancestors(h)).unwrap_or_default();
            let pressable = chain
                .iter()
                .copied()
                .find(|a| t.nodes[*a].handlers.is_pressable() || t.nodes[*a].visual.pressed_bg.is_some());
            // Un élément désactivé (lui ou un parent) ignore l'appui, sans le passer au-dessous.
            let pressable = pressable.filter(|_| !chain.iter().any(|a| t.nodes[*a].visual.disabled));
            let scroll =
                chain.iter().copied().find(|a| t.nodes[*a].scroll.as_ref().map(|s| s.max > 0.0).unwrap_or(false));
            if let Some(s) = scroll {
                let sc = t.nodes[s].scroll.as_mut().unwrap();
                if sc.animating && sc.velocity.abs() > 40.0 && sc.offset >= 0.0 && sc.offset <= sc.max {
                    caught_fling = true; // toucher pendant l'inertie l'arrête, sans « clic »
                }
                if sc.offset >= 0.0 && sc.offset <= sc.max {
                    sc.velocity = 0.0;
                    sc.animating = false;
                }
            }
            // Focus des champs de saisie
            let input = chain.iter().copied().find(|a| matches!(t.nodes[*a].kind, Kind::Input(_)));
            if t.focused != input {
                t.focused = input;
                t.needs_paint = true;
            }
            if let Some(i) = input {
                let n = &mut t.nodes[i];
                let local_x = (pos.x * t.scale - n.painted.x) / n.painted_scale;
                if let Kind::Input(inp) = &mut n.kind {
                    let pad = 14.0;
                    inp.cursor =
                        if inp.showing_placeholder { 0 } else { inp.layout.hit_index(local_x - pad + inp.scroll_x) };
                }
            }
            let pressable = if caught_fling { None } else { pressable };
            if let Some(p) = pressable {
                t.nodes[p].pressed = true;
                press_cb = t.nodes[p].handlers.on_press_change.clone();
                t.needs_paint = true;
            }
            (pressable, scroll)
        });
        if let Some(cb) = press_cb {
            batch(|| cb(true));
        }
        let mut samples = VecDeque::new();
        samples.push_back((self.now, pos));
        self.press = Some(Press { kind, start: pos, last: pos, pressable, scroll, dragging: false, samples });
        self.animating = true;
    }

    fn pointer_move(&mut self, pos: Point, kind: PointerKind) {
        if kind == PointerKind::Mouse {
            self.update_hover(pos);
        }
        let now = self.now;
        let Some(press) = self.press.as_mut() else { return };
        let delta = Point::new(pos.x - press.last.x, pos.y - press.last.y);
        press.last = pos;
        press.samples.push_back((now, pos));
        while press.samples.len() > 2 && now - press.samples.front().unwrap().0 > 0.1 {
            press.samples.pop_front();
        }

        let mut release_cb: Option<Rc<dyn Fn(bool)>> = None;
        if !press.dragging {
            let total = pos - press.start;
            if let Some(s) = press.scroll {
                let axis = with_tree(|t| t.nodes.get(s).and_then(|n| n.scroll.as_ref()).map(|sc| sc.axis));
                let along = match axis {
                    Some(Axis::Vertical) => total.y.abs(),
                    Some(Axis::Horizontal) => total.x.abs(),
                    None => 0.0,
                };
                let slop = if press.kind == PointerKind::Mouse { 4.0 } else { TOUCH_SLOP };
                if along > slop {
                    press.dragging = true;
                    // Le glissement annule l'appui en cours.
                    if let Some(p) = press.pressable.take() {
                        release_cb = with_tree(|t| {
                            t.needs_paint = true;
                            t.nodes.get_mut(p).and_then(|n| {
                                n.pressed = false;
                                n.handlers.on_press_change.clone()
                            })
                        });
                    }
                    with_tree(|t| {
                        if let Some(sc) = t.nodes.get_mut(s).and_then(|n| n.scroll.as_mut()) {
                            sc.dragging = true;
                            sc.animating = false;
                            sc.indicator = 1.0;
                        }
                    });
                }
            } else if let Some(p) = press.pressable {
                // Sortir largement de l'élément annule l'appui.
                if total.x.abs().max(total.y.abs()) > 40.0 {
                    let inside = with_tree(|t| t.hit_test(pos).map(|h| t.ancestors(h).contains(&p)).unwrap_or(false));
                    if !inside {
                        press.pressable = None;
                        release_cb = with_tree(|t| {
                            t.needs_paint = true;
                            t.nodes.get_mut(p).and_then(|n| {
                                n.pressed = false;
                                n.handlers.on_press_change.clone()
                            })
                        });
                    }
                }
            }
        }
        if press.dragging {
            if let Some(s) = press.scroll {
                let metrics = with_tree(|t| {
                    let sc = t.nodes.get_mut(s)?.scroll.as_mut()?;
                    let d = match sc.axis {
                        Axis::Vertical => delta.y,
                        Axis::Horizontal => delta.x,
                    };
                    // Résistance élastique au-delà des bords (rebond façon iOS).
                    let out = if sc.offset < 0.0 { -sc.offset } else { (sc.offset - sc.max).max(0.0) };
                    let resist =
                        if out > 0.0 { (1.0 - out / (sc.viewport * 0.6 + 1.0)).clamp(0.15, 1.0) * 0.55 } else { 1.0 };
                    sc.offset -= d * resist;
                    t.needs_paint = true;
                    sc.signal
                        .map(|sig| (sig, ScrollMetrics { offset: sc.offset.clamp(0.0, sc.max), viewport: sc.viewport }))
                });
                publish_metrics(metrics.into_iter().collect());
            }
        }
        if let Some(cb) = release_cb {
            batch(|| cb(false));
        }
    }

    fn pointer_up(&mut self, pos: Point, kind: PointerKind) {
        let Some(press) = self.press.take() else { return };
        let _ = kind;
        if press.dragging {
            if let Some(s) = press.scroll {
                let (t0, p0) = *press.samples.front().unwrap();
                let (t1, p1) = (self.now, pos);
                let dt = (t1 - t0).max(1.0 / 120.0) as f32;
                with_tree(|t| {
                    if let Some(sc) = t.nodes.get_mut(s).and_then(|n| n.scroll.as_mut()) {
                        let v = match sc.axis {
                            Axis::Vertical => (p1.y - p0.y) / dt,
                            Axis::Horizontal => (p1.x - p0.x) / dt,
                        };
                        sc.velocity = (-v).clamp(-8000.0, 8000.0);
                        sc.dragging = false;
                        sc.animating = true;
                    }
                });
            }
            self.animating = true;
            return;
        }
        let Some(p) = press.pressable else { return };
        let (click, release) = with_tree(|t| {
            let inside = t.hit_test(pos).map(|h| t.ancestors(h).contains(&p)).unwrap_or(false);
            // Désactivé pendant l'appui (lui ou un parent) : pas de clic.
            let disabled = t.ancestors(p).iter().any(|a| t.nodes[*a].visual.disabled);
            let Some(n) = t.nodes.get_mut(p) else { return (None, None) };
            n.pressed = false;
            t.needs_paint = true;
            let click = if inside && !disabled { n.handlers.on_click.clone() } else { None };
            (click, n.handlers.on_press_change.clone())
        });
        batch(|| {
            if let Some(r) = release {
                r(false);
            }
            if let Some(c) = click {
                c();
            }
        });
    }

    fn cancel_press(&mut self) {
        if let Some(press) = self.press.take() {
            if let Some(p) = press.pressable {
                let cb = with_tree(|t| {
                    t.needs_paint = true;
                    t.nodes.get_mut(p).and_then(|n| {
                        n.pressed = false;
                        n.handlers.on_press_change.clone()
                    })
                });
                if let Some(cb) = cb {
                    batch(|| cb(false));
                }
            }
            if let Some(s) = press.scroll {
                with_tree(|t| {
                    if let Some(sc) = t.nodes.get_mut(s).and_then(|n| n.scroll.as_mut()) {
                        sc.dragging = false;
                        sc.animating = true;
                    }
                });
            }
        }
    }

    fn update_hover(&mut self, pos: Point) {
        let chain = with_tree(|t| {
            t.hit_test(pos)
                .map(|h| t.ancestors(h))
                .unwrap_or_default()
                .into_iter()
                .filter(|a| {
                    let n = &t.nodes[*a];
                    n.visual.hover_bg.is_some() || n.handlers.on_hover_change.is_some()
                })
                .collect::<Vec<_>>()
        });
        self.set_hover(chain);
    }

    fn set_hover(&mut self, chain: Vec<NodeId>) {
        if chain == self.hovered {
            return;
        }
        let mut cbs: Vec<(HoverCallback, bool)> = Vec::new();
        with_tree(|t| {
            for old in &self.hovered {
                if !chain.contains(old) {
                    if let Some(n) = t.nodes.get_mut(*old) {
                        n.hovered = false;
                        if let Some(cb) = n.handlers.on_hover_change.clone() {
                            cbs.push((cb, false));
                        }
                    }
                }
            }
            for new in &chain {
                if !self.hovered.contains(new) {
                    if let Some(n) = t.nodes.get_mut(*new) {
                        n.hovered = true;
                        if let Some(cb) = n.handlers.on_hover_change.clone() {
                            cbs.push((cb, true));
                        }
                    }
                }
            }
            t.needs_paint = true;
        });
        self.hovered = chain;
        if !cbs.is_empty() {
            batch(|| {
                for (cb, v) in cbs {
                    cb(v);
                }
            });
        }
    }

    fn wheel(&mut self, pos: Point, delta: Point) {
        let metrics = with_tree(|t| {
            let hit = t.hit_test(pos)?;
            let chain = t.ancestors(hit);
            for a in chain {
                let Some(sc) = t.nodes.get_mut(a).and_then(|n| n.scroll.as_mut()) else { continue };
                let d = match sc.axis {
                    Axis::Vertical => delta.y,
                    Axis::Horizontal => {
                        if delta.x != 0.0 {
                            delta.x
                        } else {
                            delta.y
                        }
                    }
                };
                if sc.max <= 0.0 || d == 0.0 {
                    continue;
                }
                sc.offset = (sc.offset + d).clamp(0.0, sc.max);
                sc.velocity = 0.0;
                sc.indicator = 1.0;
                sc.animating = true;
                t.needs_paint = true;
                return sc.signal.map(|s| (s, ScrollMetrics { offset: sc.offset, viewport: sc.viewport }));
            }
            None
        });
        publish_metrics(metrics.into_iter().collect());
        self.animating = true;
    }

    // ------------------------------------------------------------------ édition de texte

    fn focused_input_state(&self) -> Option<(NodeId, Signal<String>, usize)> {
        with_tree(|t| {
            let id = t.focused?;
            match &t.nodes.get(id)?.kind {
                Kind::Input(inp) => Some((id, inp.value, inp.cursor)),
                _ => None,
            }
        })
    }

    fn set_cursor(&self, id: NodeId, cursor: usize) {
        with_tree(|t| {
            if let Some(Kind::Input(inp)) = t.nodes.get_mut(id).map(|n| &mut n.kind) {
                inp.cursor = cursor;
                // Fait défiler horizontalement pour garder le curseur visible.
                let caret = inp.layout.caret_x(cursor);
                let width = t.layout_rect(id).map(|r| r.w - 28.0).unwrap_or(100.0).max(10.0);
                if let Some(Kind::Input(inp)) = t.nodes.get_mut(id).map(|n| &mut n.kind) {
                    if caret - inp.scroll_x > width {
                        inp.scroll_x = caret - width;
                    } else if caret < inp.scroll_x {
                        inp.scroll_x = caret;
                    }
                }
            }
            t.needs_paint = true;
        });
    }

    fn insert_text(&mut self, s: &str) {
        let Some((id, value, cursor)) = self.focused_input_state() else { return };
        let s: String = s.chars().filter(|c| !c.is_control()).collect();
        if s.is_empty() {
            return;
        }
        let mut v = value.get_untracked();
        let cursor = cursor.min(v.len());
        v.insert_str(cursor, &s);
        value.set(v);
        self.after_edit(id, cursor + s.len());
    }

    fn after_edit(&self, id: NodeId, cursor: usize) {
        // Le texte a changé : on refait le shaping avant de placer le curseur.
        with_tree(|t| {
            t.resolve_text();
            if let Some(Kind::Input(inp)) = t.nodes.get_mut(id).map(|n| &mut n.kind) {
                inp.cursor = cursor;
            }
        });
        self.set_cursor(id, cursor);
    }

    fn key(&mut self, key: Key) {
        let Some((id, value, cursor)) = self.focused_input_state() else { return };
        let v = value.get_untracked();
        let cursor = cursor.min(v.len());
        let prev = v[..cursor].char_indices().next_back().map(|(i, _)| i);
        let next = v[cursor..].chars().next().map(|c| cursor + c.len_utf8());
        match key {
            Key::Backspace => {
                if let Some(p) = prev {
                    let mut v = v;
                    v.replace_range(p..cursor, "");
                    value.set(v);
                    self.after_edit(id, p);
                }
            }
            Key::Delete => {
                if let Some(n) = next {
                    let mut v = v;
                    v.replace_range(cursor..n, "");
                    value.set(v);
                    self.after_edit(id, cursor);
                }
            }
            Key::Left => self.set_cursor(id, prev.unwrap_or(0)),
            Key::Right => self.set_cursor(id, next.unwrap_or(v.len())),
            Key::Home | Key::Up => self.set_cursor(id, 0),
            Key::End | Key::Down => self.set_cursor(id, v.len()),
            Key::Enter => {
                let cb: Option<Callback> = with_tree(|t| match &t.nodes.get(id)?.kind {
                    Kind::Input(inp) => inp.on_submit.clone(),
                    _ => None,
                });
                if let Some(cb) = cb {
                    batch(|| cb());
                }
                let len = value.with_untracked(|v| v.len());
                self.after_edit(id, len);
            }
            Key::Escape | Key::Tab => with_tree(|t| {
                t.focused = None;
                t.needs_paint = true;
            }),
        }
    }

    /// Retire le focus du champ de saisie actif.
    pub fn blur(&mut self) {
        with_tree(|t| {
            t.focused = None;
            t.needs_paint = true;
        });
    }

    /// Détruit l'interface et libère toutes les ressources réactives.
    pub fn dispose(self) {
        self.owner.dispose();
    }
}

/// Fait avancer l'inertie et les rebonds. Renvoie (encore actif ?, métriques à publier).
fn step_scrolls(t: &mut Tree, dt: f32) -> (bool, Vec<(Signal<ScrollMetrics>, ScrollMetrics)>) {
    let mut active = false;
    let mut out = Vec::new();
    for (_, n) in t.nodes.iter_mut() {
        let Some(sc) = n.scroll.as_mut() else { continue };
        if sc.dragging {
            sc.indicator = 1.0;
            active = true;
            continue;
        }
        if sc.animating {
            let sub = 1.0 / 240.0;
            let mut remaining = dt;
            while remaining > 0.0 && sc.animating {
                let h = remaining.min(sub);
                remaining -= h;
                if sc.offset < 0.0 || sc.offset > sc.max {
                    // Rebond : ressort critique vers le bord.
                    let target = sc.offset.clamp(0.0, sc.max);
                    let k = SPRING_BACK_STIFFNESS;
                    let c = 2.0 * k.sqrt();
                    let a = -k * (sc.offset - target) - c * sc.velocity;
                    sc.velocity += a * h;
                    sc.offset += sc.velocity * h;
                    if (sc.offset - target).abs() < 0.3 && sc.velocity.abs() < 20.0 {
                        sc.offset = target;
                        sc.velocity = 0.0;
                        sc.animating = false;
                    }
                } else {
                    sc.offset += sc.velocity * h;
                    sc.velocity *= (-FLING_FRICTION * h).exp();
                    if sc.velocity.abs() < 12.0 {
                        sc.velocity = 0.0;
                        sc.animating = false;
                    }
                }
            }
            sc.indicator = 1.0;
            t.needs_paint = true;
            active = true;
            if let Some(s) = sc.signal {
                out.push((s, ScrollMetrics { offset: sc.offset.clamp(0.0, sc.max), viewport: sc.viewport }));
            }
        } else if sc.indicator > 0.0 {
            sc.indicator = (sc.indicator - dt * 2.5).max(0.0);
            t.needs_paint = true;
            active = true;
        }
    }
    (active, out)
}

fn collect_metrics(t: &mut Tree) -> Vec<(Signal<ScrollMetrics>, ScrollMetrics)> {
    t.nodes
        .iter()
        .filter_map(|(_, n)| {
            let sc = n.scroll.as_ref()?;
            Some((sc.signal?, ScrollMetrics { offset: sc.offset.clamp(0.0, sc.max), viewport: sc.viewport }))
        })
        .collect()
}

/// Publie les métriques de défilement ; renvoie `true` si quelque chose a changé.
fn publish_metrics(m: Vec<(Signal<ScrollMetrics>, ScrollMetrics)>) -> bool {
    let mut changed = false;
    batch(|| {
        for (s, v) in m {
            if s.is_alive() && s.with_untracked(|old| *old != v) {
                s.set(v);
                changed = true;
            }
        }
    });
    changed
}
