//! Génère des captures de la démo en pilotant de vrais gestes (headless, GPU).
//! `cargo run -p naflow-demo --bin screenshots --release -- <dossier>`

use naflow::core::geom::Point;
use naflow::headless::Headless;

fn main() -> Result<(), String> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "screenshots".into());
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut h = Headless::new(naflow_demo::app, 390, 844, 2.0)?;
    let info = h.gpu()?.adapter_info.clone();
    println!("GPU : {} ({:?})", info.name, info.backend);

    h.settle(1.0);
    h.screenshot(format!("{dir}/1-accueil.png"))?;

    for _ in 0..3 {
        h.tap_label("plus");
    }
    h.tap_label("toggle");
    h.settle(2.0);
    h.screenshot(format!("{dir}/2-compteur-anime.png"))?;

    h.tap_label("Tâches");
    h.settle(1.0);
    h.tap_label("saisie");
    h.type_text("Écrire la doc de Naflow");
    h.key(naflow::core::event::Key::Enter);
    h.tap_label("todo-2");
    h.settle(1.0);
    h.screenshot(format!("{dir}/3-taches.png"))?;

    h.tap_label("Liste");
    h.settle(1.0);
    let c = h.center_of_label("liste").expect("liste");
    h.swipe(Point::new(c.x, c.y + 250.0), Point::new(c.x, c.y - 250.0), 0.12);
    h.advance(0.6);
    h.screenshot(format!("{dir}/4-liste-inertie.png"))?;
    h.settle(5.0);
    let painted = h.app.with_tree(|t| t.last_painted);

    // Détail d'un élément (routeur) : la première ligne affichée après le défilement.
    let ligne = (1..=1_000)
        .map(|n| format!("element-{n}"))
        .find(|l| h.center_of_label(l).is_some_and(|p| p.y > 200.0))
        .ok_or("aucune ligne visible")?;
    h.tap_label(&ligne);
    h.settle(1.0);
    h.screenshot(format!("{dir}/5-detail.png"))?;
    println!("nœuds peints dans la liste : {painted}");
    println!("dernière frame CPU : {:.2} ms", h.last_frame_ms);
    h.render()?;
    let stats = h.gpu()?.renderer.stats;
    println!("primitives GPU : {} en {} draw call(s)", stats.primitives, stats.draw_calls);
    Ok(())
}
