#!/usr/bin/env bash
# Installe (si besoin) et démarre un émulateur Android sans fenêtre, puis attend la fin de
# son démarrage. Utilisé par la CI (job « Coque web sur émulateur ») ; demande KVM.
# Les journaux de l'émulateur sont écrits dans $JOURNAL et affichés en cas d'échec.
#
# Usage : scripts/demarrer-emulateur.sh [niveau-api] [journal]
set -euo pipefail
API="${1:-34}"
JOURNAL="${2:-emulateur.log}"
SDK="${ANDROID_HOME:?ANDROID_HOME doit pointer vers le SDK Android}"
OUTILS="$SDK/cmdline-tools/latest/bin"
IMAGE="system-images;android-$API;google_apis;x86_64"
EMULATEUR="$SDK/emulator/emulator"
ADB="$SDK/platform-tools/adb"

echec() {
  echo "❌ $*" >&2
  echo "--- fin du journal de l'émulateur ($JOURNAL) ---" >&2
  tail -n 80 "$JOURNAL" >&2 || true
  exit 1
}

yes 2>/dev/null | "$OUTILS/sdkmanager" --licenses > /dev/null || true
"$OUTILS/sdkmanager" --install emulator platform-tools "$IMAGE" > /dev/null
echo no | "$OUTILS/avdmanager" create avd -n naflow -k "$IMAGE" -d pixel_6 --force > /dev/null
echo "✅ image $IMAGE installée, appareil virtuel « naflow » créé"
"$EMULATEUR" -accel-check || echec "accélération matérielle (KVM) indisponible"
"$EMULATEUR" -list-avds

"$EMULATEUR" -avd naflow -no-window -no-audio -no-boot-anim -no-snapshot \
  -gpu swiftshader_indirect -camera-back none -camera-front none > "$JOURNAL" 2>&1 &
pid=$!

# Jusqu'à 10 minutes pour démarrer ; on vérifie à chaque tour que l'émulateur vit encore.
"$ADB" start-server > /dev/null 2>&1
demarre=""
for _ in $(seq 1 120); do
  kill -0 "$pid" 2>/dev/null || echec "l'émulateur s'est arrêté pendant le démarrage"
  demarre="$("$ADB" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r' || true)"
  [ "$demarre" = 1 ] && break
  sleep 5
done
[ "$demarre" = 1 ] || echec "l'émulateur n'a pas fini de démarrer en 10 minutes"
echo "✅ émulateur Android $API démarré"

"$ADB" shell wm dismiss-keyguard > /dev/null 2>&1 || true
for reglage in window_animation_scale transition_animation_scale animator_duration_scale; do
  "$ADB" shell settings put global "$reglage" 0
done
