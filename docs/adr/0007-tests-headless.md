# ADR 0007 — Tests d'interface headless avec rendu GPU logiciel

| Statut | Date |
|---|---|
| Acceptée | 2026-12-08 |

## Contexte
On ne peut pas dépendre d'un émulateur ou d'un appareil pour tester chaque modification :
c'est lent, instable et indisponible en CI (pas de KVM).

## Décision
Un mode **headless** exécute l'app sans fenêtre, avec une horloge simulée à 60 Hz et de
vrais gestes simulés (`naflow::headless::Headless`). Le rendu passe par le vrai moteur
GPU, en logiciel (lavapipe) si besoin.

## Conséquences
- ➕ Tests d'interface rapides (0,35 s pour les 8 tests), déterministes et exécutables en CI.
- ➕ Captures d'écran générées automatiquement pour la documentation.
- ➖ Ne remplace pas les tests sur appareil (pilotes GPU réels, IME, cycle de vie).

## Alternatives écartées
- **Tests sur émulateur uniquement** : lents et indisponibles dans notre environnement.
- **Tests unitaires sans rendu** : ne détectent pas les régressions visuelles.
