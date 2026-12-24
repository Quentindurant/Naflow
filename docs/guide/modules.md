# Les modules natifs (`naflow::modules`)

Les fonctionnalités du téléphone, l'équivalent des paquets `expo-*` d'Expo
([RFC 0005](../rfc/0005-parite-expo-et-au-dela.md)) : une API Rust par fonctionnalité,
la même sur Android, iOS et le bureau, avec un **téléphone simulé** pour les tests.

```rust
use naflow::modules::{application, device, permissions, Permission};

let appareil = device::info();
println!("{} sous {} {}", appareil.display_name(), appareil.platform.name(),
         appareil.os_version.as_deref().unwrap_or("?"));

let app = application::info();
println!("{} version {}", app.id.as_deref().unwrap_or("?"), app.version.as_deref().unwrap_or("?"));

permissions::request(Permission::Camera, |reponse| {
    if matches!(reponse, Ok(statut) if statut.is_granted()) {
        // ouvrir la caméra
    }
});
```

## Disponibles

| Module | Équivalent Expo | Ce qu'il donne | Android | iOS | Bureau |
|---|---|---|---|---|---|
| `device` | `expo-device` | système, version, niveau d'API Android, fabricant, modèle, architecture, émulateur ou non | ✅ propriétés système | ✅ version, fabricant, simulateur ; modèle : simulateur seulement pour l'instant | ✅ (Linux : distribution, machine) |
| `application` | `expo-application` | identifiant, nom affiché, version, build, **commit git et date du build** (gravés par `naflow build`) | identifiant (nom du processus) + version du `Cargo.toml` | ✅ `Info.plist` | version du `Cargo.toml` |
| `permissions` | `expo-*` (`requestPermissionsAsync`) | état et demande, résultat typé | ✅ état (`checkSelfPermission`) et demande (`requestPermissions`, fin vue au focus de la fenêtre, [ADR 0015](../adr/0015-demande-de-permission-android.md)) ; réponse sur le thread de l'interface ; `status` ne sait pas encore dire « refusée définitivement » d'une session précédente (B-098c) ; galerie avant Android 13 non gérée | ⏳ avec chaque module | accordées (Linux, Windows) |
| `clipboard` | `expo-clipboard` | lire (`get_string`) et écrire (`set_string`) du texte | ✅ `ClipboardManager` (JNI dans `naflow-android`) ; lecture réservée à l'app qui a le focus (Android 10+) | ⏳ (`UIPasteboard`, B-073) | presse-papiers propre au programme (pas celui du système) |
| `haptics` | `expo-haptics` | retour haptique : `impact` (léger, moyen, fort), `notification` (réussite, avertissement, erreur), `selection` | ✅ `Vibrator` + `VibrationEffect` (JNI) ; permission `VIBRATE` via `[modules] haptics = true` | ⏳ (B-073c) | sans effet (pas de vibreur) |
| `linking` | `Linking.openURL`, `getInitialURL` | `open_url` : ouvre un lien dans l'app qui sait le traiter ; schémas dangereux (`javascript:`, `file:`, `content:`, `intent:`, `data:`…) refusés. `initial_url` : le lien qui a lancé l'app (schéma déclaré par `[liens]` dans `naflow.toml`) | ✅ `Intent.ACTION_VIEW` (JNI) ; `NoHandler` si aucune app ; lien de lancement : `getIntent().getDataString()` | ⏳ (B-073c) | `xdg-open`, `open`, `rundll32 url.dll` |
| `keep_awake` | `expo-keep-awake` | `activate`, `deactivate` : garde l'écran allumé tant que l'app est affichée ; aucune permission | ✅ `FLAG_KEEP_SCREEN_ON` posé sur le thread UI Java (classe Java de `naflow-android`), réappliqué si l'activité est recréée | ⏳ (B-073c) | sans effet |

## Depuis un site : `window.naflow`

Dans une coque web (`naflow web`, `naflow init`), les pages du site appellent les mêmes
modules par le pont `window.naflow` :

```js
window.addEventListener("naflowready", async () => {
  const appareil = await window.naflow.call("device.info");    // { platform: "android", … }
  await window.naflow.call("haptics.impact", "light");
  await window.naflow.call("linking.openURL", "https://maps.example/…");
});
```

Plus simple, avec les types et un repli sans erreur dans un navigateur : le paquet
[`@naflow/bridge`](../../packages/naflow-bridge/README.md), utilisé par `examples/next-nest`.

```ts
import { haptics, isNaflow } from "@naflow/bridge";
await haptics.impact("light"); // vibre dans l'app ; navigateur : navigator.vibrate s'il existe
```

`window.naflow.call(méthode, paramètres)` renvoie une promesse. En cas de refus, l'erreur
a un `code` : `origin`, `too_large`, `invalid`, `unknown_method`, `not_allowed`, `not_declared` ou
`failed`. `window.naflow.ready` est une promesse résolue quand le pont est branché. La
coque ajoute « Naflow » au user-agent : le site sait qu'il est dans l'app dès le
chargement, avant que le pont soit branché.

