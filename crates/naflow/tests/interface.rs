//! Retour sur le thread de l'interface (ADR 0014) : une réponse qui arrive d'un autre thread
//! (module natif) change l'interface à la frame suivante, sur le bon thread.
//! Chaque test tourne dans son propre thread, donc avec son propre arbre et sa propre file.

use std::cell::Cell;

use naflow::headless::Headless;
use naflow::prelude::*;

thread_local! {
    /// Le signal de l'écran, retrouvé par la tâche (les signaux restent sur leur thread).
    static REPONSE: Cell<Option<Signal<String>>> = const { Cell::new(None) };
}

fn ecran() -> impl View {
    let reponse = signal(String::from("en attente"));
    REPONSE.with(|r| r.set(Some(reponse)));
    text(move || format!("Réponse : {}", reponse.get()))
}

#[test]
fn une_reponse_d_un_autre_thread_change_l_interface() {
    let mut h = Headless::new(ecran, 390, 844, 2.0).unwrap();
    assert!(h.has_text("Réponse : en attente"));
    // Ce que fait un backend : prendre le messager sur le thread de l'interface…
    let messager = naflow::modules::ui::poster().expect("messager installé par Headless::new");
    let interface = std::thread::current().id();
    // … puis répondre depuis un autre thread (thread Java d'Android, par exemple).
    std::thread::spawn(move || {
        messager(Box::new(move || {
            assert_eq!(std::thread::current().id(), interface, "exécutée sur le thread de l'interface");
            REPONSE.with(|r| r.get().unwrap().set("accordée".into()));
        }));
    })
    .join()
    .unwrap();
    assert!(h.app.needs_frame(), "une tâche en attente demande une frame");
    assert!(h.has_text("Réponse : en attente"), "rien ne change avant la frame");
    h.frame();
    assert!(h.has_text("Réponse : accordée"), "changée dans la frame suivante");
    assert!(!h.app.needs_frame());
}

#[test]
fn une_zone_defilante_masquee_garde_sa_position() {
    // Écran du dessous d'un routeur, onglet masqué… : `hidden` donne une taille nulle ; la
    // position ne doit pas être ramenée à zéro pendant ce temps.
    let cache = signal(false);
    let position = signal(ScrollMetrics::default());
    let mut h = Headless::new(
        move || {
            scroll(col((0..80).map(|i| text(format!("Ligne {i}")).height(40.0)).collect::<Vec<_>>()))
                .scroll_metrics(position)
                .label("zone")
                .hidden(move || cache.get())
                .grow(1.0)
        },
        390,
        844,
        2.0,
    )
    .unwrap();
    let c = h.center_of_label("zone").unwrap();
    h.swipe(Point::new(c.x, c.y + 200.0), Point::new(c.x, c.y - 200.0), 0.2);
    h.settle(5.0);
    let avant = position.get_untracked().offset;
    assert!(avant > 100.0, "la zone a défilé : {avant}");
    cache.set(true);
    h.settle(0.5);
    cache.set(false);
    h.settle(0.5);
    assert!(h.has_text("Ligne 0") == (avant < 40.0));
    assert!(
        (position.get_untracked().offset - avant).abs() < 0.5,
        "position gardée : {avant} puis {:?}",
        position.get_untracked()
    );
}

/// `disabled` (B-105b) : un appui sur un élément désactivé, ou sur un descendant d'un
/// conteneur désactivé, est ignoré ; réactivé, il refonctionne.
#[test]
fn un_element_desactive_ignore_les_appuis() {
    /// Le compteur, le bouton désactivé, le bloc désactivé.
    type Etat = (Signal<u32>, Signal<bool>, Signal<bool>);
    thread_local! {
        static ETAT: Cell<Option<Etat>> = const { Cell::new(None) };
    }
    let mut h = Headless::new(
        || {
            let n = signal(0u32);
            let bouton_off = signal(true);
            let bloc_off = signal(false);
            ETAT.with(|e| e.set(Some((n, bouton_off, bloc_off))));
            col((
                text(move || format!("Envois : {}", n.get())),
                button("Envoyer").on_click(move || n.update(|v| *v += 1)).disabled(move || bouton_off.get()),
                col(button("Dedans").on_click(move || n.update(|v| *v += 10))).disabled(move || bloc_off.get()),
            ))
        },
        390,
        844,
        2.0,
    )
    .unwrap();
    let (n, bouton_off, bloc_off) = ETAT.with(|e| e.get()).unwrap();
    h.tap_text("Envoyer");
    assert_eq!(n.get_untracked(), 0, "désactivé : pas de clic");
    assert!(h.has_text("Envois : 0"));
    bouton_off.set(false);
    h.frame();
    h.tap_text("Envoyer");
    assert_eq!(n.get_untracked(), 1, "réactivé : le clic passe");
    h.tap_text("Dedans");
    assert_eq!(n.get_untracked(), 11);
    bloc_off.set(true);
    h.frame();
    h.tap_text("Dedans");
    assert_eq!(n.get_untracked(), 11, "un conteneur désactivé bloque ses descendants");
}
