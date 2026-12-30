# `naflow.toml` : configurer son app en un seul fichier

Un seul fichier, à la racine de l'app, décrit tout ce que les stores et les systèmes
attendent. C'est l'équivalent de `app.json` pour Expo
([RFC 0005](../rfc/0005-parite-expo-et-au-dela.md)). Naflow en tire :
- le manifeste Android : métadonnées `cargo-apk`, permissions, liens profonds ;
- l'`Info.plist` iOS.

Les noms de champs existent en **français et en anglais**.

```toml
[app]
nom = "Mon App"                      # name
identifiant = "fr.exemple.monapp"    # id : package Android et bundle id iOS
version = "1.2.0"                    # X.Y.Z, chaque nombre ≤ 255
icone = "assets/icone.png"           # icon : PNG carré (512 × 512 recommandé), chemin relatif au projet
icone_adaptative = "assets/masque.png"  # adaptive_icon : avant-plan de l'icône adaptative Android (facultatif)
fond_icone = "#1E3A5F"               # icon_background : fond de l'icône adaptative (blanc par défaut)
couleur = "#4F46E5"                  # color : #RRGGBB ou #RRGGBBAA
orientation = "portrait"             # auto (défaut) | portrait | paysage (landscape)

[ecran_de_lancement]                 # splash
image = "assets/logo.png"
fond = "#FFFFFF"                     # background
# La coque web peint de cette couleur sa fenêtre et sa WebView avant le premier rendu (pas de flash blanc).

[modules]
camera = { raison = "Scanner les tickets de caisse" }   # reason : texte montré à l'utilisateur
notifications = true
secure_store = true
contacts = false                     # désactivé (équivaut à l'absence)
fetch = { hotes = ["api.monsite.fr", "*.cdn.monsite.fr"], taille_max = "20 Mio" }   # hosts, max_size

[liens]                              # links
schema = "monapp"                    # scheme : monapp://…
domaines = ["monapp.exemple.fr"]     # domains : https://monapp.exemple.fr/… ouvre l'app

[web]                                # coque web (RFC 0002) : l'app affiche ce site
url = "https://monsite.fr/app/"
perimetre = "/"                      # scope : ce qui reste dans l'app (le reste part dans le navigateur)
pont = ["device.info", "haptics.impact"]  # bridge : méthodes de window.naflow ouvertes au site (facultatif)

[android]
sdk_min = 26                         # min_sdk : Android 8 par défaut
sdk_cible = 34                       # target_sdk
architectures = ["arm64"]            # abis : arm64 (défaut), armv7, x86_64 (émulateur sur PC), x86
```

La commande [`naflow`](cli.md) applique ce fichier : `naflow sync` écrit le bloc Android de
`Cargo.toml`, `naflow check` le valide.

Seule la section `[app]` est obligatoire, avec `nom`, `identifiant` et `version`.

## Vérification

Toutes les erreurs sont signalées **d'un coup**, avec le champ ou la ligne concernés :

```text
naflow.toml contient 3 erreurs :
  - app.identifiant : « fr.exemple.mon-app » : lettres et chiffres uniquement (ni espace, ni tiret, ni accent) (exemple valide : fr.exemple.monapp)
  - modules.camra : module inconnu « camra » (vouliez-vous dire « camera » ?)
  - modules.location : ce module accède à des données sensibles : indiquez pourquoi, ex. location = { raison = "…" } (texte affiché à l'utilisateur)
```

Les règles :

