#!/usr/bin/env bash
# Construit l'APK Android de la démo (ARM64), signé avec une clé de développement.
# Prérequis : Android SDK + NDK (ANDROID_HOME / ANDROID_NDK_ROOT), `cargo install cargo-apk`,
#             `rustup target add aarch64-linux-android`.
# Usage : scripts/build-android.sh [paquet]   puis   adb install -r target/release/apk/*.apk
set -euo pipefail
PKG="${1:-naflow-demo}"
cd "$(dirname "$0")/.."

export ANDROID_HOME="${ANDROID_HOME:-/opt/android-sdk}"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
if [ -z "${ANDROID_NDK_ROOT:-}" ]; then
  ANDROID_NDK_ROOT="$(ls -d "$ANDROID_HOME"/ndk/* | sort -V | tail -1)"
fi
export ANDROID_NDK_ROOT ANDROID_NDK_HOME="$ANDROID_NDK_ROOT"

# Clé de développement (NE PAS utiliser pour publier sur le Play Store).
KEYSTORE="${CARGO_APK_RELEASE_KEYSTORE:-$HOME/.android/naflow-dev.keystore}"
if [ ! -f "$KEYSTORE" ]; then
  mkdir -p "$(dirname "$KEYSTORE")"
  keytool -genkeypair -v -keystore "$KEYSTORE" -storepass android -keypass android \
    -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 \
    -dname "CN=Naflow Dev,O=Naflow,C=FR" >/dev/null 2>&1
fi
export CARGO_APK_RELEASE_KEYSTORE="$KEYSTORE"
export CARGO_APK_RELEASE_KEYSTORE_PASSWORD="${CARGO_APK_RELEASE_KEYSTORE_PASSWORD:-android}"

cargo apk build -p "$PKG" --lib --release
ls -lh target/release/apk/*.apk