Méthodes ouvertes par défaut : `device.info`, `application.info`, `haptics.*`,
`keepAwake.*`, `clipboard.setString`, `linking.openURL`, `linking.getInitialURL`. La
lecture du presse-papiers et les permissions sont refusées (`not_allowed`). Pour choisir
soi-même : `pont = ["device.info", "clipboard.getString"]` sous `[web]` dans `naflow.toml`
(`pont = []` coupe le pont). La vibration demande toujours `[modules] haptics = true`.

`permissions.request` (à ouvrir dans `pont`, avec le module de la permission, par exemple
`camera = { raison = "…" }`) affiche la demande du système. La promesse est tenue quand
l'utilisateur a répondu : `"granted"`, `"denied"` ou `"deniedForever"`. Une réponse qui
arrive après un changement de page n'est pas envoyée à la nouvelle page. Une permission dont le module n'est pas déclaré (absente du manifeste de l'app) est
refusée tout de suite avec le code `not_declared` : le message indique la ligne à ajouter
sous `[modules]`. `naflow check` prévient si `pont` ouvre `permissions.request` sans aucun
module à permission.

Sécurité : seules les pages du périmètre de l'app reçoivent le pont, dans le cadre
principal. Un iframe ou une page d'un autre site n'y a jamais accès. Chaque message est
vérifié en Rust (voir [SECURITY.md](../../SECURITY.md)). Android seulement pour l'instant ;
la coque iOS viendra avec B-017.

Les autres modules ( stockage, position, caméra,
notifications…) suivent : voir le [backlog](../agent/BACKLOG.md), section « Parité Expo ».

## Activer un module

```bash
naflow add haptics
naflow add camera --raison "Scanner les tickets de caisse"
```

La commande ajoute le module à `naflow.toml` et met à jour les permissions Android de
`Cargo.toml`. Sur iOS, la raison est affichée avec la demande de permission.

## Permissions

Une permission se demande **au moment où l'on en a besoin**, et la réponse est typée :

| `PermissionStatus` | Signification | `can_ask_again()` |
|---|---|---|
| `Undetermined` | jamais demandée : la demande affichera la fenêtre du système | oui |
| `Granted` | accordée | non (inutile) |
| `Denied` | refusée, on peut redemander | oui |
| `DeniedForever` | refusée définitivement : seul l'utilisateur peut la réactiver dans les réglages | non |

La réponse arrive dans une fonction de rappel, **sur le thread de l'interface** : on peut y
modifier des signaux directement. Pour qu'une permission puisse être demandée, le module
correspondant doit être listé dans [`naflow.toml`](naflow-toml.md) : c'est ce qui l'ajoute
au manifeste Android et au `Info.plist` (avec la phrase d'explication obligatoire sur iOS).

## Tester sans téléphone

Chaque test installe son propre téléphone simulé ; il n'agit que sur le thread du test et
disparaît à la fin du bloc :

```rust
use naflow::modules::{device, mock::MockBackend, permissions, Permission, PermissionStatus, Platform};

#[test]
fn ecran_camera_refusee() {
    let telephone = MockBackend::new();               // Android 14, émulateur
    telephone.answer_requests_with(Permission::Camera, PermissionStatus::DeniedForever);
    let _garde = telephone.install();

    assert_eq!(device::platform(), Platform::Android);
    permissions::request(Permission::Camera, |r| assert_eq!(r, Ok(PermissionStatus::DeniedForever)));
    assert_eq!(telephone.requests(), vec![Permission::Camera]); // la fenêtre s'est affichée une fois
}
```

Le presse-papiers simulé se remplit avec `telephone.set_clipboard(Some("…"))` (comme une
copie faite dans une autre app) et se lit avec `telephone.clipboard()` (ce que l'app a copié).
`telephone.haptics()` donne les retours haptiques joués, dans l'ordre ; `telephone.opened_urls()` les liens ouverts, et `set_url_handlers(false)` simule un téléphone où aucune app ne sait les ouvrir ; `telephone.keep_awake()` dit si l'app a demandé l'écran allumé ; `set_initial_url(Some("monapp://…"))` simule une app lancée par un lien.

`MockBackend::with_device(...)` et `with_app(...)` simulent un autre appareil (un iPhone,
une vieille version d'Android…).

## Écrire un module

1. Ajoute les méthodes du module au trait `Backend` (crate `naflow-modules`), avec une
   implémentation par défaut qui renvoie `Error::Unsupported` : aucun backend existant ne casse.
2. Implémente-les dans le backend simulé (`mock.rs`) et teste le module avec lui.
3. Implémente-les pour Android, iOS et le bureau (`src/platform/`). Le socle ne contient
   **aucun code `unsafe`** ; si un module en a besoin (JNI), il reste isolé, commenté
   (`// SAFETY:`) et revu.
4. Déclare ses permissions dans `naflow-config` (`module.rs`) : un test vérifie que les
   deux listes concordent.
5. Mets à jour ce guide et [verification.md](../verification.md) (compile seulement ≠ testé sur appareil).
