//! Routeur de Naflow : plusieurs écrans, une pile, le bouton retour, et les routes de
//! Next.js ([RFC 0006](https://github.com/Quentindurant/Naflow/blob/main/docs/rfc/0006-routeur-ecrans-navigation.md)).
//!
//! ```ignore
//! use naflow::prelude::*;
//! use naflow::router::{navigate, router, Routes};
//!
//! fn app() -> impl View {
//!     router(
//!         Routes::new()
//!             .layout("/", |_, children| col((text("Ma boutique"), children)))
//!             .page("/", |_| button("Produit 42").on_click(|| navigate("/produits/42")))
//!             .page("/produits/[id]", |p| text(format!("Produit {}", p.get("id").unwrap_or("?")))),
//!     )
//! }
//! ```
//!
//! - Un écran ouvert par [`navigate`] passe **par-dessus** le précédent. L'écran du dessous
//!   reste construit, masqué (hors de la mise en page) : au retour, il est retrouvé tel
//!   quel (saisie, défilement, état).
//! - Un **layout** ([`Routes::layout`]) enveloppe tous les écrans sous son chemin. Il reste
//!   construit tant qu'on navigue sous lui : l'en-tête ne clignote pas d'un écran à l'autre.
//! - Le **bouton retour** d'Android ferme l'écran du dessus, puis, sur le premier écran,
//!   ferme l'app. Un écran peut l'intercepter avec `on_back` (brouillon non enregistré…) :
//!   ses gestionnaires passent avant celui du routeur. Ceux d'un écran masqué ne sont
//!   jamais appelés.
//! - Un écran fermé est détruit avec sa portée réactive (effets, `on_back`, `on_cleanup`),
//!   et un layout quand plus aucun écran ouvert n'est sous lui.
//! - Une adresse inconnue affiche l'écran « introuvable » ([`Routes::not_found`]).
//!
//! Un seul routeur par app (pour l'instant : les onglets viendront, RFC 0006 R4).
#![forbid(unsafe_code)]

mod pattern;

pub use pattern::{normalize, split_path, Params, Pattern, PatternError};

use naflow_core::back::on_back;
use naflow_core::tree::{with_tree, NodeId};
use naflow_core::view::{AnyView, Element, View};
use naflow_core::widgets::{col, text};
use naflow_reactive::{create_child_scope, create_root, on_cleanup, signal, untrack, Owner, Signal};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

type Screen = Rc<dyn Fn(Params) -> AnyView>;
type Layout = Rc<dyn Fn(Params, AnyView) -> AnyView>;
type NotFound = Rc<dyn Fn(&str) -> AnyView>;

/// La table des routes d'une app.
#[derive(Clone, Default)]
pub struct Routes {
    pages: Vec<(Pattern, Screen)>,
    layouts: Vec<(Pattern, Layout)>,
    not_found: Option<NotFound>,
    initial: Option<String>,
}

impl Routes {
    pub fn new() -> Self {
        Self::default()
    }

    /// Ajoute un écran pour `pattern` (`/`, `/produits/[id]`, `/docs/[...slug]`).
    ///
    /// # Panics
    /// Si le motif est invalide ou s'il accepte les mêmes adresses qu'un motif déjà
    /// déclaré : c'est une erreur de programmation, signalée dès le démarrage.
    pub fn page<V: View>(mut self, pattern: &str, screen: impl Fn(Params) -> V + 'static) -> Self {
        let pattern = Pattern::parse(pattern).unwrap_or_else(|e| panic!("{e}"));
        if let Some((other, _)) = self.pages.iter().find(|(p, _)| p.same_as(&pattern)) {
            panic!(
                "routes « {} » et « {} » en conflit : elles acceptent les mêmes adresses",
                other.as_str(),
                pattern.as_str()
            );
        }
        self.pages.push((pattern, Rc::new(move |params| screen(params).any())));
        self
    }

