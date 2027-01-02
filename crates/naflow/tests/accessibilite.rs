//! Accessibilité (B-030a, RFC 0008) : ce que TalkBack et VoiceOver liraient, déduit de
//! l'interface, et les actions d'un lecteur d'écran. Chaque test tourne dans son propre
//! thread, donc avec son propre arbre d'interface.

use naflow::core::a11y::accesskit;
use naflow::core::scene::ImageData;
use naflow::core::tree::with_tree;
use naflow::headless::Headless;
use naflow::prelude::*;

/// Une image 1×1 chargée dans l'arbre.
fn une_image() -> ImageId {
    with_tree(|t| t.load_image(ImageData { width: 1, height: 1, rgba: std::sync::Arc::new(vec![255; 4]) }))
}

#[test]
fn les_widgets_de_base_se_lisent_sans_rien_ecrire() {
    let h = Headless::new(
        || {
            let actif = signal(true);
            let nom = signal("Ada".to_string());
            let logo = une_image();
            let decor = une_image();
            col((
                image(logo).size(32.0, 32.0).accessibility_label("Naflow"),
                image(decor).size(32.0, 32.0),
                text("Réglages").role(Role::Heading),
                // Conteneurs sans rôle : transparents.
                col(row(text("Notifications"))),
                toggle(actif),
                text_input(nom).placeholder("Votre nom"),
                button("Enregistrer").on_click(|| {}),
                row((text("Voir"), text("le profil"))).on_click(|| {}),
                text(""),
            ))
        },
        390,
        844,
        2.0,
    )
    .unwrap();
    assert_eq!(
        h.accessibility_tree().speech(),
        [
            "Naflow, image",
            "Réglages, titre",
            "Notifications",
            "interrupteur, activé",
            "Votre nom : Ada, champ",
            "Enregistrer, bouton",
            "Voir le profil, bouton",
        ],
        "l'image décorative et le texte vide ne sont pas lus ; les textes d'un bouton forment son libellé"
    );
}

#[test]
fn libelle_indication_et_masquage_explicites() {
    let h = Headless::new(
        || {
            col((
                button("+").on_click(|| {}).accessibility_label("Augmenter le compteur"),
                row(text("Ada Lovelace")).on_click(|| {}).accessibility_hint("Ouvre le profil"),
                col((text("Décoration"), text("★★★"))).accessibility_hidden(),
                // Un libellé sur un groupe le fait lire ; ses enfants restent atteignables.
                col((text("12"), text("messages"))).role(Role::Group).accessibility_label("Boîte de réception"),
            ))
        },
        390,
        844,
        2.0,
    )
    .unwrap();
    let arbre = h.accessibility_tree();
    assert_eq!(
        arbre.speech(),
        ["Augmenter le compteur, bouton", "Ada Lovelace, bouton", "Boîte de réception, groupe", "12", "messages"]
    );
    let profil = arbre.find(Role::Button, "Ada Lovelace").unwrap();
    assert_eq!(profil.hint.as_deref(), Some("Ouvre le profil"));
    let groupe = arbre.find(Role::Group, "Boîte de réception").unwrap();
    assert_eq!(groupe.children.len(), 2, "les textes du groupe sont ses enfants");
}

#[test]
fn le_double_appui_d_un_lecteur_d_ecran_active_l_element() {
    let mut h = Headless::new(
        || {
            let n = signal(0);
            let actif = signal(false);
            col((
                text(move || format!("Compteur : {}", n.get())),
                button("+").on_click(move || n.update(|v| *v += 1)).accessibility_label("Augmenter"),
                toggle(actif),
                button("Bloqué").on_click(move || n.set(99)).disabled(true),
            ))
        },
        390,
        844,
        2.0,
    )
    .unwrap();
    assert!(h.accessibility_click(Role::Button, "Augmenter"));
    assert!(h.accessibility_click(Role::Button, "Augmenter"));
    assert!(h.has_text("Compteur : 2"));
    let arbre = h.accessibility_tree();
    assert!(arbre.find(Role::Text, "Compteur : 2").is_some(), "l'arbre suit le texte affiché");

    assert!(h.accessibility_click(Role::Switch, ""));
    assert_eq!(h.accessibility_tree().speech()[2], "interrupteur, activé", "l'état annoncé suit l'interrupteur");

    // Désactivé : annoncé comme tel, et le double appui ne fait rien.
    let bloque = h.accessibility_tree().find(Role::Button, "Bloqué").cloned().unwrap();
    assert!(bloque.disabled && !bloque.clickable);
    assert!(!h.accessibility_click(Role::Button, "Bloqué"));
    assert!(h.has_text("Compteur : 2"));
}

#[test]
fn le_champ_de_saisie_recoit_le_focus() {
    let mut h =
        Headless::new(|| col(text_input(signal(String::new())).placeholder("Recherche")), 390, 844, 2.0).unwrap();
    assert!(h.accessibility_click(Role::TextInput, "Recherche"));
    h.type_text("chat");
    assert_eq!(h.accessibility_tree().find(Role::TextInput, "Recherche").unwrap().value.as_deref(), Some("chat"));
}

#[test]
fn la_mise_a_jour_accesskit_est_un_arbre_valide() {
    let h = Headless::new(
        || {
            col((
                text("Titre").role(Role::Heading),
                scroll(col((button("Un").on_click(|| {}), text_input(signal("x".to_string()))))),
            ))
        },
        390,
        844,
        2.0,
    )
    .unwrap();
    let update = h.app.with_tree(|t| t.accesskit_update());
    let info = update.tree.as_ref().unwrap();
    assert_eq!(info.root, naflow::core::a11y::ROOT_ID);
    let (root_id, root) = &update.nodes[0];
    assert_eq!((*root_id, root.role()), (naflow::core::a11y::ROOT_ID, accesskit::Role::Window));
    let roles: Vec<_> = update.nodes.iter().map(|(_, n)| n.role()).collect();
    assert_eq!(
        roles,
        [
            accesskit::Role::Window,
            accesskit::Role::Heading,
            accesskit::Role::ScrollView,
            accesskit::Role::Button,
            accesskit::Role::TextInput,
        ]
    );
    // Chaque nœud cité comme enfant existe, et chacun (sauf la racine) a un seul parent.
    let ids: std::collections::HashSet<_> = update.nodes.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids.len(), update.nodes.len(), "identifiants uniques");
    let mut enfants: Vec<_> = update.nodes.iter().flat_map(|(_, n)| n.children().to_vec()).collect();
    enfants.sort();
    let mut attendus: Vec<_> = ids.iter().copied().filter(|id| *id != naflow::core::a11y::ROOT_ID).collect();
    attendus.sort();
    assert_eq!(enfants, attendus);
    // Les identifiants reviennent aux nœuds de l'interface (pour les actions).
    for (id, _) in &update.nodes[1..] {
        let node = naflow::core::a11y::node_id(*id).unwrap();
        assert_eq!(naflow::core::a11y::accesskit_id(node), *id);
    }
    // Le bouton a l'action Click, le champ Focus, et des rectangles non vides.
    let (_, bouton) = &update.nodes[3];
    assert!(bouton.supports_action(accesskit::Action::Click));
    assert_eq!(bouton.label(), Some("Un"));
    let b = bouton.bounds().unwrap();
    assert!(b.x1 > b.x0 && b.y1 > b.y0);
    assert!(update.nodes[4].1.supports_action(accesskit::Action::Focus));
    assert_eq!(update.nodes[4].1.value(), Some("x"));
}
