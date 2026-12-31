#!/usr/bin/env bash
# Construit la démo pour le SIMULATEUR iOS, l'installe et la lance.
# Exercé par la CI sur macOS (job « iOS sur simulateur », scripts/essai-simulateur-ios.sh,
# ADR 0017) ; jamais sur un iPhone réel.
# Prérequis : Xcode + `rustup target add aarch64-apple-ios-sim` (Mac Apple Silicon)
#             ou `x86_64-apple-ios` (Mac Intel).
# Usage : scripts/build-ios.sh [appareil-simulé]     ex. scripts/build-ios.sh "iPhone 15"
#         scripts/build-ios.sh --app-seulement       assemble et signe Naflow.app, sans le lancer
#                                                    (écrit son chemin sur la dernière ligne)
# Pour un vrai iPhone : il faut signer avec ton équipe Apple (voir README, section iOS).
set -euo pipefail
cd "$(dirname "$0")/.."

APP_SEULEMENT=0
if [ "${1:-}" = "--app-seulement" ]; then APP_SEULEMENT=1; shift; fi
DEVICE="${1:-iPhone 15}"
BUNDLE_ID="dev.naflow.demo"
APP_NAME="Naflow"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)   # traçabilité : même version partout
BUILD="${NAFLOW_BUILD_NUMBER:-1}"
if [ "$(uname -m)" = "arm64" ]; then TARGET=aarch64-apple-ios-sim; else TARGET=x86_64-apple-ios; fi

cargo build -p naflow-demo --bin naflow-demo --release --target "$TARGET"

APP="target/$TARGET/release/$APP_NAME.app"
rm -rf "$APP" && mkdir -p "$APP"
cp "target/$TARGET/release/naflow-demo" "$APP/$APP_NAME"

cat > "$APP/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>$APP_NAME</string>
  <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
  <key>CFBundleName</key><string>$APP_NAME</string>
  <key>CFBundleDisplayName</key><string>Naflow Démo</string>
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
