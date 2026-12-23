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
  retrouve quand celle-ci se referme. Si le focus n'est pas perdu dans les 3 s, Android a
  répondu sans rien afficher (refus définitif).
- **Réponse** : l'état réel est alors relu (`checkSelfPermission`,
  `shouldShowRequestPermissionRationale`), puis traduit :
  - accordée : `Granted` ;
  - explication attendue : `Denied` ;
  - sinon, **après une demande** : `DeniedForever`.
- Le résultat revient sur le thread de l'interface par la file de l'ADR 0014. Le messager
  est pris au moment de l'appel.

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
