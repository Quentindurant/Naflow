# Écrire son app en TypeScript (rendue en natif)

Une app Naflow peut s'écrire en **TypeScript/JSX**. Elle n'est **pas** une page web dans une
WebView : le noyau Rust dessine de vrais éléments (colonnes, textes, boutons, champs) avec
son moteur GPU, et le JavaScript ne s'exécute que quand un état change
([ADR 0012](../adr/0012-typescript-quickjs-reactivite-cote-js.md), [RFC 0004](../rfc/0004-couche-typescript-multi-langage.md)).

```bash
naflow new mon-app --typescript
cd mon-app
naflow dev                  # l'app sur l'ordinateur
naflow run android          # sur le téléphone branché
```

Prérequis en plus de ceux d'Android (`naflow doctor` vérifie tout) :
- **Node 18 ou plus récent**, pour compiler le TypeScript ;
- **libclang**, pour le build Android du moteur JavaScript.

## La structure (imposée, comme l'App Router de Next.js)

```text
mon-app/
├── naflow.toml          nom, identifiant, version, modules natifs
├── app/
│   ├── layout.tsx       cadre commun à tous les écrans (facultatif)
│   ├── page.tsx         écran d'accueil : export default function Page()
│   ├── not-found.tsx    adresse inconnue (facultatif)
│   └── produits/
│       ├── page.tsx     /produits
│       └── [id]/page.tsx  /produits/42 → params.id === "42"
├── components/          composants réutilisables
├── lib/                 logique, appels d'API (TypeScript pur)
├── assets/              icône, images
├── package.json · tsconfig.json
├── Cargo.toml           généré : le moteur natif (ne pas modifier)
└── .naflow/             généré : @naflow/ui, bundle (ne pas modifier, ignoré par git)
```

Comme dans Next.js, **chaque dossier de `app/` qui contient un `page.tsx` est un écran**,
et un `layout.tsx` enveloppe son dossier et ses sous-dossiers
([RFC 0006](../rfc/0006-routeur-ecrans-navigation.md)). Les dossiers `_privés` et
`@parallèles` ne sont pas des routes ; les groupes `(nom)` n'apparaissent pas dans
l'adresse. `naflow dev` et `naflow build` lisent `app/` à chaque lancement : rien à
déclarer.

## Les bases

```tsx
import { Button, Card, Col, Row, Show, Text, TextInput, For, signal } from "@naflow/ui";

export default function Page() {
  const total = signal(0);            // un état
  const nom = signal("");
  const taches = signal<string[]>([]);

  return (
    <Col gap={16} padding={24}>
      {/* Ce qui change s'écrit avec une fonction : seul ce texte est mis à jour. */}
      <Text size={32} bold>{() => `Total : ${total.get()}`}</Text>
      <Row gap={12}>
        <Button onClick={() => total.update((n) => n + 1)}>+1</Button>
        <Button variant="tonal" onClick={() => total.set(0)}>Zéro</Button>
      </Row>

      <TextInput value={nom} placeholder="Ton prénom" />
      <Show when={() => nom.get() !== ""} fallback={<Text>Qui es-tu ?</Text>}>
        <Text>{() => `Bonjour ${nom.get()} 👋`}</Text>
      </Show>

      <For each={() => taches.get()}>{(t, i) => <Text>{`${i + 1}. ${t}`}</Text>}</For>
    </Col>
  );
}
```

**À retenir** (le modèle de SolidJS) :
- un composant s'exécute **une seule fois** ; il n'y a pas de « re-render » comme dans React ;
- ce qui doit changer à l'écran s'écrit avec une **fonction** (`{() => …}`) ou un **signal**
  (`size={taille}`) ;
- `signal(v)` crée un état : `get()`, `set(v)`, `update(f)`, `peek()` (lecture sans
  abonnement). `effect`, `memo`, `batch`, `untrack`, `onCleanup` sont aussi disponibles ;
- **pas de balises HTML** : `<div>` est refusé, et TypeScript le signale dès l'éditeur.

## Les composants

