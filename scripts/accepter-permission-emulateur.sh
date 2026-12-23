#!/usr/bin/env bash
# Accepte la demande de permission affichée par Android sur l'émulateur (adb) : touche
# « Pendant l'utilisation de l'app » (ou « Autoriser » selon la permission). Utilisé par la
# CI pour l'essai de `permissions::request` (B-098b2) : l'app d'essai attend la réponse.
#
# Attend la fenêtre jusqu'à $1 secondes (30 par défaut) ; échoue si elle n'apparaît pas.
# Usage : scripts/accepter-permission-emulateur.sh [délai]
set -euo pipefail
DELAI="${1:-30}"
fichier="$(mktemp)"
trap 'rm -f "$fichier"' EXIT
fin=$((SECONDS + DELAI))
while [ "$SECONDS" -lt "$fin" ]; do
  if adb shell uiautomator dump /sdcard/naflow-permission.xml > /dev/null 2>&1 \
    && adb exec-out cat /sdcard/naflow-permission.xml > "$fichier" 2>/dev/null; then
    pos="$(python3 -I - "$fichier" <<'PY'
import re, sys
import xml.etree.ElementTree as ET
# Boutons de la fenêtre de permission (com.android.permissioncontroller), par préférence.
boutons = ("permission_allow_foreground_only_button", "permission_allow_button")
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
      # shellcheck disable=SC2086
      adb shell input tap $pos
      echo "✅ demande de permission acceptée"
      exit 0
    }
  fi
  sleep 1
done
echo "❌ aucune demande de permission affichée en $DELAI s" >&2
exit 1
