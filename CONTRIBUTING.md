# Contribuer à Naflow

L'objectif est une **traçabilité totale** : pour chaque ligne de code, on doit pouvoir
retrouver *quoi* (commit), *pourquoi* (ADR ou RFC), *quand* (CHANGELOG et tag) et
*comment c'est vérifié* (test ou bench).

> Un agent Claude contribue aussi en continu, avec les mêmes règles ; ses consignes sont
> dans [CLAUDE.md](CLAUDE.md) et [docs/agent/README.md](docs/agent/README.md).

## 1. Messages de commit : Conventional Commits

```
<type>(<portée>): <résumé à l'impératif, en français>

<corps : le pourquoi, pas le comment>

Refs: RFC 0001, ADR 0003, #12
```

| Type | Usage | Effet sur la version |
|---|---|---|
| `feat` | Nouvelle fonctionnalité | mineur (correctif en `0.y`) |
| `fix` | Correction de bug | correctif |
| `perf` | Amélioration de performance | correctif |
| `refactor` | Restructuration sans changement de comportement | — |
| `docs` | Documentation | — |
| `test` | Tests | — |
| `build` | Build, dépendances, scripts | — |
| `ci` | Intégration continue | — |
| `chore` | Maintenance, release | — |

Un changement **incompatible** s'écrit `feat(core)!: …` et le corps contient une ligne
`BREAKING CHANGE: <description et migration>`.

**Portées** : `reactive`, `core`, `render`, `shell`, `naflow`, `demo`, `cli`, `web`,
`docs`, `scripts`, `ci`.

Exemples :
```
feat(core): ajoute la gestion de la safe area
fix(render): corrige le clip arrondi des images dans une liste défilante
perf(core): peinture incrémentale des zones modifiées
docs(adr): ADR 0010 — navigation par pile
```

## 2. Le CHANGELOG à chaque changement visible

Tout changement visible par un utilisateur de Naflow ajoute une ligne sous
`## [Unreleased]` dans [CHANGELOG.md](CHANGELOG.md), **dans le même commit**, dans la bonne
catégorie (Ajouté, Modifié, Déprécié, Supprimé, Corrigé, Sécurité).

## 3. Décider, puis coder

| Situation | Document |
|---|---|
| Choix technique structurant (dépendance, architecture, format) | Nouvel [ADR](docs/adr/README.md) |
| Grosse fonctionnalité ou changement d'API publique | [RFC](docs/rfc/README.md) **avant** le code |
| Bug ou petite amélioration | Le commit et le CHANGELOG suffisent |

## 4. Définition de « terminé »

- [ ] `cargo test --workspace --release` passe
- [ ] Nouveau comportement couvert par un test (headless si c'est de l'interface)
- [ ] Toute affirmation de performance accompagnée d'une mesure (`--bin bench`)
- [ ] Aucun avertissement du compilateur
- [ ] CHANGELOG mis à jour
- [ ] Documentation mise à jour (guide de l'API, déploiement…)
- [ ] [docs/verification.md](docs/verification.md) mis à jour si quelque chose a été testé sur un appareil

## 5. Branches et pull requests

- Branches : `feat/<sujet>`, `fix/<sujet>`, `docs/<sujet>`.
- Une PR = un sujet. Le modèle de PR rappelle la checklist.
- Fusion sur `main` uniquement si la CI passe.

## 6. Commandes utiles

```bash
cargo test --workspace --release                       # tests
cargo fmt --all                                        # format (rustfmt.toml, vérifié en CI)
cargo clippy --workspace --all-targets -- -D warnings  # lint, aucun avertissement toléré
cargo run -p naflow-demo --release                     # démo desktop
cargo run -p naflow-demo --release --bin bench         # performances
scripts/bench-comparer.sh origin/main /tmp/bench       # comparé à main, comme le job CI « Performance »
cargo run -p naflow-demo --release --bin screenshots -- screenshots
scripts/build-android.sh                               # APK de la démo (via la CLI naflow)
scripts/release.sh X.Y.Z                               # préparer une version
```
