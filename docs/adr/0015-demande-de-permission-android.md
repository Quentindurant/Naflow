# ADR 0015 — Demande de permission sur Android : `requestPermissions` et focus de la fenêtre

| Statut | Date |
|---|---|
| Acceptée | 2026-12-23 |

## Contexte
`permissions::request` doit afficher la fenêtre du système, puis rendre la réponse de
l'utilisateur. Sur Android, la réponse arrive dans `Activity.onRequestPermissionsResult`.
Deux contraintes s'y opposent :
- `NativeActivity`, l'activité des apps Naflow, ne redéfinit pas `onRequestPermissionsResult` ;
- cargo-apk 0.10 ne déclare qu'**une** activité dans le manifeste, ce qui exclut une petite
  activité Java dédiée.

L'[ADR 0014](0014-file-du-thread-de-l-interface.md) envisageait un `android.app.Fragment`
sans interface : l'activité transmet d'elle-même au fragment la réponse de sa demande.

## Décision
- **Demande** : une petite classe Java du dex de `naflow-android` (`Permissions.demander`)
  appelle `Activity.requestPermissions` sur le thread UI. Elle ne contient aucune règle.
- **Fin de la demande** : un thread d'arrière-plan suit le **focus de la fenêtre** de l'app
  (`Activity.hasWindowFocus`). Elle le perd quand la fenêtre du système s'affiche, et le
  retrouve quand celle-ci se referme. Ce suivi est une fonction pure de `naflow-android`
  (`suivi`), testée sans téléphone.
- **Réponse** : l'état réel est alors relu (`checkSelfPermission`,
  `shouldShowRequestPermissionRationale`), puis traduit :
  - accordée : `Granted` ;
  - explication attendue : `Denied` ;
  - sinon, **si la fenêtre a été vue** : `DeniedForever`.
- Le résultat revient sur le thread de l'interface par la file de l'ADR 0014. Le messager
  est pris au moment de l'appel.

## Amendement du 2026-12-23 : téléphones lents (B-098d)
Le premier suivi concluait au refus définitif si la fenêtre n'avait pas pris le focus en
3 s. Sur un téléphone lent ou chargé, elle peut arriver plus tard : la **première**
demande aurait rendu `DeniedForever` à tort (signalé par la session parente).
- Le délai d'apparition passe à **10 s**. Une fenêtre qui prend le focus dans ce délai,
  même tard, est suivie jusqu'à la réponse.
- **Sans fenêtre** dans ce délai, rien n'est conclu : l'état relu donne `Undetermined` ou
  `Denied`, jamais `DeniedForever`.
- En échange, une permission déjà refusée définitivement répond au bout de 10 s, et sans
  le dire. Savoir qu'elle a déjà été demandée (B-098c) permettra de conclure vite et juste.

## Amendement du 2026-12-24 : refus gardé d'une session à l'autre (B-098c)
Un repère « déjà refusée » est gardé par permission dans les préférences de l'app
(`SharedPreferences` `dev.naflow.permissions`, lu et écrit par JNI) :
- **posé** quand une demande ou un état donne `Denied` ou `DeniedForever` ;
- **effacé** quand la permission est vue accordée. Si l'utilisateur la retire ensuite dans
  les réglages, la fenêtre pourra s'afficher de nouveau : elle n'est pas « refusée
  définitivement ».

Avec ce repère :
- `status` d'une permission non accordée, sans explication attendue et déjà refusée rend
  `DeniedForever` (avant : `Undetermined`) ;
- `request` d'une permission déjà refusée garde un délai d'apparition court (3 s). Sans
  fenêtre, c'est le refus définitif connu : `DeniedForever` en 3 s au lieu de
  `Undetermined` en 10 s. Sans repère (première demande), rien ne change : 10 s et aucune
  conclusion (B-098d).

## Amendement du 2026-12-24 : fenêtre fermée sans choix (B-098e)
Si l'utilisateur ferme la fenêtre sans choisir (retour, toucher à côté), Android ne compte
pas de refus et la fenêtre reviendra à la demande suivante. Pourtant l'état relu est le
même qu'après un refus définitif : non accordée, sans explication attendue. Signalé par la
session parente. Correction :
- **Un premier vrai refus laisse toujours une explication attendue** (`Denied`), sur toutes
  les versions d'Android, et pose le repère de B-098c.
- Donc, fenêtre vue ou non, « non accordée, sans explication » n'est `DeniedForever` que
  si la permission a **déjà été refusée**. Sinon, c'est `Undetermined`, sans repère.
- Limite : un premier refus fait avant B-098c (sans repère) suivi d'un second refus rend
  `Undetermined` au lieu de `DeniedForever`.

## Conséquences
- Aucun nouveau bloc `unsafe` et aucune méthode native : pas d'amendement de
  l'[ADR 0011](0011-coque-web-android-dex-embarque.md), contrairement à ce que l'ADR 0014
  prévoyait. `naflow-android` garde ses deux blocs.
- La réponse est l'**état relu**, pas le message de la fenêtre. C'est la vérité au moment
  où l'app reprend la main, même si l'utilisateur est passé par les réglages entre-temps.
- La même fin de demande serait vue si l'app perdait le focus pour une autre raison
  (volet de notifications tiré pendant la demande). L'état relu reste juste, mais il peut
  arriver un peu plus tard.
- Vérifié sur l'émulateur Android 14 de la CI, à chaque push : l'app d'essai demande la
  caméra depuis le thread de l'interface, la CI touche « Pendant l'utilisation de l'app »,
  et la réponse `Granted` revient sur le thread de l'interface.
- Limite : `status` ne sait pas encore dire `DeniedForever` d'une permission refusée lors
  d'une session précédente. Il faudra garder la trace des demandes faites (B-098c).

## Alternatives écartées
- **`Fragment` Java sans interface** : si Android tue le processus pendant la demande puis
  recrée l'activité, il réinstancie les fragments sauvegardés avec le chargeur de classes
  de l'app. Ce chargeur ne connaît pas le dex chargé en mémoire : l'app planterait. Il
  fallait de plus une méthode native, donc un troisième bloc `unsafe`.
- **Activité Java dédiée** : impossible à déclarer avec cargo-apk 0.10.
- **Passer à `GameActivity`** : change l'activité de toutes les apps et la coque web, pour
  un seul besoin.