| Composant | Rôle |
|---|---|
| `Col`, `Row`, `Stack` | Colonne, ligne, superposition |
| `Card` | Fond, coins arrondis, ombre |
| `Scroll` | Zone qui défile, avec inertie et rebond |
| `Text` | Texte ; ses enfants peuvent être des fonctions ou des signaux |
| `Button` | Bouton (`variant="tonal"` pour un bouton secondaire) |
| `TextInput` | Champ lié à un signal (`value`, `placeholder`, `onSubmit`) |
| `Spacer`, `Divider` | Espace extensible, trait |
| `Show`, `For` | Affichage conditionnel, listes |

**Propriétés communes** : `gap`, `padding` (et `paddingX`…), `margin`, `width`, `height`,
`grow`, `fill`, `center`, `alignCenter`, `justifyBetween`… ; `bg`, `color` (`#RRGGBB`),
`radius`, `opacity`, `elevation` ; `size`, `bold`, `semibold` ; `label` (pour les tests) ;
`onClick` ; `disabled` (appuis ignorés, rendu estompé, comme en HTML). Chacune accepte une valeur, une fonction ou un signal. Les types sont complets :
l'éditeur propose et vérifie tout.

## Plusieurs écrans

Les écrans viennent des dossiers de `app/` (voir plus haut). On navigue comme dans
Next.js, avec les mêmes imports :

```tsx
// app/produits/[id]/page.tsx
import Link from "next/link";
import { useRouter } from "next/navigation";
import { Col, Text, type PageProps } from "@naflow/ui";

export default function Produit({ params }: PageProps<{ id: string }>) {
  const router = useRouter();
  return (
    <Col>
      <Text>{`Produit ${params.id}`}</Text>
      <Link href="/panier">Voir le panier</Link>
      <Text onClick={() => router.back()}>Fermer</Text>
    </Col>
  );
}
```

`next/link` (le `Link` par défaut) et `next/navigation` (`useRouter`, `useParams`,
`usePathname`) sont reliés à `@naflow/ui` par `naflow`, à la compilation et dans l'éditeur
(`paths` du `tsconfig.json` créé par `naflow new`). Ce qui n'a pas de sens sans serveur
(`redirect` côté serveur, `cookies()`…) n'est pas fourni : la compilation le signale.
L'exemple [`examples/typescript`](../../examples/typescript) a un deuxième écran,
`app/a-propos/page.tsx`.

Sans dossiers, `<Router>` déclare les mêmes écrans dans le code (utile pour un routeur
dans un layout, ou une app sans `app/`) :

```tsx
import { Col, Link, Router, Text, mount, pathname, useRouter } from "@naflow/ui";
import type { LayoutProps, PageProps } from "@naflow/ui";

function Cadre({ children }: LayoutProps) {
  return (
    <Col>
      <Text>{() => `Adresse : ${pathname()}`}</Text>
      {children}
    </Col>
  );
}

function Accueil() {
  return <Link href="/produits/42">Voir le produit 42</Link>;
}

function Produit({ params }: PageProps<{ id: string }>) {
  const router = useRouter();
  return (
    <Col>
      <Text>{`Produit ${params.id}`}</Text>
      <Link href="/" replace>Accueil</Link>
      <Text onClick={() => router.back()}>Fermer</Text>
    </Col>
  );
}

mount(() => (
  <Router
    layouts={[{ path: "/", layout: Cadre }]}
    pages={[
      { path: "/", page: Accueil },
      { path: "/produits/[id]", page: Produit },
    ]}
    notFound={({ pathname }) => <Text>{`Rien à ${pathname}`}</Text>}
  />
));
```

- **Écrans** : `page({ params })`, comme `export default function Page({ params })` de
  Next.js. `[id]` donne une chaîne, `[...slug]` un tableau. `useParams()` donne la même
  chose dans un composant de l'écran, même dans un `Show` affiché plus tard.
- **Navigation** : `router.push`, `replace`, `back`, `reset` (ou `useRouter()`) ;
  `<Link href>` ; le bouton retour d'Android ferme l'écran du dessus. L'écran du dessous
  reste construit : au retour, il est retrouvé tel quel.
