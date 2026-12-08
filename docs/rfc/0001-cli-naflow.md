# RFC 0001 — CLI `naflow` : du code au store en une commande

| | |
|---|---|
| **Statut** | Proposée |
| **Date** | 2026-12-08 |
| **Version cible** | 0.3 → 0.6 (les commandes de build arrivent d'abord via la GitHub Action de la RFC 0003) |
| **Remplace** | `scripts/build-android.sh`, `scripts/build-ios.sh` |

## Problème

Aujourd'hui, publier une app mobile demande de maîtriser Gradle, Android Studio, Xcode,
CocoaPods, les keystores, les certificats, les profils de provisioning et deux consoles de
store. C'est la raison numéro 1 pour laquelle on se rabat sur une PWA.

Naflow construit déjà un APK sans Gradle ni Java côté code (`cargo-apk` + NativeActivity).
Il faut maintenant rendre tout le parcours **trivial**.

## Objectif

```bash
cargo install naflow-cli

naflow doctor               # vérifie et installe ce qui manque (cibles Rust, SDK/NDK…)
naflow new mon-app          # crée un projet prêt à lancer
naflow dev                  # desktop, avec rechargement
naflow dev android          # compile, installe sur le téléphone branché, lance, logs
naflow dev ios              # idem sur simulateur ou iPhone (macOS)
naflow build android        # APK + AAB signés
naflow build ios            # IPA signée (macOS)
naflow publish android      # envoi sur Google Play (piste interne par défaut)
naflow publish ios          # envoi sur TestFlight
naflow icons icone.png      # génère toutes les icônes et l'écran de lancement
naflow web https://…        # voir RFC 0002
```

Critère de réussite : **moins de 10 minutes** entre « je n'ai rien d'installé » et « l'app
tourne sur mon téléphone Android », sans ouvrir Android Studio.

## Configuration unique : `naflow.toml`

```toml
[app]
name = "Mon App"
id = "fr.monentreprise.monapp"     # package Android = bundle id iOS
version = "1.2.0"                  # SemVer, voir VERSIONING.md
icon = "assets/icone.png"          # 1024×1024, les déclinaisons sont générées
theme_color = "#6750A4"

[android]
min_sdk = 26
permissions = ["INTERNET"]

[ios]
min_ios = "14.0"
team_id = "ABCDE12345"             # équipe Apple Developer

[signing]
# Jamais de secret dans ce fichier : variables d'environnement ou trousseau système.
android_keystore = "env:NAFLOW_ANDROID_KEYSTORE"
```

## Conception

### Android (entièrement faisable sous Linux, macOS ou Windows)
- **Build** : cross-compilation Rust → `.so`, puis assemblage APK/AAB. À court terme on
  s'appuie sur `cargo-apk` ; à moyen terme on assemble et signe nous-mêmes en Rust, pour ne
  plus dépendre de Java (`apksigner`). Le projet `xbuild` (rust-mobile) a montré que c'est
  faisable : à évaluer, voire à réutiliser.
- **AAB** : Google Play exige le format AAB pour les nouvelles apps, il faut donc le produire.
- **SDK/NDK** : `naflow doctor` les télécharge (sdkmanager) dans `~/.naflow/`.
- **Publication** : API Google Play Developer (compte de service JSON), envoi sur la piste
  `internal` par défaut.

### iOS
- **Contrainte réelle** : compiler et signer pour iOS demande le SDK d'Apple, et la licence
  Xcode limite son usage aux ordinateurs Apple. La voie officielle est donc un Mac, ou un
  runner macOS en CI (GitHub Actions).
- **Build** : `cargo build --target aarch64-apple-ios`, assemblage du `.app` (Info.plist
  généré depuis `naflow.toml`), signature (`codesign`), puis `.ipa`.
- **Publication** : App Store Connect / TestFlight avec une clé d'API App Store Connect.
- **Piste à étudier** : `rcodesign` (apple-codesign, écrit en Rust) sait signer hors macOS.
  Il faut vérifier jusqu'où on peut aller légalement et techniquement sans Mac.

### Traçabilité intégrée
- `versionCode` Android et `CFBundleVersion` iOS sont dérivés automatiquement de la version
  SemVer et du numéro de build ([VERSIONING.md](../../VERSIONING.md)).
- Le hash du commit git est embarqué dans le binaire et affichable dans l'app.
- Chaque `naflow publish` écrit une ligne dans `naflow-releases.log` : version, commit,
  store, piste et date.

## Phases

> Réordonnées le 2026-12-08 : le build, la signature et la publication arrivent d'abord
> dans la GitHub Action de la [RFC 0003](0003-depot-github-vers-app.md) (0.3 – 0.4) ; les
> commandes locales suivent en 0.6.

| Phase | Contenu | Version |
|---|---|---|
| 1 | `naflow new`, `naflow dev` (desktop + Android), `naflow build android` (APK) | 0.6 |
| 2 | `naflow doctor`, `naflow icons`, AAB, `naflow publish android` | 0.4 (AAB et publication via l'Action) · 0.6 (CLI) |
| 3 | `naflow dev ios`, `naflow build ios`, `naflow publish ios` (macOS) | 0.4 (via l'Action) · 0.6 (CLI) |
| 4 | Signature et assemblage 100 % Rust (sans Java), étude iOS hors Mac | 0.7+ |

## Alternatives écartées
- **Générer un projet Gradle/Xcode et laisser l'utilisateur s'en occuper** : c'est
  exactement la complexité qu'on veut supprimer.
- **Build cloud obligatoire (façon EAS)** : pratique, mais crée une dépendance et un coût.
  On pourra le proposer en option, jamais l'imposer.

## Questions ouvertes
- Réutiliser `xbuild` ou écrire notre propre assembleur APK/AAB ?
- Faut-il proposer un service de build iOS hébergé pour ceux qui n'ont pas de Mac ?
- Comment stocker les secrets de signature : trousseau système ou variables d'environnement ?
