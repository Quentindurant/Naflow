# Changelog

Toutes les modifications notables de Naflow sont consignées dans ce fichier.

Le format suit [Keep a Changelog 1.1.0](https://keepachangelog.com/fr/1.1.0/) et le projet
respecte le [versionnage sémantique](https://semver.org/lang/fr/) (voir [VERSIONING.md](VERSIONING.md)).
Les catégories sont : **Ajouté**, **Modifié**, **Déprécié**, **Supprimé**, **Corrigé**,
**Sécurité**.

## [Unreleased]

### Ajouté
- **VoiceOver sur iOS** (B-030c, [ADR 0020](docs/adr/0020-accessibilite-accesskit.md)).
  - Le même arbre d'accessibilité est transmis à iOS par `accesskit_winit`
    (`accesskit_ios`), posé sur la `UIView` de winit. Les rappels et les actions
    fonctionnent comme sur Android.
  - La CI vérifie sur le simulateur iPhone que l'adaptateur est posé sans plantage. La
    lecture par VoiceOver n'est pas encore vérifiée.
- **TalkBack voit l'interface sur Android** (B-030b, [ADR 0020](docs/adr/0020-accessibilite-accesskit.md)).
  - L'arbre d'accessibilité du noyau est transmis au système par `accesskit_android`,
    posé sur la vue de NativeActivity. Le système voit les textes, les boutons nommés et
    l'interrupteur avec son état.
  - Le double appui passe par la file du thread de l'interface.
  - Tant qu'aucun service d'accessibilité n'est actif, rien n'est envoyé.
  - La CI le vérifie sur l'émulateur avec `uiautomator dump`
    (`scripts/verifier-accessibilite-emulateur.sh`).
- **Arbre d'accessibilité dans le noyau** (B-030a, [RFC 0008](docs/rfc/0008-accessibilite-lecteurs-d-ecran.md),
  [ADR 0020](docs/adr/0020-accessibilite-accesskit.md)).
  - Chaque écran est décrit comme le liront TalkBack et VoiceOver : rôles déduits des
    widgets, libellé d'un bouton tiré de ses textes, états, valeurs. Il est converti au
    format d'AccessKit.
  - Nouvelles méthodes : `accessibility_label`, `accessibility_hint`,
    `accessibility_hidden`, `role(Role::Heading)`…
  - Pour les tests : `Headless::accessibility_tree().speech()` et `accessibility_click`.
  - La démo se lit correctement (boutons « Diminuer »/« Augmenter », interrupteur nommé,
    émojis décoratifs tus, titres de section).
  - Pas encore transmis au système : les adaptateurs Android et iOS suivent (B-030b,
    B-030c).
- **Le texte suit la taille de police choisie dans les réglages du téléphone** (B-031,
  accessibilité) : échelle de police d'Android, Dynamic Type d'iOS.
  - Tous les textes et champs de saisie sont agrandis, tailles explicites comprises, et la
    mise en page suit. Le réglage est relu à chaque retour au premier plan.
  - `App::set_text_scale` et, pour les tests, `Headless::set_text_scale`.
  - La CI le vérifie sur l'émulateur Android (130 %) et sur le simulateur iPhone
    (« très grand »).
- **Un certificat invalide est refusé, vérifié** (B-106e3).
  - Sur le bureau, un test sert du HTTPS avec un certificat autosigné généré pendant le
    test (aucune clé dans le dépôt) ; `fetch` doit le refuser.
  - Sur le simulateur iPhone, la CI fait de même avec un serveur local
    (`scripts/serveur-https-autosigne.sh`), et le système doit refuser le certificat.
- **`fetch` sur iOS** (B-106e2, [ADR 0019](docs/adr/0019-fetch-ios-confiance-du-systeme.md)).
  - Le client HTTP (`ureq`, `rustls`, `ring`) tourne aussi sur iOS. Chaque chaîne de
    certificats y est jugée par le système (Security framework, `SecTrust`), puisque iOS ne
    donne pas la liste de ses autorités.
  - La CI le vérifie sur le simulateur iPhone, avec un `fetch` HTTPS vers un vrai site.
  - `deny.toml` vérifie désormais les cibles que Naflow construit, et la compilation iOS de
    la CI passe sur macOS (`ring` compile du C).
- **L'app TypeScript lancée sur un simulateur iPhone en CI** (B-107b).
  - Le job « iOS sur simulateur » lance aussi `examples/typescript`. Il vérifie la première
    image à la taille de l'écran, et que le `console.log` de l'app arrive dans son journal.
  - Nouvelle commande `naflow bundle` : elle compile le TypeScript d'une app en
    `.naflow/bundle.js` sans lancer cargo, pour une compilation faite à la main comme
    iOS. `scripts/build-ios.sh --projet <dossier>` construit une app TypeScript.
  - Les apps générées par `naflow new` (Rust et TypeScript) portent le correctif de
    `wgpu-hal` pour le simulateur iOS dans leur `Cargo.toml`
    ([ADR 0018](docs/adr/0018-wgpu-hal-corrige-pour-le-simulateur-ios.md)). Sans lui,
    elles avortaient au lancement sur le simulateur.
- **iOS lancé sur un simulateur iPhone en CI** (priorité 9, B-107a,
  [ADR 0017](docs/adr/0017-ios-simulateur-en-ci.md)).
  - Le nouveau job « iOS sur simulateur » (macOS) lance `scripts/essai-simulateur-ios.sh`.
    Le script assemble la démo en `.app` signée ad hoc, la lance sur un simulateur
    iPhone, puis vérifie la première image dans le journal, une capture non vide,
    l'absence de panique, et que l'app tourne encore. Le job est facultatif tant qu'il n'a
    pas fait ses preuves.
  - Sur iOS, le journal de Naflow va sur la sortie d'erreur. Sur toutes les plateformes,
    le shell écrit `naflow : première image affichée` après la première image.
  - `scripts/build-ios.sh --app-seulement` assemble l'app sans la lancer.
  - Le simulateur a révélé un défaut de wgpu 31 : sa sonde des *indirect command buffers*
    fait avorter le processus sur le simulateur. Il est corrigé par une copie de
    `wgpu-hal` 31.0.1 modifiée d'une ligne, dans `vendor/wgpu-hal`
    ([ADR 0018](docs/adr/0018-wgpu-hal-corrige-pour-le-simulateur-ios.md)). Rien ne
    change ailleurs que dans un build pour le simulateur.
- **`@naflow/bridge` dans l'app native** (B-101c6).
  - Le code d'un site qui importe le pont se compile tel quel dans une app TypeScript :
    `naflow` fait pointer `@naflow/bridge` vers `.naflow/ui/bridge.ts`. C'est un
    adaptateur de `@naflow/ui` qui a la même API asynchrone et les mêmes types (vérifiés
    par `tsc` en CI).
  - `naflow init --natif` garde l'import. Sur le projet de référence, `/produits` est
    maintenant converti : liste, prix lus dans l'API, bouton qui vibre.
- **`naflow init --natif` reprend les variables `process.env.NEXT_PUBLIC_*`** (B-101c5).
  - Les valeurs du build de production sont lues dans les fichiers `.env` du site, dans
    l'ordre de Next.js, et écrites dans `mobile/public-env.ts`.
  - `process.env.X` devient `publicEnv.X`, de type `string | undefined` comme sur le site.
    `NODE_ENV` vaut `"production"`.
  - L'hôte d'une adresse (l'URL de l'API) est déclaré pour `fetch`.
  - Une variable du serveur (sans `NEXT_PUBLIC_`) n'est jamais reprise.
- **`naflow check` vérifie les adresses de `fetch` écrites en dur** (B-106d2, RFC 0007 F3,
  terminée).
  - Dans une app TypeScript, il lit chaque `fetch("https://…")` (ou le début d'un gabarit)
    de tous les fichiers de l'app, hors `node_modules` et dossiers cachés.
  - Il échoue, avec le fichier et la ligne, sur un hôte non déclaré dans `naflow.toml`
    (avec la ligne à ajouter), sur du `http://` hors développement et sur un hôte qui ne
    peut pas se déclarer (une IP).
  - Les adresses construites à l'exécution sont comptées : la politique les juge à
    l'exécution.
- **`naflow init --natif` garde `fetch` et déclare les hôtes de l'API** (B-106d1,
  RFC 0007 F3).
  - La conversion ne refuse plus `fetch`. Les hôtes des adresses écrites en dur
    (`fetch("https://api.monsite.fr/…")`, début d'un gabarit) sont relevés dans les pages
    et les fichiers importés.
  - Ils sont écrits dans `mobile/naflow.toml` (`[modules] fetch = { hotes = [...] }`),
    donc l'app générée les autorise au démarrage.
  - Le terminal signale un `fetch` en `http://` hors `localhost`, ou une adresse
    construite à l'exécution ou relative au site.
- **`fetch` sur Android** (B-106e1, RFC 0007 F2, ADR 0016).
  - Même client que sur desktop, avec les certificats racine du magasin du système
    (`/apex/com.android.conscrypt/cacerts`, sinon `/system/etc/security/cacerts`). Les
    autorités ajoutées par l'utilisateur ne sont pas lues.
  - Une app qui ne déclare pas `fetch` ne l'embarque pas : le client n'est lié que par
    `fetch::configure`. Mesuré sur l'APK de la démo : +24 Ko, au lieu des +0,92 Mo d'un
    lien direct.
  - Essai sur l'émulateur de la CI : l'app `essai-modules` joint le site de test servi sur
    l'hôte, et lit les certificats du système.
- **`fetch` en TypeScript** (B-106b2b, RFC 0007 F1).
  - `fetch`, `Headers` et `Response` globaux, installés par `@naflow/ui` : le code
    existant passe tel quel.
  - `r.ok`, `r.status`, `r.headers.get`, `await r.json()`, `await r.text()` ; corps envoyé
    en texte.
  - Une requête refusée par la politique, un délai ou une erreur réseau rejettent avec une
    `TypeError` qui dit quoi faire. Un 404 est une réponse.
  - `naflow` installe au démarrage les hôtes de `[modules] fetch` de `naflow.toml`
    (`.naflow/lib.rs`), en mode développement pour un build de débogage. Sans le module,
    `fetch` refuse tout.
  - Réservé au moteur natif : la coque web n'offre pas de mandataire réseau à un site
    (vérifié par un test).
  - Desktop pour l'instant, Android et iOS en phase F2.
- **Client réseau de `fetch` sur desktop, en Rust** (B-106b2a, RFC 0007 F1).
  - `naflow::modules::fetch::fetch(Request, rappel)` envoie la requête sur un thread de
    travail (6 au plus en même temps). La réponse revient sur le thread de l'interface par
    la file de l'ADR 0014.
  - Client : `ureq` + `rustls`, cryptographie `ring`, certificats du système
    (`rustls-native-certs`), sans `webpki-roots` ni proxy implicite.
  - Chaque redirection repasse par la politique (`Authorization` retiré au changement
    d'origine, 303 en `GET` sans corps).
  - Délais (10 s pour la connexion, 30 s en tout), en-têtes (64 Kio) et réponse bornés.
    Un statut 404 ou 500 est une réponse, pas une erreur.
  - Téléphone simulé : `MockBackend::answer_fetch` et `fetched`.
  - Android et iOS : `FetchError::Unsupported` jusqu'à la phase F2.
- **Hôtes de `fetch` dans `naflow.toml`, et politique de sécurité du réseau** (B-106b1,
  RFC 0007 F1). La requête réseau elle-même arrive avec B-106b2.
  - `[modules] fetch = { hotes = ["api.monsite.fr", "*.cdn.monsite.fr"], taille_max = "20 Mio" }`.
    `naflow check` refuse `fetch = true` (rien n'est autorisé par défaut), un schéma, un
    port, un chemin, une adresse IP, une majuscule ou un doublon, avec ce qu'il faut écrire.
  - `naflow_modules::fetch::Policy` vérifie chaque requête :
    - HTTPS vers un hôte déclaré, `localhost` en développement seulement ;
    - en-têtes interdits (`Host`, `Cookie`, `Proxy-*`, `Sec-*`, injection de fin de
      ligne), corps borné.
  - Elle vérifie aussi chaque redirection :
    - 5 au plus, jamais de https→http ni vers un hôte non déclaré ;
    - `Authorization` retiré au changement d'origine ;
    - 303 (ou 301/302 à un `POST`) suivie en `GET`.
  - `naflow add fetch` dit quoi écrire au lieu d'écrire un `fetch = true` refusé.
- **`naflow init --natif` convertit `useEffect`, `useMemo` et `useCallback`** (B-101c4).
  - `useEffect(f, [n])` devient un `effect` relancé par ses seules dépendances d'état, comme
    dans React (`untrack` pour le reste).
  - Le `return () => …` de nettoyage devient `onCleanup(…)`.
  - `useMemo` devient `memo` (lu `t()`), et `useCallback(f, [..])` devient `f`.
  - Les API du navigateur absentes de l'app native (`fetch`, `setTimeout`, `window`,
    `document`, `localStorage`…) sont refusées avec leur nom, au lieu d'un plantage au
    démarrage.
  - Un effet sans tableau de dépendances garde l'ébauche.
- **`naflow init --natif` reprend les fichiers importés par une page convertie**
  (B-101c3).
  - Les composants voisins (`./carte`), les alias de `tsconfig.json` (`@/lib/donnees`) et
    les paquets du monorepo sont suivis de proche en proche, et convertis avec les mêmes
    règles.
  - Ils sont repris dans `mobile/site/`, à l'image du dépôt, avec les imports réécrits en
    chemins relatifs.
  - Si un fichier importé ne se convertit pas, la page reste une ébauche et la raison nomme
    le fichier.
  - Un gestionnaire `async` (`onClick={async () => …}`) n'empêche plus la conversion.
  - Nouvelle fonction `naflow_next::convert_route`.
- **`disabled` sur tout élément** (noyau `Element::disabled`, `@naflow/ui`) (B-105b,
  signalé par la session parente).
  - L'élément désactivé et ses descendants ignorent les appuis (ni clic ni retour visuel),
    et il est peint à 40 % d'opacité.
  - La valeur peut être un signal ou une fonction (`disabled={() => n.get() >= 3}`).
  - La conversion de `naflow init --natif` garde `disabled` des pages Next.js. Avant, il
    était retiré et un bouton désactivé restait cliquable.
- **`naflow init --natif` convertit `useState` en signal** (B-101c2).
  - `const [n, setN] = useState(0)` devient `const n = signal(0)`.
  - `setN(v)` devient `n.set(v)`, et `setN((v) => …)` devient `n.update((v) => …)`.
  - Une lecture dans un gestionnaire devient `n.get()`.
  - Une expression du JSX qui lit l'état devient une fonction (`{() => …}`) qui se met à
    jour seule ; `{n}` seul passe le signal tel quel.
  - L'import de `react` est remplacé par celui de `@naflow/ui`.
  - Une lecture hors du JSX (`const double = n * 2`), un `setN` passé sans être appelé ou
    un état lu dans `href` gardent l'ébauche, avec la raison.
- **`naflow init --natif` convertit les pages simples** (B-101c1). Une page faite de
  balises HTML et de texte, sans hook de React, sans `async` et sans import d'un autre
  fichier, devient un vrai écran `@naflow/ui` au lieu d'une ébauche.
  - Correspondances : `<main>`/`<div>`/`<ul>`… → `Col`, `<h1>`–`<h3>` → `Text` en gras
    (28, 24, 20), `<p>` → `Text`, `<a href>` → `Link`, `<button>` → `Button`, `<hr>` →
    `Divider`.
  - Les attributs sans équivalent (`className`, `style`…) sont retirés et listés en tête de
    l'écran.
  - Une page plus complexe garde son ébauche, qui dit maintenant pourquoi
    (`hook useState (conversion à venir)`).
  - Fonction `naflow_next::convert_page`.
- **`naflow init --natif` : l'app native d'un site Next.js** (B-101b).
  - Dans le dépôt du site, crée l'app TypeScript Naflow dans `mobile/` avec un écran par
    route embarquée, au même chemin que sur le site (`app/produits/[id]/page.tsx`).
  - Chaque écran est une ébauche qui se compile et s'affiche. Elle nomme le fichier
    d'origine et liste en commentaire ce qu'il faut réécrire (`naflow analyser --natif`).
  - Le layout relie les écrans par des `Link`. Les routes connectées et API restent sur le
    site. Le workflow « un APK à chaque push » est ajouté.
- **`naflow analyser --natif` : ce qu'il faut réécrire pour porter un site Next.js en
  natif** (B-101a).
  - Pour les routes embarquées, fichier par fichier (page, layouts, imports locaux) :
    - balises HTML ;
    - hooks de React ;
    - modules de Next.js sans équivalent (`next/image`, `next/head`…) ;
    - fonctions de `next/navigation` absentes de `@naflow/ui` (`notFound`, `redirect`) ;
    - feuilles de style ;
    - composants `async`.

    Chaque point vient avec sa ligne et son remplacement (`<div>` → `Col ou Row`,
    `useState` → `signal`…).
  - Ce qui passe tel quel n'est pas signalé : `next/link`, `useRouter`, `useParams`,
    `usePathname`, les imports de type. Le rapport JSON gagne une liste `native` par route.
  - `naflow init` l'indique après le rapport Next.js.
- **Routes lues dans `app/`, et `next/link` / `next/navigation`** (B-076b2, RFC 0006 R2).
  - Comme Next.js, chaque dossier de `app/` avec un `page.tsx` est un écran, un
    `layout.tsx` enveloppe son dossier, `app/not-found.tsx` gère les adresses inconnues ;
    dossiers `_privés` et `@parallèles` ignorés. `naflow` génère le `<Router>` : rien à
    déclarer.
  - `import Link from "next/link"` et `import { useRouter, useParams, usePathname } from
    "next/navigation"` se compilent tels quels (alias esbuild, `paths` du `tsconfig.json`
    de `naflow new`).
  - `examples/typescript` gagne un deuxième écran, `app/a-propos/page.tsx`.
- **Plusieurs écrans en TypeScript** (B-076b1, RFC 0006 R2) : `<Router>` de `@naflow/ui`
  (écrans, layouts, écran introuvable) sur le routeur Rust.
  - `Link`, `router` / `useRouter()` (`push`, `replace`, `back`, `reset`), `useParams()`
    et `pathname()` / `usePathname()` (réactif, bouton retour compris) gardent les noms de
    Next.js. `page({ params })` : `[id]` donne une chaîne, `[...slug]` un tableau.
  - Pas d'appel JavaScript imbriqué (ADR 0012) : une navigation demandée par le JS est
    appliquée quand il a rendu la main, puis le noyau lui fait construire l'écran. La
    portée JavaScript d'un écran fermé est libérée.
  - Une table de routes invalide (motif mal formé, routes en conflit) s'affiche en message.
- **Layouts du routeur et démo à deux écrans** (B-076a2, RFC 0006 R1).
  - `Routes::layout(motif, |params, children| …)` enveloppe tous les écrans sous ce chemin,
    imbriqués du plus court au plus long. Il reste construit tant qu'on navigue sous lui et
    il est détruit quand plus aucun écran n'est sous lui ; un layout à paramètres est propre
    à ses valeurs. Un layout qui oublie `children` est signalé au démarrage.
  - Le routeur prend la place restante de son parent ; un layout et un écran remplissent
    la sienne, sans `.grow(1.0)` et sans déborder sur leurs voisins.
  - Démo, onglet « Liste » : un tap sur une ligne ouvre son détail (`/elements/[n]`), une
    barre (layout) affiche « ‹ Liste » et l'adresse. Nouvelle capture `5-detail.png`.
- **Plusieurs écrans : crate `naflow-router`** (B-076a1, [RFC 0006](docs/rfc/0006-routeur-ecrans-navigation.md)),
  exposée en `naflow::router`.
  - Routes de Next.js (`/produits/[id]`, `[...slug]`, `[[...slug]]`, groupes) avec leurs
    priorités ; paramètres décodés ; motifs invalides ou en conflit refusés au démarrage.
  - `navigate`, `back`, `replace`, `reset` ; `pathname()` et `depth()` réactifs.
  - L'écran du dessous reste construit (état gardé au retour) ; un écran fermé est détruit
    avec sa portée, sans fuite (vérifié sur 50 allers-retours).
  - Bouton retour : ferme l'écran du dessus, puis l'app ; un écran peut l'intercepter,
    jamais un écran masqué. Écran « introuvable » par défaut ou personnalisé.
- **RFC 0006 : routeur** ([docs/rfc/0006](docs/rfc/0006-routeur-ecrans-navigation.md), B-076).
  Elle décrit plusieurs écrans et des routes par fichiers, avec la syntaxe de Next.js
  (`app/produits/[id]/page.tsx`). La pile, le retour et les transitions vivent en Rust.
  `Link`, `useRouter` et `useParams` gardent les noms de Next.js. Viennent ensuite les
  onglets, les modales et les liens profonds. Phases R1 à R5 ; R1 et R2 débloquent B-101.
- **Routes Next.js qui doivent rester embarquées** (B-013c3).
  - `naflow analyser --embarquee <route>` (répétable) échoue si la route est connectée,
    est une route API ou n'existe plus, avec la raison ; le rapport est écrit avant.
  - L'action GitHub gagne l'entrée `next-embarquees` : une page qui devient connectée sans
    le vouloir (un `cookies()` ajouté, un `generateStaticParams` retiré) arrête le job.
- **Refus de permission gardé d'une session à l'autre sur Android** (B-098c).
  - `permissions::status` rend `DeniedForever` pour une permission déjà refusée qu'Android
    ne laisse plus redemander (avant : `Undetermined`).
  - `request` le conclut en 3 s au lieu de 10.
  - Le repère est effacé dès que la permission est accordée : retirée ensuite dans les
    réglages, elle peut être redemandée.
- **Permission non déclarée refusée tout de suite par le pont** (B-064e, suggéré par la
  session parente).
  - `permissions.request` d'une permission absente du manifeste de l'app est refusée avec
    le code `not_declared` et la ligne à ajouter (`camera = { raison = "…" }` sous
    `[modules]`). Avant, la promesse rendait `"undetermined"` au bout de 10 s.
  - La coque lit les permissions du manifeste au démarrage (`PackageManager`).
  - `naflow check` prévient quand `web.pont` ouvre `permissions.request` sans aucun module à
    permission.
- **Demande de permission depuis un site** (B-064d) : `window.naflow.call("permissions.request",
  "camera")` et `permissions.request` dans `@naflow/bridge`.
  - La promesse est tenue quand l'utilisateur a répondu à la fenêtre du système.
  - La méthode est à ouvrir dans `[web] pont`, avec le module de la permission.
  - Une réponse tardive n'est envoyée qu'à la page qui l'a demandée.
  - `@naflow/bridge` gagne aussi `permissions.status`, avec l'API Permissions comme repli
    dans un navigateur.
- **Demande de permission sur Android** (B-098b2, [ADR 0015](docs/adr/0015-demande-de-permission-android.md)).
  `permissions::request` (et `permissions.request` en TypeScript) affiche la fenêtre du
  système et rend `Granted`, `Denied` ou `DeniedForever`, sur le thread de l'interface.
  - Une permission déjà accordée répond tout de suite, sans fenêtre.
  - La fin de la demande se voit au focus de la fenêtre de l'app : ni `Fragment`, ni
    nouveau code `unsafe`.
- **Retour sur le thread de l'interface** (`naflow_core::ui`, [ADR 0014](docs/adr/0014-file-du-thread-de-l-interface.md),
  B-098b1).
  - Code d'un autre thread (réponse d'Android, travail en arrière-plan) : il confie une
    tâche avec `ui::handle().post(…)`.
  - La tâche s'exécute au début de la frame suivante, sur le thread de l'interface, et
    la boucle d'événements est réveillée.
  - Modules natifs : ils passent par `naflow_modules::ui::poster()`, branché par `naflow`.
  - Prépare la demande de permission sur Android (B-098b2).
- **État des permissions sur Android** (B-098a). `permissions::status` (et
  `permissions.status` en TypeScript) lit l'état réel (`checkSelfPermission`) au lieu de
  répondre « non disponible ».
  - Accordée : `Granted`. Refusée une fois : `Denied` (explication attendue avant de
    redemander). La position est accordée dès que l'approximative l'est.
  - Notifications avant Android 13 : `Granted`, car il n'y a rien à demander.
  - Limite : Android ne distingue pas « jamais demandée » de « refusée définitivement »
    (`Undetermined` pour les deux) tant que la demande elle-même n'est pas branchée
    (B-098b).
- **Rapport Next.js dans l'action GitHub** (B-013c2). Avec la nouvelle entrée `next:
  apps/web`, l'action met le tableau des routes (embarquées, connectées, raisons avec
  fichier et ligne) dans le résumé du job, et le rapport JSON dans la sortie
  `next-report`. `naflow init` remplit `next` quand le dépôt contient une app Next.js.
  Nouvelle option : `naflow analyser --markdown`.
- **`naflow analyser --json`** (B-013c1) : le rapport en JSON, au format stable (version,
  routes, verdicts, raisons avec un `code` et une précision, fichier et ligne, remarques,
  totaux). Il est fait pour les scripts et la CI ; le format est décrit dans
  `docs/guide/next.md`.
- **`naflow analyser` repère les images de `next/image`** (B-013b3). Avec le chargeur par
  défaut, Next.js écrit des adresses `/_next/image`, redimensionnées par son serveur : la
  page est classée connectée, avec la ligne et le remède (`images: { unoptimized: true }`).
  Ne comptent pas : `unoptimized` sur l'image, un SVG, `images.unoptimized` ou un autre
  chargeur dans `next.config`. App Router et Pages Router (`_app` compris), composants
  client suivis. Règles comparées au HTML généré par `next build` 16.5.
- **Méthodes du pont `window.naflow` choisies dans `naflow.toml`** (B-064c) :
  `[web] pont = ["device.info", "clipboard.getString"]`. `pont = []` coupe le pont (aucun
  script injecté) ; sans la clé, la liste par défaut reste. Une méthode inconnue, en double,
  ou une vibration sans `[modules] haptics = true` est refusée avec un message clair. Les
  projets générés et les exemples appellent `naflow_web_android::set_bridge_methods` ; les
  projets existants compilent sans changement.
- **`naflow analyser` suit les alias et les paquets du monorepo** (B-013b2). Il lit les
  `paths` de `tsconfig.json` ou `jsconfig.json` : `baseUrl`, `extends`, commentaires et
  virgules finales acceptés. Il suit aussi les paquets des espaces de travail npm ou Yarn
  (point d'entrée `exports`, `source`, `module`, `main` ou `src/index`) et les
  réexportations. Un `cookies()` caché dans `packages/ui` est donc trouvé, avec un chemin
  relatif au projet.
- **`naflow analyser` lit aussi le Pages Router** (`pages/`, B-013b1). Une page est
  connectée si elle a `getServerSideProps` (même réexporté), `getInitialProps` (dans la page,
  ou dans `_app`, qui touche alors toutes les pages) ou `revalidate` dans `getStaticProps`.
  `pages/api/**` reste sur le serveur. `app/` et `pages/` peuvent coexister. Les verdicts
  ont été comparés à `next build` 16.5 sur un projet de test.
- **Paquet `@naflow/bridge`** (B-015) : les fonctions du téléphone depuis un site web,
  typées. Dans l'app, il passe par le pont `window.naflow` ; dans un navigateur, il a un
  repli sans erreur (vibration, Wake Lock, presse-papiers, `window.open` ; liens dangereux
  refusés partout). Il ne touche pas à `window` au chargement, donc le rendu serveur marche.
  Exemple : le bouton « Ajouter » de `examples/next-nest`.
- La coque web ajoute « Naflow » au user-agent de la WebView : le site sait qu'il est dans
  l'app dès le chargement (`isNaflow()`).
- **Pont `window.naflow` sur Android** (B-064b). Les pages du site dans une coque web
  appellent les modules natifs : `window.naflow.call("haptics.impact", "light")`, une
  promesse ; l'évènement `naflowready` signale que le pont est branché. Après chaque page
  du périmètre, la coque injecte un petit script et donne à la page un port de messages
  réservé à son origine. Il n'y a aucune interface Java visible des iframes. Chaque message
  est jugé en Rust avec l'URL de la page affichée.
- **Pont `window.naflow`, le protocole** (B-064a, crate `naflow-web-bridge`). C'est la
  façon dont le site affiché dans une coque web appellera les modules natifs (haptique,
  liens, presse-papiers…). Chaque message est contrôlé :
  - l'origine : la page doit être dans le périmètre de l'app ;
  - la taille : 16 Kio au plus ;
  - la forme : `{id, method, params}` strict ;
  - la liste blanche : par défaut, rien qui lise des données de l'utilisateur.

  Les refus ont des codes stables (`origin`, `too_large`, `invalid`, `unknown_method`,
  `not_allowed`, `failed`).
- **`naflow init <url>` : l'app mobile d'un dépôt web existant** (B-014b1). À la racine du
  dépôt d'un site (un `package.json`), la commande ajoute `mobile/` : la coque web du site
  déployé, avec le nom, les icônes et la couleur lus sur le site. Elle ajoute aussi
  `.github/workflows/naflow-android.yml` : un APK à chaque push. Le code web n'est pas
  touché, et un workflow existant n'est jamais écrasé. Si elle trouve une app Next.js (à la
  racine ou dans un espace de travail npm), elle montre les routes qui pourront être
  embarquées plus tard.
- **`naflow analyser` : quelles routes d'un projet Next.js vont dans l'app** (B-013a,
  [ADR 0013](docs/adr/0013-parseur-oxc-analyse-next.md)). Pour chaque route de l'App
  Router, la commande dit si la page est **embarquée** (générée au build), **connectée**
  (rendue par le serveur) ou si c'est une route API. Elle donne la raison, le fichier et la
  ligne : `cookies()`/`headers()` même renommés, `searchParams`, action serveur (y compris
  importée par un composant client), `force-dynamic`, `revalidate`, segment dynamique sans
  `generateStaticParams`. Les layouts et les imports locaux (`./`, `@/`) sont suivis. Le
  code est lu par le parseur `oxc` (nouvelle crate `naflow-next`), sans Node.
  Sur `examples/next-nest`, le rapport retrouve exactement les verdicts attendus.
- **Projet de référence Next.js + NestJS** (`examples/next-nest`, B-012). C'est le produit
  type de la RFC 0003 : un front Next.js et une API NestJS, sans aucune trace de Naflow.
  Chaque route illustre un cas de l'analyseur de compatibilité (statique, `generateStaticParams`,
  `cookies()`, action serveur, route API). Les tests vérifient ce que `next build` décide
  et l'API (HTTP, CORS). Un job de CI dédié l'installe depuis son lockfile (sans scripts),
  vérifie les failles connues, le construit et le teste. Dependabot suit ses paquets npm.
- **Icône adaptative Android** (B-011c). `app.icone_adaptative` (avant-plan, PNG carré de
  108 px au moins) et `app.fond_icone` (couleur, blanc par défaut) donnent une icône que le
  lanceur découpe et anime (Android 8 et plus). L'avant-plan est placé avec un retrait de
  11,8 % : la zone utile d'une icône web « maskable » tombe dans la zone sûre d'Android.
  `naflow web` prend l'icône « maskable » du site et sa couleur de lancement ; `naflow check`
  l'affiche. Une icône adaptative seule est refusée sous `android.sdk_min` 26.
- **`naflow web` lit le site** (B-011b). Le nom sous l'icône, l'icône et la couleur de
  lancement viennent du manifeste web du site (`short_name`, `icons`, `background_color`),
  sinon de `<title>` et `apple-touch-icon`. Le téléchargement passe par `curl` : pas de
  client HTTP dans la CLI. Tout est borné et vérifié : http(s) seulement, tailles limitées,
  PNG carré ≥ 48 px, nom nettoyé, couleur `#RGB`/`#RRGGBB`. Un site injoignable ne bloque
  rien, et `--sans-site` le laisse de côté. Essayé sur squoosh.app et excalidraw.com.
- **Garde-fou de performance en CI** (B-003). Le job « Performance (comparée à la
  référence) » compare chaque PR à sa base, et chaque push sur `main` au commit précédent,
  sur la même machine. Il lance chaque côté 9 fois en alternance et garde la meilleure
  médiane, puis échoue au-delà de +25 % (et +0,05 ms) sur une mesure. Le tableau est dans
  le résumé du job et les mesures en artefact. `bench --mesures fichier.tsv` et
  `bench --comparer base pr` sont utilisables en local, et `scripts/bench-comparer.sh`
  fait tout comme la CI.
- **Zone sûre sur iOS** (B-006b) : `safe_area(vue)` et `insets()` reçoivent sur iOS les marges
  de l'encoche, de l'îlot et de la barre d'accueil. winit donne la fenêtre entière et sa
  zone sûre (`safeAreaInsets` de UIKit), et `Insets::from_frames` en déduit les marges.
  C'est testé sur le PC avec des cadres d'iPhone, en portrait et en paysage. **Compilé
  pour iOS, jamais lancé sur un iPhone ni un simulateur** (pas de Mac).
- **Lien de lancement** (B-073e2) : `naflow::modules::linking::initial_url()` en Rust et
  `await linking.getInitialURL()` en TypeScript, comme `Linking.getInitialURL` d'Expo. Une
  app lancée par `monapp://commande/42` peut ouvrir le bon écran au démarrage. Sur
  Android, il est lu par `getIntent().getDataString()`, et l'app reçoit les liens du
  schéma déclaré par `[liens] schema` dans `naflow.toml`. Vérifié sur l'émulateur ; iOS à
  venir.
- **Écran allumé sur Android** (B-073f2) : `keep_awake` (Rust) et `keepAwake`
  (TypeScript) posent `FLAG_KEEP_SCREEN_ON` sur la fenêtre, sur le thread UI Java, par une
  petite classe Java compilée en dex dans `naflow-android` (comme la coque web). La coque
  native confie son activité à `naflow-android` au démarrage, et l'état est réappliqué si
  Android recrée l'activité. ADR 0011 amendé : deuxième bloc `unsafe` de `naflow-android`
  (référence de l'activité). Vérifié sur l'émulateur de la CI.
- **Écran allumé** (B-073f) : `naflow::modules::keep_awake::{activate, deactivate}` en Rust
  et `keepAwake` dans `@naflow/ui`, comme `expo-keep-awake`, avec le téléphone simulé.
  Bureau : sans effet. **Android et iOS ne sont pas encore branchés** (« pas disponible »).
  Sur Android, `AndroidApp::set_window_flags` se bloque tant que winit attend des
  évènements ; il faudra passer par le thread UI Java (B-073f2).
- **Ouverture de liens** (B-073e) : `naflow::modules::linking::open_url` en Rust et
  `await linking.openURL(url)` en TypeScript, comme `Linking.openURL` d'Expo. Un lien est
  vérifié avant d'atteindre le système : `javascript:`, `file:`, `content:`, `intent:`,
  `data:` et quelques autres schémas sont refusés. Sur Android, `Intent.ACTION_VIEW` par JNI
  (sans nouveau bloc `unsafe`), avec l'erreur « aucune app ne sait ouvrir » quand rien ne
  traite le lien. Bureau : `xdg-open`, `open`, `rundll32`. iOS à venir. Les exceptions Java
  gardent désormais leur classe (`naflow_android::Error::java_exception`).
- **Retour haptique** (B-073d) : `naflow::modules::haptics` (`impact`, `notification`,
  `selection`) et `haptics` dans `@naflow/ui`, comme `expo-haptics`. Sur Android, il
  passe par `Vibrator` et `VibrationEffect` (JNI dans `naflow-android`, sans nouveau bloc
  `unsafe`), avec la permission `VIBRATE` ajoutée par `[modules] haptics = true`. Sur le
  bureau, sans effet. Vérifié sur l'émulateur de la CI, dont le vibreur est simulé ; la
  sensation reste à vérifier sur un téléphone. iOS à venir.
- **Presse-papiers sur Android** (B-073b) : `clipboard` (Rust et TypeScript) passe par le
  `ClipboardManager` d'Android. Le JNI des modules est confiné dans une nouvelle crate,
  `naflow-android`, avec un seul bloc `unsafe` justifié (amendement de l'ADR 0011) ;
  `naflow-modules` reste sans `unsafe`. Une app d'essai, `examples/essai-modules`, vérifie
  les modules sur l'émulateur Android de la CI à chaque push.
- **Presse-papiers** (B-073a) : `naflow::modules::clipboard::{get_string, set_string}`
  en Rust, `await clipboard.getString()` / `clipboard.setString(texte)` en TypeScript
  (`@naflow/ui`). Le téléphone simulé a son presse-papiers (`set_clipboard`, `clipboard`).
  Sur le bureau, le presse-papiers est propre au programme. **Android et iOS ne sont pas
  encore branchés** : l'appel y renvoie « pas disponible ».
- **Demande de permission depuis TypeScript** (B-100b) : `await permissions.request("camera")`
  dans `@naflow/ui` affiche la demande du système et donne la réponse. Une erreur rejette la
  promesse. Le pont est `__naflow.nativeAsync`, qui répond par un rappel sur le thread de
  l'interface. Testé avec le téléphone simulé, y compris en TSX compilé par esbuild.
- **Zone sûre** (B-006a) : `safe_area(vue)` décale l'écran des bords cachés (encoche,
  barre d'état, barre de navigation). `insets()` est un signal des marges, et
  `Headless::set_safe_area` simule un téléphone dans les tests. Sur Android, les marges
  viennent du rectangle de contenu de la fenêtre et sont mises à jour à chaque
  redimensionnement. La démo s'en sert ; ses captures sont inchangées, puisque les marges
  valent zéro sans téléphone. iOS reste à câbler (B-006b).
- **Modules natifs depuis TypeScript** (B-100a) : `device.info()`, `application.info()`
  et `permissions.status(…)` s'importent de `@naflow/ui`, typés. Ils passent par les
  mêmes modules Rust qu'une app en Rust (pont `__naflow.native`), et le téléphone simulé
  des tests leur répond. Une erreur devient une exception JavaScript.
- **Mesures de la couche TypeScript** (B-016b) : `cargo run -p naflow-js --release
  --example bench` compare le même écran en JavaScript (QuickJS) et en Rust. Un tap coûte
  le même temps dans les deux cas (≈ 0,01 ms). Le démarrage coûte +0,3 ms pour un
  compteur et +2,5 ms pour 1 000 éléments. L'APK TypeScript pèse environ 1,6 Mo de plus.
  Résultats et méthode dans `docs/performance.md`.
- **Apps en TypeScript/JSX rendues en natif** (RFC 0004 P0–P1, [ADR 0012](docs/adr/0012-typescript-quickjs-reactivite-cote-js.md),
  B-016) : pas de WebView ; le noyau Rust dessine de vrais éléments.
  - Crate `naflow-js` : QuickJS embarqué. La description JSON de l'interface devient des
    éléments natifs, et les valeurs réactives des cellules : seul le nœud concerné est
    mis à jour. Aucun code `unsafe` ; une erreur JS affiche un écran d'erreur lisible.
  - Paquet `@naflow/ui` (`packages/naflow-ui`) : signaux, effets, mémos (façon SolidJS) ;
    `Col`, `Row`, `Text`, `Button`, `TextInput`, `Show`, `For`… ; runtime JSX ; types
    complets (`<div>` et les fautes de frappe sont signalés dès l'éditeur).
  - Structure imposée, calquée sur Next.js : `app/page.tsx`, `app/layout.tsx`,
    `components/`, `lib/`.
  - CLI : `naflow new --typescript`, `naflow dev`, compilation esbuild (version épinglée)
    avant chaque build, en-têtes du NDK pour QuickJS sur Android, Node et libclang
    vérifiés par `doctor`.
  - Exemple `examples/typescript` : types, exécution de bout en bout (taps et saisies) et
    APK vérifiés en CI ; lancé sur émulateur Android 14.
  - Guide : [docs/guide/typescript.md](docs/guide/typescript.md).
- **Bouton retour d'Android dans le noyau** (B-005) : `on_back(|| -> bool)` (dans le
  prélude), `Event::Back`, `App::back()`, `Headless::back()`. Le champ de saisie actif
  perd d'abord le focus, puis les gestionnaires sont essayés du plus récent au plus ancien
  et disparaissent avec leur écran ; si personne ne traite le retour, l'app se ferme. La
  démo revient à l'accueil depuis un autre onglet. Corrige au passage un défaut : winit
  marquait la touche retour comme traitée, si bien qu'elle ne faisait rien dans une app
  native. Vérifié sur l'émulateur Android 14 de la CI (la touche retour ferme la démo).
- **Icône de l'app Android** depuis `naflow.toml` (B-011a) : `icone = "assets/icone.png"`
  devient l'icône du lanceur (`@mipmap/ic_launcher`). `naflow sync` et `naflow build`
  vérifient le PNG (format, carré, au moins 48 px), le placent dans le dossier de densité
  qui correspond à sa taille (`.naflow/android/res/`, généré et ignoré par git) et
  déclarent les ressources dans `Cargo.toml`. `naflow check` affiche l'icône et signale
  une icône de moins de 512 px. Jusqu'ici, `app.icone` était validé mais pas utilisé.
  L'exemple `examples/web-shell` a une icône, et la CI vérifie qu'elle est dans l'APK.
- **`naflow web <url>` : un site dans une app Android en une commande** (B-010). La
  commande crée un projet « coque web » (nom tiré de l'adresse, `naflow.toml` avec la
  section `[web]`, `Cargo.toml` déjà synchronisé, tests de la coque, workflow GitHub qui
  produit l'APK) puis construit l'APK signé. `naflow new <nom> --web <url>` crée seulement
  le projet. L'adresse est validée avant d'écrire quoi que ce soit (`https://`, ou `http://`
  pour le développement local). La CI construit ainsi l'APK d'un site et vérifie que la
  coque y est embarquée.
- Coque web : **écran de lancement aux couleurs de l'app** (B-004f). La couleur
  `[ecran_de_lancement] fond` de `naflow.toml` peint la fenêtre et la WebView avant le
  premier rendu de la page (plus de flash blanc), et reste visible derrière une page sans
  fond. API : `naflow_web_android::run_with(app, coque, ShellOptions { background_argb })`,
  `AppConfig::launch_background()`, `Color::to_argb()`. L'essai sur émulateur vérifie la
  couleur à l'écran (pixel lu sur une capture).
- Essai de la coque web sur émulateur étendu (B-004g) : nouvelle app d'essai
  `examples/web-shell-essai` et son site de test (`site/`), servi par la CI sur la
  machine hôte ; la CI ne sollicite plus de site extérieur. Le scénario vérifie aussi un
  lien du périmètre ouvert dans l'app, le retour dans l'historique, un lien hors
  périmètre qui ne se charge pas dans l'app, et le passage en arrière-plan puis le retour
  dans le même processus.
- CI : nouveau job **« Coque web sur émulateur (Android 14) »** (B-004e). Un émulateur
  x86_64 accéléré par KVM, piloté par les seuls outils officiels du SDK (aucune action
  tierce), lance l'APK de `examples/web-shell`. `scripts/essai-emulateur-coque-web.sh`
  vérifie que l'app démarre sans plantage ni ANR, que la WebView affiche la page (texte lu
  par uiautomator), que la coque ne journalise aucune erreur et que le bouton retour ferme
  l'app ; capture d'écran, arbre d'interface et journaux publiés en artefact.
- `examples/web-shell` est construit pour `arm64` et `x86_64` (émulateurs).
- Coque web Android (B-004c) : le **bouton retour** remonte l'historique du site, puis
  ferme l'app ; la WebView est mise en **pause** quand l'app passe en arrière-plan
  (JavaScript, minuteries, médias), reprise au retour, et libérée à la destruction.
- CI : le job « APK Android » construit aussi l'APK de la coque web (`examples/web-shell`),
  le publie en artefact et vérifie avec `scripts/verifier-apk-coque-web.sh` que la classe
  Java y est embarquée et intègre (taille et somme Adler-32 du dex, classe `WebShell`,
  permission `INTERNET`). Un APK construit sans `javac` ni `d8` n'aurait pas de coque :
  la CI le refuse désormais (B-004d).
- **Coque web Android** (B-004b, RFC 0002, [ADR 0011](docs/adr/0011-coque-web-android-dex-embarque.md)) :
  crate `naflow-web-android`. `naflow_web_android::run(app, coque)` affiche le site dans une
  WebView plein écran ; chaque navigation est décidée en Rust par `WebShell::decide` : les
  pages du périmètre restent dans l'app, le reste part dans le navigateur ou l'app du
  système (Intent `ACTION_VIEW`), les schémas dangereux sont refusés. La partie Java
  (~80 lignes) est compilée en dex au build par `javac` + `d8`, **sans Gradle**, et chargée
  en mémoire. Exemple : `examples/web-shell` (URL lue dans son `naflow.toml`). Non testé sur
  appareil.
- **Traçabilité binaire ↔ code** (B-002) : `naflow build android` grave dans l'app le
  commit git (`-dirty` si des modifications ne sont pas commitées) et la date du build
  (`SOURCE_DATE_EPOCH` respecté). Ils sont écrits dans les journaux au démarrage et lisibles
  par `application::info()` (champs `commit` et `build_date`, résumé `summary()`).
- `naflow add <module> [--raison "…"]` : active un module natif dans `naflow.toml`
  (l'équivalent de `npx expo install`). La raison est exigée pour les données sensibles ;
  les commentaires du fichier sont gardés, le résultat est revalidé, et les permissions
  Android sont mises à jour dans `Cargo.toml`.
- **Action GitHub Naflow** (`action.yml`) : un APK signé à chaque push, dans la CI du dépôt
  de l'app, l'équivalent d'EAS Build sans service tiers (B-014). Elle installe la CLI et
  cargo-apk, lance `naflow doctor --corriger` puis `naflow build android`. La clé de
  publication est fournie en secret et supprimée après le build. Sorties : `apk` et
  `signature`. `naflow new` génère le workflow `.github/workflows/android.yml`. Guide :
  [docs/deploiement/github-actions.md](docs/deploiement/github-actions.md).
- **CLI `naflow`** (crate `naflow-cli`, RFC 0001 et 0005, B-071), l'équivalent d'Expo CLI :
  - `new` : un projet prêt à lancer et à tester (app, test d'interface, `naflow.toml`) ;
  - `doctor` : vérifie Rust, les cibles, cargo-apk, Java, le SDK, le NDK, la plateforme et
    `adb`, avec la commande qui corrige chaque problème ; `--corriger` lance celles qui
    peuvent l'être sans risque ;
  - `check` : valide `naflow.toml` ;
  - `sync` : génère le bloc Android de `Cargo.toml` depuis `naflow.toml`, avec une mise à
    jour vérifiée qui ne touche pas au reste du fichier ;
  - `build android` : APK signé ;
  - `run android` : installe, lance et affiche les journaux sur le téléphone branché.

  Deux dépendances seulement, aucun code `unsafe`. Guide : [docs/guide/cli.md](docs/guide/cli.md).
- `naflow.toml` : `[android] architectures = ["arm64", "x86_64"…]` (par défaut `arm64`),
  écrit dans `build_targets` de cargo-apk.
- Crate `naflow-modules`, exposée en `naflow::modules` : le socle des **modules natifs**
  façon `expo-*` (RFC 0005, B-072). Elle comprend :
  - un trait `Backend` avec des backends Android, iOS, bureau et un **téléphone simulé**
    (`MockBackend`) pour des tests déterministes sans appareil ;
  - les **permissions typées** (`Undetermined`, `Granted`, `Denied`, `DeniedForever`) ;
  - les modules `device` (système, version, fabricant, modèle, émulateur) et `application`
    (identifiant, nom, version, build).

  Aucun code `unsafe`. `naflow::main!` enregistre la version du `Cargo.toml` de l'app.
  Guide : [docs/guide/modules.md](docs/guide/modules.md).
- Crate `naflow-config` : **`naflow.toml`**, la configuration d'une app en un seul fichier
  (équivalent de `app.json` d'Expo, RFC 0005 P0, B-070). Elle couvre :
  - l'identité de l'app, l'écran de lancement et l'orientation ;
  - les modules natifs, dont la liste décide des permissions (catalogue de 44 modules) ;
  - les liens profonds, la coque web et les réglages Android.

  Toutes les erreurs sont signalées en une fois, en français, avec le numéro de ligne et une
  suggestion (« vouliez-vous dire « camera » ? »). La crate génère les métadonnées
  `cargo-apk` (manifeste Android) et l'`Info.plist` iOS. Sécurité par défaut :
  - permissions minimales ;
  - raison obligatoire pour les modules sensibles ;
  - secrets refusés (jetons GitHub, clés Stripe, AWS, Google, clés privées…) ;
  - trafic HTTP clair interdit, sauf en développement local ;
  - chemins de ressources confinés au projet.
- `examples/demo/naflow.toml`, vérifié par un test contre le `Cargo.toml` de la démo.
- Crate `naflow-web`, première étape de la coque web (RFC 0002, B-004) : `WebShell`
  (URL de départ, périmètre au sens du Web App Manifest) et `WebShell::decide`, qui dit
  pour chaque lien s'il reste dans l'app, part dans le navigateur ou le système
  (`tel:`, `mailto:`…), ou est refusé (`javascript:`, `data:`, `file:`, `intent:`…).
- RFC 0003 : du dépôt GitHub (Next.js, NestJS, TypeScript) à l'app mobile en un clic.
- RFC 0004 : écrire une app Naflow en TypeScript (et d'autres langages), noyau en Rust.
- RFC 0005 : parité Expo et au-delà (`naflow.toml`, modules natifs, routeur, CLI,
  rechargement à chaud, OTA signées, publication sur les stores) dans n'importe quel
  langage (Rust, TypeScript, puis Kotlin, Swift, Python… via `naflow-ffi`).
- ADR 0010 : le noyau reste en Rust ; les autres langages s'y branchent par des couches.
- Agent d'amélioration continue : `CLAUDE.md` (consignes des agents), `docs/agent/`
  (fonctionnement, priorités du propriétaire, backlog priorisé, journal).
- `scripts/install-deps-linux.sh` : installe en une commande les outils de développement
  (SDK/NDK Android, cargo-apk, cibles Rust, Vulkan logiciel).

### Corrigé
- **Une app TypeScript respecte la zone sûre** (encoche, barre d'état, indicateur
  d'accueil). Sur le simulateur iPhone, le titre de l'exemple passait sous l'horloge et la
  Dynamic Island. L'interface de `naflow_js::app` est maintenant placée dans `safe_area`,
  comme la démo Rust ; sur le bureau, rien ne change.
- **Sur iOS, l'app couvre tout l'écran** : la taille de fenêtre du bureau (400×820 points)
  lui était appliquée, d'où une bande noire en bas sur un iPhone plus grand (vu sur le
  simulateur). La taille de `Config` ne vaut plus que sur desktop, comme sa doc le disait.
- **Type de `isEmulator` dans `@naflow/bridge`** : `boolean | null` au lieu de `boolean`.
  Le téléphone renvoie `null` quand le système ne le dit pas (bureau), et le pont transmet
  cette valeur telle quelle.
- **`tsc` accepte `fetch` dans une app TypeScript** (B-106f). `@naflow/ui` installait
  `fetch`, `Headers` et `Response` globaux sans les déclarer pour TypeScript : une page qui
  les appelait sans import (le code d'un site, une page convertie par `init --natif`) était
  refusée par `tsc` (« Cannot find name 'fetch' »). Ils sont maintenant déclarés, avec
  `RequestInit`, et un fichier de types de la CI le vérifie.
- **`naflow init --natif` ne s'arrête plus sur un `fetch` vers une IP** (B-106d1b,
  signalé par une relecture).
  - Un hôte qui ne peut pas se déclarer (une adresse IP, un nom sans point, une adresse mal
    formée) faisait échouer toute la commande. Il est maintenant écarté et signalé, dans le
    terminal et en tête de l'écran, et les autres hôtes sont déclarés.
  - Après cet échec, `mobile/` restait à moitié créé (écrans écrits, sans `naflow.toml`
    complet ni workflow), alors que le message disait « rien n'a été modifié ». L'app est
    maintenant préparée dans un dossier temporaire, renommé à la fin : en cas d'erreur,
    rien n'est écrit.
  - L'hôte d'une adresse est lu par le parseur d'URL du WHATWG (crate `url`, celui de
    `fetch`) au lieu d'un découpage à la main : minuscules, punycode, IP reconnues.
- **`naflow init --natif` ne tait plus un comportement perdu** (B-105a). Un attribut de
  comportement sans équivalent (`onSubmit`, `type="submit"`, `required`, `onChange`…)
  était rangé parmi les « attributs retirés (styles) ». Il est maintenant signalé à part :
  « ⚠️ Comportements perdus » en tête de l'écran, et une ligne par écran dans le terminal.
- **Identifiant provisoire toujours valide** (B-103, signalé par la session parente).
  Dans un dossier nommé d'après un mot réservé de Java (`class`, `new`, `int`…), `naflow
  init` s'arrêtait sur « com.example.class contient un mot réservé de Java ». L'identifiant
  provisoire devient `com.example.classapp`. Un nom qui commence par un chiffre donne
  `com.example.app1site`. `naflow new` et `naflow web` en profitent aussi.
- **Une zone défilante masquée garde sa position** (trouvé avec B-076a2). Avant, masquée
  (`hidden`, écran du dessous d'un routeur), sa taille nulle ramenait le défilement en haut :
  au retour du détail, la liste de la démo repartait du début.
- Demande de permission sur Android (B-098e) : une fenêtre fermée sans choix (retour,
  toucher à côté) était prise pour un refus définitif (`DeniedForever`, repère « déjà
  refusée » posé), alors qu'Android la réaffiche à la demande suivante. Elle rend
  maintenant `Undetermined`. Le refus définitif n'est conclu qu'après un refus déjà connu.
- Demande de permission sur Android (B-098d) : sur un téléphone lent, la fenêtre du système
  peut mettre plus de 3 s à s'afficher, et la première demande rendait alors
  `DeniedForever` à tort. Une fenêtre qui s'affiche dans les 10 s est maintenant suivie
  jusqu'à la réponse ; sans fenêtre, l'état est relu sans conclure au refus définitif.
- CI, comparaison des performances : la copie de travail pouvait réutiliser des crates
  compilés depuis la révision de référence (même dossier `target`, sources de la référence
  plus récentes). La comparaison mesurait alors en partie la référence des deux côtés. Les
  sources sont maintenant remises à jour avant le build de la copie de travail.
- `naflow analyser` lit le JSX des fichiers `.js` et `.mjs`, comme Next.js. Avant, une page
  `page.js` avec du JSX était classée « fichier illisible », donc connectée.
- **Une erreur dans les classes Java des coques Android fait échouer la compilation**
  (B-047). Quand `javac` ou `d8` sont installés mais échouent, `naflow-web-android` et
  `naflow-android` s'arrêtaient avec un dex vide, sans le dire : l'APK partait sans pont ni
  fonctions Java. La compilation échoue maintenant avec le message de l'outil. Sans SDK
  Android, le comportement ne change pas (dex vide et raison affichée).
- iOS : la surface de rendu était d'abord dimensionnée à la zone sûre (`inner_size`), puis
  à la fenêtre entière au premier redimensionnement. Elle prend maintenant tout de suite
  toute la fenêtre (`outer_size`, comme les évènements `Resized` d'iOS).
- Apps TypeScript : les suites de promesses (`.then`, `await`) ne s'exécutaient jamais. Une
  fonction `async` s'arrêtait à son premier `await`, car le moteur ne lançait pas les tâches
  en attente de QuickJS. Il le fait maintenant après chaque passage dans le JavaScript, et
  une promesse rejetée sans gestionnaire est journalisée.
- Coque web Android : rouverte après le bouton retour (ou relancée depuis une autre app),
  l'app affichait un **écran noir**. Android avait créé une nouvelle instance de l'activité
  dans le même processus, et la coque refusait de se relancer (« déjà lancée »). La
  configuration est désormais remplaçable, la classe Java chargée une seule fois, et le
  cycle de vie ne touche que la WebView de son activité. Trouvé par l'essai sur émulateur.
- Coque web Android : la WebView s'affiche dans **sa propre fenêtre** (Dialog plein
  écran). Posée dans la fenêtre de la `NativeActivity`, qui appartient au code natif
  (`takeSurface`, `takeInputQueue`), elle n'aurait été ni dessinée ni touchable. Les
  entrées qui arrivent à la fenêtre native sont rendues au système comme non traitées
  (sinon l'app se bloque). Défaut déduit de la documentation Android, non observé faute
  d'appareil.

### Sécurité
- **`naflow analyser` et `naflow init --natif` : un nom venu du dépôt ne pilote plus le
  terminal** (B-104). Les rapports texte, Markdown et `--natif`, la liste des routes non
  embarquées et le résumé de `init --natif` recopiaient tels quels les noms de dossiers et
  les imports. Une séquence d'échappement ANSI (ESC) ou une marque bidirectionnelle
  (U+202E…) dans un nom de fichier pouvait maquiller la sortie. Ces caractères, les autres
  caractères de contrôle et U+2028/U+2029 s'écrivent maintenant `\u{…}`
  (`naflow_next::display_safe`). La sortie JSON, déjà échappée, ne change pas.
- **`naflow init --natif` : un nom venu du dépôt ne sort plus d'un commentaire** (B-102,
  signalé par la session parente). Les noms de dossiers et de fichiers, les imports et les
  adresses sont recopiés dans des commentaires `//` du code généré. Un saut de ligne (permis
  dans un nom de fichier sous Linux), `\r` ou U+2028/U+2029 en sortait et pouvait injecter du
  code dans l'écran généré. Ces caractères sont maintenant écrits `\u{…}`. Les chaînes
  JavaScript étaient déjà échappées.
- **`naflow analyser` et `naflow init` ne lisent rien hors du dépôt analysé** (B-066).
  Un `tsconfig.json` malveillant (alias `paths`, `extends`), un import en `../` ou un lien
  symbolique ne peuvent plus faire lire de fichier hors de la racine (celle du monorepo,
  sinon le projet ; chemins canonicalisés). La route est alors classée connectée par
  prudence. La recherche du monorepo s'arrête au dépôt git, les dossiers de routes en lien
  symbolique ne sont pas parcourus, et les tailles lues sont plafonnées (2 Mio par source,
  256 Kio par configuration). Signalé par une relecture de la PR #51.
- WebView de la coque : pas d'accès aux fichiers ni aux content providers, pas de contenu
  mixte ; une erreur dans la décision de navigation la **refuse**. Seule exception à
  `forbid(unsafe_code)` : deux blocs `unsafe` JNI justifiés dans `naflow-web-android`.
- `SECURITY.md` : comment signaler une faille, et ce qui protège Naflow.
- CI : job « Sécurité » (cargo-deny : failles RustSec, licences, sources, versions joker ;
  règles dans `deny.toml`) ; Dependabot pour les crates et les actions GitHub.
- CI et release : actions GitHub épinglées par empreinte de commit, jeton en lecture
  seule par défaut, jeton retiré de `.git/config` pendant les compilations, secrets de
  signature limités à l'étape qui signe, plus de cache partagé dans les builds de release,
  publication séparée de la compilation.
- `#![forbid(unsafe_code)]` dans toutes les crates ; le dernier bloc `unsafe` (exécuteur
  de `naflow-render`) est remplacé par `Waker::noop()`.
- `naflow-web` : `http://` non chiffré refusé hors développement local
  (`ConfigError::InsecureUrl`).
- `scripts/install-deps-linux.sh` vérifie l'empreinte SHA-256 du SDK Android ; `cargo-apk`
  est installé en version épinglée (0.10.0).
- `serde` 1.0.229 (version retirée de crates.io) remplacée par 1.0.230.
- Démo : `uses_cleartext_traffic = false` dans le manifeste Android (trafic HTTP clair interdit).

### Modifié
- `naflow-modules` a une fonctionnalité `json` : les modules appelés par leur nom, en JSON.
  C'est la table commune de `@naflow/ui` (`naflow-js`, qui ne garde plus sa propre copie) et
  du pont `window.naflow`.
- `[modules] keep_awake = true` n'ajoute plus la permission `WAKE_LOCK` au manifeste :
  le drapeau de la fenêtre n'en demande aucune (moindre privilège).
- Le job CI « APK Android » utilise l'action Naflow (`uses: ./`) sur la démo, comme le ferait le dépôt d'une app.
- Qualité : tout le code est formaté (`rustfmt.toml`, 120 colonnes) et sans remarque de clippy ; un nouveau job CI « Qualité » vérifie `cargo fmt --check` et `cargo clippy -D warnings` (B-001).
- La démo et `scripts/build-android.sh` passent par la CLI : le bloc Android de
  `examples/demo/Cargo.toml` est généré depuis son `naflow.toml`. La CI vérifie qu'il est à
  jour, lance `naflow doctor`, et construit l'APK d'un projet tout neuf créé par `naflow new`
  (dont elle lance aussi les tests).
- Consignes de l'agent : il traite les PR Dependabot (notes de version lues, fusion si CI verte), ne lance jamais « Publier une version » et n'affaiblit jamais la sécurité.
- Publication en un clic : workflow « Publier une version » (onglet Actions de GitHub) qui
  vérifie, versionne, tague, construit l'APK et crée la release ; `release.yml` devient
  réutilisable. `scripts/release.sh` met aussi à jour la version des dépendances internes.
- Priorités du propriétaire (sécurité, parité Expo, multi-langage, simplicité, agent
  autonome), backlog (sécurité B-060…B-065, Expo B-070…B-092, langages B-095…B-097) et
  feuille de route mis à jour (nouvelle étape 0.9).
- Feuille de route : priorité au passage web/TypeScript → mobile (coque WebView en 0.2,
  dépôt Next.js → APK en 0.3).
- CI : la compilation iOS est vérifiée sur Linux (les runners macOS de GitHub étaient
  indisponibles) ; `actions/checkout@v5`.

## [0.1.0] - 2026-12-08

Première version : les fondations du moteur, de la réactivité jusqu'à l'APK Android.

### Ajouté

#### `naflow-reactive`, réactivité à grain fin
- `signal`, `Signal::{get, set, update, with, set_if_changed, get_untracked…}` (type `Copy`).
- `effect`, `memo` (ne notifie que si la valeur change), `batch`, `untrack`, `on_cleanup`.
- Scopes propriétaires (`create_root`, `create_child_scope`, `Owner::dispose`, `Owner::run_in`) :
  libération automatique des effets et signaux d'une vue détruite.
- Détection des boucles d'effets infinies.

#### `naflow-core`, moteur d'interface
- Arbre de nœuds retenu, avec mises à jour ciblées.
- Layout flexbox et grid (taffy 0.16) avec la sémantique de React Native.
- Texte avec cosmic-text 0.19 : police Inter embarquée, repli sur les polices système
  Android et iOS, emoji couleur, style hérité.
- Widgets : `col`, `row`, `stack`, `el`, `card`, `scroll`, `hscroll`, `spacer`, `divider`,
  `empty`, `text`, `button`, `button_tonal`, `text_input`, `toggle`, `image`.
- Vues dynamiques : `dynamic`, `show`, `for_each` (diff par clé), `virtual_list`.
- Plus de 80 modificateurs (taille, espacement, flex, position, fond, coins, bordure, ombre,
  opacité, clip, transformations, retour visuel à l'appui, texte, événements).
- Gestes : seuil de toucher, défilement inertiel, rebond élastique façon iOS, indicateur de
  défilement, arrêt de l'inertie au toucher.
- Saisie de texte UTF-8 : curseur, effacement, flèches, Début/Fin, défilement horizontal.
- Animations : `animated` avec `Transition::{spring, bouncy, ease, Instant}`, sur `f32`,
  `Color` et `Point`.
- Thème par défaut inspiré de Material 3 (`theme::*`).

#### `naflow-render`, rendu GPU
- wgpu 31 : Vulkan, Metal, DX12 et GLES.
- Ubershader WGSL unique, **1 draw call instancié par frame** : rectangles arrondis SDF
  avec bordure, ombres gaussiennes, glyphes monochromes et couleur, images, clip arrondi
  par instance.
- Atlas de glyphes et d'images (2048², etagere), réinitialisés automatiquement quand ils
  sont pleins.
- Rendu hors écran (`Offscreen`) pour les tests et les captures.

#### `naflow-shell`, plateformes
- winit 0.30 : un seul chemin de code pour Android (NativeActivity, sans Java ni Kotlin),
  iOS, macOS, Windows et Linux.
- Surface GPU recréée au retour au premier plan et libérée en arrière-plan.
- `ControlFlow::Wait` : 0 frame dessinée au repos.
- Clavier virtuel, souris, molette, tactile (un doigt), clavier physique.
- Version de Naflow écrite dans les logs au démarrage.

#### `naflow`, façade
- `prelude`, macro `naflow::main!` (points d'entrée desktop, iOS et Android), `load_image`.
- `naflow::VERSION`.
- Mode headless (`naflow::headless::Headless`) : horloge simulée, gestes, rendu GPU réel,
  captures PNG.

#### Démo, tests et outils
- Application de démonstration : compteur, animations, tâches, liste de 100 000 lignes.
- 8 tests d'interface de bout en bout et 6 tests unitaires de réactivité.
- Micro-benchmarks (`--bin bench`) et générateur de captures (`--bin screenshots`).
- `scripts/build-android.sh` : APK ARM64 signé (clé de développement générée).
- `scripts/build-ios.sh` : build et lancement sur le simulateur iOS (non testé, il faut un Mac).
- `scripts/release.sh` : préparation d'une version (version, CHANGELOG, tag).
- CI GitHub Actions : tests, vérification des 6 cibles, APK ; release automatique sur tag.

#### Documentation
- README, vision, architecture, guides (démarrage, API, tests), déploiement Android et iOS,
  performance, matrice de vérification, feuille de route.
- 9 ADR (décisions d'architecture) et 2 RFC (CLI `naflow`, site web → app).
- VERSIONING, CONTRIBUTING et ce CHANGELOG.

### Vérifié
- Compilation : `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`,
  `aarch64-apple-ios`, `aarch64-apple-ios-sim`, `aarch64-apple-darwin`,
  `x86_64-pc-windows-msvc`, `x86_64-unknown-linux-gnu`.
- APK : 4,2 Mo, minSdk 26, targetSdk 34, `versionCode` 16777472.
- Non testé sur un appareil réel (voir [docs/verification.md](docs/verification.md)).

[Unreleased]: https://github.com/Quentindurant/Naflow/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/Quentindurant/Naflow/releases/tag/v0.1.0
