# Projet Next.js : ce qui peut aller dans l'app

`naflow analyser` lit un projet Next.js (App Router `app/` et Pages Router `pages/`) et dit, **route par route**, ce que
l'app mobile peut en faire ([RFC 0003](../rfc/0003-depot-github-vers-app.md)) :

| Verdict | Sens |
|---|---|
| ✅ **embarquée** | La page est générée au build : ses fichiers peuvent être mis dans l'app et s'afficher sans serveur, même hors ligne. |
| 🌐 **connectée** | La page est rendue par le serveur Next.js (à chaque requête, ou régénérée) : l'app la charge en ligne. |
| 🔌 **serveur** | Route API (`route.ts`, `pages/api/…`) : du code serveur, qui reste sur le serveur. |

```bash
naflow analyser                 # dans le dossier du projet Next.js (celui qui contient app/ ou src/app/)
naflow analyser apps/web        # dans un monorepo
```

Exemple, sur le projet de référence [`examples/next-nest`](../../examples/next-nest) :

```
✅ /               embarquée
🔌 /api/sante      serveur (route API)
🌐 /commandes/[id] connectée
     ↳ segment `[id]` sans `generateStaticParams` : valeurs inconnues au build — app/commandes/[id]/page.tsx:1
🌐 /compte         connectée
     ↳ `cookies()` dépend de la requête — app/compte/page.tsx:5
🌐 /contact        connectée
     ↳ action serveur (`"use server"`) — app/contact/page.tsx:1
✅ /produits       embarquée
✅ /produits/[id]  embarquée
3 embarquée(s), 3 connectée(s), 1 route(s) API sur le serveur
```

Rien n'est installé ni exécuté : le code est lu par un parseur TypeScript/JSX
([ADR 0013](../adr/0013-parseur-oxc-analyse-next.md)), sans Node ni `npm install`.

## Ce qui rend une route connectée

| Trouvé dans la page, ses layouts ou les fichiers qu'ils importent | Raison |
|---|---|
| `cookies()`, `headers()`, `draftMode()` (`next/headers`), `connection()` (`next/server`), `unstable_noStore()` (`next/cache`), même renommés à l'import | Dépend de la requête |
| `searchParams` dans les paramètres de la page ou `props.searchParams` | Paramètres de l'adresse |
| `"use server"` : fonction de la page, ou module importé (même par un composant client) | Action serveur |
| `export const dynamic = "force-dynamic"` | Rendu forcé à chaque requête |
| `export const revalidate = 60` (toute valeur sauf `false`) | Régénération par le serveur (ISR) |
| `[id]`, `[...slug]`, `[[...slug]]` sans `generateStaticParams` (dans la page, ou un layout du segment ou plus profond) | Valeurs inconnues au build |
| `<Image>` ou `getImageProps` de `next/image` (aussi `next/legacy/image`, même dans un composant client), sans `images.unoptimized` dans `next.config` | Image redimensionnée par le serveur (`/_next/image`) : absente des fichiers générés, elle ne s'afficherait pas sans serveur |
| Fichier illisible pour le parseur | Classée connectée par prudence |

Les images ne comptent pas quand elles ne passent pas par le serveur : `unoptimized` sur
l'image, `src` en `.svg` (Next.js les sert telles quelles), ou dans `next.config` :
`images: { unoptimized: true }`, ou un autre chargeur (`loader: "custom"` et `loaderFile`,
Cloudinary…), dont les adresses mènent ailleurs. Ces règles ont été comparées au HTML que
génère `next build` 16.5. Même avec `output: "export"`, Next.js écrit des adresses
`/_next/image` sans créer les fichiers : il faut `unoptimized`.

Ne comptent pas : un appel dans un commentaire ou une chaîne, un composant `"use client"`
(il ne peut pas lire la requête), une page en `dynamic = "force-static"` (Next.js y rend
`cookies()` et `searchParams` vides). Un `fetch` vers une API (NestJS…) n'empêche pas
d'embarquer : l'app appelle l'API comme le site.

Les imports suivis sont :
- les chemins relatifs ;
- les alias de `tsconfig.json` ou de `jsconfig.json` (`paths`, `baseUrl`, `extends` d'un
  fichier du projet ; commentaires et virgules finales acceptés). Sans `paths`, `@/` est
  supposé vers la racine ou `src/`, comme le crée `create-next-app` ;
- les paquets du monorepo (`workspaces` npm ou Yarn). Leur point d'entrée est `exports`,
  `source`, `module` ou `main`, sinon `index` ou `src/index` ; un `dist/` absent est ignoré.
- les réexportations (`export … from`).

