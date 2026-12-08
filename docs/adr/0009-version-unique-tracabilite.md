# ADR 0009 — Version unique et traçabilité totale

| Statut | Date |
|---|---|
| Acceptée | 2026-12-08 |

## Contexte
Le projet comporte 6 crates. Il faut pouvoir répondre à tout moment : quelle version
tourne, qu'est-ce qui a changé, pourquoi cette décision a été prise ?

## Décision
- **Une seule version** pour tout l'espace de travail (`workspace.package.version`),
  exposée dans le code (`naflow::VERSION`) et dans les logs au démarrage.
- **SemVer** ([VERSIONING.md](../../VERSIONING.md)), tags git annotés `vX.Y.Z`.
- **Conventional Commits** et **Keep a Changelog** ([CONTRIBUTING.md](../../CONTRIBUTING.md)).
- **ADR** pour les décisions et **RFC** pour les grosses fonctionnalités, avant le code.
- **CI** : chaque commit est testé ; chaque tag produit une release avec l'APK.

## Conséquences
- ➕ Historique lisible et notes de version faciles à produire.
- ➕ Une app peut afficher la version de Naflow qu'elle embarque.
- ➖ Un peu de discipline à chaque commit (entrée de CHANGELOG obligatoire).

## Alternatives écartées
- **Versions indépendantes par crate** : plus fin, mais trop complexe à ce stade.
