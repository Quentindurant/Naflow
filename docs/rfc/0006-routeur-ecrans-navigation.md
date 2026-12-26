# RFC 0006 — Routeur : plusieurs écrans, navigation et routes par fichiers

- **Statut** : Acceptée, R1 réalisée (B-076a1 : motifs, pile, retour, `not-found` ; B-076a2 : layouts, démo) ; R2 réalisée (B-076b1 : `<Router>`, `Link`, `useRouter`, `useParams` en TypeScript ; B-076b2 : routes lues dans `app/`, alias `next/link` et `next/navigation`)
- **Date** : 2026-12-25
- **Version cible** : 0.4 → 0.6
- **Backlog** : B-076 (remplace B-022), débloque B-101
- **Liée à** : [RFC 0003](0003-depot-github-vers-app.md) (dépôt Next.js → app),
  [RFC 0004](0004-couche-typescript-multi-langage.md) (TypeScript),
  [RFC 0005](0005-parite-expo-et-au-dela.md) (Expo Router),
  [ADR 0010](../adr/0010-noyau-rust-langages-en-couches.md) (noyau Rust),
  [ADR 0012](../adr/0012-typescript-quickjs-reactivite-cote-js.md) (réactivité côté JS)

## 1. Le problème

Une app Naflow n'a aujourd'hui qu'**un écran**. En TypeScript, `naflow` lit `app/page.tsx`
et `app/layout.tsx`, et rien d'autre ([guide](../guide/typescript.md)). En Rust, chacun
improvise avec `show` et `on_back`.

Or toute vraie app a plusieurs écrans : une liste et son détail, des réglages, une connexion,
des onglets. Les priorités du propriétaire en dépendent directement :

- **Priorité 1** (passage Next.js → mobile) : un site Next.js est un **arbre de routes**
  (`app/produits/[id]/page.tsx`). Sans routeur, `naflow init` ne peut proposer qu'une coque
  web, jamais une app native qui reprend ces routes (B-101).
- **Priorité 2** (TypeScript sans Rust) : un développeur JS attend `Link`, `useRouter()` et
  `useParams()`, comme dans Next.js ou Expo Router.
- **Priorité 6** (parité Expo) : Expo Router (routes par fichiers, pile, onglets, modales,
  liens profonds) est l'un des piliers d'Expo.

## 2. Objectifs

1. **Les routes de Next.js, telles quelles** : `app/<chemin>/page.tsx` devient un écran,
   avec la même syntaxe (`[id]`, `[...slug]`, `[[...slug]]`, `(groupe)`, `layout.tsx`
   imbriqués). Un développeur Next.js n'a rien à apprendre.
2. **Une navigation native** : pile d'écrans, bouton et geste retour, transitions fluides,
   état de l'écran précédent conservé quand on revient.
3. **Rien de ce qui touche une frame en JavaScript** ([ADR 0010](../adr/0010-noyau-rust-langages-en-couches.md)) :
   la pile, les transitions et le retour vivent en Rust. Le JavaScript ne fait que
   **demander** une navigation et **construire** un écran quand le noyau le lui demande.
4. **La même API en Rust et en TypeScript**, testable sans téléphone
   (`naflow::headless::Headless`).
5. Ensuite : onglets, modales, liens profonds (`monapp://produits/42`, liens https).

**Hors du sujet** : le rendu côté serveur, `searchParams` dynamiques reçus d'un serveur, le
préchargement réseau (`prefetch`). Une app Naflow n'a pas de serveur de pages.

## 3. Conception

### 3.1 Le noyau : une pile d'écrans en Rust (crate `naflow-router`)

```rust
use naflow::router::{router, Routes, navigate, back};

fn app() -> AnyView {
    router(
        Routes::new()
            .page("/", accueil)
            .page("/produits", produits)
            .page("/produits/[id]", |p| produit(p.get("id")))
            .layout("/produits", cadre_produits),
    )
    .any()
}

// Ailleurs, dans un bouton :
navigate("/produits/42");   // empile l'écran
back();                     // dépile (comme le bouton retour)
```

