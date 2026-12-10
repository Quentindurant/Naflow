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
# Image AOSP « default » : pas de services Google. L'image google_apis saturait l'émulateur
# de la CI après le démarrage (ANR en série) et Android finissait par tuer l'app testée.
IMAGE="system-images;android-$API;default;x86_64"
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
# avdmanager et l'émulateur doivent lire le même dossier d'appareils virtuels : on le
# fixe, puis on vérifie où avdmanager a réellement écrit (sa règle varie selon les versions
# et les variables ANDROID_USER_HOME / ANDROID_SDK_HOME du système).
export ANDROID_AVD_HOME="${ANDROID_AVD_HOME:-$HOME/.android/avd}"
mkdir -p "$ANDROID_AVD_HOME"
echo no | "$OUTILS/avdmanager" create avd -n naflow -k "$IMAGE" -d pixel_6 --force > /dev/null
if [ ! -f "$ANDROID_AVD_HOME/naflow.ini" ]; then
  ini="$(find "$HOME" "${ANDROID_USER_HOME:-/nonexistent}" "${ANDROID_SDK_HOME:-/nonexistent}" -name naflow.ini 2>/dev/null | head -n 1 || true)"
  [ -n "$ini" ] || echec "appareil virtuel « naflow » introuvable après sa création"
  ANDROID_AVD_HOME="$(dirname "$ini")"
  export ANDROID_AVD_HOME
fi
echo "✅ image $IMAGE installée, appareil virtuel « naflow » créé dans $ANDROID_AVD_HOME"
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
# Juste après le démarrage, le système finit d'optimiser ses applications : on lui laisse
# le temps de se calmer pour que l'essai mesure l'app, pas la machine.
sleep 30

"$ADB" shell wm dismiss-keyguard > /dev/null 2>&1 || true
for reglage in window_animation_scale transition_animation_scale animator_duration_scale; do
  "$ADB" shell settings put global "$reglage" 0
done
