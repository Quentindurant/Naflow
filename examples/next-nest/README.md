# Projet de référence : Next.js + NestJS

Un produit comme beaucoup d'équipes web en ont déjà : un front **Next.js** (`apps/web`) et une
API **NestJS** (`apps/api`), dans un monorepo npm. Il sert de base de test à la
[RFC 0003](../../docs/rfc/0003-depot-github-vers-app.md) : du dépôt GitHub à l'app mobile,
**sans toucher au code web**.

Rien ici ne dépend de Naflow : c'est voulu. L'analyseur de compatibilité (`naflow analyser
apps/web`, [guide](../../docs/guide/next.md)) et `naflow init` (B-101) s'en servent tel quel.

```bash
npm ci                 # installe les deux applications (workspaces)
npm run build          # next build, puis tsc pour l'API
npm test               # tests de l'API et des routes (après le build)
npm start -w @next-nest/api        # API sur http://localhost:4000/produits
npm start -w @next-nest/web        # site sur http://localhost:3000
```

## Les routes et ce que Naflow devra en faire

Chaque route illustre un cas du tableau « Analyseur de compatibilité » de la RFC 0003.
Le test `apps/web/test/routes.test.mjs` vérifie ce que `next build` décide (pré-rendu ou
serveur) ; la dernière colonne est le verdict de `naflow analyser`, vérifié par les tests de
la crate `naflow-next`.

| Route | Ce qu'elle fait | `next build` | Verdict attendu |
|---|---|---|---|
| `/` | Page statique | pré-rendue | embarquée |
| `/produits` | Liste statique ; prix lus dans l'API NestJS côté client | pré-rendue | embarquée (appelle l'API) |
| `/produits/[id]` | Route dynamique **avec** `generateStaticParams` | pré-rendue (3 fiches) | embarquée |
| `/commandes/[id]` | Route dynamique **sans** `generateStaticParams` | serveur | connectée : paramètres inconnus au build |
| `/compte` | Lit un cookie (`cookies()`) | serveur | connectée : `cookies()` |
| `/contact` | Formulaire relié à une action serveur (`"use server"`) | pré-rendue | connectée : l'action a besoin du serveur |
| `/api/sante` | Route API Next.js (`route.ts`) | serveur | reste sur le serveur |

L'API NestJS (`GET /produits`, `GET /produits/:id`) reste sur le serveur. Elle autorise les
origines de `CORS_ORIGINES` (séparées par des virgules) : c'est là que l'origine de l'app
devra être ajoutée.

Le bouton « Ajouter » de `/produits` utilise [`@naflow/bridge`](../../packages/naflow-bridge) :
le téléphone vibre dans l'app, rien ne casse dans un navigateur. Le paquet vient du dépôt
(`file:`) et `.npmrc` (`install-links=true`) l'installe comme une copie empaquetée, comme
depuis le registre npm.

Le site déclare un manifeste web (`public/manifest.webmanifest`) avec une icône « any » et
une icône « maskable ». `naflow web http://localhost:3000` en tire le nom, l'icône,
l'icône adaptative Android et la couleur de lancement.
