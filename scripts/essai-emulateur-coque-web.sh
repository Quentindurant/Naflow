#!/usr/bin/env bash
# Essai de bout en bout de la coque web sur un appareil ou un émulateur Android déjà
# démarré (adb). Utilisé par la CI (job « Coque web sur émulateur »), utilisable à la main.
#
# Vérifie, sur le vrai système Android :
#  1. l'APK s'installe et l'app démarre sans plantage (pas de FATAL EXCEPTION ni d'ANR) ;
#  2. la WebView est à l'écran et affiche la page de départ (texte attendu trouvé par
#     uiautomator, qui lit l'arbre d'accessibilité : preuve que la page est rendue) ;
#  3. la coque n'a journalisé aucune erreur (« coque web : … ») ;
#  4. le bouton retour, sans historique, ferme l'app.
# Une capture d'écran et les journaux sont écrits dans le dossier de sortie.
#
# Usage : scripts/essai-emulateur-coque-web.sh app.apk "Texte attendu" [dossier-de-sortie]
set -euo pipefail
APK="${1:?usage : $0 app.apk \"Texte attendu\" [sortie]}"
TEXTE="${2:?texte attendu dans la page}"
SORTIE="${3:-essai-emulateur}"
PAQUET="dev.naflow.webshell"
ACTIVITE="android.app.NativeActivity"
mkdir -p "$SORTIE"

echec() {
  echo "❌ $*" >&2
  adb exec-out screencap -p > "$SORTIE/echec.png" 2>/dev/null || true
  adb logcat -d > "$SORTIE/logcat.txt" 2>/dev/null || true
  exit 1
}

adb logcat -c
adb install -r "$APK" > /dev/null || echec "installation de l'APK refusée"
echo "✅ APK installé"

adb shell am start -W -n "$PAQUET/$ACTIVITE" > "$SORTIE/demarrage.txt" || echec "démarrage impossible"
echo "✅ activité démarrée"

# La page vient d'Internet : jusqu'à 90 s pour qu'elle s'affiche.
trouve=0
for _ in $(seq 1 30); do
  sleep 3
  adb shell pidof "$PAQUET" > /dev/null || echec "le processus de l'app s'est arrêté"
  adb shell uiautomator dump /sdcard/naflow-ui.xml > /dev/null 2>&1 || continue
  adb exec-out cat /sdcard/naflow-ui.xml > "$SORTIE/ui.xml" 2>/dev/null || continue
  if grep -q 'android.webkit.WebView' "$SORTIE/ui.xml" && grep -qF "$TEXTE" "$SORTIE/ui.xml"; then
    trouve=1
    break
  fi
done
adb exec-out screencap -p > "$SORTIE/coque-web.png"
[ "$trouve" = 1 ] || echec "WebView ou texte « $TEXTE » absent de l'écran (voir ui.xml et la capture)"
echo "✅ WebView à l'écran, page affichée (« $TEXTE »)"

adb logcat -d > "$SORTIE/logcat.txt"
if grep -E "FATAL EXCEPTION|ANR in $PAQUET" "$SORTIE/logcat.txt"; then
  echec "plantage ou ANR dans les journaux"
fi
if grep -F "coque web :" "$SORTIE/logcat.txt"; then
  echec "la coque a journalisé une erreur"
fi
echo "✅ ni plantage, ni ANR, ni erreur de la coque"

# Pas d'historique : le bouton retour doit fermer l'app.
adb shell input keyevent KEYCODE_BACK
ferme=0
for _ in $(seq 1 10); do
  sleep 1
  if ! adb shell dumpsys activity activities | grep -E "mResumedActivity|topResumedActivity" | grep -q "$PAQUET"; then
    ferme=1
    break
  fi
done
[ "$ferme" = 1 ] || echec "le bouton retour n'a pas fermé l'app"
echo "✅ bouton retour : l'app se ferme (pas d'historique)"
