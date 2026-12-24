#!/usr/bin/env bash
# Essai de bout en bout de la coque web sur un appareil ou un émulateur Android déjà
# démarré (adb). Utilisé par la CI (job « Coque web sur émulateur ») avec l'app
# examples/web-shell-essai et son site de test (site/) servi sur la machine hôte.
#
# Scénario vérifié sur le vrai système Android :
#  1. l'APK s'installe, l'app démarre et la WebView affiche l'accueil ;
#  2. un lien du périmètre (page 2) s'ouvre DANS l'app ;
#  3. le bouton retour revient à l'accueil sans quitter l'app (historique) ;
#  4. un lien hors périmètre (autre origine) ne se charge PAS dans l'app ;
#  5. après un passage en arrière-plan (touche Accueil), l'app revient dans le même
#     processus (pause puis reprise, pas de redémarrage) ;
#  6. aucun plantage, ANR ni erreur « coque web : » dans les journaux ;
#  7. le bouton retour, sans historique, ferme l'app ;
#  8. rouverte aussitôt (même processus, nouvelle instance de l'activité), elle réaffiche
#     la page au lieu d'un écran noir ;
#  9. le pont window.naflow répond sur l'accueil (appareil lu, vibration jouée, lecture du
#     presse-papiers refusée par la liste blanche) puis sur la page 2 (rebranché).
# Captures, arbre d'interface et journaux sont écrits dans le dossier de sortie.
#
# Avec une couleur attendue (#RRGGBB), vérifie aussi que l'écran de lancement de la coque
# l'applique : la page de test n'a pas de fond, la WebView doit donc en être peinte.
#
# Usage : scripts/essai-emulateur-coque-web.sh app.apk paquet [dossier-de-sortie] [#RRGGBB]
set -euo pipefail
APK="${1:?usage : $0 app.apk paquet [sortie]}"
PAQUET="${2:?nom du paquet Android, par exemple dev.naflow.webshell.essai}"
SORTIE="${3:-essai-emulateur}"
COULEUR_FOND="${4:-}"
ACTIVITE="android.app.NativeActivity"
ACCUEIL="Accueil Naflow essai"
PAGE2="Page 2 Naflow essai"
mkdir -p "$SORTIE"

echec() {
  echo "❌ $*" >&2
  adb exec-out screencap -p > "$SORTIE/echec.png" 2>/dev/null || true
  adb logcat -d > "$SORTIE/logcat.txt" 2>/dev/null || true
  exit 1
}

# Lit l'écran (uiautomator) et affiche « x y », le centre du premier élément de notre app
# dont le texte ou la description contient $1 ; code de sortie 1 s'il n'y en a pas.
element() {
  adb shell uiautomator dump /sdcard/naflow-ui.xml > /dev/null 2>&1 || return 1
  adb exec-out cat /sdcard/naflow-ui.xml > "$SORTIE/ui.xml" 2>/dev/null || return 1
  python3 -I - "$SORTIE/ui.xml" "$PAQUET" "$1" <<'PY'
import re, sys
import xml.etree.ElementTree as ET
fichier, paquet, texte = sys.argv[1:4]
for noeud in ET.parse(fichier).iter("node"):
    if noeud.get("package") != paquet:
        continue
    if texte in (noeud.get("text") or "") or texte in (noeud.get("content-desc") or ""):
        x1, y1, x2, y2 = map(int, re.findall(r"\d+", noeud.get("bounds", "")))
        print((x1 + x2) // 2, (y1 + y2) // 2)
        sys.exit(0)
sys.exit(1)
PY
}

# Attend (jusqu'à $2 secondes, 60 par défaut) que $1 soit affiché par notre app.
attendre() {
  local fin=$((SECONDS + ${2:-60}))
  while [ "$SECONDS" -lt "$fin" ]; do
    adb shell pidof "$PAQUET" > /dev/null || echec "le processus de l'app s'est arrêté (en attendant « $1 »)"
    element "$1" > /dev/null && return 0
    sleep 2
  done
  echec "« $1 » n'est pas apparu à l'écran"
}

# Touche l'élément $1. Il est attendu jusqu'à 15 secondes : après un retour arrière, le
# titre de la page est lu avant ses liens dans l'arbre d'accessibilité de la WebView.
toucher() {
  local pos fin=$((SECONDS + 15))
  until pos="$(element "$1")"; do
    [ "$SECONDS" -lt "$fin" ] || echec "élément « $1 » introuvable"
    sleep 1
  done
  # shellcheck disable=SC2086
  adb shell input tap $pos
}

au_premier_plan() {
  adb shell dumpsys activity activities | grep -E "mResumedActivity|topResumedActivity" | grep -q "$PAQUET"
}

adb logcat -c
adb install -r "$APK" > /dev/null || echec "installation de l'APK refusée"
echo "✅ APK installé"

adb shell am start -W -n "$PAQUET/$ACTIVITE" > "$SORTIE/demarrage.txt" || echec "démarrage impossible"
attendre "$ACCUEIL" 90
pid="$(adb shell pidof "$PAQUET" | tr -d '\r')"
adb exec-out screencap -p > "$SORTIE/1-accueil.png"
echo "✅ démarrage : la WebView affiche l'accueil du site de test"

if [ -n "$COULEUR_FOND" ]; then
  # Capture brute (en-tête : largeur, hauteur, format…, puis pixels RGBA) ; pixel lu au
  # centre, aux 4/5 de la hauteur : sous le contenu de la page, au-dessus de la barre.
  adb exec-out screencap > "$SORTIE/ecran.raw"
  lu="$(python3 -I - "$SORTIE/ecran.raw" <<'PY'
import struct, sys
data = open(sys.argv[1], "rb").read()
largeur, hauteur = struct.unpack("<II", data[:8])
entete = len(data) - largeur * hauteur * 4
x, y = largeur // 2, hauteur * 4 // 5
r, g, b = data[entete + (y * largeur + x) * 4:][:3]
print(f"#{r:02X}{g:02X}{b:02X}")
PY
)"
  python3 -I - "$lu" "$COULEUR_FOND" <<'PY' || echec "fond de la coque : lu $lu, attendu $COULEUR_FOND"
