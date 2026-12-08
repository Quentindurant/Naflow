# Performance

## Méthode

- Binaire : `examples/demo/src/bin/bench.rs`, à lancer avec
  `cargo run -p naflow-demo --release --bin bench`.
- Profil `release` : `lto = "fat"`, `codegen-units = 1`, `opt-level = 3`.
- On mesure le **temps CPU** du moteur (effets, layout, peinture) et, séparément, le rendu
  GPU avec la relecture des pixels.
- On donne la **médiane** sur plusieurs centaines de frames, et le pire cas quand il est
  pertinent.

## Résultats v0.1.0 (2026-12-08)

Machine : Intel Xeon 2,3 GHz, 4 cœurs (serveur), **sans GPU**. Le rendu GPU est donc
logiciel (llvmpipe/lavapipe).

| Scénario | Résultat |
|---|---|
| Construction + premier layout de 5 003 nœuds | 35 – 41 ms |
| Frame après changement d'un signal (effets + layout + peinture) | 0,71 – 0,73 ms |
| Frame de défilement inertiel (≈ 100 nœuds visibles peints) | 0,48 ms |
| Frame sans changement | 0,48 ms, mais `needs_frame() = false` donc jamais dessinée en pratique |
| Rendu GPU logiciel 1170×2532 + relecture | 8,5 – 22,7 ms, 182 primitives, **1 draw call** |
| Liste virtualisée de 100 000 lignes, frame d'inertie | médiane 0,022 – 0,035 ms, pire 0,2 – 0,4 ms, 171 nœuds en mémoire |
| Taille de l'APK ARM64 (démo complète, polices incluses) | 4,2 Mo |

Repères : une frame dure 16,7 ms à 60 Hz et 8,3 ms à 120 Hz. Les écarts entre deux
exécutions viennent de la machine partagée.

## À mesurer (nécessite des appareils)

| Mesure | Outil prévu |
|---|---|
| Démarrage à froid (tap sur l'icône → première frame) | `adb shell am start -W`, Instruments |
| Temps GPU réel par frame | Android GPU Inspector, Xcode GPU capture |
| Mémoire résidente | `dumpsys meminfo`, Instruments |
| Consommation au repos | Battery Historian |

## Pistes d'optimisation connues

1. **Peinture incrémentale** : aujourd'hui toute la scène est repeinte à chaque frame
   demandée. Repeindre seulement les zones modifiées réduirait encore le coût de la frame.
2. **Cache des buffers d'instances GPU** entre deux frames identiques.
3. **Layout** : ne recalculer que les sous-arbres marqués comme sales (taffy le fait en
   partie grâce à son cache).
