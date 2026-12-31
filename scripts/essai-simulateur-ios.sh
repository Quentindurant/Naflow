#!/usr/bin/env bash
# Essai de la démo sur un simulateur iPhone, sans écran (CI macOS, ADR 0017) :
#  1. assemble Naflow.app (scripts/build-ios.sh --app-seulement) ;
#  2. démarre un simulateur iPhone, installe et lance l'app, sa sortie d'erreur dans un fichier ;
#  3. attend le repère « naflow : première image affichée » dans le journal de l'app ;
#  4. prend une capture et vérifie qu'elle montre l'interface, à la taille de l'écran
#     (scripts/verifier-capture.py) ;
#  5. vérifie qu'aucune panique n'est écrite et que l'app tourne encore.
# Un simulateur n'est pas un iPhone : GPU, mémoire et capteurs diffèrent (verification.md).
# Sorties dans $SORTIE (par défaut target/ios-simulateur) : journal, capture.
set -euo pipefail
cd "$(dirname "$0")/.."

SORTIE="${SORTIE:-$PWD/target/ios-simulateur}"
BUNDLE_ID="dev.naflow.demo"
mkdir -p "$SORTIE"
JOURNAL="$SORTIE/naflow-demo.log"
CAPTURE="$SORTIE/capture.png"

APP=$(scripts/build-ios.sh --app-seulement | tail -n 1)
echo "App : $APP"
plutil -lint "$APP/Info.plist"

# Le premier iPhone disponible du runtime iOS le plus récent.
UDID=$(xcrun simctl list devices available --json | python3 -I -c '
import json, sys
runtimes = json.load(sys.stdin)["devices"]
ios = sorted((r for r in runtimes if ".iOS-" in r), key=lambda r: [int(x) for x in r.rsplit(".iOS-", 1)[1].split("-")])
for runtime in reversed(ios):
    for d in runtimes[runtime]:
        if d["name"].startswith("iPhone") and d.get("isAvailable", True):
            print(d["udid"]); sys.exit(0)
sys.exit("aucun simulateur iPhone disponible")')
echo "Simulateur : $(xcrun simctl list devices | grep "$UDID")"

xcrun simctl boot "$UDID" 2>/dev/null || true
xcrun simctl bootstatus "$UDID" -b
xcrun simctl install "$UDID" "$APP"
: > "$JOURNAL"
xcrun simctl launch --terminate-running-process --stdout="$JOURNAL" --stderr="$JOURNAL" "$UDID" "$BUNDLE_ID"

# La première image : jusqu'à 2 minutes (premier lancement, compilation des shaders Metal).
for _ in $(seq 1 120); do
  grep -q "naflow : première image affichée" "$JOURNAL" && break
  sleep 1
done
echo "--- journal de l'app ---"
cat "$JOURNAL"
echo "------------------------"
grep -q "naflow : première image affichée" "$JOURNAL" || { echo "❌ pas de première image en 2 minutes"; exit 1; }
if grep -q "panicked" "$JOURNAL"; then echo "❌ panique dans l'app"; exit 1; fi

sleep 3
xcrun simctl io "$UDID" screenshot "$CAPTURE"
# La première image doit avoir la taille de l'écran (sinon : bande noire, app pas plein écran).
TAILLE=$(sed -n 's/.*naflow : première image affichée (\([0-9]*\)×\([0-9]*\) px).*/\1x\2/p' "$JOURNAL" | head -n 1)
python3 -I scripts/verifier-capture.py "$CAPTURE" 0.12 "$TAILLE"

# Toujours en vie après la capture.
xcrun simctl spawn "$UDID" launchctl list | grep -q "$BUNDLE_ID" || { echo "❌ l'app s'est arrêtée"; exit 1; }
echo "✅ démo lancée sur le simulateur iPhone : première image, capture non vide, pas de panique"
