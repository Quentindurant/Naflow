# Journal de l'agent

Une entrée par passage, **la plus récente en haut**. Format :

```
## AAAA-MM-JJ — <titre>
- Élément : B-xxx (ou priorité n° x)
- Fait : …
- Vérifié : tests, mesures, captures…
- PR : #n (fusionnée / ouverte : raison)
- Découvert : idées ajoutées au backlog (B-yyy…)
- Prochain passage : …
```

## 2027-01-02 — VoiceOver sur iOS : adaptateur posé (priorité 10, B-030c)
- Mise en route : `main` verte (5ffd1ff, 15 jobs), aucune PR ouverte, consignes inchangées.
- Fait :
  - iOS : `accesskit_winit` 0.34 (sans fonctionnalités par défaut, `rwh_06`) pose
    `accesskit_ios` sur la `UIView` de winit. La coque garde `forbid(unsafe_code)` :
    l'appel `unsafe` à `SubclassingAdapter::new` reste dans `accesskit_winit` ;
  - mêmes rappels que sur Android (activation qui demande une frame, actions par la file
    de l'ADR 0014), désormais communs aux deux plateformes ; `process_event` pour chaque
    évènement de fenêtre ;
  - l'adaptateur est posé à la création de la fenêtre (Android : une fois par app).
    `is_visible` vaut `None` sur iOS : la contrainte « avant d'être visible »
    d'`accesskit_winit` ne panique pas ;
  - CI : le simulateur doit écrire « accessibilité : adaptateur posé sur la UIView de
    winit ».
- Vérifié ici : clippy de `naflow-shell` pour le bureau, Android, iOS et le simulateur iOS
  (la coque ne tire pas `ring`) ; `cargo deny check` ; tests de l'espace de travail.
- Non vérifié : la lecture par VoiceOver (B-030c2 : `XCUITest` sur le simulateur).
- Résultat : 15 jobs verts ; sur le simulateur, l'adaptateur est posé pour les trois apps
  (démo, exemple TypeScript, essai des modules), sans panique.
- PR : [#112](https://github.com/Quentindurant/Naflow/pull/112), fusionnée (15 jobs verts).
- Prochain passage : B-030c2 (arbre lu sur le simulateur par `XCUITest`), B-030b2
  (TalkBack activé sur l'émulateur, double appui), ou B-030d (props TypeScript,
  conversion `aria-*`, priorités 10 et 11).

## 2027-01-02 — TalkBack voit l'interface sur Android (priorité 10, B-030b)
- Mise en route : `main` verte (804a45e, 15 jobs), aucune PR ouverte, consignes inchangées.
- Fait :
  - `naflow_android::install_accessibility` : vue de NativeActivity trouvée par l'API
    publique (`android.R.id.content`, premier enfant), `InjectingAdapter` avec le dex
    embarqué ;
  - `naflow-shell` pose l'adaptateur une fois, puis appelle `update_if_active` après
    chaque frame (aucun travail sans service actif) ;
  - les rappels Java ne touchent pas l'arbre : l'activation répond `None` (racine
    provisoire d'AccessKit) et demande une frame ; les actions passent par la file de
    l'ADR 0014, vers `a11y::perform`, extrait d'`App::accessibility_action` ;
  - CI : `scripts/verifier-accessibilite-emulateur.sh` lit l'écran de la démo avec
    `uiautomator dump`.
- Vérifié ici : compilation et clippy Android, `cargo deny check`, APK construit
  (4 710 763 octets, +160 Ko), tests de l'espace de travail. Pas d'émulateur ici (pas de
  KVM) : la CI est la première à lancer l'app avec l'adaptateur.
- Résultat : 15 jobs verts du premier coup. Sur l'émulateur Android 14, l'adaptateur est
  posé sur `NativeActivity$NativeContentView` ; `uiautomator dump` voit 29 nœuds de la
  démo, dont 5 boutons (« Augmenter », « Diminuer », les onglets…), l'interrupteur
  « Ressort rebondissant » et les titres de section.
- PR : [#111](https://github.com/Quentindurant/Naflow/pull/111), fusionnée (15 jobs verts).
- Découvert : B-030b2 (exploration au toucher avec NativeActivity, double appui sur
  l'émulateur, envoi seulement si l'arbre a changé).

## 2027-01-02 — Arbre d'accessibilité dans le noyau (priorité 10, B-030a)
- Mise en route : `main` verte (c02ebf1, 15 jobs), aucune PR ouverte, consignes
  inchangées, aucun commentaire du propriétaire sur la RFC 0008.
- Fait :
  - `naflow_core::a11y` : `Role` (9 rôles), `Semantics` posées sur chaque nœud ;
    `Tree::accessibility_tree()` (rôles déduits, contrôles lus d'un bloc, conteneurs
    transparents, images décoratives tues) ; `Tree::accesskit_update()` ;
  - API `accessibility_label`/`hint`/`hidden`/`toggled`, `role` ;
    `App::accessibility_action` (Click, Focus) ;
  - `Headless::accessibility_tree`, `accessibility_click` ; ADR 0020 ;
  - démo : boutons « Diminuer »/« Augmenter », interrupteur nommé, émojis tus, titres de
    section. Ces défauts se voyaient dans la lecture en headless.
- Vérifié : 5 tests d'accessibilité, plus un test de la démo ; 4 contre-épreuves (chacune
  fait échouer au moins un test) ; `rendu_gpu_pixel_identique` passe (rendu inchangé).
  Mesure : 5,2 µs par mise à jour complète de l'accueil (69 nœuds d'interface, 29
  accessibles ; moyenne de 1 000).
- Non fait : rien n'atteint encore TalkBack ni VoiceOver (B-030b, B-030c).
- PR : [#110](https://github.com/Quentindurant/Naflow/pull/110), fusionnée (15 jobs verts).
- Découvert : B-030a2 (mise à jour incrémentale, état des onglets).
- Prochain passage : B-030b (adaptateur Android, `uiautomator dump` en CI).

## 2027-01-01 — RFC 0008 : lecteurs d'écran avec AccessKit (priorité 10, B-030)
- Réparation d'abord : sur `main` (48d836f), le job « Compilation aarch64-apple-ios » a été
  annulé au bout de 15 minutes sans avoir obtenu de runner macOS (aucune étape, pas de nom
  de runner, pas de journal) ; c'est un incident de GitHub, pas du code. Le job a été
  relancé une fois.
- Élément : B-030 (taille L) ; d'après CLAUDE.md, une RFC est exigée avant le code.
- Fait : RFC 0008 (proposée). Elle couvre le problème, les objectifs, le modèle dans le
  noyau (rôles déduits, libellés fusionnés, actions par la file de l'ADR 0014), l'API Rust
  et TypeScript (noms de React Native, conversion de `aria-*`), Android, iOS, les phases A1
  à A5 (B-030a à e), les alternatives et les questions ouvertes.
- Vérifié (sources des crates téléchargées, rien n'est ajouté au dépôt) :
  - versions et licences d'`accesskit` 0.25.2, `accesskit_android` 0.10.0 (`jni` 0.22),
    `accesskit_ios` 0.3.0 et `accesskit_winit` 0.34.3 (winit 0.30) ; toutes ces licences
    sont acceptées par `deny.toml` ;
  - l'adaptateur Android d'`accesskit_winit` lit le champ `mSurfaceView` d'une
    GameActivity : inutilisable avec notre NativeActivity (ADR 0006) ;
  - `embedded-dex` charge la classe Java par `InMemoryDexClassLoader` (API 26) ;
  - les noms de rôles et d'actions cités existent dans `accesskit` 0.25 (`Heading`,
    `ScrollDown`…).
- PR : [#109](https://github.com/Quentindurant/Naflow/pull/109), fusionnée (15 jobs verts).
  La RFC reste « proposée » : le propriétaire peut la refuser ou l'amender.
- Prochain passage : B-030a (modèle dans le noyau, tests headless, ADR), si la RFC n'est
  pas refusée par le propriétaire.

## 2027-01-01 — Taille du texte du système (priorité 10, B-031)
- Élément : B-031, premier pas de la priorité 10 (accessibilité). B-030 (AccessKit, taille
  L) demandera une RFC d'abord.
- Fait :
  - noyau : `Tree::text_scale` (borné entre 0,5 et 3,5), appliqué à la taille résolue de
    chaque texte et champ ; un changement remet tous les textes en forme ;
  - `App::set_text_scale`, `Headless::set_text_scale` ;
  - Android : `getResources().getConfiguration().fontScale` par JNI (`naflow_android::font_scale`) ;
  - iOS : `UIFontMetrics.defaultMetrics` (Dynamic Type), bindings sûrs d'`objc2-ui-kit` 0.3 ;
  - lu au démarrage et à chaque `Focused(true)` ; une ligne « taille du texte du système »
    dans le journal quand il change ;
  - CI : émulateur Android réglé à 130 %, simulateur iPhone sur « très grand »
    (`essai-simulateur-ios.sh --taille-texte`), remis à la normale ensuite.
- Vérifié ici : 4 tests headless et leur contre-épreuve (les 4 échouent sans la mise à
  l'échelle) ; `cargo check`/clippy de `naflow-shell` pour Android et le simulateur iOS ;
  `cargo deny check` (nouvelle dépendance iOS) ; tests de l'espace de travail, clippy, fmt.
  Captures de la démo à 100, 130 et 200 % regardées (hors dépôt) : le texte grandit et
  passe à la ligne ; à 200 %, le sous-titre de l'en-tête déborde et le badge « 60 FPS »
  sort de l'écran (noté dans B-031b).
- Résultat : 15 jobs verts. Premier essai iOS rouge : j'attendais 124 % (table des
  tailles d'Apple, 21/17) ; `UIFontMetrics` donne en fait 118 % pour « très grand ».
  L'attendu a été corrigé avec la valeur mesurée. Sur l'émulateur Android 14 :
  « taille du texte du système : 130 % » ; sur le simulateur iPhone : « 118 % ».
- PR : [#108](https://github.com/Quentindurant/Naflow/pull/108), fusionnée (15 jobs verts).
- Découvert : B-031b (écrans revus à 200 %, facteur lisible dans un signal).
- Prochain passage : suite de la priorité 10 (RFC AccessKit pour B-030), ou B-107c si le
  job iOS reste vert.

## 2027-01-01 — Refus d'un certificat invalide, bureau et simulateur (priorité 9, B-106e3)
- Élément : B-106e3. B-107c (job iOS obligatoire) attend : ses deux échecs sur `main`
  (320ce8e, 9f39047) venaient du faux négatif `grep -q` + `pipefail`, corrigé en 2fd4adc ;
  depuis, il n'y a que trois passages verts.
- Fait :
  - test `certificat_autosigne_refuse`, avec un serveur TLS `rustls` local et un
    certificat autosigné généré par `rcgen` (dépendance de test) ;
  - sur iOS, l'app d'essai fait un `fetch` vers `https://127.0.0.1:8443/` et exige une
    erreur de certificat ;
  - `scripts/serveur-https-autosigne.sh` sert ce site dans la CI, avec un certificat
    régénéré à chaque fois et un dossier vide servi.
- Vérifié ici :
  - le test, et sa contre-épreuve : avec la vérification désactivée, il échoue ;
  - le serveur : refusé par `curl` avec vérification (code 60), servi avec `-k` ;
  - `cargo deny check` passe ; tests de l'espace de travail, clippy, fmt.
  Le code iOS n'est compilé que par la CI macOS.
- Rectificatif du passage précédent : le journal et la PR #106 disaient clippy iOS vérifié
  ici, c'est faux (voir l'entrée B-106e2) ; `CLAUDE.md` et `deploiement/ios.md` disaient
  que `cargo check` iOS marche sans Mac, ce n'est plus vrai depuis `ring` ; corrigés.
- Résultat : 15 jobs verts. Sur le simulateur, le système refuse le certificat autosigné
  (« “127.0.0.1” certificate is not trusted: -67843 », `errSecNotTrusted`), et le
  certificat valide d'example.com reste accepté.
- PR : [#107](https://github.com/Quentindurant/Naflow/pull/107), fusionnée (15 jobs verts).
- Prochain passage : B-107c si le job iOS reste vert, avec `i686-linux-android` dans
  `deny.toml`, puis la priorité 10 (accessibilité).

## 2027-01-01 — `fetch` sur iOS, vérifié sur le simulateur (priorité 9, B-106e2)
- Élément : B-106e2, la suite de la priorité 9.
- Constat : iOS ne donne pas la liste de ses certificats racine, il faut passer par
  `SecTrust`. ureq 3 n'accepte pas de vérificateur fourni par l'app, seulement sa
  fonctionnalité `platform-verifier` (`rustls-platform-verifier`). Sur Apple, celle-ci
  n'a ni JNI ni composant Java, mais elle tire `webpki-root-certs` (CDLA) pour `wasm32`.
  `cargo deny`, qui vérifiait toutes les cibles, la refusait.
- Fait ([ADR 0019](../adr/0019-fetch-ios-confiance-du-systeme.md)) :
  - `platform-verifier` de ureq est activée pour iOS seulement ;
  - `deny.toml` se limite aux cibles construites (`[graph] targets`), sans élargir la
    liste des licences ;
  - les compilations iOS de la CI passent sur macOS, parce que `ring` compile du C ;
  - sur iOS, l'app d'essai des modules fait un `fetch` HTTPS vers `https://example.com/` ;
  - `build-ios.sh --projet` accepte une app Rust, et l'essai attend les lignes
    `--attendu` jusqu'à 60 s.
- Vérifié ici : `cargo deny check` (le refus de la licence
  vu avant, puis passé avec les cibles) ; tests de l'app d'essai et de l'espace de travail.
  Le résultat sur macOS ne se voit que dans la CI.
- **Rectificatif (2027-01-01, passage suivant)** : la PR disait « clippy pour
  `aarch64-apple-ios-sim` passe ». C'est faux. Avec `ring` sur iOS, ni `cargo check` ni
  clippy ne tournent ici : il leur faut `xcrun`, qu'on ne trouve que sur macOS. J'ai mal lu
  la sortie, qui montrait cette erreur. Le code iOS a été compilé par la CI sur macOS (jobs
  de compilation et job du simulateur, verts), pas ici.
- Premier passage du job : **le `fetch` HTTPS réussit sur le simulateur** (« réseau ok »,
  « certificat accepté par le système »). Les modules pas encore faits sur iOS
  (presse-papiers, haptique…) échouent proprement, sans panique. Le job a pourtant échoué
  sur « l'app s'est arrêtée », à tort : `launchctl list | grep -q` sous `set -o pipefail`
  renvoie 141 (SIGPIPE) dès que grep s'arrête avant la fin de la liste. C'était plus long
  avec trois apps lancées. Reproduit ici (141 en tube, 0 avec une variable), puis corrigé.
- Deuxième passage : 15 jobs verts, les trois apps passent sur le simulateur. J'ai regardé
  la capture de l'app d'essai : texte affiché sous la Dynamic Island.
- PR : [#106](https://github.com/Quentindurant/Naflow/pull/106), fusionnée (15 jobs verts).
- Prochain passage : B-107c (rendre le job iOS obligatoire), puis la priorité 10
  (accessibilité).

## 2026-12-31 — L'app TypeScript sur le simulateur iPhone (priorité 9, B-107b)
- Élément : B-107b, la suite de la priorité 9.
- Fait :
  - **Le `[patch]` de `wgpu-hal` (ADR 0018) dans les apps générées.** Un `[patch]` ne vaut
    que pour l'espace de travail qui compile, donc ni l'exemple TypeScript (projet
    autonome) ni une app de `naflow new` ne le recevaient. Ils auraient avorté sur le
    simulateur. `naflow new` (Rust et TypeScript) l'écrit maintenant : en git, cargo
    trouve `vendor/wgpu-hal` dans le dépôt ; en copie locale, c'est un chemin.
  - Nouvelle commande `naflow bundle` : elle compile le TypeScript sans lancer cargo.
  - `scripts/build-ios.sh --projet` ; l'essai sur simulateur prend `--projet` et
    `--attendu`. Le job CI lance aussi l'exemple TypeScript.
- Vérifié ici : tests CLI (`bundle`, `[patch]` en git et en copie locale, exemple) ; cargo
  résout `wgpu-hal` vers la copie, pour une app générée (git et chemin) et pour
  l'exemple ; `sync --verifier` de l'exemple. Également : tests de l'espace de travail
  sans avertissement, clippy, fmt. Le résultat sur macOS ne se voit que dans la CI.
- Premier passage du job : 15 jobs verts, l'app TypeScript tourne sur le simulateur
  (`[js] Accueil affiché`, première image plein écran). Mais en regardant la capture, j'ai
  vu le titre sous l'horloge et la Dynamic Island : une app TypeScript n'était pas placée
  dans la zone sûre, contrairement à la démo Rust. `naflow_js::app` la met maintenant
  dans `safe_area`. Nouveau test headless, qui échoue sans la correction (376 → 376) et
  passe avec. Les e2e TypeScript (17) sont inchangés : sur le bureau, les marges sont
  nulles.
- Deuxième passage : 15 jobs verts. J'ai regardé la capture : le titre est sous la Dynamic
  Island, tout est lisible. Reste un détail, les bandes de la zone sûre gardent la
  couleur de la fenêtre et non celle de la page ; ajouté à B-108.
- PR : [#105](https://github.com/Quentindurant/Naflow/pull/105), fusionnée (15 jobs verts).
- Prochain passage : B-106e2 (`fetch` sur iOS, vérifié sur le simulateur), puis B-107c.

## 2026-12-31 — Démo iOS sur un simulateur iPhone en CI (priorité 9, B-107a)
- Élément : priorité 9 du propriétaire (ajoutée le 2026-12-31, vérifiée dans PRIORITES.md,
  commit d2bf7fa). Première étape : la démo.
- Fait :
  - [ADR 0017](../adr/0017-ios-simulateur-en-ci.md) : `.app` assemblé à la main, signature
    ad hoc, journal vers la sortie d'erreur sur iOS, repère « première image affichée ».
  - `scripts/build-ios.sh --app-seulement`, plus deux nouveaux scripts :
    `scripts/essai-simulateur-ios.sh` et `scripts/verifier-capture.py`.
  - Job CI `ios-simulateur` sur `macos-latest`, en `continue-on-error`.
- Vérifié ici, sans Mac :
  - le vérificateur de capture (une capture réelle de la démo passe, une image noire
    échoue) ;
  - le choix du simulateur sur un JSON de `simctl` (iOS le plus récent, iPhone seulement) ;
  - le journal iOS et le repère, compilés et passés à clippy pour `aarch64-apple-ios-sim` ;
  - tests de l'espace de travail sans avertissement.
  Le résultat sur macOS ne se voit que dans la CI.
- Premier passage du job : l'app est construite, signée, installée et lancée ; wgpu trouve
  le GPU ; le journal arrive. Puis le processus avorte dans wgpu-hal 31 : sa sonde des
  ICB fait `failed assertion 'not supported in the simulator'`. J'ai vérifié que le défaut
  est aussi dans `trunk`, et que wgpu 30 n'avait pas de sonde. Correction :
  [ADR 0018](../adr/0018-wgpu-hal-corrige-pour-le-simulateur-ios.md), une copie de
  `wgpu-hal` dans `vendor/` qui ne lance pas la sonde dans un build pour le simulateur.
  `cargo deny check` passe.
- Deuxième passage : tout est vert, et la capture montre la démo bien rendue (texte,
  emoji, cartes, onglets, contenu sous la Dynamic Island). En la regardant, j'ai vu une
  bande noire en bas : la taille de fenêtre du bureau (400×820 points) était appliquée sur
  iOS, alors que la doc de `Config` dit « ignorée sur mobile ». Corrigé. L'essai exige
  maintenant que la première image ait la taille de l'écran : la capture précédente
  (1200×2460 dans un écran de 1206×2622) échoue à ce contrôle.
- Troisième passage : 15 jobs verts, et la démo couvre l'écran (1206×2622 px). La zone sûre
  est respectée (62 px en haut, 34 px en bas : les onglets restent au-dessus de
  l'indicateur d'accueil). J'ai regardé la capture.
- PR : [#104](https://github.com/Quentindurant/Naflow/pull/104), fusionnée (15 jobs verts).
- Prochain passage : selon le résultat du job, une correction ou B-107b (l'exemple
  TypeScript sur le simulateur), puis B-106e2 (`fetch` iOS).

## 2026-12-31 — `@naflow/bridge` dans l'app native (B-101c6)
- Élément : B-101c6, le prochain obstacle de `/produits` dans le projet de référence.
- Fait :
  - Nouveau fichier `packages/naflow-ui/bridge.ts` : un adaptateur de `@naflow/ui` qui a
    l'API asynchrone du pont du site (`isNaflow`, `ready`, `call`, `device`, `haptics`…).
    Il est copié dans `.naflow/ui/` et `@naflow/bridge` y pointe (alias esbuild, `paths`
    du tsconfig).
  - La conversion garde l'import.
- Choix : un adaptateur plutôt qu'un simple alias vers `@naflow/ui`. `@naflow/ui` a des
  fonctions synchrones (`device.info()`), donc `device.info().then(…)` du site aurait
  cassé.
- Vérifié :
  - un fichier de types vérifié par `tsc` en CI. Il a trouvé `isEmulator` déclaré
    `boolean` côté site alors que le téléphone renvoie `null` : corrigé ;
  - un e2e de l'adaptateur avec le téléphone simulé ;
  - l'e2e du projet de référence : `/produits` converti s'affiche, « Ajouter » change
    d'état et vibre ;
  - tests de l'espace de travail sans avertissement, e2e TypeScript (17), fmt, clippy.
- PR : [#103](https://github.com/Quentindurant/Naflow/pull/103), fusionnée (14 jobs verts).
- Découvert (avec `tsc` sur l'app générée) : B-101c8 (`key` dans les props) et B-106g
  (`json()` en `unknown`).
- Prochain passage : B-106g ou B-101c8 (petits, pour que l'app générée passe `tsc`),
  B-106e2 (iOS) ou B-101c7.

## 2026-12-31 — `fetch` déclaré pour TypeScript (B-106f)
- Élément : B-106f, trouvé au passage précédent (une app générée qui appelle `fetch`
  ne passait pas `tsc`).
- Fait : `fetch`, `Headers`, `Response` (valeurs et types) et `RequestInit` sont ajoutés au
  `declare global` de `@naflow/ui`, par des alias du module. Nouveau fichier de types
  `packages/naflow-ui/tests/globals` (configuré comme une app générée), vérifié par `tsc`
  dans le job CI TypeScript.
- Vérifié : le fichier de types échoue sans le correctif (5 erreurs TS2304) et passe avec,
  en TypeScript 5.9 et 6.0. L'app générée par `init --natif` passe `tsc`. Également :
  tests de l'espace de travail sans avertissement et e2e TypeScript (16).
- Limite notée : avec `lib: ["DOM"]`, les déclarations globales sont en conflit, comme
  `console` déjà avant. C'est documenté : l'app native n'a pas de DOM.
- PR : [#102](https://github.com/Quentindurant/Naflow/pull/102), fusionnée (14 jobs verts).
- Prochain passage : B-106e2 (`fetch` sur iOS), B-101c6 (`@naflow/bridge` dans l'app
  native) ou B-101c7 (`.then(setP)`).

## 2026-12-30 — Variables `process.env.NEXT_PUBLIC_*` dans `init --natif` (B-101c5)
- Élément : B-101c5. La RFC 0007 (§ 3.4) y rattache aussi la déclaration des hôtes de l'API.
- Fait :
  - `naflow_next::read_public_env` lit les `NEXT_PUBLIC_*` des `.env*` de production du
    site, dans l'ordre de Next.js, avec un format dotenv où l'expansion `$AUTRE` est
    refusée.
  - La conversion remplace `process.env.X` par `publicEnv.X` (module `public-env.ts`,
    `string | undefined`). `NODE_ENV` vaut `"production"`. L'hôte d'une adresse va dans
    `fetch_hosts`. Une variable du serveur, un accès calculé ou une modification sont
    refusés.
  - `init --natif` écrit `public-env.ts`, note les variables en tête de l'écran et
    signale celles qui ne sont pas définies.
- Choix : un module plutôt que la valeur en dur. Avec `"https://…" ?? "défaut"`, TypeScript
  6 refuse le code converti (TS2869, opérande jamais nul), même avec `as string | undefined`.
  Le module garde le type de `process.env.X` : vérifié avec `tsc`.
- Vérifié : tests unitaires (dotenv, conversion, refus, module) et test CLI (aucun secret
  dans `mobile/`). Nouvel e2e Node : l'URL de l'API vient de `.env.production`, la page
  affiche la réponse. Également : tests de l'espace de travail sans avertissement, e2e
  TypeScript (16), fmt, clippy, et un essai manuel avec `tsc`.
- PR : [#101](https://github.com/Quentindurant/Naflow/pull/101), fusionnée (14 jobs verts).
- Découvert : B-106f. `fetch` n'est pas déclaré pour TypeScript dans `@naflow/ui`, donc
  `tsc` le refuse dans une app (vu pendant l'essai manuel).
- Prochain passage : B-106f (petit, utile à toute app qui appelle `fetch`), B-106e2 (iOS),
  B-101c6 (`@naflow/bridge`) ou B-101c7.

## 2026-12-30 — `naflow check` sur les adresses de `fetch` en dur (B-106d2, RFC 0007 F3)
- Réparé d'abord : deux PR Dependabot vertes fusionnées : #98 (`action-gh-release` 3.1.1,
  toujours épinglée par SHA) et #99 (NestJS 12.7.6 dans `examples/next-nest`).
- Élément : B-106d2, la fin de la phase F3.
- Fait :
  - `naflow_next::fetch_calls` relève les `fetch` d'un fichier avec leur ligne. Il reprend
    le parseur d'URL et les règles de B-106d1b (`FetchTarget`).
  - `naflow_config::fetch_host_declared` reprend la règle d'hôte de la politique.
  - `naflow check` (app TypeScript) parcourt les fichiers de l'app, hors `node_modules`,
    `target` et dossiers cachés. Il échoue sur un hôte non déclaré, sur `http://` ou sur
    un hôte non déclarable, et compte les adresses construites.
- Vérifié : tests unitaires (relevé, règle d'hôte), test CLI sur une app `--typescript`,
  tests d'`init --natif` adaptés (`check` refuse les hôtes écartés). Également : tests de
  l'espace de travail sans avertissement, e2e TypeScript (15), fmt, clippy.
- PR : [#100](https://github.com/Quentindurant/Naflow/pull/100), fusionnée (14 jobs verts).
- Prochain passage : B-101c5 (`process.env.NEXT_PUBLIC_*`, qui alimente aussi les hôtes
  d'`init --natif` selon la RFC), B-106e2 (iOS) ou B-101c7.

## 2026-12-30 — `init --natif` : hôtes non déclarables écartés, écriture tout ou rien (B-106d1b)
- Élément : B-106d1b, mis en tête du backlog après le contre-test de la PR #96 par la
  session parente. Les trois défauts ont été vérifiés dans le code avant d'agir.
- Fait :
  - L'hôte est lu par `url::Url` (crate déjà dans l'arbre). Une IP, un joker ou une
    adresse mal formée est écarté avec sa raison (`Conversion.rejected_fetch`).
  - La CLI filtre aussi par la règle de `naflow check` (`naflow_config::fetch_host_problem`,
    rendue publique). Les hôtes écartés sont signalés dans le terminal et en tête de
    l'écran, et les autres sont déclarés.
  - `init --natif` prépare l'app dans `.naflow-init-mobile/`, puis la renomme en `mobile/`.
    En cas d'erreur, ce dossier est effacé.
- Vérifié : tests unitaires (convertisseur, écriture tout ou rien avec échec forcé), test
  CLI avec la page du contre-test (IP, nom sans point, adresse piégée), e2e Node des pages
  converties. Également : tests de l'espace de travail sans avertissement, fmt, clippy,
  `cargo deny`, et un essai manuel (aucune trace du dossier temporaire dans l'app).
- PR : [#97](https://github.com/Quentindurant/Naflow/pull/97), fusionnée (14 jobs verts).
- Découvert : B-101c7 (`.then(setP)`).
- Prochain passage : B-106d2 (`naflow check` sur les URL en dur), B-101c5
  (`process.env.NEXT_PUBLIC_*`), B-106e2 (iOS) ou B-101c7.

## 2026-12-30 — `fetch` gardé par la conversion, hôtes déclarés (B-106d1, RFC 0007 F3)
- Élément : F3, découpée en d1 (conversion et `init --natif`) et d2 (`naflow check` sur
  les URL en dur).
- Fait :
  - `fetch` quitte la liste des API refusées par la conversion.
  - Les hôtes des adresses en dur sont relevés : chaîne, ou début d'un gabarit si l'hôte
    y est complet. Les hôtes `http://` hors développement et les adresses construites ou
    relatives sont signalés.
  - `init --natif` écrit `fetch = { hotes = [...] }` dans `mobile/naflow.toml` avant
    `prepare`, qui installe la politique. Nouvelle fonction `add::set_fetch_hosts`, avec la
    même insertion validée que `naflow add`.
- Vérifié : test unitaire, test CLI (puis `naflow check`), et de bout en bout une page
  Next.js `useEffect` + `fetch` convertie qui affiche le prix d'un serveur local. Tests,
  fmt, clippy, MSRV 1.97.
- PR : [#96](https://github.com/Quentindurant/Naflow/pull/96), fusionnée (14 jobs verts).
- Prochain passage : B-106d2 (`naflow check` sur les URL en dur), B-106e2 (iOS) ou
  B-101c5 (`process.env.NEXT_PUBLIC_*`, qui débloquerait l'adresse d'API du projet de
  référence).

## 2026-12-29 (4) — `fetch` sur Android (B-106e1, RFC 0007 F2, ADR 0016)
- Élément : B-106e, découpé en e1 (Android) et e2 (iOS).
- Fait :
  - Le client est activé sur Android. Les certificats sont lus dans le magasin du système
    (`/apex/com.android.conscrypt/cacerts`, sinon `/system/etc/security/cacerts`).
  - **Mesuré**, un lien direct coûtait +0,92 Mo (+20 %) à l'APK de la démo, qui
    n'utilise pas `fetch`. Le client n'est donc plus nommé que par `fetch::configure`
    (dans un `OnceLock`). La démo revient à +24 Ko.
  - L'ADR 0016 consigne les deux décisions.
  - CI :
    - les jobs `cargo check --target …-android` reçoivent le compilateur C du NDK
      (`ring`) ;
    - le job émulateur vérifie « essai modules : réseau ok » et le nombre de certificats
      lus ;
    - l'app `essai-modules` déclare `fetch` (permission `INTERNET`, Cargo.toml
      resynchronisé).
- Vérifié :
  - APK de la démo et d'`essai-modules` construits ici, avec la permission `INTERNET` ;
  - `cargo check` des 3 cibles Android avec la commande de la CI ; iOS ;
  - tests (dont la lecture des certificats au format d'Android), fmt, clippy, MSRV 1.97,
    `cargo deny`, `sync --verifier` ;
  - pas d'émulateur ici (pas de KVM) : c'est le job CI qui le vérifie.
- PR : [#95](https://github.com/Quentindurant/Naflow/pull/95), fusionnée (14 jobs verts). Sur l'émulateur Android 14 de la CI : « essai modules : réseau ok » et « 134 certificats racine du système ».
- Prochain passage : B-106e2 (iOS) ou F3 (`naflow check` sur les URL en dur, `init --natif`
  qui garde `fetch`).

## 2026-12-29 (3) — `fetch` en TypeScript (B-106b2b, RFC 0007 F1 terminée)
- Élément : B-106b2b.
- Fait :
  - `@naflow/ui` installe `fetch`, `Headers` et `Response` globaux. Les rejets sont des
    `TypeError` avec le message de la politique.
  - `naflow-js` traite `fetch` lui-même, sans passer par `json::call_async`. Ainsi la
    coque web, qui s'appuie sur `METHODS`/`ASYNC_METHODS`, n'offre pas de mandataire
    réseau à un site (test).
  - `typescript::prepare` lit `naflow.toml` et écrit la politique dans `.naflow/lib.rs`,
    avec `cfg!(debug_assertions)` pour le mode développement.
  - Piège vu en écrivant le test : les tests tournent en `--release`, donc en mode
    publication, où `http://127.0.0.1` est refusé, comme il se doit. Le test de bout en
    bout fixe le mode développement.
- Vérifié :
  - de bout en bout (Node) : `fetch` global vers un serveur local (JSON, `POST`,
    en-têtes, refus en `TypeError`) ;
  - tests CLI ;
  - `tsc` de `@naflow/ui` et de l'exemple ;
  - tests, fmt, clippy, MSRV 1.97.
- PR : [#94](https://github.com/Quentindurant/Naflow/pull/94), fusionnée (14 jobs verts).
- Prochain passage : B-106e (F2 : Android et iOS) ou F3 (`naflow check` sur les URL en
  dur, `init --natif` qui garde `fetch`).

## 2026-12-29 (2) — Client `fetch` desktop (B-106b2a, RFC 0007 F1)
- Élément : B-106b2, découpé à son tour : a (client Rust desktop, API asynchrone) ; b
  (TypeScript et politique lue au démarrage).
- Fait :
  - `fetch::client::perform` avec `ureq` sans ses fonctionnalités par défaut, `rustls`
    (`ring`) et `rustls-native-certs`.
  - `rustls-platform-verifier` est écarté : il tire `webpki-root-certs`, sous
    CDLA-Permissive-2.0, absente de `deny.toml`. Je n'ai pas élargi la liste des licences.
  - Redirections suivies à la main, chacune passée par la politique. Bornes, pas de
    proxy implicite.
  - `fetch::fetch` lance la requête sur un thread (6 au plus) et la réponse revient par
    `ui::poster()`. `MockBackend::answer_fetch`.
  - `ring` est marqué obsolète par rustls 0.23.48 (pas de post-quantique) :
    `#[allow(deprecated)]` justifié, à revoir en F2 (noté au backlog).
  - Doublons de versions de plus, en avertissement seulement : `getrandom` 0.2 (via
    `ring`) et `core-foundation` (macOS).
- Vérifié :
  - 7 tests contre un serveur local ; le test de redirection a été vu échouer sans le
    retrait d'`Authorization` ;
  - 1 test avec le téléphone simulé, 1 test headless (thread de l'interface) ;
  - tests, fmt, clippy, MSRV 1.97, `cargo deny`, compilation Android et iOS ;
  - Windows : `ring` demande MSVC, absent ici ; le job CI tourne sur `windows-latest`.
- PR : [#93](https://github.com/Quentindurant/Naflow/pull/93), fusionnée (14 jobs verts, Windows compris).
- Prochain passage : B-106b2b (`fetch` en TypeScript, politique lue au démarrage).

## 2026-12-29 — Hôtes de `fetch` et politique réseau (B-106b1, RFC 0007 F1)
- Élément : B-106b, trop gros pour un passage, découpé en b1 (déclaration et politique,
  sans réseau) et b2 (client et TypeScript). La RFC 0007 passe à Acceptée.
- Fait :
  - `[modules] fetch = { hotes = [...], taille_max = "…" }` est validé : `fetch = true`
    refusé, et chaque forme fautive refusée avec ce qu'il faut écrire.
  - `naflow_modules::fetch::Policy`, pure, vérifie URL, méthode, en-têtes et corps.
  - Elle vérifie aussi chaque redirection : nombre, https→http, hôte, `Authorization`
    retiré au changement d'origine (ajout de la session parente), 303 en `GET`.
  - `naflow add fetch` explique au lieu d'écrire une configuration refusée.
  - Nouvelle dépendance `url` pour `naflow-modules`, déjà dans l'arbre ; `cargo deny` OK.
- Vérifié : 9 nouveaux tests, dont un qui lie la configuration à la politique ; tests,
  fmt, clippy, MSRV 1.97, compilation Android de `naflow-modules`.
- PR : [#92](https://github.com/Quentindurant/Naflow/pull/92), fusionnée (14 jobs verts).
- Prochain passage : B-106b2 (client `ureq` + `rustls`, serveur local de test, `fetch`
  TypeScript).

## 2026-12-28 (4) — RFC 0007 : `fetch` natif, sûr par défaut (B-106a)
- Élément : B-106a, remonté à la demande de la session parente. J'avais vérifié avant :
  QuickJS n'a ni `fetch` ni minuteries, et c'est le verrou du cas Next.js + NestJS.
- Fait : [RFC 0007](../rfc/0007-fetch-natif-sur-par-defaut.md), statut Proposée.
  - Liste blanche d'hôtes dans le module existant (`fetch = { hotes = [...] }`).
  - HTTPS seulement, sauf `localhost` et `10.0.2.2` en développement.
  - Politique en Rust, vérifiée à chaque redirection.
  - Bornes de taille, de délai et de concurrence ; pas de cookies ; en-têtes interdits.
  - `ureq` + `rustls`/`ring`, avec les certificats du système (question ouverte pour
    Android).
  - Promesse tenue par la file de l'ADR 0014. `naflow check` vérifie les URL en dur, et
    `init --natif` déclare les hôtes.
  - Phases F1 à F4.
  - Une affirmation du message de la session parente, vérifiée et corrigée : « cf. #40 ».
    #40 ne refuse pas les redirections https→http (`curl --proto-redir =http,https`).
- Vérifié : relecture des faits cités (module `fetch` du catalogue, permission
  `INTERNET`, `uses_cleartext_traffic`, `host.rs`). Pas de code ; tests de l'espace de
  travail lancés.
- PR : [#91](https://github.com/Quentindurant/Naflow/pull/91), fusionnée (14 jobs verts).
- Prochain passage : B-106b (F1 : politique, module Rust, desktop, `fetch` en TypeScript),
  après acceptation de la RFC, ou B-101c5 en attendant.

## 2026-12-28 (3) — `useEffect`, `useMemo`, `useCallback` dans la conversion (B-101c4)
- Élément : B-101c4 (priorité n° 1 : web → mobile).
- Fait :
  - `useEffect(f, [deps])` devient `effect(() => { deps.get(); untrack(f) })`. Comme dans
    React, seules les dépendances d'état relancent l'effet. Sans `untrack`, un effet qui
    écrit l'état qu'il lit bouclerait.
  - `return () => …` devient `onCleanup`. Un effet à corps-expression (`() => abonner()`)
    garde sa fonction de nettoyage.
  - `useMemo` devient `memo` (lu `t()`), `useCallback(f)` devient `f`.
  - Les API du navigateur absentes de QuickJS (`fetch`, `setTimeout`, `window`…) sont
    refusées, ce qui évite un plantage au démarrage.
  - Correctif en cours de route : deux insertions à la même position, dans le mauvais
    ordre (corps-expression).
- Vérifié :
  - sorties exactes et 10 refus ;
  - de bout en bout (Node), l'effet n'est pas relancé par un état hors des dépendances,
    l'est pour `n`, et son nettoyage passe avant chaque relance ;
  - ce test échoue sans `untrack` ;
  - tests, fmt, clippy, MSRV 1.97.
- PR : [#90](https://github.com/Quentindurant/Naflow/pull/90), fusionnée (14 jobs verts).
- Prochain passage : B-101c5 (`process.env.NEXT_PUBLIC_*`) ou B-101c6 (`@naflow/bridge`).

## 2026-12-28 (2) — Fichiers importés repris par la conversion (B-101c3)
- Élément : B-101c3 (priorité n° 1 : web → mobile).
- Fait :
  - `naflow_next::convert_route` suit les imports d'une page vers les fichiers du dépôt
    (relatifs, alias, monorepo), avec le résolveur de l'analyse. Rien n'est lu hors du
    dépôt.
  - Chaque fichier est converti avec les mêmes règles et va en `site/<chemin>`, avec les
    imports réécrits.
  - Un fichier inconvertible garde la page en ébauche, et la raison le nomme.
  - Un gestionnaire `async` est maintenant permis.
  - `process.env` est refusé clairement : sans ce refus, il planterait dans QuickJS.
  - Sur le projet de référence, `/produits` reste une ébauche (`process.env` dans
    `lib/produits.ts`, `useEffect` dans `prix.tsx`, `@naflow/bridge`) : noté B-101c4 à c6.
- Vérifié : tests unitaires (sorties exactes, refus, cycle, hors du dépôt), test CLI, et
  de bout en bout (Node) un petit site converti, compilé et touché. Tests, fmt, clippy,
  MSRV 1.97.
- PR : [#89](https://github.com/Quentindurant/Naflow/pull/89), fusionnée (14 jobs verts).
- Prochain passage : B-101c4 (`useEffect`) ou B-101c5 (`process.env`).

## 2026-12-28 — `disabled` et comportements perdus par la conversion (B-105)
- Élément : B-105, signalé par la session parente après #87 et vérifié avant d'être noté
  au backlog : un bouton `disabled` converti restait cliquable, et `disabled`/`type`
  étaient rangés parmi les « styles ».
- Fait :
  - Noyau : `Element::disabled` (valeur ou signal). Les appuis sur l'élément et ses
    descendants sont ignorés, et il est peint à 40 %. Disponible aussi dans `@naflow/ui`
    et le pont.
  - Conversion : `disabled` est gardé (réactif s'il lit l'état). Les attributs de
    comportement (`onSubmit`, `type="submit"`…) sont séparés des styles et signalés dans
    l'écran et dans le terminal.
  - `native_screens` rend maintenant `NativeScreens { files, warnings }`.
- Vérifié :
  - test headless du noyau, vu échouer sans le correctif ;
  - capture regardée ;
  - tests unitaire, CLI, et de bout en bout (bouton converti bloqué puis réactivé) ;
  - tests, fmt, clippy, MSRV 1.97.
- PR : [#88](https://github.com/Quentindurant/Naflow/pull/88), fusionnée (14 jobs verts).
- Prochain passage : B-101c3 (composants importés) ou B-076c (transitions).

## 2026-12-27 (4) — `useState` → `signal` dans la conversion (B-101c2)
- Élément : B-101c2 (priorité n° 1 : web → mobile).
- Fait : dans `convert_page`, `const [n, setN] = useState(v)` devient `const n = signal(v)`.
  Les lectures deviennent `n.get()`, `setN` devient `n.set`/`n.update`. Une expression du
  JSX qui lit l'état est enveloppée dans `() => …` ; `{n}` seul passe le signal. L'import
  de `react` est remplacé par `@naflow/ui`. Refus prudents : lecture hors du JSX, setter
  passé tel quel, état dans `href`/`key`, propriété abrégée, nom déclaré deux fois.
  Backlog : B-101c4 (`useEffect`, `useMemo`).
- Vérifié : sorties exactes et 10 refus ; de bout en bout (Node), la page convertie est
  compilée et touchée, et le test échoue sans l'enveloppe réactive. Tests, fmt, clippy,
  MSRV 1.97, `cargo deny`.
- PR : [#87](https://github.com/Quentindurant/Naflow/pull/87), fusionnée (14 jobs verts).
- Prochain passage : B-101c3 (composants importés) ou B-076c (transitions).

## 2026-12-27 (3) — Conversion des pages simples par `init --natif` (B-101c1)
- Élément : B-101c (priorité n° 1 : web → mobile), découpé en c1 (balises), c2 (`useState`
  → `signal`) et c3 (composants importés).
- Fait : `naflow_next::convert_page` transforme le code d'une page (éditions aux positions
  de l'AST d'oxc). Balises HTML → `Col`, `Text`, `Link`, `Button`, `Divider`. Attributs de
  style retirés et listés, mise en forme en ligne retirée dans les textes. Une page avec
  hook, `async`, import local ou balise sans équivalent garde son ébauche, qui dit
  pourquoi. Nouvelle dépendance directe `oxc_syntax` (déjà dans l'arbre, `cargo deny` OK).
- Vérifié : sorties exactes et 12 refus en test unitaire ; `init --natif` sur le projet de
  référence ; de bout en bout (Node), l'accueil converti est compilé par esbuild puis
  affiché par le noyau. Tests, fmt, clippy, MSRV 1.97.
- PR : [#86](https://github.com/Quentindurant/Naflow/pull/86), fusionnée (14 jobs verts).
- Prochain passage : B-101c2 (`useState` → `signal`) ou B-076c (transitions).

## 2026-12-27 (2) — Noms du dépôt dans la sortie du terminal (B-104, sécurité)
- Élément : B-104, découvert pendant B-102.
- Fait : `naflow_next::display_safe` écrit `\u{…}` à la place des caractères de contrôle,
  des marques bidirectionnelles et de U+2028/U+2029. Il est appliqué aux rapports texte,
  Markdown et `--natif`, à la liste des routes non embarquées et au résumé de
  `init --natif`. `comment_safe` (B-102) réutilise la même règle. Le JSON ne change pas.
- Vérifié : 1 test Unix (ESC, U+202E, `\n` dans un nom de dossier), vu échouer sans le
  correctif ; tests, fmt, clippy, MSRV 1.97.
- PR : [#85](https://github.com/Quentindurant/Naflow/pull/85), fusionnée (14 jobs verts).
- Prochain passage : B-101c (conversions automatiques simples) ou B-076c (transitions).

## 2026-12-27 — Identifiant provisoire toujours valide (B-103)
- Élément : B-103, signalé par la session parente. Je l'avais reproduit avant de le noter
  au backlog : un dossier `class` faisait échouer `init --natif`.
- Fait : `naflow_config::is_java_keyword` expose la liste existante. `default_id` met le
  dernier segment en minuscules, préfixe `app` à un segment vide ou qui commence par un
  chiffre, et suffixe `app` à un mot réservé.
- Vérifié : chaque identifiant obtenu est validé par `naflow.toml` ; `init --natif` dans un
  dossier `class`, puis `naflow check`.
- PR : [#84](https://github.com/Quentindurant/Naflow/pull/84), fusionnée (14 jobs verts).
- Prochain passage : B-104 (séquences ANSI dans la sortie), ou B-101c.

## 2026-12-26 (4) — Noms du dépôt dans les commentaires générés (B-102, sécurité)
- Élément : B-102, signalé par la session parente après #82 et vérifié avant d'être noté
  au backlog.
- Fait : `comment_safe` dans `init.rs` écrit `\u{…}` à la place des caractères de contrôle
  et de U+2028/U+2029. Il s'applique à chaque texte venu du dépôt avant son
  interpolation dans un commentaire `//` : adresse, fichier source, fichier et texte de
  chaque réécriture, dossier Next.js, routes restées sur le site. Les chaînes JS passaient
  déjà par `serde_json`. `README.md` et `naflow.toml` ne reprennent que des noms
  normalisés (`name_from_url`, `toml_quoted`).
- Vérifié : test Unix avec un dossier et un import piégés. Je l'ai vu échouer sans le
  correctif : le code injecté se retrouvait en début de ligne.
- Découvert : B-104 (séquences ANSI d'un nom de fichier dans la sortie du terminal).
- PR : [#83](https://github.com/Quentindurant/Naflow/pull/83), fusionnée (14 jobs verts).
- Prochain passage : B-103 (identifiant provisoire réservé), puis B-101c ou B-104.

## 2026-12-26 (3) — `naflow init --natif` : l'app native d'un site Next.js (B-101b)
- Élément : B-101b.
- Fait : `init::native_screens`, une fonction pure, produit un écran-ébauche par route
  embarquée, au même chemin que sur le site. Chaque ébauche contient le fichier
  d'origine et les réécritures de la page ; celles du layout du site vont dans le layout
  natif. Le layout généré porte des liens vers les écrans sans paramètre, et une ébauche
  « / » est créée si l'accueil reste sur le site. `cmd_init_native` part du modèle
  TypeScript de `naflow new` (exemple retiré), écrit les écrans, relance `prepare` et
  ajoute le workflow.
- Vérifié : test de la commande (copie de `examples/next-nest`) ; test de bout en bout
  (l'app générée compilée par esbuild, affichée, navigation par le layout) ; `tsc` à la
  main sur l'app générée.
- PR : [#82](https://github.com/Quentindurant/Naflow/pull/82), fusionnée (14 jobs verts, test de
  bout en bout passé en CI).
- Prochain passage : B-101c (conversions simples), ou B-076c (transitions animées).

## 2026-12-26 (2) — Portage natif d'un site Next.js : `naflow analyser --natif` (B-101a)
- Élément : B-101, découpé. Un composant Next.js est du React rendu en HTML ; une app
  Naflow utilise des signaux et `@naflow/ui`. La première étape est de dire, fichier par
  fichier, ce qu'il faut réécrire. B-101b (`naflow init --natif`, génération de l'app) et
  B-101c (conversions automatiques simples) suivent.
- Fait : module `native` de `naflow-next`. `Rewrite` couvre balise HTML, hook React, module
  et fonction de `next/*`, feuille de style et composant `async`, chacun avec sa
  suggestion. Le collecteur existant le lit pendant le même parcours ; les imports locaux
  sont suivis comme pour le verdict. Rendu texte par fichier, champ JSON `native`,
  option `--natif`, piste affichée par `naflow init`.
- Remarque : `notFound` de `next/navigation` (utilisé par `examples/next-nest`) n'existe pas
  dans `@naflow/ui` ; il est signalé avec une suggestion.
- Vérifié : 3 tests de `naflow-next`, tests de la CLI. Sortie relue sur le projet de
  référence, total des balises compté à la main (19).
- PR : [#81](https://github.com/Quentindurant/Naflow/pull/81), fusionnée (14 jobs verts).
- Prochain passage : B-101b (`naflow init --natif`).

## 2026-12-26 — Routes lues dans `app/`, `next/link` et `next/navigation` (B-076b2)
- Élément : B-076b2. Termine la phase R2 de la RFC 0006 et débloque B-101.
- Fait : `typescript::routes` parcourt `app/**` comme l'App Router (dossiers `_privés` et
  `@parallèles` ignorés, groupes gardés dans le motif). `entry` génère le `<Router>`.
  `@naflow/ui` gagne `next-link.ts` et `next-navigation.ts`, vers lesquels pointent les
  alias esbuild et les `paths` du `tsconfig`. L'exemple TypeScript a un deuxième écran.
- Le test de bout en bout de l'exemple passe maintenant par la vraie CLI (`prepare` et
  commande esbuild, dépendance de développement de `naflow-js`), au lieu d'un point
  d'entrée écrit à la main.
- Erreur de ma part dans le test, corrigée : `replace` remplace l'écran du dessus. Un
  nouvel accueil s'empile donc au-dessus de l'ancien, comme dans Next.js.
- Vérifié : tests de la CLI, 9 tests TSX, `tsc` (paquet et exemple) ; en CI, APK de
  l'exemple construit avec les alias.
- PR : [#80](https://github.com/Quentindurant/Naflow/pull/80), fusionnée (14 jobs verts).
- Prochain passage : B-101 (`naflow init` dans un projet Next.js : app native à côté du
  site, routes embarquables reprises), ou B-076c (transitions).

## 2026-12-25 (4) — Routeur en TypeScript (B-076b1)
- Élément : B-076b, découpé. B-076b1 couvre `<Router>` et la navigation depuis
  TypeScript ; B-076b2 couvrira les routes lues dans `app/` et les alias `next/*`.
- Fait : `@naflow/ui` gagne `Router`, `Link`, `router`/`useRouter`, `useParams` et
  `pathname`/`usePathname`. Côté `naflow-js` : composant `router` construit sur
  `naflow-router`, et nouvelles fonctions `__naflow.navigate` (mise en file),
  `__naflow_screen` (le noyau fait construire un écran) et `__naflow_location`
  (l'adresse affichée). La portée JS d'un écran est libérée à sa destruction.
- Règle de l'ADR 0012 respectée : la navigation est appliquée quand le JS a rendu la main.
  Un écran demandé pendant que le JS s'exécute (routeur dans un `Show`) est refusé avec
  un message.
- Piège rencontré : `has_text` trouve le premier texte égal. Le lien et le titre de
  l'écran ne doivent pas porter le même texte dans les tests. `Link` écrasait l'`onClick`
  de l'utilisateur : corrigé.
- Vérifié : 2 tests du pont, 1 test TSX de bout en bout (passé en CI), `tsc`.
- PR : [#79](https://github.com/Quentindurant/Naflow/pull/79), fusionnée (14 jobs verts).
- Prochain passage : B-076b2 (routes lues dans `app/`, alias `next/*`).

## 2026-12-25 (3) — Layouts du routeur et démo (B-076a2)
- Élément : B-076a2, la fin de la phase R1 de la RFC 0006.
- Fait : `Routes::layout`. Chaque layout construit est un « cadre » partagé par les écrans
  consécutifs de la pile qui sont sous lui, avec les mêmes paramètres. `refresh` range les
  écrans dans les emplacements de leurs cadres et n'affiche que l'écran du dessus et ses
  cadres. Un cadre est détruit quand plus aucun écran ne l'utilise. Démo : détail d'un
  élément dans l'onglet « Liste », barre en layout, capture `5-detail.png`.
- Défaut trouvé en vérifiant le texte de la démo (« la liste reprend à la même position ») :
  faux. Masquée, une zone défilante a une taille nulle, et son défilement était ramené à 0.
  Corrigé dans le noyau (`tree.rs` : une zone de taille nulle n'est pas recalée), avec un
  test qui échoue sans le correctif.
- Vérifié : tests purs et headless du routeur, 2 tests de la démo, captures 4 et 5
  regardées (1 à 3 inchangées).
- CI rouge au premier essai (job Performance) : le bench plantait, aucune frame d'inertie
  mesurée. Cause : l'emplacement `children` et les conteneurs du routeur prenaient 100 %
  de leur parent (`fill()`), en plus de la barre du layout. La liste débordait donc de
  24 px sous la barre d'onglets, et le geste du bench partait sur celle-ci. Corrigé :
  ils prennent la place restante, et la racine d'un layout ou d'un écran remplit son
  cadre comme la racine d'une app. Test ajouté (en-tête, barre et pied autour du
  routeur : hauteur exacte de l'écran). Bench local repassé (liste : 194 frames, médiane
  0,024 ms).
- PR : [#78](https://github.com/Quentindurant/Naflow/pull/78), fusionnée après une correction
  (14 jobs verts, Performance compris).
- Prochain passage : B-076b (routes par fichiers en TypeScript, `Link`, `useRouter`).

## 2026-12-25 (2) — Routeur, première étape (B-076a1)
- Élément : B-076a, découpé. B-076a1 couvre les motifs, la pile et le retour ; B-076a2
  couvrira les layouts imbriqués, la démo et les captures.
- Fait : crate `naflow-router` (`naflow::router`). Motifs de Next.js et priorités (fonctions
  pures) ; pile d'écrans masqués (`hidden` → hors mise en page) ; `navigate`, `back`,
  `replace`, `reset`, `pathname`, `depth` ; `not-found`.
- Choix pour le retour : chaque écran empilé enregistre son gestionnaire « dépiler » en
  premier. Les gestionnaires propres à l'écran passent avant, et ceux d'un écran masqué ne
  sont jamais atteints (un gestionnaire unique du routeur, enregistré au montage, serait
  passé après ceux de l'écran du dessous).
- Défaut trouvé en chemin : un en-tête au-dessus du routeur lisait `pathname()` avant que
  le routeur existe et ne se mettait jamais à jour. L'adresse et la profondeur sont donc
  des signaux par thread, créés à la première lecture.
- Vérifié : 6 tests des motifs, 6 tests headless (dont 50 allers-retours sans fuite).
- PR : [#77](https://github.com/Quentindurant/Naflow/pull/77), fusionnée (14 jobs verts).
- Prochain passage : B-076a2 (layouts, démo, captures).

## 2026-12-25 — RFC 0006 : le routeur (B-076)
- Élément : B-101 (premier élément débloqué) demande des écrans multiples, que la couche
  TypeScript n'a pas (un seul `app/page.tsx`). B-076 (routeur, taille L) passe donc avant,
  et la règle « une grosse fonctionnalité → une RFC avant le code » s'applique.
- Fait : RFC 0006. Elle reprend la syntaxe des routes de Next.js et garde la pile, le retour
  et les transitions en Rust (ADR 0010). Côté TypeScript, `Link`, `useRouter` et
  `useParams` sont aliasés depuis `next/link` et `next/navigation`. Viennent ensuite les
  onglets, les modales et les liens profonds (non fiables). B-076 est découpé en
  B-076a…e ; B-101 dépend de B-076a et B-076b.
- Vérifié : affirmations de la RFC confrontées au code (`hidden` → `Display::None`,
  `on_back` du plus récent au plus ancien, `animated`, entrée TS générée). Pas de code :
  `cargo test` inchangé.
- PR : [#76](https://github.com/Quentindurant/Naflow/pull/76), fusionnée (14 jobs verts).
- Prochain passage : B-076a (crate `naflow-router`, R1).

## 2026-12-24 (4) — Routes Next.js qui doivent rester embarquées (B-013c3)
- Élément : B-013c3, dernier morceau de B-013 (priorité 1 : passage Next.js → mobile).
- Fait : `Report::not_embedded` (naflow-next) ; `naflow analyser --embarquee <route>`
  (répétable), qui échoue après avoir écrit le rapport ; entrée `next-embarquees` de
  l'action (découpage sans développement de `[id]`) ; guide Next.js, action et CLI.
- Vérifié : tests de `naflow-next` et de la commande, sortie réelle sur `examples/next-nest`
  (code 1, raison de `/compte`) ; en CI, l'action passe avec 3 routes dans
  `next-embarquees`, et `--embarquee /compte` échoue avec la raison.
- PR : [#75](https://github.com/Quentindurant/Naflow/pull/75), fusionnée (14 jobs verts).
- Prochain passage : B-101.

## 2026-12-24 (3) — Fenêtre de permission fermée sans choix (B-098e)
- Élément : B-098e, signalé par la session parente après la PR #73.
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Raisonnement : un premier vrai refus laisse toujours `shouldShowRequestPermissionRationale`
  à vrai (la case « ne plus demander » n'existe qu'au second refus). Après une fenêtre vue,
  « sans explication » sans refus connu, c'est donc une fenêtre fermée.
  `android_request_outcome` ne conclut plus au refus définitif sans refus connu, que la
  fenêtre ait été vue ou non.
- Fait : règle et test ; documentation d'`android_status_after_request` (ne tient pas compte
  de la fermeture) ; `accepter-permission-emulateur.sh` gagne les modes `refuser` et
  `fermer` ; essai du micro dans `essai-modules` (fermer, puis refuser).
- Vérifié en local : tests, clippy Android. Hypothèse vérifiée par la CI de la PR
  (émulateur Android 14) : « demande micro (fenêtre fermée) : Undetermined », puis la
  fenêtre revient et « demande micro (refus) : Denied ».
- PR : [#74](https://github.com/Quentindurant/Naflow/pull/74), fusionnée (14 jobs verts).
- Prochain passage : B-013c3, ou B-101.

## 2026-12-24 (2) — Refus de permission gardé d'une session à l'autre (B-098c)
- Élément : B-098c (dernière suite de B-098).
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - Repère « déjà refusée » par permission, dans `SharedPreferences`
    (`naflow_android::permission_refused_before`, `set_permission_refused`). Il est posé
    sur `Denied` ou `DeniedForever`, et effacé dès que la permission est vue accordée.
    Choix : une permission accordée puis retirée dans les réglages redevient
    redemandable, au lieu d'être déclarée « définitive » à tort.
  - Logique pure dans `naflow-modules` : `android_status_known`,
    `android_request_outcome`, `refused_flag_after`.
  - `Delais::deja_refusee` : 3 s d'apparition quand le repère est posé.
  - ADR 0015 amendé.
- Vérifié : tests purs (modules, suivi), clippy Android. Sur l'émulateur, les essais
  existants passent par la lecture et l'écriture du repère. Le refus réel n'est pas essayé
  (honnêtement noté dans verification.md).
- PR : #73, fusionnée (14 jobs verts au premier essai).
- Prochain passage : B-013c3 (échec optionnel de l'Action si une route attendue embarquée
  ne l'est plus), ou B-101.

## 2026-12-24 — Permission non déclarée refusée tout de suite par le pont (B-064e)
- Élément : B-064e, suggéré par la session parente après B-064d.
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Choix : la liste des permissions déclarées vient du **manifeste**, lu au démarrage
  (`naflow_android::declared_permissions`, `PackageManager`). C'est la vérité terrain, et
  les projets existants n'ont rien à changer (pas de nouvelle fonction à appeler).
- Fait :
  - `Permission::module()`, cohérent avec `naflow-config` (testé).
  - `Refusal::NotDeclared` (`not_declared`) et `Bridge::with_declared_permissions`. Le
    message nomme le module à ajouter.
  - La coque web transmet la liste au pont. `naflow check` avertit.
  - Code d'erreur ajouté à `@naflow/bridge`. Note de `naflow-toml.md` corrigée (elle disait
    « undetermined au bout de 10 s »).
  - Essai sur émulateur : bouton « Demander le micro », attendu « Micro : refus
    not_declared ».
- Vérifié en local : tests (pont, modules, CLI), clippy Android, `tsc`.
- Job émulateur rouge au premier essai : « fond de la coque : lu #EEEEFF ». Le deuxième
  bouton ajouté à l'accueil allongeait la page jusqu'au pixel lu pour vérifier la couleur
  de lancement (aux 4/5 de la hauteur). Les essais de permission sont déplacés sur la
  page 2, et l'accueil redevient celui d'avant #71.
- PR : #72, fusionnée (14 jobs verts après la correction de l'essai ; sur l'émulateur, « Micro : refus not_declared » sans fenêtre).
- Prochain passage : B-098c (trace des demandes, refus définitif rapide), ou B-013c3.

## 2026-12-23 (4) — Dependabot taffy, puis demande de permission par le pont (B-064d)
- Réparer d'abord : PR Dependabot #70 (`taffy` 0.17, moteur de mise en page). CI verte,
  mais elle corrige des calculs flexbox. J'ai donc régénéré les 4 captures avec 0.17 :
  pixels identiques à celles du dépôt. Fusionnée.
- Élément : B-064d (priorités n° 1 et n° 5), débloqué par B-098b2.
- Fait :
  - `Bridge::handle_async` : réponse immédiate (`Some`), ou plus tard par un rappel pour
    `permissions.request`. `handle` refuse une méthode asynchrone. La liste blanche et
    `[web] pont` acceptent `permissions.request`.
  - Coque Android : `bridge(url, message, génération)` renvoie `null` quand la réponse
    viendra plus tard. `WebShell.repondre` la poste au port en cours, seulement s'il est
    du même numéro.
  - Trouvé en chemin : dans la coque web, la fenêtre de l'activité n'a jamais le focus
    (WebView dans un `Dialog`). Le suivi de la demande aurait attendu 10 min.
    `naflow_android::set_window_focus_check`, branché par la coque sur `WebShell.aLeFocus`.
  - `@naflow/bridge` : `permissions.status` et `request`, types, repli par l'API
    Permissions.
  - Essai sur émulateur : bouton « Demander la caméra » dans `web-shell-essai`.
- Vérifié en local : tests Rust et Node, `tsc`, clippy Android. L'émulateur ne tourne
  qu'en CI.
- PR : #71, fusionnée (14 jobs verts au premier essai ; sur l'émulateur, la page reçoit « Caméra : granted »).
- Prochain passage : B-098c (trace des demandes, refus définitif rapide), ou B-013c3.

## 2026-12-23 (3) — PR Dependabot : trois fusionnées, oxc gardé à 0.158
- Élément : réparer d'abord. 7 PR Dependabot ouvertes ; CI de `main` verte.
- Fait :
  - Fusionnées (vertes, notes de version lues) :
    - #62 : `softprops/action-gh-release` 3.1.0, publication plus sûre, épinglée par
      empreinte ;
    - #63 : `android-activity` 0.6.2, MSRV 1.90. Elle corrige notamment le blocage de
      `set_window_flags` vu à la PR #35 ; l'ADR 0011 garde la classe Java, qui marche ;
    - #65 : TypeScript 7.1.2 dans `examples/next-nest`.
  - Fermées avec explication : #64, #66, #67 et #68 (`oxc_*` 0.163, une PR par crate,
    rouges). Le job MSRV dit « oxc_* 0.163.0 requires rustc 1.98.0 », alors que le MSRV
    du projet est 1.97 (ADR 0013).
  - `.github/dependabot.yml` : crates `oxc_*` groupées, versions ≥ 0.159 ignorées. B-048
    au backlog pour la montée, liée au MSRV.
- PR : #69, fusionnée (14 jobs verts).
- Prochain passage : B-064d (`permissions.request` dans le pont web), ou B-098c.

## 2026-12-23 (2) — Première demande de permission sur téléphone lent (B-098d)
- Élément : B-098d, signalé par la session parente après la PR #60. Placé avant B-064d,
  car c'est le premier contact de l'utilisateur avec la permission.
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - Le suivi par le focus devient une fonction pure, `naflow_android::suivi::suivre`
    (temps compté en pas, compilée et testée sur le poste).
  - Délai d'apparition de 10 s. Sans fenêtre, rien n'est conclu : `android_status`, jamais
    `DeniedForever`. La fin du suivi est transmise au backend.
  - ADR 0015 amendé.
- Vérifié : 5 tests au temps simulé, contre-test avec l'ancien délai (2 échecs). Clippy
  Android. L'essai sur émulateur (fenêtre rapide, acceptée) doit rester vert.
- PR : #61, fusionnée (14 jobs verts ; essai sur émulateur toujours « demande caméra : Granted »).
- Prochain passage : B-064d (`permissions.request` dans le pont web), ou B-098c.

## 2026-12-23 — Demande de permission sur Android (B-098b2, ADR 0015)
- Élément : B-098b2 (dernière étape de la demande ; elle débloque B-064d).
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Choix revu avant de coder :
  - Écarté : le `Fragment` prévu par l'ADR 0014. Après la mort du processus, Android
    réinstancie les fragments avec le chargeur de l'app, qui ne connaît pas le dex chargé
    en mémoire : plantage. Il fallait aussi un troisième bloc `unsafe`.
  - Retenu (ADR 0015) : `requestPermissions` (classe Java `Permissions`), fin de la
    demande vue au focus de la fenêtre, état relu.
- Fait :
  - `naflow-android` : chargeur du dex commun (`dex_loader`, `dex_class`) et
    `request_permissions`.
  - `naflow-modules` : `android_status_after_request`, et `request_permission` du backend
    Android (réponse postée sur le thread de l'interface).
  - App d'essai : demande de la caméra depuis l'interface, 12 s après les autres essais
    (la fenêtre passerait devant le contrôle « au premier plan » du script).
  - Script `accepter-permission-emulateur.sh`.
- Vérifié en local : tests, clippy Android. L'essai sur émulateur ne tourne qu'en CI.
- PR : #60, fusionnée (14 jobs verts au premier essai ; sur l'émulateur : demande acceptée, « demande caméra : Granted » sur le thread de l'interface, puis status Granted).
- Prochain passage : B-064d (`permissions.request` dans le pont web), ou B-098c.

## 2026-12-22 (4) — Retour sur le thread de l'interface (B-098b1, ADR 0014)
- Élément : B-098b (la demande de permission), découpé. En préparant la demande, j'ai
  constaté qu'aucun mécanisme ne ramenait une réponse sur le thread de l'interface. Or
  le moteur JavaScript est local au thread : une réponse arrivée sur le thread Java
  serait perdue en silence. C'est la brique préalable.
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - `naflow_core::ui` : `handle`, `UiHandle::post`, `set_waker`, `run_pending`,
    `has_pending`. Une file par thread, vidée au début d'`App::frame` ; `needs_frame` la
    voit.
  - `naflow-shell` : réveil par `EventLoopProxy` et `user_event`.
  - `naflow_modules::ui` : `set_poster` et `poster`. `naflow::connect_modules_to_ui` est
    appelée par `run`, `run_android` et `Headless::new`.
  - ADR 0014, avec la suite prévue : `Fragment` Java sans interface, et un amendement
    de l'ADR 0011 pour l'enregistrement de la méthode native.
- Vérifié : 3 tests du noyau, 1 test headless de bout en bout (contre-test : il échoue
  sans le vidage de la file).
- Découvert (job Performance rouge sur la PR) : `scripts/bench-comparer.sh` compilait la
  référence dans le même `target`. Les crates du dépôt y ont le même nom d'artefact, et
  cargo juge leur fraîcheur à la date des fichiers ; or les sources de la référence
  (`git worktree`) sont plus récentes que celles du checkout. Le build « actuel »
  réutilisait donc des crates de la référence (reproduit en local). Conséquence probable :
  depuis B-003, une régression de performance dans un crate du dépôt pouvait échapper à la
  comparaison. Corrigé : `touch -c` des sources suivies après le build de la référence
  (vérifié en local sur le même `target`).
- PR : #59, fusionnée (14 jobs verts après la correction du bench ; performances identiques à la référence, de −1,9 % à +0,0 %).
- Prochain passage : B-098b2 (Fragment Java, méthode native, amendement de l'ADR 0011,
  essai sur émulateur), puis B-064d.

## 2026-12-22 (3) — État des permissions sur Android (B-098a)
- Élément : B-098, découpé (B-098a l'état, B-098b la demande). Il débloquera B-064d.
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - `Permission::android_runtime_permissions(api)`. Notifications : rien avant Android 13.
    Arrière-plan : la position suffit avant Android 10. Galerie avant 13 : non gérée, car
    `READ_EXTERNAL_STORAGE` n'est pas dans le manifeste.
  - `permissions::android_status` : accordée, `Denied` si une explication est attendue,
    sinon `Undetermined`. La position est accordée avec l'approximative seule.
  - `naflow_android::permission_states` (JNI : `checkSelfPermission`,
    `shouldShowRequestPermissionRationale`), sans nouveau bloc `unsafe`.
  - L'app d'essai déclare `location` et `camera`. Le script d'émulateur accepte
    `AVANT_LANCEMENT` (`pm grant`).
- Étudié pour B-098b : cargo-apk 0.10 ne déclare qu'une activité, donc pas d'activité Java
  dédiée. Piste retenue : un `Fragment` Java sans interface (à décider par un ADR).
- Vérifié : tests ; clippy Android de `naflow-modules`, `naflow-android` et de l'exemple.
  L'émulateur (pas de KVM ici) ne tourne qu'en CI.
- PR : #58, fusionnée (14 jobs verts ; lignes « position : Granted » et « caméra : Undetermined » lues dans logcat sur l'émulateur).
- Prochain passage : B-098b (ADR puis demande), ou B-013c3.

## 2026-12-22 (2) — Rapport Next.js dans l'action GitHub (B-013c2)
- Élément : B-013c2 (priorités n° 1 et n° 3).
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - `Report::to_markdown` ; `|` échappé, y compris dans les chemins, parce qu'il coupe une
    cellule GitHub même entre accents graves.
  - `naflow analyser --markdown`.
  - Action : entrée `next`, étape « Rapport Next.js » (variables d'environnement, pas
    d'interpolation), sortie `next-report`.
  - `naflow init` écrit `next: <dossier>` dans le workflow.
  - CI : l'action tourne avec `next`, et la sortie est vérifiée avec `jq`.
- Vérifié : tests Rust (Markdown, commande, workflow d'init) ; YAML relu. La partie
  « action » n'est vérifiable que par la CI de la PR.
- PR : #57, fusionnée (14 jobs verts, après la correction du script d'émulateur).
- Découvert : B-013c3 (échec optionnel si une route attendue embarquée ne l'est plus).
  `$GITHUB_STEP_SUMMARY` est propre à chaque étape : le résumé n'est pas relu par la CI.
  Job émulateur rouge sur la PR : « Lien extérieur introuvable » juste après le retour
  arrière. Cause : `toucher` lisait l'écran une seule fois, avant que la WebView ait
  exposé les liens de la page. Il attend maintenant jusqu'à 15 s.
- Prochain passage : B-098 (permissions Android, débloque B-064d), ou B-013c3.

## 2026-12-22 — `naflow analyser --json` (B-013c1)
- Élément : B-013c (priorités n° 1 et n° 3), découpé : B-013c1 (format JSON) puis B-013c2
  (rapport dans l'Action GitHub).
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - `Report::to_json`, `JSON_VERSION`, `Cause::code` et `Cause::detail`, `Verdict::code`.
    Chemins écrits avec des `/`.
  - `naflow analyser --json` : seulement le rapport sur la sortie.
  - Format et table des codes dans `docs/guide/next.md`. Un test vérifie que chaque code y
    figure.
  - Ligne périmée du guide retirée (`next/image` « pas encore signalé », oubliée au passage
    précédent).
- Vérifié : 2 tests de `naflow-next`, 1 test de la CLI ; l'exemple du guide correspond à la
  sortie réelle sur `examples/next-nest`.
- PR : #56, fusionnée (14 jobs verts).
- Découvert : B-013c2 (résumé dans l'Action).
- Prochain passage : B-013c2, ou B-098 (permissions Android, débloque B-064d).

## 2026-12-21 (4) — `naflow analyser` repère les images de `next/image` (B-013b3)
- Élément : B-013b3 (priorité n° 1). B-064d écarté pour ce passage : sans B-098, une
  demande de permission ne peut que répondre « non disponible » sur Android.
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - D'abord mesuré avec `next build` 16.5 sur 6 pages d'essai : le chargeur par défaut
    écrit `/_next/image?url=…` (image statique, chaîne, `getImageProps`) ; `unoptimized` et
    les SVG gardent l'adresse du fichier ; `images.unoptimized` ou un chargeur personnalisé
    (ou Cloudinary) changent tout. Avec `output: "export"`, Next 16.5 ne refuse plus : il
    écrit des adresses `/_next/image` absentes de `out/`.
  - `Cause::ImageOptimizer` dans les deux routeurs, composants client compris ; lecture de
    `next.config` (bornée au projet, taille plafonnée).
  - Défaut trouvé en chemin : le JSX des fichiers `.js` n'était pas lu (page classée
    « illisible »), corrigé.
- Vérifié : 3 tests ; `naflow analyser` sur le projet d'essai donne les verdicts du HTML
  généré.
- PR : #55, fusionnée (14 jobs verts).
- Découvert : rien de nouveau.
- Prochain passage : B-013c (rapport JSON), ou B-098 (permissions Android, débloque B-064d).

## 2026-12-21 (3) — Une erreur Java fait échouer la compilation des coques (B-047)
- Élément : B-047 (outillage, priorité n° 4 traçabilité), découvert au passage B-064b.
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - `build/dex.rs` : compilation `javac` + `d8` commune, erreur `Missing` (outil ou SDK
    absent : dex vide, comme avant) ou `Failed` (outil présent qui échoue, ou dex vide :
    `build.rs` s'arrête avec le message, lignes « Picked up » de la JVM retirées).
  - Utilisé par les `build.rs` de `naflow-web-android` et `naflow-android` (copie identique,
    vérifiée par un test) et par 3 tests.
- Vérifié : tests (avec `CI=1`, donc outils obligatoires), clippy du poste et Android, MSRV
  1.97, `cargo check` Android : dex non vides.
- PR : #54, fusionnée (14 jobs verts).
- Découvert : rien de nouveau.
- Prochain passage : B-064d (méthodes asynchrones dans le pont), ou B-013b3 (`next/image`).

## 2026-12-21 (2) — Méthodes du pont choisies dans `naflow.toml` (B-064c)
- Élément : B-064c (priorités n° 1 et n° 5), proposé depuis plusieurs passages.
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - `naflow-config` : `[web] pont` (alias `bridge`), validé (inconnue, doublon, `haptics.*`
    sans le module) ; `BRIDGE_METHODS` ; `AppConfig::web_bridge_methods()`.
  - `naflow-web-android` : `bridge_for` (testable sans téléphone) et `set_bridge_methods`,
    à appeler avant `run_with`. Une fonction en plus plutôt qu'un champ de `ShellOptions` :
    les projets déjà générés, qui construisent `ShellOptions` champ par champ, compilent
    toujours. `pont = []` → aucun script injecté ; une liste invalide coupe le pont (journal)
    plutôt que de l'ouvrir.
  - Projets générés (`naflow new --web`, `naflow web`, `naflow init`) et exemples l'appellent.
  - Test qui vérifie que la liste de `naflow-config` est celle de `naflow-modules`. Pour
    éviter une dépendance circulaire, la liste est recopiée plutôt que partagée.
- Vérifié : tests de configuration, de la coque, des listes, de la CLI ; clippy Android des
  exemples. Pas d'essai sur émulateur d'une liste choisie ni du pont coupé.
- Résultat : 14 jobs verts du premier coup.
- PR : #53, fusionnée.
- Prochain passage : B-047 (`d8` en silence), B-013b3 (`next/image`), ou B-064d.

## 2026-12-21 — Analyse d'un dépôt non fiable bornée (B-066)
- Élément : B-066, ajouté au backlog sur signalement de la session parente après la PR #51 ;
  pris en premier (priorité n° 5 : `naflow init` analyse un dépôt tiers).
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - `Resolver` a une racine canonique : le monorepo, sinon le projet. Tout import est
    canonicalisé, et hors racine il donne `Resolved::Outside` (non lu, cause
    `OutsideProject`, route connectée).
  - `extends` hors racine est ignoré. La recherche du monorepo ne dépasse pas le dépôt
    git, et un paquet dont le dossier sort est ignoré.
  - Un fichier de route en lien vers l'extérieur n'est pas lu. Les dossiers de routes en
    lien symbolique ne sont pas parcourus (risque de boucle aussi) ; une note le signale.
  - Lectures plafonnées : 2 Mio par source, 256 Kio par configuration.
- Vérifié : 3 tests, dont une contre-épreuve (vérifications retirées → 2 échecs). Les
  12 tests précédents de l'analyseur et ceux de la CLI passent.
- Résultat : 14 jobs verts du premier coup.
- PR : #52, fusionnée.
- Prochain passage : B-064c (liste blanche dans `naflow.toml`), B-047 (`d8` en silence),
  ou B-013b3 (`next/image`).

## 2026-12-20 (4) — `naflow analyser` suit alias et monorepo (B-013b2)
- Élément : B-013b2, suite de B-013b (B-013b3 `next/image` reste).
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait : module `resolve` de `naflow-next`.
  - Il lit les alias de `tsconfig.json`/`jsconfig.json` : `paths` à étoile ou exacts,
    `baseUrl`, `extends` relatif (`./tsconfig.base` → `.json` ajouté), JSONC avec
    commentaires et virgules finales. Sans `paths`, `@/` reste supposé, comme avant.
  - Il suit les paquets du monorepo : premier `package.json` avec `workspaces` en remontant,
    entrée `exports`/`source`/`module`/`main`, sinon `index` ou `src/index`.
  - Les réexportations (`export … from`, `export *`) sont suivies comme des imports.
  - Les chemins hors du projet sont affichés en `../`.
- Corrigé en chemin, grâce aux tests : les réexportations n'étaient pas suivies (le
  `index.ts` d'un paquet ne menait nulle part), et `extends: "./tsconfig.base"` n'ajoutait
  pas `.json`, parce que `.base` passait pour une extension.
- Vérifié : 3 tests, les 9 précédents (dont le projet de référence) inchangés.
- Résultat : 14 jobs verts du premier coup.
- PR : #51, fusionnée.
- Prochain passage : B-064c (liste blanche dans `naflow.toml`), B-047 (`d8` en silence),
  ou B-013b3 (`next/image`).

## 2026-12-20 (3) — `naflow analyser` lit le Pages Router (B-013b1)
- Élément : B-013b, premier élément ouvert de « Ensuite », découpé (B-013b1 Pages Router ;
  B-013b2 alias de `tsconfig.json`, paquets du monorepo, `next/image`).
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait : parcours de `pages/` ou `src/pages/` (fichiers spéciaux `_app`, `_document` et
  `_error` ignorés, `api/` → serveur). La lecture des exports est généralisée (nom et ligne de
  chaque export, réexports compris). On détecte aussi `getInitialProps` (affectation ou méthode
  statique, dans `_app` aussi) et `revalidate` dans `getStaticProps`. `app/` et `pages/`
  ensemble ; l'en-tête de la CLI liste les routeurs trouvés.
- Corrigé en chemin, grâce à la comparaison avec `next build` 16.5 sur un vrai projet de
  test (9 routes) : une route dynamique **sans données** du Pages Router est pré-rendue
  (optimisation statique automatique). Je la classais connectée ; elle est embarquée.
  Après correction, les verdicts sont identiques à ceux de Next.js, sauf l'ISR (choix voulu).
- Vérifié : 2 tests de fixtures + le test mixte, tous les tests de la CLI, rapport réel.
- Résultat : 14 jobs verts du premier coup.
- PR : #50, fusionnée.
- Prochain passage : B-064c (liste blanche dans `naflow.toml`), B-047 (`d8` en silence),
  ou B-013b2.

## 2026-12-20 (2) — Paquet `@naflow/bridge` (B-015)
- Élément : B-015, premier élément ouvert de « Ensuite » (débloqué par B-064b).
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées. Un signalement de
  la session parente (deux lignes B-046) a été corrigé entre deux passages : la ligne `d8`
  est devenue B-047.
- Fait :
  - `packages/naflow-bridge` : JavaScript ESM et `.d.ts` écrits à la main, donc sans étape
    de build. Mêmes noms que `@naflow/ui` (`haptics`, `linking`, `clipboard`…), plus
    `isNaflow()`, `ready()` et `call()`. Replis navigateur : `vibrate`, Wake Lock,
    `clipboard`, `window.open` (schémas dangereux refusés). Rien n'est lu au chargement.
  - La coque ajoute « Naflow » au user-agent. Sans ce repère, le site ne pourrait pas savoir
    qu'il est dans l'app avant l'injection du pont (`onPageFinished`, après ses scripts).
  - `examples/next-nest` : bouton « Ajouter » ; `.npmrc` `install-links=true`, parce que
    Turbopack refuse un lien `file:` qui sort du projet. La copie empaquetée est aussi plus
    fidèle à une vraie installation.
- Vérifié : 3 tests Node (dont le vrai script du pont), `tsc` des types, `next build`
  (`/produits` toujours pré-rendue) et tests de l'exemple, `npm audit` 0 faille, tests
  Rust (repère identique en Java, Rust et JS), dex intègre.
- Résultat : 14 jobs verts du premier coup ; sur l'émulateur, « repère « Naflow » dans le
  user-agent » vérifié à l'écran ; tests du paquet passés en CI (3/3).
- PR : #49, fusionnée.
- Prochain passage : B-064c (liste blanche dans `naflow.toml`), B-101/B-013b, ou B-047
  (`d8` qui échoue en silence).

## 2026-12-20 — Pont `window.naflow` sur Android (B-064b)
- Élément : B-064b, suite directe de B-064a (priorités n° 1 et n° 5).
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - Transport par **port de messages** (`createWebMessageChannel` + `postWebMessage` avec
    l'origine de la page) plutôt que par `addJavascriptInterface`, qui serait visible de
    tous les cadres, iframes de tiers compris. Le port est donné après chaque page du
    périmètre (`onPageFinished`). Les messages arrivent sur le thread UI : Java lit
    `getUrl()` et confie le tout à Rust (`Bridge::handle`, méthode native `bridge`).
  - Script `window.naflow` (`naflow-web-bridge/src/pont.js`) injecté par
    `evaluateJavascript`, et port envoyé dans son rappel. Il accepte seulement un port de
    l'app (`source` nul), et un nouveau port remplace l'ancien (page restaurée par le bfcache).
  - Activité confiée à `naflow-android` au démarrage de la coque (écran allumé).
- Corrigé en chemin : `d8` 8.2 plante (`NullPointerException` interne) sur toute classe
  compilée par javac 21 qui implémente une interface générique (`ValueCallback<String>`).
  `build.rs` produisait alors un dex **vide** sans échouer ; je l'ai vu dans
  `dex-erreur.txt`. Contourné par le type brut (`ValueCallback`). Isolé par 5 essais
  `javac` + `d8` à la main.
- Vérifié : 3 tests Node du script, tests de cohérence Java ↔ Rust, APK `web-shell-essai`
  construit (dex intègre, script présent). Pas d'émulateur ici (pas de KVM) : l'essai
  ajouté au script tourne en CI.
- Résultat : 14 jobs verts du premier coup. Dans le journal de l'émulateur : « ✅ pont
  window.naflow : appareil lu, vibration jouée, presse-papiers refusé » puis « ✅ pont
  window.naflow rebranché sur la nouvelle page ». Le port avec `source` nul fonctionne
  donc dans la vraie WebView.
- PR : #48, fusionnée.
- Découvert : `build.rs` de `naflow-web-android` ne fait pas échouer la compilation quand `d8`
  échoue alors que les outils sont présents (seul `verifier-apk-coque-web.sh` le voit en
  CI). Idée : échouer quand javac et d8 existent mais échouent (B-047 du backlog ; d'abord
  numérotée B-046 par erreur, numéro déjà pris, corrigé après signalement de la session parente).
- Prochain passage : B-015 (`@naflow/bridge` : types et repli dans le navigateur), ou
  B-064c (liste blanche dans `naflow.toml`).

## 2026-12-19 (4) — Pont `window.naflow`, le protocole (B-064a)
- Élément : priorité n° 1 → B-015 (`@naflow/bridge`) était le suivant, mais sans pont natif
  le paquet n'aurait aucun effet. B-064 passe donc d'abord, découpé : B-064a protocole ;
  B-064b transport Android ; B-064c liste blanche dans `naflow.toml`. B-014b2 (`npx`) et
  B-014b3 (release sur tag) demandent une publication npm ou un tag, réservés au
  propriétaire.
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - `naflow-modules`, fonctionnalité `json` : la table « nom → module » des couches
    JavaScript, déplacée depuis `naflow-js` (qui l'utilise désormais, plus de copie).
  - Crate `naflow-web-bridge` : `Bridge::handle(url_de_la_page, message)`. L'origine est
    vérifiée d'abord (refus sans lire le message), puis la taille, la forme stricte et la
    liste blanche. Les codes d'erreur sont stables, et l'`id` est renvoyé dès qu'il est
    lisible.
- Vérifié : 5 tests du pont, 1 de la table, tests de `naflow-js` dont le TypeScript de bout
  en bout (8 tests) ; compilation Android et iOS, `cargo +1.97 check`, clippy, `cargo deny`.
- Résultat : 14 jobs verts du premier coup.
- PR : #47, fusionnée.
- Prochain passage : B-064b (transport Android, essai sur émulateur), puis B-015.

## 2026-12-19 (3) — `naflow init` : l'app mobile d'un dépôt web existant (B-014b1)
- Élément : priorité n° 1 (web → mobile) et n° 3 (déploiement simple) → B-014b, premier
  élément ouvert de « Ensuite », découpé (B-014b1 `naflow init` ; B-014b2 `npx` ; B-014b3
  release sur tag).
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - `naflow init <url>` : vérifie le `package.json`, crée la coque web dans `mobile/` (site
    lu comme pour `naflow web`, fonction `with_site` factorisée), retire le workflow
    inutile du sous-dossier, écrit `.github/workflows/naflow-android.yml` à la racine
    (`project: mobile`) sans jamais écraser un fichier existant.
  - Si elle trouve une app Next.js (racine, `workspaces` npm ou Yarn, motifs `apps/*`), la
    commande affiche le rapport de `naflow analyser`.
- Vérifié : 3 tests du module, 1 test de bout en bout sur une copie de `examples/next-nest`,
  essai réel (site servi par `next start`, APK construit et lu par `aapt`).
- Résultat : 14 jobs verts du premier coup.
- PR : #46, fusionnée.
- Prochain passage : B-014b2 (`npx naflow init`), B-015 (`@naflow/bridge`), ou B-013b.

## 2026-12-19 (2) — `naflow analyser` : routes Next.js embarquées ou connectées (B-013a)
- Élément : priorité n° 1 → B-013, découpé (B-013a App Router ; B-013b Pages Router, alias,
  `next/image` ; B-013c rapport JSON).
- Départ : CI de `main` verte. Fusionnées d'abord, toutes deux vertes sur les 14 jobs : les
  PR Dependabot #43 (jni 0.22.5) et #44 (TypeScript 7 et `@types/node` 26 dans
  `examples/next-nest`). PRIORITES inchangées.
- Fait :
  - Crate `naflow-next` : parcours de `app/` ou `src/app/` (groupes, `_privés`, `@slot`),
    lecture par `oxc` 0.158 (dernière version compatible avec Rust 1.97), suivi des layouts et
    des imports locaux, verdict et raisons avec fichier et ligne.
  - Commande `naflow analyser [dossier]`, guide `docs/guide/next.md`, ADR 0013.
- Vérifié : 7 tests de la crate (dont le projet de référence : verdicts identiques à ceux
  de `next build`), 1 test de la commande ; `cargo +1.97 check`, clippy, `cargo deny`.
  Coût mesuré : 37 crates de plus ; binaire `naflow` de 1,47 Mo à 2,32 Mo.
- Découvert : `cargo deny` avertit que l'exception `RUSTSEC-2026-0192` de `deny.toml` ne
  correspond plus à aucune crate. Elle est sans doute à retirer (à vérifier dans un passage
  dédié, avec la ligne du backlog qui la justifie).
- Résultat : 14 jobs verts du premier coup, dont MSRV.
- PR : #45, fusionnée.
- Prochain passage : B-101 (`naflow init` dans un projet Next.js, qui peut afficher ce
  rapport), ou B-013b.

## 2026-12-19 — Projet de référence Next.js + NestJS (B-012)
- Élément : priorité n° 1 (web → mobile hyper simple) → B-012, premier élément ouvert de
  « Ensuite » (B-013 et B-101 en dépendent).
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - `examples/next-nest` : Next.js 16 (`apps/web`) et NestJS 12 (`apps/api`) en workspaces
    npm, versions exactes, `package-lock.json`. Aucune trace de Naflow : c'est le projet
    d'une équipe web tel quel.
  - Une route par cas de la RFC 0003 : statique, `generateStaticParams`, dynamique sans,
    `cookies()`, action serveur, route API ; prix lus dans l'API depuis le client ; CORS
    configurable ; manifeste web avec icônes « any » et « maskable ».
  - Le README donne pour chaque route le verdict attendu du futur analyseur.
  - Job CI « Projet de référence Next.js + NestJS » (Node du runner, sans nouvelle action) :
    `npm ci --ignore-scripts`, `npm audit --omit=dev`, build, tests. Dependabot npm.
- Vérifié : 7 tests Node en local (3 API, 4 routes), `npm audit` : 0 faille. `naflow web`
  sur le site servi par `next start` : nom, icône, icône adaptative et couleur lus, APK
  x86_64 construit et lu par `aapt`.
- Résultat : 14 jobs verts du premier coup, dont le nouveau.
- PR : #42, fusionnée.
- Prochain passage : B-013 (analyseur de compatibilité, en Rust, sur ce projet) à découper,
  ou B-101 (`naflow init` dans un projet Next.js).

## 2026-12-18 (4) — Icône adaptative Android (B-011c)
- Élément : priorité n° 1 (web → mobile hyper simple) → B-011c, suite de B-011b.
- Départ : CI de `main` verte (13 jobs), aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - `naflow.toml` : `app.icone_adaptative` (avant-plan) et `app.fond_icone` (blanc par
    défaut). Une icône adaptative seule suffit à déclarer `@mipmap/ic_launcher`, mais elle est
    refusée sous `android.sdk_min` 26 (le lanceur n'aurait pas d'icône).
  - CLI : avant-plan dans le dossier de densité de sa taille (108 dp), couleur dans
    `values/`, `mipmap-anydpi-v26/ic_launcher.xml` avec un `inset` de 11,8 %. Calcul : le
    cercle utile d'une icône « maskable » (80 %) mesure alors 66 dp, la zone sûre d'Android.
  - `naflow web` prend la plus grande PNG « maskable » du site (108 px au moins) et la pose
    sur sa couleur de lancement ; `naflow check` l'affiche.
- Vérifié : tests de configuration, de la CLI et du site. Un APK construit en local avec
  `naflow web` sur un site de test (serveur local) : `aapt` lit l'`adaptive-icon`, le fond
  `0xff1e3a5f` et l'`inset`. Pas d'affichage vérifié à l'écran.
- Résultat : 13 jobs verts du premier coup.
- PR : #41, fusionnée.
- Prochain passage : B-012 (projet de référence Next.js + NestJS), B-073c (modules iOS), ou
  B-077 (barre d'état et orientation par la classe Java `Fenetre`).

## 2026-12-18 (3) — `naflow web` lit le site : nom, icône, couleur (B-011b)
- Élément : priorité n° 1 (web → mobile hyper simple) → B-011b, premier élément ouvert de
  « Ensuite ».
- Départ : CI de `main` verte (13 jobs), aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - Module `site` de la CLI. Il lit la page d'accueil, puis le manifeste web (`short_name`,
    `name`, `icons`, `background_color`), sinon `<title>` et `apple-touch-icon`.
  - Choix : la plus grande icône PNG carrée « any », jamais une « maskable » seule (elle
    serait rognée).
  - Le téléchargement passe par `curl` (méthode `fetch` du `Host`) : la CLI n'a toujours pas
    de client HTTP. `serde_json` et `url` sont déjà dans l'arbre.
  - L'adresse est validée avant toute requête. Le site non fiable est borné (tailles,
    http(s) seulement, PNG vérifié, nom et couleur nettoyés). Un site injoignable ne bloque
    rien, et `--sans-site` le laisse de côté.
  - Le projet reçoit `icone` (et `assets/icone.png`), `fond` et `nom`.
- Corrigé en chemin, grâce au test « contenu hostile » : un premier `<link rel=manifest>`
  refusé (`data:`) faisait ignorer le suivant.
- Vérifié : 6 tests du module, 2 de la commande ; à la main avec le vrai `curl`,
  squoosh.app (nom « Squoosh », icône 1024 px) et excalidraw.com (« Excalidraw », 192 px).
  Clippy (Linux, Windows), `cargo deny`, tests complets.
- Résultat : 13 jobs verts du premier coup. Première vraie comparaison du job « Performance » sur une PR : écarts de 1,6 % au plus.
- PR : #40, fusionnée.
- Prochain passage : B-011c (icône adaptative Android : avant-plan + fond depuis l'icône « maskable » du site), B-012 (projet de référence Next.js + NestJS), ou B-073c (modules iOS).

## 2026-12-18 (2) — Bench en CI avec seuil de régression (B-003)
- Élément : B-003, premier élément du backlog (« Maintenant »).
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - `bench --mesures fichier.tsv` (médianes, `nom<TAB>ms`) et
    `bench --comparer dossier-base dossier-pr` : meilleure médiane par mesure, tableau
    Markdown, échec au-delà de +25 % et +0,05 ms. 4 tests de cette logique.
  - `scripts/bench-comparer.sh` : construit les deux benchs (worktree, même dossier
    `target`) et les lance en alternance.
  - Job CI « Performance », sur les PR (référence : la base) et sur `main` (référence :
    le commit précédent), avec le tableau dans le résumé du job et un artefact.
- Découvert en mesurant : la même mesure, avec le même binaire, varie de 0,6 à 1,0 ms d'un
  lancement à l'autre ici. Avec 3 tours, deux binaires identiques différaient de 23,5 %,
  donc un job qui échouerait au hasard. Avec 9 tours, l'écart est sous 3 %, et 9 tours
  est la valeur par défaut.
- Vérifié en local (script complet) :
  - référence = même code : aucune régression, deux fois ;
  - 0,3 ms de sommeil insérées dans `App::frame` : 4 régressions détectées, code 1 ;
  - référence sans `--mesures` (ce `main`-ci) : mesures seules, code 0. C'est ce que fera
    le job sur cette PR ; la vraie comparaison commence à la PR suivante.
  - Tests complets, fmt, clippy.
- Résultat : 13 jobs verts. Sur la PR, le job « Performance » a fait le cas prévu : référence sans `--mesures`, donc mesures seules (frame après signal 0,50 ms sur la machine de la CI). La première vraie comparaison est le push de ce journal sur `main`.
- PR : #39, fusionnée.
- Prochain passage : vérifier le premier tableau du job « Performance » sur `main`, puis B-073c (modules iOS), B-077 (barre d'état, orientation Android) ou B-020 (peinture incrémentale, désormais mesurée en CI).

## 2026-12-18 — Zone sûre sur iOS (B-006b)
- Élément : B-006b (premier élément de « Maintenant » encore ouvert, sans priorité plus haute
  débloquée).
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Constat en lisant winit 0.30.13 : sur iOS, `inner_position` et `inner_size` décrivent la
  **zone sûre** (`safeAreaInsets`), et `outer_*` la fenêtre entière. Pas besoin des
  liaisons UIKit ni d'`unsafe`.
- Fait :
  - `Insets::from_frames(outer, inner, scale)` dans `naflow-core`, et `safe_area_of`
    pour iOS dans `naflow-shell`, qui écrit la ligne « zone sûre » dans les journaux.
  - Correction en chemin : la surface de rendu iOS était d'abord dimensionnée à la zone
    sûre (`inner_size`), alors que les `Resized` d'iOS portent la fenêtre entière.
    `surface_size` prend `outer_size` sur iOS ; rien ne change ailleurs.
- Vérifié : test `marges_tirees_des_cadres_d_ios` (iPhone en portrait et en paysage,
  fenêtre décalée, valeurs aberrantes) ; clippy pour iOS (appareil et simulateur), Android
  et le workspace ; tests complets. Pas de capture : rien ne change sur le bureau.
- Non vérifié : sur un iPhone ou un simulateur (pas de Mac), ce que verification.md dit.
- Résultat : 12 jobs verts du premier coup, dont les deux compilations iOS et l'émulateur Android (inchangé).
- PR : #38, fusionnée.
- Prochain passage : B-073c (modules sur iOS, compilation seulement : presse-papiers `UIPasteboard`, liens, écran allumé `idleTimerDisabled`), B-077 (barre d'état, orientation sur Android), ou B-003 (bench en CI).

## 2026-12-17 (4) — Lien de lancement (B-073e2)
- Élément : B-073e2 ; priorités n° 1 (liens d'un site vers l'app), 2 et 6.
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait : `linking::initial_url()` et `linking.getInitialURL()`, comme Expo.
  - Android : `getIntent().getDataString()` par l'accès à l'activité ajouté en #36, sans
    nouveau bloc `unsafe`.
  - Bureau : `None`. Téléphone simulé : `set_initial_url`.
  - App d'essai : `[liens] schema = "naflow-essai"`. Le script natif peut lancer l'app
    par une intention VIEW (`LIEN_DE_LANCEMENT`), résolue par le filtre du manifeste.
- Vérifié en local : le manifeste de l'APK contient le filtre VIEW du schéma et
  MAIN/LAUNCHER (ajouté par `cargo-apk`) ; tests du module, du pont, TSX ; `tsc` ; clippy
  pour Android et le workspace ; tests complets.
- Non couvert : un lien reçu quand l'app tourne déjà (`onNewIntent`), noté B-073e3.
- Résultat : 12 jobs verts du premier coup. Sur l'émulateur Android 14, l'app lancée par une intention VIEW lit `naflow-essai://ecran/42?x=1`.
- PR : #37, fusionnée.
- Prochain passage : B-073c (iOS : presse-papiers, vibreur, liens, écran allumé ; compilation seulement), B-006b (zone sûre iOS), ou B-077 (barre d'état, orientation : même classe Java Android).

## 2026-12-17 (3) — Écran allumé sur Android par le thread UI Java (B-073f2)
- Élément : B-073f2, suite directe de #35 ; priorités n° 2 et 6.
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait :
  - Petite classe Java `dev.naflow.android.Fenetre` (`runOnUiThread` puis
    `addFlags`/`clearFlags`), compilée en dex par le `build.rs` de `naflow-android` (copié
    de la coque web) et chargée en mémoire.
  - `naflow-shell` confie l'`AndroidApp` à `naflow-android`. Un deuxième bloc `unsafe`
    emprunte la référence de l'activité, comme la coque web. L'état est réappliqué si
    l'activité est recréée.
  - ADR 0011 amendé, SECURITY.md et architecture à jour.
  - CI : contrôle facultatif `CONTROLE_AVANT_RETOUR` du script natif. Il lit le bloc
    complet de la fenêtre de l'app dans `dumpsys window`, puisque les drapeaux `fl=` sont
    sur une ligne à part sous Android 14 : c'est ce qui avait fait échouer la première
    tentative.
- Vérifié en local :
  - le contrôle, essayé tel quel avec un faux `adb` au format d'Android 14 : il réussit
    avec le drapeau, échoue sans, et ignore les autres fenêtres qui l'ont ;
  - l'APK de l'app d'essai contient bien `Fenetre` ;
  - clippy pour Android (shell, démo, coque, essai) et le workspace ; iOS ; `cargo deny` ;
    tests complets ; TSX ; `tsc`.
- Résultat : 12 jobs verts du premier coup. Sur l'émulateur Android 14, la fenêtre de l'app porte `fl=KEEP_SCREEN_ON …`, et tous les essais passent (`écran allumé ok`).
- PR : #36, fusionnée.
- Prochain passage : B-073e2 (lien de lancement : `getIntent().getData()` de l'activité, désormais accessible), puis B-073c (iOS) / B-006b, ou B-077 (barre d'état, orientation : même classe Java).

## 2026-12-17 (2) — Écran allumé (B-073f) : API, et un blocage Android trouvé par l'émulateur
- Élément : B-073 (suite), priorités n° 2 et 6.
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait : `keep_awake::{activate, deactivate}`, comme `expo-keep-awake`.
  - Téléphone simulé : `keep_awake()`. Bureau : sans effet. `keepAwake` dans `@naflow/ui`.
  - Découvert en chemin : `[modules] keep_awake` ajoutait la permission `WAKE_LOCK`, inutile
    pour un drapeau de fenêtre. Elle est retirée (moindre privilège), avec un test.
- Essai Android (première version de la PR) : `AndroidApp::set_window_flags`, API sûre
  d'`android-activity`. Sur l'émulateur, les essais se sont arrêtés net après le vibreur.
  Cause, lue dans les sources : `poll_events` garde le verrou de l'app pendant l'attente,
  et winit appelle tous les rappels à l'intérieur. `set_window_flags` attend donc ce
  verrou indéfiniment, depuis n'importe quel thread. Ma vérification locale (faux `adb`)
  ne pouvait pas le voir.
- Correction (n° 1) : le branchement Android est retiré. Android répond « pas disponible »
  au lieu de bloquer. L'analyse et les deux pistes sont notées en B-073f2 :
  `Window.addFlags` sur le thread UI Java, ou `ANativeActivity_setWindowFlags` avec un
  ADR. Le contrôle CI correspondant est retiré avec le code qu'il vérifiait.
- Vérifié en local : tests du module, du pont, TSX, `naflow-config` ; `tsc` ; clippy pour
  Android et le workspace ; tests complets.
- Résultat : après la correction, 12 jobs verts ; les autres modules passent toujours sur l'émulateur.
- PR : #35, fusionnée (1 correction).
- Prochain passage : B-073f2 (écran allumé Android par le thread UI Java, avec la classe Java en dex), B-073e2 (lien de lancement, même besoin d'activité), ou B-073c (iOS) / B-006b.

## 2026-12-17 — Ouverture de liens (B-073e), Dependabot #33
- Départ : trois passages planifiés en attente (session arrêtée entre-temps), traités en
  un seul. CI de `main` verte, PRIORITES inchangées.
- Répare d'abord : PR Dependabot #33 (`dtolnay/rust-toolchain`, `softprops/action-gh-release`
  3.0.6). Les actions restent épinglées par SHA et les 12 jobs étaient verts : fusionnée.
- Élément : B-073 (suite), priorités n° 2 et 6.
- Fait : `linking::open_url` et `check_url`. Les schémas dangereux sont refusés avant le
  système (`javascript:`, `file:`, `content:`, `intent:`, `data:`…), et
  `Error::InvalidArgument` et `Error::NoHandler` sont ajoutés.
  - Android : `Intent.ACTION_VIEW` par JNI, sans nouveau bloc `unsafe`. Les exceptions
    Java sont attrapées avec leur classe (`exception_catch`), ce qui permet de reconnaître
    `ActivityNotFoundException`.
  - Bureau : `xdg-open`, `open`, `rundll32`, sans shell.
  - Téléphone simulé : `opened_urls`, `set_url_handlers`.
  - `linking.openURL` dans `@naflow/ui`.
  - App d'essai : un schéma qu'aucune app ne traite, pour exercer tout le chemin JNI sans
    quitter l'app.
- Vérifié en local : tests du module (schémas acceptés et refusés), du pont, TSX ; `tsc` ;
  clippy pour Android et le workspace ; compilation iOS et Windows ; tests complets.
- Résultat : 12 jobs verts du premier coup ; sur l'émulateur Android 14, `liens ok` (l'`ActivityNotFoundException` d'un schéma inconnu est reconnue), en plus du presse-papiers et du retour haptique.
- PR : #34, fusionnée (et #33, Dependabot).
- Prochain passage : B-073f `keep_awake` (Android : `FLAG_KEEP_SCREEN_ON` de la fenêtre), B-073e2 (lien de lancement), ou B-073c (iOS) / B-006b.

## 2026-12-16 (2) — Retour haptique en Rust et en TypeScript, Android par JNI (B-073d)
- Élément : B-073 (suite) ; priorités n° 2 et 6.
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Fait : module `haptics` (`impact`, `notification`, `selection`, comme `expo-haptics`).
  - Android : motifs `VibrationEffect.createWaveform`, testés en Rust ; JNI
    `naflow_android::vibrate`, sans nouveau bloc `unsafe`.
  - Bureau : sans effet. Téléphone simulé : `haptics()` donne les retours joués.
  - `haptics` dans `@naflow/ui`.
  - L'app d'essai déclare `[modules] haptics = true` (permission `VIBRATE`) et joue les
    7 retours sur l'émulateur de la CI.
- Doute après la première CI : aucune trace du vibreur dans logcat. Si l'émulateur n'en
  avait pas, le code serait sorti avant `createWaveform` et « haptique ok » aurait affirmé
  plus que ce qui était vérifié. Correctif : l'effet est créé (donc validé par Android)
  avant le test du vibreur, et l'app journalise `vibreur présent :`, exigé par la CI.
- Résultat de ce contrôle : `vibreur présent : true`. Le doute était infondé, et
  l'absence de traces dans logcat ne prouvait rien. Le chemin complet (`createWaveform`
  puis `vibrate` avec la permission `VIBRATE`) est donc exercé sur l'émulateur.
  verification.md le dit, et précise que le vibreur y est simulé.
- Vérifié en local : 4 tests du module, 1 test du pont, 1 test TSX (esbuild) ; `tsc` ;
  clippy `-D warnings` pour Android et le workspace ; tests complets.
- Résultat : 12 jobs verts. Sur l'émulateur Android 14 : `vibreur présent : true`, `haptique ok`, `presse-papiers ok`.
- PR : #32, fusionnée.
- Prochain passage : B-073e `linking` (ouvrir une URL dans le navigateur par JNI, lien de lancement), ou B-073c (iOS) / B-006b.

## 2026-12-16 — Presse-papiers sur Android par JNI (B-073b), ADR 0011 amendé
- Élément : B-073b (suite directe de B-073a ; priorités n° 2 et 6).
- Départ : CI de `main` verte, aucune PR ouverte, PRIORITES inchangées.
- Décision (ADR 0011 amendé) : le JNI des modules est confiné dans une nouvelle crate,
  `naflow-android` (`deny(unsafe_code)`, **un seul** bloc `unsafe` : l'emprunt de la
  référence globale de l'`Application` qu'`android-activity` publie dans `ndk_context`).
  `naflow-modules` garde `forbid(unsafe_code)`. Aucune nouvelle dépendance.
- Fait : `clipboard_get` / `clipboard_set` (`ClipboardManager`, `ClipData`) ; backend
  Android de `naflow-modules` branché ; app d'essai `examples/essai-modules`, qui écrit
  puis relit le presse-papiers 3 s après le démarrage (lecture réservée à l'app qui a le
  focus depuis Android 10) ; nouvelle étape du job CI sur émulateur ; SECURITY.md,
  architecture, guides, verification.md, CHANGELOG.
- Vérifié en local : APK x86_64 construit ; clippy `-D warnings` pour la cible Android ;
  `cargo deny check` ; 3 tests de l'app d'essai ; tests complets, fmt, clippy. Pas
  d'émulateur ici (pas de KVM) : l'essai sur Android est fait par la CI.
- Résultat : 12 jobs verts du premier coup ; sur l'émulateur Android 14, `essai modules : presse-papiers ok` (écriture puis relecture par JNI, accents et émoji compris).
- PR : #31, fusionnée.
- Prochain passage : `haptics` (vibreur Android par JNI dans `naflow-android`, sans nouveau bloc `unsafe`), ou B-073c (iOS) / B-006b.

## 2026-12-15 (4) — CI de main rouge : plantage d'uiautomator pris pour celui de l'app
- Départ : job « Coque web sur émulateur » rouge sur `main` (commit de journal seul, après
  #29 qui était vert). Tous les essais fonctionnels passaient. Seul échouait le contrôle
  final « ni plantage ni ANR ».
- Cause : `FATAL EXCEPTION: UiAutomation` dans le processus `app_process` de l'utilisateur
  shell (uid 2000), c'est-à-dire `uiautomator dump` du script, qui plante parfois en se
  fermant (`Bad file descriptor`). Les deux scripts d'émulateur cherchaient
  `FATAL EXCEPTION` partout sur l'appareil.
- Fait : ne compter que les plantages de l'app. En Java, `Process: <paquet>, PID` suit
  `FATAL EXCEPTION`. En natif, la pierre tombale contient `>>> <paquet> <<<` : ce cas
  n'était pas détecté avant, le contrôle est donc plus strict de ce côté. L'ANR et la
  panique Rust restent détectés.
- Vérifié : le logcat réel de l'échec ne déclenche plus le contrôle ; un plantage Java et un
  plantage natif simulés de l'app le déclenchent ; `bash -n`.
- Résultat : 12 jobs verts, dont l'émulateur ; `main` de nouveau vert.
- PR : #30, fusionnée.
- Prochain passage : B-073b (ADR 0011 étendu + presse-papiers Android), ou B-006b.

## 2026-12-15 (3) — Presse-papiers en Rust et en TypeScript (B-073a)
- Élément : B-073 (premier élément débloqué de « Maintenant » ; sert aussi la priorité n° 2).
- Départ : CI de `main` verte (12 jobs), aucune PR ouverte, PRIORITES inchangées.
- Fait : module `clipboard` (`get_string`, `set_string`) dans `naflow-modules`, avec le
  presse-papiers du téléphone simulé (`set_clipboard`, `clipboard`) et un presse-papiers
  propre au programme sur le bureau ; `clipboard.getString()` / `setString()` dans
  `@naflow/ui`, asynchrones (comme `navigator.clipboard`).
- Pas fait, et pourquoi : Android (`ClipboardManager` passe par JNI) et iOS (les
  liaisons `UIPasteboard` d'`objc2` sont `unsafe`). Toutes les crates sauf
  `naflow-web-android` interdisent `unsafe` (ADR 0011) : l'étendre demande de mettre l'ADR
  à jour, donc un passage à part (B-073b). Ces plateformes renvoient « pas disponible ».
- Vérifié : 3 tests du module, 1 du pont, 1 TSX compilé par esbuild ; `tsc` ; tests
  complets, fmt, clippy ; `naflow-modules` compile pour iOS et Android.
- Résultat : 12 jobs verts du premier coup.
- PR : #29, fusionnée.
- Prochain passage : B-073b (ADR 0011 étendu + presse-papiers Android), ou B-006b.

## 2026-12-15 (2) — CI de main rouge : tests TypeScript en concurrence sur npx
- Départ : job « Tests » rouge sur `main` (après #27). Les 3 tests TypeScript lancent
  chacun `npx --yes esbuild` en parallèle ; sur un cache npx vide, les installations se
  marchent dessus (`spawn sh ENOENT`, `TAR_ENTRY_ERROR`). La course existait depuis #25 et
  devient plus probable à chaque nouveau test.
- Reproduit en local (cache npx vidé, 3e essai sans verrou : même erreur qu'en CI).
- Fait : un verrou dans `crates/naflow-js/tests/typescript.rs` sérialise les
  compilations. Aucun test retiré.
- Vérifié : 3 exécutions à cache vide avec le verrou, aucune erreur ; fmt, clippy.
- Résultat : 12 jobs verts, `main` de nouveau vert.
- PR : #28, fusionnée.
- Prochain passage : B-006b (zone sûre iOS) ou B-073.

## 2026-12-15 — Demande de permission depuis TypeScript (B-100b) et promesses
- Élément : priorité n° 2 → B-100b.
- Départ : CI de `main` verte, aucune PR ouverte, rien de changé.
- Constat en chemin : le moteur n'exécutait jamais les tâches en attente de QuickJS. Une
  fonction `async` s'arrêtait donc à son premier `await`, et aucun `.then` ne tournait.
- Fait : `run_jobs` (`Ctx::drain_jobs`, rejets journalisés, borne de sécurité) après le
  démarrage et après chaque événement ; `__naflow.nativeAsync(nom, json, rappel)` et
  `permissions.request` côté Rust (réponse par `dispatch`, déjà sur le thread de
  l'interface) ; `permissions.request(): Promise<PermissionStatus>` dans `@naflow/ui`.
- Vérifié en local : 2 tests du pont (le test des promesses échoue sans le correctif) ;
  test TSX par esbuild (promesse tenue puis rejetée) ; `tsc` ; tests complets, fmt, clippy.
- Résultat : 12 jobs verts du premier coup (dont les tests TypeScript compilés par esbuild).
- PR : #27, fusionnée.
- Prochain passage : B-006b (zone sûre iOS) ou B-073 (haptique, presse-papiers, liens).

## 2026-12-14 — Zone sûre (B-006a)
- Élément : B-006, premier élément débloqué de « Maintenant ». Les modules de B-073 ont tous
  besoin de JNI sur Android, ce qui est plus gros. Découpé : a (API, tests, Android),
  b (iOS).
- Départ : CI de `main` verte (dépôt public depuis le 2026-12-14, PR #25 fusionnée),
  aucune PR ouverte.
- Fait : module `naflow_core::safe_area` (`Insets`, signal `insets()`, widget
  `safe_area` = `stack` avec marges réactives, `Insets::from_content_rect`) ;
  `App::set_safe_area`, `Headless::set_safe_area` ; shell Android : marges tirées de
  `content_rect()` au démarrage et à chaque redimensionnement (winit ignore l'événement
  ContentRectChanged), avec une ligne de journal ; démo enveloppée dans `safe_area` ;
  le script d'émulateur vérifie la ligne « zone sûre ».
- Vérifié en local : 3 tests headless, compilation Android, captures de la démo identiques
  au pixel près, tests complets, fmt, clippy.
- Résultat : 12 jobs verts du premier coup ; sur l'émulateur Android 14 (1080×2400), marges transmises au noyau : haut 48,8, bas 48 (pixels logiques).
- PR : #26, fusionnée.
- Prochain passage : B-006b (iOS), B-073 (modules) ou B-100b.

## 2026-12-12 (3) — Passage bloqué : GitHub Actions ne démarre plus (facturation)
- Départ : `main` vert (dernier passage réussi), PR #25 (B-100a, modules natifs depuis
  TypeScript, passage (2), vérifiée en local) ouverte.
- Constat : aucun job de CI ne démarre depuis 06:41 UTC. GitHub Actions répond « recent
  account payments have failed or your spending limit needs to be increased ». Relancé
  deux fois (12:18 et 12:33), même refus. Le dépôt est toujours privé.
- Décision : pas de nouvelle PR tant que la CI ne peut rien vérifier (fusion seulement
  si tout est vert). PR #25 laissée ouverte, avec un commentaire qui explique le blocage.
- À faire par le propriétaire : régler le paiement ou le plafond de dépenses (*Billing &
  plans*), ou passer le dépôt en public (Actions gratuites).
- Prochain passage : relancer la CI de #25, fusionner si vert, puis B-100b, B-073 ou B-006.
## 2026-12-12 (2) — Modules natifs depuis TypeScript (B-100a)
- Élément : priorité n° 2 → B-100, découpé (a : modules synchrones existants ; b :
  demande de permission asynchrone, puis chaque nouveau module de B-073).
- Départ : CI de `main` verte, aucune PR ouverte, rien de changé.
- Fait : `crates/naflow-js/src/modules.rs` (pont `__naflow.native(nom, json)` vers
  `naflow-modules`, réponses `{ok}`/`{error}`, champs en camelCase) ; dans `@naflow/ui`,
  `device`, `application`, `permissions.status` typés (types `DeviceInfo`, `AppInfo`,
  `Permission`, `PermissionStatus`), une erreur devient une exception ; guide TypeScript.
- Vérifié en local : 2 tests du pont, 1 test TSX compilé par esbuild (téléphone simulé,
  exception sur erreur), `tsc`, tests complets, fmt, clippy.
- Résultat : bloqué deux jours par la facturation de GitHub Actions (aucun job ne démarrait). Dépôt passé en public par le propriétaire le 2026-12-14, puis 12 jobs verts.
- PR : #25, fusionnée.
- Prochain passage : B-006 (safe area) ou B-073 (haptique, presse-papiers… en Rust et
  TypeScript).

## 2026-12-12 — Mesures de la couche TypeScript (B-016b)
- Élément : priorité n° 2 → B-016b (la couche TypeScript venait d'arriver, PR #22, sans
  mesure ; CLAUDE.md : « toute affirmation de performance a une mesure »).
- Départ : CI de `main` verte, aucune PR ouverte ; `main` a reçu la couche TypeScript
  (naflow-js, @naflow/ui, ADR 0012) depuis le dernier passage.
- Fait : `crates/naflow-js/examples/bench.rs`. Il compare le même écran en JS et en Rust
  (démarrage d'un compteur et d'une liste de 1 000, tap → frame) et mesure aussi le vrai
  bundle esbuild de l'exemple s'il est fourni. Section dans `docs/performance.md`, avec les
  tailles d'APK tirées des artefacts de la CI.
- Résultats : tap identique (≈ 0,01 ms) ; démarrage +0,3 ms (compteur), +2,5 ms (1 000
  éléments) ; APK +1,6 Mo. Mesure de mémoire par la mémoire résidente écartée (pas fiable
  sur ce serveur), notée à mesurer sur appareil.
- Résultat : 12 jobs verts du premier coup (#23 était une PR d'une autre session ; liens corrigés vers #24).
- PR : #24, fusionnée.
- Prochain passage : B-006 (safe area), ou B-100 (modules natifs depuis TypeScript).

## 2026-12-11 (4) — Bouton retour Android dans le noyau (B-005)
- Élément : B-005 (premier élément débloqué du backlog ; B-011b demanderait un client HTTP
  dans la CLI, choix à faire avant).
- Départ : CI de `main` verte, aucune PR ouverte, rien de changé.
- Constat : winit traduit la touche retour en `BrowserBack` et la marque comme traitée ;
  le shell l'ignorait, donc le retour ne faisait rien dans une app native.
- Fait : module `naflow_core::back` (`on_back`, pile de gestionnaires retirés avec leur
  portée, essayés du plus récent au plus ancien) ; `Event::Back`, `App::back()` (saisie
  fermée d'abord), `App::take_exit_request()` ; le shell quitte la boucle sur Android si
  personne ne traite (android-activity termine alors l'activité) ; `Headless::back()` ;
  la démo revient à l'accueil depuis un autre onglet ; script d'essai sur émulateur.
- Vérifié en local : 5 tests headless, compilation Android, fmt, clippy, tests complets.
- Résultat : 12 jobs verts du premier coup ; sur l'émulateur, la démo native démarre (rendu GPU sans plantage), reste au premier plan et la touche retour la ferme.
- PR : #21, fusionnée.
- Prochain passage : B-006 (safe area) ; B-011b quand le choix du téléchargement du
  manifeste (curl via la CLI ?) sera fait.

## 2026-12-11 (3) — Icône de l'app Android depuis naflow.toml (B-011a)
- Élément : priorité n° 1 → B-011, découpé (B-011a icône depuis `app.icone`, B-011b icône
  et nom depuis le `manifest.json` du site, B-011c icône adaptative et iOS).
- Départ : CI de `main` verte, aucune PR ouverte, rien de changé.
- Constat : `app.icone` était validé par naflow-config mais jamais appliqué à l'APK.
- Fait : naflow-config déclare `resources = ".naflow/android/res"` et
  `application.icon = "@mipmap/ic_launcher"` quand une icône est configurée ; la CLI (module
  `icon`, sans dépendance) lit l'en-tête PNG, refuse avec explication (absente, pas un PNG,
  pas carrée, moins de 48 px), copie l'icône dans le dossier de densité de sa taille, à
  chaque `sync`/`build` ; `check` l'affiche. Icône (globe) pour `examples/web-shell` ;
  étape CI `aapt dump badging` sur son APK.
- Vérifié en local : 6 nouveaux tests (config, CLI unitaires et bout en bout) ; APK de
  `examples/web-shell` → `application-icon-640:'res/mipmap-xxxhdpi-v4/ic_launcher.png'` ;
  icône regardée ; `.naflow/` ignoré par git.
- Résultat : 12 jobs verts du premier coup ; en CI, `aapt dump badging` trouve l'icône dans l'APK de `examples/web-shell`.
- PR : #20, fusionnée.
- Prochain passage : B-011b (icône et nom depuis le `manifest.json` du site pour
  `naflow web`), ou B-005/B-006.

## 2026-12-11 (2) — `naflow web <url>` : un site dans une app en une commande (B-010)
- Élément : priorité n° 1 → B-010 (premier élément débloqué du backlog après B-004).
- Départ : CI de `main` verte, aucune PR ouverte, rien de changé.
- Fait : `naflow new <nom> --web <url>` (modèle « coque web » : `naflow.toml` avec `[web]`,
  `Cargo.toml` synchronisé avec naflow-config, naflow-web et naflow-web-android, `src/lib.rs`
  avec `android_main` et 3 tests, README, workflow APK) ; `naflow web <url>` = ce projet
  (nom tiré de l'adresse, ou `--nom`) puis `build android`. Adresse validée avant toute
  écriture ; si le build échoue, le projet reste et la commande dit comment reprendre.
  Étape CI : `naflow web https://example.com/` puis vérification de l'APK (dex intègre).
- Vérifié en local : 6 nouveaux tests CLI (analyse, nom tiré de l'adresse, fichiers du
  modèle, dépendances locales, http refusé, bout en bout sur machine simulée) ; vraie
  commande `naflow web https://www.ma-boulangerie.fr/ --debug --architecture x86_64` →
  APK, `verifier-apk-coque-web.sh` OK ; `cargo test` du projet créé : 3 tests verts.
- Résultat : 12 jobs verts du premier coup (dont l'étape `naflow web https://example.com/` → APK vérifié).
- PR : #19, fusionnée.
- Prochain passage : B-011 (icônes et nom depuis le `manifest.json` du site), ou B-005/B-006.

## 2026-12-11 — Écran de lancement aux couleurs de l'app (B-004f)
- Élément : priorité n° 1 → B-004f, dernier morceau de la coque web Android (B-004).
- Départ : CI de `main` verte, aucune PR ouverte, rien de changé.
- Fait : `Color::to_argb()` et `AppConfig::launch_background()` (naflow-config) ;
  `ShellOptions { background_argb }`, `run_with`/`start_with` (naflow-web-android) ; en Java,
  fenêtre (`ColorDrawable`) et WebView (`setBackgroundColor`) peintes avant le premier rendu,
  couleur réappliquée aux instances suivantes ; les deux exemples lisent la couleur dans
  `naflow.toml` ; l'app d'essai a un fond `#1E3A5F` et le script d'essai lit un pixel de
  l'écran (capture brute) pour le vérifier.
- Vérifié en local : tests (conversion ARGB, réinterprétation signée pour Java, couleur lue
  dans naflow.toml, appels Java présents), fmt, clippy hôte et Android, APK des deux
  exemples, lecteur de pixel et comparateur testés sur une fausse capture. L'affichage réel
  ne se vérifie qu'en CI (émulateur).
- Résultat : 12 jobs verts du premier coup ; sur émulateur, pixel lu `#1E3A5F` = couleur attendue.
- PR : #18, fusionnée. **B-004 (coque web Android) est terminé.**
- Prochain passage : B-004 terminé. Suite des priorités : B-010 (`naflow web <url>` : la
  coque d'un site en une commande), ou B-005/B-006 (retour et safe area dans le noyau).

## 2026-12-10 (4) — Essai complet de la coque sur émulateur (B-004g)
- Élément : priorité n° 1 → B-004g.
- Départ : CI de `main` verte, aucune PR ouverte, rien de changé.
- Fait : app d'essai `examples/web-shell-essai` (http local vers `10.0.2.2:8765`, seul cas
  où le http est permis ; x86_64 seulement) et son site de test (`site/` : accueil, page 2,
  lien vers une autre origine) ; serveur `python3 -m http.server` dans le job ; script
  d'essai réécrit : accueil affiché, lien du périmètre → page 2, retour → accueil sans
  quitter l'app, lien extérieur non chargé dans l'app, Accueil puis relance → même pid,
  journaux propres, retour final qui ferme l'app ; captures de chaque étape.
- Vérifié en local : tests de l'app d'essai (décisions de navigation des liens du site),
  APK construit avec `usesCleartextTraffic`, dex vérifié, serveur de test servi, extraction
  des éléments d'écran testée sur un XML fabriqué ; tests, fmt, clippy du workspace verts.
  Le scénario lui-même ne tourne qu'en CI (pas de KVM ici).
- **Défaut réel trouvé par l'essai** (1er passage CI) : après le lien extérieur, la relance
  de l'app crée une nouvelle instance de l'activité dans le même processus → `android_main`
  rappelé → « coque web : la coque web est déjà lancée » → écran noir. Même cas sur un vrai
  téléphone : quitter par le bouton retour puis rouvrir. Correction (tentative 1/2) :
  configuration remplaçable (`RwLock`), classe Java chargée une fois et réutilisée,
  `pause`/`resume`/`destroy` rattachés à leur activité, ancienne WebView fermée ; toujours
  deux blocs `unsafe` (activité factorisée dans `with_activity`). Scénario ajouté à
  l'essai : fermer par retour puis rouvrir → la page doit réapparaître.
- 2e passage CI : relance OK ; nouveau cas, avec deux instances empilées le retour ferme
  la plus récente et réaffiche l'ancienne… sans WebView (écran noir). Correction
  (tentative 2/2) : une instance revenue au premier plan sans WebView la retrouve
  (`resume` → `show` avec l'URL de départ) ; l'essai accepte plusieurs retours pour
  fermer une pile d'instances, en exigeant la page à chaque étape.
- Résultat : **12 jobs verts**. Sur Android 14, tout le scénario passe : accueil, page 2
  dans l'app, retour dans l'historique, lien extérieur confié au navigateur du système,
  arrière-plan puis reprise dans le même processus, journaux propres, pile de trois
  instances refermée par retours successifs (chacune réaffichant la page), réouverture
  après fermeture avec la page affichée.
- PR : #17, fusionnée.
- Prochain passage : B-004f (écran de lancement aux couleurs du site).

## 2026-12-10 (3) — Reprise de #16 : émulateur sur l'image AOSP
- Élément : réparer d'abord → PR #16 (B-004e), laissée ouverte au passage précédent.
- Départ : CI de `main` verte ; #16 sans commentaire du propriétaire.
- Fait : image `default` (AOSP, sans services Google) au lieu de `google_apis`, qui saturait
  l'émulateur ; 30 s de pause après le démarrage pour que le système se calme.
- Vérifié : **12 jobs CI verts, dont « Coque web sur émulateur »** : sur Android 14,
  l'APK s'installe, la WebView affiche la page (« Example Domain » lu par uiautomator),
  aucun plantage/ANR/erreur de la coque, le bouton retour ferme l'app. Capture regardée :
  page en plein écran sous la barre d'état. Première preuve que la coque marche sur Android.
- Découvert : B-004g (page de test du projet au lieu d'`example.com`, qui demande à ne pas
  servir aux tests ; vérifier aussi lien externe, retour dans l'historique, pause/reprise).
- PR : #16, fusionnée.
- Prochain passage : B-004f (écran de lancement aux couleurs du site) ou B-004g.

## 2026-12-10 (2) — Coque web lancée sur un émulateur Android en CI (B-004e)
- Élément : priorité n° 1 → B-004e (aucune preuve n'existait encore que la coque fonctionne).
- Départ : CI de `main` verte, aucune PR ouverte, rien de changé depuis le passage précédent.
- Fait : job CI « Coque web sur émulateur (Android 14) » : KVM, `sdkmanager` +
  `avdmanager` + `emulator` (outils officiels du SDK, aucune action tierce à épingler),
  image `google_apis` x86_64 ; `scripts/essai-emulateur-coque-web.sh` (installation,
  démarrage, WebView et texte « Example Domain » lus par uiautomator, journaux sans
  FATAL EXCEPTION / ANR / « coque web : », bouton retour qui ferme l'app) ; artefacts
  (capture, ui.xml, logcat). `examples/web-shell` construit aussi pour x86_64.
- Vérifié en local : APK arm64 + x86_64, dex vérifié dans les deux bibliothèques ; YAML et
  scripts valides (`bash -n`, boucle d'attente testée avec un faux adb).
- Résultats en CI (3 essais, dont 2 corrections, la limite) :
  1. l'émulateur ne répond pas en 10 min et rien n'est publié → démarrage déplacé dans
     `scripts/demarrer-emulateur.sh` (accélération vérifiée, journal publié) ; au passage,
     avertissement de dépréciation de la macro `native_method!` (jni 0.22) sous rustc 1.100
     neutralisé ;
  2. KVM utilisable, mais « Unknown AVD name » : avdmanager écrit ailleurs → `ANDROID_AVD_HOME`
     fixé ;
  3. **l'émulateur démarre, l'app s'installe et démarre** (affichée en 3,5 s), **la WebView
     est créée** (processus de rendu `SandboxedProcessService`, rendu GL dans les journaux),
     aucun plantage de la coque ; mais l'image `google_apis` est saturée juste après le
     démarrage (« System UI isn't responding », ANR des services Google), le texte n'est pas
     lu à temps et Android tue l'app au bout de 2 min parce qu'elle « dépend du fournisseur
     de polices de Google Play services, en train de mourir ».
- PR : #16, **laissée ouverte** (limite de 2 corrections atteinte) : job « Coque web sur
  émulateur » rouge pour une raison d'environnement, pas de la coque.
- Prochain passage : passer l'émulateur sur l'image `default` (AOSP, sans services Google,
  plus légère) et laisser le système se calmer après le démarrage, puis fusionner #16 si le
  job est vert ; ensuite B-004f (écran de lancement).

## 2026-12-10 — Coque web : sa propre fenêtre, bouton retour, cycle de vie (B-004c)
- Élément : priorité n° 1 → B-004c (l'écran de lancement est séparé en B-004f).
- Départ : CI de `main` verte, aucune PR ouverte, rien de changé depuis le passage précédent.
- Découvert en préparant le bouton retour : **défaut probable de B-004b**. La WebView était
  posée par `setContentView` dans la fenêtre de la `NativeActivity` ; or celle-ci s'approprie
  la surface (`Window.takeSurface` : « la hiérarchie de vues ne dessine plus ») et la file
  d'entrées (`takeInputQueue`) : écran noir et toucher inopérant attendus. Et la boucle Rust
  ne rendait jamais les entrées natives : risque d'ANR. Non observé (pas d'appareil), déduit
  de la documentation Android et du code d'`android-activity`.
- Fait : WebView dans un Dialog plein écran (sa propre fenêtre, sa propre surface, ses
  propres entrées) ; bouton retour (historique, puis `finish()`) ; `pause`/`resume`/`destroy`
  transmis par Rust (`Lifecycle`) ; entrées natives rendues comme non traitées ; tests :
  méthodes Java du cycle de vie, WebView jamais posée dans la fenêtre native, retour branché.
- Vérifié : tests du workspace, fmt, clippy (hôte et Android) sans avertissement ; APK
  construit, `scripts/verifier-apk-coque-web.sh` vert, `dexdump` liste les nouvelles méthodes.
  **Toujours rien de lancé sur appareil** : B-004e (émulateur en CI) devient le plus utile.
- PR : #15, fusionnée (11 jobs CI verts).
- Prochain passage : B-004e (émulateur en CI, capture) pour enfin observer la coque, puis B-004f.

## 2026-12-09 (3) — Coque web en CI : APK de l'exemple et dex vérifié (B-004d)
- Élément : priorité n° 1 → B-004d (le plus petit élément débloqué de la coque).
- Départ : CI de `main` verte, aucune PR ouverte, aucune modification depuis le passage précédent.
- Fait : `scripts/verifier-apk-coque-web.sh` (bibliothèque native présente, dex embarqué,
  taille et Adler-32 de l'en-tête corrects, classe `WebShell` et `decide` présentes,
  permission `INTERNET`) ; job CI « APK Android » : `naflow sync --verifier` et
  `naflow build android` sur `examples/web-shell`, vérification, APK en artefact.
- Vérifié : le script accepte l'APK réel (dex de 3 388 octets) et refuse deux APK
  fabriqués : sans dex, et avec un dex corrompu (1 octet modifié) ; YAML valide ;
  `sync --verifier` vert. CI : voir la PR.
- PR : #14, fusionnée (11 jobs verts ; sur le runner GitHub, le dex de la coque a bien été compilé et vérifié, APK `naflow-web-shell` publié en artefact).
- Prochain passage : B-004c (bouton retour, écran de lancement, pause/reprise de la WebView).

## 2026-12-09 (2) — Coque web, étape 2 : WebView Android (`naflow-web-android`)
- Élément : priorité n° 1 (web → mobile) → B-004b.
- Départ : CI de `main` verte (11 jobs), aucune PR ouverte. Beaucoup de travail fusionné
  entre-temps par d'autres sessions (CLI `naflow`, `naflow.toml`, modules, sécurité, action
  GitHub, B-001, B-002) ; consignes relues (fmt/clippy, cargo-deny, priorités 5 à 8).
- Fait : ADR 0011 (classe Java ~80 lignes compilée en dex au build par `javac` + `d8`, sans
  Gradle, chargée par `InMemoryDexClassLoader` ; JNI confiné à une crate, deux blocs
  `unsafe` justifiés) ; crate `naflow-web-android` (`run`, `start`) : WebView plein écran,
  réglages sûrs (pas de fichiers, pas de content providers, pas de contenu mixte), chaque
  navigation décidée par `WebShell::decide`, liens externes par Intent `ACTION_VIEW`,
  **échec fermé** (code 0 = refus si Rust échoue ou panique) ; exemple `examples/web-shell`
  dont l'URL vient de `naflow.toml`.
- Vérifié : `cargo test --workspace --release`, `cargo fmt`, `clippy -D warnings` (hôte et
  `aarch64-linux-android`) sans avertissement ; tests de cohérence des codes et signatures
  Rust ↔ Java ; APK construit par `naflow build android` (1 Mo) : `android_main` exporté,
  dex extrait du `.so` relu par `dexdump`, permission `INTERNET`. **Pas lancé sur appareil
  ni émulateur** (pas de KVM ici) : dit dans verification.md.
- PR : #13, fusionnée (11 jobs CI verts, dont Sécurité/cargo-deny et Qualité).
- Découvert : B-004e (émulateur en CI) ; B-004c réduit (les liens externes sont faits).
- Prochain passage : B-004d (APK de l'exemple en CI), puis B-004c (retour, écran de lancement).

## 2026-12-09 — Coque web, étape 1 : politique de navigation (`naflow-web`)
- Élément : priorité n° 1 du propriétaire (web → mobile) → B-004, trop gros pour un passage :
  découpé en B-004a (livré), B-004b (WebView Android + ADR), B-004c (retour, liens externes,
  écran de lancement), B-004d (exemple + APK en CI).
- Fait : crate `naflow-web` : `WebShell` (URL de départ, périmètre selon la règle « within
  scope » du Web App Manifest, périmètre par défaut = dossier de l'URL de départ) et
  `WebShell::decide` → `InApp` / `External` / `Blocked`. Écrite une fois en Rust, elle
  servira aux coques Android et iOS.
- Vérifié : `cargo test --workspace --release` vert, zéro avertissement (7 tests + 1 doctest
  nouveaux, dont les pièges `https://site@pirate.fr`, sous-domaines, ports, `javascript:`
  en majuscules) ; `cargo check` Android ARM64 et iOS.
- CI de `main` verte au départ. PR #2 (`claude/doc-session-agent`, ouverte par le
  propriétaire, pas une branche `auto/*`) laissée telle quelle.
- PR : #3, fusionnée (CI verte sur les 9 jobs). La fusion automatique avait d'abord été refusée par les permissions de la session ; le propriétaire a autorisé l'agent à fusionner et pousser seul.
- Prochain passage : B-004b (WebView Android depuis la NativeActivity, ADR sur l'approche).
  B-001 (fmt/clippy en CI) reste en tête des éléments « qualité » non liés aux priorités.

## 2026-12-09 — Mise en place de l'agent
- Élément : demande du propriétaire (« un agent qui améliore le projet en continu, en autonomie »).
- Fait : `CLAUDE.md`, `docs/agent/` (README, PRIORITES, BACKLOG, JOURNAL), RFC 0004
  (couche TypeScript, noyau Rust), ADR 0010, `scripts/install-deps-linux.sh` (SDK/NDK Android, cargo-apk,
  Vulkan logiciel ; testé de zéro : SDK + NDK installés en 29 s, APK construit avec), tâche planifiée.
- Vérifié : CI verte sur `main` (tests, 3 cibles Android, 2 cibles iOS, Windows, MSRV, APK).
- Prochain passage : commencer par le haut du backlog (B-001).
