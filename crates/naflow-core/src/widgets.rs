//! Les widgets de base. Tous sont de simples compositions d'[`Element`].

use crate::anim::{animated, Transition};
use crate::geom::Color;
use crate::prop::IntoProp;
use crate::scene::ImageId;
use crate::theme;
use crate::tree::{with_tree, Axis, NodeId};
use crate::view::{AnyView, ElemKind, Element, View, ViewSeq};
use naflow_reactive::{create_child_scope, effect, memo, signal, untrack, Owner, Signal};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::Hash;
use std::rc::Rc;
use taffy::prelude::TaffyZero;

/// Taille minimale nulle, comme Yoga/React Native : un conteneur peut rétrécir
/// sous la taille de son contenu (indispensable pour les zones défilantes).
const MIN_ZERO: taffy::Size<taffy::LengthPercentageAuto> =
    taffy::Size { width: taffy::LengthPercentageAuto::ZERO, height: taffy::LengthPercentageAuto::ZERO };

fn flex(direction: taffy::FlexDirection) -> taffy::Style {
    // Comme React Native : les conteneurs ne rétrécissent pas d'eux-mêmes (flex_shrink = 0).
    taffy::Style {
        display: taffy::Display::Flex,
        flex_direction: direction,
        min_size: MIN_ZERO,
        flex_shrink: 0.0,
        ..Default::default()
    }
}

/// Empile les enfants verticalement (comme une `View` React Native).
pub fn col(children: impl ViewSeq) -> Element {
    Element::new(ElemKind::Container, flex(taffy::FlexDirection::Column)).children(children)
}

/// Aligne les enfants horizontalement, centrés verticalement.
pub fn row(children: impl ViewSeq) -> Element {
    let mut style = flex(taffy::FlexDirection::Row);
    style.align_items = taffy::AlignItems::CENTER;
    Element::new(ElemKind::Container, style).children(children)
}

/// Superpose les enfants les uns sur les autres (le dernier au-dessus).
pub fn stack(children: impl ViewSeq) -> Element {
    let style = taffy::Style {
        display: taffy::Display::Grid,
        grid_template_columns: vec![taffy::style_helpers::fr(1.0)],
        grid_template_rows: vec![taffy::style_helpers::fr(1.0)],
        min_size: MIN_ZERO,
        flex_shrink: 0.0,
        ..Default::default()
    };
    Element::new(ElemKind::Container, style).children(children).on_mount(|id| {
        with_tree(|t| {
            for c in t.nodes[id].children.clone() {
                t.update_style(c, |s| {
                    s.grid_row = taffy::Line { start: taffy::style_helpers::line(1), end: taffy::GridPlacement::Auto };
                    s.grid_column =
                        taffy::Line { start: taffy::style_helpers::line(1), end: taffy::GridPlacement::Auto };
                });
            }
        })
    })
}

/// Un conteneur vide (colonne) : à décorer avec `.bg()`, `.size()`...
pub fn el() -> Element {
    col(())
}

/// Un élément invisible qui ne prend pas de place.
pub fn empty() -> Element {
    let style = taffy::Style { display: taffy::Display::None, ..Default::default() };
    Element::new(ElemKind::Container, style)
}

/// Prend tout l'espace libre (pousse les éléments suivants au bout).
pub fn spacer() -> Element {
    el().grow(1.0)
}

/// Un trait de séparation horizontal.
pub fn divider() -> Element {
    el().height(1.0).bg(theme::OUTLINE)
}

/// Du texte, statique ou réactif : `text(move || format!("{}", n.get()))`.
pub fn text(content: impl IntoProp<String>) -> Element {
    Element::new(ElemKind::Text(content.into_prop()), taffy::Style::default())
}

/// Un bouton plein, à la couleur d'accent.
pub fn button(label: impl IntoProp<String>) -> Element {
    row(text(label))
        .justify_center()
        .padding_xy(20.0, 12.0)
        .radius(14.0)
        .bg(theme::PRIMARY)
        .pressed_bg(theme::PRIMARY.darken(0.18))
        .hover_bg(theme::PRIMARY.darken(0.08))
        .pressed_scale(0.97)
        .color(Color::WHITE)
        .semibold()
        .role(crate::a11y::Role::Button)
}

