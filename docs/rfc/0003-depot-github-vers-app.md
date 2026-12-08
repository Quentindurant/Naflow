# RFC 0003 — Du dépôt GitHub (Next.js, NestJS, TypeScript) à l'app mobile en un clic

| | |
|---|---|
| **Statut** | Proposée |
| **Date** | 2026-12-08 |
| **Version cible** | 0.2 → 0.6 |
| **Dépend de** | [RFC 0002](0002-site-web-vers-app.md) (coque native + WebView), [RFC 0001](0001-cli-naflow.md) (build, signature, publication) |

## Problème

Beaucoup d'équipes ont déjà leur produit en **TypeScript** : un front **Next.js** et une API
**NestJS**. Pour avoir une app mobile, elles doivent aujourd'hui :
- soit tout réécrire (React Native, Flutter) ;
- soit intégrer Capacitor à la main, avec des projets Android Studio et Xcode à maintenir ;
- soit se contenter d'une PWA.

Elles veulent **réutiliser leur code TypeScript tel quel** et obtenir l'app mobile **en un
clic** : on donne le lien GitHub, ça recompile derrière, et l'APK/IPA sort.

## Objectif : l'expérience visée

1. **Un clic** : on colle `https://github.com/equipe/mon-produit` (ou on glisse-dépose le
   dossier du projet), puis on clique sur « Créer mon app mobile ».
2. Naflow **détecte la stack**, affiche un **rapport de compatibilité**, et ne demande que
   ce qu'il ne peut pas deviner : l'URL de l'API, l'icône si le site n'en a pas, et les
   identifiants des stores pour publier.
3. **Chaque push sur `main` recompile l'app** : nouvelle version, traçable jusqu'au commit.
4. **Le code web ne change pas** : le même Next.js continue de tourner dans le navigateur.
   Les fonctions mobiles s'ajoutent progressivement.

Variante sans aucun service, entièrement dans le dépôt de l'équipe :
```bash
npx naflow init        # ajoute naflow.toml + .github/workflows/naflow.yml
git push               # GitHub Actions produit l'APK (et l'IPA) dans les Releases
```

## Détection de la stack

| Indice dans le dépôt | Stack | Rôle dans l'app mobile |
|---|---|---|
| `next` dans `package.json` | Next.js | L'interface de l'app |
| `@nestjs/core` | NestJS | L'API : **elle reste sur le serveur** |
| `@nestjs/swagger` | OpenAPI | Client typé généré |
| `vite` + `react` / `vue` / `svelte`, `@angular/core` | SPA | L'interface (export statique) |
| `pnpm-workspace.yaml`, `turbo.json`, `nx.json` | Monorepo | Repère `apps/web` et `apps/api` |
| `package-lock.json` / `pnpm-lock.yaml` / `yarn.lock` / `bun.lockb` | Gestionnaire de paquets | Installation reproductible |
| `manifest.json`, favicon, `apple-touch-icon` | PWA | Nom, icônes, couleurs ([RFC 0002](0002-site-web-vers-app.md)) |

## Next.js : trois modes

| Mode | Quand | Fonctionnement | Hors-ligne |
|---|---|---|---|
| **Embarqué** | L'app est compatible avec l'export statique (`output: 'export'`) | `next build` → les fichiers sont **dans l'app**, servis par la coque Rust (schéma local) ; les appels API vont vers NestJS | ✅ complet |
| **Connecté** | L'app utilise du rendu serveur | L'app charge le serveur Next déployé ; la coque Rust met en cache les fichiers immuables (`/_next/static`) et les pages autorisées | 🟡 partiel |
| **Hybride** *(par défaut)* | Mélange des deux | Les routes statiques sont embarquées, les routes dynamiques passent par le serveur | 🟡 partiel |

### Analyseur de compatibilité
Il parcourt le projet et explique **route par route** pourquoi une page peut être
embarquée ou doit rester connectée :

| Détecté | Conséquence |
|---|---|
| `"use server"` (server actions) | Route connectée |
| `app/**/route.ts`, `pages/api/**` | API Next : reste sur le serveur |
| `middleware.ts` | Exécuté côté serveur uniquement |
| `getServerSideProps`, `cookies()`, `headers()`, `revalidate` / ISR | Route connectée |
| Route dynamique sans `generateStaticParams` | Route connectée (ou à générer) |
| `next/image` avec l'optimiseur par défaut | Passage en `unoptimized` pour les routes embarquées |

