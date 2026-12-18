//! Micro-benchmarks CPU du framework (mode release recommandé) :
//! `cargo run -p naflow-demo --bin bench --release`
//!
//! Pour la CI (B-003) :
//! - `bench --mesures fichier.tsv` écrit aussi les médianes, une par ligne (`nom<TAB>ms`) ;
//! - `bench --comparer dossier-base dossier-pr` compare deux séries de mesures (plusieurs
//!   fichiers par dossier : on garde la meilleure médiane de chaque mesure, la moins
//!   bruitée), affiche un tableau Markdown et échoue en cas de régression.

use naflow::core::geom::Point;
use naflow::headless::Headless;
use naflow::prelude::*;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

/// Régression : plus lent de plus de 25 %…
const SEUIL_RELATIF: f64 = 0.25;
/// … et d'au moins 0,05 ms : en dessous, l'écart est du bruit de mesure (les médianes de la
/// liste virtualisée sont de l'ordre de 0,02 ms).
const SEUIL_ABSOLU_MS: f64 = 0.05;

/// Mesures d'un fichier `nom<TAB>ms` (lignes vides et mal formées ignorées).
fn lire_mesures(texte: &str) -> BTreeMap<String, f64> {
    texte
        .lines()
        .filter_map(|l| {
            let (nom, valeur) = l.split_once('\t')?;
            Some((nom.trim().to_string(), valeur.trim().parse().ok()?))
        })
        .collect()
}

/// Meilleure (plus petite) médiane de chaque mesure, sur tous les fichiers d'un dossier.
fn meilleures_mesures(dossier: &Path) -> Result<BTreeMap<String, f64>, String> {
    let mut meilleures: BTreeMap<String, f64> = BTreeMap::new();
    let entrees = std::fs::read_dir(dossier).map_err(|e| format!("{} : {e}", dossier.display()))?;
    for entree in entrees.flatten() {
        let texte = std::fs::read_to_string(entree.path()).map_err(|e| e.to_string())?;
        for (nom, valeur) in lire_mesures(&texte) {
            let m = meilleures.entry(nom).or_insert(valeur);
            *m = m.min(valeur);
        }
    }
    if meilleures.is_empty() {
        return Err(format!("aucune mesure dans {}", dossier.display()));
    }
    Ok(meilleures)
}

/// Une ligne de la comparaison.
#[derive(Debug, PartialEq)]
struct Ecart {
    nom: String,
    base: f64,
    pr: f64,
    regression: bool,
}

/// Compare les mesures communes aux deux séries.
fn comparer(base: &BTreeMap<String, f64>, pr: &BTreeMap<String, f64>) -> Vec<Ecart> {
    base.iter()
        .filter_map(|(nom, &b)| {
            let p = *pr.get(nom)?;
            let regression = p > b * (1.0 + SEUIL_RELATIF) && p - b > SEUIL_ABSOLU_MS;
            Some(Ecart { nom: nom.clone(), base: b, pr: p, regression })
        })
        .collect()
}

/// Tableau Markdown des écarts (pour le résumé du job CI).
fn tableau(ecarts: &[Ecart]) -> String {
    let mut t = String::from("| Mesure (médiane) | main | PR | Écart | |\n|---|---|---|---|---|\n");
    for e in ecarts {
        let pct = (e.pr / e.base - 1.0) * 100.0;
        let etat = if e.regression { "❌ régression" } else { "✅" };
        t.push_str(&format!("| {} | {:.3} ms | {:.3} ms | {pct:+.1} % | {etat} |\n", e.nom, e.base, e.pr));
    }
    t
}

