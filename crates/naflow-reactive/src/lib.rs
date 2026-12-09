//! # naflow-reactive
//!
//! Moteur réactif à grain fin, inspiré de SolidJS / Leptos.
//!
//! - [`signal`] : une valeur observable (`Copy`, se passe partout sans `clone`).
//! - [`effect`] : une fonction ré-exécutée automatiquement quand un signal lu change.
//! - [`memo`] : une valeur dérivée, recalculée seulement si ses dépendances changent,
//!   et qui ne notifie ses abonnés que si le résultat est différent.
//! - [`batch`] : regroupe plusieurs écritures en une seule vague de mises à jour.
//!
//! Chaque effet possède un « propriétaire » : tout ce qui est créé pendant son
//! exécution (signaux, effets enfants, callbacks [`on_cleanup`]) est libéré
//! automatiquement quand l'effet est ré-exécuté ou détruit. Pas de fuite mémoire,
//! pas de ramasse-miettes.
//!
//! Le runtime est mono-thread (thread UI), comme sur iOS et Android.
#![forbid(unsafe_code)]

use slotmap::{new_key_type, SlotMap};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::rc::Rc;

new_key_type! {
    struct SignalId;
    struct EffectId;
    struct OwnerId;
}

struct SignalSlot {
    value: Rc<RefCell<dyn Any>>,
    subscribers: Vec<EffectId>,
}

struct EffectSlot {
    f: Rc<RefCell<dyn FnMut()>>,
    deps: Vec<SignalId>,
    /// Propriétaire des ressources créées pendant la dernière exécution.
    owner: OwnerId,
    seq: u64,
}

#[derive(Default)]
struct OwnerSlot {
    parent: Option<OwnerId>,
    children: Vec<OwnerId>,
    signals: Vec<SignalId>,
    effects: Vec<EffectId>,
    cleanups: Vec<Box<dyn FnOnce()>>,
}

#[derive(Default)]
struct Runtime {
    signals: RefCell<SlotMap<SignalId, SignalSlot>>,
    effects: RefCell<SlotMap<EffectId, EffectSlot>>,
    owners: RefCell<SlotMap<OwnerId, OwnerSlot>>,
    observer: Cell<Option<EffectId>>,
    owner: Cell<Option<OwnerId>>,
    batch_depth: Cell<u32>,
    flushing: Cell<bool>,
    pending: RefCell<Vec<EffectId>>,
    seq: Cell<u64>,
}

thread_local! {
    static RT: Runtime = Runtime::default();
}

fn with_rt<R>(f: impl FnOnce(&Runtime) -> R) -> R {
    RT.with(f)
}

impl Runtime {
    fn new_owner(&self, parent: Option<OwnerId>) -> OwnerId {
        let id = self.owners.borrow_mut().insert(OwnerSlot { parent, ..Default::default() });
        if let Some(p) = parent {
            if let Some(slot) = self.owners.borrow_mut().get_mut(p) {
                slot.children.push(id);
            }
        }
        id
    }

    /// Libère tout ce que possède `owner` (récursivement) sans supprimer l'owner lui-même.
    fn clean_owner(&self, owner: OwnerId) {
        let (children, signals, effects, cleanups) = {
            let mut owners = self.owners.borrow_mut();
            let Some(slot) = owners.get_mut(owner) else { return };
            (
                std::mem::take(&mut slot.children),
                std::mem::take(&mut slot.signals),
                std::mem::take(&mut slot.effects),
                std::mem::take(&mut slot.cleanups),
            )
        };
        // Les cleanups d'abord (dans l'ordre inverse de création), pendant que tout existe encore.
        for c in cleanups.into_iter().rev() {
            c();
        }
        for child in children {
            self.dispose_owner(child);
        }
        for e in effects {
            self.dispose_effect(e);
        }
        let mut sigs = self.signals.borrow_mut();
        for s in signals {
            sigs.remove(s);
        }
    }

    fn dispose_owner(&self, owner: OwnerId) {
        self.clean_owner(owner);
        let parent = self.owners.borrow_mut().remove(owner).and_then(|o| o.parent);
        if let Some(p) = parent {
            if let Some(slot) = self.owners.borrow_mut().get_mut(p) {
                slot.children.retain(|c| *c != owner);
            }
        }
    }

    fn dispose_effect(&self, id: EffectId) {
        let removed = self.effects.borrow_mut().remove(id);
        if let Some(slot) = removed {
            self.unsubscribe(id, &slot.deps);
            self.dispose_owner(slot.owner);
        }
    }

    fn unsubscribe(&self, effect: EffectId, deps: &[SignalId]) {
        let mut sigs = self.signals.borrow_mut();
        for d in deps {
            if let Some(s) = sigs.get_mut(*d) {
                s.subscribers.retain(|e| *e != effect);
            }
        }
    }