/// Un bouton discret (fond teinté).
pub fn button_tonal(label: impl IntoProp<String>) -> Element {
    row(text(label))
        .justify_center()
        .padding_xy(20.0, 12.0)
        .radius(14.0)
        .bg(theme::PRIMARY_CONTAINER)
        .pressed_bg(theme::PRIMARY_CONTAINER.darken(0.1))
        .hover_bg(theme::PRIMARY_CONTAINER.darken(0.04))
        .pressed_scale(0.97)
        .color(theme::ON_PRIMARY_CONTAINER)
        .semibold()
        .role(crate::a11y::Role::Button)
}

/// Un champ de saisie d'une ligne, lié à un signal.
pub fn text_input(value: Signal<String>) -> Element {
    let style = taffy::Style { flex_shrink: 1.0, ..Default::default() };
    Element::new(ElemKind::Input { value, placeholder: String::new(), on_submit: None }, style)
        .padding_xy(14.0, 12.0)
        .radius(12.0)
        .bg(Color::WHITE)
        .border(1.0, theme::OUTLINE)
}

/// Une image chargée avec `load_image`.
pub fn image(id: ImageId) -> Element {
    Element::new(ElemKind::Image(id), taffy::Style { flex_shrink: 0.0, ..Default::default() })
}

/// Position et taille visibles d'une zone de défilement.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollMetrics {
    pub offset: f32,
    pub viewport: f32,
}

fn scroll_axis(child: impl View, axis: Axis) -> Element {
    let (dir, overflow) = match axis {
        Axis::Vertical => {
            (taffy::FlexDirection::Column, taffy::Point { x: taffy::Overflow::Hidden, y: taffy::Overflow::Scroll })
        }
        Axis::Horizontal => {
            (taffy::FlexDirection::Row, taffy::Point { x: taffy::Overflow::Scroll, y: taffy::Overflow::Hidden })
        }
    };
    let style = taffy::Style {
        display: taffy::Display::Flex,
        flex_direction: dir,
        overflow,
        min_size: MIN_ZERO,
        // Une zone défilante s'adapte à la place disponible, pas à son contenu.
        flex_shrink: 1.0,
        ..Default::default()
    };
    let mut e = Element::new(ElemKind::Container, style).on_mount(|id| {
        // Le contenu garde sa taille naturelle : c'est le conteneur qui défile.
        with_tree(|t| {
            for c in t.nodes[id].children.clone() {
                t.update_style(c, |s| s.flex_shrink = 0.0);
            }
        })
    });
    e.scroll = Some(axis);
    e.visual.clip = true;
    e.child(child)
}

/// Zone défilante verticale, avec inertie et rebond.
pub fn scroll(child: impl View) -> Element {
    scroll_axis(child, Axis::Vertical)
}

/// Zone défilante horizontale.
pub fn hscroll(child: impl View) -> Element {
    scroll_axis(child, Axis::Horizontal)
}

impl Element {
    /// Publie la position de défilement dans un signal (zones défilantes uniquement).
    pub fn scroll_metrics(mut self, s: Signal<ScrollMetrics>) -> Self {
        self.scroll_signal = Some(s);
        self
    }
}

/// Une vue entièrement reconstruite quand les signaux lus par `f` changent.
///
/// Préférez les propriétés réactives (plus fines) quand c'est possible ; `dynamic`
/// sert aux changements de structure (navigation entre écrans, etc.).
pub fn dynamic<V: View>(f: impl Fn() -> V + 'static) -> AnyView {
    AnyView::new(move || {
        let current: Rc<Cell<Option<NodeId>>> = Rc::new(Cell::new(None));
        let cur = current.clone();
        effect(move || {
            let view = f();
            let new_id = untrack(|| view.build());
            if let Some(old) = cur.get() {
                with_tree(|t| t.replace(old, new_id));
            }
            cur.set(Some(new_id));
        });
        current.get().expect("dynamic: première exécution")
    })
}

