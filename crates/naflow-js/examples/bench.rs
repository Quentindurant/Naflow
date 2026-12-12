//! Mesures de la couche TypeScript (B-016b) : le même écran en JavaScript (QuickJS) et en
//! Rust, rendu par le même noyau.
//!
//! ```bash
//! cargo run -p naflow-js --release --example bench
//! # avec le vrai bundle de examples/typescript (produit par esbuild) :
//! cargo run -p naflow-js --release --example bench -- chemin/vers/bundle.js
//! ```
//!
//! Chaque scénario tourne dans son propre thread (arbre d'interface et moteur JavaScript
//! sont locaux au thread). Temps CPU, sans GPU : layout et peinture de la scène compris,
//! rendu GPU exclu (identique en JS et en Rust).

use std::time::Instant;

use naflow::core::event::{Event, PointerKind};
use naflow::headless::Headless;
use naflow::prelude::*;

const TAPS: usize = 300;
const DEMARRAGES: usize = 15;
const LIGNES: usize = 1000;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

/// Compteur écrit directement dans le protocole de `@naflow/ui` (ce que produit le JSX du
/// compteur de l'exemple, sans esbuild).
const COMPTEUR_JS: &str = r#"
let n = 0;
const texte = __naflow.cell(JSON.stringify("Compteur : 0"));
const rappels = { 1: () => { n++; __naflow.set(texte, JSON.stringify("Compteur : " + n)); } };
globalThis.__naflow_dispatch = (id, arg) => rappels[id](arg);
globalThis.__naflow_main = () => JSON.stringify({ k: "col", p: { gap: 16, center: true, fill: true }, c: [
  { k: "text", p: { content: { $cell: texte }, size: 24, bold: true } },
  { k: "button", p: { content: "+1", onClick: { $cb: 1 } } },
] });
"#;

/// Le même compteur en Rust.
fn compteur_rust() -> impl View {
    let n = signal(0);
    col((
        text(move || format!("Compteur : {}", n.get())).font_size(24.0).bold(),
        button("+1").on_click(move || n.update(|c| *c += 1)),
    ))
    .gap(16.0)
    .center()
}

/// Une liste de `LIGNES` textes construite par le JavaScript.
fn liste_js() -> String {
    format!(
        r#"
globalThis.__naflow_dispatch = () => {{}};
globalThis.__naflow_main = () => {{
  const c = [];
  for (let i = 0; i < {LIGNES}; i++) c.push({{ k: "text", p: {{ content: "Ligne " + i }} }});
  return JSON.stringify({{ k: "col", p: {{ gap: 4 }}, c }});
}};
"#
    )
}

fn liste_rust() -> impl View {
    col((0..LIGNES).map(|i| text(format!("Ligne {i}"))).collect::<Vec<_>>()).gap(4.0)
}

/// Démarrage : construction de l'interface (exécution du JavaScript comprise) + première
/// frame. Médiane sur `DEMARRAGES` démarrages, chacun dans un thread neuf.
fn demarrage<V: View>(build: impl Fn() -> V + Send + Sync + Copy + 'static) -> f64 {
    let temps = (0..DEMARRAGES)
        .map(|_| {
            std::thread::spawn(move || {
                let t = Instant::now();
                let h = Headless::new(build, 390, 844, 3.0).expect("écran simulé");
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                drop(h);
                ms
            })
            .join()
            .expect("thread de mesure")
        })
        .collect();
    median(temps)
}

/// Un tap sur `label_texte` : relâchement du doigt (rappel → JavaScript → cellule → nœud)
/// puis la frame qui l'affiche. Médiane et pire cas sur `TAPS` taps.
fn tap<V: View>(build: impl FnOnce() -> V + Send + 'static, bouton: &'static str, attendu: &'static str) -> (f64, f64) {
    std::thread::spawn(move || {
        let mut h = Headless::new(build, 390, 844, 3.0).expect("écran simulé");
        let p = h.app.with_tree(|t| t.find_text(bouton).and_then(|id| t.painted_center(id))).expect("bouton visible");
        let mut temps = Vec::with_capacity(TAPS);
        for _ in 0..TAPS {
            h.send(Event::PointerDown { pos: p, kind: PointerKind::Touch });
            h.frame();
            let t = Instant::now();
            h.send(Event::PointerUp { pos: p, kind: PointerKind::Touch });
            h.frame();
            temps.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        assert!(h.has_text(attendu), "le tap doit mettre l'écran à jour ({attendu})");
        let pire = temps.iter().copied().fold(0.0, f64::max);
        (median(temps), pire)
    })
    .join()
    .expect("thread de mesure")
}

fn main() {
    println!("== Naflow : couche TypeScript (QuickJS) comparée à Rust (CPU, release) ==\n");

    let liste: &'static str = Box::leak(liste_js().into_boxed_str());

    println!("Démarrage (construction + 1re frame, médiane de {DEMARRAGES}) :");
    let js = demarrage(|| naflow_js::app(COMPTEUR_JS));
    let rs = demarrage(compteur_rust);
    println!("  compteur        JS {js:7.2} ms | Rust {rs:7.2} ms | écart {:+.2} ms", js - rs);
    let js = demarrage(move || naflow_js::app(liste));
    let rs = demarrage(liste_rust);
    println!("  liste de {LIGNES}  JS {js:7.2} ms | Rust {rs:7.2} ms | écart {:+.2} ms", js - rs);

    println!("\nTap → écran mis à jour (relâchement + frame, {TAPS} taps) :");
    let (js, js_pire) = tap(|| naflow_js::app(COMPTEUR_JS), "+1", "Compteur : 300");
    let (rs, rs_pire) = tap(compteur_rust, "+1", "Compteur : 300");
    println!("  compteur        JS {js:7.3} ms (pire {js_pire:.3}) | Rust {rs:7.3} ms (pire {rs_pire:.3})");

    // Le vrai bundle de examples/typescript (JSX + @naflow/ui), s'il est fourni.
    if let Some(chemin) = std::env::args().nth(1) {
        let bundle: &'static str =
            Box::leak(std::fs::read_to_string(&chemin).expect("bundle illisible").into_boxed_str());
        println!("\nExemple TypeScript ({chemin}, {:.1} Kio) :", bundle.len() as f64 / 1024.0);
        let ms = demarrage(move || naflow_js::app(bundle));
        println!("  démarrage       {ms:7.2} ms");
        let (ms, pire) = tap(move || naflow_js::app(bundle), "+1", "Compteur : 300");
        println!("  tap « +1 »      {ms:7.3} ms (pire {pire:.3})");
    }
    println!("\nRepères : une frame dure 16,7 ms à 60 Hz et 8,3 ms à 120 Hz.");
}
