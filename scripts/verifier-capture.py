#!/usr/bin/env python3
"""Vérifie qu'une capture d'écran PNG montre quelque chose (ADR 0017).

Usage : verifier-capture.py capture.png [part_haute_ignorée] [LxH]

Avec `LxH` (la taille de la première image de l'app, lue dans son journal), échoue aussi si
la capture n'a pas cette taille : l'app ne couvre pas tout l'écran (bande noire).

Échoue si la zone sous la barre d'état (par défaut, les 12 % du haut sont ignorés : l'heure
du simulateur y est dessinée même quand l'app n'affiche rien) est d'une seule couleur, ou
presque : écran noir, blanc, ou app qui n'a rien dessiné. Bibliothèque standard seulement
(les runners macOS n'ont pas Pillow).
"""
import struct
import sys
import zlib


def lire_png(chemin):
    data = open(chemin, "rb").read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("pas un PNG")
    pos, idat, entete = 8, b"", None
    while pos < len(data):
        (longueur,) = struct.unpack(">I", data[pos : pos + 4])
        genre = data[pos + 4 : pos + 8]
        corps = data[pos + 8 : pos + 8 + longueur]
        if genre == b"IHDR":
            entete = struct.unpack(">IIBBBBB", corps)
        elif genre == b"IDAT":
            idat += corps
        pos += 12 + longueur
    largeur, hauteur, profondeur, couleur, _, _, entrelace = entete
    if profondeur != 8 or entrelace != 0 or couleur not in (2, 6):
        raise ValueError(f"PNG non pris en charge (profondeur {profondeur}, couleur {couleur})")
    octets = 4 if couleur == 6 else 3
    brut = zlib.decompress(idat)
    ligne = largeur * octets
    lignes, precedente, i = [], bytearray(ligne), 0
    for _ in range(hauteur):
        filtre, courante = brut[i], bytearray(brut[i + 1 : i + 1 + ligne])
        i += 1 + ligne
        for x in range(ligne):
            a = courante[x - octets] if x >= octets else 0
            b = precedente[x]
            c = precedente[x - octets] if x >= octets else 0
            if filtre == 1:
                courante[x] = (courante[x] + a) & 0xFF
            elif filtre == 2:
                courante[x] = (courante[x] + b) & 0xFF
            elif filtre == 3:
                courante[x] = (courante[x] + (a + b) // 2) & 0xFF
            elif filtre == 4:
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                courante[x] = (courante[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 0xFF
        lignes.append(bytes(courante))
        precedente = courante
    return largeur, hauteur, octets, lignes


def main():
    chemin = sys.argv[1]
    haut = float(sys.argv[2]) if len(sys.argv) > 2 else 0.12
    attendu = sys.argv[3] if len(sys.argv) > 3 else None
    largeur, hauteur, octets, lignes = lire_png(chemin)
    if attendu is not None and attendu != f"{largeur}x{hauteur}":
        print(f"❌ l'app dessine en {attendu} px mais l'écran fait {largeur}x{hauteur} px : elle ne le couvre pas")
        sys.exit(1)
    couleurs = {}
    for y in range(int(hauteur * haut), hauteur, 4):
        ligne = lignes[y]
        for x in range(0, largeur, 4):
            px = ligne[x * octets : x * octets + 3]
            couleurs[px] = couleurs.get(px, 0) + 1
    total = sum(couleurs.values())
    dominante, n = max(couleurs.items(), key=lambda kv: kv[1])
    part = n / total
    print(f"{chemin} : {largeur}×{hauteur} px, {len(couleurs)} couleurs, dominante #{dominante.hex()} ({part:.1%})")
    if len(couleurs) < 3 or part > 0.995:
        print("❌ capture vide : l'app n'a rien dessiné de visible")
        sys.exit(1)
    print("✅ la capture montre l'interface")


if __name__ == "__main__":
    main()