/// Affiche `view()` seulement quand `when()` est vrai.
pub fn show<V: View>(when: impl Fn() -> bool + 'static, view: impl Fn() -> V + 'static) -> AnyView {
    AnyView::new(move || {
        let cond = memo(when);
        dynamic(move || if cond.get() { view().any() } else { empty().any() }).build()
    })
}

/// Liste réactive à clés : seuls les éléments ajoutés sont construits, seuls les
/// éléments retirés sont détruits, les autres sont simplement réordonnés.
pub fn for_each<T, K, V>(
    items: impl Fn() -> Vec<T> + 'static,
    key: impl Fn(&T) -> K + 'static,
    view: impl Fn(T) -> V + 'static,
) -> Element
where
    T: 'static,
    K: Eq + Hash + 'static,
    V: View,
{
    col(()).on_mount(move |id| {
        let ((), list_owner) = create_child_scope(|| ());
        let state: Rc<RefCell<HashMap<K, (NodeId, Owner)>>> = Rc::new(RefCell::new(HashMap::new()));
        effect(move || {
            let items = items();
            let mut old = std::mem::take(&mut *state.borrow_mut());
            let mut next = HashMap::with_capacity(items.len());
            let mut children = Vec::with_capacity(items.len());
            for item in items {
                let k = key(&item);
                let entry = match old.remove(&k) {
                    Some(e) => e,
                    None => untrack(|| list_owner.run_in(|| create_child_scope(|| view(item).build()))),
                };
                children.push(entry.0);
                next.insert(k, entry);
            }
            for (_, (node, owner)) in old.drain() {
                owner.dispose();
                with_tree(|t| t.remove_subtree(node));
            }
            *state.borrow_mut() = next;
            with_tree(|t| t.set_children(id, children));
        });
    })
}

/// Liste virtualisée : seules les lignes visibles existent. Défile fluidement sur
/// des centaines de milliers d'éléments (équivalent de `FlatList`/`ListView.builder`).
pub fn virtual_list<V: View>(
    count: impl Fn() -> usize + 'static,
    row_height: f32,
    row_view: impl Fn(usize) -> V + 'static,
) -> Element {
    let metrics = signal(ScrollMetrics { offset: 0.0, viewport: 800.0 });
    let count = Rc::new(count);
    let c1 = count.clone();
    let range = memo(move || {
        let m = metrics.get();
        let n = c1();
        let overscan = 4usize;
        let first = ((m.offset / row_height).floor().max(0.0) as usize).saturating_sub(overscan);
        let last = (((m.offset + m.viewport) / row_height).ceil().max(0.0) as usize + overscan).min(n);
        (first.min(n), last)
    });
    let row_view = Rc::new(row_view);
    let content = for_each(
        move || {
            let (a, b) = range.get();
            (a..b).collect::<Vec<_>>()
        },
        |i| *i,
        move |i| col(row_view(i)).absolute().top(i as f32 * row_height).left(0.0).right(0.0).height(row_height),
    )
    .height(move || count() as f32 * row_height);
    scroll(content).scroll_metrics(metrics)
}

/// Interrupteur animé (ressort) lié à un signal booléen.
pub fn toggle(value: Signal<bool>) -> Element {
    let knob = animated(move || if value.get() { 20.0f32 } else { 0.0 }, Transition::spring());
    let track =
        animated(move || if value.get() { theme::PRIMARY } else { Color::hex(0xC9C5D0) }, Transition::ease(0.18));
    row(el().size(24.0, 24.0).radius(12.0).bg(Color::WHITE).elevation(1.5).translate_x(knob))
        .size(48.0, 28.0)
        .padding(2.0)
        .radius(14.0)
        .bg(track)
        .on_click(move || value.update(|v| *v = !*v))
        .role(crate::a11y::Role::Switch)
        .accessibility_toggled(move || value.get())
}

/// Une carte : fond blanc, coins arrondis, ombre douce.
pub fn card(children: impl ViewSeq) -> Element {
    col(children).bg(Color::WHITE).radius(20.0).padding(16.0).elevation(2.0)
}
