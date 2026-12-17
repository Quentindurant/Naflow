//! Module `linking` (équivalent de `Linking.openURL` et `Linking.getInitialURL` d'Expo) :
//! ouvrir un lien dans l'app qui sait le traiter (navigateur, téléphone, messagerie, autre
//! app), et lire le lien qui a lancé l'app ([`initial_url`]).
//!
//! ```
//! use naflow_modules::{linking, mock::MockBackend};
//!
//! # let simule = MockBackend::new();
//! # let _garde = simule.install();
//! linking::open_url("https://naflow.dev/docs")?;
//! linking::open_url("mailto:contact@exemple.fr")?;
//! assert!(linking::open_url("javascript:alert(1)").is_err()); // refusé
//! # Ok::<(), naflow_modules::Error>(())
//! ```
//!
//! Les schémas qui donneraient accès au contenu de l'app ou exécuteraient du code
//! (`javascript:`, `file:`, `content:`, `intent:`, `data:`…) sont **refusés** avant d'atteindre
//! le système ([`Error::InvalidArgument`](crate::Error::InvalidArgument)). Les autres, y
//! compris les liens vers d'autres apps (`whatsapp://…`), sont confiés au système.
//!
//! | Plateforme | Ouverture |
//! |---|---|
//! | Android | `Intent.ACTION_VIEW` (JNI dans `naflow-android`) ; [`Error::NoHandler`](crate::Error::NoHandler) si aucune app ne sait l'ouvrir |
//! | iOS | pas encore branché : [`Error::Unsupported`](crate::Error::Unsupported) |
//! | bureau | `xdg-open` (Linux), `open` (macOS), `rundll32 url.dll` (Windows) |
//!
//! Le lien de lancement ([`initial_url`]) vient de l'intention de l'activité sur Android
//! (`getIntent().getDataString()`) ; une app le reçoit si son schéma est déclaré dans
//! `naflow.toml` (`[liens] schema = "monapp"`). Sur le bureau, il n'y en a pas (`None`).

use crate::{backend, Error, Result};

/// Schémas refusés : ils exécuteraient du code ou donneraient accès aux fichiers de l'app.
pub const REFUSED_SCHEMES: [&str; 10] =
    ["javascript", "vbscript", "data", "file", "content", "intent", "android-app", "about", "blob", "jar"];

/// Longueur maximale d'un lien (au-delà, il est refusé).
pub const MAX_URL_LEN: usize = 8 * 1024;

/// Vérifie un lien avant de le confier au système : schéma présent et bien formé
/// (`lettre (lettre | chiffre | + | - | .)*`), pas de schéma refusé, pas d'espace ni de
/// caractère de contrôle, longueur bornée. Renvoie le schéma, en minuscules.
pub fn check_url(url: &str) -> Result<String> {
    let invalid = |why: &str| Err(Error::InvalidArgument(format!("lien « {url} » refusé : {why}")));
    if url.is_empty() {
        return invalid("lien vide");
    }
    if url.len() > MAX_URL_LEN {
        return invalid("trop long");
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return invalid("espace ou caractère de contrôle");
    }
    let Some((scheme, rest)) = url.split_once(':') else {
        return invalid("pas de schéma (https:, mailto:, tel:…)");
    };
    let mut chars = scheme.chars();
    let well_formed = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if !well_formed {
        return invalid("schéma mal formé");
    }
    if rest.is_empty() {
        return invalid("rien après le schéma");
    }
    let scheme = scheme.to_ascii_lowercase();
    if REFUSED_SCHEMES.contains(&scheme.as_str()) {
        return invalid("schéma interdit");
    }
    Ok(scheme)
}

/// Ouvre `url` dans l'app du système qui sait la traiter. Le lien est d'abord vérifié
/// ([`check_url`]).
pub fn open_url(url: &str) -> Result<()> {
    check_url(url)?;
    backend().open_url(url)
}

/// Le lien qui a lancé l'app (`monapp://commande/42`, `https://monapp.fr/…`), ou `None` si
/// elle a été ouverte normalement. À lire au démarrage, pour afficher le bon écran.
pub fn initial_url() -> Result<Option<String>> {
    backend().initial_url()
}
