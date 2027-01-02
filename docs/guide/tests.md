# Tester son interface sans téléphone

Naflow peut exécuter ton app **sans fenêtre** (mode headless), avec :
- une horloge simulée à 60 Hz, pour des animations et une inertie déterministes ;
- de vrais gestes simulés : tap, glissement avec inertie, saisie de texte, touches ;
- le **vrai moteur de rendu GPU** pour les captures d'écran (en logiciel via lavapipe s'il
  n'y a pas de GPU, par exemple en CI).

## Exemple

```rust
use naflow::core::geom::Point;
use naflow::headless::Headless;

#[test]
fn le_compteur_augmente() {
    let mut h = Headless::new(mon_app::app, 390, 844, 2.0).unwrap(); // iPhone 14, @2x
    h.tap_label("plus");                       // élément marqué .label("plus")
    assert!(h.has_text("1"));

    h.tap_text("Tâches");                      // ou par texte affiché
    h.type_text("Acheter du pain");
    h.key(naflow::core::event::Key::Enter);

    h.swipe(Point::new(200.0, 700.0), Point::new(200.0, 150.0), 0.12); // lancé rapide
    h.settle(2.0);                             // laisse finir animations et inertie

    h.screenshot("target/capture.png").unwrap();
}
```

## API de `Headless`

| Méthode | Rôle |
|---|---|
| `new(app, largeur, hauteur, échelle)` | Construit l'app (taille en points logiques) |
| `frame()` | Avance d'une frame (1/60 s) |
| `advance(s)` / `settle(max_s)` | Avance du temps / jusqu'au repos |
| `tap(point)`, `tap_label(l)`, `tap_text(t)` | Tap |
| `swipe(de, à, durée)` | Glissement (l'inertie suit) |
| `type_text(s)`, `key(Key)` | Clavier |
| `set_safe_area(Insets)` | Simule l'encoche et les barres système d'un téléphone |
| `accessibility_tree()` | Arbre lu par TalkBack et VoiceOver ; `.speech()` : une ligne par élément (« Augmenter, bouton ») |
| `accessibility_click(rôle, libellé)` | Double appui d'un lecteur d'écran sur l'élément |
| `set_text_scale(f)` | Simule la taille du texte choisie dans les réglages d'accessibilité |
| `back()` | Bouton retour d'Android : `true` s'il a été traité, `false` si l'app se serait fermée |
| `has_text(t)`, `center_of_label(l)` | Assertions |
| `render()`, `screenshot(chemin)` | Rendu GPU réel → pixels RGBA / PNG |
| `app.with_tree(…)` | Accès bas niveau à l'arbre |

## Commandes du projet

```bash
cargo test --workspace --release                              # tous les tests
cargo run -p naflow-demo --release --bin screenshots -- dir   # captures de la démo
```

> **Linux / CI** : installe `mesa-vulkan-drivers` pour avoir un GPU logiciel.
> Chaque test s'exécute dans son propre thread, donc avec son propre arbre.

## Tests existants (v0.1.0)

| Test | Vérifie |
|---|---|
| `compteur_reagit_aux_taps` | Taps, mise à jour réactive du texte, pluriels |
| `navigation_entre_onglets_sans_fuite` | 60 changements d'écran sans fuite de nœuds ni d'effets |
| `ajout_cochage_suppression_de_taches` | Saisie, Entrée, liste à clés, suppression |
| `edition_de_texte_utf8` | Curseur, effacement, flèches et Début sur du texte accentué avec emoji |
| `liste_virtualisee_et_inertie` | 100 000 lignes, inertie, recyclage |
| `rebond_en_haut_de_liste` | Rebond élastique et retour au repos |
| `animations_a_ressort_convergent` | Une animation demande des frames, puis plus aucune au repos (batterie) |
| `rendu_gpu_pixel_identique` | Rendu GPU déterministe et couleurs exactes au pixel près |
| `naflow-reactive` (6 tests) | Effets, memo, batch, nettoyage, destruction des scopes |
