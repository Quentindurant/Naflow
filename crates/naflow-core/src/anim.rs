//! Animations : ressorts physiques et interpolations, pilotés par l'horloge d'affichage.
//!
//! ```ignore
//! let ouvert = signal(false);
//! let largeur = animated(move || if ouvert.get() { 300.0 } else { 80.0 }, Transition::spring());
//! el().width(largeur) // s'anime tout seul à chaque changement de `ouvert`
//! ```

use crate::geom::{Color, Point};
use naflow_reactive::{batch, effect, on_cleanup, signal, untrack, Signal};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Transition {
    /// Ressort amorti (raideur, amortissement) : naturel et interruptible.
    Spring { stiffness: f32, damping: f32 },
    /// Interpolation à durée fixe (secondes) avec courbe « ease-out ».
    Ease { duration: f32 },
    /// Pas d'animation.
    Instant,
}

impl Transition {
    /// Ressort vif sans rebond visible (boutons, interrupteurs).
    pub fn spring() -> Self {
        Transition::Spring { stiffness: 500.0, damping: 38.0 }
    }
    /// Ressort qui rebondit un peu.
    pub fn bouncy() -> Self {
        Transition::Spring { stiffness: 300.0, damping: 14.0 }
    }
    pub fn ease(duration: f32) -> Self {
        Transition::Ease { duration }
    }
}

/// Une valeur interpolable.
pub trait Animatable: Copy + 'static {
    fn to_arr(self) -> [f32; 4];
    fn from_arr(a: [f32; 4]) -> Self;
}

impl Animatable for f32 {
    fn to_arr(self) -> [f32; 4] {
        [self, 0.0, 0.0, 0.0]
    }
    fn from_arr(a: [f32; 4]) -> Self {
        a[0]
    }
}

impl Animatable for Color {
    fn to_arr(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
    fn from_arr(a: [f32; 4]) -> Self {
        Color::rgba_f(a[0].clamp(0.0, 1.0), a[1].clamp(0.0, 1.0), a[2].clamp(0.0, 1.0), a[3].clamp(0.0, 1.0))
    }
}

impl Animatable for Point {
    fn to_arr(self) -> [f32; 4] {
        [self.x, self.y, 0.0, 0.0]
    }
    fn from_arr(a: [f32; 4]) -> Self {
        Point::new(a[0], a[1])
    }
}

struct AnimState {
    current: [f32; 4],
    velocity: [f32; 4],
    from: [f32; 4],
    target: [f32; 4],
    elapsed: f32,
    transition: Transition,
    active: bool,
    alive: bool,
    apply: Rc<dyn Fn([f32; 4])>,
}

thread_local! {
    static ANIMS: RefCell<Vec<Rc<RefCell<AnimState>>>> = const { RefCell::new(Vec::new()) };
    static LAST: Cell<Option<f64>> = const { Cell::new(None) };
}

/// Crée un signal qui suit `target()` en s'animant selon `transition`.
pub fn animated<T: Animatable>(target: impl Fn() -> T + 'static, transition: Transition) -> Signal<T> {
    let init = untrack(&target);
    let out = signal(init);
    let state = Rc::new(RefCell::new(AnimState {
        current: init.to_arr(),
        velocity: [0.0; 4],
        from: init.to_arr(),
        target: init.to_arr(),
        elapsed: 0.0,
        transition,
        active: false,
        alive: true,
        apply: Rc::new(move |a| out.set(T::from_arr(a))),
    }));
    ANIMS.with(|a| a.borrow_mut().push(state.clone()));
    let st = state.clone();
    effect(move || {
        let t = target().to_arr();
        let mut s = st.borrow_mut();
        if s.target != t {
            s.from = s.current;
            s.target = t;
            s.elapsed = 0.0;
            if s.transition == Transition::Instant {
                s.current = t;
                let apply = s.apply.clone();
                drop(s);
                apply(t);
            } else {
                s.active = true;
            }
        }
    });
    on_cleanup(move || state.borrow_mut().alive = false);
    out
}

/// Fonction qui applique une valeur animée (jusqu'à 4 composantes) à sa cible.
type ValueSetter = Rc<dyn Fn([f32; 4])>;

/// Avance toutes les animations jusqu'à l'instant `now` (secondes).
/// Renvoie `true` si au moins une animation est encore en cours.
pub fn tick(now: f64) -> bool {
    let last = LAST.with(|l| l.replace(Some(now)));
    let dt = last.map(|l| (now - l) as f32).unwrap_or(1.0 / 60.0).clamp(0.0, 1.0 / 20.0);
    let anims = ANIMS.with(|a| {
        let mut a = a.borrow_mut();
        a.retain(|s| s.borrow().alive);
        a.clone()
    });
    let mut updates: Vec<(ValueSetter, [f32; 4])> = Vec::new();
    let mut any = false;
    for a in anims {
        let mut s = a.borrow_mut();
        if !s.active {
            continue;
        }
        step(&mut s, dt);
        any |= s.active;
        updates.push((s.apply.clone(), s.current));
    }
    if !updates.is_empty() {
        batch(|| {
            for (apply, v) in updates {
                apply(v);
            }
        });
    }
    any
}

/// `true` si une animation est en cours.
pub fn is_animating() -> bool {
    ANIMS.with(|a| a.borrow().iter().any(|s| s.borrow().active))
}

/// Oublie l'horodatage précédent (après une pause de l'application par exemple).
pub fn reset_clock() {
    LAST.with(|l| l.set(None));
}

fn step(s: &mut AnimState, dt: f32) {
    match s.transition {
        Transition::Spring { stiffness, damping } => {
            // Euler semi-implicite en sous-pas fixes : stable et déterministe.
            let sub = 1.0 / 240.0;
            let mut remaining = dt;
            while remaining > 0.0 {
                let h = remaining.min(sub);
                for i in 0..4 {
                    let x = s.current[i] - s.target[i];
                    let a = -stiffness * x - damping * s.velocity[i];
                    s.velocity[i] += a * h;
                    s.current[i] += s.velocity[i] * h;
                }
                remaining -= h;
            }
            let settled = (0..4).all(|i| {
                let range = (s.target[i] - s.from[i]).abs().max(1.0);
                (s.current[i] - s.target[i]).abs() < 0.0005 * range && s.velocity[i].abs() < 0.01 * range
            });
            if settled {
                s.current = s.target;
                s.velocity = [0.0; 4];
                s.active = false;
            }
        }
        Transition::Ease { duration } => {
            s.elapsed += dt;
            let t = (s.elapsed / duration.max(0.001)).min(1.0);
            let e = 1.0 - (1.0 - t).powi(3); // ease-out cubique
            for i in 0..4 {
                s.current[i] = s.from[i] + (s.target[i] - s.from[i]) * e;
            }
            if t >= 1.0 {
                s.active = false;
            }
        }
        Transition::Instant => {
            s.current = s.target;
            s.active = false;
        }
    }
}
