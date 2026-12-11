//! Bouton retour d'Android (B-005) : gestionnaires `on_back`, ordre, fermeture par défaut.
//! Chaque test tourne dans son propre thread, donc avec son propre arbre d'interface.

use naflow::core::back::handler_count;
use naflow::headless::Headless;
use naflow::prelude::*;

/// Un écran de détail ouvert par-dessus la liste : le retour le ferme.
fn app_avec_detail() -> impl View {
    let detail = signal(false);
    col((
        text("Liste"),
        button("Ouvrir").on_click(move || detail.set(true)),
        show(
            move || detail.get(),
            move || {
                // Enregistré par l'écran de détail : disparaît avec lui.
                on_back(move || {
                    detail.set(false);
                    true
                });
                text("Détail")
            },
        ),
    ))
}

#[test]
fn sans_gestionnaire_le_retour_ferme_l_app() {
    let mut h = Headless::new(|| text("Accueil"), 390, 844, 2.0).unwrap();
    assert!(!h.back(), "personne ne traite le retour : l'app se ferme");
    // La demande de fermeture n'est donnée qu'une fois.
    assert!(!h.app.take_exit_request());
}

#[test]
fn le_retour_ferme_l_ecran_ouvert_puis_l_app() {
    let mut h = Headless::new(app_avec_detail, 390, 844, 2.0).unwrap();
    assert_eq!(handler_count(), 0);
    h.tap_text("Ouvrir");
    assert!(h.has_text("Détail"));
    assert_eq!(handler_count(), 1);

    assert!(h.back(), "le détail traite le retour");
    assert!(!h.has_text("Détail") && h.has_text("Liste"));
    assert_eq!(handler_count(), 0, "gestionnaire retiré avec l'écran");

    assert!(!h.back(), "plus rien à fermer : l'app se ferme");
}

#[test]
fn le_plus_recent_passe_en_premier_et_peut_laisser_la_main() {
    let journal = signal(Vec::<&'static str>::new());
    let mut h = Headless::new(
        move || {
            on_back(move || {
                journal.update(|j| j.push("ancien"));
                true
            });
            on_back(move || {
                journal.update(|j| j.push("récent"));
                false // pas pour moi
            });
            text("Accueil")
        },
        390,
        844,
        2.0,
    )
    .unwrap();
    assert!(h.back());
    assert_eq!(journal.get_untracked(), ["récent", "ancien"]);
}

#[test]
fn le_champ_de_saisie_perd_d_abord_le_focus() {
    let valeur = signal(String::new());
    let mut h = Headless::new(move || col((text("Nom"), text_input(valeur).label("nom"))), 390, 844, 2.0).unwrap();
    h.tap_label("nom");
    assert!(h.app.focused_input().is_some());
    assert!(h.back(), "le retour ferme d'abord la saisie");
    assert!(h.app.focused_input().is_none());
    assert!(!h.back(), "puis l'app");
}
