# Documentation de Naflow

## Comprendre
- [Vision](vision.md) : pourquoi Naflow, les objectifs mesurables, comment dépasser Flutter et React Native
- [Architecture](architecture.md) : les couches, le cycle d'une mise à jour, le rendu
- [Performance](performance.md) : méthode, résultats, pistes d'optimisation
- [Matrice de vérification](verification.md) : ce qui est vérifié, compilé seulement ou non testé

## Utiliser
- [Démarrage](guide/demarrage.md) : lancer la démo, créer son app
- [Guide de l'API](guide/api.md) : widgets, modificateurs, réactivité, animations
- [Tests](guide/tests.md) : tester son interface sans téléphone
- [TypeScript](guide/typescript.md) : écrire son app en TypeScript/JSX, rendue en natif
- [CLI `naflow`](guide/cli.md) : créer, vérifier, construire et lancer une app
- [`naflow.toml`](guide/naflow-toml.md) : configurer son app en un seul fichier (modules, permissions, liens profonds)
- [Modules natifs](guide/modules.md) : appareil, application, permissions (équivalents des `expo-*`), testables sans téléphone

## Déployer
- [Android](deploiement/android.md)
- [iOS](deploiement/ios.md)
- [GitHub Actions](deploiement/github-actions.md) : un APK à chaque push, sans service tiers

## Décider et planifier
- [Feuille de route](roadmap.md)
- [RFC](rfc/README.md) : propositions de fonctionnalités (CLI, site web → app, dépôt Next.js/NestJS → app, couche TypeScript, parité Expo et multi-langage)
- [ADR](adr/README.md) : décisions d'architecture et leurs raisons

## Agent d'amélioration continue
- [Fonctionnement](agent/README.md) : comment l'agent travaille seul et comment le piloter
- [Priorités du propriétaire](agent/PRIORITES.md) · [Backlog](agent/BACKLOG.md) · [Journal](agent/JOURNAL.md)

## Traçabilité
- [CHANGELOG](../CHANGELOG.md) : tout ce qui change, version par version
- [VERSIONING](../VERSIONING.md) : politique de versions et processus de release
- [CONTRIBUTING](../CONTRIBUTING.md) : conventions de commits, définition de « terminé »
