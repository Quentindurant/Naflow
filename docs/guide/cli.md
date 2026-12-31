# La commande `naflow`

De l'idée à l'app sur le téléphone, sans Gradle ni Android Studio
([RFC 0001](../rfc/0001-cli-naflow.md), [RFC 0005](../rfc/0005-parite-expo-et-au-dela.md)).
C'est l'équivalent d'Expo CLI.

```bash
cargo install --git https://github.com/Quentindurant/Naflow naflow-cli

naflow new mon-app            # un projet prêt à lancer et à tester
naflow web https://monsite.fr # ou : ton site dans une app Android, projet + APK en une commande
cd mon-app
cargo run                     # l'app sur le bureau
cargo test                    # ses tests d'interface, sans téléphone
naflow doctor                 # ce qui manque pour Android, et comment le corriger
naflow run android            # compile, installe et lance sur le téléphone branché
```

## Les commandes

| Commande | Ce qu'elle fait |
|---|---|
| `naflow new <nom>` | Crée `<nom>/` : `naflow.toml`, `Cargo.toml` (bloc Android déjà généré), une app compteur, un test d'interface, un README. Options : `--id fr.monentreprise.monapp`, `--nom-affiche "Mon App"`, `--naflow-local <chemin de crates/naflow>`. `--web <url>` crée plutôt une **coque web** : l'app affiche ce site |
| `naflow web <url>` | **Ton site dans une app Android, en une commande** : crée le projet « coque web » (nom tiré de l'adresse : `https://www.ma-boulangerie.fr` → `ma-boulangerie-fr/`, ou `--nom`), puis construit l'APK signé comme `build android`. L'adresse doit être en `https://` (`http://` seulement pour le développement local). **Le site est lu** (par `curl`) : son manifeste web donne le nom sous l'icône (`short_name`, sinon `name`, sinon `<title>`), l'icône (la plus grande PNG carrée « any », sinon `apple-touch-icon`), l'icône adaptative Android (la plus grande PNG « maskable », 108 px au moins, sur la couleur de lancement) et la couleur de lancement (`background_color`). Un site injoignable ou sans manifeste ne bloque rien ; `--sans-site` n'y touche pas. Options : celles de `new` (`--id`, `--nom-affiche`, `--naflow-local`) et de `build android` (`--debug`, `--architecture`). Si le build échoue (SDK absent…), le projet reste créé et la commande dit comment reprendre |
| `naflow init --natif [url]` | Dans le dépôt d'un site **Next.js** : crée l'app mobile **native** (TypeScript, `@naflow/ui`) dans `mobile/`, avec un écran par route embarquable du site, au même chemin. Une page simple (balises HTML et texte) est convertie ; les autres écrans sont des ébauches qui listent ce qu'il faut y réécrire. Voir [next.md](next.md#créer-lapp-native--naflow-init---natif) |
| `naflow init <url>` | **Dans le dépôt d'un site existant** (Next.js, NestJS, Vite… : un `package.json` à la racine) : ajoute l'app mobile dans `mobile/` (coque web du site déployé, nom, icônes et couleur lus sur le site comme pour `web`) et `.github/workflows/naflow-android.yml` (un APK à chaque push, `project: mobile`). Le code web n'est pas touché ; un workflow existant n'est jamais écrasé ; refus si `mobile/` existe. Si une app Next.js est trouvée (racine ou espace de travail npm), affiche le rapport de `naflow analyser`. Options : `--sans-site`, `--id`, `--nom-affiche`, `--naflow-local` |
| `naflow new <nom> --typescript` | Projet **TypeScript/JSX rendu en natif** : `app/page.tsx`, `app/layout.tsx`, `components/`, structure imposée façon Next.js ([guide](typescript.md)) |
| `naflow dev` | Lance l'app sur l'ordinateur ; compile d'abord le TypeScript (esbuild) pour une app TypeScript |
| `naflow bundle` | Compile le TypeScript de l'app en `.naflow/bundle.js` (et prépare `.naflow/`), sans lancer cargo. Sert à une compilation faite à la main, comme iOS (`scripts/build-ios.sh --projet`) |
| `naflow add <module>` | Active un module natif dans `naflow.toml` (l'équivalent de `npx expo install`), puis met `Cargo.toml` à jour : `naflow add haptics`, `naflow add camera --raison "Scanner les tickets"`. La raison est obligatoire pour les données sensibles (elle est montrée à l'utilisateur). Le reste du fichier et ses commentaires sont gardés, et le résultat est revalidé avant d'être écrit |
| `naflow doctor` | Vérifie Rust (≥ 1.97), les cibles Rust Android, cargo-apk, Java, le SDK, le NDK, la plateforme Android de `sdk_cible`, les build-tools et `adb`. Chaque problème vient avec la commande qui le corrige. `--corriger` lance celles qui peuvent l'être sans risque (`rustup target add`, `cargo install cargo-apk`) |
| `naflow check` | Valide `naflow.toml` (erreurs en français, avec la ligne et une suggestion), résume l'app (modules, permissions, architectures, icône et icône adaptative : PNG carré, taille, fond), signale un identifiant `com.example` (refusé par Google Play) et un `Cargo.toml` pas à jour |
| `naflow analyser [dossier]` | **Projet Next.js** (App Router et Pages Router) : dit pour chaque route si elle peut être **embarquée** dans l'app, si elle reste **connectée** au serveur, ou si c'est une route API, avec la raison, le fichier et la ligne (`cookies()`, action serveur, segment sans `generateStaticParams`…). Sans Node ni `npm install`. `--embarquee <route>` (répétable) fait échouer la commande si cette route n'est pas embarquée, pour la CI. `--natif` dit ce qu'il faut réécrire pour porter les pages embarquées en natif (`@naflow/ui`). Voir [next.md](next.md) |
| `naflow sync` | Écrit dans `Cargo.toml` le bloc `[package.metadata.android]` généré depuis `naflow.toml`, aligne la version du paquet et prépare l'icône de l'app (`app.icone` et `app.icone_adaptative` → `.naflow/android/res/`). `--verifier` échoue sans rien écrire si ce n'est pas à jour (pour la CI) |
| `naflow build android` | `sync`, puis `cargo apk build` avec le bon SDK et le bon NDK : APK **release** signé dans `target/release/apk/<nom>.apk`, qui porte le commit git et la date du build ([traçabilité](../../VERSIONING.md)). `--debug` pour un build de débogage, `--architecture x86_64` pour une seule architecture |
| `naflow run android` | `build`, puis installe et lance l'app sur le téléphone branché (`adb`). `--appareil <série>` si plusieurs sont branchés, `--journaux` pour suivre les journaux de l'app |

`-C <dossier>` fait travailler la commande dans un autre dossier. Sans lui, `naflow` cherche
`naflow.toml` dans le dossier courant puis dans ses parents (comme `git`).

## Un seul fichier de configuration

Tu modifies `naflow.toml`, jamais le bloc Android de `Cargo.toml` : il est régénéré par
`naflow sync` (et par chaque `naflow build`). Le reste de `Cargo.toml` (dépendances,
commentaires) n'est jamais touché, et chaque mise à jour est vérifiée : le fichier doit se
relire et tout le reste doit être identique.

## Signature

- **Par défaut**, l'APK release est signé avec une clé de développement créée au premier
  build (`~/.android/naflow-dev.keystore`). Elle suffit pour installer l'app sur tes
  téléphones, **pas** pour Google Play.
- **Pour publier**, définis `CARGO_APK_RELEASE_KEYSTORE` (chemin de ta clé) et
  `CARGO_APK_RELEASE_KEYSTORE_PASSWORD` (en secret, jamais dans un fichier du dépôt).

## Téléphone Android

1. Sur le téléphone : *Paramètres › À propos › Numéro de build* (7 appuis) pour activer
   les options pour les développeurs, puis activer le **débogage USB**.
2. Brancher en USB et accepter l'autorisation sur l'écran.
3. `naflow run android`.

Un émulateur fonctionne aussi. Sur un PC Intel/AMD, ajoute `"x86_64"` à
`architectures` dans `naflow.toml`, ou lance `naflow run android --architecture x86_64`.

## Sécurité

La CLI n'a que deux dépendances : `naflow-config` et `toml`. Elle n'a pas d'analyseur
d'arguments externe et pas de client HTTP. Elle ne télécharge rien elle-même : les
installations passent par `rustup` et `cargo install` (version épinglée de cargo-apk), que
`doctor --corriger` affiche avant de les lancer.

## Ce qui arrive ensuite

| Commande | Backlog |
|---|---|
| `naflow doctor` qui installe aussi le SDK et le NDK | B-071 (suite) |
| Icônes iOS (catalogue d'images) | B-011d |
| `naflow dev` (rechargement à chaud, app Naflow Go) | B-089 |
| `naflow build ios` (Mac ou CI macOS), AAB, `naflow submit` | B-014, B-088 |
