//! # naflow-android
//!
//! Les API d'Android qui n'existent qu'en Java (presse-papiers, et demain vibreur, liens…),
//! appelées par JNI pour les modules natifs de Naflow (`naflow-modules`).
//!
//! Tout le JNI des modules est ici, pour que `naflow-modules` garde
//! `#![forbid(unsafe_code)]`. Cette crate n'a **qu'un seul** bloc `unsafe`, justifié par un
//! commentaire `SAFETY` ([ADR 0011](https://github.com/Quentindurant/Naflow/blob/main/docs/adr/0011-coque-web-android-dex-embarque.md)) :
//! la lecture de la référence de l'`Application` publiée par `android-activity`.
//!
//! Sur les autres plateformes, la crate est vide.
#![deny(unsafe_code)]

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
pub use android::*;
