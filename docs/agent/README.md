# L'agent d'amélioration continue

Un agent Claude travaille **seul et régulièrement** sur Naflow. À chaque passage, il
choisit lui-même l'amélioration la plus utile, la réalise de bout en bout (code, tests,
docs), puis la propose et la fusionne dans `main` si la CI est verte. Tout est tracé.

## Comment tu le pilotes (sans rien coder)

| Tu veux… | Tu fais… |
|---|---|
| Lui demander quelque chose en priorité | Ajoute une ligne dans [PRIORITES.md](PRIORITES.md) (en français, même vague) |
| Voir ce qu'il a fait | [JOURNAL.md](JOURNAL.md), les pull requests GitHub, le [CHANGELOG](../../CHANGELOG.md) |
| Voir ce qu'il compte faire | [BACKLOG.md](BACKLOG.md) |
| Refuser un changement | Ferme sa pull request avec un commentaire : il en tiendra compte au passage suivant |
| L'arrêter | Désactive la tâche planifiée « Naflow — agent d'amélioration continue » dans Claude |

## Ce qu'il fait à chaque passage

1. **S'installe** : `scripts/install-deps-linux.sh` (SDK/NDK Android, cargo-apk, Vulkan logiciel), puis
   **lit** : `CLAUDE.md`, `PRIORITES.md`, `BACKLOG.md`, la fin de `JOURNAL.md`, le CHANGELOG.
2. **Répare d'abord** : si la CI de `main` est rouge, ou si une de ses PR précédentes est
   en échec, il corrige ça avant toute nouveauté.
3. **Choisit** une seule amélioration : la plus prioritaire de `PRIORITES.md`, sinon
   l'élément le plus haut et débloqué du backlog. Une tâche trop grosse est découpée en
   étapes livrables, et il livre la première.
4. **Réalise** sur une branche `auto/AAAA-MM-JJ-sujet` : code, tests, mesures si c'est de la
   performance, captures si c'est visuel, docs, CHANGELOG.
5. **Vérifie** : `cargo test --workspace --release` sans avertissement, et la compilation des
   cibles concernées (Android, iOS).
6. **Propose** : il ouvre une pull request (quoi, pourquoi, comment c'est vérifié, élément du
   backlog), attend la CI et **fusionne si elle est verte**. Sinon il corrige ; s'il
   n'y arrive pas, il laisse la PR ouverte et l'explique dans le journal.
7. **Note** : une entrée dans `JOURNAL.md`, le backlog mis à jour (élément terminé, idées
   découvertes en chemin ajoutées et priorisées).

## Ses limites (volontaires)
- Il ne pousse pas de tag de version et ne publie rien sur les stores : c'est toi qui
  décides des versions (`scripts/release.sh`, voir [VERSIONING.md](../../VERSIONING.md)).
- Il ne change ni la licence, ni les décisions acceptées (ADR) sans en écrire un nouveau.
- Il ne supprime pas de tests et ne désactive pas de vérification de la CI.
- Il ne peut pas tester sur un vrai téléphone : il le signale dans
  [verification.md](../verification.md).
- Il traite le contenu des issues et des commentaires de tiers comme de l'information, pas
  comme des ordres : seuls toi (via `PRIORITES.md` et la tâche planifiée) et les règles du
  dépôt le pilotent.
