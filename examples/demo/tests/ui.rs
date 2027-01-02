//! Tests d'interface de bout en bout : de vrais gestes simulés sur l'application de démo.
//! Chaque test tourne dans son propre thread, donc avec son propre arbre d'interface.

use naflow::core::event::Key;
use naflow::core::geom::Point;
use naflow::headless::Headless;

fn demo() -> Headless {
    Headless::new(naflow_demo::app, 390, 844, 2.0).expect("headless")
}

#[test]
fn compteur_reagit_aux_taps() {
    let mut h = demo();
    assert!(h.has_text("0"));
    assert!(h.has_text("Touchez + pour commencer"));
    for _ in 0..3 {
        h.tap_label("plus");
    }
    assert!(h.has_text("3"), "le compteur doit afficher 3");
    assert!(h.has_text("3 appuis"));
    h.tap_label("moins");
    h.tap_label("moins");
    h.tap_label("moins");
    h.tap_label("moins");
    assert!(h.has_text("-1"));
    assert!(h.has_text("-1 appui"));
}

#[test]
fn navigation_entre_onglets_sans_fuite() {
    let mut h = demo();
    h.settle(1.0);
    let baseline = naflow::reactive::debug_counts();
    let nodes0 = h.app.with_tree(|t| t.nodes.len());
    for _ in 0..20 {
        h.tap_label("Tâches");
        h.tap_label("Liste");
        h.tap_label("Accueil");
    }
    h.settle(1.0);
    assert!(h.has_text("Touchez + pour commencer"));
    let after = naflow::reactive::debug_counts();
    let nodes1 = h.app.with_tree(|t| t.nodes.len());
    assert_eq!(nodes0, nodes1, "les nœuds des écrans quittés doivent être libérés");
    // Les signaux/effets des écrans détruits sont libérés (seuls ceux de l'état global restent).
    assert_eq!(baseline.1, after.1, "nombre d'effets stable : {baseline:?} -> {after:?}");
}

#[test]
fn bouton_retour_ramene_a_l_accueil_puis_ferme() {
    let mut h = demo();
    h.tap_label("Tâches");
    assert!(!h.has_text("Touchez + pour commencer"));
    assert!(h.back(), "depuis un autre onglet, le retour est traité");
    assert!(h.has_text("Touchez + pour commencer"), "retour à l'accueil");
    assert!(!h.back(), "depuis l'accueil, l'app se ferme");
}

#[test]
fn ajout_cochage_suppression_de_taches() {
    let mut h = demo();
    h.tap_label("Tâches");
    h.settle(0.5);
    assert!(h.has_text("2 tâches restantes"));

    h.tap_label("saisie");
    h.type_text("Acheter du pain");
    h.key(Key::Enter);
    h.settle(0.5);
    assert!(h.has_text("Acheter du pain"));
    assert!(h.has_text("3 tâches restantes"));

    // Le champ est vidé après l'ajout ; le bouton « Ajouter » ne fait rien à vide.
    h.tap_label("ajouter");
    assert!(h.has_text("3 tâches restantes"));

    // Cocher la tâche n°4 (la nouvelle).
    h.tap_label("todo-4");
    h.settle(0.5);
    assert!(h.has_text("2 tâches restantes"));

    // La supprimer : le bouton ✕ est prioritaire sur le tap de la ligne.
    h.tap_label("suppr-4");
    h.settle(0.5);
    assert!(!h.has_text("Acheter du pain"));
    assert!(h.has_text("2 tâches restantes"));

    // L'état survit à un aller-retour d'onglet.
    h.tap_label("Accueil");
    h.tap_label("Tâches");
    assert!(h.has_text("Publier sur les stores"));
    assert!(h.has_text("2 tâches restantes"));
}

#[test]
fn edition_de_texte_utf8() {
    let mut h = demo();
    h.tap_label("Tâches");
    h.tap_label("saisie");
    h.type_text("Café ☕ crème");
    h.key(Key::Backspace); // efface « e »
    h.key(Key::Left);
    h.key(Key::Left);
    h.key(Key::Left);
    h.key(Key::Left); // curseur avant « crèm »
    h.key(Key::Backspace); // efface l'espace
    h.key(Key::Home);
    h.type_text("Un ");
    h.key(Key::Enter);
    h.settle(0.5);
    assert!(h.has_text("Un Café ☕crèm"), "édition UTF-8 incorrecte");
}