| Champ | Règle |
|---|---|
| `identifiant` | Au moins deux parties (`fr.exemple.monapp`). Chaque partie commence par une lettre et ne contient que des lettres et des chiffres ASCII, pour être valide à la fois sur Android et sur iOS. Pas de mot réservé Java (`class`, `new`…). |
| `version` | `X.Y.Z`, chaque nombre ≤ 255 : le `versionCode` Android vaut `1<<24 \| X<<16 \| Y<<8 \| Z`. |
| `icone`, `image` | PNG, chemin relatif au projet, sans `..`. L'icône doit être carrée, d'au moins 48 × 48 px (512 × 512 recommandé, exigé par Google Play) ; `naflow sync` et `naflow build` en font l'icône de l'app Android (`@mipmap/ic_launcher`, copiée dans `.naflow/android/res/`, dossier généré à ne pas versionner). |
| `icone_adaptative`, `fond_icone` | Icône adaptative Android (Android 8 et plus) : le lanceur découpe l'icône (rond, carré arrondi…) et l'anime. `icone_adaptative` est l'avant-plan, un PNG carré d'au moins 108 × 108 px (432 × 432 recommandé) dessiné comme une icône web « maskable » : le motif utile tient dans le cercle central de 80 %. La CLI le place avec un retrait de 11,8 %, si bien que ce cercle tombe dans la zone sûre d'Android (66 dp sur 108). `fond_icone` (couleur `#RRGGBB`, blanc par défaut) remplit le fond ; il est refusé sans `icone_adaptative`. Sans `icone`, il faut `android.sdk_min` ≥ 26 (en dessous, le lanceur n'a pas d'icône classique). `naflow web` les remplit avec l'icône « maskable » du site et sa couleur de lancement. |
| `modules.*` | Nom connu (voir le catalogue). `raison` obligatoire pour les modules sensibles. |
| `liens.schema` | Minuscules, commence par une lettre. Les schémas du système (`http`, `file`, `intent`…) sont refusés. |
| `liens.domaines` | Noms de domaine (`*.exemple.fr` accepté), sans `https://`, sans doublon. |
| `web.url` | `https://`. `http://` n'est accepté que pour le développement local (`localhost`, réseau privé, `10.0.2.2`). |
| `web.pont` | Méthodes du pont `window.naflow` ouvertes aux pages du site ([guide](modules.md#depuis-un-site--windownaflow)). Sans la clé : la liste par défaut, qui ne lit aucune donnée de l'utilisateur. `pont = []` coupe le pont : aucun script n'est injecté. Possibles : `device.info`, `application.info`, `permissions.status`, `haptics.impact`, `haptics.notification`, `haptics.selection` (avec `[modules] haptics = true`), `keepAwake.activate`, `keepAwake.deactivate`, `clipboard.getString` (lecture du presse-papiers, à ouvrir en connaissance de cause), `clipboard.setString`, `linking.getInitialURL`, `linking.openURL`, `permissions.request` (affiche une fenêtre du système ; seule une permission dont le module est déclaré sous `[modules]`, par exemple `camera = { raison = "…" }`, peut être accordée : une permission non déclarée est refusée tout de suite avec le code `not_declared`, et `naflow check` prévient si aucun module à permission n'est déclaré). Une méthode inconnue ou en double est refusée. |
| `architectures` | Parmi `arm64`, `armv7`, `x86_64`, `x86` (noms Android `arm64-v8a`… et cibles Rust acceptés), sans doublon, au moins une. |
| tout le fichier | **Aucun secret.** Les champs `token`, `password`, `api_key`… et les valeurs qui ressemblent à une clé (GitHub, Stripe, AWS, Google, Slack, clé privée) sont refusés. Utilisez le module `secure_store`, ou les secrets de la CI. |

## Catalogue des modules

Une permission n'est déclarée **que** si le module qui en a besoin est actif.

| Module | Android | iOS (texte exigé) | `raison` |
|---|---|---|---|
| `device`, `application`, `linking`, `clipboard`, `battery`, `localization` | — | — | non |
| `haptics` | `VIBRATE` | — | non |
| `keep_awake` | — (drapeau de la fenêtre) | — | non |
| `network` | `ACCESS_NETWORK_STATE` | — | non |
| `status_bar`, `splash_screen`, `screen_orientation`, `system_ui`, `brightness` | — | — | non |
| `storage`, `secure_store`, `file_system`, `sqlite` | — | — | non |
| `fetch` | `INTERNET` | — | non, mais **`hotes` obligatoire** (voir ci-dessous) |
| `websocket`, `auth_session` | `INTERNET` | — | non |
| `web_browser`, `crypto` | — | — | non |
| `local_authentication` | `USE_BIOMETRIC` | `NSFaceIDUsageDescription` | **oui** |
| `location` | `ACCESS_COARSE_LOCATION`, `ACCESS_FINE_LOCATION` | `NSLocationWhenInUseUsageDescription` | **oui** |
| `accelerometer`, `gyroscope`, `magnetometer`, `barometer` | — | — | non |
| `pedometer` | `ACTIVITY_RECOGNITION` | `NSMotionUsageDescription` | **oui** |
| `camera` | `CAMERA` | `NSCameraUsageDescription` | **oui** |
| `image_picker` (sélecteur du système) | — | — | non |
| `media_library` | `READ_MEDIA_IMAGES`, `READ_MEDIA_VIDEO` | `NSPhotoLibraryUsageDescription`, `NSPhotoLibraryAddUsageDescription` | **oui** |
| `audio`, `video`, `image_manipulator` | — | — | non |
| `microphone` | `RECORD_AUDIO` | `NSMicrophoneUsageDescription` | **oui** |
| `notifications` | `POST_NOTIFICATIONS` | — | non |
| `sharing`, `sms`, `mail_composer`, `print` | — | — | non |
| `contacts` | `READ_CONTACTS` | `NSContactsUsageDescription` | **oui** |
| `calendar` | `READ_CALENDAR`, `WRITE_CALENDAR` | `NSCalendarsUsageDescription`, `NSCalendarsFullAccessUsageDescription` | **oui** |

La configuration et les permissions sont prêtes pour les 44 modules. Leur implémentation
arrive module par module ([backlog](../agent/BACKLOG.md), B-072 et suivants).


### `fetch` : les hôtes autorisés ([RFC 0007](../rfc/0007-fetch-natif-sur-par-defaut.md))

Rien n'est autorisé par défaut : `fetch = true` est refusé. Déclarez les hôtes que l'app
joint.
- `hotes` (`hosts`) : noms de domaine en minuscules (`api.monsite.fr`). `*.monsite.fr`
  autorise les sous-domaines, pas `monsite.fr` lui-même.
- Ni schéma (https est imposé), ni port, ni chemin, ni adresse IP.
- `localhost`, `127.0.0.1` et `10.0.2.2` (l'hôte vu de l'émulateur Android) sont permis
  en développement seulement, sans les déclarer.
- `taille_max` (`max_size`) : taille maximale d'une réponse (`"20 Mio"`, `"512 Kio"`),
  10 Mio par défaut, 100 Mio au plus.

Dans une app TypeScript, `naflow check` lit aussi les adresses de `fetch` écrites en dur
et échoue sur un hôte qui n'est pas déclaré ici (voir
[typescript.md](typescript.md#réseau--fetch)).

En Rust, `naflow::modules::fetch::fetch(Request, rappel)` envoie la requête sur un thread
de travail. Le rappel reçoit la réponse sur le thread de l'interface, à la frame suivante
(desktop et Android ; iOS à venir). Une app Rust appelle
`naflow::modules::fetch::configure(Policy::new(&hotes, cfg!(debug_assertions)))` au
démarrage. En TypeScript, c'est le `fetch`
global (voir [typescript.md](typescript.md#réseau--fetch)). L'app installe ces réglages à son
démarrage : `naflow` les écrit dans `.naflow/lib.rs`, en mode développement pour un build
de débogage.
## Depuis Rust

```rust
let config = naflow_config::AppConfig::load("naflow.toml")?;   // erreurs : naflow_config::Errors
println!("{}", config.cargo_apk_metadata());   // à placer dans Cargo.toml
std::fs::write("Info.plist", config.ios_info_plist())?;
```

`cargo-apk` lit la version dans le `Cargo.toml` de l'app : gardez la même que dans
`naflow.toml`. La future CLI `naflow` (B-071) synchronisera tout cela automatiquement.
