//! Taille du texte choisie dans les réglages d'accessibilité du téléphone (B-031) : échelle
//! de police d'Android, Dynamic Type d'iOS. Chaque test tourne dans son propre thread, donc
//! avec son propre arbre d'interface.

use naflow::core::geom::Rect;
use naflow::headless::Headless;
use naflow::prelude::*;

/// Rectangle du texte à l'écran, en pixels logiques.
fn cadre(h: &Headless, texte: &str) -> Rect {
    h.app
        .with_tree(|t| {
            let id = t.find_text(texte)?;
            let r = t.nodes.get(id)?.painted;
            Some(Rect::new(r.x / t.scale, r.y / t.scale, r.w / t.scale, r.h / t.scale))
        })
        .unwrap_or_else(|| panic!("texte « {texte} » introuvable"))
}

/// Taille de police effective du texte (après le facteur d'accessibilité).
fn taille(h: &Headless, texte: &str) -> f32 {
    h.app
        .with_tree(|t| {
            let id = t.find_text(texte)?;
            match &t.nodes.get(id)?.kind {
                naflow::core::tree::Kind::Text(l) => l.resolved.map(|r| r.size),
                _ => None,
            }
        })
        .unwrap()
}

#[test]
fn le_texte_grandit_avec_le_reglage_du_systeme() {
    let mut h = Headless::new(
        || col((text("Normal"), text("Titre").font_size(24.0), text("Paragraphe un peu long qui passe à la ligne"))),
        200,
        800,
        2.0,
    )
    .unwrap();
    assert_eq!(taille(&h, "Normal"), 16.0);
    assert_eq!(taille(&h, "Titre"), 24.0);
    let normal = cadre(&h, "Normal");
    let titre = cadre(&h, "Titre");
    let paragraphe = cadre(&h, "Paragraphe un peu long qui passe à la ligne");

    // Réglage « grand » : 130 %.
    h.set_text_scale(1.3);
    assert!((taille(&h, "Normal") - 20.8).abs() < 0.01);
    assert!((taille(&h, "Titre") - 31.2).abs() < 0.01, "une taille explicite suit aussi le réglage");
    let normal_grand = cadre(&h, "Normal");
    assert!(normal_grand.h > normal.h * 1.2, "la ligne grandit : {} → {}", normal.h, normal_grand.h);
    assert!(cadre(&h, "Titre").y > titre.y, "la mise en page suit : le titre descend");
    let paragraphe_grand = cadre(&h, "Paragraphe un peu long qui passe à la ligne");
    assert!(paragraphe_grand.w <= 200.0 + 0.5, "le paragraphe reste dans l'écran : {}", paragraphe_grand.w);
    assert!(paragraphe_grand.h > paragraphe.h * 1.2, "plus de lignes, plus hautes");

    // Retour à la normale : tout revient exactement.
    h.set_text_scale(1.0);
    assert_eq!(cadre(&h, "Normal"), normal);
    assert_eq!(cadre(&h, "Titre"), titre);
}

#[test]
fn un_texte_cree_apres_le_reglage_le_respecte_aussi() {
    let visible = std::rc::Rc::new(std::cell::Cell::new(None::<Signal<bool>>));
    let v = visible.clone();
    let mut h = Headless::new(
        move || {
            let s = signal(false);
            v.set(Some(s));
            col((text("Toujours"), show(move || s.get(), || text("Plus tard"))))
        },
        390,
        844,
        3.0,
    )
    .unwrap();
    h.set_text_scale(2.0);
    visible.get().unwrap().set(true);
    h.frame();
    assert_eq!(taille(&h, "Plus tard"), 32.0);
}

#[test]
fn le_champ_de_saisie_suit_le_reglage() {
    let mut h = Headless::new(|| col(text_input(signal("Bonjour".to_string()))), 390, 844, 3.0).unwrap();
    let avant = h.app.with_tree(|t| {
        t.nodes
            .values()
            .find_map(|n| match &n.kind {
                naflow::core::tree::Kind::Input(i) => i.layout.resolved.map(|r| r.size),
                _ => None,
            })
            .unwrap()
    });
    h.set_text_scale(1.5);
    let apres = h.app.with_tree(|t| {
        t.nodes
            .values()
            .find_map(|n| match &n.kind {
                naflow::core::tree::Kind::Input(i) => i.layout.resolved.map(|r| r.size),
                _ => None,
            })
            .unwrap()
    });
    assert!((apres - avant * 1.5).abs() < 0.01, "{avant} → {apres}");
}

#[test]
fn les_valeurs_aberrantes_sont_bornees() {
    let mut h = Headless::new(|| text("Texte"), 390, 844, 3.0).unwrap();
    h.set_text_scale(100.0);
    assert_eq!(taille(&h, "Texte"), 16.0 * naflow::core::tree::TEXT_SCALE_MAX);
    h.set_text_scale(0.0);
    assert_eq!(taille(&h, "Texte"), 16.0 * naflow::core::tree::TEXT_SCALE_MIN);
    h.set_text_scale(f32::NAN);
    assert_eq!(taille(&h, "Texte"), 16.0);
}