    fn track(&self, signal: SignalId) {
        if let Some(obs) = self.observer.get() {
            let mut effects = self.effects.borrow_mut();
            if let Some(e) = effects.get_mut(obs) {
                if !e.deps.contains(&signal) {
                    e.deps.push(signal);
                    drop(effects);
                    if let Some(s) = self.signals.borrow_mut().get_mut(signal) {
                        s.subscribers.push(obs);
                    }
                }
            }
        }
    }

    fn notify(&self, signal: SignalId) {
        let subs = match self.signals.borrow().get(signal) {
            Some(s) => s.subscribers.clone(),
            None => return,
        };
        {
            let mut pending = self.pending.borrow_mut();
            for e in subs {
                if !pending.contains(&e) {
                    pending.push(e);
                }
            }
        }
        if self.batch_depth.get() == 0 {
            self.flush();
        }
    }

    fn flush(&self) {
        if self.flushing.get() {
            return;
        }
        self.flushing.set(true);
        let mut guard = 0u32;
        loop {
            let next = {
                let mut pending = self.pending.borrow_mut();
                if pending.is_empty() {
                    break;
                }
                // Les effets les plus anciens (parents) d'abord : un parent qui se ré-exécute
                // détruit ses enfants, qui n'auront donc pas besoin de tourner.
                let effects = self.effects.borrow();
                pending.retain(|e| effects.contains_key(*e));
                if pending.is_empty() {
                    break;
                }
                let (idx, _) = pending
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, e)| effects[**e].seq)
                    .unwrap();
                pending.swap_remove(idx)
            };
            self.run_effect(next);
            guard += 1;
            if guard > 100_000 {
                eprintln!("[naflow-reactive] boucle d'effets infinie détectée, arrêt du flush");
                self.pending.borrow_mut().clear();
                break;
            }
        }
        self.flushing.set(false);
    }

    fn run_effect(&self, id: EffectId) {
        let (f, owner, deps) = {
            let mut effects = self.effects.borrow_mut();
            let Some(e) = effects.get_mut(id) else { return };
            (e.f.clone(), e.owner, std::mem::take(&mut e.deps))
        };
        self.unsubscribe(id, &deps);
        self.clean_owner(owner);

        let prev_obs = self.observer.replace(Some(id));
        let prev_owner = self.owner.replace(Some(owner));
        // Un effet peut se déclencher lui-même (écriture d'un signal qu'il lit) :
        // on évite la double emprunt en ignorant la ré-entrance.
        if let Ok(mut f) = f.try_borrow_mut() {
            f();
        }
        self.observer.set(prev_obs);
        self.owner.set(prev_owner);
    }
}

// ---------------------------------------------------------------------------
// Signal
// ---------------------------------------------------------------------------

/// Une valeur réactive. `Copy` : on la capture dans autant de closures que l'on veut.
pub struct Signal<T> {
    id: SignalId,
    _t: PhantomData<fn() -> T>,
}

impl<T> Clone for Signal<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Signal<T> {}

impl<T> std::fmt::Debug for Signal<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Signal({:?})", self.id)
    }
}

impl<T> PartialEq for Signal<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

/// Crée un signal possédé par le propriétaire courant.
pub fn signal<T: 'static>(value: T) -> Signal<T> {
    with_rt(|rt| {
        let id = rt.signals.borrow_mut().insert(SignalSlot {
            value: Rc::new(RefCell::new(value)),
            subscribers: Vec::new(),
        });
        if let Some(owner) = rt.owner.get() {
            if let Some(o) = rt.owners.borrow_mut().get_mut(owner) {
                o.signals.push(id);
            }
        }
        Signal { id, _t: PhantomData }
    })
}

