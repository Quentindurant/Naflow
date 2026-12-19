# ADR 0013 — Analyse des projets Next.js avec le parseur `oxc`

| Statut | Date |
|---|---|
| Acceptée | 2026-12-19 |

## Contexte
La [RFC 0003](../rfc/0003-depot-github-vers-app.md) demande un analyseur de compatibilité :
pour chaque route d'un projet Next.js, dire si elle peut être embarquée dans l'app ou si
elle reste connectée au serveur, **avec une raison compréhensible**. Le noyau reste en Rust
([ADR 0010](0010-noyau-rust-langages-en-couches.md)), et la CLI ne doit pas dépendre de Node
pour cette analyse : elle doit marcher avant même `npm install`.

Il faut donc lire du TypeScript/JSX depuis Rust. Une recherche de texte (`cookies(`) se
tromperait sur les commentaires, les chaînes, les alias (`import { cookies as c }`) et les
directives (`"use server"` en tête de fichier ou dans une fonction).

## Décision
- L'analyse vit dans une crate dédiée, `naflow-next`, utilisée par `naflow analyser`.
- Elle lit le code avec **`oxc`** (`oxc_parser`, `oxc_ast`, `oxc_ast_visit`) : parseur
  JavaScript/TypeScript/JSX complet, en Rust, licence MIT. Seul l'arbre syntaxique est
  utilisé (pas d'analyse sémantique, pas de transformation).
- La version d'`oxc` suit le MSRV du projet : 0.158 est la dernière compatible avec Rust 1.97.
  Le job CI « MSRV » refusera une montée de version qui l'exigerait plus récent.
- Un fichier que le parseur ne lit pas classe sa route **connectée, par prudence** (jamais
  « embarquée » à tort).

## Conséquences
- 37 crates de plus dans l'arbre (familles `oxc_*` et `icu_*` pour la segmentation Unicode),
  toutes sous licences déjà acceptées par `cargo deny`.
- Le binaire `naflow` passe de 1,47 Mo à 2,32 Mo (Linux, release). Rien ne change dans
  les apps : l'analyseur n'est jamais embarqué.
- Les mêmes outils serviront aux étapes suivantes : Pages Router, alias de `tsconfig.json`,
  passage de `next/image` en `unoptimized`, `naflow init` (B-101).

## Alternatives écartées
- **`swc`** : parseur éprouvé (celui de Next.js lui-même), mais beaucoup plus lourd à
  compiler, et une API qui change souvent.
- **Appeler Node** (`next build`, ou un script TypeScript) : exige les dépendances du
  projet installées et un build complet. C'est la vérité finale (le test de
  `examples/next-nest` la vérifie), pas un outil d'analyse rapide qui explique ses raisons.
- **Expressions régulières** : fausses alertes dans les commentaires et les chaînes, alias
  manqués.
