# RFC (propositions de fonctionnalités)

Toute fonctionnalité importante (nouvelle commande, nouveau module, changement d'API
publique) commence par une **RFC** : le problème, l'objectif, la conception, les phases,
les alternatives et les questions ouvertes. Le code vient après.

| N° | Titre | Statut | Version cible |
|---|---|---|---|
| [0001](0001-cli-naflow.md) | CLI `naflow` : du code au store en une commande | Proposée | 0.3 → 0.6 |
| [0002](0002-site-web-vers-app.md) | `naflow web` : transformer un site web en vraie app | Proposée | 0.2 → 0.6 |
| [0003](0003-depot-github-vers-app.md) | Du dépôt GitHub (Next.js, NestJS, TypeScript) à l'app mobile en un clic | Proposée | 0.2 → 0.6 |
| [0004](0004-couche-typescript-multi-langage.md) | Écrire une app Naflow en TypeScript (et d'autres langages), noyau en Rust | Acceptée (P0–P1 faites) | 0.5 → 0.8 |
| [0005](0005-parite-expo-et-au-dela.md) | Parité Expo et au-delà : tout ce qu'un développeur attend, dans n'importe quel langage | Proposée | 0.2 → 0.9 |
| [0006](0006-routeur-ecrans-navigation.md) | Routeur : plusieurs écrans, navigation et routes par fichiers (syntaxe de Next.js) | Acceptée (R1 et R2 faites) | 0.4 → 0.6 |
| [0007](0007-fetch-natif-sur-par-defaut.md) | `fetch` natif, sûr par défaut (HTTPS, liste blanche d'hôtes, bornes) | Acceptée (F1 faite) | 0.4 → 0.6 |
| [0008](0008-accessibilite-lecteurs-d-ecran.md) | Accessibilité : lecteurs d'écran (TalkBack, VoiceOver) avec AccessKit | Proposée | 0.5 → 0.7 |

**Cycle de vie** : Brouillon → Proposée → Acceptée → Implémentée (avec la version) — ou Rejetée (avec la raison).