impl<T: 'static> Signal<T> {
    fn cell(&self) -> Option<Rc<RefCell<dyn Any>>> {
        with_rt(|rt| rt.signals.borrow().get(self.id).map(|s| s.value.clone()))
    }

    /// `true` si le signal existe encore (son propriétaire n'a pas été détruit).
    pub fn is_alive(&self) -> bool {
        with_rt(|rt| rt.signals.borrow().contains_key(self.id))
    }

    /// Lit la valeur par référence et s'abonne aux changements.
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        with_rt(|rt| rt.track(self.id));
        self.with_untracked(f)
    }

    /// Lit la valeur sans s'abonner.
    pub fn with_untracked<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        let cell = self
            .cell()
            .expect("naflow: lecture d'un signal détruit (sa vue a été retirée)");
        let b = cell.borrow();
        f(b.downcast_ref::<T>().expect("type de signal"))
    }

    /// Comme [`Signal::with`] mais renvoie `None` si le signal a été détruit.
    pub fn try_with<R>(&self, f: impl FnOnce(&T) -> R) -> Option<R> {
        let cell = self.cell()?;
        with_rt(|rt| rt.track(self.id));
        let b = cell.borrow();
        Some(f(b.downcast_ref::<T>()?))
    }

    /// Modifie la valeur en place puis notifie les abonnés.
    pub fn update(&self, f: impl FnOnce(&mut T)) {
        let Some(cell) = self.cell() else { return };
        {
            let mut b = cell.borrow_mut();
            f(b.downcast_mut::<T>().expect("type de signal"));
        }
        with_rt(|rt| rt.notify(self.id));
    }

    /// Remplace la valeur puis notifie les abonnés.
    pub fn set(&self, value: T) {
        self.update(|v| *v = value);
    }

    /// Remplace la valeur sans notifier personne.
    pub fn set_untracked(&self, value: T) {
        if let Some(cell) = self.cell() {
            *cell.borrow_mut().downcast_mut::<T>().expect("type de signal") = value;
        }
    }

    /// Remplace la valeur seulement si elle est différente (évite des mises à jour inutiles).
    pub fn set_if_changed(&self, value: T)
    where
        T: PartialEq,
    {
        let changed = self.with_untracked(|v| *v != value);
        if changed {
            self.set(value);
        }
    }
}

impl<T: Clone + 'static> Signal<T> {
    /// Renvoie une copie de la valeur et s'abonne aux changements.
    pub fn get(&self) -> T {
        self.with(|v| v.clone())
    }

    /// Renvoie une copie de la valeur sans s'abonner.
    pub fn get_untracked(&self) -> T {
        self.with_untracked(|v| v.clone())
    }
}

// ---------------------------------------------------------------------------
// Effets, mémos, batch, propriétaires
// ---------------------------------------------------------------------------

/// Exécute `f` immédiatement, puis à chaque changement d'un signal lu pendant son exécution.
pub fn effect(f: impl FnMut() + 'static) {
    with_rt(|rt| {
        let parent = rt.owner.get();
        let owner = rt.new_owner(parent);
        let seq = rt.seq.get() + 1;
        rt.seq.set(seq);
        let id = rt.effects.borrow_mut().insert(EffectSlot {
            f: Rc::new(RefCell::new(f)),
            deps: Vec::new(),
            owner,
            seq,
        });
        if let Some(p) = parent {
            if let Some(o) = rt.owners.borrow_mut().get_mut(p) {
                o.effects.push(id);
            }
        }
        rt.run_effect(id);
    });
}

/// Une valeur dérivée et mise en cache.
pub struct Memo<T> {
    inner: Signal<Option<T>>,
}

impl<T> Clone for Memo<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Memo<T> {}

/// Crée une valeur dérivée. Les abonnés ne sont notifiés que si le résultat change.
pub fn memo<T: PartialEq + 'static>(f: impl Fn() -> T + 'static) -> Memo<T> {
    let inner: Signal<Option<T>> = signal(None);
    effect(move || {
        let v = f();
        let changed = inner.with_untracked(|old| old.as_ref() != Some(&v));
        if changed {
            inner.set(Some(v));
        }
    });
    Memo { inner }
}

impl<T: 'static> Memo<T> {
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.inner.with(|v| f(v.as_ref().expect("memo initialisé")))
    }
    pub fn with_untracked<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.inner.with_untracked(|v| f(v.as_ref().expect("memo initialisé")))
    }
}

impl<T: Clone + 'static> Memo<T> {
    pub fn get(&self) -> T {
        self.with(|v| v.clone())
    }
    pub fn get_untracked(&self) -> T {
        self.with_untracked(|v| v.clone())
    }
}

/// Regroupe plusieurs écritures : les effets ne s'exécutent qu'une fois à la fin.
pub fn batch<R>(f: impl FnOnce() -> R) -> R {
    with_rt(|rt| rt.batch_depth.set(rt.batch_depth.get() + 1));
    let r = f();
    with_rt(|rt| {
        rt.batch_depth.set(rt.batch_depth.get() - 1);
        if rt.batch_depth.get() == 0 {
            rt.flush();
        }
    });
    r
}

/// Exécute `f` sans enregistrer de dépendances.
pub fn untrack<R>(f: impl FnOnce() -> R) -> R {
    let prev = with_rt(|rt| rt.observer.replace(None));
    let r = f();
    with_rt(|rt| rt.observer.set(prev));
    r
}

/// Enregistre une fonction appelée quand le propriétaire courant est nettoyé.
pub fn on_cleanup(f: impl FnOnce() + 'static) {
    with_rt(|rt| {
        if let Some(owner) = rt.owner.get() {
            if let Some(o) = rt.owners.borrow_mut().get_mut(owner) {
                o.cleanups.push(Box::new(f));
            }
        }
    });
}

