# Déployer sur Android

> État : l'APK est **construit, signé et inspecté** (manifeste, symboles exportés), mais il
> **n'a pas encore été lancé sur un appareil** (voir [verification.md](../verification.md)).

## Prérequis (une seule fois)

```bash
naflow doctor              # vérifie Rust, cibles, cargo-apk, Java, SDK, NDK, plateforme, adb
naflow doctor --corriger   # installe les cibles Rust et cargo-apk s'ils manquent
```

Le SDK et le NDK s'installent avec Android Studio (*SDK Manager*) ou `sdkmanager` ;
`naflow doctor` donne le paquet exact à installer. Java (fourni avec Android Studio) est
encore nécessaire pour `keytool` et `apksigner`. La [RFC 0001](../rfc/0001-cli-naflow.md)
prévoit de supprimer cette dépendance.

## Construire, installer, lancer

```bash
naflow run android                  # compile, installe et lance sur le téléphone branché
naflow run android --journaux       # … puis affiche les journaux de l'app
naflow build android                # seulement l'APK : target/release/apk/<nom>.apk
naflow build android --debug        # build de débogage
```

Dans ce dépôt, pour la démo : `naflow -C examples/demo build android` (ou
`scripts/build-android.sh`).

## Configuration

Elle se fait dans [`naflow.toml`](../guide/naflow-toml.md), pas dans `Cargo.toml` :

```toml
[app]
nom = "Mon App"
identifiant = "fr.exemple.monapp"    # identifiant unique sur le Play Store
version = "1.0.0"

[android]
sdk_min = 26                         # Android 8.0
sdk_cible = 34
architectures = ["arm64"]            # + "armv7" (vieux téléphones), "x86_64" (émulateur sur PC)
```

`naflow sync` (lancé aussi par chaque `naflow build`) en déduit le bloc
`[package.metadata.android]` de `Cargo.toml`, que lit cargo-apk : identifiant, nom,
permissions des modules, liens profonds, trafic HTTP interdit, architectures.

## Version de l'app

- `versionName` = la version SemVer du paquet (`0.1.0`).
- `versionCode` est calculé automatiquement par cargo-apk :
  `1 << 24 | majeur << 16 | mineur << 8 | correctif`. Par exemple, `0.1.0` donne
  `16777472`. Chaque composant doit rester ≤ 255. Les détails sont dans
  [VERSIONING.md](../../VERSIONING.md).

## Signature

| Usage | Clé |
|---|---|
| Développement | `~/.android/naflow-dev.keystore`, générée automatiquement au premier `naflow build android` (mot de passe `android`) |
| Publication | **Ta propre clé**, à garder précieusement : `CARGO_APK_RELEASE_KEYSTORE=/chemin/cle.jks CARGO_APK_RELEASE_KEYSTORE_PASSWORD=… naflow build android` |

⚠️ Si tu perds la clé de publication, tu ne peux plus mettre ton app à jour sur le Play
Store (sauf avec la signature gérée par Google Play, activée par défaut pour les nouvelles
apps).

## Publication sur Google Play (manuelle pour l'instant)

1. Google Play exige le format **AAB** pour les nouvelles apps : ce n'est pas encore produit
   automatiquement (prévu dans la [RFC 0001](../rfc/0001-cli-naflow.md), phase 2).
2. En attendant, l'APK convient aux tests internes, à la distribution directe et à
   Firebase App Distribution.

## CI : un APK à chaque push

Dans le dépôt de ton app, l'**action Naflow** construit l'APK à chaque push (l'équivalent
d'EAS Build). Un projet créé par `naflow new` a déjà ce workflow :
voir [github-actions.md](github-actions.md).

Pour signer avec ta vraie clé, ajoute ces secrets au dépôt :
- `ANDROID_KEYSTORE_BASE64` : `base64 -w0 cle.jks` ;
- `ANDROID_KEYSTORE_PASSWORD`.

Sans ces secrets, une clé de développement jetable est utilisée, et l'action le signale.

Dans le dépôt de Naflow, `release.yml` fait de même pour la démo à chaque version
`vX.Y.Z`, et attache l'APK à la release GitHub.
