#!/usr/bin/env bash
# Construit une app Naflow pour le SIMULATEUR iOS, l'installe et la lance (ADR 0017).
# Exercé par la CI sur macOS (job « iOS sur simulateur », scripts/essai-simulateur-ios.sh) ;
# jamais sur un iPhone réel.
# Prérequis : Xcode + `rustup target add aarch64-apple-ios-sim` (Mac Apple Silicon)
#             ou `x86_64-apple-ios` (Mac Intel) ; Node pour une app TypeScript.
# Usage : scripts/build-ios.sh [options] [appareil-simulé]     ex. scripts/build-ios.sh "iPhone 15"
#   --app-seulement     assemble et signe l'app, sans la lancer (son chemin sur la dernière ligne)
#   --projet <dossier>  une autre app que la démo : une app TypeScript (ex. examples/typescript,
#                       son TypeScript compilé par `naflow bundle`) ou une app Rust
#                       (ex. examples/essai-modules), puis son binaire par cargo
#   --id <identifiant>  identifiant de l'app (par défaut : dev.naflow.demo, ou celui du projet)
#   --nom <nom>         nom affiché (par défaut : celui du projet)
# Pour un vrai iPhone : il faut signer avec ton équipe Apple (voir docs/deploiement/ios.md).
set -euo pipefail
cd "$(dirname "$0")/.."
RACINE="$PWD"

APP_SEULEMENT=0
PROJET=""
BUNDLE_ID=""
NOM=""
while [ $# -gt 0 ]; do
  case "$1" in
    --app-seulement) APP_SEULEMENT=1; shift ;;
    --projet) PROJET="$2"; shift 2 ;;
    --id) BUNDLE_ID="$2"; shift 2 ;;
    --nom) NOM="$2"; shift 2 ;;
    -*) echo "option inconnue : $1" >&2; exit 2 ;;
    *) break ;;
  esac
done
DEVICE="${1:-iPhone 15}"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)   # traçabilité : même version partout
BUILD="${NAFLOW_BUILD_NUMBER:-1}"
if [ "$(uname -m)" = "arm64" ]; then TARGET=aarch64-apple-ios-sim; else TARGET=x86_64-apple-ios; fi
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$RACINE/target}"

if [ -z "$PROJET" ]; then
  # La démo, membre de l'espace de travail.
  BIN=naflow-demo
  APP_NAME="Naflow"
  BUNDLE_ID="${BUNDLE_ID:-dev.naflow.demo}"
  NOM="${NOM:-Naflow Démo}"
  cargo build -p naflow-demo --bin "$BIN" --release --target "$TARGET"
else
  PAQUET=$(sed -n '/^\[package\]/,/^\[/s/^name = "\(.*\)"/\1/p' "$PROJET/Cargo.toml" | head -1)
  BIN=$(sed -n '/^\[\[bin\]\]/,/^\[/s/^name = "\(.*\)"/\1/p' "$PROJET/Cargo.toml" | head -1)
  BIN="${BIN:-$PAQUET}"
  APP_NAME="$BIN"
  BUNDLE_ID="${BUNDLE_ID:-$(sed -nE 's/^(identifiant|id) *= *"(.*)"/\2/p' "$PROJET/naflow.toml" | head -1)}"
  NOM="${NOM:-$(sed -nE 's/^(nom|name) *= *"(.*)"/\2/p' "$PROJET/naflow.toml" | head -1)}"
  if [ -f "$PROJET/app/page.tsx" ]; then
    # Une app TypeScript : projet autonome (son propre Cargo.toml), versions de l'espace de
    # travail (Cargo.lock), comme la CI le fait pour l'APK.
    cargo run -q -p naflow-cli --release -- -C "$PROJET" bundle
    [ -f "$PROJET/Cargo.lock" ] || cp Cargo.lock "$PROJET/"
  fi
  # Une app Rust de l'espace de travail (ex. examples/essai-modules) ou l'app TypeScript.
  cargo build --manifest-path "$PROJET/Cargo.toml" --bin "$BIN" --release --target "$TARGET"
fi

APP="$CARGO_TARGET_DIR/$TARGET/release/$APP_NAME.app"
rm -rf "$APP" && mkdir -p "$APP"
cp "$CARGO_TARGET_DIR/$TARGET/release/$BIN" "$APP/$APP_NAME"

cat > "$APP/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>$APP_NAME</string>
  <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
  <key>CFBundleName</key><string>$APP_NAME</string>
  <key>CFBundleDisplayName</key><string>$NOM</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>$BUILD</string>
  <key>CFBundleShortVersionString</key><string>${VERSION%%-*}</string>
  <key>LSRequiresIPhoneOS</key><true/>
  <key>MinimumOSVersion</key><string>14.0</string>
  <key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
  <key>UILaunchScreen</key><dict/>
  <key>UISupportedInterfaceOrientations</key>
  <array><string>UIInterfaceOrientationPortrait</string></array>
</dict>
</plist>
PLIST

codesign --force --sign - "$APP"
if [ "$APP_SEULEMENT" = 1 ]; then
  echo "$APP"
  exit 0
fi

xcrun simctl boot "$DEVICE" 2>/dev/null || true
open -a Simulator
xcrun simctl install booted "$APP"
xcrun simctl launch booted "$BUNDLE_ID"
echo "Lancé sur le simulateur « $DEVICE »."
