# Priorités du propriétaire

> Ce fichier est **à toi**. Écris ici, en français et aussi vaguement que tu veux, ce que tu
> veux voir avancer en premier. L'agent le lit avant tout le reste et traite ces demandes
> en priorité. Il peut seulement ajouter un statut à la fin d'une ligne (✅ fait, 🚧 en
> cours, avec le lien de la PR) ; il ne modifie ni ne supprime tes demandes.

## En cours de priorité

1. Rendre **hyper simple** le passage d'un projet web/TypeScript (Next.js en front, NestJS
   en API) à une app mobile : à terme, un lien GitHub et un bouton (RFC 0003).
2. Que les développeurs JavaScript/TypeScript puissent utiliser Naflow sans apprendre
   Rust, **sans perdre la fluidité** : le noyau reste en Rust (RFC 0004, ADR 0010). — 🚧 TypeScript/JSX rendu en natif, structure façon Next.js ([PR #22](https://github.com/Quentindurant/Naflow/pull/22))
3. Un déploiement mobile **simple** (Android puis iOS), plus simple que Flutter et React
   Native. — 🚧 CLI `naflow` ([PR #8](https://github.com/Quentindurant/Naflow/pull/8)), APK à chaque push ([PR #10](https://github.com/Quentindurant/Naflow/pull/10))
4. Garder une **traçabilité totale** : versions, CHANGELOG, décisions, vérifications.

*Ajouté à ta demande le 2026-12-09 :*

5. **Corriger les failles de sécurité** et rester sûr par défaut (dépendances, CI,
   publication, coque web, modules natifs). — ✅ premier durcissement : [PR #4](https://github.com/Quentindurant/Naflow/pull/4) ; suite au backlog (section Sécurité)
6. Un framework **hyper puissant**, avec **toutes les fonctionnalités qu'un développeur
   attend**, dont **celles d'Expo** : configuration d'app en un fichier, modules natifs
   (caméra, notifications, stockage sécurisé, localisation…), navigation, rechargement à
   chaud, builds, mises à jour OTA, publication sur les stores. Voir la
   [RFC 0005](../rfc/0005-parite-expo-et-au-dela.md). — 🚧 `naflow.toml` ([#6](https://github.com/Quentindurant/Naflow/pull/6)), modules natifs ([#7](https://github.com/Quentindurant/Naflow/pull/7)), CLI ([#8](https://github.com/Quentindurant/Naflow/pull/8)), builds CI ([#10](https://github.com/Quentindurant/Naflow/pull/10))
7. **Super puissant peu importe le langage** (Rust, TypeScript, puis Kotlin, Swift,
   Python, C#…) et **simple d'utilisation** (une commande pour créer, lancer, publier).
8. L'agent **travaille et pousse seul** sur le dépôt, sans attendre le propriétaire.

## Idées en vrac

- *(ajoute ici tout ce qui te passe par la tête)*
