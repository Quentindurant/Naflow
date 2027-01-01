# Feuille de route

Les versions suivent [SemVer](../VERSIONING.md). Les dates ne sont pas fixées : une
version sort quand ses critères sont remplis et vérifiés.

> **Priorité (2026-12-08)** : rendre **trivial le passage d'un projet web/TypeScript
> (Next.js, NestJS) à une app mobile**. Le site web → app et l'import depuis GitHub passent
> donc avant le reste ([RFC 0002](rfc/0002-site-web-vers-app.md), [RFC 0003](rfc/0003-depot-github-vers-app.md)).
> Ensuite, écrire une app Naflow en **TypeScript** sans perdre la fluidité, le noyau restant
> en Rust ([RFC 0004](rfc/0004-couche-typescript-multi-langage.md), [ADR 0010](adr/0010-noyau-rust-langages-en-couches.md)).
>
>
> **Ajout (2026-12-09)** : **parité Expo et au-delà** ([RFC 0005](rfc/0005-parite-expo-et-au-dela.md)) :
> `naflow.toml`, modules natifs, routeur, CLI, rechargement à chaud, OTA, publication sur
> les stores, dans **n'importe quel langage**. Et la **sécurité par défaut** ([SECURITY.md](../SECURITY.md)).
>
> Le travail au jour le jour est détaillé dans le [backlog de l'agent](agent/BACKLOG.md).

## ✅ 0.1.0 — Fondations (2026-12-08)
Moteur complet : réactivité, layout, texte, rendu GPU, gestes, animations, APK Android,
tests headless, CI. Détail dans le [CHANGELOG](../CHANGELOG.md).

## 0.2.0 — Sur de vrais téléphones + première app web
- [ ] Tester sur un appareil Android réel et remplir [verification.md](verification.md)
- [ ] Safe area (encoche, barre de gestes), bouton et geste retour Android
- [ ] Coque WebView Android : une URL → APK, écran de lancement, liens externes, écran hors-ligne (RFC 0002 P0, RFC 0003 P0)
- [ ] Mesure du démarrage à froid
- [ ] `naflow.toml` : un seul fichier de configuration d'app (RFC 0005 P0)
- [ ] Socle des modules natifs + `device`, `application`, `clipboard`, `haptics`, `linking`, `storage`, `secure_store` (RFC 0005 P0)
- [x] Durcissement de sécurité : cargo-deny, Dependabot, CI et release au moindre privilège, `SECURITY.md`, publication en un clic

## 0.3.0 — Dépôt Next.js → APK
- [ ] `npx naflow init` + GitHub Action `naflow/build-action` : push → APK dans les Releases (RFC 0003 P1)
- [ ] Analyseur de compatibilité Next.js, modes embarqué / connecté / hybride, `@naflow/next` (RFC 0003 P2)
- [ ] Lecture du manifest, génération des icônes (RFC 0002 P1)
- [x] Projet de référence `examples/next-nest`
- [x] CLI `naflow new` / `doctor` / `check` / `sync` / `build android` / `run android` (RFC 0001, RFC 0005 P0)

## 0.4.0 — TypeScript natif + iOS
- [ ] `@naflow/bridge` (API typée : partage, haptique, biométrie, stockage sécurisé) et `@naflow/nest` (push, CORS, liens profonds) (RFC 0003 P3)
- [ ] Coque WKWebView iOS, build iOS dans l'Action (macOS), AAB, publication Play / TestFlight (RFC 0003 P4)
- [ ] Cache hors-ligne Rust et préchargement (RFC 0002 P2)
- [ ] Routeur : pile, onglets, modales, liens profonds (RFC 0005 P1)
- [ ] `status_bar`, `splash_screen`, `screen_orientation`, `file_system`, `network`, notifications locales, `location`, polices personnalisées (RFC 0005 P1)

## 0.5.0 — Un clic
- [ ] GitHub App : bouton « Créer mon app mobile » qui ouvre une PR de configuration (RFC 0003 P5)
- [ ] Tableau de bord des builds, glisser-déposer d'un dossier
- [ ] Notifications push de bout en bout (FCM / APNs)
- [x] TypeScript natif : QuickJS embarqué, `@naflow/ui` (signaux, composants, JSX, types), structure imposée façon Next.js, `naflow new --typescript` ([ADR 0012](adr/0012-typescript-quickjs-reactivite-cote-js.md)) ; reste le benchmark (B-016b)
- [ ] Naflow Go (QR code, rechargement à chaud TypeScript), inspecteur (RFC 0005 P2)
- [ ] Caméra, galerie, audio/vidéo, SQLite, connexion OAuth (PKCE), biométrie, capteurs (RFC 0005 P2)

## 0.6.0 — Écrans natifs et autres stacks
- [ ] Migration progressive : écrans natifs Naflow mêlés aux pages web (RFC 0002 P5)
- [ ] Vite/React, Vue/Nuxt, Angular, SvelteKit, Remix (RFC 0003 P6)
- [ ] CLI : `naflow dev android|ios` avec rechargement à chaud ([RFC 0001](rfc/0001-cli-naflow.md))
- [ ] Rechargement à chaud du TypeScript (`naflow dev`, RFC 0004 P2) — `@naflow/ui` + JSX + types : fait

## 0.7.0 — Moteur natif complet
- [ ] Navigation : pile d'écrans, onglets, transitions, glisser pour revenir
- [ ] Saisie : sélection, copier-coller, IME (chinois, japonais, coréen), types de clavier
- [ ] Multi-touch et gestes (pinch, glisser pour fermer)
- [ ] Accessibilité : TalkBack et VoiceOver (AccessKit, [RFC 0008](rfc/0008-accessibilite-lecteurs-d-ecran.md)), tailles de police système (faites, B-031)
- [ ] Comparatif QuickJS / Hermes → ADR (RFC 0004 P3)
- [ ] Mises à jour OTA signées, `naflow submit android|ios` (RFC 0005 P3)

## 0.8.0 — Expérience de développement
- [ ] Hot reload, inspecteur d'interface
- [ ] Peinture incrémentale (performance)
- [ ] Modules natifs : caméra, fichiers, pont Kotlin/Swift pour les modules tiers (socle `naflow-modules`, `device`, `application` et permissions typées : fait)
- [ ] `naflow-ffi` : API C stable + liaisons Kotlin, Swift, Python générées (RFC 0004 P4, RFC 0005 P3)

## 0.9.0 — Tout le reste d'Expo, tous les langages
- [ ] Cartes, achats intégrés, tâches de fond, widgets d'écran d'accueil (RFC 0005 P4)
- [ ] Liaisons C#, Go, Dart ; guides « Naflow en X » pour chaque langage

## 1.0.0 — Stabilité
Critères : API stable et documentée, accessibilité complète, matrice d'au moins 10
appareils testés, une app publiée sur chaque store avec Naflow, un projet Next.js + NestJS
converti en un clic et validé par la revue Apple.
