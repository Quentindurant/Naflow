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

*Ajouté à ta demande le 2026-12-31 (« finis les gros détails pour que ce soit confortable,
facile et sécurisé ») : **ces points passent avant toute nouvelle fonctionnalité**, dans cet
ordre, sauf faille de sécurité urgente.*

9. **iOS vraiment testé, sans Mac** : le dépôt est public, les machines macOS de GitHub
   Actions sont donc gratuites. Un job de CI sur `macos-latest` construit l'app pour le
   simulateur iPhone, la lance (`xcrun simctl`), vérifie qu'elle s'affiche (capture, journal)
   et que `fetch` répond (B-106e2). Même chose pour l'exemple TypeScript. Mettre
   `docs/verification.md` à jour honnêtement (simulateur ≠ iPhone réel).
10. **Accessibilité** (B-030, B-031) : lecteurs d'écran TalkBack et VoiceOver (rôles,
    libellés, actions), taille de police du système. Obligatoire pour publier, et exigé en
    Europe.
11. **Zéro retouche après `naflow init --natif`** : l'app générée passe `tsc` et
    `naflow check` telle quelle (B-106g, B-101c8, B-101c7) ; composant `Image` en
    TypeScript ; conversion des styles simples (`style={{…}}`, classes Tailwind courantes)
    vers les props de `@naflow/ui` au lieu de les retirer.
12. **Un guide « de mon site Next.js à l'APK en 10 minutes »**, exécuté de bout en bout par
    la CI (la doc ne peut pas mentir), avec les messages d'erreur qui disent quoi faire.
13. **Sécurité par défaut, partout** : analyse CodeQL (Rust et TypeScript) en CI,
    `network_security_config` et `allowBackup` (B-063), audit des dépendances npm des
    paquets, et revue des sorties générées (rien de secret dans un APK ou un bundle).
14. **Préparer ce que seul le propriétaire peut faire**, avec une liste de clics claire dans
    `docs/agent/A-FAIRE-PROPRIETAIRE.md` : publier la v0.1.0, publier `@naflow/ui` et
    `@naflow/bridge` sur npm, activer les protections GitHub (analyse des secrets, blocage
    des secrets à l'envoi, signalement privé de failles), compte Apple Developer.

## Idées en vrac

- *(ajoute ici tout ce qui te passe par la tête)*