fn mode_comparer(base: &str, pr: &str) -> Result<(), String> {
    let ecarts = comparer(&meilleures_mesures(Path::new(base))?, &meilleures_mesures(Path::new(pr))?);
    print!("{}", tableau(&ecarts));
    let regressions: Vec<_> = ecarts.iter().filter(|e| e.regression).map(|e| e.nom.as_str()).collect();
    if regressions.is_empty() {
        println!("\nAucune régression (seuil : +{:.0} % et +{SEUIL_ABSOLU_MS} ms).", SEUIL_RELATIF * 100.0);
        Ok(())
    } else {
        Err(format!("régression de performance : {}", regressions.join(", ")))
    }
}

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
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["--comparer", base, pr] => return mode_comparer(base, pr),
        ["--mesures", _] | [] => {}
        _ => return Err("usage : bench [--mesures fichier.tsv] | bench --comparer dossier-base dossier-pr".into()),
    }
    let fichier = args.get(1).cloned();
    let mut mesures: Vec<(&str, f64)> = Vec::new();
    println!("== Naflow : micro-benchmarks (CPU, release) ==\n");

    // 1. Construction initiale
    let t0 = Instant::now();
    let mut h = Headless::new(grosse_grille, 390, 844, 3.0)?;
    let build_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let nodes = h.app.with_tree(|t| t.nodes.len());
    println!("Construction + 1er layout de {nodes} nœuds : {build_ms:.1} ms");
    mesures.push(("construction_5000_noeuds", build_ms));

    // 2. Mise à jour fine : un signal change, un seul texte est re-mis en forme.
    let compteur = TARGET.with(|t| t.get()).unwrap();
    let mut maj = Vec::new();
    for i in 0..200 {
        let t = Instant::now();
        compteur.set(i);
        h.frame();
        maj.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let signal_ms = median(maj);
    println!("Frame après changement d'un signal (effets + layout + peinture) : {signal_ms:.3} ms (médiane)");
    mesures.push(("frame_apres_signal", signal_ms));

    // 3. Défilement : repeindre la vue à chaque frame pendant l'inertie
    let mut scroll_frames = Vec::new();
    h.swipe(Point::new(200.0, 700.0), Point::new(200.0, 100.0), 0.1);
    for _ in 0..120 {
        let t = Instant::now();
        h.frame();
        scroll_frames.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let painted = h.app.with_tree(|t| t.last_painted);
    let inertie_ms = median(scroll_frames);
    println!("Frame de défilement inertiel ({painted} nœuds visibles peints) : {inertie_ms:.3} ms (médiane)");
    mesures.push(("frame_inertie", inertie_ms));

    // 4. Frame au repos
    let mut idle = Vec::new();
    for _ in 0..200 {
        let t = Instant::now();
        h.frame();
        idle.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let repos_ms = median(idle);
    println!("Frame sans changement : {repos_ms:.4} ms (et needs_frame() = {} → l'app dort)", h.app.needs_frame());
    mesures.push(("frame_au_repos", repos_ms));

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
    let frames = v.len();
    let liste_ms = median(v);
    println!(
        "Liste virtualisée 100 000 lignes : {frames} frames d'inertie, médiane {liste_ms:.3} ms, pire {max:.3} ms, {total} nœuds en mémoire"
    );
    mesures.push(("liste_100k_inertie", liste_ms));
    let _ = created;

    if let Some(fichier) = fichier {
        let texte: String = mesures.iter().map(|(nom, ms)| format!("{nom}\t{ms:.6}\n")).collect();
        std::fs::write(&fichier, texte).map_err(|e| format!("{fichier} : {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn serie(paires: &[(&str, f64)]) -> BTreeMap<String, f64> {
        paires.iter().map(|(n, v)| (n.to_string(), *v)).collect()
    }

    #[test]
    fn lecture_du_format_tsv() {
        let m = lire_mesures("frame_apres_signal\t0.61\n\nmal formée\nliste\tpas un nombre\nrepos\t0.4\n");
        assert_eq!(m, serie(&[("frame_apres_signal", 0.61), ("repos", 0.4)]));
    }

    #[test]
    fn regression_seulement_au_dela_des_deux_seuils() {
        let base = serie(&[("lent", 10.0), ("rapide", 0.017), ("stable", 0.6), ("mieux", 2.0)]);
        let pr = serie(&[("lent", 12.6), ("rapide", 0.05), ("stable", 0.7), ("mieux", 1.0), ("nouvelle", 3.0)]);
        let ecarts = comparer(&base, &pr);
        let regressions: Vec<_> = ecarts.iter().filter(|e| e.regression).map(|e| e.nom.as_str()).collect();
        // +26 % et +2,6 ms : régression. +194 % mais +0,033 ms : bruit. +16,7 % : sous le seuil.
        assert_eq!(regressions, ["lent"]);
        assert_eq!(ecarts.len(), 4, "une mesure absente de main n'est pas comparée");
    }

    #[test]
    fn meilleure_mediane_de_plusieurs_essais() {
        let dossier = std::env::temp_dir().join(format!("naflow-bench-{}", std::process::id()));
        std::fs::create_dir_all(&dossier).unwrap();
        std::fs::write(dossier.join("1.tsv"), "signal\t0.9\ninertie\t0.40\n").unwrap();
        std::fs::write(dossier.join("2.tsv"), "signal\t0.6\ninertie\t0.50\n").unwrap();
        let m = meilleures_mesures(&dossier).unwrap();
        std::fs::remove_dir_all(&dossier).unwrap();
        assert_eq!(m, serie(&[("signal", 0.6), ("inertie", 0.40)]));
    }

    #[test]
    fn tableau_lisible() {
        let t = tableau(&comparer(&serie(&[("signal", 0.5)]), &serie(&[("signal", 1.0)])));
        assert!(t.contains("| signal | 0.500 ms | 1.000 ms | +100.0 % | ❌ régression |"), "{t}");
    }
}
