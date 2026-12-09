# ADR 0010 — Le noyau reste en Rust ; les autres langages s'y branchent par des couches

| Statut | Date |
|---|---|
| Acceptée | 2026-12-09 |

## Contexte
Imposer Rust à tous les développeurs d'apps freine l'adoption : la majorité vient de
JavaScript/TypeScript. On veut rendre le développement mobile accessible au plus grand
nombre, sans sacrifier la performance qui justifie Naflow.

## Décision
- Le **noyau** (rendu GPU, layout, texte, gestes, animations, défilement, réactivité,
  cache réseau, accès au natif) **reste en Rust**, quel que soit le langage de l'app.
- Les autres langages se branchent **par-dessus**, par couches :
  1. Rust direct (performance maximale) ;
  2. TypeScript/JSX via un moteur JS embarqué ([RFC 0004](../rfc/0004-couche-typescript-multi-langage.md)) ;
  3. projets web existants via la coque WebView ([RFC 0002](../rfc/0002-site-web-vers-app.md), [RFC 0003](../rfc/0003-depot-github-vers-app.md)) ;
  4. autres langages via une API C stable.
- **Rien de ce qui touche une frame** (dessin, animation, défilement) ne dépend du langage
  invité.

## Conséquences
- ➕ La fluidité est garantie par le noyau, même si l'app est écrite en TypeScript.
- ➕ Un seul moteur à optimiser pour tous les langages.
- ➖ Il faut maintenir des liaisons (JS, API C) et leurs types.
- ➖ Le code invité est plus lent que du Rust : les parties critiques peuvent rester en Rust.

## Alternatives écartées
- **Réécrire le noyau en TypeScript** : on perdrait la performance, la raison d'être de Naflow.
- **Rust uniquement** : trop restrictif pour l'adoption.
