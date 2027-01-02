//! API déclarative : le trait [`View`] et le constructeur [`Element`].

use crate::geom::{Color, Point, Radii};
use crate::prop::{IntoProp, Prop};
use crate::scene::ImageId;
use crate::text::{FontWeight, TextAlign, TextLayout, TextStyle};
use crate::tree::{with_tree, Axis, Callback, Handlers, InputState, Kind, NodeId, ScrollState, Shadow, Visual};
use naflow_reactive::{effect, Signal};
use std::rc::Rc;
use taffy::{Dimension, LengthPercentage, LengthPercentageAuto};

/// Tout ce qui peut s'afficher.
pub trait View: 'static {
    /// Construit les nœuds dans l'arbre et renvoie la racine.
    fn build(self) -> NodeId;

    /// Efface le type concret (utile pour des branches `if/else` de types différents).
    fn any(self) -> AnyView
    where
        Self: Sized,
    {
        AnyView(Box::new(move || self.build()))
    }
}

/// Une vue au type effacé.
pub struct AnyView(Box<dyn FnOnce() -> NodeId>);

impl AnyView {
    pub fn new(f: impl FnOnce() -> NodeId + 'static) -> Self {
        AnyView(Box::new(f))
    }
}

impl View for AnyView {
    fn build(self) -> NodeId {
        (self.0)()
    }
    fn any(self) -> AnyView {
        self
    }
}

impl View for &'static str {
    fn build(self) -> NodeId {
        crate::widgets::text(self).build()
    }
}

impl View for String {
    fn build(self) -> NodeId {
        crate::widgets::text(self).build()
    }
}

impl<V: View> View for Option<V> {
    fn build(self) -> NodeId {
        match self {
            Some(v) => v.build(),
            None => crate::widgets::empty().build(),
        }
    }
}

/// Une séquence d'enfants : une vue, un tuple de vues, un `Vec`...
pub trait ViewSeq: 'static {
    fn build_seq(self, out: &mut Vec<NodeId>);
}

impl<V: View> ViewSeq for V {
    fn build_seq(self, out: &mut Vec<NodeId>) {
        out.push(self.build());
    }
}

impl<V: View> ViewSeq for Vec<V> {
    fn build_seq(self, out: &mut Vec<NodeId>) {
        for v in self {
            out.push(v.build());
        }
    }
}

impl ViewSeq for () {
    fn build_seq(self, _out: &mut Vec<NodeId>) {}
}

macro_rules! tuple_seq {
    ($($n:ident),+) => {
        impl<$($n: ViewSeq),+> ViewSeq for ($($n,)+) {
            #[allow(non_snake_case)]
            fn build_seq(self, out: &mut Vec<NodeId>) {
                let ($($n,)+) = self;
                $($n.build_seq(out);)+
            }
        }
    };
}
tuple_seq!(A);
tuple_seq!(A, B);
tuple_seq!(A, B, C);
tuple_seq!(A, B, C, D);
tuple_seq!(A, B, C, D, E);
tuple_seq!(A, B, C, D, E, F);
tuple_seq!(A, B, C, D, E, F, G);
tuple_seq!(A, B, C, D, E, F, G, H);
tuple_seq!(A, B, C, D, E, F, G, H, I);
tuple_seq!(A, B, C, D, E, F, G, H, I, J);
tuple_seq!(A, B, C, D, E, F, G, H, I, J, K);
tuple_seq!(A, B, C, D, E, F, G, H, I, J, K, L);
tuple_seq!(A, B, C, D, E, F, G, H, I, J, K, L, M);
tuple_seq!(A, B, C, D, E, F, G, H, I, J, K, L, M, N);
tuple_seq!(A, B, C, D, E, F, G, H, I, J, K, L, M, N, O);
tuple_seq!(A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P);

pub(crate) enum ElemKind {
    Container,
    Text(Prop<String>),
    Input { value: Signal<String>, placeholder: String, on_submit: Option<Callback> },
    Image(ImageId),
}

type Setup = Box<dyn FnOnce(NodeId)>;
type ChildBuilder = Box<dyn FnOnce(&mut Vec<NodeId>)>;

