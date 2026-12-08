# Déployer sur Android

> État : l'APK est **construit, signé et inspecté** (manifeste, symboles exportés), mais il
> **n'a pas encore été lancé sur un appareil** (voir [verification.md](../verification.md)).

## Prérequis (une seule fois)

```bash
rustup target add aarch64-linux-android
cargo install cargo-apk
# Android SDK (platform 34 + build-tools) et NDK : via Android Studio ou sdkmanager
export ANDROID_HOME=$HOME/Android/Sdk               # adapte le chemin
export ANDROID_NDK_ROOT=$ANDROID_HOME/ndk/<version>
```

Java (fourni avec Android Studio) est encore nécessaire pour `keytool` et `apksigner`. La
[RFC 0001](../rfc/0001-cli-naflow.md) prévoit de supprimer cette dépendance.

## Construire et installer

```bash
scripts/build-android.sh                    # → target/release/apk/naflow-demo.apk
adb install -r target/release/apk/naflow-demo.apk
adb logcat | grep -iE "naflow|rust"          # logs
```

Pour ton app : `scripts/build-android.sh mon-app` (nom du paquet Cargo).

## Configuration (`Cargo.toml` de l'app)

```toml
[package.metadata.android]
package = "fr.exemple.monapp"        # identifiant unique sur le Play Store
build_targets = ["aarch64-linux-android"]   # + "armv7-linux-androideabi", "x86_64-linux-android"

[package.metadata.android.sdk]
min_sdk_version = 26                 # Android 8.0
target_sdk_version = 34

[package.metadata.android.application]
label = "Mon App"
theme = "@android:style/Theme.DeviceDefault.Light.NoActionBar"

[package.metadata.android.application.activity]
config_changes = "orientation|screenSize|screenLayout|keyboardHidden|keyboard|uiMode|density"
```

## Version de l'app

- `versionName` = la version SemVer du paquet (`0.1.0`).
- `versionCode` est calculé automatiquement par cargo-apk :
  `1 << 24 | majeur << 16 | mineur << 8 | correctif`. Par exemple, `0.1.0` donne
  `16777472`. Chaque composant doit rester ≤ 255. Les détails sont dans
  [VERSIONING.md](../../VERSIONING.md).

## Signature

| Usage | Clé |
|---|---|
| Développement | `~/.android/naflow-dev.keystore`, générée automatiquement par le script (mot de passe `android`) |
| Publication | **Ta propre clé**, à garder précieusement : `CARGO_APK_RELEASE_KEYSTORE=/chemin/cle.jks CARGO_APK_RELEASE_KEYSTORE_PASSWORD=… scripts/build-android.sh` |

⚠️ Si tu perds la clé de publication, tu ne peux plus mettre ton app à jour sur le Play
Store (sauf avec la signature gérée par Google Play, activée par défaut pour les nouvelles
apps).

## Publication sur Google Play (manuelle pour l'instant)

1. Google Play exige le format **AAB** pour les nouvelles apps : ce n'est pas encore produit
   automatiquement (prévu dans la [RFC 0001](../rfc/0001-cli-naflow.md), phase 2).
2. En attendant, l'APK convient aux tests internes, à la distribution directe et à
   Firebase App Distribution.

## CI

Le workflow GitHub Actions `release.yml` construit l'APK à chaque tag `vX.Y.Z` et l'attache
à la release GitHub. Pour signer avec ta vraie clé, ajoute les secrets du dépôt :
- `ANDROID_KEYSTORE_BASE64` : `base64 -w0 cle.jks` ;
- `ANDROID_KEYSTORE_PASSWORD`.

Sans ces secrets, une clé de développement jetable est utilisée et la release l'indique.
