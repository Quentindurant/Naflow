//! # naflow-android
//!
//! Les API d'Android qui n'existent qu'en Java (presse-papiers, vibreur, liens…),
//! appelées par JNI pour les modules natifs de Naflow (`naflow-modules`).
//!
//! Tout le JNI des modules est ici, pour que `naflow-modules` garde
//! `#![forbid(unsafe_code)]`. Cette crate a **deux** blocs `unsafe`, chacun justifié par un
//! commentaire `SAFETY` ([ADR 0011](https://github.com/Quentindurant/Naflow/blob/main/docs/adr/0011-coque-web-android-dex-embarque.md)) :
//! l'emprunt de la référence de l'`Application` publiée par `android-activity`, et celui de
//! la référence de l'activité (fenêtre). Les réglages de la fenêtre passent par une petite
//! classe Java compilée en dex (`java/`), qui s'exécute sur le thread UI.
//!
//! Sur les autres plateformes, seul le suivi d'une demande de permission ([`suivi`], sans
//! JNI) est compilé, pour être testé.
#![deny(unsafe_code)]

pub mod suivi;

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
pub use android::*;