/// Le constructeur universel d'éléments. Toutes les méthodes renvoient `Self` pour
/// s'enchaîner, et acceptent une valeur **ou** une closure réactive.
pub struct Element {
    pub(crate) kind: ElemKind,
    pub(crate) style: taffy::Style,
    pub(crate) visual: Visual,
    pub(crate) text_style: TextStyle,
    pub(crate) handlers: Handlers,
    pub(crate) children: Vec<ChildBuilder>,
    pub(crate) setups: Vec<Setup>,
    pub(crate) scroll: Option<Axis>,
    pub(crate) scroll_signal: Option<Signal<crate::widgets::ScrollMetrics>>,
    pub(crate) label: Option<String>,
    pub(crate) a11y: crate::a11y::Semantics,
}

impl Element {
    pub(crate) fn new(kind: ElemKind, style: taffy::Style) -> Self {
        Self {
            kind,
            style,
            visual: Visual::default(),
            text_style: TextStyle::default(),
            handlers: Handlers::default(),
            children: Vec::new(),
            setups: Vec::new(),
            scroll: None,
            scroll_signal: None,
            label: None,
            a11y: Default::default(),
        }
    }

    /// Exécute `f(id)` une fois le nœud créé (extension bas niveau).
    pub fn on_mount(mut self, f: impl FnOnce(NodeId) + 'static) -> Self {
        self.setups.push(Box::new(f));
        self
    }

    // ------------------------------------------------------------ enfants

    pub fn child(mut self, v: impl View) -> Self {
        self.children.push(Box::new(move |out| out.push(v.build())));
        self
    }

    pub fn children(mut self, seq: impl ViewSeq) -> Self {
        self.children.push(Box::new(move |out| seq.build_seq(out)));
        self
    }

    // ------------------------------------------------------------ outils internes