Exemple de rapport : *« 42 routes embarquées, 3 connectées (`/compte` utilise `cookies()`,
`/api/upload` est une route API, `/produits/[id]` n'a pas de `generateStaticParams`). »*

## NestJS : l'API reste sur le serveur

Une API NestJS a besoin de Node, d'une base de données et de secrets : elle **n'est pas
embarquée** dans le téléphone. Naflow s'en occupe ainsi :
- **URL de l'API par environnement** (`dev`, `staging`, `prod`), injectée au build.
- **CORS** : en mode embarqué, l'origine de l'app (schéma local) doit être autorisée.
  L'analyseur repère `app.enableCors(...)` et indique la ligne à ajouter.
- **Authentification** : les cookies tiers posent problème dans une WebView. On recommande
  un jeton (Bearer), stocké dans le trousseau sécurisé du téléphone via le pont.
- **`@naflow/nest`** : un module NestJS pour envoyer des notifications push (FCM / APNs)
  et servir les fichiers de liens profonds (`assetlinks.json`, `apple-app-site-association`).
- **OpenAPI** (`@nestjs/swagger`) : un client typé est généré, pour les écrans natifs.

## Réutiliser le TypeScript : paquets npm

| Paquet | Rôle |
|---|---|
| `@naflow/bridge` | API typée `naflow.*` : partage, haptique, notifications, biométrie, stockage sécurisé, navigation. **Sans effet dans un navigateur** (`isNaflow()`), donc le même code marche sur le web et sur mobile. |
| `@naflow/next` | `withNaflow(nextConfig)` configure l'export ou le mode hybride ; hook `useNaflow()`. |
| `@naflow/nest` | Notifications push, liens profonds, CORS pour l'app. |

```ts
// Dans un composant Next.js existant : rien ne casse sur le web
import { naflow, isNaflow } from "@naflow/bridge";

async function partager(produit: Produit) {
  if (isNaflow()) await naflow.share({ title: produit.nom, url: produit.url });
  else await navigator.share?.({ title: produit.nom, url: produit.url });
}
```

## La chaîne de build (« ça recompile derrière »)

```
GitHub (push / clic) ──► 1. installation (gestionnaire détecté, lockfile respecté)
                         2. build web (next build, NAFLOW=1)
                         3. analyse + empaquetage des fichiers web
                         4. build de la coque Rust (Android : Linux, iOS : macOS)
                         5. signature (secrets du dépôt) → APK / AAB / IPA
                         6. publication : Release GitHub (+ Play interne / TestFlight en option)
                         7. attestation de provenance (lien vérifiable binaire ↔ commit)
```

### Où ça tourne

| Option | Description | Avantages | Inconvénients |
|---|---|---|---|
| **A. GitHub Action** (en premier) | `naflow/build-action` tourne dans le dépôt de l'équipe | Aucune infrastructure chez nous ; les secrets restent dans GitHub ; gratuit pour les dépôts publics | Configuration initiale (simplifiée par `npx naflow init`) |
| **B. Naflow Cloud** (plus tard, optionnel) | Site web + GitHub App : on choisit le dépôt, ou on glisse-dépose un dossier | Vrai « un clic », aucun outil à installer | Infrastructure, coût des machines macOS, isolation du code exécuté |

Le « bouton » de l'option A est une GitHub App qui ouvre une pull request ajoutant
`naflow.toml` et le workflow : l'équipe la relit et la fusionne, c'est fini.

## Contraintes à connaître

- **iOS demande macOS** pour l'édition de liens et la signature. Les runners macOS de
  GitHub peuvent être indisponibles : la CI de Naflow l'a vécu le 2026-12-08. Il faudra une
  file d'attente et un repli, et un compte Apple Developer est obligatoire pour publier.
- **Règle 4.2 de l'App Store** : une app qui n'est qu'un site emballé est refusée. La coque
  native ([RFC 0002](0002-site-web-vers-app.md)) et le pont TypeScript sont indispensables.
- **Sécurité** : construire le code de quelqu'un d'autre demande une isolation complète
  (option B). Les builds des pull requests venant de forks n'ont jamais accès aux secrets
  de signature.
- **Mode connecté** : la fluidité dépend du serveur et du réseau. Le cache Rust réduit le
  problème, il ne le supprime pas.

## Phases

| Phase | Contenu | Version |
|---|---|---|
| P0 | Coque WebView Android + mode connecté (une URL → APK) — [RFC 0002](0002-site-web-vers-app.md) P0 | 0.2 |
| P1 | `npx naflow init` + GitHub Action : dépôt Next.js → APK dans les Releases | 0.3 |
| P2 | Analyseur de compatibilité + mode embarqué/hybride + `@naflow/next` | 0.3 |
| P3 | `@naflow/bridge` (TypeScript typé) + `@naflow/nest` (push, CORS, liens profonds) | 0.4 |
| P4 | iOS dans l'Action (macOS), AAB, publication Play / TestFlight | 0.4 |
| P5 | GitHub App « un clic », tableau de bord, glisser-déposer | 0.5 |
| P6 | Autres stacks : Vite/React, Vue/Nuxt, Angular, SvelteKit, Remix | 0.6 |

## Critères de réussite
- Un dépôt de référence `examples/next-nest` (Next.js + NestJS) donne un APK fonctionnel
  **moins de 10 minutes** après `npx naflow init` + `git push`, sans toucher au code web.
- Le même front Next.js fonctionne à l'identique dans le navigateur.
- L'analyseur donne une raison compréhensible pour **chaque** route non embarquée.
- Chaque binaire produit est relié à son commit (version, hash, attestation).

## Questions ouvertes
- Le nom `@naflow` est-il disponible sur npm ? (à réserver tôt)
- Faut-il gérer Expo Router et React Native Web pour les équipes qui en viennent ?
- Option B : héberger nous-mêmes les machines macOS, ou passer par un fournisseur ?
