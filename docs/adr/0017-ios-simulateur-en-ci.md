# ADR 0017 — iOS testé sur un simulateur iPhone en CI macOS, sans projet Xcode

| Statut | Date |
|---|---|
| Acceptée | 2026-12-31 |

## Contexte
Jusqu'ici, iOS n'était vérifié que par `cargo check` sur Linux. L'édition de liens et le
lancement demandent les outils d'Apple, donc un Mac (voir
[deploiement/ios.md](../deploiement/ios.md)). Aucune ligne de Naflow n'avait tourné sur
iOS. Le propriétaire demande qu'iOS soit vraiment testé, sans Mac (priorité 9). Le dépôt
est public : les runners `macos-latest` de GitHub Actions sont gratuits, et ils ont Xcode
et des simulateurs iPhone.

Trois questions se posaient :
1. Comment assembler l'app sans projet Xcode ?
2. Comment la signer ?
3. Comment savoir, sans écran, qu'elle s'affiche ?

## Décision
- **Le bundle `.app` est assemblé à la main** par `scripts/build-ios.sh` : le binaire de
  `cargo build --target aarch64-apple-ios-sim` est copié dans `Naflow.app`, avec un
  `Info.plist` généré (version lue dans `Cargo.toml`, `UILaunchScreen` pour le plein
  écran). Pas de projet Xcode ni de `xcodebuild`. L'option `--app-seulement` s'arrête après
  la signature.
- **Signature ad hoc** (`codesign --sign -`) : le simulateur l'accepte, sans compte Apple
  ni certificat. Un iPhone réel la refuse : il faudra un compte Apple Developer
  (A-FAIRE-PROPRIETAIRE, priorité 14) et un profil de provisioning.
- **Journal** : sur iOS, `naflow-shell` installe un journal minimal vers la sortie
  d'erreur (sans nouvelle dépendance). `xcrun simctl launch --stderr=fichier` le récupère.
  Le shell écrit une seule fois `naflow : première image affichée (L×H px)` après la
  première image présentée, sur toutes les plateformes.
- **Essai sans écran** : `scripts/essai-simulateur-ios.sh` choisit le premier iPhone du
  runtime iOS le plus récent, le démarre (`simctl boot`, `bootstatus`), puis installe et
  lance l'app. Ensuite, il attend le repère (2 minutes au plus) et vérifie :
  - qu'aucune panique n'est écrite ;
  - que la capture (`simctl io screenshot`) n'est pas vide sous la barre d'état
    (`scripts/verifier-capture.py`, bibliothèque standard de Python) ;
  - que l'app tourne encore.
  Le journal et la capture sont joints au job.
- **Job `ios-simulateur` en `continue-on-error`** tant qu'il n'a pas fait ses preuves.
  Après plusieurs passages verts d'affilée, il deviendra obligatoire (B-107c).

## Conséquences
- iOS est exécuté à chaque push : la démo est lancée, pas seulement compilée.
- **Un simulateur n'est pas un iPhone.** Le GPU passe par le Metal du Mac, et la mémoire,
  les capteurs et les performances diffèrent. `docs/verification.md` le dit pour chaque
  ligne concernée.
- Le job coûte environ un runner macOS par push. C'est gratuit pour un dépôt public, mais
  ces runners sont plus lents et parfois indisponibles. C'est pourquoi le job est d'abord
  facultatif.
- La suite : l'exemple TypeScript sur le simulateur (B-107b), puis `fetch` sur iOS
  (B-106e2), vérifié de la même façon.

## Alternatives écartées
- **Projet Xcode généré + `xcodebuild`** : plus proche d'une vraie app iOS, mais il
  faut écrire un `.xcodeproj` (ou XcodeGen, une dépendance de plus) et son format change
  avec Xcode. C'est à reprendre pour `naflow build ios` et la publication.
- **`cargo-bundle` ou `cargo-mobile2`** : outils tiers de plus, et du code de plus à
  auditer. Le bundle du simulateur tient en quelques lignes de shell.
- **Crate `oslog` pour le journal** : c'est le journal unifié d'Apple, plus propre sur un
  iPhone. Mais c'est une dépendance de plus, et `simctl --stderr` suffit pour la CI. À
  revoir avec le débogage sur iPhone réel.
- **Tests UI XCTest** : ils demandent un projet Xcode. Trop tôt pour cette étape.
