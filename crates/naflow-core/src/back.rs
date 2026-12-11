//! Bouton (ou geste) retour d'Android : qui le traite, et sinon fermeture de l'app.
//!
//! ```ignore
//! let menu_ouvert = signal(false);
//! on_back(move || {
//!     if menu_ouvert.get_untracked() {
//!         menu_ouvert.set(false);
//!         true // traité : l'app reste ouverte
//!     } else {
//!         false // pas pour moi : au suivant
//!     }
//! });
//! ```
//!
//! Ordre : le champ de saisie actif perd d'abord le focus, puis les gestionnaires sont
//! essayés du **plus récent au plus ancien** (un écran ouvert par-dessus passe avant celui
//! d'en dessous). Si aucun ne traite le retour, l'app se ferme (Android), comme une app
//! native.
//!
//! Un gestionnaire enregistré dans une portée réactive (un composant) disparaît avec elle.

use naflow_reactive::{batch, on_cleanup};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

type Handler = Rc<dyn Fn() -> bool>;

thread_local! {
    static HANDLERS: RefCell<Vec<(u64, Handler)>> = const { RefCell::new(Vec::new()) };
    static NEXT_ID: Cell<u64> = const { Cell::new(0) };
}

/// Enregistre un gestionnaire du retour. Il renvoie `true` s'il l'a traité (l'app reste
/// ouverte), `false` pour laisser la main au gestionnaire précédent.
///
/// Retiré automatiquement quand la portée réactive courante est nettoyée (composant démonté).
pub fn on_back(handler: impl Fn() -> bool + 'static) {
    let id = NEXT_ID.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    });
    HANDLERS.with(|h| h.borrow_mut().push((id, Rc::new(handler))));
    on_cleanup(move || HANDLERS.with(|h| h.borrow_mut().retain(|(i, _)| *i != id)));
}

/// Nombre de gestionnaires actifs.
pub fn handler_count() -> usize {
    HANDLERS.with(|h| h.borrow().len())
}

/// Propose le retour aux gestionnaires, du plus récent au plus ancien ; `true` si l'un l'a
/// traité.
pub(crate) fn dispatch() -> bool {
    // Copie : un gestionnaire peut en ajouter ou en retirer (fermer un écran).
    let handlers: Vec<Handler> = HANDLERS.with(|h| h.borrow().iter().map(|(_, f)| f.clone()).collect());
    handlers.iter().rev().any(|f| batch(|| f()))
}

/// Oublie tous les gestionnaires (entre deux apps dans le même thread).
pub(crate) fn reset() {
    HANDLERS.with(|h| h.borrow_mut().clear());
}