    fn layout_prop<T: 'static>(mut self, p: impl IntoProp<T>, apply: impl Fn(&mut taffy::Style, T) + 'static) -> Self {
        match p.into_prop() {
            Prop::Static(v) => apply(&mut self.style, v),
            Prop::Dyn(f) => {
                let apply = Rc::new(apply);
                self.setups.push(Box::new(move |id| {
                    effect(move || {
                        let v = f();
                        let apply = apply.clone();
                        with_tree(|t| t.update_style(id, |s| apply(s, v)));
                    })
                }));
            }
        }
        self
    }

    fn visual_prop<T: 'static>(mut self, p: impl IntoProp<T>, apply: impl Fn(&mut Visual, T) + 'static) -> Self {
        match p.into_prop() {
            Prop::Static(v) => apply(&mut self.visual, v),
            Prop::Dyn(f) => {
                let apply = Rc::new(apply);
                self.setups.push(Box::new(move |id| {
                    effect(move || {
                        let v = f();
                        let apply = apply.clone();
                        with_tree(|t| t.update_visual(id, |vis| apply(vis, v)));
                    })
                }));
            }
        }
        self
    }

    fn text_prop<T: 'static>(mut self, p: impl IntoProp<T>, apply: impl Fn(&mut TextStyle, T) + 'static) -> Self {
        match p.into_prop() {
            Prop::Static(v) => apply(&mut self.text_style, v),
            Prop::Dyn(f) => {
                let apply = Rc::new(apply);
                self.setups.push(Box::new(move |id| {
                    effect(move || {
                        let v = f();
                        let apply = apply.clone();
                        with_tree(|t| t.update_text_style(id, |ts| apply(ts, v)));
                    })
                }));
            }
        }
        self
    }

    // ------------------------------------------------------------ dimensions

    pub fn width(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.size.width = Dimension::length(v))
    }
    pub fn height(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.size.height = Dimension::length(v))
    }
    pub fn size(self, w: f32, h: f32) -> Self {
        self.width(w).height(h)
    }
    /// Largeur en pourcentage du parent (0–100).
    pub fn width_pct(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.size.width = Dimension::percent(v / 100.0))
    }
    pub fn height_pct(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.size.height = Dimension::percent(v / 100.0))
    }
    /// Occupe toute la largeur du parent.
    pub fn fill_width(self) -> Self {
        self.width_pct(100.0)
    }
    pub fn fill(self) -> Self {
        self.width_pct(100.0).height_pct(100.0)
    }
    pub fn min_width(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.min_size.width = LengthPercentageAuto::length(v))
    }
    pub fn min_height(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.min_size.height = LengthPercentageAuto::length(v))
    }
    pub fn max_width(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.max_size.width = LengthPercentageAuto::length(v))
    }
    pub fn max_height(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.max_size.height = LengthPercentageAuto::length(v))
    }
    pub fn aspect_ratio(self, r: f32) -> Self {
        self.layout_prop(r, |s, v| s.aspect_ratio = Some(v))
    }

    // ------------------------------------------------------------ espacements

    pub fn padding(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| {
            let p = LengthPercentage::length(v);
            s.padding = taffy::Rect { left: p, right: p, top: p, bottom: p };
        })
    }
    /// Padding horizontal et vertical.
    pub fn padding_xy(self, x: f32, y: f32) -> Self {
        self.padding_x(x).padding_y(y)
    }
    pub fn padding_x(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| {
            s.padding.left = LengthPercentage::length(v);
            s.padding.right = LengthPercentage::length(v);
        })
    }
    pub fn padding_y(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| {
            s.padding.top = LengthPercentage::length(v);
            s.padding.bottom = LengthPercentage::length(v);
        })
    }
    pub fn padding_top(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.padding.top = LengthPercentage::length(v))
    }
    pub fn padding_bottom(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.padding.bottom = LengthPercentage::length(v))
    }
    pub fn padding_left(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.padding.left = LengthPercentage::length(v))
    }
    pub fn padding_right(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.padding.right = LengthPercentage::length(v))
    }
    pub fn margin(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| {
            let m = LengthPercentageAuto::length(v);
            s.margin = taffy::Rect { left: m, right: m, top: m, bottom: m };
        })
    }
    pub fn margin_x(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| {
            s.margin.left = LengthPercentageAuto::length(v);
            s.margin.right = LengthPercentageAuto::length(v);
        })
    }
    pub fn margin_y(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| {
            s.margin.top = LengthPercentageAuto::length(v);
            s.margin.bottom = LengthPercentageAuto::length(v);
        })
    }
    pub fn margin_top(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.margin.top = LengthPercentageAuto::length(v))
    }
    pub fn margin_bottom(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.margin.bottom = LengthPercentageAuto::length(v))
    }
    /// Espace entre les enfants.
    pub fn gap(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| {
            s.gap = taffy::Size { width: LengthPercentage::length(v), height: LengthPercentage::length(v) }
        })
    }

    // ------------------------------------------------------------ flexbox

    /// Équivalent de `flex: v` en React Native / CSS : prend une part `v` de
    /// l'espace libre (base 0, peut rétrécir).
    pub fn grow(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| {
            s.flex_grow = v;
            s.flex_shrink = 1.0;
            s.flex_basis = Dimension::length(0.0);
        })
    }
    /// Uniquement `flex-grow` (garde la taille de base du contenu).
    pub fn flex_grow(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.flex_grow = v)
    }
    pub fn shrink(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.flex_shrink = v)
    }
    pub fn basis(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.flex_basis = Dimension::length(v))
    }
    /// Passe à la ligne quand les enfants débordent.
    pub fn wrap(self) -> Self {
        self.layout_prop(true, |s, _| s.flex_wrap = taffy::FlexWrap::Wrap)
    }
    pub fn align_start(self) -> Self {
        self.layout_prop(true, |s, _| s.align_items = taffy::AlignItems::FLEX_START)
    }
    pub fn align_center(self) -> Self {
        self.layout_prop(true, |s, _| s.align_items = taffy::AlignItems::CENTER)
    }
    pub fn align_end(self) -> Self {
        self.layout_prop(true, |s, _| s.align_items = taffy::AlignItems::FLEX_END)
    }
    pub fn align_stretch(self) -> Self {
        self.layout_prop(true, |s, _| s.align_items = taffy::AlignItems::STRETCH)
    }
    pub fn justify_start(self) -> Self {
        self.layout_prop(true, |s, _| s.justify_content = taffy::JustifyContent::FLEX_START)
    }
    pub fn justify_center(self) -> Self {
        self.layout_prop(true, |s, _| s.justify_content = taffy::JustifyContent::CENTER)
    }
    pub fn justify_end(self) -> Self {
        self.layout_prop(true, |s, _| s.justify_content = taffy::JustifyContent::FLEX_END)
    }
    pub fn justify_between(self) -> Self {
        self.layout_prop(true, |s, _| s.justify_content = taffy::JustifyContent::SPACE_BETWEEN)
    }
    pub fn justify_around(self) -> Self {
        self.layout_prop(true, |s, _| s.justify_content = taffy::JustifyContent::SPACE_AROUND)
    }
    pub fn justify_evenly(self) -> Self {
        self.layout_prop(true, |s, _| s.justify_content = taffy::JustifyContent::SPACE_EVENLY)
    }
    /// Centre les enfants sur les deux axes.
    pub fn center(self) -> Self {
        self.align_center().justify_center()
    }
    pub fn self_start(self) -> Self {
        self.layout_prop(true, |s, _| s.align_self = Some(taffy::AlignSelf::FLEX_START))
    }
    pub fn self_center(self) -> Self {
        self.layout_prop(true, |s, _| s.align_self = Some(taffy::AlignSelf::CENTER))
    }
    pub fn self_end(self) -> Self {
        self.layout_prop(true, |s, _| s.align_self = Some(taffy::AlignSelf::FLEX_END))
    }
    pub fn self_stretch(self) -> Self {
        self.layout_prop(true, |s, _| s.align_self = Some(taffy::AlignSelf::STRETCH))
    }

    // ------------------------------------------------------------ positionnement

    /// Sort l'élément du flux (positionnement absolu par rapport au parent).
    pub fn absolute(self) -> Self {
        self.layout_prop(true, |s, _| s.position = taffy::Position::Absolute)
    }
    pub fn top(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.inset.top = LengthPercentageAuto::length(v))
    }
    pub fn bottom(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.inset.bottom = LengthPercentageAuto::length(v))
    }
    pub fn left(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.inset.left = LengthPercentageAuto::length(v))
    }
    pub fn right(self, v: impl IntoProp<f32>) -> Self {
        self.layout_prop(v, |s, v| s.inset.right = LengthPercentageAuto::length(v))
    }
    /// Remplit tout le parent (absolu, top/left/right/bottom = 0).
    pub fn inset(self, v: f32) -> Self {
        self.absolute().top(v).left(v).right(v).bottom(v)
    }
    /// Masque l'élément (il ne prend plus de place) quand la valeur vaut `true`.
    pub fn hidden(self, v: impl IntoProp<bool>) -> Self {
        let kind_display = match self.kind {
            ElemKind::Container => self.style.display,
            _ => taffy::Display::Flex,
        };
        self.layout_prop(v, move |s, hide| s.display = if hide { taffy::Display::None } else { kind_display })
    }

    // ------------------------------------------------------------ apparence

    pub fn bg(self, c: impl IntoProp<Color>) -> Self {
        self.visual_prop(c, |v, c| v.bg = c)
    }
    pub fn hover_bg(self, c: impl IntoProp<Color>) -> Self {
        self.visual_prop(c, |v, c| v.hover_bg = Some(c))
    }
    pub fn pressed_bg(self, c: impl IntoProp<Color>) -> Self {
        self.visual_prop(c, |v, c| v.pressed_bg = Some(c))
    }
    pub fn radius(self, r: impl IntoProp<f32>) -> Self {
        self.visual_prop(r, |v, r| v.radii = Radii::all(r))
    }
    pub fn radii(self, r: Radii) -> Self {
        self.visual_prop(true, move |v, _| v.radii = r)
    }
    pub fn border(self, width: f32, color: impl IntoProp<Color>) -> Self {
        let s = self.layout_prop(width, |s, w| {
            let b = LengthPercentage::length(w);
            s.border = taffy::Rect { left: b, right: b, top: b, bottom: b };
        });
        s.visual_prop(color, move |v, c| {
            v.border_width = width;
            v.border_color = c;
        })
    }
    pub fn shadow(self, s: Shadow) -> Self {
        self.visual_prop(true, move |v, _| v.shadow = Some(s))
    }
    /// Ombre douce d'élévation (1 = légère, 8 = forte).
    pub fn elevation(self, level: impl IntoProp<f32>) -> Self {
        self.visual_prop(level, |v, l| v.shadow = if l > 0.0 { Some(Shadow::elevation(l)) } else { None })
    }
    /// Désactive l'élément quand la valeur vaut `true` : les appuis sur lui et ses
    /// descendants sont ignorés (ni clic ni retour visuel), et il est peint estompé. Comme
    /// `disabled` d'un `<button>` HTML.
    pub fn disabled(self, v: impl IntoProp<bool>) -> Self {
        self.visual_prop(v, |vis, d| vis.disabled = d)
    }
    pub fn opacity(self, o: impl IntoProp<f32>) -> Self {
        self.visual_prop(o, |v, o| v.opacity = o)
    }
    /// Découpe les enfants aux bords (et coins arrondis) de l'élément.
    pub fn clip(self) -> Self {
        let s = self.visual_prop(true, |v, _| v.clip = true);
        s.layout_prop(true, |s, _| s.overflow = taffy::Point { x: taffy::Overflow::Hidden, y: taffy::Overflow::Hidden })
    }
    pub fn translate(self, p: impl IntoProp<Point>) -> Self {
        self.visual_prop(p, |v, p| v.translate = p)
    }
    pub fn translate_x(self, x: impl IntoProp<f32>) -> Self {
        self.visual_prop(x, |v, x| v.translate.x = x)
    }
    pub fn translate_y(self, y: impl IntoProp<f32>) -> Self {
        self.visual_prop(y, |v, y| v.translate.y = y)
    }
    pub fn scale(self, s: impl IntoProp<f32>) -> Self {
        self.visual_prop(s, |v, s| v.scale = s)
    }
    /// Léger rétrécissement pendant l'appui (retour tactile visuel).
    pub fn pressed_scale(self, s: f32) -> Self {
        self.visual_prop(s, |v, s| v.pressed_scale = Some(s))
    }
    pub fn pressed_opacity(self, o: f32) -> Self {
        self.visual_prop(o, |v, o| v.pressed_opacity = Some(o))
    }

    // ------------------------------------------------------------ texte (hérité par les enfants)

    pub fn font_size(self, v: impl IntoProp<f32>) -> Self {
        self.text_prop(v, |t, v| t.size = Some(v))
    }
    pub fn color(self, c: impl IntoProp<Color>) -> Self {
        self.text_prop(c, |t, c| t.color = Some(c))
    }
    pub fn weight(self, w: FontWeight) -> Self {
        self.text_prop(true, move |t, _| t.weight = Some(w))
    }
    pub fn bold(self) -> Self {
        self.weight(FontWeight::Bold)
    }
    pub fn semibold(self) -> Self {
        self.weight(FontWeight::SemiBold)
    }
    pub fn medium(self) -> Self {
        self.weight(FontWeight::Medium)
    }
    pub fn text_align(self, a: TextAlign) -> Self {
        self.text_prop(true, move |t, _| t.align = Some(a))
    }
    pub fn text_center(self) -> Self {
        self.text_align(TextAlign::Center)
    }
    pub fn line_height(self, v: f32) -> Self {
        self.text_prop(v, |t, v| t.line_height = Some(v))
    }

    // ------------------------------------------------------------ interactions

    /// Appelé à chaque appui (tap / clic) complet sur l'élément.
    pub fn on_click(mut self, f: impl Fn() + 'static) -> Self {
        self.handlers.on_click = Some(Rc::new(f));
        self
    }
    /// Appelé quand l'appui commence (`true`) et se termine (`false`).
    pub fn on_press(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.handlers.on_press_change = Some(Rc::new(f));
        self
    }
    /// Survol à la souris (desktop).
    pub fn on_hover(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.handlers.on_hover_change = Some(Rc::new(f));
        self
    }
    // ------------------------------------------------------------ accessibilité

    /// Texte lu par TalkBack et VoiceOver à la place de celui déduit (textes du bouton,
    /// contenu du texte). Indispensable pour une image ou un bouton à icône.
    pub fn accessibility_label(self, l: impl IntoProp<String>) -> Self {
        self.a11y_prop(l, |s, l| s.label = Some(l))
    }
    /// Indication lue après le libellé (« Ouvre le profil »).
    pub fn accessibility_hint(self, h: impl IntoProp<String>) -> Self {
        self.a11y_prop(h, |s, h| s.hint = Some(h))
    }
    /// Élément décoratif : ni lu ni atteignable par un lecteur d'écran, descendants compris.
    pub fn accessibility_hidden(mut self) -> Self {
        self.a11y.hidden = true;
        self
    }
    /// Rôle annoncé (titre, lien…) à la place de celui déduit du widget.
    pub fn role(mut self, r: crate::a11y::Role) -> Self {
        self.a11y.role = Some(r);
        self
    }
    /// État d'un interrupteur, annoncé « activé » ou « désactivé ».
    pub fn accessibility_toggled(self, v: impl IntoProp<bool>) -> Self {
        self.a11y_prop(v, |s, v| s.toggled = Some(v))
    }

    fn a11y_prop<T: 'static>(
        mut self,
        p: impl IntoProp<T>,
        apply: impl Fn(&mut crate::a11y::Semantics, T) + 'static,
    ) -> Self {
        match p.into_prop() {
            Prop::Static(v) => apply(&mut self.a11y, v),
            Prop::Dyn(f) => {
                let apply = Rc::new(apply);
                self.setups.push(Box::new(move |id| {
                    effect(move || {
                        let v = f();
                        let apply = apply.clone();
                        with_tree(|t| t.update_node(id, |n| apply(&mut n.a11y, v)));
                    })
                }));
            }
        }
        self
    }

    /// Libellé d'identification pour les tests automatisés (pas lu par les lecteurs
    /// d'écran : voir [`Element::accessibility_label`]).
    pub fn label(mut self, l: impl Into<String>) -> Self {
        self.label = Some(l.into());
        self
    }

    // ------------------------------------------------------------ champs de saisie

    pub fn placeholder(mut self, p: impl Into<String>) -> Self {
        if let ElemKind::Input { placeholder, .. } = &mut self.kind {
            *placeholder = p.into();
        }
        self
    }
    /// Appelé quand l'utilisateur valide (touche Entrée).
    pub fn on_submit(mut self, f: impl Fn() + 'static) -> Self {
        if let ElemKind::Input { on_submit, .. } = &mut self.kind {
            *on_submit = Some(Rc::new(f));
        }
        self
    }
}