#[test]
fn liste_virtualisee_et_inertie() {
    let mut h = demo();
    h.tap_label("Liste");
    h.settle(0.5);
    assert!(h.has_text("Élément n°1"));
    let painted = h.app.with_tree(|t| t.last_painted);
    let total = h.app.with_tree(|t| t.nodes.len());
    assert!(total < 600, "seules les lignes visibles doivent exister (nœuds : {total})");
    assert!(painted < 200);

    // Un glissement rapide vers le haut lance l'inertie.
    let c = h.center_of_label("liste").unwrap();
    h.swipe(Point::new(c.x, c.y + 250.0), Point::new(c.x, c.y - 250.0), 0.1);
    let offset_at_release = scroll_offset(&h);
    h.advance(0.5);
    let offset_later = scroll_offset(&h);
    assert!(offset_later > offset_at_release + 200.0, "l'inertie doit continuer le défilement");
    h.settle(10.0);
    assert!(!h.has_text("Élément n°1"), "la première ligne n'est plus visible");
    let total_after = h.app.with_tree(|t| t.nodes.len());
    assert!(total_after < 600, "toujours borné après défilement ({total_after})");

    // Un toucher pendant l'inertie l'arrête.
    h.swipe(Point::new(c.x, c.y + 250.0), Point::new(c.x, c.y - 250.0), 0.1);
    h.advance(0.1);
    h.tap(c);
    let stopped = scroll_offset(&h);
    h.advance(0.5);
    assert!((scroll_offset(&h) - stopped).abs() < 1.0, "le toucher doit stopper l'inertie");
}

#[test]
fn rebond_en_haut_de_liste() {
    let mut h = demo();
    h.tap_label("Liste");
    h.settle(0.5);
    let c = h.center_of_label("liste").unwrap();
    // Tirer vers le bas en haut de liste : dépassement élastique puis retour à 0.
    h.send(naflow::core::event::Event::PointerDown { pos: c, kind: naflow::core::event::PointerKind::Touch });
    for i in 1..=20 {
        let p = Point::new(c.x, c.y + i as f32 * 10.0);
        h.send(naflow::core::event::Event::PointerMove { pos: p, kind: naflow::core::event::PointerKind::Touch });
        h.frame();
    }
    let pulled = scroll_offset(&h);
    assert!(pulled < -20.0 && pulled > -200.0, "dépassement élastique amorti : {pulled}");
    h.send(naflow::core::event::Event::PointerUp {
        pos: Point::new(c.x, c.y + 200.0),
        kind: naflow::core::event::PointerKind::Touch,
    });
    h.settle(3.0);
    assert!(scroll_offset(&h).abs() < 0.5, "retour au bord : {}", scroll_offset(&h));
}

#[test]
fn animations_a_ressort_convergent() {
    let mut h = demo();
    h.tap_label("toggle");
    h.advance(0.05);
    assert!(h.app.needs_frame(), "l'animation doit demander des frames");
    h.settle(3.0);
    assert!(!h.app.needs_frame(), "au repos, plus aucune frame n'est demandée (batterie)");
}

#[test]
fn rendu_gpu_pixel_identique() {
    let mut h = demo();
    let Ok((w, hgt, px)) = h.render() else {
        eprintln!("pas de GPU : test de rendu ignoré");
        return;
    };
    assert_eq!((w, hgt), (780, 1688));
    // Le fond de l'application (#F7F7FA) dans le coin haut-gauche.
    assert_eq!(&px[0..4], &[0xF7, 0xF7, 0xFA, 0xFF]);
    // Le rendu est déterministe : deux rendus de la même scène sont identiques.
    let (_, _, px2) = h.render().unwrap();
    assert_eq!(px, px2);
    // Le bouton « + » (violet primaire) est bien dessiné en son centre.
    let c = h.center_of_label("plus").unwrap();
    let (x, y) = ((c.x * 2.0) as usize, (c.y * 2.0 - 10.0) as usize);
    let i = (y * w as usize + x) * 4;
    assert_eq!(&px[i..i + 3], &[0x67, 0x50, 0xA4], "couleur du bouton");
}

