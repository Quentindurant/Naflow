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