impl View for Element {
    fn build(self) -> NodeId {
        let Element { kind, style, visual, text_style, handlers, children, setups, scroll, scroll_signal, label, a11y } =
            self;

        let mut child_ids = Vec::new();
        for c in children {
            c(&mut child_ids);
        }

        let (node_kind, text_prop, input_value) = match kind {
            ElemKind::Container => (Kind::Container, None, None),
            ElemKind::Text(p) => (Kind::Text(TextLayout::new(false)), Some(p), None),
            ElemKind::Input { value, placeholder, on_submit } => (
                Kind::Input(Box::new(InputState {
                    layout: TextLayout::new(true),
                    value,
                    placeholder,
                    cursor: value.try_with(|v| v.len()).unwrap_or(0),
                    on_submit,
                    scroll_x: 0.0,
                    showing_placeholder: false,
                })),
                None,
                Some(value),
            ),
            ElemKind::Image(img) => (Kind::Image(img), None, None),
        };

        let id = with_tree(|t| {
            let id = t.create(node_kind, style, visual);
            let n = &mut t.nodes[id];
            n.text_style = text_style;
            n.handlers = handlers;
            n.label = label;
            n.a11y = a11y;
            if let Some(axis) = scroll {
                let mut sc = ScrollState::new(axis);
                sc.signal = scroll_signal;
                n.scroll = Some(sc);
            }
            t.set_children(id, child_ids);
            id
        });

        if let Some(p) = text_prop {
            p.bind(move |s| with_tree(|t| t.set_text(id, s)));
        }
        if let Some(value) = input_value {
            effect(move || {
                value.with(|_| ());
                with_tree(|t| {
                    t.dirty_text.push(id);
                    t.needs_paint = true;
                });
            });
        }
        for s in setups {
            s(id);
        }
        id
    }
}
