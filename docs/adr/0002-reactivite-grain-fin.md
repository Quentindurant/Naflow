# ADR 0002 — Réactivité à grain fin (signaux) plutôt que DOM virtuel

| Statut | Date |
|---|---|
| Acceptée | 2026-12-08 |

## Contexte
React et Flutter reconstruisent une partie de l'arbre de composants à chaque changement
d'état, puis comparent l'ancien et le nouvel arbre. Ce travail est proportionnel à la taille
du composant, pas à l'ampleur réelle du changement.

## Décision
Modèle à **signaux** (inspiré de SolidJS et Leptos) : la fonction de vue s'exécute **une
seule fois**. Chaque propriété dynamique devient un effet abonné aux signaux qu'il lit.
Runtime local au thread, signaux `Copy`, scopes propriétaires pour la libération
automatique.

## Conséquences
- ➕ Le coût d'une mise à jour est proportionnel à ce qui change réellement (0,7 ms par
  frame mesurée).
- ➕ Pas de règles des hooks, ni de `useMemo` ou `key` à gérer partout.
- ➖ Il faut penser en termes de closures (`move || …`) pour les valeurs dynamiques.
- ➖ Interdiction d'écrire un signal pendant un emprunt de l'arbre (règle documentée et
  vérifiée à l'exécution).

## Alternatives écartées
- **DOM virtuel + diff** : plus simple à expliquer, mais plus coûteux.
- **Architecture Elm (messages + update)** : très prévisible, mais le diff de vue reste
  nécessaire.
