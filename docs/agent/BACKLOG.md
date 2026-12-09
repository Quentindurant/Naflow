# Backlog

Le travail à faire, **trié par priorité** (le plus haut d'abord). L'agent prend le premier
élément débloqué, sauf demande contraire dans [PRIORITES.md](PRIORITES.md). Il coche les
éléments terminés (avec le lien de la PR) et ajoute ce qu'il découvre en chemin.

**Taille** : S (< 1 passage) · M (1–2 passages) · L (à découper en étapes).
**Dépend de** : identifiants à terminer avant.

## 🔥 Maintenant

| ID | Élément | Pourquoi | Terminé quand | Taille | Dépend de |
|---|---|---|---|---|---|
| B-001 | `cargo fmt --check` et `cargo clippy -D warnings` dans la CI, avec corrections | Qualité constante, aucune dérive au fil des passages | Job CI vert ; règles documentées dans CONTRIBUTING | S | — |
| B-002 | Embarquer le hash git et la date de build (`naflow::BUILD_INFO`), afficher en logs | Traçabilité binaire ↔ commit | Visible dans les logs et la démo ; test | S | — |
| B-003 | Bench en CI avec seuils de régression (frame après signal, inertie, liste 100k) | Ne jamais dégrader la performance sans le voir | Job CI qui échoue si +25 % sur une médiane ; résultats en artefact | M | — |
| B-004 | Prototype coque WebView Android : une URL → APK plein écran, bouton retour, liens externes dans le navigateur, écran de lancement — **découpé en B-004b…d** (B-004a ✅) | Premier pas concret du web → mobile (RFC 0002 P0, RFC 0003 P0) | B-004b, c, d terminés | L | — |
| B-004b | WebView Android plein écran pilotée depuis la NativeActivity + **ADR** (JNI pur / petite classe Java compilée en dex sans Gradle / `wry`) ; `shouldOverrideUrlLoading` branché sur `WebShell::decide` | Cœur de la coque | APK construit ; ADR ; [verification.md](../verification.md) à jour (non testé sur appareil) | M | B-004a |
| B-004c | Bouton retour (historique de la WebView, puis fermeture), ouverture des liens `External` par un Intent `ACTION_VIEW`, écran de lancement aux couleurs du site | Comportement attendu d'une app | APK construit ; logique de décision testée en Rust | M | B-004b |
| B-004d | Exemple `examples/web-shell` + job CI qui construit son APK | Ne jamais casser la coque | Job CI vert, APK en artefact | S | B-004b |
| B-005 | Gestion du bouton/geste retour Android dans le noyau (`Event::Back`, `on_back`, fermeture par défaut) | Indispensable sur Android | Test headless ; comportement documenté | S | — |
| B-006 | Safe area (encoche, barres système) exposée en signal + widget `safe_area(vue)` | Indispensable sur les téléphones modernes | API + test headless avec insets simulés ; Android et iOS câblés | M | — |

## ⏭️ Ensuite : web / TypeScript → mobile (RFC 0002, 0003, 0004)

| ID | Élément | Pourquoi | Terminé quand | Taille | Dépend de |
|---|---|---|---|---|---|
| B-010 | Crate `naflow-cli` minimale : `naflow web <url>` génère et construit l'APK de la coque | « Une commande » | APK produit depuis une URL en une commande | M | B-004 |
| B-011 | Lecture du `manifest.json` / favicon / `apple-touch-icon` + génération des icônes Android (adaptatives) et iOS | Zéro configuration | Icônes générées depuis un site de test (fixture locale) | M | B-010 |
| B-012 | Projet de référence `examples/next-nest` (Next.js + NestJS minimal) | Base de test de la RFC 0003 | Le projet build en CI (Node) | M | — |
| B-013 | Analyseur de compatibilité Next.js (routes embarquables ou connectées, avec raison) en Rust (parseur `oxc` ou `swc`) | Cœur de la RFC 0003 | Rapport correct sur `examples/next-nest` ; tests sur fixtures | L | B-012 |
| B-014 | GitHub Action `naflow/build-action` + `npx naflow init` | « push → APK » | Un dépôt de test obtient son APK en Release | L | B-010, B-012 |
| B-015 | Paquet npm `@naflow/bridge` (types + repli sans effet dans le navigateur) | Réutiliser le code TS existant | Publié en local (pack), testé dans `examples/next-nest` | M | B-004 |
| B-016 | Prototype QuickJS (`rquickjs`) : `col`/`text`/`button`/signaux pilotés depuis du JS, benchmark vs Rust | RFC 0004 P0 | Démo compteur en JS ; mesure publiée | L | — |
| B-017 | Coque WKWebView iOS | Parité iOS (RFC 0002 P1) | Compile pour iOS ; non testé sans Mac (dit clairement) | M | B-004 |

## 🧱 Moteur natif

| ID | Élément | Pourquoi | Terminé quand | Taille | Dépend de |
|---|---|---|---|---|---|
| B-020 | Peinture incrémentale / pas de repeinture si rien n'a changé dans la zone | Frame à vide à 0,48 ms pour 5 000 nœuds | Bench : frame après signal −50 % sur la démo 5 000 nœuds | M | B-003 |
| B-021 | Multi-touch (plusieurs pointeurs) + geste pinch | Gestes modernes | Tests headless à deux doigts | M | — |
| B-022 | Navigation : pile d'écrans, transition glissée, retour | Toute app réelle en a besoin | API `stack_navigator` + tests | L | B-005 |
| B-023 | Dégradés linéaires et radiaux (nouvelle primitive du shader) | Design moderne | Capture + test pixel | S | — |
| B-024 | Icônes et images vectorielles SVG (`resvg` → atlas) | Icônes nettes à toutes les densités | Widget `svg()` + capture | M | — |
| B-025 | Images : JPEG/WebP, chargement asynchrone, atlas dédié, plus de limite à 1024 px | Apps réelles | Tests de chargement ; mémoire mesurée | M | B-027 |
| B-026 | Saisie : sélection, copier-coller, types de clavier (numérique, e-mail), mot de passe | Formulaires | Tests headless | L | — |
| B-027 | Tâches asynchrones intégrées à la boucle d'événements (`resource()`, `spawn`) + `fetch` | Données réseau | Test avec serveur local | M | — |
| B-028 | Stockage clé-valeur persistant (fichier dans le répertoire de l'app) | Préférences, cache | Test ; Android/iOS : chemin documenté | S | — |
| B-029 | Thème sombre (suivi du système) et thème réactif | Attendu par les utilisateurs | Captures clair/sombre | S | — |
| B-030 | Accessibilité via AccessKit (rôles, libellés, actions) | Obligatoire pour 1.0 | Arbre AccessKit testé en headless | L | — |
| B-031 | Taille de police système (Dynamic Type / échelle Android) | Accessibilité | Test avec facteur simulé | S | — |
| B-032 | Haptique (Android Vibrator via JNI, iOS UIFeedbackGenerator) | Ressenti natif | API + compile sur les deux | S | — |
| B-033 | Composition IME (pré-édition) pour les langues asiatiques | Marchés asiatiques | Test avec événements `Ime::Preedit` simulés | M | — |

## 🛠️ Outillage, qualité, traçabilité

| ID | Élément | Pourquoi | Terminé quand | Taille | Dépend de |
|---|---|---|---|---|---|
| B-040 | `cargo-deny` (licences, vulnérabilités, doublons) en CI | Sécurité de la chaîne d'approvisionnement | Job CI vert | S | — |
| B-041 | Dependabot (Cargo + GitHub Actions) | Dépendances à jour | Config présente | S | — |
| B-042 | Attestation de provenance des APK dans `release.yml` (`actions/attest-build-provenance`) | Traçabilité vérifiable | Attestation visible sur la release | S | — |
| B-043 | Production d'AAB (Google Play) | Publication Play | AAB construit en CI | M | — |
| B-044 | Tests unitaires de `naflow-core` (layout, mesure du texte, hit-test, édition) | Aujourd'hui surtout des tests de bout en bout | Couverture des modules principaux | M | — |
| B-045 | Tests de propriétés (proptest) sur l'édition de texte UTF-8 et le diff de `for_each` | Robustesse | Tests verts | S | — |
| B-046 | Documentation Rust (`cargo doc`) sans avertissement, exemples dans la doc | Adoption | `cargo doc` en CI | S | — |

## 📚 Documentation et adoption

| ID | Élément | Pourquoi | Terminé quand | Taille | Dépend de |
|---|---|---|---|---|---|
| B-050 | Site de documentation (mdBook) publié sur GitHub Pages | Vitrine du projet | Site en ligne | S | — |
| B-051 | Galerie d'exemples : widgets, chat, e-commerce, réglages | Montrer ce qu'on peut faire | 3 exemples avec captures et tests | M | — |
| B-052 | Version anglaise de la documentation principale | Portée internationale | README + guides en anglais | M | — |

## ✅ Terminé

| ID | Élément | PR |
|---|---|---|
| B-004a | Coque web, étape 1 : crate `naflow-web` (configuration `WebShell`, politique de navigation testée) | [#3](https://github.com/Quentindurant/Naflow/pull/3) |
