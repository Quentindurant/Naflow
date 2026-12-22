# Performance

## Méthode

- Binaire : `examples/demo/src/bin/bench.rs`, à lancer avec
  `cargo run -p naflow-demo --release --bin bench`.
- Profil `release` : `lto = "fat"`, `codegen-units = 1`, `opt-level = 3`.
- On mesure le **temps CPU** du moteur (effets, layout, peinture) et, séparément, le rendu
  GPU avec la relecture des pixels.
- On donne la **médiane** sur plusieurs centaines de frames, et le pire cas quand il est
  pertinent.

## Garde-fou en CI : pas de régression sans le voir (B-003)

Le job CI « Performance (comparée à la référence) » compare chaque PR à sa base, et chaque
push sur `main` au commit précédent :

1. il compile le bench de la référence et celui de la révision, **sur la même machine et
   dans le même job** : les machines de la CI varient trop d'un job à l'autre pour comparer
   à des chiffres enregistrés ;
2. il les lance **en alternance, 9 fois chacun**, et garde la meilleure médiane de chaque
   mesure ;
3. il échoue si une mesure est plus lente de **plus de 25 % et de plus de 0,05 ms**.

Le tableau est dans le résumé du job, et les mesures (`nom<TAB>ms`) dans l'artefact
`performance-<commit>`.

Mesures comparées : construction de 5 000 nœuds, frame après un signal, frame au repos,
frame d'inertie, liste virtualisée de 100 000 lignes. Le rendu GPU logiciel n'est pas
comparé (il dépend du pilote).

En local, comme la CI : `scripts/bench-comparer.sh origin/main /tmp/bench` (référence,
dossier de sortie).

Correctif du 2026-12-22 (PR #59) : la référence est compilée dans le même dossier
`target`, et ses sources (`git worktree`) sont plus récentes que celles du checkout. Cargo
pouvait donc garder, pour la copie de travail, des crates du dépôt compilés depuis la
référence, et une régression dans ces crates pouvait passer inaperçue. Le script remet
maintenant à jour la date des sources avant le second build. Les comparaisons des PR
précédentes sont à lire avec cette réserve.

Pourquoi 9 tours et la meilleure médiane ? En local, la médiane d'une même mesure, avec le
même binaire, varie de 0,6 à 1,0 ms d'un lancement à l'autre (deux régimes de la machine).
Sur 3 tours, deux binaires identiques ont montré un écart de 23,5 %, presque le seuil. Sur
9 tours, l'écart reste sous 3 % dans deux essais. Une régression d'essai de 0,3 ms par frame
est détectée sur les 4 mesures concernées (+67 % à +2 300 %).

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

## Couche TypeScript comparée à Rust (2026-12-12)

Même machine (Xeon 2,3 GHz, 4 cœurs, sans GPU), même noyau, même écran écrit en
JavaScript (exécuté par QuickJS) et en Rust. Binaire :
`cargo run -p naflow-js --release --example bench` ; avec le vrai bundle de
`examples/typescript` (produit par esbuild) : `… --example bench -- bundle.js`.
Temps CPU (layout et peinture de la scène compris, rendu GPU exclu : il est identique).
Deux exécutions, médianes :

| Scénario | JavaScript | Rust | Écart |
|---|---|---|---|
| Démarrage d'un compteur (construction + 1re frame, 15 démarrages) | 3,6 – 3,9 ms | 3,3 – 3,6 ms | +0,3 ms |
| Démarrage d'une liste de 1 000 textes | 11,5 – 12,9 ms | 9,3 – 10,1 ms | +2,3 – 2,7 ms |
| Tap → écran mis à jour (relâchement + frame, 300 taps) | 0,009 ms (pire 0,046 – 0,058) | 0,008 ms (pire 0,041 – 0,047) | ≈ 0 |
| Exemple `examples/typescript` (bundle de 9,5 Kio) : démarrage | 5,0 ms | — | — |
| Exemple `examples/typescript` : tap « +1 » | 0,016 ms (pire 0,062) | — | — |

| Taille de l'APK ARM64 (artefacts de la CI, `main` du 2026-12-11) | Octets |
|---|---|
| Démo Rust (`examples/demo`) | 4 440 427 (bibliothèque : 10,4 Mo non compressée) |
| App TypeScript (`examples/typescript`) | 6 078 833 (bibliothèque : 17,7 Mo non compressée) |

Lecture :

- **Fluidité** : un tap coûte le même temps en JavaScript qu'en Rust (le JavaScript ne
  tourne qu'au tap, puis seul le nœud concerné est mis à jour). Le défilement, la mise en
  page et les animations ne passent jamais par le JavaScript (ADR 0012).
- **Démarrage** : le JavaScript ajoute environ 0,3 ms pour un petit écran, et environ
  2,5 ms pour 1 000 éléments (description JSON puis construction). C'est négligeable devant
  le démarrage d'une app (à mesurer sur appareil).
- **Taille** : l'APK TypeScript pèse environ 1,6 Mo de plus que la démo Rust. La
  différence vient surtout de QuickJS et de serde_json. Les deux apps n'ont pas les mêmes
  écrans, donc l'écart est un ordre de grandeur, pas une mesure exacte.
- Non mesuré : la mémoire (à mesurer sur appareil avec `dumpsys meminfo` ; l'écart de
  mémoire résidente du processus sur ce serveur n'est pas fiable) et le démarrage à froid
  sur téléphone.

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