    /// Ajoute un layout : il enveloppe tous les écrans sous `pattern` (`/` : toute l'app,
    /// `/produits` : `/produits` et `/produits/42`). `layout(params, children)` place
    /// `children`, l'écran courant, où il veut. Les layouts s'imbriquent du plus court au
    /// plus long.
    ///
    /// # Panics
    /// Si le motif est invalide, ou s'il existe déjà un layout pour les mêmes adresses.
    pub fn layout<V: View>(mut self, pattern: &str, layout: impl Fn(Params, AnyView) -> V + 'static) -> Self {
        let pattern = Pattern::parse(pattern).unwrap_or_else(|e| panic!("{e}"));
        if let Some((other, _)) = self.layouts.iter().find(|(p, _)| p.same_as(&pattern)) {
            panic!("deux layouts pour les mêmes adresses : « {} » et « {} »", other.as_str(), pattern.as_str());
        }
        self.layouts.push((pattern, Rc::new(move |params, children| layout(params, children).any())));
        // Du plus englobant au plus précis.
        self.layouts.sort_by_key(|(p, _)| p.depth());
        self
    }

    /// L'écran d'une adresse inconnue (par défaut : « Page introuvable » et l'adresse).
    pub fn not_found<V: View>(mut self, screen: impl Fn(&str) -> V + 'static) -> Self {
        self.not_found = Some(Rc::new(move |path| screen(path).any()));
        self
    }

    /// Le premier écran (par défaut : `/`).
    pub fn initial(mut self, path: &str) -> Self {
        self.initial = Some(path.to_string());
        self
    }

    /// Le motif retenu pour `path` et ses paramètres, selon les priorités de Next.js ;
    /// `None` : adresse inconnue.
    pub fn resolve(&self, path: &str) -> Option<(&Pattern, Params)> {
        self.pages
            .iter()
            .filter_map(|(p, _)| p.matches(path).map(|params| (p, params)))
            .min_by(|(a, _), (b, _)| a.priority(b))
    }

    /// Les layouts qui enveloppent `path`, du plus englobant au plus précis :
    /// (indice dans la table, paramètres).
    fn layouts_for(&self, path: &str) -> Vec<(usize, Params)> {
        self.layouts
            .iter()
            .enumerate()
            .filter_map(|(i, (p, _))| p.matches_prefix(path).map(|params| (i, params)))
            .collect()
    }

    fn screen(&self, path: &str) -> AnyView {
        let found = self
            .pages
            .iter()
            .filter_map(|(p, screen)| p.matches(path).map(|params| (p, screen, params)))
            .min_by(|(a, _, _), (b, _, _)| a.priority(b));
        match (found, &self.not_found) {
            (Some((_, screen, params)), _) => screen(params),
            (None, Some(not_found)) => not_found(path),
            (None, None) => col((text("Page introuvable").font_size(22.0).bold(), text(path.to_string())))
                .gap(8.0)
                .padding(24.0)
                .any(),
        }
    }
}

/// Un layout construit : partagé par les écrans consécutifs de la pile qui sont sous lui.
struct Frame {
    /// Indice du layout dans la table, et ses paramètres : deux écrans partagent le cadre
    /// si ces deux valeurs sont égales (et que les cadres englobants sont partagés).
    layout: usize,
    params: Params,
    /// Racine du layout, et l'emplacement où il a placé `children`.
    node: NodeId,
    slot: NodeId,
    owner: Owner,
    visible: Signal<bool>,
}

/// Un écran de la pile.
struct Entry {
    path: String,
    node: NodeId,
    owner: Owner,
    visible: Signal<bool>,
    /// Ses layouts, du plus englobant au plus précis.
    frames: Vec<Rc<Frame>>,
}

struct State {
    routes: Routes,
    /// Le conteneur des écrans.
    container: NodeId,
    /// Portée du routeur : celles des layouts et des écrans en dépendent.
    owner: Owner,
    stack: RefCell<Vec<Entry>>,
    /// Nombre d'écrans ouverts.
    depth: Signal<usize>,
    path: Signal<String>,
}

thread_local! {
    static CURRENT: RefCell<Option<Rc<State>>> = const { RefCell::new(None) };
    /// Adresse et profondeur, lisibles avant même que le routeur soit construit (un en-tête
    /// placé au-dessus de lui) : créées à la première lecture, dans une portée racine.
    static LOCATION: RefCell<Option<(Signal<String>, Signal<usize>)>> = const { RefCell::new(None) };
}

fn location() -> (Signal<String>, Signal<usize>) {
    if let Some(l) = LOCATION.with(|l| *l.borrow()) {
        return l;
    }
    let (l, _owner) = create_root(|| (signal(String::new()), signal(0)));
    LOCATION.with(|cell| *cell.borrow_mut() = Some(l));
    l
}

fn current() -> Option<Rc<State>> {
    let state = CURRENT.with(|c| c.borrow().clone());
    if state.is_none() {
        log::warn!("naflow-router : aucun routeur affiché, navigation ignorée");
    }
    state
}

