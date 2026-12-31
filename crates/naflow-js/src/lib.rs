//! # naflow-js
//!
//! Une app Naflow écrite en **TypeScript/JSX**, rendue par le **noyau Rust** : pas de
//! WebView, pas de DOM ([RFC 0004](https://github.com/Quentindurant/Naflow/blob/main/docs/rfc/0004-couche-typescript-multi-langage.md),
//! [ADR 0012](https://github.com/Quentindurant/Naflow/blob/main/docs/adr/0012-typescript-quickjs-reactivite-cote-js.md)).
//!
//! Le code de l'app est compilé en un seul fichier JavaScript (le *bundle*, produit par
//! `naflow` avec esbuild) et exécuté par **QuickJS**, embarqué dans l'app. Le paquet
//! `@naflow/ui` (dans `packages/naflow-ui`) y gère la réactivité et décrit l'interface ;
//! cette crate transforme la description en vrais éléments du noyau :
//!
//! ```text
//!  TypeScript/JSX ──esbuild──► bundle.js ──QuickJS──► description (JSON)
//!                                                        │
//!   cellules (valeurs réactives) ◄── écritures JS ──────┤
//!                                                        ▼
//!                                 éléments natifs : col, row, text, button… (Rust)
//! ```
//!
//! - Le JavaScript ne s'exécute **que quand un état change** (un tap, une saisie) : jamais
//!   à chaque image. Le rendu, la mise en page, les animations et le défilement restent
//!   entièrement en Rust.
//! - Une valeur qui change (texte, couleur, taille…) est une **cellule** : le JS y écrit la
//!   nouvelle valeur, et seul le nœud qui l'utilise est mis à jour.
//!
//! ```ignore
//! fn app() -> impl naflow::prelude::View {
//!     naflow_js::app(include_str!("bundle.js"))
//! }
//! naflow::main!(app, "Mon App");
//! ```
#![forbid(unsafe_code)]

mod build;
mod engine;
mod modules;

pub use build::color_from_str;

use naflow::core::view::AnyView;

/// L'interface décrite par un bundle JavaScript produit par `@naflow/ui` (fonction
/// `mount`). En cas d'erreur JavaScript, affiche un écran d'erreur lisible plutôt que de
/// fermer l'app. L'interface est placée dans la zone sûre : sur un téléphone, elle évite
/// l'encoche, la barre d'état et l'indicateur d'accueil (vu sur le simulateur iPhone,
/// B-107b) ; sur le bureau, les marges sont nulles.
pub fn app(bundle: &str) -> AnyView {
    let view = match engine::start(bundle) {
        Ok(desc) => build::view(&desc),
        Err(message) => {
            log::error!("naflow-js : {message}");
            build::error_view(&message)
        }
    };
    use naflow::prelude::View;
    naflow::core::safe_area::safe_area(view).any()
}

#[cfg(test)]
mod tests;
