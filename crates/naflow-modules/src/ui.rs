//! Le retour sur le thread de l'interface, pour les réponses qui arrivent d'un autre thread
//! (demande de permission sur Android, plus tard réseau ou position) : voir
//! [ADR 0014](https://github.com/Quentindurant/Naflow/blob/main/docs/adr/0014-file-du-thread-de-l-interface.md).
//!
//! `naflow-modules` ne dépend pas du noyau : c'est la crate `naflow` qui installe, sur chaque
//! thread d'interface, le « messager » qui confie une tâche à la file du noyau. Un backend
//! le prend **sur le thread de l'interface**, au moment de l'appel, avec [`poster`], puis
//! l'utilise depuis le thread qui reçoit la réponse.

use std::cell::RefCell;
use std::sync::Arc;

/// Une tâche à exécuter sur le thread de l'interface.
pub type Task = Box<dyn FnOnce() + Send>;

/// Confie une tâche au thread de l'interface dont il a été pris.
pub type Poster = Arc<dyn Fn(Task) + Send + Sync>;

thread_local! {
    static POSTER: RefCell<Option<Poster>> = const { RefCell::new(None) };
}

/// Installe le messager du thread courant (appelé par `naflow` au démarrage de l'interface).
pub fn set_poster(poster: Poster) {
    POSTER.with(|p| *p.borrow_mut() = Some(poster));
}

/// Le messager du thread courant, s'il y en a un (`None` hors d'une app Naflow, par exemple
/// dans un test de `naflow-modules` seul).
pub fn poster() -> Option<Poster> {
    POSTER.with(|p| p.borrow().clone())
}
