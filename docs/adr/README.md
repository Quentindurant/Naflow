# Décisions d'architecture (ADR)

Un **ADR** (*Architecture Decision Record*) explique une décision technique importante :
le contexte, ce qui a été choisi, les conséquences et les alternatives écartées. Une
décision acceptée n'est jamais modifiée : si elle change, on écrit un nouvel ADR qui la
**remplace**, et on met à jour le statut de l'ancien.

| N° | Décision | Statut | Date |
|---|---|---|---|
| [0001](0001-rust-et-rendu-propre.md) | Rust et rendu propre plutôt que widgets natifs | Acceptée | 2026-12-08 |
| [0002](0002-reactivite-grain-fin.md) | Réactivité à grain fin (signaux) plutôt que DOM virtuel | Acceptée | 2026-12-08 |
| [0003](0003-wgpu-ubershader.md) | wgpu et un ubershader unique (1 draw call par frame) | Acceptée | 2026-12-08 |
| [0004](0004-taffy-flexbox-react-native.md) | Layout flexbox (taffy) avec la sémantique de React Native | Acceptée | 2026-12-08 |
| [0005](0005-texte-cosmic-text.md) | cosmic-text et police Inter embarquée | Acceptée | 2026-12-08 |
| [0006](0006-winit-nativeactivity.md) | winit + NativeActivity : zéro Java/Kotlin | Acceptée | 2026-12-08 |
| [0007](0007-tests-headless.md) | Tests d'interface headless avec rendu GPU logiciel | Acceptée | 2026-12-08 |
| [0008](0008-melange-srgb.md) | Mélange des couleurs dans l'espace sRGB | Acceptée | 2026-12-08 |
| [0009](0009-version-unique-tracabilite.md) | Version unique et traçabilité totale | Acceptée | 2026-12-08 |
| [0010](0010-noyau-rust-langages-en-couches.md) | Le noyau reste en Rust ; les autres langages s'y branchent par des couches | Acceptée | 2026-12-09 |
| [0011](0011-coque-web-android-dex-embarque.md) | Coque web Android : classe Java compilée en dex embarqué (sans Gradle), JNI confiné (coque : `naflow-web-android` ; modules : `naflow-android`, amendement du 2026-12-16) | Acceptée, amendée | 2026-12-09 |
| [0012](0012-typescript-quickjs-reactivite-cote-js.md) | Apps en TypeScript : QuickJS embarqué, réactivité côté JS (cellules), structure de projet imposée façon Next.js | Acceptée | 2026-12-11 |
| [0013](0013-parseur-oxc-analyse-next.md) | Analyse des projets Next.js avec le parseur `oxc` (crate `naflow-next`) | Acceptée | 2026-12-19 |
| [0014](0014-file-du-thread-de-l-interface.md) | File du thread de l'interface : revenir sur l'interface depuis un autre thread (`naflow_core::ui`) | Acceptée | 2026-12-22 |
| [0015](0015-demande-de-permission-android.md) | Demande de permission sur Android : `requestPermissions` et focus de la fenêtre (sans `Fragment`, sans `unsafe`) | Acceptée | 2026-12-23 |
| [0016](0016-fetch-android-certificats-et-liaison.md) | `fetch` sur Android : certificats du système, et client lié seulement s'il sert | Acceptée | 2026-12-29 |
| [0017](0017-ios-simulateur-en-ci.md) | iOS testé sur un simulateur iPhone en CI macOS, sans projet Xcode | Acceptée | 2026-12-31 |
| [0018](0018-wgpu-hal-corrige-pour-le-simulateur-ios.md) | Copie corrigée de `wgpu-hal` 31.0.1 pour le simulateur iOS | Acceptée | 2026-12-31 |
| [0019](0019-fetch-ios-confiance-du-systeme.md) | `fetch` sur iOS : la confiance TLS jugée par le système | Acceptée | 2027-01-01 |
| [0020](0020-accessibilite-accesskit.md) | Accessibilité : un arbre déduit dans le noyau, au format d'AccessKit | Acceptée | 2027-01-02 |

## Modèle

```markdown
# ADR NNNN — Titre

| Statut | Date |
|---|---|
| Proposée / Acceptée / Remplacée par NNNN | AAAA-MM-JJ |

## Contexte
## Décision
## Conséquences
## Alternatives écartées
```
