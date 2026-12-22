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
