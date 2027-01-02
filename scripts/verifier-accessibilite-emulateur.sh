#!/usr/bin/env bash
# Lecteurs d'écran sur Android (B-030b, ADR 0020) : l'arbre d'accessibilité d'une app Naflow
# déjà affichée sur un émulateur ou un appareil (adb) est-il visible par le système ?
#
# `uiautomator dump` lit l'écran comme un service d'accessibilité (TalkBack passe par la même
# API) : sans adaptateur, une app Naflow n'y montre qu'une vue vide. Chaque texte attendu doit
# apparaître comme texte ou description d'un nœud du paquet, et au moins un nœud doit avoir
# le rôle de bouton (`android.widget.Button`). Le dump est gardé dans le dossier de sortie.
#
# Usage : scripts/verifier-accessibilite-emulateur.sh paquet dossier-de-sortie "texte"…
set -euo pipefail
PAQUET="${1:?usage : $0 paquet sortie texte…}"
SORTIE="${2:?dossier de sortie}"
shift 2
mkdir -p "$SORTIE"
DUMP="$SORTIE/accessibilite.xml"

# Jusqu'à 30 s : le premier dump active le service, et l'arbre part après la frame suivante.
for essai in $(seq 1 10); do
  if adb shell uiautomator dump /sdcard/naflow-a11y.xml > /dev/null 2>&1 \
    && adb exec-out cat /sdcard/naflow-a11y.xml > "$DUMP" 2>/dev/null \
    && python3 -I - "$DUMP" "$PAQUET" "$@" <<'PY'
import sys
import xml.etree.ElementTree as ET
fichier, paquet, attendus = sys.argv[1], sys.argv[2], sys.argv[3:]
noeuds = [n for n in ET.parse(fichier).iter("node") if n.get("package") == paquet]
lus = {v for n in noeuds for v in (n.get("text"), n.get("content-desc")) if v}
manquants = [a for a in attendus if a not in lus]
boutons = [n for n in noeuds if n.get("class") == "android.widget.Button"]
print(f"{len(noeuds)} nœuds de {paquet}, {len(boutons)} boutons ; lus : {sorted(lus)}")
sys.exit(1 if manquants or not boutons else 0)
PY
  then
    echo "✅ arbre d'accessibilité visible par le système (essai $essai) : $*"
    exit 0
  fi
  sleep 3
done
echo "❌ arbre d'accessibilité absent ou incomplet (attendus : $*) ; dump : $DUMP" >&2
exit 1
