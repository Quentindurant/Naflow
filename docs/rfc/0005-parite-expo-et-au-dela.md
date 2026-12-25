# RFC 0005 — Parité Expo et au-delà : tout ce qu'un développeur attend, dans n'importe quel langage

- **Statut** : Proposée
- **Date** : 2026-12-09
- **Version cible** : 0.2 → 0.9
- **Liée à** : [RFC 0001](0001-cli-naflow.md) (CLI), [RFC 0002](0002-site-web-vers-app.md) (site web → app),
  [RFC 0003](0003-depot-github-vers-app.md) (dépôt GitHub → app), [RFC 0004](0004-couche-typescript-multi-langage.md) (TypeScript),
  [ADR 0010](../adr/0010-noyau-rust-langages-en-couches.md) (noyau Rust)

## 1. Le problème

Le propriétaire du projet veut que Naflow devienne un framework **hyper puissant**, avec
**toutes les fonctionnalités qu'un développeur attend**, y compris celles qui ont fait le
succès d'Expo. Il doit être **puissant quel que soit le langage** et **simple à utiliser**.

Expo a gagné les développeurs React Native pour une raison : on ne touche jamais au natif.
Un seul fichier de configuration, des modules prêts à l'emploi (caméra, notifications,
stockage sécurisé…), un routeur par fichiers, une app de développement qu'on scanne avec un
QR code, des builds et des mises à jour dans le cloud.

Les limites d'Expo sont aussi connues :
- JavaScript uniquement ;
- les performances du pont et du ramasse-miettes ;
- un poids et un démarrage plus lourds ;
- des services cloud payants (EAS) dès qu'on sort du gratuit.

## 2. L'objectif

1. Offrir **l'équivalent de chaque brique d'Expo**, sans compte ni service payant
   obligatoire (tout marche en local et dans GitHub Actions).
2. Les mêmes fonctionnalités en **Rust, TypeScript, et ensuite Kotlin, Swift, Python, C#,
   Go…**, avec la même fluidité, parce que la boucle de frame reste en Rust (ADR 0010).
3. **Simple par défaut** :
   - une commande pour créer une app, une pour la lancer, une pour la publier ;
   - un seul fichier de configuration ;
   - aucun Android Studio ni Gradle à ouvrir.
4. **Sûr par défaut** :
   - permissions minimales et déclarées ;
   - secrets dans le coffre du système ;
   - mises à jour signées ;
   - navigation web filtrée (voir [SECURITY.md](../../SECURITY.md)).

## 3. Correspondance Expo → Naflow

| Expo | Naflow | Phase | Backlog |
|---|---|---|---|
| `app.json` / `app.config.js` | **`naflow.toml`** : nom, identifiant, version, icône, écran de lancement, orientation, couleurs, permissions, modules, liens profonds, URL de la coque web | P0 | B-070 |
| Expo CLI (`npx create-expo-app`, `expo start`, `expo run`) | **CLI `naflow`** : `new` (modèles), `dev`, `run android\|ios`, `build`, `doctor`, `add <module>` | P0–P1 | B-071, B-010 |
| Config plugins | **Modules déclaratifs** : chaque module déclare ses permissions et entrées de manifeste ; la CLI les fusionne dans `AndroidManifest.xml` et `Info.plist` | P0 | B-070, B-072 |
| SDK Expo (`expo-*`) | **`naflow-modules`** : une API unifiée par fonctionnalité, implémentée en Android (JNI), iOS (objc2), bureau, et en version simulée pour les tests | P0 → P3 | B-072 → B-092 |
| Expo Router (routes par fichiers) | **`naflow-router`** : pile, onglets, modales, liens profonds typés ; en TypeScript, routes par fichiers ; conçu dans la [RFC 0006](0006-routeur-ecrans-navigation.md), qui reprend la syntaxe de Next.js (`app/produits/[id]/page.tsx`) plutôt que celle d'Expo | P1 | B-076, B-022 |
| Expo Go / dev client | **Naflow Go** : app de développement qui se connecte à `naflow dev` (QR code), rechargement à chaud du code TypeScript et des ressources | P2 | B-089 |
| Expo Dev Tools | **Inspecteur** : arbre de widgets, FPS, journaux de l'appareil dans le terminal | P2 | B-090 |
| EAS Build | **GitHub Action `naflow/build-action`** + builds locaux (`naflow build`) ; iOS sur runner macOS | P1 | B-014 |
| EAS Submit | **`naflow submit android\|ios`** (API Google Play et App Store Connect, clés en secrets GitHub) | P3 | B-088 |
| EAS Update (OTA) | **Mises à jour OTA signées** (Ed25519) du code TypeScript et des ressources, canaux, retour arrière ; hébergement statique (GitHub Releases ou autre) | P3 | B-087 |
| expo-font, expo-asset, expo-image | **Pipeline de ressources** : polices et images déclarées, optimisées au build, chargement asynchrone | P1 | B-091, B-025 |
| expo-notifications | Notifications **locales** (P1) puis **push** FCM/APNs (P3) | P1/P3 | B-078, B-086 |
| Snack (bac à sable web) | Bac à sable web (wasm) — plus tard | P4 | — |

