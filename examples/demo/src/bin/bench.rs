//! Micro-benchmarks CPU du framework (mode release recommandé) :
//! `cargo run -p naflow-demo --bin bench --release`

use naflow::core::geom::Point;
use naflow::headless::Headless;
use naflow::prelude::*;
use std::time::Instant;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

thread_local! {
    static TARGET: std::cell::Cell<Option<Signal<i32>>> = const { std::cell::Cell::new(None) };
}

/// Une grille de 1 000 cartes (≈ 4 000 nœuds) sans virtualisation, dont une seule est réactive.
fn grosse_grille() -> impl View {
    let compteur = signal(0i32);
    TARGET.with(|t| t.set(Some(compteur)));
    let cartes: Vec<Element> = (0..1000)
        .map(|i| {
            let contenu = if i == 0 {
                text(move || format!("Réactif : {}", compteur.get()))
            } else {
                text(format!("Carte {i}"))
            };
            row((el().size(24.0, 24.0).radius(12.0).bg(theme::PRIMARY), contenu, spacer(), text("›")))
                .gap(8.0)
                .padding(8.0)
                .radius(10.0)
                .bg(Color::WHITE)
        })
        .collect();
    scroll(col(cartes).gap(6.0).padding(12.0)).grow(1.0)
}

fn main() -> Result<(), String> {
    println!("== Naflow : micro-benchmarks (CPU, release) ==\n");

    // 1. Construction initiale
    let t0 = Instant::now();
    let mut h = Headless::new(grosse_grille, 390, 844, 3.0)?;
    let build_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let nodes = h.app.with_tree(|t| t.nodes.len());
    println!("Construction + 1er layout de {nodes} nœuds : {build_ms:.1} ms");

    // 2. Mise à jour fine : un signal change, un seul texte est re-mis en forme.
    let compteur = TARGET.with(|t| t.get()).unwrap();
    let mut maj = Vec::new();
    for i in 0..200 {
        let t = Instant::now();
        compteur.set(i);
        h.frame();
        maj.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    println!("Frame après changement d'un signal (effets + layout + peinture) : {:.3} ms (médiane)", median(maj));

    // 3. Défilement : repeindre la vue à chaque frame pendant l'inertie
    let mut scroll_frames = Vec::new();
    h.swipe(Point::new(200.0, 700.0), Point::new(200.0, 100.0), 0.1);
    for _ in 0..120 {
        let t = Instant::now();
        h.frame();
        scroll_frames.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let painted = h.app.with_tree(|t| t.last_painted);
    println!(
        "Frame de défilement inertiel ({painted} nœuds visibles peints) : {:.3} ms (médiane)",
        median(scroll_frames)
    );

    // 4. Frame au repos
    let mut idle = Vec::new();
    for _ in 0..200 {
        let t = Instant::now();
        h.frame();
        idle.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    println!(
        "Frame sans changement : {:.4} ms (et needs_frame() = {} → l'app dort)",
        median(idle),
        h.app.needs_frame()
    );

    // 5. Préparation GPU (scène → instances, glyphes en cache)
    match h.gpu() {
        Ok(_) => {
            h.render()?; // remplit l'atlas
            let mut prep = Vec::new();
            for _ in 0..30 {
                let t = Instant::now();
                h.render()?;
                prep.push(t.elapsed().as_secs_f64() * 1000.0);
            }
            let stats = h.gpu()?.renderer.stats;
            println!(
                "Rendu complet GPU logiciel 1170×2532 + relecture : {:.1} ms ({} primitives, {} draw call)",
                median(prep),
                stats.primitives,
                stats.draw_calls
            );
        }
        Err(e) => println!("(pas de GPU : {e})"),
    }

    // 6. Démo : liste virtualisée de 100 000 éléments (arbre neuf)
    drop(h);
    naflow::core::tree::reset_tree();
    let mut d = Headless::new(naflow_demo::app, 390, 844, 3.0)?;
    d.tap_label("Liste");
    d.settle(0.5);
    let c = d.center_of_label("liste").unwrap();
    d.swipe(Point::new(c.x, c.y + 300.0), Point::new(c.x, c.y - 300.0), 0.08);
    let mut v = Vec::new();
    let mut created = 0usize;
    let before = d.app.with_tree(|t| t.nodes.len());
    while d.app.needs_frame() && v.len() < 600 {
        let t = Instant::now();
        d.frame();
        v.push(t.elapsed().as_secs_f64() * 1000.0);
        created += d.app.with_tree(|t| t.nodes.len()).abs_diff(before);
    }
    let total = d.app.with_tree(|t| t.nodes.len());
    let max = v.iter().cloned().fold(0.0, f64::max);
    println!(
        "Liste virtualisée 100 000 lignes : {} frames d'inertie, médiane {:.3} ms, pire {:.3} ms, {total} nœuds en mémoire",
        v.len(),
        median(v),
        max
    );
    let _ = created;
    Ok(())
}
