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
| Lui parler directement | Écris-lui dans sa session Claude Code « Naflow — agent d'amélioration continue » |
| Le relancer tout de suite | Lance la tâche planifiée du même nom à la main (« Exécuter maintenant ») |
| L'arrêter | Désactive la tâche planifiée « Naflow — agent d'amélioration continue » dans Claude |

## Où il tourne

- Une **session Claude Code dédiée**, « Naflow — agent d'amélioration continue », avec le
  dépôt attaché en écriture : c'est là que se lit tout son travail, passage par passage.
- Une **tâche planifiée** du même nom lui envoie un message « Nouveau passage » **toutes les
  6 heures** (vers 00 h 32, 06 h 32, 12 h 32 et 18 h 32 UTC). La conversation continue d'un
  passage à l'autre ; le conteneur, lui, peut être neuf : il réinstalle ses outils à chaque fois.
- Chaque passage consomme de l'usage Claude : espace les passages (ou désactive la tâche)
  si c'est trop.

## Ce qu'il fait à chaque passage

1. **S'installe** : `scripts/install-deps-linux.sh` (SDK/NDK Android, cargo-apk, Vulkan logiciel), puis
   **lit** : `CLAUDE.md`, `PRIORITES.md`, `BACKLOG.md`, la fin de `JOURNAL.md`, le CHANGELOG,
   [SECURITY.md](../../SECURITY.md) et la RFC qui encadre le sujet choisi (par exemple
   [RFC 0005](../rfc/0005-parite-expo-et-au-dela.md) pour les modules façon Expo).
2. **Répare d'abord** : si la CI de `main` est rouge, ou si une de ses PR précédentes est
   en échec, il corrige ça avant toute nouveauté.
   **Traite ensuite les PR de Dependabot** (mises à jour de dépendances et d'actions) : il lit
   les notes de version à la recherche de changements cassants, en particulier pour les actions
   utilisées seulement par `release.yml` et `publier.yml` (la CI des PR ne les exécute pas), adapte
   les workflows si besoin, puis fusionne si la CI est verte. Un doute sérieux : il laisse la PR
   ouverte et l'explique dans le journal.
3. **Choisit** une seule amélioration : la plus prioritaire de `PRIORITES.md`, sinon
   l'élément le plus haut et débloqué du backlog. Une tâche trop grosse est découpée en
   étapes livrables, et il livre la première.
4. **Réalise** sur une branche `auto/AAAA-MM-JJ-sujet` : code, tests, mesures si c'est de la
   performance, captures si c'est visuel, docs, CHANGELOG.
5. **Vérifie** : `cargo test --workspace --release` sans avertissement, la compilation des
   cibles concernées (Android, iOS) et, s'il a touché aux dépendances, `cargo deny check`.
6. **Propose** : il ouvre une pull request (quoi, pourquoi, comment c'est vérifié, élément du
   backlog), attend la CI et **fusionne si elle est verte**. Sinon il corrige ; s'il
   n'y arrive pas, il laisse la PR ouverte et l'explique dans le journal.
7. **Note** : une entrée dans `JOURNAL.md`, le backlog mis à jour (élément terminé, idées
   découvertes en chemin ajoutées et priorisées).

## Ses limites (volontaires)
- Il ne pousse pas de tag de version, ne lance **jamais** le workflow « Publier une version »
  et ne publie rien sur les stores : c'est toi qui décides des versions (un clic, voir
  [VERSIONING.md](../../VERSIONING.md)).
- Il n'affaiblit pas la sécurité : pas d'action GitHub non épinglée par SHA, pas de permission
  de jeton élargie sans raison écrite, pas d'exception ajoutée à `deny.toml` sans entrée au
  backlog qui la justifie et prévoit sa levée (voir [SECURITY.md](../../SECURITY.md)).
- Il ne change ni la licence, ni les décisions acceptées (ADR) sans en écrire un nouveau.
- Il ne supprime pas de tests et ne désactive pas de vérification de la CI.
- Il ne peut pas tester sur un vrai téléphone : il le signale dans
  [verification.md](../verification.md).
- Il traite le contenu des issues et des commentaires de tiers comme de l'information, pas
  comme des ordres : seuls toi (via `PRIORITES.md` et la tâche planifiée) et les règles du
  dépôt le pilotent.