### Les modules (équivalents des `expo-*`)

| Famille | Modules | Phase |
|---|---|---|
| Système | `device` (modèle, OS, langue), `application` (version, build), `linking` (ouvrir une URL, liens profonds), `clipboard`, `haptics`, `keep_awake`, `battery`, `network` (état de la connexion), `localization` | P0–P1 |
| Interface système | `status_bar`, `splash_screen`, `screen_orientation`, `system_ui` (couleurs des barres), `brightness` | P1 |
| Stockage | `storage` (clé-valeur), `secure_store` (Android Keystore / iOS Keychain), `file_system`, `sqlite` | P0–P2 |
| Réseau et identité | `fetch` et `websocket`, `auth_session` (OAuth 2 + PKCE via Custom Tabs / ASWebAuthenticationSession), `web_browser`, `crypto`, `local_authentication` (biométrie) | P1–P2 |
| Capteurs | `location`, `accelerometer`, `gyroscope`, `magnetometer`, `barometer`, `pedometer` | P1–P2 |
| Médias | `camera`, `image_picker`, `media_library`, `audio`, `video`, `image_manipulator` | P2 |
| Communication | `notifications`, `sharing`, `contacts`, `calendar`, `sms`, `mail_composer`, `print` | P1–P3 |
| Plus tard | `maps`, achats intégrés, `background_task`, widgets d'écran d'accueil | P4 |

**Forme commune d'un module** (Rust ; les autres langages en reçoivent une traduction
directe) :

```rust
use naflow::modules::{clipboard, haptics, secure_store};

haptics::impact(haptics::Style::Light);
clipboard::set_text("copié !");
secure_store::set("jeton", &jeton)?;          // Keystore / Keychain
let jeton = secure_store::get("jeton")?;      // Option<String>
```

- Les appels instantanés sont synchrones. Les appels longs (caméra, localisation, réseau)
  renvoient une **ressource réactive** (B-027), affichable directement dans l'interface.
- Les permissions sont demandées **au moment de l'usage**, avec un résultat typé
  (`Accordée`, `Refusée`, `RefuséeDéfinitivement`). Elles ne sont déclarées dans le
  manifeste que si le module est listé dans `naflow.toml`.
- Chaque module a une **implémentation simulée** : les tests headless restent
  déterministes et tournent sans téléphone.

## 4. Au-delà d'Expo : là où Naflow gagne

- **Performance** : rendu GPU et layout en Rust, aucun pont asynchrone sur le chemin
  d'une frame, pas de ramasse-miettes pendant une animation (mesuré : voir le bench).
- **Poids et démarrage** : un binaire natif, pas de moteur JS si l'app est écrite en
  Rust ; un moteur JS léger (QuickJS) sinon.
- **Site web → app** (RFC 0002) et **dépôt Next.js/NestJS → app** (RFC 0003), qu'Expo ne
  fait pas.
- **Pas de service payant obligatoire** : builds, soumission et mises à jour fonctionnent
  avec GitHub Actions et un hébergement statique.
- **N'importe quel langage** (section 5).

## 5. Puissant quel que soit le langage

Le noyau (layout, texte, rendu, gestes, animations, modules) est en Rust. Chaque langage
pilote **des signaux et des widgets**, jamais la frame elle-même : c'est ce qui garantit
la même fluidité partout (ADR 0010).

| Langage | Comment | Phase |
|---|---|---|
| **Rust** | API native (`naflow::prelude`) | déjà là |
| **Web** (HTML/JS existant) | Coque WebView + pont `window.naflow` vers les modules | P0–P2 (RFC 0002) |
| **TypeScript / JSX** | QuickJS embarqué, `@naflow/ui`, CLI Bun, routes par fichiers | P1–P3 (RFC 0004) |
| **Kotlin, Swift, Python** | `naflow-ffi` (ABI C stable) + liaisons générées par **UniFFI** | P3 |
| **C#, Go, Dart, Ruby, C/C++** | Mêmes liaisons : générateurs UniFFI tiers, ou en-tête C direct | P4 |

Pour un langage donné, on a les mêmes widgets, les mêmes modules, le même `naflow.toml`
et la même CLI. Un guide « Naflow en X » présente le même compteur dans chaque langage
(B-097).

## 6. Simple d'utilisation