/// Une portée racine : tout ce qui y est créé est libéré par [`Owner::dispose`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Owner(OwnerId);

/// Crée une portée racine indépendante et exécute `f` dedans.
pub fn create_root<R>(f: impl FnOnce() -> R) -> (R, Owner) {
    let owner = with_rt(|rt| rt.new_owner(None));
    let prev = with_rt(|rt| rt.owner.replace(Some(owner)));
    let prev_obs = with_rt(|rt| rt.observer.replace(None));
    let r = f();
    with_rt(|rt| {
        rt.owner.set(prev);
        rt.observer.set(prev_obs);
    });
    (r, Owner(owner))
}

/// Crée une portée enfant de la portée courante (libérée avec elle, ou manuellement).
pub fn create_child_scope<R>(f: impl FnOnce() -> R) -> (R, Owner) {
    let owner = with_rt(|rt| rt.new_owner(rt.owner.get()));
    let prev = with_rt(|rt| rt.owner.replace(Some(owner)));
    let prev_obs = with_rt(|rt| rt.observer.replace(None));
    let r = f();
    with_rt(|rt| {
        rt.owner.set(prev);
        rt.observer.set(prev_obs);
    });
    (r, Owner(owner))
}

impl Owner {
    /// Libère tous les signaux, effets et ressources de cette portée.
    pub fn dispose(self) {
        with_rt(|rt| rt.dispose_owner(self.0));
    }

    /// Exécute `f` avec cette portée comme propriétaire courant.
    pub fn run_in<R>(&self, f: impl FnOnce() -> R) -> R {
        let prev = with_rt(|rt| rt.owner.replace(Some(self.0)));
        let r = f();
        with_rt(|rt| rt.owner.set(prev));
        r
    }
}

/// Statistiques du runtime (pour les tests et le débogage des fuites).
pub fn debug_counts() -> (usize, usize, usize) {
    with_rt(|rt| {
        (
            rt.signals.borrow().len(),
            rt.effects.borrow().len(),
            rt.owners.borrow().len(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_reruns_on_change() {
        let count = signal(0);
        let seen = Rc::new(RefCell::new(Vec::new()));
        let s = seen.clone();
        effect(move || s.borrow_mut().push(count.get()));
        count.set(1);
        count.update(|c| *c += 1);
        assert_eq!(*seen.borrow(), vec![0, 1, 2]);
    }

    #[test]
    fn batch_runs_once() {
        let a = signal(1);
        let b = signal(2);
        let runs = Rc::new(Cell::new(0));
        let r = runs.clone();
        effect(move || {
            let _ = a.get() + b.get();
            r.set(r.get() + 1);
        });
        batch(|| {
            a.set(10);
            b.set(20);
        });
        assert_eq!(runs.get(), 2);
    }

    #[test]
    fn memo_only_notifies_on_change() {
        let n = signal(1);
        let parity = memo(move || n.get() % 2);
        let runs = Rc::new(Cell::new(0));
        let r = runs.clone();
        effect(move || {
            let _ = parity.get();
            r.set(r.get() + 1);
        });
        n.set(3); // parité inchangée
        n.set(5);
        assert_eq!(runs.get(), 1);
        n.set(4);
        assert_eq!(runs.get(), 2);
    }

    #[test]
    fn nested_effects_are_disposed_on_rerun() {
        let outer = signal(0);
        let inner = signal(0);
        let inner_runs = Rc::new(Cell::new(0));
        let ir = inner_runs.clone();
        effect(move || {
            let _ = outer.get();
            let ir = ir.clone();
            effect(move || {
                let _ = inner.get();
                ir.set(ir.get() + 1);
            });
        });
        assert_eq!(inner_runs.get(), 1);
        outer.set(1); // recrée l'effet interne (l'ancien est détruit)
        assert_eq!(inner_runs.get(), 2);
        inner.set(1); // un seul effet interne vivant
        assert_eq!(inner_runs.get(), 3);
    }

    #[test]
    fn root_dispose_frees_everything() {
        let before = debug_counts();
        let ((), owner) = create_root(|| {
            let s = signal(1);
            effect(move || {
                let _ = s.get();
            });
            let _m = memo(move || s.get() * 2);
        });
        owner.dispose();
        assert_eq!(debug_counts(), before);
    }

    #[test]
    fn cleanup_called() {
        let called = Rc::new(Cell::new(false));
        let c = called.clone();
        let ((), owner) = create_root(move || on_cleanup(move || c.set(true)));
        assert!(!called.get());
        owner.dispose();
        assert!(called.get());
    }
}
