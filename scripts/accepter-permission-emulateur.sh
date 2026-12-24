#!/usr/bin/env bash
# Répond à la demande de permission affichée par Android sur l'émulateur (adb). Utilisé par
# la CI pour les essais de `permissions::request` (B-098b2, B-098e) : l'app d'essai attend
# la réponse.
#   accepter (par défaut) : « Pendant l'utilisation de l'app » (ou « Autoriser ») ;
#   refuser : « Ne pas autoriser » ;
#   fermer : touche retour, sans choisir (Android ne le compte pas comme un refus).
#
# Attend la fenêtre jusqu'à $1 secondes (30 par défaut) ; échoue si elle n'apparaît pas.
# Usage : scripts/accepter-permission-emulateur.sh [délai] [accepter|refuser|fermer]
set -euo pipefail
DELAI="${1:-30}"
MODE="${2:-accepter}"
case "$MODE" in
  accepter) BOUTONS="permission_allow_foreground_only_button permission_allow_button" ;;
  refuser | fermer) BOUTONS="permission_deny_button permission_deny_and_dont_ask_again_button" ;;
  *) echo "❌ mode inconnu : $MODE (accepter, refuser, fermer)" >&2; exit 2 ;;
esac
fichier="$(mktemp)"
trap 'rm -f "$fichier"' EXIT
fin=$((SECONDS + DELAI))
while [ "$SECONDS" -lt "$fin" ]; do
  if adb shell uiautomator dump /sdcard/naflow-permission.xml > /dev/null 2>&1 \
    && adb exec-out cat /sdcard/naflow-permission.xml > "$fichier" 2>/dev/null; then
    # shellcheck disable=SC2086
    pos="$(python3 -I - "$fichier" $BOUTONS <<'PY'
import re, sys
import xml.etree.ElementTree as ET
# Boutons de la fenêtre de permission (com.android.permissioncontroller), par préférence.
boutons = sys.argv[2:]
noeuds = list(ET.parse(sys.argv[1]).iter("node"))
for bouton in boutons:
    for noeud in noeuds:
        if (noeud.get("resource-id") or "").endswith(":id/" + bouton):
            x1, y1, x2, y2 = map(int, re.findall(r"\d+", noeud.get("bounds", "")))
            print((x1 + x2) // 2, (y1 + y2) // 2)
            sys.exit(0)
sys.exit(1)
PY
)" && {
      if [ "$MODE" = fermer ]; then
        # La fenêtre est là (son bouton « refuser » est trouvé) : on la ferme sans choisir.
        adb shell input keyevent KEYCODE_BACK
        echo "✅ demande de permission fermée sans choix"
      else
        # shellcheck disable=SC2086
        adb shell input tap $pos
        echo "✅ demande de permission : $MODE"
      fi
      exit 0
    }
  fi
  sleep 1
done
echo "❌ aucune demande de permission affichée en $DELAI s" >&2
exit 1
