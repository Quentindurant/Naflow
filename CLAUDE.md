# Naflow — consignes pour les agents (Claude et autres)

Naflow est un framework d'apps mobiles : **noyau en Rust** (rendu GPU wgpu, layout taffy,
texte cosmic-text, réactivité à signaux), Android et iOS. Objectif : faire mieux que
Flutter et React Native, et rendre trivial le passage d'un projet web/TypeScript
(Next.js, NestJS) à une app mobile. Lis [docs/vision.md](docs/vision.md).

## Langue
Tout en **français** : docs, commentaires, messages de commit, PR, CHANGELOG.

## Avant de coder
1. [docs/agent/PRIORITES.md](docs/agent/PRIORITES.md) : les souhaits du propriétaire du projet, **prioritaires sur tout le reste**.
2. [docs/agent/BACKLOG.md](docs/agent/BACKLOG.md) : le travail à faire, priorisé.
3. [docs/roadmap.md](docs/roadmap.md), [CONTRIBUTING.md](CONTRIBUTING.md), les [ADR](docs/adr/README.md) (décisions à respecter) et les [RFC](docs/rfc/README.md).

## Règles non négociables
- **Le noyau reste en Rust** ([ADR 0010](docs/adr/0010-noyau-rust-langages-en-couches.md)). Rien de ce qui touche une frame ne dépend d'un langage invité.
- `cargo test --workspace --release` doit passer, **sans aucun avertissement** du compilateur ; `cargo fmt --all` et `cargo clippy --workspace --all-targets -- -D warnings` aussi (job CI « Qualité »).
- Tout nouveau comportement a un test (headless pour l'interface : `naflow::headless::Headless`).
- Toute affirmation de performance a une mesure (`cargo run -p naflow-demo --release --bin bench`).
- Changement visuel : régénère les captures (`--bin screenshots -- screenshots`) et **regarde-les**.
- Commits **Conventional Commits** en français, une entrée sous `## [Unreleased]` du CHANGELOG pour tout changement visible.
- Une décision structurante → un ADR. Une grosse fonctionnalité → une RFC **avant** le code.
- Ne pas affirmer ce qui n'est pas vérifié : mets à jour [docs/verification.md](docs/verification.md) honnêtement (compile seulement ≠ testé sur appareil).
- Ne jamais pousser de secrets, ne jamais forcer (`--force`) sur `main`, ne jamais changer la licence.

## Commandes
```bash
scripts/install-deps-linux.sh                                      # à lancer d'abord dans un conteneur neuf (≈ 30 s)
cargo test --workspace --release                                   # tests (GPU logiciel : mesa-vulkan-drivers)
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings   # format et lint (vérifiés en CI)
cargo run -p naflow-demo --release --bin bench                     # performances
cargo run -p naflow-demo --release --bin screenshots -- screenshots
scripts/build-android.sh                                           # APK de la démo, via la CLI naflow (SDK/NDK dans /opt/android-sdk)
cargo run -p naflow-cli --release -- doctor                       # vérifie l'environnement Android
cargo test -p naflow-js --release --test typescript -- --ignored   # app TypeScript de bout en bout (Node requis)
cargo check -p naflow-demo --target aarch64-apple-ios              # iOS : macOS seulement (ring compile du C, ADR 0019) ; la CI le fait
```

## Pièges connus
- Ne jamais écrire un signal pendant un emprunt de l'arbre (`with_tree`) : panique de ré-entrance.
- Les conteneurs suivent la sémantique React Native (`flex_shrink: 0`, `min_size: 0`) : voir [ADR 0004](docs/adr/0004-taffy-flexbox-react-native.md).
- Chaque test headless tourne dans son propre thread (arbre local au thread) ; dans un même thread, appelle `naflow::core::tree::reset_tree()` entre deux apps.
- Pousser un tag git est refusé depuis les sessions cloud : c'est le propriétaire qui pousse les tags de version.