Les dossiers `(groupe)` n'apparaissent pas dans l'adresse ; les dossiers `_privés`, les
emplacements parallèles `@slot` et les routes d'interception `(.)` ne sont pas des routes.

## Pages Router (`pages/`)

| Trouvé dans la page | Verdict |
|---|---|
| Rien, ou `getStaticProps` (avec `getStaticPaths` pour une route dynamique) | embarquée |
| Route dynamique sans données (`pages/commandes/[id].tsx`) | embarquée : Next.js la génère au build et le client lit les paramètres |
| `getServerSideProps` (même réexporté : `export { getServerSideProps } from "…"`) | connectée |
| `getInitialProps` dans la page, ou dans `_app` (alors **toutes** les pages) | connectée |
| `revalidate` retourné par `getStaticProps` (sauf `false`) | connectée (régénération par le serveur) |
| `pages/api/**` | serveur |
| `<Image>` de `next/image` dans la page, `_app` ou leurs imports (mêmes règles qu'au-dessus) | connectée (toutes les pages si c'est dans `_app`) |

`_app`, `_document` et `_error` ne sont pas des routes. Les règles ont été comparées à ce
que décide `next build` 16.5 sur un projet de test : verdicts identiques, sauf la page en
ISR (`revalidate`), pré-rendue par Next.js mais classée connectée parce que le serveur la
régénère.

## Dépôt non fiable

`naflow init` peut analyser un dépôt qui n'est pas le vôtre. L'analyse ne lit rien hors de
sa racine : celle du monorepo, sinon le projet. Les liens symboliques sont résolus avant
cette vérification. Un import qui sort de la racine n'est pas lu, et sa route est classée
connectée par prudence. Les fichiers de plus de 2 Mio (sources) ou 256 Kio
(`tsconfig.json`, `package.json`) ne sont pas lus.

## Dans la CI : résumé du job et rapport JSON

`naflow analyser --markdown` écrit un tableau des routes pour le résumé d'un job GitHub
Actions. L'[action Naflow](../deploiement/github-actions.md) le fait avec l'entrée `next`
(que `naflow init` remplit) :

```yaml
      - uses: Quentindurant/Naflow@main
        with:
          project: mobile
          next: apps/web
          # Facultatif : le job échoue si l'une de ces routes n'est plus embarquée.
          next-embarquees: / /produits /produits/[id]
```

### Garder des routes embarquées

Une page embarquée peut devenir connectée sans qu'on le voie : un `cookies()` ajouté dans un
composant, un `generateStaticParams` supprimé. `--embarquee <route>` (répétable) fait
échouer `naflow analyser` (code 1) si la route n'est pas embarquée ou n'existe plus. Le
rapport est d'abord écrit en entier, puis la raison apparaît sur la sortie d'erreur :

```console
$ naflow analyser apps/web --embarquee / --embarquee /compte
…
erreur : 1 route(s) attendue(s) embarquée(s) ne le sont pas :
  /compte : connectée (`cookies()` dépend de la requête — app/compte/page.tsx:5)
```

La route s'écrit comme dans le rapport, segments dynamiques compris (`/produits/[id]`).

## Rapport JSON (`--json`)

```bash
naflow analyser apps/web --json > rapport.json
```

La sortie ne contient que le rapport, pour un script ou la CI :

```json
{
  "version": 1,
  "appDir": "app",
  "pagesDir": null,
  "routes": [
    {
      "path": "/compte",
      "file": "app/compte/page.tsx",
      "verdict": "connectee",
      "reasons": [
        {
          "code": "request_api",
          "detail": "cookies",
          "message": "`cookies()` dépend de la requête",
          "file": "app/compte/page.tsx",
          "line": 5
        }
      ]
    }
  ],
  "notes": [],
  "summary": { "embarquee": 3, "connectee": 3, "serveur": 1 }
}
```

- `version` ne change que si un champ change de sens ou disparaît ; un champ ajouté ne la
  change pas.
- `verdict` : `embarquee`, `connectee` ou `serveur`. Les routes sont triées par adresse ;
  `reasons` est vide pour une route embarquée, triée par fichier puis ligne sinon.
- Les chemins sont relatifs au projet et écrits avec des `/`, sur tous les systèmes.
- L'ordre des clés d'un objet n'est pas garanti (celui des listes l'est).
- `message` est le texte en français affiché par `naflow analyser` ; un outil s'appuie sur
  `code` et `detail` :

