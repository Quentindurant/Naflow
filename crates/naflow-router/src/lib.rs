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
//!             .page("/", |_| button("Produit 42").on_click(|| navigate("/produits/42")))
//!             .page("/produits/[id]", |p| text(format!("Produit {}", p.get("id").unwrap_or("?")))),
//!     )
//! }
//! ```
//!
//! - Un écran ouvert par [`navigate`] passe **par-dessus** le précédent. L'écran du dessous
//!   reste construit, masqué (hors de la mise en page) : au retour, il est retrouvé tel
//!   quel (saisie, défilement, état).
//! - Le **bouton retour** d'Android ferme l'écran du dessus, puis, sur le premier écran,
//!   ferme l'app. Un écran peut l'intercepter avec `on_back` (brouillon non enregistré…) :
//!   ses gestionnaires passent avant celui du routeur. Ceux d'un écran masqué ne sont
//!   jamais appelés.
//! - Un écran fermé est détruit avec sa portée réactive (effets, `on_back`, `on_cleanup`).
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
use std::cell::RefCell;
use std::rc::Rc;

type Screen = Rc<dyn Fn(Params) -> AnyView>;
type NotFound = Rc<dyn Fn(&str) -> AnyView>;

/// La table des routes d'une app.
#[derive(Clone, Default)]
pub struct Routes {
    pages: Vec<(Pattern, Screen)>,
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

/// Un écran de la pile.
struct Entry {
    path: String,
    node: NodeId,
    owner: Owner,
}

struct State {
    routes: Routes,
    /// Le conteneur des écrans.
    container: NodeId,
    /// Portée du routeur : celle des écrans est son enfant.
    owner: Owner,
    stack: RefCell<Vec<Entry>>,
    /// Nombre d'écrans ouverts : l'écran `i` est visible si `depth == i + 1`.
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
    col(()).fill().on_mount(move |container| {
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

/// Construit l'écran de `path` en haut de la pile.
fn push(state: &Rc<State>, path: &str) {
    let path = normalize(path);
    let index = state.stack.borrow().len();
    let depth = state.depth;
    let weak = Rc::downgrade(state);
    let (node, owner) = untrack(|| {
        state.owner.run_in(|| {
            create_child_scope(|| {
                if index > 0 {
                    // Enregistré avant ceux de l'écran : ses propres gestionnaires passent
                    // d'abord, et ceux des écrans masqués ne sont jamais atteints.
                    on_back(move || {
                        let Some(state) = weak.upgrade() else { return false };
                        state.depth.get_untracked() == index + 1 && pop(&state)
                    });
                }
                let view = state.routes.screen(&path);
                col(view).fill().hidden(move || depth.get() != index + 1).build()
            })
        })
    });
    let nodes: Vec<NodeId> = {
        let mut stack = state.stack.borrow_mut();
        stack.push(Entry { path: path.clone(), node, owner });
        stack.iter().map(|e| e.node).collect()
    };
    with_tree(|t| t.set_children(state.container, nodes));
    state.depth.set(index + 1);
    state.path.set(path);
}

/// Retire l'écran du dessus (s'il en reste un autre dessous).
fn pop(state: &Rc<State>) -> bool {
    let (entry, path) = {
        let mut stack = state.stack.borrow_mut();
        if stack.len() < 2 {
            return false;
        }
        let entry = stack.pop().expect("au moins deux écrans");
        let path = stack.last().map(|e| e.path.clone()).unwrap_or_default();
        (entry, path)
    };
    destroy(entry);
    state.depth.set(state.stack.borrow().len());
    state.path.set(path);
    true
}

fn destroy(entry: Entry) {
    entry.owner.dispose();
    with_tree(|t| t.remove_subtree(entry.node));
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
        destroy(entry);
    }
    push(&state, path);
}

/// Ferme tous les écrans et ouvre celui de `path` (après une connexion, par exemple).
pub fn reset(path: &str) {
    let Some(state) = current() else { return };
    let entries: Vec<Entry> = state.stack.borrow_mut().drain(..).collect();
    for entry in entries.into_iter().rev() {
        destroy(entry);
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
