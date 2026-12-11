//! Propriétés statiques ou réactives.
//!
//! Toute propriété d'un élément accepte soit une valeur, soit une closure :
//! ```ignore
//! text("Bonjour").color(Color::WHITE)                         // statique
//! text("Bonjour").color(move || if on.get() { RED } else { BLUE }) // réactive
//! ```
//! Une propriété réactive est liée par un effet : seule cette propriété de ce nœud
//! est mise à jour quand ses signaux changent. Aucun diff d'arbre virtuel.

use crate::geom::{Color, Point};
use naflow_reactive::{effect, Memo, Signal};
use std::rc::Rc;

pub enum Prop<T> {
    Static(T),
    Dyn(Rc<dyn Fn() -> T>),
}

impl<T: 'static> Prop<T> {
    /// Applique la valeur maintenant, puis à chaque changement si elle est réactive.
    pub fn bind(self, apply: impl Fn(T) + 'static) {
        match self {
            Prop::Static(v) => apply(v),
            Prop::Dyn(f) => effect(move || apply(f())),
        }
    }

    pub fn get(&self) -> T
    where
        T: Clone,
    {
        match self {
            Prop::Static(v) => v.clone(),
            Prop::Dyn(f) => f(),
        }
    }
}

pub trait IntoProp<T> {
    fn into_prop(self) -> Prop<T>;
}

impl<T, F: Fn() -> T + 'static> IntoProp<T> for F {
    fn into_prop(self) -> Prop<T> {
        Prop::Dyn(Rc::new(self))
    }
}

/// Une propriété déjà construite (utile quand elle est choisie à l'exécution, par exemple
/// depuis une description venue de JavaScript).
impl<T> IntoProp<T> for Prop<T> {
    fn into_prop(self) -> Prop<T> {
        self
    }
}

impl<T: Clone + 'static> IntoProp<T> for Signal<T> {
    fn into_prop(self) -> Prop<T> {
        Prop::Dyn(Rc::new(move || self.get()))
    }
}

impl<T: Clone + 'static> IntoProp<T> for Memo<T> {
    fn into_prop(self) -> Prop<T> {
        Prop::Dyn(Rc::new(move || self.get()))
    }
}

macro_rules! static_prop {
    ($($t:ty),*) => {$(
        impl IntoProp<$t> for $t {
            fn into_prop(self) -> Prop<$t> { Prop::Static(self) }
        }
    )*};
}
static_prop!(f32, bool, Color, Point, String, usize);

impl IntoProp<f32> for i32 {
    fn into_prop(self) -> Prop<f32> {
        Prop::Static(self as f32)
    }
}

impl IntoProp<f32> for f64 {
    fn into_prop(self) -> Prop<f32> {
        Prop::Static(self as f32)
    }
}

impl IntoProp<String> for &str {
    fn into_prop(self) -> Prop<String> {
        Prop::Static(self.to_string())
    }
}

impl IntoProp<String> for &String {
    fn into_prop(self) -> Prop<String> {
        Prop::Static(self.clone())
    }
}
