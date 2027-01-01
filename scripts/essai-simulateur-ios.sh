#!/usr/bin/env bash
# Essai d'une app Naflow sur un simulateur iPhone, sans écran (CI macOS, ADR 0017) :
#  1. assemble l'app (scripts/build-ios.sh --app-seulement : la démo, ou --projet <dossier>) ;
#  2. démarre un simulateur iPhone, installe et lance l'app, sa sortie d'erreur dans un fichier ;
#  3. attend le repère « naflow : première image affichée » dans le journal de l'app ;
#  4. prend une capture et vérifie qu'elle montre l'interface, à la taille de l'écran
#     (scripts/verifier-capture.py) ;
#  5. vérifie qu'aucune panique n'est écrite, que l'app tourne encore, et que chaque ligne
#     `--attendu "texte"` est dans le journal (ex. un console.log de l'app TypeScript).
# `--taille-texte <catégorie>` règle la taille du texte du simulateur (Dynamic Type, ex.
# extra-extra-large) avant le lancement, et la remet à « large » (la normale) à la fin.
# Usage : scripts/essai-simulateur-ios.sh [--projet examples/typescript] [--attendu "texte"]…
#         [--taille-texte extra-extra-large]
# Un simulateur n'est pas un iPhone : GPU, mémoire et capteurs diffèrent (verification.md).
# Sorties dans $SORTIE (par défaut target/ios-simulateur) : journal, capture.
set -euo pipefail
cd "$(dirname "$0")/.."

CONSTRUIRE=(--app-seulement)
ATTENDUS=()
TAILLE_TEXTE=""
while [ $# -gt 0 ]; do
  case "$1" in
    --projet) CONSTRUIRE+=(--projet "$2"); shift 2 ;;
    --attendu) ATTENDUS+=("$2"); shift 2 ;;
    --taille-texte) TAILLE_TEXTE="$2"; shift 2 ;;
    *) echo "option inconnue : $1" >&2; exit 2 ;;
  esac
done

APP=$(scripts/build-ios.sh "${CONSTRUIRE[@]}" | tail -n 1)
echo "App : $APP"
plutil -lint "$APP/Info.plist"
BUNDLE_ID=$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$APP/Info.plist")
SORTIE="${SORTIE:-$PWD/target/ios-simulateur}/$BUNDLE_ID"
mkdir -p "$SORTIE"
JOURNAL="$SORTIE/journal.log"
CAPTURE="$SORTIE/capture.png"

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
if [ -n "$TAILLE_TEXTE" ]; then
  xcrun simctl ui "$UDID" content_size "$TAILLE_TEXTE"
  trap 'xcrun simctl ui "$UDID" content_size large || true' EXIT
  echo "Taille du texte du simulateur : $(xcrun simctl ui "$UDID" content_size)"
fi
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
# Chaque ligne attendue : jusqu'à 60 s (les essais de l'app peuvent venir après la première
# image, comme une requête réseau).
for attendu in "${ATTENDUS[@]+"${ATTENDUS[@]}"}"; do
  for _ in $(seq 1 60); do
    grep -qF "$attendu" "$JOURNAL" && break
    sleep 1
  done
  grep -qF "$attendu" "$JOURNAL" || { echo "❌ absent du journal : $attendu"; cat "$JOURNAL"; exit 1; }
  echo "✅ dans le journal : $attendu"
done

sleep 3
xcrun simctl io "$UDID" screenshot "$CAPTURE"
# La première image doit avoir la taille de l'écran (sinon : bande noire, app pas plein écran).
TAILLE=$(sed -n 's/.*naflow : première image affichée (\([0-9]*\)×\([0-9]*\) px).*/\1x\2/p' "$JOURNAL" | head -n 1)
python3 -I scripts/verifier-capture.py "$CAPTURE" 0.12 "$TAILLE"

# Toujours en vie après la capture. La liste est lue d'abord : avec `set -o pipefail`,
# `… | grep -q` échouerait quand grep s'arrête au premier résultat (SIGPIPE de launchctl).
PROCESSUS=$(xcrun simctl spawn "$UDID" launchctl list)
if ! grep -qF "$BUNDLE_ID" <<<"$PROCESSUS"; then
  echo "❌ l'app s'est arrêtée"
  grep -F "UIKitApplication" <<<"$PROCESSUS" || true
  exit 1
fi
echo "✅ $BUNDLE_ID lancée sur le simulateur iPhone : première image, capture plein écran, pas de panique"
