# Projet Next.js : ce qui peut aller dans l'app

`naflow analyser` lit un projet Next.js (App Router) et dit, **route par route**, ce que
l'app mobile peut en faire ([RFC 0003](../rfc/0003-depot-github-vers-app.md)) :

| Verdict | Sens |
|---|---|
| ✅ **embarquée** | La page est générée au build : ses fichiers peuvent être mis dans l'app et s'afficher sans serveur, même hors ligne. |
| 🌐 **connectée** | La page est rendue par le serveur Next.js (à chaque requête, ou régénérée) : l'app la charge en ligne. |
| 🔌 **serveur** | Route API (`route.ts`) : du code serveur, qui reste sur le serveur. |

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
| Fichier illisible pour le parseur | Classée connectée par prudence |

Ne comptent pas : un appel dans un commentaire ou une chaîne, un composant `"use client"`
(il ne peut pas lire la requête), une page en `dynamic = "force-static"` (Next.js y rend
`cookies()` et `searchParams` vides). Un `fetch` vers une API (NestJS…) n'empêche pas
d'embarquer : l'app appelle l'API comme le site.

Les dossiers `(groupe)` n'apparaissent pas dans l'adresse ; les dossiers `_privés`, les
emplacements parallèles `@slot` et les routes d'interception `(.)` ne sont pas des routes.

## Limites actuelles
- Le dossier `pages/` (Pages Router) n'est pas analysé : il est seulement signalé.
- Imports suivis : chemins relatifs et alias `@/` (vers la racine ou `src/`). Les autres
  alias de `tsconfig.json` et les paquets du monorepo ne le sont pas.
- Le middleware (`middleware.ts`, `proxy.ts`) est signalé : il ne s'applique pas aux pages
  embarquées.
- L'analyse ne change rien au projet. Le passage en mode embarqué ou hybride (`@naflow/next`)
  et `naflow init` viendront ensuite (B-013b, B-101).