- **Correspondance des routes** : une fonction pure, `match_route(motif, chemin)`, rend les
  paramètres ou rien. L'ordre de priorité est celui de Next.js : segment fixe, puis `[id]`,
  puis `[...slug]`, puis `[[...slug]]`. Une adresse inconnue affiche l'écran « introuvable »
  (`not-found`), jamais une erreur. Les groupes `(nom)` ne comptent pas dans l'adresse.
- **La pile** : chaque écran ouvert est une entrée (adresse, paramètres, portée réactive,
  nœud). `navigate` empile, `replace` remplace le sommet, `back` dépile, `reset` vide la pile.
  Ces fonctions écrivent un signal : elles ne touchent jamais l'arbre pendant un emprunt
  (piège connu de `with_tree`, voir `CLAUDE.md`).
- **Les écrans du dessous restent vivants**, masqués (`hidden`, donc hors de la mise en page
  par taffy). Revenir en arrière retrouve la saisie et la position de défilement, comme sur
  Android et iOS. Un écran dépilé est détruit avec sa portée : ses effets et ses
  gestionnaires `on_back` disparaissent.
- **Le retour** : le routeur s'enregistre avec `on_back`. Il dépile s'il reste plus d'un
  écran. Sinon il laisse la main, et l'app se ferme sur Android, comme aujourd'hui. Un écran
  peut toujours intercepter le retour avant le routeur, par exemple pour un brouillon non
  enregistré : son gestionnaire est plus récent.
- **Les layouts** : un `layout` enveloppe toutes les routes sous son chemin. Il reste monté
  tant qu'on navigue sous lui : l'en-tête ne clignote pas d'un écran à l'autre.
- **Les transitions** : glissement horizontal (Android, iOS) ou fondu, animés en Rust
  (`animated`, ressort), sur le nœud de l'écran. Une transition interrompue (retour pendant
  l'animation) repart de la position courante. Le JavaScript n'est jamais appelé pendant
  l'animation.

### 3.2 TypeScript : routes par fichiers, API de Next.js

La structure reste celle de l'[ADR 0012](../adr/0012-typescript-quickjs-reactivite-cote-js.md) ;
elle s'étend simplement à tout l'arbre `app/` :

```text
app/
├── layout.tsx              cadre de toute l'app
├── page.tsx                /
├── not-found.tsx           adresse inconnue (facultatif)
└── produits/
    ├── layout.tsx          cadre des écrans produits
    ├── page.tsx            /produits
    └── [id]/page.tsx       /produits/42 → params.id === "42"
```

