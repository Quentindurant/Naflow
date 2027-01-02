//! L'arbre de nœuds retenu : layout (taffy/flexbox), texte, état d'interaction et peinture.
//!
//! L'arbre vit dans un `thread_local` (thread UI) et n'est emprunté que brièvement via
//! [`with_tree`]. Les callbacks utilisateur et les effets ne sont **jamais** appelés
//! pendant un emprunt : pas de ré-entrance possible.

use crate::geom::{Color, Point, Radii, Rect, Size};
use crate::scene::{Clip, ImageData, ImageId, Primitive, Scene};
use crate::text::{ResolvedText, TextLayout, TextStyle, TextSystem};
use naflow_reactive::Signal;
use slotmap::{new_key_type, SlotMap};
use std::cell::RefCell;
use std::rc::Rc;
use taffy::{AvailableSpace, TaffyTree};

new_key_type! {
    /// Identifiant d'un nœud de l'interface.
    pub struct NodeId;
}

pub type Callback = Rc<dyn Fn()>;

#[derive(Default, Clone)]
pub struct Handlers {
    pub on_click: Option<Callback>,
    pub on_press_change: Option<Rc<dyn Fn(bool)>>,
    pub on_hover_change: Option<Rc<dyn Fn(bool)>>,
}

impl Handlers {
    pub fn is_pressable(&self) -> bool {
        self.on_click.is_some() || self.on_press_change.is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub color: Color,
    pub blur: f32,
    pub offset: Point,
    pub spread: f32,
}

impl Shadow {
    /// Ombre douce « élévation » façon Material/iOS.
    pub fn elevation(level: f32) -> Shadow {
        Shadow {
            color: Color::rgba(0, 0, 0, 40),
            blur: level * 2.0,
            offset: Point::new(0.0, level * 0.75),
            spread: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Visual {
    pub bg: Color,
    pub hover_bg: Option<Color>,
    pub pressed_bg: Option<Color>,
    pub border_width: f32,
    pub border_color: Color,
    pub radii: Radii,
    pub shadow: Option<Shadow>,
    pub opacity: f32,
    pub clip: bool,
    pub translate: Point,
    pub scale: f32,
    pub pressed_scale: Option<f32>,
    pub pressed_opacity: Option<f32>,
    /// Désactivé : les appuis sont ignorés (l'élément et ses descendants), et il est peint
    /// à [`DISABLED_OPACITY`].
    pub disabled: bool,
}

/// Opacité d'un élément désactivé.
pub const DISABLED_OPACITY: f32 = 0.4;

impl Default for Visual {
    fn default() -> Self {
        Self {
            bg: Color::TRANSPARENT,
            hover_bg: None,
            pressed_bg: None,
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
            radii: Radii::ZERO,
            shadow: None,
            opacity: 1.0,
            clip: false,
            translate: Point::ZERO,
            scale: 1.0,
            pressed_scale: None,
            pressed_opacity: None,
            disabled: false,
        }
    }
}

pub struct InputState {
    pub layout: TextLayout,
    pub value: Signal<String>,
    pub placeholder: String,
    /// Position du curseur, en octets dans la valeur.
    pub cursor: usize,
    pub on_submit: Option<Callback>,
    pub scroll_x: f32,
    pub showing_placeholder: bool,
}

pub enum Kind {
    Container,
    Text(TextLayout),
    Input(Box<InputState>),
    Image(ImageId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Vertical,
    Horizontal,
}

#[derive(Debug)]
pub struct ScrollState {
    pub axis: Axis,
    pub offset: f32,
    pub velocity: f32,
    pub max: f32,
    pub dragging: bool,
    pub animating: bool,
    /// Signal mis à jour avec la position (pour les listes virtualisées).
    pub signal: Option<Signal<crate::widgets::ScrollMetrics>>,
    pub viewport: f32,
    /// Opacité de l'indicateur de défilement (s'estompe après le geste).
    pub indicator: f32,
}

impl ScrollState {
    pub fn new(axis: Axis) -> Self {
        Self {
            axis,
            offset: 0.0,
            velocity: 0.0,
            max: 0.0,
            dragging: false,
            animating: false,
            signal: None,
            viewport: 0.0,
            indicator: 0.0,
        }
    }
}

pub struct Node {
    pub taffy: taffy::NodeId,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub kind: Kind,
    pub visual: Visual,
    pub text_style: TextStyle,
    pub handlers: Handlers,
    pub scroll: Option<ScrollState>,
    pub hovered: bool,
    pub pressed: bool,
    /// Rectangle peint lors de la dernière frame, en pixels physiques.
    pub painted: Rect,
    pub painted_clip: Rect,
    /// Échelle totale (densité × transformations) lors de la dernière peinture.
    pub painted_scale: f32,
    pub label: Option<String>,
    /// Description pour les lecteurs d'écran (voir [`crate::a11y`]).
    pub a11y: crate::a11y::Semantics,
}

#[derive(Clone, Copy)]
struct Xf {
    s: f32,
    tx: f32,
    ty: f32,
}

impl Xf {
    fn rect(&self, r: Rect) -> Rect {
        Rect::new(r.x * self.s + self.tx, r.y * self.s + self.ty, r.w * self.s, r.h * self.s)
    }
}

/// Plus petit facteur de taille du texte accepté.
pub const TEXT_SCALE_MIN: f32 = 0.5;
/// Plus grand facteur accepté (les plus grandes tailles d'accessibilité d'iOS vont jusqu'à
/// environ 3,1 fois la taille normale).
pub const TEXT_SCALE_MAX: f32 = 3.5;

pub struct Tree {
    pub nodes: SlotMap<NodeId, Node>,
    pub taffy: TaffyTree<NodeId>,
    pub root: Option<NodeId>,
    pub text: TextSystem,
    pub images: Vec<ImageData>,
    pub dirty_text: Vec<NodeId>,
    /// Un changement visuel attend d'être peint.
    pub needs_paint: bool,
    pub focused: Option<NodeId>,
    pub paint_order: Vec<NodeId>,
    /// Taille de la fenêtre en pixels logiques.
    pub viewport: Size,
    /// Densité de l'écran (pixels physiques par pixel logique).
    pub scale: f32,
    /// Facteur de taille du texte choisi dans les réglages d'accessibilité du système
    /// (échelle de police d'Android, Dynamic Type d'iOS) ; 1,0 par défaut.
    pub text_scale: f32,
    pub background: Color,
    pub text_color: Color,
    pub accent: Color,
    /// Nombre de nœuds peints à la dernière frame (statistiques).
    pub last_painted: usize,
}

thread_local! {
    static TREE: RefCell<Option<Tree>> = const { RefCell::new(None) };
}

/// Emprunte l'arbre de l'interface (créé à la première utilisation).
///
/// Ne jamais écrire un signal ni appeler de callback utilisateur dans `f`.
pub fn with_tree<R>(f: impl FnOnce(&mut Tree) -> R) -> R {
    TREE.with(|t| {
        let mut b = t
            .try_borrow_mut()
            .expect("naflow: accès ré-entrant à l'arbre (un signal a été écrit pendant un with_tree ?)");
        let tree = b.get_or_insert_with(Tree::new);
        f(tree)
    })
}

/// Détruit l'arbre courant (utile entre deux tests).
pub fn reset_tree() {
    TREE.with(|t| *t.borrow_mut() = None);
    crate::back::reset();
    crate::safe_area::reset();
}

impl Default for Tree {
    fn default() -> Self {
        Self::new()
    }
}

impl Tree {
    pub fn new() -> Self {
        let mut taffy = TaffyTree::new();
        taffy.enable_rounding();
        Self {
            nodes: SlotMap::with_key(),
            taffy,
            root: None,
            text: TextSystem::new(),
            images: Vec::new(),
            dirty_text: Vec::new(),
            needs_paint: true,
            focused: None,
            paint_order: Vec::new(),
            viewport: Size::new(400.0, 800.0),
            scale: 1.0,
            text_scale: 1.0,
            background: Color::hex(0xF7F7FA),
            text_color: Color::hex(0x1C1B1F),
            accent: Color::hex(0x6750A4),
            last_painted: 0,
        }
    }

    // ---------------------------------------------------------------- construction

    pub fn create(&mut self, kind: Kind, style: taffy::Style, visual: Visual) -> NodeId {
        let is_leaf = !matches!(kind, Kind::Container);
        let tid = self.taffy.new_leaf(style).expect("taffy");
        let id = self.nodes.insert(Node {
            taffy: tid,
            parent: None,
            children: Vec::new(),
            kind,
            visual,
            text_style: TextStyle::default(),
            handlers: Handlers::default(),
            scroll: None,
            hovered: false,
            pressed: false,
            painted: Rect::default(),
            painted_clip: Rect::default(),
            painted_scale: 1.0,
            label: None,
            a11y: Default::default(),
        });
        if is_leaf {
            self.taffy.set_node_context(tid, Some(id)).expect("taffy");
            self.dirty_text.push(id);
        }
        self.needs_paint = true;
        id
    }

    pub fn set_children(&mut self, parent: NodeId, children: Vec<NodeId>) {
        let tids: Vec<_> = children.iter().filter_map(|c| self.nodes.get(*c).map(|n| n.taffy)).collect();
        for c in &children {
            if let Some(n) = self.nodes.get_mut(*c) {
                n.parent = Some(parent);
            }
            self.mark_text_subtree(*c);
        }
        if let Some(p) = self.nodes.get_mut(parent) {
            let tid = p.taffy;
            p.children = children;
            self.taffy.set_children(tid, &tids).expect("taffy");
        }
        self.needs_paint = true;
    }

    pub fn append_child(&mut self, parent: NodeId, child: NodeId) {
        let mut children = self.nodes[parent].children.clone();
        children.push(child);
        self.set_children(parent, children);
    }

    /// Remplace `old` par `new` à la même place chez son parent, puis détruit `old`.
    pub fn replace(&mut self, old: NodeId, new: NodeId) {
        if old == new {
            return;
        }
        if let Some(parent) = self.nodes.get(old).and_then(|n| n.parent) {
            let children: Vec<NodeId> =
                self.nodes[parent].children.iter().map(|c| if *c == old { new } else { *c }).collect();
            self.set_children(parent, children);
        } else if self.root == Some(old) {
            self.root = Some(new);
        }
        self.remove_subtree(old);
    }

    /// Détruit un nœud et tous ses descendants.
    pub fn remove_subtree(&mut self, id: NodeId) {
        let Some(node) = self.nodes.remove(id) else { return };
        if let Some(p) = node.parent {
            if let Some(pn) = self.nodes.get_mut(p) {
                if let Some(i) = pn.children.iter().position(|c| *c == id) {
                    pn.children.remove(i);
                    let _ = self.taffy.remove_child(pn.taffy, node.taffy);
                }
            }
        }
        for c in node.children {
            if let Some(n) = self.nodes.get_mut(c) {
                n.parent = None;
            }
            self.remove_subtree(c);
        }
        let _ = self.taffy.remove(node.taffy);
        if self.focused == Some(id) {
            self.focused = None;
        }
        self.needs_paint = true;
    }

    // ---------------------------------------------------------------- mutations

    pub fn update_style(&mut self, id: NodeId, f: impl FnOnce(&mut taffy::Style)) {
        let Some(n) = self.nodes.get(id) else { return };
        let tid = n.taffy;
        let mut style = self.taffy.style(tid).expect("taffy").clone();
        f(&mut style);
        self.taffy.set_style(tid, style).expect("taffy");
        self.needs_paint = true;
    }

    pub fn update_visual(&mut self, id: NodeId, f: impl FnOnce(&mut Visual)) {
        if let Some(n) = self.nodes.get_mut(id) {
            f(&mut n.visual);
            self.needs_paint = true;
        }
    }

    pub fn update_node(&mut self, id: NodeId, f: impl FnOnce(&mut Node)) {
        if let Some(n) = self.nodes.get_mut(id) {
            f(n);
            self.needs_paint = true;
        }
    }

    pub fn set_text(&mut self, id: NodeId, text: String) {
        if let Some(Node { kind: Kind::Text(l), .. }) = self.nodes.get_mut(id) {
            if l.text != text {
                l.text = text;
                self.dirty_text.push(id);
                self.needs_paint = true;
            }
        }
    }

    pub fn update_text_style(&mut self, id: NodeId, f: impl FnOnce(&mut TextStyle)) {
        if let Some(n) = self.nodes.get_mut(id) {
            let before = n.text_style;
            f(&mut n.text_style);
            if before != n.text_style {
                self.mark_text_subtree(id);
                self.needs_paint = true;
            }
        }
    }

    /// Change le facteur de taille du texte (borné à [`TEXT_SCALE_MIN`, `TEXT_SCALE_MAX`]) ;
    /// tous les textes sont remis en forme et la mise en page est recalculée.
    pub fn set_text_scale(&mut self, scale: f32) {
        let scale = if scale.is_finite() { scale.clamp(TEXT_SCALE_MIN, TEXT_SCALE_MAX) } else { 1.0 };
        if scale == self.text_scale {
            return;
        }
        self.text_scale = scale;
        if let Some(root) = self.root {
            self.mark_text_subtree(root);
        }
        self.needs_paint = true;
    }

    fn mark_text_subtree(&mut self, id: NodeId) {
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            if let Some(node) = self.nodes.get(n) {
                if !matches!(node.kind, Kind::Container) {
                    self.dirty_text.push(n);
                }
                stack.extend(node.children.iter().copied());
            }
        }
    }

    pub fn load_image(&mut self, data: ImageData) -> ImageId {
        self.images.push(data);
        ImageId(self.images.len() as u32 - 1)
    }

    pub fn inherited_text_style(&self, id: NodeId) -> TextStyle {
        let mut style = TextStyle::default();
        let mut cur = Some(id);
        while let Some(c) = cur {
            let n = &self.nodes[c];
            style = style.inherit(&n.text_style);
            cur = n.parent;
        }
        style
    }

    /// Applique le style hérité et refait le shaping des textes modifiés.
    pub fn resolve_text(&mut self) {
        if self.dirty_text.is_empty() {
            return;
        }
        let mut dirty = std::mem::take(&mut self.dirty_text);
        dirty.sort();
        dirty.dedup();
        for id in dirty {
            if !self.nodes.contains_key(id) {
                continue;
            }
            let resolved = ResolvedText::from_style(&self.inherited_text_style(id)).scaled(self.text_scale);
            let Tree { nodes, text, taffy, .. } = self;
            let node = &mut nodes[id];
            match &mut node.kind {
                Kind::Text(l) => {
                    let t = std::mem::take(&mut l.text);
                    l.update(&mut text.font_system, &t, resolved);
                    l.text = t;
                }
                Kind::Input(inp) => {
                    let value = inp.value.try_with(|v| v.clone()).unwrap_or_default();
                    inp.showing_placeholder = value.is_empty();
                    let shown = if value.is_empty() { inp.placeholder.clone() } else { value };
                    inp.layout.update(&mut text.font_system, &shown, resolved);
                    inp.cursor = inp.cursor.min(if inp.showing_placeholder { 0 } else { shown.len() });
                }
                _ => continue,
            }
            let _ = taffy.mark_dirty(node.taffy);
        }
    }

    // ---------------------------------------------------------------- layout

    pub fn compute_layout(&mut self) {
        self.resolve_text();
        let Some(root) = self.root else { return };
        let troot = self.nodes[root].taffy;
        let size = taffy::Size {
            width: AvailableSpace::Definite(self.viewport.w),
            height: AvailableSpace::Definite(self.viewport.h),
        };
        let Tree { taffy, nodes, text, .. } = self;
        taffy
            .compute_layout_with_measure(troot, size, |inputs, _tid, ctx, style| {
                let id = ctx.map(|c| *c);
                taffy::compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.0,
                    |known, avail| {
                        if let (Some(w), Some(h)) = (known.width, known.height) {
                            return taffy::Size { width: w, height: h };
                        }
                        let Some(node) = id.and_then(|id| nodes.get_mut(id)) else {
                            return taffy::Size::ZERO;
                        };
                        let max_w = known.width.or(match avail.width {
                            AvailableSpace::Definite(w) => Some(w),
                            AvailableSpace::MinContent => Some(0.0),
                            AvailableSpace::MaxContent => None,
                        });
                        let (w, h) = match &mut node.kind {
                            Kind::Text(l) => l.measure(&mut text.font_system, max_w),
                            Kind::Input(inp) => {
                                let (w, h) = inp.layout.measure(&mut text.font_system, None);
                                (w.max(80.0), h)
                            }
                            _ => (0.0, 0.0),
                        };
                        taffy::Size { width: known.width.unwrap_or(w), height: known.height.unwrap_or(h) }
                    },
                )
            })
            .expect("taffy layout");
        self.update_scroll_extents();
    }

    fn update_scroll_extents(&mut self) {
        let ids: Vec<NodeId> = self.nodes.iter().filter(|(_, n)| n.scroll.is_some()).map(|(k, _)| k).collect();
        for id in ids {
            let node = &self.nodes[id];
            let l = self.taffy.layout(node.taffy).expect("taffy");
            let axis = node.scroll.as_ref().unwrap().axis;
            let (viewport, pad_end) = match axis {
                Axis::Vertical => (l.size.height, l.padding.bottom),
                Axis::Horizontal => (l.size.width, l.padding.right),
            };
            if viewport <= 0.0 {
                // Masquée (`hidden`, écran du dessous d'un routeur) ou pas encore mise en
                // page : rien à recaler, la position est gardée pour quand elle réapparaît.
                continue;
            }
            let mut extent: f32 = 0.0;
            for c in &node.children {
                let cl = self.taffy.layout(self.nodes[*c].taffy).expect("taffy");
                extent = extent.max(match axis {
                    Axis::Vertical => cl.location.y + cl.size.height + cl.margin.bottom,
                    Axis::Horizontal => cl.location.x + cl.size.width + cl.margin.right,
                });
            }
            let sc = self.nodes[id].scroll.as_mut().unwrap();
            sc.viewport = viewport;
            sc.max = (extent + pad_end - viewport).max(0.0);
            if !sc.dragging && !sc.animating && sc.offset > sc.max {
                sc.offset = sc.max;
            }
        }
    }

    pub fn layout_rect(&self, id: NodeId) -> Option<Rect> {
        let n = self.nodes.get(id)?;
        let l = self.taffy.layout(n.taffy).ok()?;
        Some(Rect::new(l.location.x, l.location.y, l.size.width, l.size.height))
    }

    // ---------------------------------------------------------------- peinture

    pub fn paint(&mut self, scene: &mut Scene) {
        scene.clear();
        scene.clear = self.background;
        scene.width = (self.viewport.w * self.scale).round() as u32;
        scene.height = (self.viewport.h * self.scale).round() as u32;
        self.paint_order.clear();
        self.needs_paint = false;
        let Some(root) = self.root else { return };
        let style = TextStyle { color: Some(self.text_color), ..Default::default() };
        let xf = Xf { s: self.scale, tx: 0.0, ty: 0.0 };
        self.paint_node(root, Point::ZERO, xf, Clip::NONE, 1.0, style, scene);
        self.last_painted = self.paint_order.len();
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_node(
        &mut self,
        id: NodeId,
        parent_origin: Point,
        xf: Xf,
        clip: Clip,
        opacity: f32,
        inherited: TextStyle,
        scene: &mut Scene,
    ) {
        let Some(node) = self.nodes.get(id) else { return };
        if self.taffy.style(node.taffy).map(|s| s.display == taffy::Display::None).unwrap_or(true) {
            return;
        }
        let l = self.taffy.layout(node.taffy).expect("taffy");
        let local =
            Rect::new(parent_origin.x + l.location.x, parent_origin.y + l.location.y, l.size.width, l.size.height);
        let content_off = Point::new(l.padding.left + l.border.left, l.padding.top + l.border.top);
        let v = &node.visual;

        // Transformation propre au nœud : translation + échelle autour du centre.
        let k = v.scale * if node.pressed { v.pressed_scale.unwrap_or(1.0) } else { 1.0 };
        let xf = if k != 1.0 || v.translate != Point::ZERO {
            let c = local.center();
            Xf {
                s: xf.s * k,
                tx: xf.s * (c.x - c.x * k + v.translate.x) + xf.tx,
                ty: xf.s * (c.y - c.y * k + v.translate.y) + xf.ty,
            }
        } else {
            xf
        };
        let r = xf.rect(local);
        let opacity = opacity * v.opacity * if node.pressed { v.pressed_opacity.unwrap_or(1.0) } else { 1.0 };
        let opacity = if v.disabled { opacity * DISABLED_OPACITY } else { opacity };
        if opacity <= 0.002 {
            return;
        }
        let shadow_extent =
            v.shadow.map(|s| (s.blur * 3.0 + s.spread + s.offset.x.abs().max(s.offset.y.abs())) * xf.s).unwrap_or(0.0);
        if !r.inflate(shadow_extent).intersects(&clip.rect) {
            return; // Hors écran : ni peint ni testable.
        }

        let style = node.text_style.inherit(&inherited);
        let radii = v.radii.scale(xf.s);
        let fade = |c: Color| c.with_alpha(c.a * opacity);

        // Ombre
        if let Some(sh) = v.shadow {
            let sr = Rect::new(
                r.x + sh.offset.x * xf.s - sh.spread * xf.s,
                r.y + sh.offset.y * xf.s - sh.spread * xf.s,
                r.w + 2.0 * sh.spread * xf.s,
                r.h + 2.0 * sh.spread * xf.s,
            );
            scene.push(Primitive::Shadow { rect: sr, radii, color: fade(sh.color), blur: sh.blur * xf.s, clip });
        }
        // Fond et bordure (avec états survol / appui)
        let bg = v.pressed_bg.filter(|_| node.pressed).or(v.hover_bg.filter(|_| node.hovered)).unwrap_or(v.bg);
        if bg.is_visible() || (v.border_width > 0.0 && v.border_color.is_visible()) {
            scene.push(Primitive::Rect {
                rect: r,
                color: fade(bg),
                radii,
                border_width: v.border_width * xf.s,
                border_color: fade(v.border_color),
                clip,
            });
        }

        let content_origin = Point::new(r.x + content_off.x * xf.s, r.y + content_off.y * xf.s);
        let content_w = (l.size.width - l.padding.left - l.padding.right - l.border.left - l.border.right).max(0.0);
        let text_color = style.color.unwrap_or(self.text_color);
        let accent = self.accent;
        let is_focused = self.focused == Some(id);

        match &node.kind {
            Kind::Text(layout) => {
                emit_text(scene, layout, content_origin, xf.s, fade(text_color), clip);
            }
            Kind::Input(inp) => {
                let content_rect = Rect::new(
                    content_origin.x,
                    content_origin.y,
                    content_w * xf.s,
                    (l.size.height - l.padding.top - l.padding.bottom).max(0.0) * xf.s,
                );
                let input_clip = clip.intersect(content_rect.inflate(1.0 * xf.s), 0.0);
                let color =
                    if inp.showing_placeholder { text_color.with_alpha(text_color.a * 0.45) } else { text_color };
                let origin = Point::new(content_origin.x - inp.scroll_x * xf.s, content_origin.y);
                emit_text(scene, &inp.layout, origin, xf.s, fade(color), input_clip);
                if is_focused {
                    let cx = if inp.showing_placeholder { 0.0 } else { inp.layout.caret_x(inp.cursor) };
                    let lh = inp.layout.buffer.metrics().line_height;
                    scene.push(Primitive::Rect {
                        rect: Rect::new((origin.x + cx * xf.s).round(), origin.y, (1.5 * xf.s).max(1.0), lh * xf.s),
                        color: fade(accent),
                        radii: Radii::all(0.75 * xf.s),
                        border_width: 0.0,
                        border_color: Color::TRANSPARENT,
                        clip: input_clip,
                    });
                }
            }
            Kind::Image(img) => {
                scene.push(Primitive::Image { rect: r, image: *img, radii, opacity, clip });
            }
            Kind::Container => {}
        }

        let child_clip = if v.clip { clip.intersect(r, radii.max()) } else { clip };
        let mut child_origin = local.origin();
        let mut indicator = None;
        if let Some(sc) = &node.scroll {
            match sc.axis {
                Axis::Vertical => child_origin.y -= sc.offset,
                Axis::Horizontal => child_origin.x -= sc.offset,
            }
            if sc.max > 0.0 && sc.indicator > 0.01 {
                indicator = Some((sc.axis, sc.offset, sc.max, sc.viewport, sc.indicator));
            }
        }

        // On enregistre la géométrie peinte pour le hit-test.
        let node = self.nodes.get_mut(id).unwrap();
        node.painted = r;
        node.painted_clip = clip.rect;
        node.painted_scale = xf.s;
        self.paint_order.push(id);

        let count = self.nodes[id].children.len();
        for i in 0..count {
            let Some(&c) = self.nodes.get(id).and_then(|n| n.children.get(i)) else { break };
            self.paint_node(c, child_origin, xf, child_clip, opacity, style, scene);
        }

        // Indicateur de défilement discret, comme sur iOS/Android.
        if let Some((axis, offset, max, viewport, alpha)) = indicator {
            let total = viewport + max;
            let len = (viewport / total * viewport).max(24.0);
            let pos = (offset.clamp(0.0, max) / max) * (viewport - len);
            let thick = 3.0;
            let bar = match axis {
                Axis::Vertical => Rect::new(local.right() - thick - 2.0, local.y + pos, thick, len),
                Axis::Horizontal => Rect::new(local.x + pos, local.bottom() - thick - 2.0, len, thick),
            };
            scene.push(Primitive::Rect {
                rect: xf.rect(bar),
                color: Color::rgba(0, 0, 0, 90).with_alpha(0.35 * alpha * opacity),
                radii: Radii::all(thick * 0.5 * xf.s),
                border_width: 0.0,
                border_color: Color::TRANSPARENT,
                clip,
            });
        }
    }

    // ---------------------------------------------------------------- hit-test

    /// Le nœud visible le plus haut sous le point (pixels logiques).
    pub fn hit_test(&self, p: Point) -> Option<NodeId> {
        let pp = Point::new(p.x * self.scale, p.y * self.scale);
        self.paint_order.iter().rev().copied().find(|id| {
            self.nodes.get(*id).map(|n| n.painted.contains(pp) && n.painted_clip.contains(pp)).unwrap_or(false)
        })
    }

    pub fn ancestors(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut cur = Some(id);
        while let Some(c) = cur {
            out.push(c);
            cur = self.nodes.get(c).and_then(|n| n.parent);
        }
        out
    }

    /// Recherche un nœud par son libellé de test (`.label("...")`).
    pub fn find_by_label(&self, label: &str) -> Option<NodeId> {
        self.nodes.iter().find(|(_, n)| n.label.as_deref() == Some(label)).map(|(k, _)| k)
    }

    /// Recherche un nœud texte affichant exactement `text`.
    pub fn find_text(&self, text: &str) -> Option<NodeId> {
        self.nodes.iter().find(|(_, n)| matches!(&n.kind, Kind::Text(l) if l.text == text)).map(|(k, _)| k)
    }

    /// Centre (pixels logiques) du nœud tel que peint à la dernière frame.
    pub fn painted_center(&self, id: NodeId) -> Option<Point> {
        let n = self.nodes.get(id)?;
        let c = n.painted.center();
        Some(Point::new(c.x / self.scale, c.y / self.scale))
    }
}

fn emit_text(scene: &mut Scene, layout: &TextLayout, origin: Point, s: f32, color: Color, clip: Clip) {
    for run in layout.buffer.layout_runs() {
        let top = origin.y + run.line_top * s;
        let bottom = top + run.line_height * s;
        if bottom < clip.rect.y || top > clip.rect.bottom() {
            continue; // ligne hors de la zone visible
        }
        for g in run.glyphs.iter() {
            let pg = g.physical((origin.x, origin.y), s);
            let color = g.color_opt.map(|c| Color::rgba(c.r(), c.g(), c.b(), c.a())).unwrap_or(color);
            scene.push(Primitive::Glyph {
                key: pg.cache_key,
                x: pg.x,
                y: pg.y + (run.line_y * s).round() as i32,
                color,
                clip,
            });
        }
    }
}
