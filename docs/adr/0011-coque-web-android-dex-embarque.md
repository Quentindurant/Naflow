# ADR 0011 — Coque web Android : une classe Java compilée en dex embarqué, et du JNI confiné

| Statut | Date |
|---|---|
| Acceptée, amendée (crate `naflow-android`) | 2026-12-09, amendements des 2026-12-16 et 2026-12-17 |

## Contexte
La coque web ([RFC 0002](../rfc/0002-site-web-vers-app.md), backlog B-004) doit afficher un
site dans une **WebView Android**. Or :
- la WebView n'existe qu'en Java et doit être créée sur le **thread UI** ;
- une app Naflow tourne dans une `NativeActivity` sans aucune ligne de Java ni Gradle
  ([ADR 0006](0006-winit-nativeactivity.md)), et ce choix fait la simplicité du build ;
- les callbacks de la WebView (`shouldOverrideUrlLoading`) sont des méthodes Java à
  **redéfinir dans une sous-classe** de `WebViewClient`, ce que JNI ne sait pas faire seul ;
- la politique de navigation est déjà écrite et testée en Rust (`naflow_web::WebShell::decide`) ;
- toutes les crates de Naflow ont `#![forbid(unsafe_code)]` ([SECURITY.md](../../SECURITY.md)),
  et tout appel JNI vers un objet fourni par le système passe par du code `unsafe`.

Trois options étaient ouvertes : JNI pur, petite classe Java compilée sans Gradle, `wry`.

## Décision
1. **Une petite classe Java** (`crates/naflow-web-android/java/dev/naflow/web/WebShell.java`,
   ~80 lignes) crée la WebView sur le thread UI, la règle sûrement (pas d'accès aux fichiers
   ni aux content providers, pas de contenu mixte) et délègue **chaque** décision de
   navigation à une méthode native `decide`. Elle ne contient aucune règle métier.
2. Elle est compilée **au build, sans Gradle** : `build.rs` lance `javac` puis `d8` (outils
   du SDK Android déjà requis par `cargo-apk`). Le dex (≈ 3 Ko) est embarqué dans la
   bibliothèque Rust (`include_bytes!`) puis chargé en mémoire par
   `dalvik.system.InMemoryDexClassLoader` (Android 8, API 26 : le `sdk_min` par défaut).
   Aucun binaire n'est versionné dans le dépôt : seul le source Java l'est.
3. `decide` est implémentée en Rust et enregistrée par `RegisterNatives`. Les codes sont
   choisis pour **échouer fermé** : une erreur ou une panique côté Rust fait renvoyer 0
   par JNI, et 0 signifie « refusé ».
4. Le JNI est **confiné à une seule crate** (une deuxième s'y ajoute : voir l'amendement), `naflow-web-android`, qui remplace
   `forbid(unsafe_code)` par `deny(unsafe_code)` et n'autorise que **deux** blocs `unsafe`,
   chacun avec son commentaire `SAFETY` : la lecture de la référence de l'activité fournie
   par `android-activity`, et `RegisterNatives` (méthode construite par `native_method!`,
   dont la signature est vérifiée à la compilation). Toutes les autres crates gardent
   `forbid(unsafe_code)`.
5. La crate utilise la même version de `jni` qu'`android-activity` (déjà dans l'arbre via
   winit) : aucune nouvelle dépendance transitive.

## Conséquences
- ➕ Pas de Gradle, pas de projet Android à maintenir : l'APK reste construit par
  `naflow build android` (`cargo-apk`), en une commande.
- ➕ La règle de navigation reste unique, en Rust, et testée sur le PC.
- ➕ Le même mécanisme (classe Java minimale + dex embarqué) servira aux autres API
  Android réservées à Java : notifications, partage, permissions (`onRequestPermissionsResult`).
- ➖ Il faut un JDK (`javac`) en plus du SDK pour construire une app qui utilise la coque.
  Sans eux, la compilation passe (la cible Android se vérifie sans SDK en CI) mais la
  coque journalise au lancement que sa classe Java est absente.
- ➖ Du code `unsafe` existe désormais dans Naflow ; il est limité, justifié, et toute
  extension demande de mettre à jour cet ADR et [SECURITY.md](../../SECURITY.md).