- `naflow dev` et `naflow build` lisent `app/` et génèrent la table des routes dans
  `.naflow/entry.tsx` (comme ils génèrent aujourd'hui `mount(Layout(Page))`). Chaque route
  donne au noyau son motif et une fonction qui construit l'écran.
- `@naflow/ui` exporte les noms de Next.js :
  - `Link` (`href`, `replace`) ;
  - `useRouter()` (`push`, `replace`, `back`) ;
  - `useParams()`, `usePathname()`.
- Le bundler fait pointer `next/link` et `next/navigation` vers ces exports. Un composant
  Next.js qui n'utilise que ces API se compile **sans modification**. Ce qui n'a pas
  d'équivalent (`redirect` côté serveur, `cookies()`, `"use server"`) est signalé à la
  compilation, avec le fichier et la ligne. Ce signalement réutilise les causes de
  `naflow-next` ([ADR 0013](../adr/0013-parseur-oxc-analyse-next.md)).
- **Pas d'appel JavaScript imbriqué** ([ADR 0012](../adr/0012-typescript-quickjs-reactivite-cote-js.md)) :
  `router.push("/x")` met la demande en file, `__naflow.navigate` ne rappelle jamais le JS.
  Le noyau demande ensuite la construction du nouvel écran, comme pour un emplacement
  (`Show`, `For`). La transition démarre quand l'écran est construit.

### 3.3 Onglets et modales

- **Onglets** : un `layout` peut déclarer des onglets (`<Tabs>` en TS, `tabs(...)` en Rust).
  Chaque onglet a sa propre pile. Le retour dépile l'onglet courant, puis revient au premier
  onglet, puis ferme l'app (comportement Android).
- **Modales** : `navigate("/connexion", { modal: true })` ouvre un écran par-dessus, qui
  monte depuis le bas. Le retour le ferme d'abord.

### 3.4 Liens profonds

- `naflow.toml`, section `[liens]` : `schema = "monapp"`, et les domaines https vérifiés
  (`domaines = ["exemple.fr"]`). `naflow sync` écrit les filtres d'intention Android et les
  types d'URL iOS.
- Au lancement, ou quand l'app est déjà ouverte, l'adresse reçue passe par
  `match_route`. **Elle n'est pas fiable** : une adresse inconnue mène à `not-found`, et les
  paramètres restent des chaînes que l'écran valide. Les liens profonds ne peuvent jamais
  ouvrir autre chose qu'une route déclarée (voir [SECURITY.md](../../SECURITY.md)).
- Typage : `naflow` génère le type des adresses connues (`"/produits/[id]"`), pour que
  `Link href` soit vérifié par TypeScript (comme les « typed routes » de Next.js).

## 4. Phases

| Phase | Contenu | Vérification | Backlog |
|---|---|---|---|
| **R1** | Crate `naflow-router` : `match_route` (priorités de Next.js), pile, `navigate`/`replace`/`back`/`reset`, retour Android, layouts, `not-found` ; démo à deux écrans | Tests purs du matcher ; tests headless (pile, retour, état gardé, portée détruite) ; captures | B-076a |
| **R2** | TypeScript : routes par fichiers de `app/`, `Link`, `useRouter`, `useParams`, `usePathname`, alias `next/link` et `next/navigation` | Tests avec le téléphone simulé ; app d'exemple à trois écrans | B-076b |
| **R3** | Transitions animées en Rust (glissement, fondu), interruptibles | Bench : aucune frame au-delà du budget pendant la transition ; captures | B-076c |
| **R4** | Onglets (une pile par onglet) et modales | Tests headless | B-076d |
| **R5** | Liens profonds (`[liens]`, Android puis iOS), adresses typées | Émulateur : `adb shell am start -d monapp://…` | B-076e |
| **Ensuite** | B-101 : `naflow init` propose une app native qui reprend les routes embarquables du site Next.js | `examples/next-nest` | B-101 |

R1 et R2 suffisent à débloquer B-101. R3 à R5 peuvent suivre dans n'importe quel ordre.

## 5. Alternatives écartées

- **Un routeur en JavaScript** (comme React Navigation) : la pile et les transitions
  seraient pilotées par le JS. C'est contraire à l'ADR 0010 : une transition saccaderait dès
  que le JavaScript est occupé.
- **Les contrôleurs natifs** (`Fragment` Android, `UINavigationController` iOS) : Naflow
  dessine toute l'interface sur une seule surface GPU. Un écran natif par route casserait ce
  modèle, et les tests headless.
- **Reconstruire l'écran précédent au retour** : moins de mémoire, mais la saisie et le
  défilement seraient perdus, et le retour coûterait une construction. Garder les écrans
  masqués est le comportement attendu sur mobile. La profondeur de pile reste petite en
  pratique (voir questions ouvertes).
- **Une syntaxe de routes propre à Naflow** : inutile. Celle de Next.js est connue,
  documentée, et déjà lue par `naflow-next` (B-013). La reprendre rend le passage
  Next.js → app direct.

## 6. Questions ouvertes

1. Faut-il borner la profondeur de pile (par exemple détruire les écrans au-delà de 10, puis
   les reconstruire au retour) ? À décider avec une mesure de mémoire en R1.
2. Les `searchParams` (`?tri=prix`) : simple chaîne parsée côté écran, ou paramètres typés ?
   Proposition : `useSearchParams()` en lecture seule, sans effet sur la correspondance.
3. iOS : le geste « glisser depuis le bord » pour revenir (R3) demande une reconnaissance de
   geste dédiée dans le noyau. Pas de Mac pour l'essayer : compilé seulement, comme le reste
   d'iOS.
4. La rotation et la mise en arrière-plan : la pile doit-elle survivre à la destruction de
   l'activité Android (`onSaveInstanceState`) ? Proposition : oui pour l'adresse seule, en R5.
