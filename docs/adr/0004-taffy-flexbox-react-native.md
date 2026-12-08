# ADR 0004 — Layout flexbox (taffy) avec la sémantique de React Native

| Statut | Date |
|---|---|
| Acceptée | 2026-12-08 |

## Contexte
Les développeurs mobiles connaissent flexbox (React Native, CSS). Mais les valeurs par
défaut du CSS (`flex-shrink: 1`, `min-size: auto`) écrasent les mises en page mobiles et
coûtent cher à calculer.

## Décision
**taffy** (flexbox + grid) avec les valeurs par défaut de React Native : conteneurs en
`flex_shrink: 0` et `min_size: 0`, `.grow(v)` équivalent à `flex: v` (base 0, rétrécissable),
`row` centré verticalement, zones défilantes rétrécissables.

## Conséquences
- ➕ Comportement familier aux développeurs React Native.
- ➕ A corrigé un vrai bug rencontré pendant le développement (propagation des tailles
  minimales qui faisait exploser le buffer d'instances).
- ➖ Différent du CSS web sur ces valeurs par défaut (documenté dans le guide de l'API).

## Alternatives écartées
- **Layout maison** : trop de cas limites.
- **Valeurs par défaut du CSS** : mises en page écrasées et surprises.
