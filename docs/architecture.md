# Architecture

## Vue d'ensemble

```
┌───────────────────────────────────────────────────────────────┐
│ Application : fn app() -> impl View        (naflow::prelude)  │
├───────────────────────────────────────────────────────────────┤
│ naflow            façade : prelude, main!, run, headless      │
├───────────────┬───────────────────────────────────────────────┤
│ naflow-shell  │ fenêtre et cycle de vie (winit) : Android      │
│               │ NativeActivity, iOS UIKit, macOS/Windows/Linux │
├───────────────┼───────────────────────────────────────────────┤
│ naflow-render │ wgpu : ubershader WGSL, atlas de glyphes,      │
│               │ 1 draw call instancié par frame                │
├───────────────┼───────────────────────────────────────────────┤
│ naflow-core   │ arbre de nœuds, layout (taffy), texte          │
│               │ (cosmic-text), gestes, animations, widgets     │
├───────────────┼───────────────────────────────────────────────┤
│ naflow-reactive│ signaux, effets, memo, batch, scopes          │
└───────────────┴───────────────────────────────────────────────┘
  Vulkan / GLES (Android) · Metal (iOS, macOS) · DX12 (Windows)
```

Chaque crate ne dépend que des couches situées en dessous d'elle.

| Crate | Rôle | Fichiers clés |
|---|---|---|
| `naflow-reactive` | Moteur réactif à grain fin | `src/lib.rs` |
| `naflow-core` | Tout ce qui est indépendant du GPU et de la plateforme | `tree.rs`, `view.rs`, `widgets.rs`, `app.rs`, `text.rs`, `anim.rs` |
| `naflow-render` | Traduit une `Scene` en commandes GPU | `lib.rs`, `shader.wgsl`, `offscreen.rs` |
| `naflow-shell` | Relie l'app au système (fenêtre, surface GPU, entrées) | `lib.rs` |
| `naflow` | API publique et outils de test | `lib.rs`, `headless.rs` |
| `naflow-router` | Plusieurs écrans ([RFC 0006](rfc/0006-routeur-ecrans-navigation.md)) : motifs de routes de Next.js et leurs priorités (fonctions pures), pile d'écrans masqués, retour | `pattern.rs`, `lib.rs` |
| `naflow-web-android` | Coque web Android : WebView plein écran (classe Java compilée en dex au build, [ADR 0011](adr/0011-coque-web-android-dex-embarque.md)) pilotée par `naflow-web` via JNI ; code `unsafe` confiné (2 blocs) | `src/android.rs`, `java/`, `build.rs` |
| `naflow-android` | API Java d'Android pour les modules natifs (presse-papiers, vibreur, liens, écran allumé) par JNI, et une petite classe Java en dex pour le thread UI ; deux blocs `unsafe` ([ADR 0011](adr/0011-coque-web-android-dex-embarque.md), amendements) | `src/android.rs`, `java/`, `build.rs` |
| `naflow-web` | Coque web ([RFC 0002](rfc/0002-site-web-vers-app.md)) : configuration et politique de navigation (dans l'app, navigateur ou refus), indépendantes de la plateforme | `lib.rs` |
| `naflow-config` | Lecture et validation de `naflow.toml` ([guide](guide/naflow-toml.md)) ; génère les métadonnées Android et le `Info.plist` | `lib.rs`, `module.rs` |
| `naflow-modules` | Fonctionnalités natives façon `expo-*` ([guide](guide/modules.md)) : un trait `Backend`, des backends Android, iOS, bureau et simulé | `lib.rs`, `platform/`, `mock.rs` |
| `naflow-cli` | La commande `naflow` ([guide](guide/cli.md)) : `new`, `doctor`, `check`, `sync`, `build`/`run android` ; machine simulée (`Host`) pour les tests | `lib.rs`, `sync.rs`, `android.rs`, `doctor.rs`, `new.rs` |
| `naflow-js` | Apps en TypeScript/JSX ([guide](guide/typescript.md), [ADR 0012](adr/0012-typescript-quickjs-reactivite-cote-js.md)) : QuickJS embarqué, description JSON → éléments natifs, cellules réactives | `engine.rs`, `build.rs` |
| `packages/naflow-ui` (npm) | `@naflow/ui` : signaux, composants (`Col`, `Text`, `Button`…), runtime JSX, types ; embarqué dans la CLI | `index.ts`, `jsx-runtime.ts` |

## Le cycle de vie d'une mise à jour

```
toucher ──► App::handle(Event)
              │  hit-test (ordre de peinture inverse) → on_click …
              ▼
         signal.set(v) ──► effets abonnés (ordre de création, en lot)
                              │  ex. : nouveau texte d'un nœud, nouvelle couleur
                              ▼
                         mutation ciblée de l'arbre (1 nœud)
                              │
App::frame(now) ◄────────────┘   (seulement si needs_frame())
  1. animations (ressorts) + défilement inertiel
  2. layout flexbox (taffy, incrémental)
  3. publication des métriques de défilement (listes virtualisées) → re-layout si besoin
  4. peinture → Scene (liste de primitives)
              ▼
Renderer::prepare  (glyphes rasterisés une fois → atlas, instances → buffer GPU)
Renderer::render   (1 draw call)
```

**Pourquoi c'est rapide :** il n'y a ni DOM virtuel ni comparaison d'arbres. `app()`
s'exécute une seule fois. Ensuite, chaque propriété réactive est un petit effet qui ne
modifie que son nœud.

## Réactivité (`naflow-reactive`)

- **Runtime local au thread** (`thread_local!`), avec des slotmaps pour les signaux, les
  effets et les propriétaires.
- `Signal<T>` est `Copy` : on le capture sans `clone()` dans les closures.
- **Suivi automatique** : lire un signal dans un effet abonne cet effet au signal.
- **Propriétaires (scopes)** : chaque effet appartient à un scope. `dynamic`, `show` et
  `for_each` créent des scopes enfants qui sont détruits avec leur vue, ce qui libère tous
  les signaux, effets et `on_cleanup`. Le test `navigation_entre_onglets_sans_fuite` le
  vérifie.
- **Règle d'or** : on n'écrit jamais un signal pendant un emprunt de l'arbre
  (`with_tree`). Les callbacks utilisateur sont appelés hors emprunt.

## Arbre et layout (`naflow-core`)

- L'arbre vit dans un `RefCell<Option<Tree>>` local au thread. On y accède avec des
  emprunts courts (`with_tree`).
- **Layout** : taffy (flexbox + grid), avec la **sémantique React Native** :
  conteneurs en `flex_shrink: 0` et `min_size: 0`, `.grow(v)` = `flex: v`
  (`basis 0, shrink 1`), et `row` aligné au centre par défaut.
- **Texte** : cosmic-text pour la mise en forme, Inter embarquée, repli sur les polices du
  système (`/system/fonts` sous Android, `/System/Library/Fonts` sous iOS). Le style de
  texte est hérité comme en CSS.
- **Peinture** : parcours en profondeur avec transformations (translation, échelle),
  élimination de ce qui est hors écran, clip arrondi et décalage des zones défilantes.

## Rendu (`naflow-render`)

- **Un seul ubershader WGSL**, où chaque instance est une primitive : rectangle arrondi
  avec bordure, ombre, glyphe monochrome, glyphe couleur (emoji) ou image.
- **SDF** : les coins arrondis, les bordures et le clip sont calculés au pixel près dans le
  shader. Les ombres utilisent l'approximation gaussienne d'Evan Wallace.
- **Atlas** : R8 pour les glyphes monochromes, RGBA pour les emoji et les images
  (2048², allocateur etagere). Quand un atlas est plein, il est réinitialisé et la frame
  est reconstruite.
- **Couleurs** : alpha prémultiplié, mélange dans l'espace sRGB, comme les navigateurs et
  Figma ([ADR 0008](adr/0008-melange-srgb.md)).

## Plateforme (`naflow-shell`)

- winit 0.30 (`ApplicationHandler`), un seul chemin de code pour toutes les plateformes.
- **Android** : NativeActivity, sans une ligne de Java ou de Kotlin. La surface GPU est
  recréée à `resumed` et libérée à `suspended`.
- **Économie d'énergie** : `ControlFlow::Wait`. On ne redessine que si `needs_frame()`
  est vrai (animation, défilement inertiel ou changement d'état).
- **Clavier virtuel** : `set_ime_allowed` quand un champ a le focus.

## Tests headless

`naflow::headless::Headless` exécute l'app sans fenêtre, avec une horloge simulée à 60 Hz.
Le rendu passe par le vrai GPU, en logiciel si nécessaire (lavapipe). Voir
[guide/tests.md](guide/tests.md).

## Limites connues de l'architecture actuelle

- La peinture est refaite entièrement à chaque frame demandée (environ 0,5 ms pour 5 000
  nœuds). Une peinture incrémentale par zones sales est prévue.
- Un seul pointeur est suivi (pas de multi-touch).
- Un seul thread UI. Le travail lourd devra passer par une API de tâches asynchrones (à concevoir).
