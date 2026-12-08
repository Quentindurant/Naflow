# ADR 0008 — Mélange des couleurs dans l'espace sRGB

| Statut | Date |
|---|---|
| Acceptée | 2026-12-08 |

## Contexte
Mélanger les couleurs en espace linéaire est physiquement plus juste, mais donne des
ombres et des transparences différentes de celles des navigateurs et des outils de design
(Figma), donc différentes des maquettes.

## Décision
Le mélange se fait dans l'**espace sRGB**, avec de l'alpha prémultiplié. On choisit en
priorité une surface non-sRGB, et les couleurs du shader restent en sRGB.

## Conséquences
- ➕ Le rendu correspond aux maquettes Figma et au web.
- ➖ Les dégradés sont légèrement plus sombres au milieu qu'en espace linéaire (même
  comportement que les navigateurs).

## Alternatives écartées
- **Mélange linéaire** : plus juste physiquement, mais différent des maquettes.
