# ADR 0014 — File du thread de l'interface : revenir sur l'interface depuis un autre thread

| Statut | Date |
|---|---|
| Acceptée | 2026-12-22 |

## Contexte
L'arbre de widgets, les signaux et le moteur JavaScript (`naflow-js`) appartiennent au
**thread de l'interface** : ils sont locaux à ce thread et ne se partagent pas. Certaines
réponses arrivent pourtant d'ailleurs :
- **Demande de permission sur Android (B-098b)** : le résultat parvient sur le thread
  principal **Java**, qui n'est pas le thread de `android_main` où tourne l'interface ;
- plus tard : requêtes réseau, position, capteurs.

Le contrat de `naflow_modules::permissions::request` (« `done` est appelé sur le thread de
l'interface ») n'avait aucun moyen d'être tenu. Une réponse appelée depuis le mauvais thread
serait même perdue en silence : le moteur JavaScript, cherché dans un `thread_local`, n'y
existe pas. Aucun mécanisme ne permettait non plus de réveiller la boucle d'événements
(winit attend en `ControlFlow::Wait`).

## Décision
- **`naflow_core::ui`** : une file de tâches (`Box<dyn FnOnce() + Send>`) **par thread
  d'interface**. On prend `ui::handle()` sur le thread de l'interface ; la poignée
  (`UiHandle`, `Send + Sync`) est donnée au code qui répondra d'ailleurs, qui appelle
  `post(tâche)`.
- Les tâches s'exécutent **au début de `App::frame`**, avant le layout. Leurs changements
  de signaux sont donc dans la frame qui suit, sur le bon thread, hors de tout emprunt de
  l'arbre. `App::needs_frame` est vrai tant qu'une tâche attend.
- **Réveil** : `naflow-shell` installe (`ui::set_waker`) un réveil qui envoie un
  événement utilisateur à winit (`EventLoopProxy`). Le `user_event` demande une frame.
- **Modules natifs** : `naflow-modules` ne dépend pas du noyau. Il expose un point
  d'accroche, `naflow_modules::ui::{set_poster, poster}`, et la crate `naflow` le branche
  sur la file du noyau (`connect_modules_to_ui`, appelée par `run`, `run_android` et
  `Headless::new`). Un backend prend `poster()` sur le thread de l'interface au moment de
  l'appel, puis s'en sert depuis le thread qui reçoit la réponse.
- Une file par thread, et non une file globale : les tests headless tournent chacun sur
  leur thread, avec leur arbre, et ne doivent pas s'échanger leurs tâches.

## Conséquences
- `permissions::request` sur Android (B-098b2) peut tenir son contrat. Les modules
  asynchrones à venir (réseau, position) auront le même chemin.
- Coût par frame : la prise d'un verrou non disputé pour vider la file.
- Testé sans téléphone :
  - 3 tests de `naflow_core::ui` (ordre, thread d'exécution, réveil, file par thread) ;
  - un test headless de bout en bout : une tâche postée depuis un autre thread change le
    texte à la frame suivante. Il échoue si la file n'est pas vidée par `App::frame`.
- Une tâche postée pendant que l'activité Android est en pause attend la frame suivante,
  donc le retour au premier plan. C'est le comportement voulu : l'interface n'est pas
  dessinée en arrière-plan.

## Suite prévue : la demande de permission sur Android (B-098b2)
> Note du 2026-12-23 : la piste du `Fragment` a été écartée. Voir
> [ADR 0015](0015-demande-de-permission-android.md) (focus de la fenêtre, sans `unsafe`).

`NativeActivity` ne reçoit pas `onRequestPermissionsResult`, et cargo-apk 0.10 ne déclare
qu'une seule activité. La piste est un `android.app.Fragment` Java **sans interface**,
ajouté à l'activité, qui appelle `requestPermissions` et reçoit sa réponse : l'activité la
lui transmet d'elle-même, sans rien changer au manifeste. La réponse revient en Rust par
une méthode native. Enregistrer cette méthode demande un nouveau bloc `unsafe` dans
`naflow-android` (comme `register_native_methods` dans `naflow-web-android`), donc un
amendement de l'[ADR 0011](0011-coque-web-android-dex-embarque.md) et de SECURITY.md.

## Alternatives écartées
- **Appeler la réponse depuis le thread qui la reçoit** : elle toucherait des signaux et un
  moteur JavaScript qui n'existent pas sur ce thread (perte silencieuse ou panique).
- **Sonder l'état à chaque frame** (`checkSelfPermission` au retour au premier plan) :
  la fenêtre d'Android ne dit pas quand elle se ferme, et le sondage ne sert pas aux
  autres réponses asynchrones.
- **File globale au processus** : les tests headless parallèles exécuteraient les tâches
  d'un autre test, sur le mauvais arbre.
