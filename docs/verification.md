# Matrice de vérification

Ce document dit **exactement** ce qui a été vérifié, et comment. Il est mis à jour à chaque
version.

Légende : ✅ vérifié · 🟡 compile seulement · ⏳ non testé · ❌ absent

## v0.1.0 (2026-12-08)

### Plateformes

| Plateforme | Compilation | Exécution | Comment |
|---|---|---|---|
| Linux x86_64 | ✅ | ✅ (headless, GPU logiciel) | 14 tests automatiques, captures d'écran |
| Android ARM64 (`aarch64-linux-android`) | ✅ | ⏳ | APK construit et signé ; manifeste, `versionCode`, symboles `android_main` et `ANativeActivity_onCreate` vérifiés |
| Android ARMv7 / x86_64 | 🟡 | ⏳ | `cargo check` |
| iOS appareil (`aarch64-apple-ios`) | 🟡 | ⏳ | `cargo check` (l'édition de liens demande un Mac) |
| iOS simulateur (`aarch64-apple-ios-sim`) | 🟡 | ⏳ | `cargo check` |
| macOS Apple Silicon | 🟡 | ⏳ | `cargo check` |
| Windows x86_64 | 🟡 | ⏳ | `cargo check` |

### Intégration continue (GitHub Actions)

Chaque push sur `main` relance automatiquement ces vérifications ([ci.yml](../.github/workflows/ci.yml)) :

| Job | Runner | Résultat au 2026-12-08 |
|---|---|---|
| 14 tests (rendu GPU logiciel lavapipe) + captures | ubuntu-24.04 | ✅ |
| `cargo check` Android ARM64, ARMv7, x86_64 | ubuntu-24.04 | ✅ |
| `cargo check` iOS appareil et simulateur | ubuntu-24.04 | voir la dernière exécution |
| `cargo check` Windows | windows-latest | ✅ |
| MSRV Rust 1.97 | ubuntu-24.04 | ✅ |
| APK ARM64 signé (artefact téléchargeable) | ubuntu-24.04 | ✅ |

### Fonctionnalités

| Fonctionnalité | État | Preuve |
|---|---|---|
| Signaux, effets, memo, batch, scopes | ✅ | 6 tests unitaires `naflow-reactive` |
| Mise à jour ciblée (pas de re-rendu global) | ✅ | `compteur_reagit_aux_taps`, bench |
| Pas de fuite à la navigation | ✅ | `navigation_entre_onglets_sans_fuite` |
| Listes à clés | ✅ | `ajout_cochage_suppression_de_taches` |
| Liste virtualisée de 100 000 éléments | ✅ | `liste_virtualisee_et_inertie`, bench |
| Saisie de texte UTF-8 (curseur, effacement) | ✅ | `edition_de_texte_utf8` |
| Défilement inertiel et rebond | ✅ | `liste_virtualisee_et_inertie`, `rebond_en_haut_de_liste` |
| Animations à ressort, 0 frame au repos | ✅ | `animations_a_ressort_convergent` |
| Rendu GPU déterministe, 1 draw call | ✅ | `rendu_gpu_pixel_identique`, bench |
| Emoji couleur, accents, retour à la ligne | ✅ | Captures d'écran (contrôle visuel) |
| Clavier virtuel Android / iOS | ⏳ | Code présent, non testé sur appareil |
| Cycle de vie (arrière-plan / retour) | ⏳ | Code présent, non testé sur appareil |
| Zone sûre (`safe_area`, `insets()`, B-006a) | ✅ émulateur | 3 tests headless (contenu décalé par des marges simulées, rotation, signal suivi, conversion du rectangle de contenu d'Android) ; captures de la démo identiques au pixel près. Sur l'émulateur Android 14 de la CI, la ligne « zone sûre » dans les journaux montre les marges transmises au noyau. Non vérifié : sur un téléphone à encoche |
| Zone sûre sur iOS (B-006b) | 🟡 compile seulement | `Insets::from_frames` testée sur le PC avec des cadres d'iPhone (portrait, paysage, fenêtre décalée, valeurs aberrantes) ; `naflow-shell` et la démo compilés et passés à clippy pour `aarch64-apple-ios` et `aarch64-apple-ios-sim` (CI : jobs de compilation iOS). **Jamais lancé sur un iPhone ni un simulateur** (pas de Mac) : ni les marges réelles, ni la surface de rendu à la taille de la fenêtre entière ne sont vérifiées |
| Bouton retour Android dans une app native (`on_back`, B-005) | ✅ émulateur | 5 tests headless (ordre des gestionnaires, retrait avec l'écran, saisie fermée d'abord, fermeture par défaut, démo) ; sur l'émulateur Android 14 de la CI (`scripts/essai-emulateur-retour-natif.sh`) : la démo démarre, reste au premier plan, et la touche retour la ferme sans plantage. Non vérifié sur appareil : un retour **traité** (la démo n'affiche pas de texte lisible par uiautomator) et le geste retour d'Android 13+ (prédictif) |
| Icône de l'app Android (`app.icone`, B-011a) | ✅ build | Tests CLI (en-tête PNG, densités, refus expliqués, bout en bout) ; APK de `examples/web-shell` construit en local et en CI : `aapt dump badging` → `application-icon-640:'res/mipmap-xxxhdpi-v4/ic_launcher.png'`. L'icône affichée dans le lanceur n'est pas vérifiée à l'écran |
| `naflow web <url>` : projet « coque web » + APK en une commande (B-010) | ✅ build | Tests CLI (machine simulée) ; en local et en CI, la vraie commande crée le projet puis construit l'APK (`scripts/verifier-apk-coque-web.sh` : dex de la coque embarqué et intègre) ; `cargo test` du projet créé passé en local. L'APK ainsi produit n'est pas lancé sur émulateur (la coque elle-même l'est, ligne suivante) |
| Méthodes du pont choisies dans `naflow.toml` (B-064c) | ✅ simulé, 🟡 Android | Test de configuration : liste par défaut sans la clé, liste vide, liste choisie, alias `bridge` ; refus d'une méthode inconnue, d'une méthode asynchrone, d'un doublon, et d'une vibration sans module. Test de la coque : `bridge_for` (défaut, coupé, choix, inconnue). Test : listes de `naflow-config` et de `naflow-modules` identiques. Projets générés et exemples compilés pour Android (clippy). L'essai sur émulateur garde la liste par défaut : le pont coupé (`pont = []`) et une liste choisie n'ont pas été essayés sur appareil |
| Paquet `@naflow/bridge` (B-015) | ✅ Node, ✅ build Next.js | 3 tests Node à chaque push : rendu serveur sans fenêtre (replis, rien appelé) ; navigateur simulé (vibration, presse-papiers, `window.open`, 4 liens dangereux refusés, navigateur sans API) ; dans l'app avec le **vrai** script du pont (appels avant le branchement puis envoyés, réponses, refus `not_allowed`). Types vérifiés par `tsc` (usages normaux acceptés, erreurs refusées). Utilisé par le bouton « Ajouter » de `examples/next-nest` : `next build` passe, `/produits` reste pré-rendue. Repère du user-agent vérifié sur émulateur (« ua naflow »). Le bouton lui-même n'a pas été touché dans l'app sur émulateur |
| Compilation Java → dex des coques Android (B-047) | ✅ | 3 tests (`naflow-web-android`) : une source Java valide donne un dex, une source invalide fait échouer la compilation avec le message de `javac`, la copie de `naflow-android` est identique. En CI, le SDK et `javac` sont obligatoires pour ces tests (sinon ils échouent). `cargo check` Android des deux crates en local : dex de 9 428 et 1 612 octets. Échec de `d8` lui-même : couvert par le code (sortie d8 non nulle ou dex vide → erreur), pas reproduit par un test |
| Pont `window.naflow` sur Android (B-064b) | ✅ émulateur | 3 tests du script dans Node : appels en attente puis envoyés, réponses et refus avec `code`, port d'une autre fenêtre ignoré, nouveau port de l'app accepté, `window.naflow` non remplaçable. Tests de cohérence Java ↔ Rust (méthode native `bridge`, message du port, envoi réservé à l'origine, aucune `addJavascriptInterface`). APK de `web-shell-essai` construit en local : dex intègre de 9 268 octets, script présent. **Émulateur Android 14, à chaque push** (job « Coque web sur émulateur ») : « Pont : android, refus not_allowed » (appareil lu, vibration jouée, lecture du presse-papiers refusée), puis « Pont page 2 : android » (pont rebranché), vérifiés à l'écran. Jamais lancé sur un téléphone physique. Iframe de tiers : couvert par la conception et les tests, pas par un essai sur appareil |
| Pont `window.naflow`, protocole (B-064a) | ✅ simulé | 5 tests de `naflow-web-bridge`, avec le téléphone simulé. Ils couvrent un appel autorisé, puis 9 origines refusées sans aucun appel (autre site, schéma, port, sous-domaine, `data:`…). Ils couvrent aussi le périmètre restreint à un chemin, 15 messages mal formés ou interdits avec leur code, le message trop gros, la liste blanche configurable, et des méthodes par défaut qui ne lisent rien. Plus 1 test de la table `naflow_modules::json`. Compile pour Android et iOS. Relié à la WebView Android par B-064b |
| `naflow init <url>` dans un dépôt web existant (B-014b1) | ✅ build | 3 tests du module (Next.js à la racine, en espace de travail npm ou Yarn, absent ; motif hors dépôt ignoré ; workflow `project: mobile`, jamais écrasé) et 1 test de la commande sur une copie de `examples/next-nest` (site simulé, app synchronisée, code web intact, deuxième `init` refusé, aucune requête hors dépôt web). À la main, sur une copie de `examples/next-nest` servie par `next start` : site lu (nom, icône, icône adaptative), rapport Next.js affiché, puis `naflow -C mobile build android` → APK (`aapt` : « Boulangerie », `mipmap-anydpi-v26/ic_launcher.xml`). Le workflow généré n'a pas encore tourné dans un vrai dépôt GitHub tiers |
| Analyse d'un dépôt non fiable bornée (B-066) | ✅ | 3 tests (Linux, liens symboliques réels). Ils couvrent un alias de `tsconfig.json`, un import relatif et un lien symbolique qui sortent du dépôt : les fichiers ne sont pas lus et les routes sont connectées avec la raison « hors du projet ». Ils couvrent aussi un dossier de routes en lien, non parcouru et signalé, puis `extends` hors du dépôt et un monorepo au-dessus du dépôt git, tous deux ignorés. Enfin, une source de plus de 2 Mio et un `tsconfig.json` de plus de 256 Kio ne sont pas lus. **Contre-épreuve** : sans les vérifications, 2 de ces tests échouent. Tous les tests précédents de l'analyseur et de la CLI passent |
| `naflow analyser` : alias et paquets du monorepo (B-013b2) | ✅ | 3 tests. Le premier couvre un `tsconfig.json` qui étend un fichier de base, avec commentaires, virgules finales, `baseUrl`, alias à étoile et alias exact ; `@/` non déclaré n'est pas suivi. Le deuxième couvre un monorepo npm : paquet par `exports.source`, sous-chemin de paquet, actions serveur d'un autre paquet, réexportations, et chemin `../../packages/…` dans le rapport. Le troisième couvre la lecture du JSONC (commentaire dans une chaîne préservé). Projet de référence inchangé. Pas encore essayé sur un vrai monorepo public |
| `naflow analyser` : Pages Router (B-013b1) | ✅ | 2 tests de fixtures. Le premier couvre l'index, `404`, `getStaticProps`, l'ISR, `getStaticPaths`, une route dynamique sans données, `getServerSideProps` direct et réexporté, `getInitialProps` affecté, `pages/api` imbriqué, et l'absence de `_app` et `_document`. Le second couvre `getInitialProps` en méthode statique de `_app`. Un test mélange `app/` et `pages/`. **Comparé à `next build` 16.5** sur un projet de test de 9 routes : verdicts identiques, sauf l'ISR (pré-rendue par Next, classée connectée par choix) |
| `naflow analyser` : routes Next.js embarquées ou connectées (B-013a) | ✅ | 7 tests de `naflow-next` : le projet de référence `examples/next-nest`, dont les verdicts sont vérifiés par `next build` en CI, retrouvés route par route. Fixtures : appels dans les commentaires et les chaînes ignorés, alias `@/` et `headers` renommé, layout de groupe, composant client ignoré, `force-dynamic`, `force-static`, `revalidate`, `searchParams`, `generateStaticParams` dans un layout ou en fonction fléchée, dossiers `_privés` et `@slot`, actions serveur dans la page et importées par un composant client, route API, middleware et `pages/` signalés, fichier illisible classé connecté. 1 test de la commande. Pages Router non analysé |
| Projet de référence Next.js + NestJS (`examples/next-nest`, B-012) | ✅ CI | Job CI dédié, à chaque push : `npm ci --ignore-scripts`, `npm audit` (dépendances livrées), `next build` puis `tsc`. 7 tests Node : l'API NestJS compilée sur un vrai port (liste, produit, 404, CORS autorisé et refusé) et les routes Next.js (pré-rendues ou serveur, d'après les manifestes de `next build`, puis `next start` : route API, cookie, route dynamique, 404 de `dynamicParams`, manifeste web). En local : `naflow web` sur le site servi par `next start` lit nom, icône, icône adaptative et couleur, et l'APK x86_64 construit les porte (`aapt dump badging`). Pas encore relié à Naflow (analyseur B-013, `naflow init` B-101) |
| Icône adaptative Android (`app.icone_adaptative`, `app.fond_icone`, icône « maskable » du site, B-011c) | ✅ build | Tests de configuration (validation, fond par défaut, refus sans icône adaptative ou sous Android 8 sans icône classique), de la CLI (avant-plan par densité, XML avec retrait de 11,8 %, couleur `#AARRGGBB`, `naflow check`) et du site (maskable la plus grande, trop petite ignorée). APK construit en local avec `naflow web` sur un site de test : `aapt dump badging` → `application-icon-640:'res/mipmap-anydpi-v26/ic_launcher.xml'`, `aapt dump xmltree` → `adaptive-icon` avec fond `@color/ic_launcher_background` (`0xff1e3a5f`) et avant-plan en `inset`. L'icône affichée par le lanceur n'est pas vérifiée à l'écran |
| `naflow web` lit le site : nom, icône, couleur de lancement (B-011b) | ✅ | 6 tests du module `site` (fixtures : manifeste, icône « any » préférée à « maskable », repli sur `<title>` et `apple-touch-icon`, icône invalide ignorée, site injoignable, contenu hostile : schémas `file:`/`data:`/`javascript:` jamais demandés, nom et couleur nettoyés) et 2 tests de la commande (projet synchronisé avec l'icône, `--sans-site`, aucune requête pour une adresse refusée). Essayé à la main avec le vrai `curl` sur squoosh.app (icône 1024 px) et excalidraw.com (192 px). Windows et macOS (`curl` du système) non essayés |
| Coque web : politique de navigation (périmètre, liens externes, schémas refusés) | ✅ | 7 tests unitaires + doctest `naflow-web` |
| Coque web Android : WebView plein écran dans sa propre fenêtre, liens externes par Intent, bouton retour (historique puis fermeture), pause/reprise (`naflow-web-android`, `examples/web-shell`) | ✅ émulateur | **Lancée à chaque push sur un émulateur Android 14 x86_64** (image AOSP, job CI « Coque web sur émulateur », `scripts/essai-emulateur-coque-web.sh`) : installation, démarrage, WebView à l'écran avec le texte de la page (uiautomator), aucun plantage/ANR/erreur de la coque, bouton retour qui ferme l'app ; capture en artefact. Depuis B-004g, avec l'app d'essai et le site de test du dépôt : couleur de lancement vérifiée à l'écran (pixel d'une capture), lien du périmètre ouvert dans l'app, retour dans l'historique, lien hors périmètre non chargé dans l'app, arrière-plan puis reprise dans le même processus. Non vérifié : l'ouverture effective d'un navigateur (l'image AOSP n'en a pas forcément). **Jamais lancée sur un téléphone physique ni sur ARM64** |
| Accessibilité, multi-touch, safe area | ❌ | [roadmap.md](roadmap.md) |