import sys
a, b = (bytes.fromhex(c.lstrip("#")) for c in sys.argv[1:3])
sys.exit(0 if all(abs(x - y) <= 8 for x, y in zip(a, b)) else 1)
PY
  echo "✅ écran de lancement : la WebView est peinte de $COULEUR_FOND (lu $lu)"
fi

attendre "Pont : android, refus not_allowed, ua naflow" 30
echo "✅ pont window.naflow : appareil lu, vibration jouée, presse-papiers refusé (liste blanche), repère « Naflow » dans le user-agent"

toucher "Aller à la page 2"
attendre "$PAGE2"
adb exec-out screencap -p > "$SORTIE/2-page2.png"
echo "✅ lien du périmètre : la page 2 s'ouvre dans l'app"
attendre "Pont page 2 : android" 30
echo "✅ pont window.naflow rebranché sur la nouvelle page"

toucher "Demander la caméra"
"$(dirname "$0")/accepter-permission-emulateur.sh" 30 || echec "la demande de permission ne s'est pas affichée"
attendre "Caméra : granted" 30
adb exec-out screencap -p > "$SORTIE/3-camera.png"
echo "✅ pont window.naflow : permissions.request accordée, réponse différée reçue par la page"
toucher "Demander le micro"
attendre "Micro : refus not_declared" 10
echo "✅ pont window.naflow : permission non déclarée (micro) refusée tout de suite, sans fenêtre"

adb shell input keyevent KEYCODE_BACK
attendre "$ACCUEIL"
au_premier_plan || echec "le bouton retour a quitté l'app au lieu de revenir à l'accueil"
echo "✅ bouton retour avec historique : retour à l'accueil, l'app reste ouverte"

toucher "Lien extérieur"
sleep 5
if au_premier_plan; then
  element "$ACCUEIL" > /dev/null || echec "le lien hors périmètre a été chargé dans l'app"
  echo "✅ lien hors périmètre : pas chargé dans l'app (aucune app du système ne l'a pris)"
else
  echo "✅ lien hors périmètre : confié à une autre app du système"
  adb shell monkey -p "$PAQUET" -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1
  attendre "$ACCUEIL"
fi

adb shell input keyevent KEYCODE_HOME
sleep 3
au_premier_plan && echec "l'app est restée au premier plan après la touche Accueil"
adb shell monkey -p "$PAQUET" -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1
attendre "$ACCUEIL"
[ "$(adb shell pidof "$PAQUET" | tr -d '\r')" = "$pid" ] || echec "l'app a redémarré au lieu de reprendre"
echo "✅ arrière-plan puis retour : même processus, page conservée"

adb logcat -d > "$SORTIE/logcat.txt"
# Plantages de l'app seulement : un plantage Java écrit « Process: <paquet> » juste après
# « FATAL EXCEPTION », un plantage natif « >>> <paquet> <<< » dans la pierre tombale. Les
# outils de l'essai (uiautomator, processus du shell) plantent parfois en se fermant : ce
# n'est pas l'app (vu le 2026-12-15 : « FATAL EXCEPTION: UiAutomation », uid 2000).
if grep -E "Process: $PAQUET, PID|>>> $PAQUET <<<|ANR in $PAQUET" "$SORTIE/logcat.txt"; then
  echec "plantage ou ANR dans les journaux"
fi
if grep -F "coque web :" "$SORTIE/logcat.txt"; then
  echec "la coque a journalisé une erreur"
fi
echo "✅ ni plantage, ni ANR, ni erreur de la coque"

# Appuie sur retour jusqu'à fermer l'app. Si plusieurs instances de l'activité sont
# empilées (lancement par `am start` puis par le lanceur), chaque retour ferme la plus
# récente et l'instance qui réapparaît doit de nouveau afficher la page (pas d'écran noir).
fermer_par_retour() {
  for _ in 1 2 3; do
    adb shell input keyevent KEYCODE_BACK
    for _ in $(seq 1 10); do
      sleep 1
      au_premier_plan || return 0
    done
    attendre "$ACCUEIL" 30
    echo "   une instance précédente de l'activité réapparaît avec la page"
  done
  echec "le bouton retour n'a pas fermé l'app"
}

fermer_par_retour
echo "✅ bouton retour sans historique : l'app se ferme"

# Rouverte juste après, l'app retrouve souvent son processus : Android crée une nouvelle
# instance de l'activité et la coque doit réafficher la page (régression : écran noir).
adb shell monkey -p "$PAQUET" -c android.intent.category.LAUNCHER 1 > /dev/null 2>&1
attendre "$ACCUEIL"
adb exec-out screencap -p > "$SORTIE/3-reouverture.png"
echo "✅ app rouverte après le bouton retour : la page s'affiche de nouveau"
fermer_par_retour