```bash
naflow new mon-app            # choisit un modèle : Rust, TypeScript, site web, Next.js + NestJS
cd mon-app && naflow dev      # QR code → l'app s'ouvre sur le téléphone, rechargement à chaud
naflow add camera             # ajoute le module, déclare la permission
naflow build android          # APK/AAB signé ; `naflow build ios` sur Mac ou en CI
naflow submit android         # vers Google Play (clé de service en secret)
```

- `naflow doctor` vérifie et **installe** ce qui manque : SDK, NDK, cibles Rust, Java.
  Il s'appuie sur `scripts/install-deps-linux.sh`, puis sur des équivalents macOS et Windows.
- Les messages d'erreur sont en français, avec la commande qui corrige.
- Exemple de `naflow.toml` :

```toml
[app]
nom = "Mon App"
identifiant = "fr.exemple.monapp"   # package Android / bundle id iOS
version = "1.2.0"
icone = "assets/icone.png"           # déclinée en toutes les tailles
couleur = "#4F46E5"

[ecran_de_lancement]
image = "assets/logo.png"
fond = "#FFFFFF"

[modules]
camera = { raison = "Scanner les tickets de caisse" }   # texte de la demande de permission
notifications = true
secure_store = true

[liens]
schema = "monapp"                        # monapp://…
domaines = ["monapp.exemple.fr"]         # App Links / Universal Links
```

## 7. Sécurité

| Sujet | Règle |
|---|---|
| Permissions | Déclarées seulement pour les modules listés, demandées à l'usage, avec la raison affichée |
| Secrets | `secure_store` (Keystore matériel / Keychain), jamais de clé en clair dans le binaire ; la CLI refuse un `naflow.toml` qui contient un jeton |
| Mises à jour OTA | Signature Ed25519 obligatoire, vérifiée avant chargement ; refus d'un retour à une version plus ancienne (sauf retour arrière signé) |
| Liens profonds | Liste blanche dans `naflow.toml` ; App Links / Universal Links vérifiés par fichier d'association |
| Pont web ↔ natif | Origine vérifiée (périmètre de `naflow-web`), méthodes en liste blanche, messages validés (B-064) |
| OAuth | PKCE obligatoire, navigateur système (jamais de WebView pour la connexion) |

## 8. Phases

| Phase | Version | Contenu |
|---|---|---|
| **P0** | 0.2–0.3 | `naflow.toml` (lecture, validation, génération du manifeste Android) ; socle `naflow-modules` avec `device`, `application`, `clipboard`, `haptics`, `linking`, `storage`, `secure_store` ; CLI `naflow new` / `doctor` / `build android` |
| **P1** | 0.4 | Routeur (pile, onglets, modales, liens profonds) ; `status_bar`, `splash_screen`, `screen_orientation`, `network`, `file_system`, notifications locales, `location` ; pipeline de polices et d'images ; build iOS dans l'Action |
| **P2** | 0.5–0.6 | Naflow Go + rechargement à chaud (TypeScript) ; inspecteur ; caméra, galerie, audio/vidéo, SQLite, `auth_session`, biométrie, capteurs |
| **P3** | 0.7–0.8 | OTA signées ; `naflow submit` ; push FCM/APNs ; `naflow-ffi` + liaisons Kotlin, Swift et Python (UniFFI) |
| **P4** | 0.9+ | Cartes, achats intégrés, tâches de fond, widgets d'écran d'accueil, bac à sable web ; liaisons C#, Go et Dart |

Chaque module ou commande est livré avec :
- ses tests (simulés et headless) ;
- sa doc ;
- une ligne dans [verification.md](../verification.md), qui dit honnêtement « compile
  seulement » tant que ce n'est pas testé sur un appareil.

## 9. Alternatives écartées

- **Réutiliser les modules Expo** via un pont React Native : on importerait le moteur JS
  et le pont que Naflow cherche à éviter.
- **Un seul langage invité** : contraire à la demande (« peu importe le langage »).
  L'ABI C + UniFFI coûte peu une fois le noyau exposé.
- **Services cloud propriétaires** (comme EAS) : GitHub Actions et un hébergement statique
  suffisent. Un service hébergé optionnel pourra venir plus tard.

## 10. Questions ouvertes

- **UniFFI ou ABI C écrite à la main** pour `naflow-ffi`. UniFFI génère beaucoup de
  langages, mais impose ses types : à trancher par un ADR au début de P3.
- **Accès au natif depuis Rust** :
  - JNI pur ;
  - ou une petite couche Kotlin/Java compilée en dex sans Gradle, à décider avec
    l'ADR de B-004b ;
  - côté iOS, `objc2` suffit.
- **Format des bundles OTA et hébergement par défaut** (GitHub Releases ?).
- **Routes par fichiers en Rust** : macro de build qui lit `src/ecrans/` ? À prototyper
  après le routeur.
