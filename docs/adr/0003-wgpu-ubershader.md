# ADR 0003 — wgpu et un ubershader unique (1 draw call par frame)

| Statut | Date |
|---|---|
| Acceptée | 2026-12-08 |

## Contexte
Il faut cibler Vulkan et GLES (Android), Metal (iOS, macOS) et DX12 (Windows). Sur mobile,
le nombre d'appels de dessin et de changements d'état GPU coûte cher.

## Décision
On utilise **wgpu** (abstraction portable). Toute la scène passe dans **un seul shader
WGSL** et **un seul draw call instancié** : chaque instance est une primitive (rectangle
arrondi SDF avec bordure, ombre, glyphe, emoji, image), avec un clip arrondi par instance.
Les glyphes et les images vivent dans des atlas (R8 et RGBA, 2048²).

## Conséquences
- ➕ Coût GPU minimal et constant, formes nettes à toutes les densités grâce aux SDF.
- ➕ Une seule implémentation pour toutes les API graphiques.
- ➖ Les effets complexes (flou d'arrière-plan, dégradés, chemins vectoriels) demanderont
  de nouveaux types de primitives, voire des passes supplémentaires.
- ➖ La taille des atlas est limitée : ils sont réinitialisés quand ils sont pleins.

## Alternatives écartées
- **Skia / Vello** : plus complets, mais plus lourds (taille de binaire, temps de compilation).
- **Une API native par plateforme** : trop de code à maintenir.
