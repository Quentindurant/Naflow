# @naflow/bridge

Les fonctions du téléphone depuis un site web : retour haptique, liens, presse-papiers,
écran allumé, infos de l'appareil et de l'app.

- **Dans une app Naflow** (coque web : `naflow web`, `naflow init`), les appels passent par
  le pont `window.naflow`. Chaque message est vérifié en Rust : origine, taille, forme et
  liste blanche ([guide](../../docs/guide/modules.md#depuis-un-site--windownaflow)).
- **Dans un navigateur**, chaque fonction a un repli sans erreur : `navigator.vibrate`,
  Screen Wake Lock, `navigator.clipboard`, `window.open`, ou rien. Le même code marche
  partout, et le site ne casse pas.
- **Rendu serveur** (Next.js) : aucun accès à `window` au chargement du module.
- **Dans une app native** (TypeScript rendu par le noyau, `naflow new --typescript`,
  `naflow init --natif`) : `@naflow/bridge` pointe vers un adaptateur de `@naflow/ui`
  (`.naflow/ui/bridge.ts`), avec la même API et les mêmes types. Le code du site qui
  l'importe passe tel quel : `isNaflow()` vaut `true`, tout reste asynchrone, et `call`
  connaît les méthodes du tableau ci-dessous (sinon, erreur `unknown_method`).

```ts
import { haptics, isNaflow, linking, device } from "@naflow/bridge";

await haptics.impact("light");                 // vibre dans l'app ; navigateur : si possible
await linking.openURL("https://maps.example/"); // javascript:, data:, file: refusés partout
if (isNaflow()) console.log((await device.info()).platform); // « android » ; « web » sinon
```

| Fonction | Dans l'app | Dans un navigateur |
|---|---|---|
| `isNaflow()` | `true` (repère « Naflow » du user-agent, avant même le pont) | `false` |
| `ready()` | `true` quand le pont est branché | `false` tout de suite |
| `device.info()`, `application.info()` | infos du téléphone et de l'app | `platform: "web"`, champs `null` |
| `haptics.impact/notification/selection` | vibration (`[modules] haptics = true`) | `navigator.vibrate` s'il existe |
| `keepAwake.activate/deactivate` | écran allumé | Screen Wake Lock s'il existe |
| `clipboard.setString` | presse-papiers du téléphone | `navigator.clipboard.writeText` |
| `linking.openURL`, `getInitialURL` | app du système ; lien de lancement | `window.open` ; `null` |
| `permissions.status/request` | état ; demande du système, réponse de l'utilisateur (`"granted"`, `"denied"`, `"deniedForever"`). À ouvrir dans `[web] pont`, avec le module (`camera = { raison = "…" }`) | API Permissions si elle existe (`request` ne fait que lire l'état), sinon `"undetermined"` |

En cas de refus, l'erreur a un `code` : `origin`, `too_large`, `invalid`,
`unknown_method`, `not_allowed`, `not_declared` (permission dont le module n'est pas déclaré dans `naflow.toml`) ou `failed`. Pas encore publié sur npm : dans un dépôt,
`"@naflow/bridge": "file:chemin/vers/packages/naflow-bridge"` (voir `examples/next-nest`).
