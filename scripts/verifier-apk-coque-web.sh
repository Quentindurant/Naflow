#!/usr/bin/env bash
# Vérifie qu'un APK de coque web (naflow-web-android, ADR 0011) contient bien sa classe Java :
#  - une bibliothèque native par architecture, chacune avec le dex de la coque embarqué ;
#  - un dex intègre (taille et somme de contrôle Adler-32 de l'en-tête) qui déclare
#    la classe dev.naflow.web.WebShell et sa méthode native `decide` ;
#  - la permission INTERNET dans le manifeste.
# Un APK construit sans javac ni d8 a un dex vide : la coque ne s'afficherait pas, ce
# script le détecte avant que l'APK parte sur un téléphone.
#
# Usage : scripts/verifier-apk-coque-web.sh chemin/vers/app.apk
set -euo pipefail
APK="${1:?usage : $0 app.apk}"
[ -f "$APK" ] || { echo "❌ APK introuvable : $APK" >&2; exit 1; }

python3 -I - "$APK" <<'PY'
import sys, zipfile, zlib

apk = sys.argv[1]
erreurs = []
with zipfile.ZipFile(apk) as z:
    noms = z.namelist()
    libs = [n for n in noms if n.startswith("lib/") and n.endswith(".so")]
    if not libs:
        erreurs.append("aucune bibliothèque native (lib/*/*.so)")
    for lib in libs:
        data = z.read(lib)
        debut = data.find(b"dex\n03")
        if debut < 0:
            erreurs.append(f"{lib} : dex de la coque absent (javac ou d8 manquait au build ?)")
            continue
        taille = int.from_bytes(data[debut + 32:debut + 36], "little")
        dex = data[debut:debut + taille]
        somme = int.from_bytes(dex[8:12], "little")
        if len(dex) != taille or zlib.adler32(dex[12:]) != somme:
            erreurs.append(f"{lib} : dex tronqué ou corrompu")
            continue
        for attendu in (b"Ldev/naflow/web/WebShell;", b"decide", b"shouldOverrideUrlLoading"):
            if attendu not in dex:
                erreurs.append(f"{lib} : le dex ne contient pas {attendu.decode()}")
        print(f"✅ {lib} : dex de {taille} octets, intègre")
    manifeste = z.read("AndroidManifest.xml")
    if "android.permission.INTERNET".encode("utf-16-le") not in manifeste and b"android.permission.INTERNET" not in manifeste:
        erreurs.append("permission android.permission.INTERNET absente du manifeste")
    else:
        print("✅ permission INTERNET déclarée")

for e in erreurs:
    print(f"❌ {e}", file=sys.stderr)
sys.exit(1 if erreurs else 0)
PY