- **Layouts** : `layout({ params, children })` place `children` (l'écran courant) où il
  veut. Placé directement : pas dans un `Show`.
- `pathname()` (ou `usePathname()`) est réactif : `{() => pathname()}` suit la navigation,
  bouton retour compris.
- La pile, le retour et les transitions sont en Rust : le JavaScript **demande** une
  navigation, et ne construit l'écran que quand le noyau le lui demande (pas d'appel
  imbriqué, [ADR 0012](../adr/0012-typescript-quickjs-reactivite-cote-js.md)).
- Le paramètre d'une adresse **n'est pas fiable** (il viendra aussi des liens profonds) :
  valide-le dans l'écran.
- Un `<Router>` se place au niveau de l'app ou d'un layout, pas dans un `Show` ou un `For`.

## Modules natifs

Les fonctionnalités du téléphone s'importent de `@naflow/ui`, typées. Elles passent par
les mêmes modules Rust qu'une app en Rust (`naflow-modules`) :

```tsx
import { application, device, permissions } from "@naflow/ui";

const appareil = device.info();        // { platform: "android", osVersion: "14", model: "Pixel 8", displayName, … }
const version = application.info().version;
if (permissions.status("camera") !== "granted") {
  // …
}
```

| Module | Fonctions |
|---|---|
| `device` | `info()` : plateforme, version du système, niveau d'API Android, fabricant, modèle, architecture, émulateur, nom lisible |
| `application` | `info()` : identifiant, nom, version, build, commit et date du build |
| `permissions` | `status(permission)` : `"undetermined"`, `"granted"`, `"denied"` ou `"deniedForever"` ; `request(permission)` : affiche la demande du système si besoin, promesse tenue avec la réponse |
| `clipboard` | `getString()` : promesse du texte du presse-papiers (`null` s'il est vide) ; `setString(texte)` : promesse tenue une fois le texte copié. Android, bureau et téléphone simulé ; iOS à venir |
| `haptics` | `impact("light" \| "medium" \| "heavy")`, `notification("success" \| "warning" \| "error")`, `selection()` : vibration brève, ignorée sans vibreur. Android (ajoute `haptics = true` sous `[modules]`) et bureau ; iOS à venir |
| `linking` | `getInitialURL()` : promesse du lien qui a lancé l'app (`null` sinon), pour ouvrir le bon écran au démarrage ; `openURL(url)` : promesse tenue une fois le lien confié à l'app qui sait l'ouvrir ; rejetée pour un schéma dangereux (`javascript:`, `file:`…) ou si aucune app ne sait l'ouvrir. Android et bureau ; iOS à venir |
| `keepAwake` | `activate()`, `deactivate()` : garde l'écran allumé tant que l'app est affichée (vidéo, recette…). Android ; sans effet sur le bureau ; iOS à venir |

```tsx
<Button onClick={async () => {
  if ((await permissions.request("camera")) === "granted") ouvrirLaCamera();
}}>Scanner</Button>
```

`async`/`await` et les promesses fonctionnent partout (démarrage, gestionnaires de tap).
Une promesse rejetée sans `catch` est signalée dans les journaux.

`clipboard` est asynchrone comme `navigator.clipboard` du web. Les autres appels sont synchrones. Une erreur, par exemple une fonctionnalité absente sur la
plateforme ou une permission inconnue, lève une exception avec un message en français.
Dans les tests, le téléphone simulé (`naflow::modules::mock::MockBackend`) répond aussi au
TypeScript.

## Code d'un site : `@naflow/bridge`

Le code d'un site qui importe [`@naflow/bridge`](../../packages/naflow-bridge/README.md)
(`haptics`, `device`, `linking`…) se compile tel quel : `naflow` fait pointer
`@naflow/bridge` vers `.naflow/ui/bridge.ts`, un adaptateur de `@naflow/ui` qui a la même
API et les mêmes types. Tout y reste asynchrone, comme sur le site
(`await device.info()`), et `isNaflow()` vaut `true`. Dans le code écrit pour l'app,
préférez `@naflow/ui`, dont certaines fonctions sont synchrones (`device.info()`).

## Réseau : `fetch`

`fetch` est global, comme dans un navigateur ou Node : le code existant passe tel quel.
La requête est faite en Rust ([RFC 0007](../rfc/0007-fetch-natif-sur-par-defaut.md)), et
la promesse est tenue sur le thread de l'interface.

```toml
# naflow.toml : rien n'est autorisé par défaut
[modules]
fetch = { hotes = ["api.monsite.fr"] }
```

```tsx
const r = await fetch("https://api.monsite.fr/produits", { headers: { Authorization: `Bearer ${jeton}` } });
if (r.ok) produits.set(await r.json());
```

- HTTPS vers les hôtes déclarés seulement. `localhost`, `127.0.0.1` et `10.0.2.2`
  (l'hôte vu de l'émulateur Android) sont permis dans un build de développement
  (`naflow run`), même en `http://`.
- **`naflow check` vérifie les adresses écrites en dur** (`fetch("https://…")`, ou le début
  d'un gabarit `` `https://api.monsite.fr/produits/${id}` ``) dans tous les fichiers de
  l'app, hors `node_modules` et dossiers cachés. Il échoue, en nommant le fichier et la
  ligne, sur un hôte non déclaré (avec la ligne à ajouter à `naflow.toml`), sur du
  `http://` hors développement et sur un hôte qui ne peut pas se déclarer (une adresse IP).
  Une adresse construite à l'exécution (`` `${API}/produits` ``) n'est pas vérifiable :
  `naflow check` la compte, et c'est la politique qui la juge à l'exécution.
- Une requête refusée (hôte non déclaré, en-tête interdit comme `Cookie`), un délai écoulé
  ou une erreur réseau rejettent la promesse avec une `TypeError` qui dit quoi faire. Un 404
  ou un 500 est une réponse (`r.ok === false`), comme dans le navigateur.
- Sous-ensemble du standard :
  - `Response` : `ok`, `status`, `url`, `headers.get`, `text()`, `json()` ;
  - corps envoyé : du texte (`JSON.stringify`) ;
  - pas encore d'`AbortController` ni de corps binaire.
- **Types** : `fetch`, `Headers`, `Response` et `RequestInit` sont déclarés globaux par
  `@naflow/ui`. Le code qui les utilise sans import passe `tsc`. Ces types remplacent ceux
  du navigateur : n'ajoutez pas `"DOM"` à `lib` dans `tsconfig.json` (l'app native n'a pas
  de DOM, et les deux déclarations se contrediraient).
- **Desktop, Android et iOS** : confiance TLS du système, avec ses certificats racine sur
  desktop et Android ([ADR 0016](../adr/0016-fetch-android-certificats-et-liaison.md)), et
  le Security framework sur iOS ([ADR 0019](../adr/0019-fetch-ios-confiance-du-systeme.md)).
  iOS est vérifié sur le simulateur par la CI, pas encore sur un iPhone réel.
- Une app qui ne déclare pas `fetch` ne l'embarque pas : le client réseau (`rustls`, `ring`)
  n'est lié que si l'app l'installe (+24 Ko au lieu de +0,9 Mo sur l'APK de la démo).