- ➖ Rien n'est encore vérifié sur un appareil (voir [verification.md](../verification.md)).

## Amendement du 2026-12-16 : `naflow-android`, le JNI des modules natifs (B-073b)
Les modules natifs (`naflow-modules`) ont besoin d'API Android réservées à Java, à
commencer par le presse-papiers (`ClipboardManager`). Plutôt que de lever le
`forbid(unsafe_code)` de `naflow-modules`, le JNI des modules est confiné dans une
**deuxième** crate, `naflow-android` :
- `deny(unsafe_code)` et **un seul** bloc `unsafe`, avec son commentaire `SAFETY` : la
  lecture de la référence globale de l'`Application` qu'`android-activity` publie dans
  `ndk_context`. Elle est créée une fois par processus et jamais libérée, donc valide
  pour toute la vie du processus, et seulement empruntée le temps d'un appel ;
- aucune nouvelle dépendance : `jni` 0.22 et `ndk-context` 0.1 sont déjà dans l'arbre
  (via `android-activity`) ;
- les appels Java eux-mêmes passent par l'API sûre de `jni` ; une exception Java est
  journalisée, effacée et devient une erreur Rust ;
- vérifié sur le vrai Android : l'app `examples/essai-modules` écrit puis relit le
  presse-papiers sur l'émulateur de la CI, à chaque push.

Les crates qui contiennent du code `unsafe` sont donc **deux** : `naflow-web-android`
(deux blocs) et `naflow-android` (un bloc). Toutes les autres gardent `forbid(unsafe_code)`.
Les prochains modules Android (vibreur, liens, écran allumé…) ajoutent leurs appels JNI
dans `naflow-android` **sans nouveau bloc `unsafe`** ; en ajouter un demande d'amender cet
ADR et [SECURITY.md](../../SECURITY.md).

## Amendement du 2026-12-17 : fenêtre de l'activité dans `naflow-android` (B-073f2)
Garder l'écran allumé demande `Window.addFlags(FLAG_KEEP_SCREEN_ON)` **sur le thread UI
Java** : Android refuse qu'un autre thread modifie une fenêtre affichée.
- L'API sûre d'`android-activity` (`AndroidApp::set_window_flags`) **est écartée** : elle
  prend le verrou d'écriture de l'app, que `poll_events` garde en lecture pendant
  l'attente et pendant tous les rappels de winit. Elle se bloque donc toujours, et
  l'émulateur de la CI l'a montré (PR #35).
- `naflow-android` reçoit à son tour une **petite classe Java** (`java/dev/naflow/android/Fenetre.java`),
  compilée en dex au build et chargée en mémoire, comme la coque web. Elle ne fait que
  `runOnUiThread` puis `addFlags`/`clearFlags`, sans aucune règle métier.
- Il faut pour cela la référence de l'**activité** : `naflow-shell` confie l'`AndroidApp`
  à `naflow-android` au démarrage, et un **deuxième** bloc `unsafe` emprunte la référence
  globale renvoyée par `activity_as_ptr`. C'est le même emprunt, avec la même
  justification, que dans `naflow-web-android`.

Les crates avec du code `unsafe` restent deux : `naflow-web-android` (deux blocs) et
`naflow-android` (**deux** blocs : l'`Application` et l'activité).

## Alternatives écartées
- **JNI pur (sans Java)** : impossible de redéfinir `shouldOverrideUrlLoading` ni de créer
  un `Runnable` pour le thread UI sans une classe Java ; les contournements (proxies
  dynamiques) demandent eux aussi une classe Java.
- **`wry`** (WebView de Tauri) : génère et compile du Kotlin via un projet Gradle, ce qui
  contredit l'ADR 0006 ; et sa politique de navigation n'est pas la nôtre.
- **Activity Java/Kotlin générée par la CLI** : réintroduit Gradle ou `aapt2` + gestion des
  ressources ; la `NativeActivity` reste suffisante pour une coque.
- **Dex versionné dans le dépôt** : un binaire opaque dans le dépôt est un risque pour la
  chaîne d'approvisionnement ; il est reconstruit à chaque build depuis son source.