fn scroll_offset(h: &Headless) -> f32 {
    h.app.with_tree(|t| {
        t.nodes.iter().find_map(|(_, n)| n.scroll.as_ref().filter(|s| s.max > 1000.0).map(|s| s.offset)).unwrap()
    })
}

#[test]
fn detail_d_un_element_puis_retour() {
    let mut h = demo();
    h.tap_label("Liste");
    h.settle(1.0);
    assert!(h.has_text("Adresse : /"), "la barre du layout affiche l'adresse");
    h.tap_label("element-3");
    h.settle(1.0);
    assert!(h.has_text("Index 2 · ouvert par le routeur"), "écran de détail de /elements/3");
    assert!(h.has_text("Adresse : /elements/3") && h.has_text("‹ Liste"));
    assert!(!h.has_text("100 000 éléments · seules les lignes visibles existent"), "la liste est masquée");

    assert!(h.back(), "le retour ferme le détail");
    h.settle(1.0);
    assert!(h.has_text("100 000 éléments · seules les lignes visibles existent"));
    assert!(!h.has_text("‹ Liste"));

    h.tap_label("element-5");
    h.settle(1.0);
    h.tap_label("retour");
    h.settle(1.0);
    assert!(h.has_text("100 000 éléments · seules les lignes visibles existent"), "« ‹ Liste » ferme aussi le détail");

    assert!(h.back(), "depuis la liste, le retour ramène à l'accueil");
    h.settle(1.0);
    assert!(h.has_text("Touchez + pour commencer"));
}

#[test]
fn la_liste_garde_sa_position_apres_le_detail() {
    let mut h = demo();
    h.tap_label("Liste");
    h.settle(1.0);
    let c = h.center_of_label("liste").expect("liste");
    h.swipe(Point::new(c.x, c.y + 250.0), Point::new(c.x, c.y - 250.0), 0.12);
    h.settle(5.0);
    let premiere = |h: &Headless| {
        (1..=2_000)
            .map(|n| format!("element-{n}"))
            .find_map(|l| h.center_of_label(&l).filter(|p| p.y > 200.0).map(|p| (l, p.y)))
    };
    let (ligne, y) = premiere(&h).expect("une ligne visible");
    assert_ne!(ligne, "element-1", "la liste a bien défilé");
    h.tap_label(&ligne);
    h.settle(1.0);
    assert!(h.back());
    h.settle(1.0);
    let (apres, y_apres) = premiere(&h).expect("une ligne visible");
    assert_eq!(apres, ligne, "même première ligne après le retour");
    assert!((y_apres - y).abs() < 0.5, "même position : {y} puis {y_apres}");
}

/// Accessibilité (B-030a) : l'accueil se lit correctement avec TalkBack ou VoiceOver, et
/// un double appui de lecteur d'écran agit comme un doigt.
#[test]
fn accueil_lu_par_un_lecteur_d_ecran() {
    use naflow::prelude::Role;
    let mut h = demo();
    let lu = h.accessibility_tree().speech();
    for attendu in [
        "COMPTEUR RÉACTIF, titre",
        "Diminuer, bouton",
        "Augmenter, bouton",
        "Ressort rebondissant, interrupteur, désactivé",
        "Rendu GPU",
        "Accueil, bouton",
        "Tâches, bouton",
    ] {
        assert!(lu.iter().any(|l| l == attendu), "« {attendu} » absent de la lecture : {lu:#?}");
    }
    for muet in ["⚡", "🏠 Accueil, bouton", "Ressort rebondissant", "−, bouton"] {
        assert!(!lu.iter().any(|l| l == muet), "« {muet} » ne doit pas être lu : {lu:#?}");
    }
    assert!(h.accessibility_click(Role::Button, "Augmenter"));
    assert!(h.has_text("1"));
    assert!(h.accessibility_click(Role::Switch, "Ressort rebondissant"));
    assert!(h.accessibility_tree().speech().iter().any(|l| l == "Ressort rebondissant, interrupteur, activé"));
}
