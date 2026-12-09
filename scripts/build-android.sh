#!/usr/bin/env bash
# Construit l'APK Android signé d'un projet du dépôt avec la CLI naflow (docs/guide/cli.md).
# Usage : scripts/build-android.sh [dossier]     (par défaut : examples/demo)
# Clé : CARGO_APK_RELEASE_KEYSTORE et CARGO_APK_RELEASE_KEYSTORE_PASSWORD si définies,
#       sinon une clé de développement (~/.android/naflow-dev.keystore, à ne pas publier).
set -euo pipefail
cd "$(dirname "$0")/.."
DIR="${1:-examples/demo}"
cargo build --quiet -p naflow-cli --release
target/release/naflow -C "$DIR" build android
