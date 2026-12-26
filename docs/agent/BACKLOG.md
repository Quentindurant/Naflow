# Backlog

Le travail à faire, **trié par priorité** (le plus haut d'abord). L'agent prend le premier
élément débloqué, sauf demande contraire dans [PRIORITES.md](PRIORITES.md). Il coche les
éléments terminés (avec le lien de la PR) et ajoute ce qu'il découvre en chemin.

**Taille** : S (< 1 passage) · M (1–2 passages) · L (à découper en étapes).
**Dépend de** : identifiants à terminer avant.

## 🔥 Maintenant

| ID | Élément | Pourquoi | Terminé quand | Taille | Dépend de |
|---|---|---|---|---|---|
| B-003 | ✅ ([#39](https://github.com/Quentindurant/Naflow/pull/39)) Bench en CI avec seuils de régression (frame après signal, inertie, liste 100k) | Ne jamais dégrader la performance sans le voir | Job CI qui échoue si +25 % sur une médiane ; résultats en artefact | M | — |
| B-004 | Prototype coque WebView Android : une URL → APK plein écran, bouton retour, liens externes dans le navigateur, écran de lancement — **découpé en B-004b…d** (B-004a à g ✅) | Premier pas concret du web → mobile (RFC 0002 P0, RFC 0003 P0) | tout terminé | L | — |
| B-005 | ✅ Gestion du bouton/geste retour Android dans le noyau (`Event::Back`, `on_back`, fermeture par défaut) — [#21](https://github.com/Quentindurant/Naflow/pull/21) | Indispensable sur Android | Test headless ; comportement documenté | S | — |
| B-006 | — **découpé** : B-006a ✅ ([#26](https://github.com/Quentindurant/Naflow/pull/26)) API, test headless, Android ; B-006b ✅ ([#38](https://github.com/Quentindurant/Naflow/pull/38)) iOS : marges tirées des cadres `outer_*`/`inner_*` de winit (zone sûre de UIKit), surface de rendu à la taille de toute la fenêtre ; compilé, jamais lancé sur un iPhone — Safe area (encoche, barres système) exposée en signal + widget `safe_area(vue)` | Indispensable sur les téléphones modernes | API + test headless avec insets simulés ; Android et iOS câblés | M | — |
| B-073 | — **découpé** : B-073a ✅ ([#29](https://github.com/Quentindurant/Naflow/pull/29)) `clipboard` : API Rust et TypeScript, simulé, bureau ; B-073b ✅ ([#31](https://github.com/Quentindurant/Naflow/pull/31)) Android : `ClipboardManager` par JNI dans la nouvelle crate `naflow-android` (ADR 0011 amendé), essai sur émulateur ; **B-073c** : iOS `UIPasteboard` et retour haptique (liaisons `objc2` `unsafe` → même démarche, crate iOS confinée) ; B-073d ✅ ([#32](https://github.com/Quentindurant/Naflow/pull/32)) `haptics` Android, bureau, simulé, TypeScript ; B-073e ✅ ([#34](https://github.com/Quentindurant/Naflow/pull/34)) `linking.open_url` (Android, bureau, simulé, TypeScript ; schémas dangereux refusés) ; B-073e2 ✅ ([#37](https://github.com/Quentindurant/Naflow/pull/37)) lien de lancement (`initial_url`, `getInitialURL`) ; **B-073e3** : lien reçu quand l'app tourne déjà (`onNewIntent` : NativeActivity ne le transmet pas, même besoin d'une classe Java) ; B-073f ✅ ([#35](https://github.com/Quentindurant/Naflow/pull/35)) `keep_awake` : API Rust et TypeScript, simulé, bureau ; B-073f2 ✅ ([#36](https://github.com/Quentindurant/Naflow/pull/36)) Android : `Window.addFlags` sur le thread UI Java, classe Java en dex dans `naflow-android` (ADR 0011 amendé) ; `AndroidApp::set_window_flags` écarté (se bloque sous winit) — Modules `clipboard`, `haptics` (remplace B-032), `linking` (ouvrir une URL, lire le lien profond de lancement), `keep_awake` | Les plus demandés, faciles | API + backend simulé testé ; compile Android/iOS | M | B-072 |

## ⏭️ Ensuite : web / TypeScript → mobile (RFC 0002, 0003, 0004)

| ID | Élément | Pourquoi | Terminé quand | Taille | Dépend de |
|---|---|---|---|---|---|
| B-010 | ✅ `naflow web <url>` / `naflow new --web <url>` : génère la coque d'un site et construit l'APK — [#19](https://github.com/Quentindurant/Naflow/pull/19) | « Une commande » | APK produit depuis une URL en une commande | S | B-004 |
| B-011 | Lecture du `manifest.json` / favicon / `apple-touch-icon` + génération des icônes Android (adaptatives) et iOS — **découpé** : B-011a ✅ ([#20](https://github.com/Quentindurant/Naflow/pull/20)) ; B-011b ✅ ([#40](https://github.com/Quentindurant/Naflow/pull/40)) `naflow web` prend le nom, l'icône et la couleur dans le manifeste du site (par `curl`, fixtures en test) ; B-011c ✅ ([#41](https://github.com/Quentindurant/Naflow/pull/41)) icône adaptative Android (avant-plan « maskable » + fond) ; B-011d icônes iOS (catalogue `AppIcon`, avec `naflow build ios`) | Zéro configuration | Icônes générées depuis un site de test (fixture locale) | M | B-010 |
| B-012 | ✅ ([#42](https://github.com/Quentindurant/Naflow/pull/42)) Projet de référence `examples/next-nest` (Next.js + NestJS minimal) | Base de test de la RFC 0003 | Le projet build en CI (Node) | M | — |
| B-014b | Suite de l'action — **découpé** : B-014b1 ✅ ([#46](https://github.com/Quentindurant/Naflow/pull/46)) `naflow init <url>` (coque web dans `mobile/` + workflow à la racine, rapport Next.js) ; B-014b2 `npx naflow init` (paquet npm qui télécharge la CLI) ; B-014b3 APK et AAB attachés à la release GitHub sur tag ; version épinglée dans le workflow généré dès la première release | « push → APK » pour les projets web | Un dépôt de test obtient son APK en Release | M | B-014, B-012 |
| B-015 | ✅ ([#49](https://github.com/Quentindurant/Naflow/pull/49)) Paquet npm `@naflow/bridge` (types + repli sans effet dans le navigateur) | Réutiliser le code TS existant | Publié en local (pack), testé dans `examples/next-nest` | M | B-004 |
| B-016b | ✅ ([#24](https://github.com/Quentindurant/Naflow/pull/24)) Mesures de la couche TypeScript : temps d'un tap (JS → cellule → nœud), démarrage du bundle, mémoire, taille d'APK ; comparaison avec le même écran en Rust (`performance.md`) | « Toute affirmation de performance a une mesure » | Bench reproductible publié | S | B-016 |
| B-100 | — **découpé** : B-100a ✅ ([#25](https://github.com/Quentindurant/Naflow/pull/25)) `device`, `application`, `permissions.status` ; B-100b ✅ ([#27](https://github.com/Quentindurant/Naflow/pull/27)) `permissions.request` (promesse) ; suite : chaque nouveau module (B-073) exposé aussi en TypeScript — Modules natifs depuis TypeScript : `import { haptics, device } from "@naflow/ui"` (pont vers `naflow-modules`), types complets | Le TypeScript doit tout faire | Tests headless avec le téléphone simulé | M | B-016 |
| B-101 | `naflow init` dans un projet Next.js existant : app native à côté du web, ce qui ne passe pas signalé — **découpé** : B-101a ✅ ([#81](https://github.com/Quentindurant/Naflow/pull/81)) `naflow analyser --natif` : ce qu'il faut réécrire, fichier par fichier, pour porter les routes embarquées (balises HTML, hooks React, `next/*` sans équivalent, CSS, `async`), avec le remplacement ; B-101b ✅ ([#82](https://github.com/Quentindurant/Naflow/pull/82)) `naflow init --natif` : app TypeScript native dans `mobile/`, un écran-ébauche par route embarquée (même chemin), réécritures en commentaire, layout avec liens, workflow ; **B-101c** premières conversions automatiques simples (balises de texte, `useState` → `signal`) | Passage Next.js → mobile | Rapport correct sur `examples/next-nest` | M | B-016, B-012 ; débloqué par B-076b (RFC 0006 R2) |
| B-017 | Coque WKWebView iOS | Parité iOS (RFC 0002 P1) | Compile pour iOS ; non testé sans Mac (dit clairement) | M | B-004 |

## 🧱 Moteur natif

| ID | Élément | Pourquoi | Terminé quand | Taille | Dépend de |
|---|---|---|---|---|---|
| B-020 | Peinture incrémentale / pas de repeinture si rien n'a changé dans la zone | Frame à vide à 0,48 ms pour 5 000 nœuds | Bench : frame après signal −50 % sur la démo 5 000 nœuds | M | B-003 |
| B-021 | Multi-touch (plusieurs pointeurs) + geste pinch | Gestes modernes | Tests headless à deux doigts | M | — |
| B-022 | ~~Navigation~~ → remplacé par B-076 | Toute app réelle en a besoin | API `stack_navigator` + tests | L | B-005 |
| B-023 | Dégradés linéaires et radiaux (nouvelle primitive du shader) | Design moderne | Capture + test pixel | S | — |
| B-024 | Icônes et images vectorielles SVG (`resvg` → atlas) | Icônes nettes à toutes les densités | Widget `svg()` + capture | M | — |
| B-025 | Images : JPEG/WebP, chargement asynchrone, atlas dédié, plus de limite à 1024 px | Apps réelles | Tests de chargement ; mémoire mesurée | M | B-027 |
| B-026 | Saisie : sélection, copier-coller, types de clavier (numérique, e-mail), mot de passe | Formulaires | Tests headless | L | — |
| B-027 | Tâches asynchrones intégrées à la boucle d'événements (`resource()`, `spawn`) + `fetch` | Données réseau | Test avec serveur local | M | — |
| B-028 | ~~Stockage clé-valeur~~ → remplacé par B-074 | Préférences, cache | Test ; Android/iOS : chemin documenté | S | — |
| B-029 | Thème sombre (suivi du système) et thème réactif | Attendu par les utilisateurs | Captures clair/sombre | S | — |
| B-030 | Accessibilité via AccessKit (rôles, libellés, actions) | Obligatoire pour 1.0 | Arbre AccessKit testé en headless | L | — |
| B-031 | Taille de police système (Dynamic Type / échelle Android) | Accessibilité | Test avec facteur simulé | S | — |
| B-032 | ~~Haptique~~ → remplacé par B-073 | Ressenti natif | API + compile sur les deux | S | — |
| B-033 | Composition IME (pré-édition) pour les langues asiatiques | Marchés asiatiques | Test avec événements `Ime::Preedit` simulés | M | — |

## 🛠️ Outillage, qualité, traçabilité

| ID | Élément | Pourquoi | Terminé quand | Taille | Dépend de |
|---|---|---|---|---|---|
| B-048 | Monter `oxc` (naflow-next) au-delà de 0.158 quand le MSRV passera à Rust 1.98 : retirer l'`ignore` de `.github/dependabot.yml` (les crates `oxc_*` sont groupées) | oxc 0.163 exige Rust 1.98 ; Dependabot ouvrait une PR rouge par crate (PR #64, #66–#68, fermées) | MSRV relevé (décision du propriétaire ou ADR), oxc à jour, CI verte | S | MSRV |
| B-043 | Production d'AAB (Google Play) | Publication Play | AAB construit en CI | M | — |
| B-044 | Tests unitaires de `naflow-core` (layout, mesure du texte, hit-test, édition) | Aujourd'hui surtout des tests de bout en bout | Couverture des modules principaux | M | — |
| B-045 | Tests de propriétés (proptest) sur l'édition de texte UTF-8 et le diff de `for_each` | Robustesse | Tests verts | S | — |
| B-046 | Documentation Rust (`cargo doc`) sans avertissement, exemples dans la doc | Adoption | `cargo doc` en CI | S | — |

## 🔐 Sécurité (voir [SECURITY.md](../../SECURITY.md))

| ID | Élément | Pourquoi | Terminé quand | Taille | Dépend de |
|---|---|---|---|---|---|
| B-060 | Suivre `ttf-parser` (non maintenu, RUSTSEC-2026-0192, via cosmic-text) : mettre à jour dès qu'un remplaçant existe, retirer l'exception de `deny.toml` | Pas de dépendance abandonnée | Exception retirée, `cargo deny check` vert | S | — |
| B-061 | Fuzzing (`cargo-fuzz`) de `WebShell::decide` et de l'édition de texte UTF-8, job CI court (60 s) | Trouver les cas limites avant un attaquant | Cibles de fuzz + job CI | M | — |
| B-062 | `cargo clippy` avec lints de robustesse (`unwrap_used` hors tests, `indexing_slicing` dans les parseurs) | Pas de panique sur une entrée externe | Job CI vert | S | B-001 |
| B-063 | Configuration réseau Android sûre par défaut : `usesCleartextTraffic=false` ✅ (B-070) ; reste `network_security_config` (épinglage de certificats optionnel) et `allowBackup` réglable | Sécurité par défaut des apps produites | Manifeste vérifié dans un test | S | B-070 |
| B-064 | Pont web ↔ natif sécurisé (`window.naflow`) : origine vérifiée par `WebShell`, méthodes en liste blanche, messages JSON validés, taille bornée — **découpé** : B-064a ✅ ([#47](https://github.com/Quentindurant/Naflow/pull/47)) protocole (`naflow-web-bridge`) ; B-064b ✅ ([#48](https://github.com/Quentindurant/Naflow/pull/48)) transport Android (port `postWebMessage` réservé à l'origine, script injecté, essai sur émulateur) ; B-064c ✅ ([#53](https://github.com/Quentindurant/Naflow/pull/53)) liste blanche dans `naflow.toml` ; B-064d ✅ ([#71](https://github.com/Quentindurant/Naflow/pull/71)) méthodes asynchrones (`permissions.request` : réponse différée, port numéroté, focus de la fenêtre de la WebView) | Une page tierce ne doit pas piloter le téléphone | Tests du protocole en Rust | M | B-004b |
| B-064e | ✅ ([#72](https://github.com/Quentindurant/Naflow/pull/72)) `permissions.request` par le pont : refuser **tout de suite** une permission dont le module n'est pas déclaré sous `[modules]` (code stable `not_declared`, message « ajoute `camera = { raison = "…" }` sous `[modules]` »), au lieu de `"undetermined"` au bout de 10 s ; la coque connaît les modules déclarés (`naflow.toml`). Bonus : `naflow check` avertit si `web.pont` contient `permissions.request` sans aucun module à permission. Suggéré par la session parente | L'oubli de déclaration est l'erreur typique, et une attente silencieuse de 10 s est difficile à diagnostiquer | Test du pont (refus immédiat, code et message) ; test de `naflow check` ; guide et `@naflow/bridge` (code d'erreur) à jour | S | B-064d |
| B-065 | Analyse statique des workflows GitHub (`zizmor`) en CI | Garder la CI durcie dans le temps | Job CI vert | S | — |
| B-042 | Attestation de provenance des APK dans `release.yml` (`actions/attest-build-provenance`) | Traçabilité vérifiable | Attestation visible sur la release | S | — |

## 🧩 Parité Expo et au-delà ([RFC 0005](../rfc/0005-parite-expo-et-au-dela.md))

| ID | Élément | Pourquoi | Terminé quand | Taille | Dépend de |
|---|---|---|---|---|---|
| B-071b | CLI, suite : `naflow doctor --corriger` installe aussi le SDK, le NDK et la plateforme (cmdline-tools vérifiés par SHA-256) ; `naflow remove <module>` ; AAB | « Une commande pour tout », moins de 10 minutes de l'installation au téléphone | Tests sur machine simulée ; job CI sur machine vierge | M | B-071 |
| B-074 | `storage` (clé-valeur, remplace B-028) et `secure_store` (Android Keystore / iOS Keychain) | Préférences et secrets | Tests simulés ; chiffrement matériel documenté | M | B-072 |
| B-075 | `file_system` (dossiers app/cache/documents, lecture/écriture, téléchargement) | Fichiers de l'app | Tests sur le backend bureau | S | B-072 |
| B-076 | `naflow-router` : pile, onglets, modales, transitions, retour, liens profonds typés (remplace B-022) — **conçu** dans la [RFC 0006](../rfc/0006-routeur-ecrans-navigation.md), **découpé** : B-076a1 ✅ ([#77](https://github.com/Quentindurant/Naflow/pull/77)) crate `naflow-router` : motifs et priorités de Next.js, pile d'écrans masqués, `navigate`/`replace`/`back`/`reset`, `pathname`/`depth`, retour Android (un écran masqué ne le reçoit jamais), `not-found` ; B-076a2 ✅ ([#78](https://github.com/Quentindurant/Naflow/pull/78)) layouts imbriqués persistants (à paramètres : propres à leurs valeurs), démo à deux écrans, capture `5-detail.png` ; correctif : zone défilante masquée qui perdait sa position ; B-076b1 ✅ ([#79](https://github.com/Quentindurant/Naflow/pull/79)) `<Router>` de `@naflow/ui`, `Link`, `useRouter`, `useParams`, `pathname`, pont Rust sans appel imbriqué ; B-076b2 ✅ ([#80](https://github.com/Quentindurant/Naflow/pull/80)) routes lues dans `app/**` (`page`, `layout`, `not-found`), alias `next/link` et `next/navigation`, deuxième écran dans `examples/typescript` ; B-076c transitions animées en Rust (bench) ; B-076d onglets et modales ; B-076e liens profonds (`[liens]`) | Toute vraie app a plusieurs écrans ; débloque B-101 | Tests headless de navigation ; démo | L | B-005 |
| B-077 | `status_bar`, `splash_screen`, `screen_orientation`, `system_ui` | Finition native | API + compile Android/iOS | M | B-072 |
| B-078 | Notifications locales (planifiées, actions) | Rappels, alarmes | Tests simulés ; compile | M | B-072 |
| B-079 | `location` (position, suivi, permission) | Apps de livraison, cartes | Tests simulés ; compile | M | B-072 |
| B-080 | Capteurs : accéléromètre, gyroscope, magnétomètre, baromètre, podomètre | Jeux, santé | Tests simulés ; compile | M | B-072 |
| B-081 | `camera` + `image_picker` + `media_library` | Photos, scan | Compile ; verification.md | L | B-072 |
| B-082 | `audio` et `video` (lecture, enregistrement audio) | Médias | Compile ; verification.md | L | B-072 |
| B-083 | `sqlite` (rusqlite intégré) avec migrations | Données locales structurées | Tests | S | B-075 |
| B-084 | `auth_session` (OAuth 2 + PKCE, navigateur système) et `web_browser` (Custom Tabs / SFSafariViewController) | Connexion Google, GitHub… | Tests du flux PKCE ; compile | M | B-073 |
| B-085 | `local_authentication` (empreinte, Face ID) | Sécuriser l'accès | Compile ; verification.md | M | B-072 |
| B-086 | Notifications push (FCM / APNs) de bout en bout | Engagement | Démo avec serveur de test | L | B-078 |
| B-087 | Mises à jour OTA signées (Ed25519) des bundles TypeScript/ressources, canaux, retour arrière | Comme EAS Update, sans service payant | Tests : bundle signé accepté, altéré refusé | L | B-016 |
| B-088 | `naflow submit android\|ios` (API Google Play, App Store Connect) | Publication en une commande | Testé sur une piste interne | L | B-071, B-043 |
| B-089 | Naflow Go : app de développement + `naflow dev` (QR code, rechargement à chaud TypeScript) | Boucle de dev d'Expo Go | Démo de rechargement | L | B-016, B-071 |
| B-090 | Inspecteur : arbre de widgets, superposition FPS, journaux de l'appareil dans le terminal | Déboguer vite | Démo + tests | M | B-071 |
| B-091 | Polices personnalisées et pipeline de ressources (déclarées dans `naflow.toml`) | Identité visuelle | Capture avec police custom | M | B-070 |
| B-092 | `sharing`, `contacts`, `calendar`, `network` (état de connexion), `battery`, `localization` | Compléter le SDK | API + tests simulés | M | B-072 |
| B-098 | Permissions Android à l'exécution — **découpé** : B-098a ✅ ([#58](https://github.com/Quentindurant/Naflow/pull/58)) état (`checkSelfPermission`, explication après refus, règles par version d'Android, essai sur émulateur) ; **B-098b** la demande — B-098b1 ✅ ([#59](https://github.com/Quentindurant/Naflow/pull/59)) retour sur le thread de l'interface (`naflow_core::ui`, ADR 0014) ; B-098b2 ✅ ([#60](https://github.com/Quentindurant/Naflow/pull/60)) la demande (`requestPermissions`, fin vue au focus de la fenêtre, ADR 0015 : le `Fragment` est écarté) ; B-098d ✅ ([#61](https://github.com/Quentindurant/Naflow/pull/61)) (signalé par la session parente) : sur un téléphone lent, la fenêtre du système peut prendre le focus après le délai de 3 s, et la première demande rendrait alors `DeniedForever` à tort. Correctifs : suivre la demande même si le focus se perd après le délai ; sur délai, ne rendre `DeniedForever` que si la permission a déjà été demandée (B-098c), sinon relire l'état sans conclure ; extraire la machine à états du suivi pour la tester sans téléphone (focus perdu après 3 s) ; B-098e ✅ ([#74](https://github.com/Quentindurant/Naflow/pull/74)) (signalé par la session parente) : fenêtre fermée sans choix (retour, toucher à côté) — Android ne la compte pas comme un refus, mais l'état relu est « non accordée, sans explication », classé `DeniedForever` et repère posé à tort. Un premier vrai refus laisse toujours une explication attendue : après une fenêtre vue, « sans explication » sans refus connu = fenêtre fermée → `Undetermined`, repère non posé ; `DeniedForever` seulement si déjà refusée. Vérifier d'abord sur l'émulateur (demande puis `KEYCODE_BACK`, relever l'explication, seconde demande : la fenêtre revient-elle ?) ; cas ajouté à `refus_garde_d_une_session_a_l_autre` ; B-098c ✅ ([#73](https://github.com/Quentindurant/Naflow/pull/73)) trace des demandes faites (préférences), pour que `status` dise `DeniedForever` d'une session à l'autre — ancienne note : `NativeActivity` ne reçoit pas `onRequestPermissionsResult`, et cargo-apk 0.10 ne déclare qu'une activité. Piste : un `Fragment` Java sans interface ajouté à l'activité, dont `onRequestPermissionsResult` reçoit la réponse (rien à changer au manifeste), **ADR** ; trace des demandes faites pour reconnaître « refusée définitivement » ; puis `request_permission` du backend et B-064d | Caméra, position, notifications en dépendent | Demande testée sur émulateur ; verification.md | M | B-072, B-004b (même mécanisme Java/dex) |
| B-099 | `device` complet : modèle exact sur iPhone (`sysctl hw.machine`), taille d'écran, mémoire, année ; `application` : version Android lue par JNI (`PackageManager`) plutôt qu'à la compilation | Parité `expo-device` / `expo-application` | Compile ; code `unsafe` isolé et commenté | S | B-072 |

## 🌍 N'importe quel langage ([RFC 0004](../rfc/0004-couche-typescript-multi-langage.md), [RFC 0005](../rfc/0005-parite-expo-et-au-dela.md))

| ID | Élément | Pourquoi | Terminé quand | Taille | Dépend de |
|---|---|---|---|---|---|
| B-095 | `naflow-ffi` : ABI C stable (signaux, widgets, modules) + **ADR** UniFFI vs ABI écrite à la main ; liaisons Kotlin, Swift, Python générées | « Peu importe le langage » | Compteur fonctionnel dans les 3 langages (bureau) | L | B-072 |
| B-096 | Liaisons C#, Go, Dart (générateurs UniFFI tiers ou en-tête C) | Toucher plus de développeurs | Compteur dans chaque langage | M | B-095 |
| B-097 | Guides « Naflow en X » (Rust, TypeScript, Kotlin, Swift, Python) avec le même exemple | Adoption | Guides publiés | M | B-095 |

## 📚 Documentation et adoption

| ID | Élément | Pourquoi | Terminé quand | Taille | Dépend de |
|---|---|---|---|---|---|
| B-050 | Site de documentation (mdBook) publié sur GitHub Pages | Vitrine du projet | Site en ligne | S | — |
| B-051 | Galerie d'exemples : widgets, chat, e-commerce, réglages | Montrer ce qu'on peut faire | 3 exemples avec captures et tests | M | — |
| B-052 | Version anglaise de la documentation principale | Portée internationale | README + guides en anglais | M | — |

## ✅ Terminé

| ID | Élément | PR |
|---|---|---|
| B-070 | `naflow.toml` : crate `naflow-config` (lecture, validation, erreurs en français, métadonnées cargo-apk, Info.plist), `examples/demo/naflow.toml` | [#6](https://github.com/Quentindurant/Naflow/pull/6) |
| B-072 | Socle `naflow-modules` : trait `Backend`, backends Android (propriétés système), iOS (Foundation), bureau et simulé ; permissions typées ; modules `device` et `application` ; `naflow::modules` | [#7](https://github.com/Quentindurant/Naflow/pull/7) |
| B-071 | CLI `naflow` : `new`, `doctor` (`--corriger`), `check`, `sync`, `build android`, `run android` ; architectures Android dans `naflow.toml` ; CI : projet neuf → tests → APK | [#8](https://github.com/Quentindurant/Naflow/pull/8) |
| B-071a | `naflow add <module> [--raison]` : module activé dans `naflow.toml` (commentaires gardés, résultat revalidé), permissions Android mises à jour | [#11](https://github.com/Quentindurant/Naflow/pull/11) |
| B-001 | `cargo fmt --check` et `cargo clippy -D warnings` dans la CI (job « Qualité »), `rustfmt.toml`, code reformaté, 3 remarques clippy corrigées | [#9](https://github.com/Quentindurant/Naflow/pull/9) |
| B-014 | Action GitHub Naflow (`action.yml`) : APK signé à chaque push dans le dépôt de l'app ; `naflow new` génère le workflow ; la CI de Naflow l'utilise (`uses: ./`) | [#10](https://github.com/Quentindurant/Naflow/pull/10) |
| B-002 | Commit git et date du build gravés dans l'app par `naflow build` (journaux au démarrage, `application::info()`) ; builds reproductibles avec `SOURCE_DATE_EPOCH` | [#12](https://github.com/Quentindurant/Naflow/pull/12) |
| B-016 | Apps en TypeScript/JSX rendues en natif : `naflow-js` (QuickJS, cellules, aucun `unsafe`), `@naflow/ui` (signaux, composants, JSX, types), structure imposée façon Next.js (`app/page.tsx`, `app/layout.tsx`), `naflow new --typescript`, `naflow dev`, build Android (bindgen + NDK), ADR 0012 | [#22](https://github.com/Quentindurant/Naflow/pull/22) |
| B-040 | `cargo-deny` en CI (failles, licences, sources) + durcissement CI/release, `SECURITY.md` | [#4](https://github.com/Quentindurant/Naflow/pull/4) |
| B-041 | Dependabot (Cargo + GitHub Actions) | [#4](https://github.com/Quentindurant/Naflow/pull/4) |
| B-004a | Coque web, étape 1 : crate `naflow-web` (configuration `WebShell`, politique de navigation testée) | [#3](https://github.com/Quentindurant/Naflow/pull/3) |
| B-004b | WebView Android plein écran (crate `naflow-web-android`, ADR 0011), liens externes par Intent, exemple `examples/web-shell` | [#13](https://github.com/Quentindurant/Naflow/pull/13) |
| B-004d | APK de `examples/web-shell` construit en CI, publié en artefact, dex vérifié (`scripts/verifier-apk-coque-web.sh`) | [#14](https://github.com/Quentindurant/Naflow/pull/14) |
| B-004c | WebView dans sa propre fenêtre (correctif : la fenêtre de la NativeActivity appartient au code natif), bouton retour (historique puis fermeture), pause/reprise/destruction, entrées natives rendues au système | [#15](https://github.com/Quentindurant/Naflow/pull/15) |
| B-004e | Coque lancée en CI sur un émulateur Android 14 (AOSP, KVM, outils du SDK) : démarrage, page affichée, pas de plantage, bouton retour | [#16](https://github.com/Quentindurant/Naflow/pull/16) |
| B-004g | Essai sur émulateur complet : site de test du projet (plus d'`example.com`), lien du périmètre, retour dans l'historique, lien hors périmètre, arrière-plan et reprise dans le même processus ; correctifs : relance dans le même processus, instance revenue au premier plan | [#17](https://github.com/Quentindurant/Naflow/pull/17) |
| B-004f | Écran de lancement aux couleurs de l'app (`[ecran_de_lancement] fond`) : fenêtre et WebView peintes avant le premier rendu ; vérifié à l'écran sur émulateur | [#18](https://github.com/Quentindurant/Naflow/pull/18) |
| B-010 | `naflow web <url>` : projet « coque web » (nom tiré de l'adresse) puis APK, en une commande ; `naflow new --web <url>` ; vérifié en CI (APK + dex) | [#19](https://github.com/Quentindurant/Naflow/pull/19) |
| B-064c | `[web] pont` dans `naflow.toml` : méthodes du pont choisies (validées : inconnue, doublon, vibration sans module), `pont = []` coupe le pont (pas de script) ; `set_bridge_methods` dans la coque, projets générés et exemples ; listes de `naflow-config` et du pont vérifiées identiques | [#53](https://github.com/Quentindurant/Naflow/pull/53) |
| B-066 | Analyse d'un dépôt non fiable bornée : racine (monorepo, sinon projet) canonicalisée, liens symboliques sortants et imports hors racine non lus (route connectée par prudence), recherche du monorepo arrêtée au dépôt git, dossiers de routes en lien non parcourus, tailles plafonnées (2 Mio, 256 Kio) ; signalé par la session parente | [#52](https://github.com/Quentindurant/Naflow/pull/52) |
| B-047 | Les `build.rs` de `naflow-web-android` et `naflow-android` échouent quand `javac` ou `d8` échouent (avant : dex vide en silence) ; logique commune dans `build/dex.rs`, testée avec une source Java valide et une invalide | [#54](https://github.com/Quentindurant/Naflow/pull/54) |
| B-013b2 | `naflow analyser` suit les alias de `tsconfig.json`/`jsconfig.json` (`paths`, `baseUrl`, `extends`, JSONC), les paquets du monorepo (`workspaces`, `exports`/`source`/`main`) et les réexportations ; chemins hors projet en `../` | [#51](https://github.com/Quentindurant/Naflow/pull/51) |
| B-013b1 | `naflow analyser` lit le Pages Router : `getServerSideProps`, `getInitialProps` (page ou `_app`), `revalidate` de `getStaticProps`, `pages/api` ; `app/` et `pages/` ensemble ; règles comparées à `next build` 16.5 (la route dynamique sans données est pré-rendue) | [#50](https://github.com/Quentindurant/Naflow/pull/50) |
| B-015 | `@naflow/bridge` : JavaScript ESM et types `.d.ts` (sans build), mêmes noms que `@naflow/ui`, `isNaflow()` (repère « Naflow » du user-agent ajouté par la coque) et `ready()`, replis dans le navigateur, rien au chargement (rendu serveur) ; testé dans Node avec le vrai script du pont ; utilisé par `examples/next-nest` (copie empaquetée, `install-links`) | [#49](https://github.com/Quentindurant/Naflow/pull/49) |
| B-064b | Pont `window.naflow` sur Android : port de messages réservé à l'origine de la page (pas d'`addJavascriptInterface`), script injecté après chaque page du périmètre, message jugé en Rust avec l'URL affichée ; essai sur émulateur (appareil lu, vibration, refus de la liste blanche, page 2) | [#48](https://github.com/Quentindurant/Naflow/pull/48) |
| B-064a | Pont `window.naflow`, protocole : crate `naflow-web-bridge` (origine dans le périmètre, 16 Kio, forme stricte, liste blanche par défaut sans lecture de données) ; table JSON commune `naflow_modules::json`, reprise par `naflow-js` | [#47](https://github.com/Quentindurant/Naflow/pull/47) |
| B-014b1 | `naflow init <url>` dans un dépôt web existant : coque web dans `mobile/` (site lu), workflow `naflow-android.yml` à la racine (`project: mobile`, jamais écrasé), app Next.js trouvée (racine ou espaces de travail npm) et rapport de l'analyseur ; essayé de bout en bout sur une copie de `examples/next-nest` | [#46](https://github.com/Quentindurant/Naflow/pull/46) |
| B-013a | Analyseur Next.js, App Router : crate `naflow-next` (parseur `oxc`, ADR 0013), commande `naflow analyser` ; verdict et raisons (fichier, ligne) par route, layouts et imports locaux suivis ; verdicts de `examples/next-nest` retrouvés | [#45](https://github.com/Quentindurant/Naflow/pull/45) |
| B-012 | Projet de référence `examples/next-nest` : Next.js 16 + NestJS 12 en workspaces npm, une route par cas de la RFC 0003, tests du verdict de `next build` et de l'API (HTTP, CORS), job CI dédié, Dependabot npm | [#42](https://github.com/Quentindurant/Naflow/pull/42) |
| B-011c | Icône adaptative Android : `app.icone_adaptative` + `app.fond_icone`, avant-plan placé avec un retrait de 11,8 %, icône « maskable » du site prise par `naflow web` ; APK vérifié par `aapt` | [#41](https://github.com/Quentindurant/Naflow/pull/41) |
| B-011a | Icône de l'app Android depuis `app.icone` (PNG vérifié sans dépendance, dossier de densité selon la taille, `@mipmap/ic_launcher`) ; vérifiée dans l'APK en CI | [#20](https://github.com/Quentindurant/Naflow/pull/20) |
| B-005 | Bouton retour Android dans le noyau : `on_back` (pile liée aux portées réactives), `Event::Back`, saisie fermée d'abord, fermeture par défaut ; démo : retour à l'accueil ; vérifié sur émulateur | [#21](https://github.com/Quentindurant/Naflow/pull/21) |
| B-016b | Mesures de la couche TypeScript : bench `naflow-js` (même écran en JS et en Rust : démarrage, tap), vrai bundle de l'exemple, tailles d'APK ; `docs/performance.md` | [#24](https://github.com/Quentindurant/Naflow/pull/24) |
| B-100a | Modules natifs depuis TypeScript : `device.info()`, `application.info()`, `permissions.status()` typés dans `@naflow/ui`, pont `__naflow.native` vers `naflow-modules`, testés avec le téléphone simulé (protocole et TSX compilé) | [#25](https://github.com/Quentindurant/Naflow/pull/25) |
| B-006a | Zone sûre : `safe_area(vue)`, signal `insets()`, `App/Headless::set_safe_area` ; Android via le rectangle de contenu de la fenêtre (vérifié sur émulateur) ; démo | [#26](https://github.com/Quentindurant/Naflow/pull/26) |
| B-100b | `permissions.request` depuis TypeScript (promesse, pont `nativeAsync`) ; correctif : les promesses (`await`) n'avançaient pas, tâches QuickJS maintenant exécutées | [#27](https://github.com/Quentindurant/Naflow/pull/27) |
| B-013c3 | `naflow analyser --embarquee <route>` (répétable) : échec si une route attendue embarquée est connectée, route API ou absente, avec la raison, après le rapport ; entrée `next-embarquees` de l'action ; essai en CI (succès et échec). Termine B-013 (analyseur Next.js : a, b1–b3, c1–c3) | [#75](https://github.com/Quentindurant/Naflow/pull/75) |