/// Le routeur : affiche l'écran du dessus de la pile, en occupant toute la place.
pub fn router(routes: Routes) -> Element {
    col(()).grow(1.0).on_mount(move |container| {
        let ((), owner) = create_child_scope(|| ());
        let initial = normalize(routes.initial.as_deref().unwrap_or("/"));
        let (path, depth) = location();
        let state = Rc::new(State { routes, container, owner, stack: RefCell::new(Vec::new()), depth, path });
        CURRENT.with(|c| *c.borrow_mut() = Some(state.clone()));
        let weak = Rc::downgrade(&state);
        on_cleanup(move || {
            CURRENT.with(|c| {
                let mut c = c.borrow_mut();
                if c.as_ref().is_some_and(|s| weak.upgrade().is_some_and(|w| Rc::ptr_eq(s, &w))) {
                    *c = None;
                }
            })
        });
        push(&state, &initial);
    })
}

/// Les cadres de l'écran `path` : ceux de l'écran du dessus quand ils correspondent, sinon
/// de nouveaux cadres construits dans le cadre englobant.
fn frames_for(state: &State, path: &str) -> Vec<Rc<Frame>> {
    let wanted = state.routes.layouts_for(path);
    let previous: Vec<Rc<Frame>> = state.stack.borrow().last().map(|e| e.frames.clone()).unwrap_or_default();
    let mut frames: Vec<Rc<Frame>> = Vec::with_capacity(wanted.len());
    let mut shared = true;
    for (k, (layout, params)) in wanted.into_iter().enumerate() {
        if shared {
            if let Some(f) = previous.get(k).filter(|f| f.layout == layout && f.params == params) {
                frames.push(f.clone());
                continue;
            }
            shared = false;
        }
        let parent = frames.last().map_or(state.owner, |f| f.owner);
        frames.push(Rc::new(build_frame(state, parent, layout, params)));
    }
    frames
}

fn build_frame(state: &State, parent: Owner, layout: usize, params: Params) -> Frame {
    let pattern = state.routes.layouts[layout].0.as_str().to_string();
    let render = state.routes.layouts[layout].1.clone();
    let slot = Rc::new(Cell::new(None));
    let ((node, visible), owner) = untrack(|| {
        parent.run_in(|| {
            create_child_scope(|| {
                let visible = signal(false);
                let s = slot.clone();
                let children = col(()).grow(1.0).on_mount(move |id| s.set(Some(id))).any();
                let inner = fill_parent(render(params.clone(), children));
                let node = col(AnyView::new(move || inner)).grow(1.0).hidden(move || !visible.get()).build();
                (node, visible)
            })
        })
    });
    let slot =
        slot.get().unwrap_or_else(|| panic!("le layout « {pattern} » doit afficher `children` (l'écran courant)"));
    Frame { layout, params, node, slot, owner, visible }
}

/// Construit `view` et lui fait prendre toute la place de son parent, comme la racine
/// d'une app : un layout ou un écran remplit l'espace du routeur sans `.grow(1.0)`, et
/// sans déborder sur ses voisins.
fn fill_parent(view: AnyView) -> NodeId {
    let node = view.build();
    with_tree(|t| {
        t.update_style(node, |s| {
            s.flex_grow = 1.0;
            s.flex_shrink = 1.0;
            s.flex_basis = taffy::Dimension::length(0.0);
        })
    });
    node
}

/// Construit l'écran de `path` en haut de la pile.
fn push(state: &Rc<State>, path: &str) {
    let path = normalize(path);
    let index = state.stack.borrow().len();
    let frames = frames_for(state, &path);
    let parent = frames.last().map_or(state.owner, |f| f.owner);
    let weak = Rc::downgrade(state);
    let ((node, visible), owner) = untrack(|| {
        parent.run_in(|| {
            create_child_scope(|| {
                if index > 0 {
                    // Enregistré avant ceux de l'écran : ses propres gestionnaires passent
                    // d'abord, et ceux des écrans masqués ne sont jamais atteints.
                    on_back(move || {
                        let Some(state) = weak.upgrade() else { return false };
                        let on_top = state.stack.borrow().len() == index + 1;
                        on_top && pop(&state)
                    });
                }
                let visible = signal(false);
                let view = state.routes.screen(&path);
                let inner = fill_parent(view);
                (col(AnyView::new(move || inner)).grow(1.0).hidden(move || !visible.get()).build(), visible)
            })
        })
    });
    state.stack.borrow_mut().push(Entry { path, node, owner, visible, frames });
    refresh(state);
}

