#!/usr/bin/env bash
# Bouton retour d'une app Naflow native (B-005) sur un appareil ou un émulateur Android
# déjà démarré (adb). Utilisé par la CI (job « Coque web sur émulateur ») avec la démo.
#
# Scénario vérifié sur le vrai système Android :
#  1. l'APK s'installe, l'app démarre et reste au premier plan (rendu GPU sans plantage) ;
#  2. sur l'écran d'accueil, personne ne traite le retour : la touche retour ferme l'app
#     (avant B-005, winit « avalait » la touche et l'app restait ouverte) ;
#  3. la zone sûre (barres système) est transmise au noyau : ligne « zone sûre » dans les
#     journaux (B-006) ;
#  4. aucun plantage, panique ni ANR dans les journaux.
# Si la variable CONTROLE_AVANT_RETOUR contient une commande, elle est lancée pendant que
# l'app est affichée, avant la touche retour ; son échec fait échouer l'essai (exemple :
# lire un drapeau de la fenêtre dans `dumpsys window`).
# Si la variable AVANT_LANCEMENT contient une commande, elle est lancée après l'installation
# et avant le démarrage (exemple : accorder une permission avec `adb shell pm grant`).
# Si la variable LIEN_DE_LANCEMENT contient un lien, l'app est lancée par une intention
# VIEW sur ce lien (comme un lien cliqué ailleurs), résolue par le filtre du manifeste.
# Captures et journaux sont écrits dans le dossier de sortie.
#
# Usage : scripts/essai-emulateur-retour-natif.sh app.apk paquet [dossier-de-sortie]
set -euo pipefail
APK="${1:?usage : $0 app.apk paquet [sortie]}"
PAQUET="${2:?nom du paquet Android, par exemple dev.naflow.demo}"
SORTIE="${3:-essai-retour-natif}"
ACTIVITE="android.app.NativeActivity"
mkdir -p "$SORTIE"

echec() {
  echo "❌ $*" >&2
  adb exec-out screencap -p > "$SORTIE/echec.png" 2>/dev/null || true
  adb logcat -d > "$SORTIE/logcat.txt" 2>/dev/null || true
  exit 1
}

# `true` si notre activité est celle qui a le premier plan.
au_premier_plan() {
  adb shell dumpsys activity activities 2>/dev/null \
    | grep -E "topResumedActivity|mResumedActivity|ResumedActivity:" \
    | grep -q "$PAQUET/$ACTIVITE"
}

adb logcat -c || true
adb install -r "$APK" > /dev/null || echec "installation de $APK impossible"
if [ -n "${AVANT_LANCEMENT:-}" ]; then
  bash -c "$AVANT_LANCEMENT" || echec "commande avant le lancement en échec : $AVANT_LANCEMENT"
fi
if [ -n "${LIEN_DE_LANCEMENT:-}" ]; then
  adb shell am start -W -a android.intent.action.VIEW -d "'$LIEN_DE_LANCEMENT'" "$PAQUET" \
    > "$SORTIE/demarrage.txt" || echec "démarrage par le lien $LIEN_DE_LANCEMENT impossible"
else
  adb shell am start -W -n "$PAQUET/$ACTIVITE" > "$SORTIE/demarrage.txt" || echec "démarrage impossible"
fi

pid=""
for _ in $(seq 1 60); do
  pid="$(adb shell pidof "$PAQUET" 2>/dev/null | tr -d '\r' || true)"
  [ -n "$pid" ] && break
  sleep 1
done
[ -n "$pid" ] || echec "le processus de l'app n'apparaît pas"
# Laisse le temps au premier rendu (GPU) : un plantage tuerait le processus.
sleep 10
[ "$(adb shell pidof "$PAQUET" 2>/dev/null | tr -d '\r' || true)" = "$pid" ] \
  || echec "l'app s'est arrêtée après le démarrage (plantage ?)"
au_premier_plan || echec "l'app n'est pas au premier plan après le démarrage"
adb exec-out screencap -p > "$SORTIE/accueil.png" || true
echo "✅ app démarrée (pid $pid) et au premier plan"

zone="$(adb logcat -d 2>/dev/null | grep -m1 "zone sûre :" || true)"
[ -n "$zone" ] || echec "les marges de la zone sûre ne sont pas transmises au noyau (pas de ligne « zone sûre »)"
echo "✅ zone sûre transmise : ${zone#*zone sûre : }"

if [ -n "${CONTROLE_AVANT_RETOUR:-}" ]; then
  bash -c "$CONTROLE_AVANT_RETOUR" || echec "contrôle avant retour en échec : $CONTROLE_AVANT_RETOUR"
  echo "✅ contrôle avant retour : $CONTROLE_AVANT_RETOUR"
fi

adb shell input keyevent KEYCODE_BACK
ferme=""
for _ in $(seq 1 15); do
  if ! au_premier_plan; then
    ferme=1
    break
  fi
  sleep 1
done
[ -n "$ferme" ] || echec "la touche retour n'a pas fermé l'app (toujours au premier plan)"
adb exec-out screencap -p > "$SORTIE/apres-retour.png" || true
echo "✅ la touche retour ferme l'app"

adb logcat -d > "$SORTIE/logcat.txt" || true
# Plantages de l'app seulement (Java : « Process: <paquet> », natif : « >>> <paquet> <<< ») ;
# les outils de l'essai (uiautomator) plantent parfois en se fermant, sans rapport avec l'app.
if grep -E "Process: $PAQUET, PID|>>> $PAQUET <<<|ANR in $PAQUET|panicked at" "$SORTIE/logcat.txt"; then
  echec "plantage, panique ou ANR dans les journaux"
fi
echo "✅ aucun plantage, panique ni ANR"
