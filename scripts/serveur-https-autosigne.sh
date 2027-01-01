#!/usr/bin/env bash
# Un serveur HTTPS local au certificat autosigné, pour vérifier que `fetch` le refuse
# (B-106e3, ADR 0019). Le certificat et sa clé sont générés à chaque lancement dans un dossier
# temporaire : aucune clé dans le dépôt.
# Usage : scripts/serveur-https-autosigne.sh [port]   (par défaut 8443, en arrière-plan)
set -euo pipefail
PORT="${1:-8443}"
DOSSIER=$(mktemp -d)
openssl req -x509 -newkey rsa:2048 -nodes -days 1 -subj "/CN=127.0.0.1" \
  -keyout "$DOSSIER/cle.pem" -out "$DOSSIER/certificat.pem" 2>/dev/null
mkdir "$DOSSIER/vide"
# Le serveur sert un dossier vide (ni le dépôt ni la clé) ; son journal va dans $DOSSIER.
python3 -I - "$PORT" "$DOSSIER/certificat.pem" "$DOSSIER/cle.pem" "$DOSSIER/vide" 2>"$DOSSIER/serveur.log" <<'PY' &
import functools, http.server, ssl, sys
port, certificat, cle, vide = int(sys.argv[1]), sys.argv[2], sys.argv[3], sys.argv[4]
servir = functools.partial(http.server.SimpleHTTPRequestHandler, directory=vide)
serveur = http.server.HTTPServer(("127.0.0.1", port), servir)
contexte = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
contexte.load_cert_chain(certificat, cle)
serveur.socket = contexte.wrap_socket(serveur.socket, server_side=True)
serveur.serve_forever()
PY
# Prêt quand le port répond (TLS accepté sans vérification, pour ce contrôle seulement).
for _ in $(seq 1 30); do
  if python3 -I -c "import socket,ssl,sys; c=ssl.create_default_context(); c.check_hostname=False; c.verify_mode=ssl.CERT_NONE; c.wrap_socket(socket.create_connection(('127.0.0.1',int(sys.argv[1])),2)).close()" "$PORT" 2>/dev/null; then
    echo "✅ serveur HTTPS autosigné sur https://127.0.0.1:$PORT/"
    exit 0
  fi
  sleep 1
done
echo "❌ le serveur HTTPS autosigné n'a pas démarré" >&2
exit 1