| `code` | `detail` | Cause |
|---|---|---|
| `request_api` | la fonction : `cookies`, `headers`, `draftMode`, `connection`, `unstable_noStore` | Dépend de la requête |
| `search_params` | — | Paramètres de l'adresse |
| `server_action` | — | Action serveur |
| `force_dynamic` | — | `dynamic = "force-dynamic"` |
| `revalidate` | la valeur (`60`) | Régénération par le serveur (ISR) |
| `dynamic_segment` | le segment (`[id]`) | Segment sans `generateStaticParams` |
| `api_route` | — | Route API (verdict `serveur`) |
| `get_server_side_props` | — | Pages Router : rendue à chaque requête |
| `get_initial_props` | — | Pages Router : rendue par le serveur |
| `image_optimizer` | — | Image de `next/image` passée par `/_next/image` |
| `unreadable` | l'erreur | Fichier illisible, classée connectée par prudence |
| `outside_project` | l'import | Import hors du projet, non lu |

## Porter les pages en natif (`--natif`)

Une page embarquée peut aussi devenir un écran **natif** de l'app, rendu par le noyau
Rust avec [`@naflow/ui`](typescript.md), sans WebView. Les routes de `app/`, `next/link` et
`useRouter`, `useParams`, `usePathname` de `next/navigation` passent tels quels. Le reste
d'un composant React se réécrit. `--natif` dit quoi, où et par quoi, fichier par fichier,
pour les routes embarquées :

```console
$ naflow analyser apps/web --natif
📱 Portage natif (@naflow/ui) : 3 route(s) embarquée(s) (/, /produits, /produits/[id]), 6 fichier(s) à réécrire

app/layout.tsx
  ↳ balise HTML `<html>` — ligne 12 → rien : le layout racine est un Col
  ↳ balise HTML `<a>` ×4 — ligne 15 → Link de next/link
…
app/produits/prix.tsx
  ↳ `useEffect` de React — ligne 3 → effect (et onCleanup)
  ↳ `useState` de React — ligne 3 → signal
  ↳ balise HTML `<span>` — ligne 15 → Text

Restent sur le site (connectées au serveur) : /commandes/[id], /compte, /contact
Routes API (sur le serveur) : /api/sante
```

Les fichiers suivis sont la page, ses layouts et leurs imports locaux, sauf les modules
d'actions serveur. Un fichier partagé (le layout) n'apparaît qu'une fois. Les imports de
type (`import type { Metadata }`) sont effacés à la compilation et ne comptent pas.

Dans le rapport JSON, chaque route a une liste `native` : `code`, `detail`, `message`,
`suggestion`, `file`, `line`, `count` (occurrences dans le fichier).

| `code` | `detail` | Ce qui ne passe pas |
|---|---|---|
| `html_tag` | la balise (`div`) | Balise HTML : pas de DOM en natif (`Col`, `Row`, `Text`…) |
| `react_hook` | le hook (`useState`) | Hook de React : `@naflow/ui` utilise des signaux |
| `next_module` | le module (`next/image`) | Module de Next.js sans équivalent natif |
| `next_api` | `module#fonction` (`next/navigation#redirect`) | Fonction de `next/navigation` ou `next/link` absente de `@naflow/ui` |
| `stylesheet` | le fichier (`./page.module.css`) | Feuille de style : styles de `@naflow/ui` |
| `async_component` | — | Page ou layout `async` : en natif, `params` est un objet |

Limites : un hook appelé par `React.useState` (sans import nommé) et un composant `async`
exporté en deux temps (`async function P…` puis `export default P`) ne sont pas repérés.
### Créer l'app native : `naflow init --natif`

Dans le dépôt du site, `naflow init --natif` crée l'app mobile **native** dans `mobile/` (au
lieu de la coque web de `naflow init <url>`). C'est une app TypeScript Naflow, avec un écran
par route embarquée du site, au même chemin (`mobile/app/produits/[id]/page.tsx`).

```console
$ naflow init --natif --id fr.boulangerie.app --nom-affiche Boulangerie
✅ App mobile native (TypeScript) créée dans mobile/ : 3 écran(s) repris du site (/, /produits, /produits/[id])
   1 écran(s) converti(s) automatiquement (balises HTML → @naflow/ui) : vérifie le rendu.
   Les autres écrans de mobile/app/ listent, en commentaire, ce qu'il faut réécrire depuis le site.
   Restent sur le site : /api/sante, /commandes/[id], /compte, /contact
✅ .github/workflows/naflow-android.yml : un APK à chaque push (onglet Actions)
```

