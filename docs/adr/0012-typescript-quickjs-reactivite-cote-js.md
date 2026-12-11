# ADR 0012 — Apps en TypeScript : QuickJS embarqué, réactivité côté JS, structure de projet imposée

| Statut | Date |
|---|---|
| Acceptée | 2026-12-11 |

## Contexte
La [RFC 0004](../rfc/0004-couche-typescript-multi-langage.md) prévoit d'écrire une app Naflow en
TypeScript/JSX sans perdre la fluidité du noyau Rust ([ADR 0010](0010-noyau-rust-langages-en-couches.md)).
Le propriétaire veut pouvoir passer d'un projet web (Next.js) à une vraie app native, et
accepte qu'on **impose une organisation des fichiers** si cela rend la conversion possible.

Quatre décisions étaient à prendre : le moteur JavaScript, l'endroit où vit la
réactivité, la compilation du TypeScript, et la structure d'un projet.

## Décision

### 1. Moteur : QuickJS, via `rquickjs`
- Environ 1,7 Mo dans l'APK, interprète conforme ES2023, licence MIT, simple à embarquer.
- Sur Android et iOS, `rquickjs` ne fournit pas de liaisons C précompilées : elles sont
  générées par bindgen (libclang). `naflow build android` passe les en-têtes du NDK
  (`BINDGEN_EXTRA_CLANG_ARGS_<cible>=--sysroot=…`), et `naflow doctor` vérifie libclang.
- Hermes (React Native) reste une piste pour plus tard : bytecode précompilé, démarrage
  plus rapide. C'est la phase P3 de la RFC 0004, avec mesures.

### 2. La réactivité vit côté JavaScript ; le noyau reçoit des **cellules**
Ce point s'écarte de la RFC 0004, qui faisait vivre les signaux en Rust.
- `@naflow/ui` contient un petit système de signaux, d'effets et de mémos (comme SolidJS).
  Un composant s'exécute **une fois**. Une valeur qui change à l'écran est une fonction ou
  un signal.
- Le JavaScript décrit l'interface en JSON. Chaque valeur réactive devient une **cellule**,
  un signal Rust : le JS y écrit la nouvelle valeur, et seul le nœud qui la lit est mis à
  jour par le noyau. Un contenu conditionnel ou une liste devient un **emplacement**,
  reconstruit à part.
- **Aucun appel JavaScript imbriqué.** Les fonctions `__naflow.*` ne rappellent jamais le JS.
  Un événement qui arrive pendant que le JS s'exécute est mis en file. Le moteur n'a donc
  besoin d'aucun code `unsafe` (`#![forbid(unsafe_code)]`), et l'état est toujours
  cohérent.
- Le JavaScript ne tourne **que quand un état change** : un tap, une saisie. Le dessin, la
  mise en page, les animations et le défilement restent entièrement en Rust.

### 3. Compilation : esbuild, version épinglée
`naflow` compile `app/` en un seul fichier avec `npx esbuild@<version épinglée>` (Node 18 ou
plus récent est requis sur la machine de développement, pas sur le téléphone). Le paquet
`@naflow/ui` est **embarqué dans la CLI** et écrit dans `.naflow/ui/` : il correspond
toujours à la version de Naflow, sans publication npm.

### 4. Structure imposée, calquée sur l'App Router de Next.js
```text
naflow.toml          configuration
app/page.tsx         écran d'accueil (export default)
app/layout.tsx       cadre commun (facultatif)
components/ lib/ assets/
Cargo.toml .naflow/  générés par naflow (ne pas modifier)
```
Un développeur Next.js retrouve ses repères, et les écrans suivants (`app/<route>/page.tsx`)
seront associés aux routes par `naflow-router` (B-076). Pas de balises HTML : `<div>` est
refusé, et TypeScript le signale dès l'éditeur. On utilise `<Col>`, `<Row>`, `<Text>`,
`<Button>`…, rendus en éléments natifs.

## Conséquences
- ➕ Une vraie app native en TypeScript : pas de WebView ni de DOM ; les mêmes éléments, le même
  rendu GPU et les mêmes performances de défilement qu'une app Rust.
- ➕ Testable sans téléphone : l'exemple est compilé, exécuté et rendu en CI
  (`cargo test -p naflow-js -- --ignored`).
- ➕ Erreur JavaScript : écran lisible (message et pile d'appels) plutôt qu'un plantage.
- ➖ +1,7 Mo dans l'APK. La logique JS est interprétée : iOS interdit le JIT aux moteurs tiers.
- ➖ Il faut Node et libclang sur la machine de développement.
- ➖ Pas de compatibilité avec les composants React existants (pas de DOM virtuel). C'est un
  choix : React re-rend des arbres entiers, ce qui va contre le modèle de Naflow.

## Alternatives écartées
- **Signaux en Rust rappelant des closures JS** (RFC 0004 d'origine) : les appels JS
  imbriqués (JS, puis Rust, puis JS) imposent soit du code `unsafe`, soit des verrous
  réentrants dans QuickJS.
- **Boa** (moteur JS en Rust pur) : pas de C à compiler, mais un binaire plus gros et un
  interprète plus lent.
- **Transpileur Rust (oxc, swc) dans la CLI** : pas besoin de Node, mais une grosse
  dépendance et un bundler à réécrire. À reconsidérer si l'on veut supprimer Node.
- **Compatibilité React (re-rendu + diff)** : le moteur de Naflow est à grain fin, et un DOM
  virtuel annulerait son avantage.
