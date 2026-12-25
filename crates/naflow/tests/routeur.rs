//! Routeur (B-076a, RFC 0006) : pile d'écrans, retour, état gardé, écran introuvable.
//! Chaque test tourne dans son propre thread, donc avec son propre arbre et son routeur.

use naflow::core::back::handler_count;
use naflow::headless::Headless;
use naflow::prelude::*;
use naflow::router::{back, depth, navigate, pathname, replace, reset, router, Routes};

/// Une liste, le détail d'un produit, et un compteur propre à la liste (gardé au retour).
fn boutique(detruits: Signal<u32>) -> impl View {
    let routes = Routes::new()
        .page("/", |_| {
            let vues = signal(0);
            col((
                text("Liste"),
                text(move || format!("Vues : {}", vues.get())),
                button("Voir 42").on_click(move || {
                    vues.update(|v| *v += 1);
                    navigate("/produits/42");
                }),
            ))
        })
        .page("/produits/[id]", move |p| {
            let id = p.get("id").unwrap_or("?").to_string();
            on_cleanup(move || detruits.update(|d| *d += 1));
            col((
                text(format!("Produit {id}")),
                button("Avis").on_click(move || navigate("/produits/42/avis")),
                button("Remplacer").on_click(|| replace("/produits/7")),
                button("Accueil").on_click(|| reset("/")),
            ))
        })
        .page("/produits/[id]/avis", |_| text("Les avis"));
    col((text(|| format!("Adresse : {} ({})", pathname(), depth())), router(routes).grow(1.0)))
}

#[test]
fn naviguer_puis_revenir_garde_l_ecran_precedent() {
    let detruits = signal(0);
    let mut h = Headless::new(move || boutique(detruits), 390, 844, 2.0).unwrap();
    assert!(h.has_text("Liste") && h.has_text("Adresse : / (1)"));
    assert_eq!(handler_count(), 0, "le premier écran ne retient pas le retour");

    h.tap_text("Voir 42");
    h.frame();
    assert!(h.has_text("Produit 42"), "paramètre [id] lu");
    assert!(!h.has_text("Liste"), "la liste est masquée, pas peinte");
    assert!(h.has_text("Adresse : /produits/42 (2)"));

    assert!(h.back(), "le retour ferme le détail");
    h.frame();
    assert!(h.has_text("Liste") && !h.has_text("Produit 42"));
    assert!(h.has_text("Vues : 1"), "l'état de la liste est gardé (écran non reconstruit)");
    assert!(h.has_text("Adresse : / (1)"));
    assert_eq!(detruits.get_untracked(), 1, "l'écran fermé est détruit avec sa portée");
    assert_eq!(handler_count(), 0, "son gestionnaire du retour aussi");

    assert!(!h.back(), "premier écran : le retour ferme l'app");
}

#[test]
fn remplacer_et_repartir_de_zero() {
    let detruits = signal(0);
    let mut h = Headless::new(move || boutique(detruits), 390, 844, 2.0).unwrap();
    h.tap_text("Voir 42");
    h.frame();
    h.tap_text("Avis");
    h.frame();
    assert!(h.has_text("Les avis") && h.has_text("Adresse : /produits/42/avis (3)"));
    assert!(back());
    h.frame();

    h.tap_text("Remplacer");
    h.frame();
    assert!(h.has_text("Produit 7") && h.has_text("Adresse : /produits/7 (2)"));
    assert_eq!(detruits.get_untracked(), 1, "le produit 42 a été remplacé");

    h.tap_text("Accueil");
    h.frame();
    assert!(h.has_text("Liste") && h.has_text("Adresse : / (1)"));
    assert!(h.has_text("Vues : 0"), "reset reconstruit tout, même le premier écran");
    assert_eq!(detruits.get_untracked(), 2);
    assert!(!h.back());
}

#[test]
fn le_gestionnaire_de_l_ecran_passe_avant_le_routeur() {
    // Un brouillon : le premier retour demande confirmation au lieu de fermer l'écran.
    // La liste enregistre aussi un gestionnaire : masquée, elle ne doit jamais le recevoir.
    let journal = signal(Vec::<&'static str>::new());
    let routes = Routes::new()
        .page("/", move |_| {
            on_back(move || {
                journal.update(|j| j.push("liste"));
                true
            });
            button("Écrire").on_click(|| navigate("/brouillon"))
        })
        .page("/brouillon", move |_| {
            let confirme = signal(false);
            on_back(move || {
                if confirme.get_untracked() {
                    return false; // au routeur : l'écran se ferme
                }
                confirme.set(true);
                journal.update(|j| j.push("brouillon"));
                true
            });
            text(move || if confirme.get() { "Quitter ?" } else { "Brouillon" }.to_string())
        });
    let mut h = Headless::new(move || router(routes.clone()), 390, 844, 2.0).unwrap();
    h.tap_text("Écrire");
    h.frame();
    assert!(h.back());
    h.frame();
    assert!(h.has_text("Quitter ?"), "l'écran a gardé la main");
    assert!(h.back());
    h.frame();
    assert!(h.has_text("Écrire"), "second retour : l'écran est fermé");
    assert_eq!(journal.get_untracked(), ["brouillon"], "le gestionnaire de la liste masquée n'a pas été appelé");
    assert!(h.back(), "sur la liste, son propre gestionnaire répond");
    assert_eq!(journal.get_untracked(), ["brouillon", "liste"]);
}

#[test]
fn adresse_inconnue_et_premier_ecran() {
    let mut h = Headless::new(
        || router(Routes::new().page("/", |_| button("Perdu").on_click(|| navigate("/nulle/part")))),
        390,
        844,
        2.0,
    )
    .unwrap();
    h.tap_text("Perdu");
    h.frame();
    assert!(h.has_text("Page introuvable") && h.has_text("/nulle/part"), "écran par défaut");
    assert!(h.back());

    let routes = Routes::new()
        .page("/reglages", |_| text("Réglages"))
        .not_found(|path| text(format!("Rien à {path}")))
        .initial("/reglages/");
    let mut h = Headless::new(move || router(routes.clone()), 390, 844, 2.0).unwrap();
    assert!(h.has_text("Réglages"), "premier écran choisi, / final ignoré");
    navigate("/x?y=1");
    h.frame();
    assert!(h.has_text("Rien à /x"), "écran introuvable personnalisé, requête retirée");
}

#[test]
fn sans_routeur_la_navigation_est_ignoree() {
    let mut h = Headless::new(|| text("Seul"), 390, 844, 2.0).unwrap();
    navigate("/ailleurs");
    assert!(!back());
    assert_eq!(pathname(), "");
    assert!(h.has_text("Seul"));
    h.frame();
}

#[test]
fn ouvrir_et_fermer_ne_fuit_pas() {
    let detruits = signal(0);
    let mut h = Headless::new(move || boutique(detruits), 390, 844, 2.0).unwrap();
    let mesure = || (naflow::reactive::debug_counts(), naflow::core::tree::with_tree(|t| t.nodes.len()));
    h.tap_text("Voir 42");
    h.frame();
    assert!(back());
    h.frame();
    let avant = mesure();
    for _ in 0..50 {
        navigate("/produits/42");
        navigate("/produits/42/avis");
        assert!(back() && back());
    }
    h.frame();
    assert_eq!(mesure(), avant, "signaux, effets, portées et nœuds revenus au même nombre");
    assert_eq!(detruits.get_untracked(), 51);
}