/// Range les écrans dans leurs cadres, n'affiche que l'écran du dessus et ses layouts,
/// puis met à jour l'adresse et la profondeur.
fn refresh(state: &State) {
    let stack = state.stack.borrow();
    // (conteneur, enfants), dans l'ordre de la pile.
    let mut children: Vec<(NodeId, Vec<NodeId>)> = vec![(state.container, Vec::new())];
    let mut add = |parent: NodeId, child: NodeId| match children.iter_mut().find(|(p, _)| *p == parent) {
        Some((_, list)) if list.contains(&child) => {}
        Some((_, list)) => list.push(child),
        None => children.push((parent, vec![child])),
    };
    for entry in stack.iter() {
        let mut parent = state.container;
        for frame in &entry.frames {
            add(parent, frame.node);
            parent = frame.slot;
        }
        add(parent, entry.node);
    }
    with_tree(|t| {
        for (parent, list) in children {
            t.set_children(parent, list);
        }
    });
    let top = stack.last();
    let shown = |f: &Rc<Frame>| top.is_some_and(|t| t.frames.iter().any(|g| Rc::ptr_eq(f, g)));
    let updates: Vec<(Signal<bool>, bool)> = stack
        .iter()
        .flat_map(|e| e.frames.iter().map(|f| (f.visible, shown(f))))
        .chain(stack.iter().enumerate().map(|(i, e)| (e.visible, i + 1 == stack.len())))
        .collect();
    let (path, depth) = (top.map(|e| e.path.clone()).unwrap_or_default(), stack.len());
    drop(stack);
    for (signal, value) in updates {
        if signal.get_untracked() != value {
            signal.set(value);
        }
    }
    state.depth.set(depth);
    state.path.set(path);
}

/// Détruit un écran retiré de la pile, puis ses layouts qu'aucun écran restant n'utilise.
fn destroy(state: &State, entry: Entry) {
    entry.owner.dispose();
    with_tree(|t| t.remove_subtree(entry.node));
    let used = |f: &Rc<Frame>| state.stack.borrow().iter().any(|e| e.frames.iter().any(|g| Rc::ptr_eq(f, g)));
    // Du plus précis au plus englobant : un cadre intérieur est dans le slot de l'extérieur.
    for frame in entry.frames.iter().rev() {
        if !used(frame) {
            frame.owner.dispose();
            with_tree(|t| t.remove_subtree(frame.node));
        }
    }
}

/// Retire l'écran du dessus (s'il en reste un autre dessous).
fn pop(state: &Rc<State>) -> bool {
    let entry = {
        let mut stack = state.stack.borrow_mut();
        if stack.len() < 2 {
            return false;
        }
        stack.pop().expect("au moins deux écrans")
    };
    destroy(state, entry);
    refresh(state);
    true
}

/// Ouvre l'écran de `path` par-dessus l'écran courant.
pub fn navigate(path: &str) {
    if let Some(state) = current() {
        push(&state, path);
    }
}

/// Remplace l'écran du dessus par celui de `path` (sans pouvoir y revenir).
pub fn replace(path: &str) {
    let Some(state) = current() else { return };
    let top = state.stack.borrow_mut().pop();
    if let Some(entry) = top {
        destroy(&state, entry);
    }
    push(&state, path);
}

/// Ferme tous les écrans et ouvre celui de `path` (après une connexion, par exemple).
pub fn reset(path: &str) {
    let Some(state) = current() else { return };
    loop {
        let top = state.stack.borrow_mut().pop();
        match top {
            Some(entry) => destroy(&state, entry),
            None => break,
        }
    }
    push(&state, path);
}

/// Ferme l'écran du dessus, comme le bouton retour ; `false` s'il n'y en a qu'un.
pub fn back() -> bool {
    current().is_some_and(|state| pop(&state))
}

/// L'adresse de l'écran affiché (`/produits/42`). Réactive : un texte qui la lit est mis
/// à jour à chaque navigation.
pub fn pathname() -> String {
    location().0.get()
}

/// Nombre d'écrans ouverts (1 : le premier écran). Réactif.
pub fn depth() -> usize {
    location().1.get()
}

#[cfg(test)]
mod tests;
