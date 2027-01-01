# Déployer sur iOS

> État : le code **compile** pour `aarch64-apple-ios` et `aarch64-apple-ios-sim`. La démo
> est lancée sur un **simulateur iPhone** par la CI macOS
> ([ADR 0017](../adr/0017-ios-simulateur-en-ci.md), job « iOS sur simulateur », encore
> facultatif). Elle n'a **jamais tourné sur un iPhone réel** (voir
> [verification.md](../verification.md)).

## Pourquoi un Mac ?

La compilation finale (édition de liens avec le SDK iOS) et la signature demandent les
outils d'Apple (Xcode), dont la licence limite l'usage aux ordinateurs Apple. Les
alternatives sont un Mac dans le cloud ou un runner macOS de GitHub Actions. Même
`cargo check` demande désormais un Mac : le client `fetch` (`ring`) compile du C avec les
outils d'Apple ([ADR 0019](../adr/0019-fetch-ios-confiance-du-systeme.md)). La CI de
Naflow compile donc iOS sur ses runners macOS, gratuits pour un dépôt public.

## Prérequis

```bash
xcode-select --install          # ou Xcode complet depuis l'App Store
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
```

## Simulateur

```bash
scripts/build-ios.sh "iPhone 15"
```

Le script :
1. compile la démo pour le simulateur ;
2. assemble `Naflow.app` (binaire + `Info.plist` généré, avec la version lue dans `Cargo.toml`) ;
3. signe en ad hoc (`codesign -s -`) ;
4. démarre le simulateur, installe l'app et la lance.

### Sans Mac : la CI

À chaque push, le job « iOS sur simulateur » de la CI (runner `macos-latest`, gratuit pour
un dépôt public) lance `scripts/essai-simulateur-ios.sh`. Le script :
1. assemble `Naflow.app` (`scripts/build-ios.sh --app-seulement`) ;
2. démarre le premier iPhone du runtime iOS le plus récent, installe et lance l'app ;
3. attend dans son journal la ligne `naflow : première image affichée` ;
4. vérifie la capture d'écran (pas vide), l'absence de panique, et que l'app tourne encore.

Le journal et la capture sont joints au job (artefact `ios-simulateur-…`). Sur un Mac, le
même script marche en local : `scripts/essai-simulateur-ios.sh`.

L'exemple TypeScript passe par le même essai :
`scripts/essai-simulateur-ios.sh --projet examples/typescript --attendu "[js] Accueil affiché"`.
`naflow bundle` y compile le TypeScript, puis cargo construit le binaire. L'essai vérifie que
le `console.log` de l'app arrive dans son journal.

### Une app TypeScript (`naflow new --typescript`)

```bash
scripts/build-ios.sh --projet chemin/vers/mon-app "iPhone 15"   # depuis le dépôt Naflow
```

Chaque app générée porte, dans son `Cargo.toml`, le `[patch.crates-io]` de `wgpu-hal` qui
corrige le simulateur ([ADR 0018](../adr/0018-wgpu-hal-corrige-pour-le-simulateur-ios.md)).
Sans lui, l'app avorte au lancement sur le simulateur.

## iPhone réel

1. Crée un compte Apple Developer (gratuit pour tester sur ton propre iPhone, 99 $/an pour
   publier).
2. Compile : `cargo build -p naflow-demo --release --target aarch64-apple-ios`.
3. La voie la plus simple aujourd'hui : un petit projet Xcode « App » dont l'exécutable est
   remplacé par le binaire Rust (ou lié à la bibliothèque statique). Xcode gère alors la
   signature et le profil de provisioning.
4. La [RFC 0001](../rfc/0001-cli-naflow.md) (phase 3) prévoit `naflow build ios` et
   `naflow publish ios` pour supprimer cette étape.

## Points d'attention iOS
- La police système de repli est lue dans `/System/Library/Fonts`.
- `UILaunchScreen` est obligatoire pour l'affichage plein écran (sinon l'app est affichée
  en mode compatibilité).
- La safe area (encoche, Dynamic Island) n'est pas encore gérée ([roadmap](../roadmap.md)).