## Depuis v0.1.0 (non publié)

| Fonctionnalité | État | Preuve |
|---|---|---|
| `naflow.toml` : lecture, validation, erreurs en français, métadonnées Android et `Info.plist` | ✅ | 22 tests `naflow-config` (dont la cohérence avec `examples/demo`) |
| Modules natifs : socle, backend simulé, permissions typées | ✅ | 18 tests + 6 doctests `naflow-modules`, 2 tests `naflow` |
| Modules `device` et `application` sur le bureau (Linux) | ✅ | `backend_natif_du_bureau`, `version_enregistree_a_la_compilation` |
| Modules `device` et `application` sur Android (propriétés système, nom du processus) | 🟡 | `cargo check` ARM64 et ARMv7 ; non testé sur appareil |
| Modules `device` et `application` sur iOS (Foundation) | 🟡 | `cargo check` appareil et simulateur ; non testé sur appareil |
| Demande de permissions sur Android / iOS | ❌ | B-098 (Android), avec chaque module (iOS) |
| CLI `naflow` : `new`, `doctor`, `check`, `sync`, `build android`, `run android` (logique) | ✅ | 32 tests sur machine simulée et dossiers temporaires |
| `naflow new` → `cargo test` → `naflow build android` → APK, sur une vraie machine Linux | ✅ | Fait à la main le 2026-12-09, puis à chaque CI (jobs Tests et APK) |
| `naflow run android` sur un vrai téléphone | ⏳ | Commandes `adb` testées sur machine simulée seulement |
| Action GitHub Naflow (`action.yml`) : APK de la démo, sorties `apk` et `signature` | ✅ | Job CI « APK Android » (`uses: ./`) ; étape de build simulée en local avec et sans clé (clé temporaire supprimée) |
| Action utilisée depuis un autre dépôt (`uses: Quentindurant/Naflow@main`) | ⏳ | Pas encore de dépôt d'app de test |
| Commit git et date du build gravés dans l'app (`naflow build`) | ✅ | Tests CLI et façade ; vérifié dans un vrai binaire (chaîne présente, recompilation de la seule app quand le commit change) |
| Apps TypeScript : exemple compilé (esbuild), exécuté (QuickJS) et rendu par le noyau ; compteur, saisie, `Show`, `For` | ✅ | `cargo test -p naflow-js --release --test typescript -- --ignored` (CI, job Tests) ; capture GPU `typescript.png` jointe ; 7 tests du pont (protocole) |
| Types de `@naflow/ui` et de l'exemple | ✅ | `tsc` en CI ; `<div>`, mauvais types et fautes de frappe refusés (vérifié à la main) |
| Promesses et `async`/`await` dans une app TypeScript ; `permissions.request` (B-100b) | ✅ simulé | Tests du pont : suites d'`await` au démarrage et après un tap (le test échoue sans le correctif), demande de permission avec le téléphone simulé ; test TSX compilé par esbuild (promesse tenue, puis rejetée). Non lancé sur appareil : sur Android, la demande réelle dépend du backend de `naflow-modules` |
| Module `clipboard` (Rust et TypeScript, B-073a) | ✅ simulé | 3 tests du module (téléphone simulé, bureau, plateforme sans presse-papiers), 1 test du pont et 1 test TSX compilé par esbuild. Sur le bureau, le presse-papiers est propre au programme. **iOS** : répond « pas disponible » (liaisons `unsafe` de `UIPasteboard`) |
| Lien de lancement (`linking::initial_url`, `getInitialURL`, B-073e2) | ✅ simulé, ✅ émulateur | Tests du module (simulé, bureau, plateforme sans), 1 test du pont, 1 test TSX (l'app ouvre l'écran du lien). **Émulateur Android 14, à chaque push** : l'app d'essai est lancée par une intention VIEW sur `naflow-essai://ecran/42?x=1`, résolue par le filtre généré depuis `[liens] schema`, et lit ce lien. Non vérifiés : les liens `https` (App Links, vérification du domaine) et un lien reçu quand l'app tourne déjà (`onNewIntent`) |
| Écran allumé (`keep_awake`, Rust et TypeScript, B-073f, B-073f2) | ✅ simulé, ✅ émulateur | Tests du module (simulé, bureau, plateforme sans), 1 test du pont, 1 test TSX ; aucune permission déclarée (test `naflow-config`). **Émulateur Android 14, à chaque push** : après `activate()`, la CI lit le drapeau `KEEP_SCREEN_ON` sur la fenêtre de l'app dans `dumpsys window` (classe Java en dex, thread UI). Un premier essai par `AndroidApp::set_window_flags` se bloquait (PR #35). Non mesuré : l'écran réellement allumé au-delà du délai de veille ; aucun téléphone physique. iOS : « pas disponible » |
| Ouverture de liens (`linking.open_url`, Rust et TypeScript, B-073e) | ✅ simulé, ✅ émulateur (chemin d'erreur) | Tests : schémas acceptés et refusés, téléphone simulé, plateforme sans liens ; 1 test du pont, 1 test TSX. **Émulateur Android 14, à chaque push** : `Uri.parse`, `Intent`, `startActivity` sont exercés avec un schéma qu'aucune app ne traite, et `ActivityNotFoundException` devient « aucune app » (`essai modules : liens ok`). **L'ouverture réelle d'un lien dans une autre app n'est pas vérifiée** : elle ferait passer l'app d'essai en arrière-plan. Bureau (`xdg-open`…) : non essayé |
| Retour haptique (`haptics`, Rust et TypeScript, B-073d) | ✅ simulé, ✅ émulateur | 4 tests du module (simulé, bureau, plateforme sans vibreur, motifs Android), 1 test du pont, 1 test TSX. **Émulateur Android 14, à chaque push** : l'app `examples/essai-modules` joue les 7 retours par JNI (`essai modules : haptique ok`). L'émulateur déclare un vibreur (`essai modules : vibreur présent : true`). Le chemin complet est donc exercé : service `Vibrator`, `VibrationEffect.createWaveform` (les 7 motifs acceptés par Android), puis `vibrate` avec la permission `VIBRATE` du manifeste (sans elle, `SecurityException`). Le vibreur de l'émulateur est **simulé** : la sensation réelle n'est vérifiée sur **aucun téléphone physique**. iOS : « pas disponible » |
| Presse-papiers sur Android par JNI (`naflow-android`, B-073b) | ✅ émulateur | **Émulateur Android 14 x86_64, à chaque push** (job « Coque web sur émulateur ») : l'app `examples/essai-modules` écrit puis relit un texte avec accents et émoji (`essai modules : presse-papiers ok` dans logcat). Jamais lancé sur un téléphone physique |
| Modules natifs depuis TypeScript (`device`, `application`, `permissions.status`, B-100a) | ✅ simulé | 2 tests du pont et 1 test TSX compilé par esbuild, avec le téléphone simulé (`MockBackend`) ; `tsc` sur `@naflow/ui`. Non lancé sur appareil : les valeurs réelles viennent de `naflow-modules`, déjà vérifié sur Android pour `device`/`application` |
| App TypeScript : APK Android ARM64 (QuickJS compilé avec les en-têtes du NDK) | ✅ build | `naflow build android` en local et en CI ; code JS présent dans la bibliothèque |
| App TypeScript lancée sur Android | ✅ émulateur | **Émulateur Android 14 x86_64, à chaque push** (job CI « Coque web sur émulateur ») : démarrage et premier plan, JavaScript exécuté sur l'appareil (`naflow_js::engine: [js] Accueil affiché` dans logcat, premier passage vert le 2026-12-11), aucune erreur JS, plantage ni ANR, la touche retour ferme l'app. **Jamais lancée sur un téléphone physique ni sur iOS** (iOS : bindgen a besoin du SDK d'Apple, donc d'un Mac) |
| App TypeScript sur le bureau (`naflow dev`) | 🟡 | Compile et démarre ; pas de fenêtre dans le conteneur de la CI (rendu vérifié par la capture headless) |

## Comment mettre à jour ce document

À chaque release : relancer `cargo test --workspace --release`, le bench et les
vérifications de cibles de la CI, puis reporter les résultats ici. Si tu testes sur un
vrai appareil, indique le modèle et la version de l'OS.

| Date | Appareil | OS | Version Naflow | Résultat |
|---|---|---|---|---|
| — | *(aucun pour l'instant)* | | | |
