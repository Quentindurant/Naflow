//! `fetch` de bout en bout sur desktop (RFC 0007, B-106b2a) : la requête part sur un thread de
//! travail vers un serveur local, et la réponse revient **sur le thread de l'interface**, par
//! la file de l'ADR 0014, à la frame suivante.

use std::cell::Cell;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

use naflow::headless::Headless;
use naflow::modules::fetch::{self, Policy, Request};
use naflow::prelude::*;

thread_local! {
    static TEXTE: Cell<Option<Signal<String>>> = const { Cell::new(None) };
}

/// Un serveur local qui répond une fois `corps` à une requête.
fn serveur(corps: &'static str) -> u16 {
    let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = ecoute.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (flux, _) = ecoute.accept().unwrap();
        let mut lecteur = BufReader::new(flux.try_clone().unwrap());
        loop {
            let mut ligne = String::new();
            lecteur.read_line(&mut ligne).unwrap();
            if ligne.trim_end().is_empty() {
                break;
            }
        }
        let mut flux = flux;
        write!(flux, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corps}", corps.len()).unwrap();
    });
    port
}

#[test]
fn une_reponse_reseau_revient_sur_le_thread_de_l_interface() {
    let mut h = Headless::new(
        || {
            let texte = signal(String::from("chargement…"));
            TEXTE.with(|t| t.set(Some(texte)));
            text(move || texte.get())
        },
        390,
        844,
        2.0,
    )
    .unwrap();
    assert!(h.has_text("chargement…"));
    // La politique de l'app, en développement : 127.0.0.1 est permis.
    fetch::configure(Policy::new(&[], true));
    let port = serveur("Baguette : 1,20 €");
    let interface = std::thread::current().id();
    fetch::fetch(Request::get(format!("http://127.0.0.1:{port}/prix")), move |r| {
        assert_eq!(std::thread::current().id(), interface, "rappel sur le thread de l'interface");
        let texte = TEXTE.with(|t| t.get()).unwrap();
        texte.set(String::from_utf8(r.unwrap().body).unwrap());
    });
    // La réponse arrive d'un autre thread : on attend qu'une frame soit demandée.
    let debut = std::time::Instant::now();
    while !h.app.needs_frame() {
        assert!(debut.elapsed().as_secs() < 5, "pas de réponse");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.frame();
    assert!(h.has_text("Baguette : 1,20 €"), "le signal est mis à jour dans la frame");

    // Refusée par la politique : rien ne part, le rappel est immédiat.
    fetch::configure(Policy::new(&["api.x.fr".into()], false));
    let (envoi, recu) = std::sync::mpsc::channel();
    fetch::fetch(Request::get("http://127.0.0.1:1/"), move |r| envoi.send(r).unwrap());
    assert!(recu.try_recv().unwrap().is_err(), "http hors développement : refusé tout de suite");
}
