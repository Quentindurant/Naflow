# RFC 0004 — Écrire une app Naflow en TypeScript (et d'autres langages), noyau en Rust

| | |
|---|---|
| **Statut** | Acceptée, P0 et P1 réalisées ([ADR 0012](../adr/0012-typescript-quickjs-reactivite-cote-js.md) : la réactivité vit côté JS, le noyau reçoit des cellules) |
| **Date** | 2026-12-09 |
| **Version cible** | 0.5 → 0.8 |
| **Décision liée** | [ADR 0010](../adr/0010-noyau-rust-langages-en-couches.md) : le noyau reste en Rust |
| **Voir aussi** | [RFC 0003](0003-depot-github-vers-app.md) (projets web existants) |

## Problème

Aujourd'hui, une app Naflow s'écrit en Rust. C'est le maximum de performance, mais c'est
un frein énorme : la majorité des développeurs d'apps viennent de JavaScript/TypeScript,
et Rust a la réputation d'être difficile. L'objectif de Naflow est de rendre le
développement mobile **accessible à presque tout le monde**, sans perdre la fluidité.

## Principe

```
 Rust direct · TypeScript / JSX · projets web (RFC 0002/0003) · autres langages (API C)
───────────────────────────────────────────────────────────────────────────────────────
 Noyau Rust (inchangé) : rendu GPU, layout, texte, gestes, animations, défilement,
 réactivité, cache réseau, accès au natif
```

**Règle d'or : rien de ce qui touche une frame ne passe par le langage invité.**
- Les animations, le défilement inertiel, les transitions et le dessin tournent
  **entièrement en Rust**. Même si le JavaScript est occupé, l'interface reste à 60/120 Hz.
- Le code invité ne s'exécute **que lorsqu'un état change** (signaux), jamais à chaque frame.
- Les listes géantes, les images, le cache et le réseau restent en Rust ; le code invité
  ne reçoit que ce qui est visible.

## L'expérience visée (TypeScript)

```tsx
import { signal, Col, Text, Button, VirtualList } from "@naflow/ui";

export default function App() {
  const count = signal(0);
  return (
    <Col gap={16} center>
      <Text size={32} bold>{() => `Compteur : ${count.get()}`}</Text>
      <Button onClick={() => count.update(c => c + 1)}>+1</Button>
      <VirtualList count={100_000} rowHeight={72} row={i => <Text>Ligne {i}</Text>} />
    </Col>
  );
}
```

```bash
bunx naflow dev android     # Bun côté développeur : bundling, rechargement à chaud
```

- **Même modèle que le Rust** : signaux à grain fin, le composant s'exécute une seule fois
  (comme SolidJS), pas de DOM virtuel.
- **Types complets** : chaque widget et modificateur du [guide de l'API](../guide/api.md) a
  son équivalent typé.

## Architecture

| Pièce | Rôle |
|---|---|
| **Moteur JS embarqué** | Exécute le bundle sur le téléphone. Candidats : **QuickJS** (≈ 1 Mo, simple à embarquer en Rust via `rquickjs`) ou **Hermes** (le moteur de React Native, bytecode précompilé, démarrage rapide). |
| **`naflow-js`** (crate Rust) | Lie le moteur au noyau : création des nœuds, signaux partagés, effets, événements. |
| **`@naflow/ui`** (npm) | Composants et types TypeScript, runtime JSX. |
| **CLI (Bun)** | Bundle le TypeScript, précompile en bytecode, rechargement à chaud en développement. **Bun ne tourne pas sur le téléphone** : il n'est pas conçu pour ça. |
| **`naflow-ffi`** (API C stable) | Porte d'entrée pour les autres langages (Kotlin, Swift, Python, Go, C#…), en-tête généré par `cbindgen`. |

### Frontière Rust ↔ JavaScript
- Les signaux vivent **dans le runtime Rust**. Le JS manipule des poignées (identifiants
  `u32`) : pas de copie de gros objets à chaque lecture.
- Les propriétés statiques sont envoyées **une fois** à la création ; les propriétés
  dynamiques deviennent des effets Rust qui rappellent une closure JS seulement quand leurs
  dépendances changent.
- Les animations déclarées en JS (`animated(cible, spring())`) sont **exécutées en Rust**.

## Coûts à accepter (honnêtement)

| Coût | Ordre de grandeur | Pourquoi |
|---|---|---|
| Taille de l'app | +1 Mo (QuickJS) à +2–3 Mo (Hermes) | Moteur JS embarqué |
| Exécution du code invité | Plus lente que du Rust | Interprété ; **iOS interdit le JIT** aux moteurs tiers |
| Démarrage | +quelques dizaines de ms | Chargement du bundle (atténué par le bytecode précompilé) |

Ces coûts touchent la **logique** de l'app, pas le rendu ni les animations. Une app Naflow
en TypeScript reste donc bien plus légère et fluide qu'une app React Native classique, et
un développeur peut toujours écrire un écran critique en Rust.

## Phases

| Phase | Contenu | Version |
|---|---|---|
| P0 | Prototype : QuickJS dans une app Naflow, `col`/`text`/`button`/signaux depuis du JS ; benchmark comparé au Rust | 0.5 |
| P1 | `@naflow/ui` + JSX + types, exemple complet (compteur, tâches, liste) | 0.6 |
| P2 | CLI Bun : `bunx naflow dev`, bundling, rechargement à chaud | 0.6 |
| P3 | Comparatif QuickJS / Hermes (taille, démarrage, vitesse) → ADR | 0.7 |
| P4 | `naflow-ffi` : API C stable + premier binding d'un autre langage | 0.8 |

## Critères de réussite
- La démo réécrite en TypeScript garde le même comportement (mêmes tests headless).
- Défilement et animations à pleine fréquence même pendant 100 ms de JS bloquant (test dédié).
- Surcoût mesuré et publié dans [performance.md](../performance.md).

## Alternatives écartées
- **Tout réécrire en JS (façon React Native)** : on perdrait l'intérêt du noyau Rust.
- **WebAssembly comme langage invité unique** : intéressant pour plus tard (plusieurs
  langages compilent vers Wasm), mais l'outillage mobile est encore moins mûr que QuickJS
  ou Hermes. À réévaluer en P4.
- **Embarquer Bun ou Node sur le téléphone** : trop lourd et non conçu pour iOS/Android.

## Questions ouvertes
- QuickJS d'abord (simple) ou Hermes directement (écosystème React Native) ?
- Compatibilité partielle avec des composants React existants : souhaitable ou piège ?
