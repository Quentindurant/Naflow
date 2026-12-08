# Feuille de route

Les versions suivent [SemVer](../VERSIONING.md). Les dates ne sont pas fixées : une
version sort quand ses critères sont remplis et vérifiés.

> **Priorité (2026-12-08)** : rendre **trivial le passage d'un projet web/TypeScript
> (Next.js, NestJS) à une app mobile**. Le site web → app et l'import depuis GitHub passent
> donc avant le reste ([RFC 0002](rfc/0002-site-web-vers-app.md), [RFC 0003](rfc/0003-depot-github-vers-app.md)).

## ✅ 0.1.0 — Fondations (2026-12-08)
Moteur complet : réactivité, layout, texte, rendu GPU, gestes, animations, APK Android,
tests headless, CI. Détail dans le [CHANGELOG](../CHANGELOG.md).

## 0.2.0 — Sur de vrais téléphones + première app web
- [ ] Tester sur un appareil Android réel et remplir [verification.md](verification.md)
- [ ] Safe area (encoche, barre de gestes), bouton et geste retour Android
- [ ] Coque WebView Android : une URL → APK, écran de lancement, liens externes, écran hors-ligne (RFC 0002 P0, RFC 0003 P0)
- [ ] Mesure du démarrage à froid

## 0.3.0 — Dépôt Next.js → APK
- [ ] `npx naflow init` + GitHub Action `naflow/build-action` : push → APK dans les Releases (RFC 0003 P1)
- [ ] Analyseur de compatibilité Next.js, modes embarqué / connecté / hybride, `@naflow/next` (RFC 0003 P2)
- [ ] Lecture du manifest, génération des icônes (RFC 0002 P1)
- [ ] Projet de référence `examples/next-nest`

## 0.4.0 — TypeScript natif + iOS
- [ ] `@naflow/bridge` (API typée : partage, haptique, biométrie, stockage sécurisé) et `@naflow/nest` (push, CORS, liens profonds) (RFC 0003 P3)
- [ ] Coque WKWebView iOS, build iOS dans l'Action (macOS), AAB, publication Play / TestFlight (RFC 0003 P4)
- [ ] Cache hors-ligne Rust et préchargement (RFC 0002 P2)

## 0.5.0 — Un clic
- [ ] GitHub App : bouton « Créer mon app mobile » qui ouvre une PR de configuration (RFC 0003 P5)
- [ ] Tableau de bord des builds, glisser-déposer d'un dossier
- [ ] Notifications push de bout en bout (FCM / APNs)

## 0.6.0 — Écrans natifs et autres stacks
- [ ] Migration progressive : écrans natifs Naflow mêlés aux pages web (RFC 0002 P5)
- [ ] Vite/React, Vue/Nuxt, Angular, SvelteKit, Remix (RFC 0003 P6)
- [ ] CLI native : `naflow new`, `naflow dev android|ios`, `naflow doctor` ([RFC 0001](rfc/0001-cli-naflow.md))

## 0.7.0 — Moteur natif complet
- [ ] Navigation : pile d'écrans, onglets, transitions, glisser pour revenir
- [ ] Saisie : sélection, copier-coller, IME (chinois, japonais, coréen), types de clavier
- [ ] Multi-touch et gestes (pinch, glisser pour fermer)
- [ ] Accessibilité : TalkBack et VoiceOver (AccessKit), tailles de police système

## 0.8.0 — Expérience de développement
- [ ] Hot reload, inspecteur d'interface
- [ ] Peinture incrémentale (performance)
- [ ] Modules natifs : caméra, fichiers, pont Kotlin/Swift pour les modules tiers

## 1.0.0 — Stabilité
Critères : API stable et documentée, accessibilité complète, matrice d'au moins 10
appareils testés, une app publiée sur chaque store avec Naflow, un projet Next.js + NestJS
converti en un clic et validé par la revue Apple.