- Une page **simple** est **convertie**. Elle est faite de balises HTML, de texte et
  de hooks `useState`, `useEffect`, `useMemo` et `useCallback`, sans autre hook de React
  ni composant `async` (un gestionnaire
  `onClick={async () => …}` passe). `next/link` et `useRouter`, `useParams`,
  `usePathname` de `next/navigation` passent aussi. Ses balises deviennent les composants
  de `@naflow/ui` :

  | Site | Écran natif |
  |---|---|
  | `<main>`, `<div>`, `<section>`, `<ul>`, `<li>`, `<nav>`… | `<Col>` |
  | `<h1>`, `<h2>`, `<h3>` | `<Text size={28} bold>`, `size={24}`, `size={20}` |
  | `<p>`, `<span>`, `<label>`, `<h4>`… | `<Text>` |
  | `<a href>` | `<Link href>` |
  | `<button>`, `<hr>` | `<Button>`, `<Divider>` |
  | `<strong>`, `<em>`, `<br>` dans un texte | retirés (un texte natif a un seul style), `{"\n"}` |

  Les attributs de style (`className`, `style`, `id`, `aria-*`…) sont retirés et listés en
  tête de l'écran : ils se refont avec `bg`, `padding`, `color`… de `@naflow/ui`.
  `disabled` est gardé (réactif s'il lit l'état). Un attribut de **comportement** sans
  équivalent (`onSubmit`, `type="submit"`, `required`, `onChange`…) n'est jamais rangé
  parmi les styles. Il est signalé à part, en tête de l'écran (« ⚠️ Comportements
  perdus ») et dans le terminal (`⚠️  /contact : comportements perdus (onSubmit, type)`),
  car l'écran ne fait plus ce que faisait la page.

  L'état de React devient un **signal** : un composant Naflow ne s'exécute qu'une fois, et
  ce qui lit le signal se met à jour seul.

  | Site (React) | Écran natif |
  |---|---|
  | `const [n, setN] = useState(0)` | `const n = signal(0)` |
  | `{n}` dans le JSX | `{n}` (le signal lui-même) |
  | `{n > 2 ? "Beaucoup" : "Peu"}` | `{() => n.get() > 2 ? "Beaucoup" : "Peu"}` |
  | `setN(5)`, `setN((v) => v + 1)` | `n.set(5)`, `n.update((v) => v + 1)` |
  | `n` dans un gestionnaire (`onClick`) | `n.get()` |

  Une lecture hors du JSX et hors d'une fonction (`const double = n * 2`) n'est pas
  convertie : elle se réécrit avec `memo`.

  Les effets gardent la règle de React : **seules les dépendances listées relancent
  l'effet**. Une dépendance qui n'est pas un état (une propriété, une constante) ne change
  jamais en natif, puisque le composant ne s'exécute qu'une fois.

  | Site (React) | Écran natif |
  |---|---|
  | `useEffect(() => { … }, [n])` | `effect(() => { n.get(); untrack(() => { … }); })` |
  | `return () => fermer()` dans l'effet | `onCleanup(() => fermer())` (avant chaque relance, et à la sortie de l'écran) |
  | `const t = useMemo(() => n * 3, [n])` | `const t = memo(() => n.get() * 3)`, lu `t()` |
  | `const f = useCallback(() => …, [])` | `const f = () => …` |

  Un effet sans tableau de dépendances (relancé à chaque rendu) n'a pas d'équivalent : la
  page reste une ébauche. Les API du navigateur absentes de l'app native (`setTimeout`,
  `window`, `document`, `localStorage`…) sont refusées avec leur nom. Sans ce refus, l'app
  planterait au démarrage.

  **`fetch` est gardé** ([RFC 0007](../rfc/0007-fetch-natif-sur-par-defaut.md)), et les
  hôtes des adresses écrites en dur sont relevés : `fetch("https://api.monsite.fr/…")`, ou
  le début d'un gabarit `` `https://api.monsite.fr/produits/${id}` ``. `naflow init --natif`
  les déclare dans `mobile/naflow.toml` (`[modules] fetch = { hotes = [...] }`) et le dit
  dans le terminal. Il signale aussi :
  - un `fetch` en `http://` hors `localhost` (refusé dans un build de publication) ;
  - une adresse construite à l'exécution (`` `${API}/produits` ``) ou relative au site
    (`fetch("/api/…")`, qui visait une route du site) : son hôte se déclare à la main ;
  - un hôte qui ne peut pas se déclarer : une adresse IP (`https://192.168.1.10/…`, à
    remplacer par un nom de domaine), un nom sans point (`https://intranet/…`) ou une
    adresse mal formée. Il est écarté (signalé dans le terminal et en tête de l'écran),
    les autres hôtes sont déclarés, et ses `fetch` seront refusés à l'exécution.

  L'hôte est lu par le même parseur d'URL que `fetch` : il est déclaré en minuscules, et
  un nom accentué en punycode (`café.fr` → `xn--caf-dma.fr`). L'app est préparée dans un
  dossier temporaire, renommé en `mobile/` à la fin : si une étape échoue, rien n'est écrit.

  Ensuite, `naflow -C mobile check` échoue tant qu'un `fetch` écrit en dur vise un hôte
  refusé (`http://`, IP, hôte non déclaré), en nommant le fichier et la ligne à corriger.
- Les autres écrans sont des **ébauches** qui se compilent et s'affichent tout de suite.
  Chacune nomme le fichier d'origine et la raison de la non-conversion (`hook useState
  (conversion à venir)`, ici pour `useEffect`). Elle liste aussi en commentaire ce qu'il faut y réécrire, avec
  le remplacement. Les réécritures du layout du site vont dans `mobile/app/layout.tsx`, une
  seule fois.
- Le layout généré relie les écrans sans paramètre par des `Link` (`next/link`).
- Les routes connectées et les routes API restent sur le site.
- Le code du site n'est pas modifié. Le workflow « un APK à chaque push » est ajouté à la
  racine.
- L'adresse du site est facultative (`naflow init --natif https://monsite.fr`) : elle ne
  donne que le nom de l'app. Sans elle, c'est le nom du dossier du dépôt.

- Les **fichiers du dépôt importés** par une page convertie sont convertis avec les mêmes
  règles, de proche en proche : composants voisins (`./carte`), alias de `tsconfig.json`
  (`@/lib/donnees`) et paquets du monorepo. Ils sont repris dans `mobile/site/`, à
  l'image du dépôt (`mobile/site/lib/donnees.ts`), avec un en-tête qui dit d'où ils
  viennent. Les imports sont réécrits en chemins relatifs. Si un seul de ces fichiers ne
  se convertit pas, la page reste une ébauche, et la raison nomme le fichier en cause
  (`apps/web/app/produits/ajouter.tsx : import de « @naflow/bridge » (fichier non repris)`). Rien
  n'est lu hors du dépôt.

- **Les variables `process.env.NEXT_PUBLIC_*`** (B-101c5) sont reprises comme Next.js les
  remplace au build du site : `naflow init --natif` lit leurs valeurs de production dans
  les fichiers `.env` du site (`.env.production.local`, `.env.local`, `.env.production`,
  `.env`, le premier qui définit la variable l'emporte). Il les écrit dans
  `mobile/public-env.ts`, et `process.env.NEXT_PUBLIC_API_URL` devient
  `publicEnv.NEXT_PUBLIC_API_URL`, de type `string | undefined` comme sur le site
  (`?? "http://localhost:4000"` reste valide). `process.env.NODE_ENV` vaut `"production"`.
  - L'hôte d'une adresse (`https://api.monsite.fr`) est déclaré pour `fetch` dans
    `mobile/naflow.toml` : `` fetch(`${API_URL}/produits`) `` marche sans réglage.
  - Une variable définie dans aucun fichier vaut `undefined`, comme sur le site, et le
    terminal le signale.
  - Une **variable du serveur** (`process.env.STRIPE_SECRET`, sans `NEXT_PUBLIC_`) n'est
    jamais reprise : la page reste une ébauche, et sa valeur n'est ni lue dans l'app ni
    affichée. Les valeurs des `NEXT_PUBLIC_*`, elles, sont publiques par définition : elles
    sont déjà dans le JavaScript du site.
  - Un accès calculé (`process.env[nom]`), une modification, ou une valeur qui demande
    l'expansion d'une autre variable (`$AUTRE`) laissent la page en ébauche.

- **`@naflow/bridge`** (B-101c6) : l'import est gardé. Dans l'app native, `naflow` le
  fait pointer vers un adaptateur de `@naflow/ui`, qui a la même API asynchrone et les
  mêmes types. Le bouton qui vibre sur le site vibre donc aussi dans l'app.

Les minuteries (`setTimeout`) attendent leur arrivée dans l'app
native (RFC 0007, phase F4).

## Limites actuelles
- Un paquet importé par son point d'entrée (`index.ts` qui réexporte tout) compte
  entièrement : si un seul de ses composants lit un cookie, toute page qui importe le paquet
  est classée connectée. C'est prudent ; importer le composant par son chemin évite cela.
- Le middleware (`middleware.ts`, `proxy.ts`) est signalé : il ne s'applique pas aux pages
  embarquées.
- L'analyse ne change rien au projet. Le passage en mode embarqué ou hybride (`@naflow/next`)
  viendra ensuite (B-101).
