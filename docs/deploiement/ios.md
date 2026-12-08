# Déployer sur iOS

> État : le code **compile** pour `aarch64-apple-ios` et `aarch64-apple-ios-sim`, mais il
> **n'a pas encore été lancé** sur un simulateur ou un iPhone : il faut un Mac (voir
> [verification.md](../verification.md)). Le script `scripts/build-ios.sh` n'est pas testé.

## Pourquoi un Mac ?

La compilation finale (édition de liens avec le SDK iOS) et la signature demandent les
outils d'Apple (Xcode), dont la licence limite l'usage aux ordinateurs Apple. Les
alternatives sont un Mac dans le cloud ou un runner macOS de GitHub Actions. La CI de
Naflow vérifie la compilation iOS avec `cargo check`, qui ne demande pas de Mac (seule
l'édition de liens en demande un). Elle tourne donc sur Linux, car les runners macOS de
GitHub sont parfois indisponibles.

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