## Journaux et erreurs

- `console.log(…)` arrive dans les journaux de l'app : le terminal sur l'ordinateur,
  `naflow run android --journaux` ou `adb logcat` sur Android, préfixé par `[js]`.
- Une exception JavaScript affiche un **écran d'erreur lisible** (message et pile d'appels)
  au lieu de fermer l'app. Une erreur de syntaxe TypeScript est signalée par
  `naflow dev`/`build`, avec le fichier et la ligne.

## Ce qui est vérifié

L'exemple [`examples/typescript`](../../examples/typescript) est passé en CI à chaque push :
- vérification des types (`tsc`) ;
- compilation par esbuild ;
- exécution par QuickJS et rendu par le vrai noyau, avec des taps et des saisies simulés ;
- APK Android.

Voir [verification.md](../verification.md) pour ce qui a été lancé sur émulateur ou
téléphone.

## Ce qui arrive ensuite

| Fonction | Backlog |
|---|---|
| Transitions animées entre écrans, onglets, modales, liens profonds | B-076c à B-076e |
| Haptique, presse-papiers, liens… depuis TypeScript | B-073, puis B-100 |
| Images, polices, icônes | B-091 |
| Rechargement à chaud (`naflow dev` sans recompiler) | B-089 |
| Bytecode précompilé, comparaison avec Hermes | RFC 0004 P3 |
