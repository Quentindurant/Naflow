//! Zone sûre (B-006) : marges simulées d'un téléphone (encoche, barres système).
//! Chaque test tourne dans son propre thread, donc avec son propre arbre d'interface.

use naflow::core::geom::Point;
use naflow::headless::Headless;
use naflow::prelude::*;

/// Coin haut gauche du texte à l'écran (pixels logiques).
fn position(h: &Headless, texte: &str) -> Point {
    h.app
        .with_tree(|t| {
            let id = t.find_text(texte)?;
            let r = t.nodes.get(id)?.painted;
            Some(Point::new(r.x / t.scale, r.y / t.scale))
        })
        .unwrap()
}

#[test]
fn le_contenu_evite_l_encoche_et_la_barre_de_navigation() {
    let mut h = Headless::new(|| safe_area(col((text("Titre"), spacer(), text("Bas")))), 390, 844, 3.0).unwrap();
    let titre_avant = position(&h, "Titre");
    let bas_avant = position(&h, "Bas");
    assert_eq!(titre_avant.y, 0.0, "sans marges, le titre touche le haut");

    // iPhone à encoche : 47 pt en haut, 34 pt en bas.
    h.set_safe_area(Insets { top: 47.0, bottom: 34.0, ..Default::default() });
    assert_eq!(position(&h, "Titre").y, 47.0, "le titre passe sous l'encoche");
    assert!((bas_avant.y - position(&h, "Bas").y - 34.0).abs() < 0.01, "le bas remonte au-dessus de la barre");

    // Rotation : l'encoche passe sur le côté.
    h.set_safe_area(Insets { left: 47.0, right: 47.0, bottom: 21.0, ..Default::default() });
    let titre = position(&h, "Titre");
    assert_eq!((titre.x, titre.y), (47.0, 0.0));
}

#[test]
fn les_marges_se_lisent_dans_un_signal() {
    let mut h = Headless::new(|| text(move || format!("Haut : {}", insets().top)), 390, 844, 3.0).unwrap();
    assert!(h.has_text("Haut : 0"));
    h.set_safe_area(Insets::all(24.0));
    assert!(h.has_text("Haut : 24"), "le texte suit les marges");
}

#[test]
fn marges_tirees_du_rectangle_de_contenu_d_android() {
    // Écran 1080 × 2400 px à densité 2,75 : barre d'état de 132 px, navigation de 66 px.
    let i = Insets::from_content_rect((0, 132, 1080, 2400 - 66), 1080, 2400, 2.75);
    assert_eq!(i, Insets { top: 48.0, right: 0.0, bottom: 24.0, left: 0.0 });
    // Rectangle aberrant (plus grand que la fenêtre) : pas de marge négative.
    assert_eq!(Insets::from_content_rect((-5, -5, 2000, 3000), 1080, 2400, 2.0), Insets::default());
}

#[test]
fn marges_tirees_des_cadres_d_ios() {
    // iPhone à densité 3, écran 1179 × 2556 px. En portrait : encoche de 59 pt (177 px) en
    // haut, barre d'accueil de 34 pt (102 px) en bas.
    let portrait = Insets::from_frames((0, 0, 1179, 2556), (0, 177, 1179, 2556 - 177 - 102), 3.0);
    assert_eq!(portrait, Insets { top: 59.0, right: 0.0, bottom: 34.0, left: 0.0 });
    // En paysage : 59 pt de chaque côté, 21 pt en bas.
    let paysage = Insets::from_frames((0, 0, 2556, 1179), (177, 0, 2556 - 354, 1179 - 63), 3.0);
    assert_eq!(paysage, Insets { top: 0.0, right: 59.0, bottom: 21.0, left: 59.0 });
    // Fenêtre qui ne commence pas à l'origine de l'écran (iPad en partage d'écran).
    let decalee = Insets::from_frames((500, 0, 1000, 2000), (500, 60, 1000, 1900), 2.0);
    assert_eq!(decalee, Insets { top: 30.0, right: 0.0, bottom: 20.0, left: 0.0 });
    // Zone sûre aberrante (débordant la fenêtre) : pas de marge négative.
    assert_eq!(Insets::from_frames((0, 0, 100, 100), (-10, -10, 200, 200), 1.0), Insets::default());
}
