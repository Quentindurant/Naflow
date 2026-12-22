//! Revenir sur le thread de l'interface depuis un autre thread ([ADR 0014](https://github.com/Quentindurant/Naflow/blob/main/docs/adr/0014-file-du-thread-de-l-interface.md)).
//!
//! L'arbre, les signaux et le moteur JavaScript appartiennent au thread de l'interface. Une
//! réponse qui arrive ailleurs (thread Java d'Android, thread d'arrière-plan) y est donc
//! **confiée** : [`UiHandle::post`] la met dans la file de ce thread, et elle s'exécute au
//! début de la frame suivante ([`crate::app::App::frame`]). La boucle d'événements est
//! réveillée par le réveil que la coque installe ([`set_waker`]).
//!
//! Chaque thread d'interface a sa propre file : deux tests headless, chacun sur son thread,
//! ne mélangent jamais leurs tâches.
//!
//! ```
//! use naflow_core::ui;
//!
//! let interface = ui::handle(); // pris sur le thread de l'interface
//! std::thread::spawn(move || interface.post(|| println!("de retour sur l'interface")))
//!     .join()
//!     .unwrap();
//! assert_eq!(ui::run_pending(), 1);
//! ```

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

/// Une tâche à exécuter sur le thread de l'interface.
pub type Task = Box<dyn FnOnce() + Send>;

type Waker = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Queue {
    tasks: Mutex<VecDeque<Task>>,
    waker: Mutex<Option<Waker>>,
}

thread_local! {
    static CURRENT: Arc<Queue> = Arc::new(Queue::default());
}

/// La file du thread de l'interface, utilisable depuis n'importe quel thread.
#[derive(Clone)]
pub struct UiHandle(Arc<Queue>);

impl UiHandle {
    /// Confie `task` au thread de l'interface : elle s'exécutera au début de sa prochaine
    /// frame, et la boucle d'événements est réveillée si elle attendait.
    pub fn post(&self, task: impl FnOnce() + Send + 'static) {
        self.0.tasks.lock().unwrap_or_else(PoisonError::into_inner).push_back(Box::new(task));
        let waker = self.0.waker.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some(wake) = waker {
            wake();
        }
    }
}

impl std::fmt::Debug for UiHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UiHandle")
    }
}

/// La file du thread courant, à prendre **sur le thread de l'interface** puis à donner au
/// code qui répondra d'ailleurs.
pub fn handle() -> UiHandle {
    UiHandle(CURRENT.with(Arc::clone))
}

/// Installe le réveil de la boucle d'événements du thread courant : appelé (depuis le thread
/// qui poste) après chaque [`UiHandle::post`]. La coque y envoie un événement à winit.
pub fn set_waker(wake: impl Fn() + Send + Sync + 'static) {
    CURRENT.with(|q| *q.waker.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(wake)));
}

/// `true` si des tâches attendent sur le thread courant.
pub fn has_pending() -> bool {
    CURRENT.with(|q| !q.tasks.lock().unwrap_or_else(PoisonError::into_inner).is_empty())
}

/// Exécute les tâches en attente sur le thread courant, dans l'ordre où elles ont été
/// confiées ; renvoie leur nombre. Une tâche peut en confier d'autres : elles s'exécutent
/// aussi. Le verrou est relâché pendant chaque tâche.
pub fn run_pending() -> usize {
    let queue = CURRENT.with(Arc::clone);
    let mut count = 0;
    loop {
        let task = queue.tasks.lock().unwrap_or_else(PoisonError::into_inner).pop_front();
        let Some(task) = task else { return count };
        task();
        count += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn une_tache_postee_ailleurs_s_execute_sur_le_thread_de_l_interface() {
        let interface = std::thread::current().id();
        let reveils = Arc::new(AtomicUsize::new(0));
        let compteur = Arc::clone(&reveils);
        set_waker(move || {
            compteur.fetch_add(1, Ordering::SeqCst);
        });
        let ou = Arc::new(Mutex::new(Vec::new()));
        let (h, o) = (handle(), Arc::clone(&ou));
        std::thread::spawn(move || {
            for i in 0..3 {
                let o = Arc::clone(&o);
                h.post(move || o.lock().unwrap().push((i, std::thread::current().id())));
            }
        })
        .join()
        .unwrap();
        assert_eq!(reveils.load(Ordering::SeqCst), 3, "un réveil par tâche");
        assert!(has_pending());
        assert!(ou.lock().unwrap().is_empty(), "rien ne s'exécute avant la frame");
        assert_eq!(run_pending(), 3);
        let faites = ou.lock().unwrap().clone();
        assert_eq!(faites.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 1, 2], "dans l'ordre");
        assert!(faites.iter().all(|(_, t)| *t == interface), "sur le thread de l'interface");
        assert!(!has_pending());
        assert_eq!(run_pending(), 0);
    }

    #[test]
    fn une_tache_peut_en_poster_une_autre() {
        let h = handle();
        let fait = Arc::new(AtomicUsize::new(0));
        let f = Arc::clone(&fait);
        h.post(move || {
            let f2 = Arc::clone(&f);
            handle().post(move || {
                f2.fetch_add(10, Ordering::SeqCst);
            });
            f.fetch_add(1, Ordering::SeqCst);
        });
        assert_eq!(run_pending(), 2);
        assert_eq!(fait.load(Ordering::SeqCst), 11);
    }

    #[test]
    fn chaque_thread_a_sa_file() {
        let h = handle();
        std::thread::spawn(|| {
            // Une autre « interface » : sa file est vide, celle du test n'est pas vidée ici.
            handle().post(|| {});
            assert_eq!(run_pending(), 1);
        })
        .join()
        .unwrap();
        h.post(|| {});
        let autre = std::thread::spawn(run_pending).join().unwrap();
        assert_eq!(autre, 0, "la tâche du test ne part pas sur un autre thread");
        assert_eq!(run_pending(), 1);
    }
}
