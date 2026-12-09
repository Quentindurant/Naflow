# Politique de versions

## Versionnage sémantique

Naflow suit [SemVer 2.0.0](https://semver.org/lang/fr/) : `MAJEUR.MINEUR.CORRECTIF`.

- **Une seule version** pour toutes les crates de l'espace de travail
  (`[workspace.package] version` dans `Cargo.toml`). On ne publie jamais une crate seule.
- La version est disponible dans le code (`naflow::VERSION`) et écrite dans les logs au
  démarrage de chaque app.

### Avant 1.0 (phase actuelle : `0.y.z`)
| Changement | Version |
|---|---|
| Changement **incompatible** de l'API publique | `0.y` → `0.(y+1).0` |
| Nouvelle fonctionnalité compatible, correction, performance | `0.y.z` → `0.y.(z+1)` |

### À partir de 1.0
| Changement | Version |
|---|---|
| Incompatible | MAJEUR |
| Nouvelle fonctionnalité compatible | MINEUR |
| Correction compatible | CORRECTIF |

### Pré-versions
`1.0.0-alpha.1` → `1.0.0-beta.1` → `1.0.0-rc.1` → `1.0.0`.

### Qu'est-ce que l'« API publique » ?
Tout ce qui est accessible via `naflow::prelude`, les modules publics des crates
`naflow-*`, la macro `naflow::main!`, le format de configuration (`[package.metadata.android]`,
et bientôt `naflow.toml`), les commandes de la CLI et le comportement visuel documenté
(valeurs par défaut du layout, par exemple).

## Version minimale de Rust (MSRV)

`rust-version = "1.97"` (déclarée dans `Cargo.toml` et vérifiée en CI). En `0.y`, augmenter
la MSRV est un changement **mineur**, mentionné dans le CHANGELOG.

## Correspondance avec les stores

| Plateforme | Champ | Valeur |
|---|---|---|
| Android | `versionName` | La version SemVer, ex. `0.1.0` |
| Android | `versionCode` | Calculé par cargo-apk : `1<<24 \| MAJEUR<<16 \| MINEUR<<8 \| CORRECTIF` (`0.1.0` → `16777472`) |
| iOS | `CFBundleShortVersionString` | La version SemVer |
| iOS | `CFBundleVersion` | Numéro de build (numéro d'exécution de la CI) |

⚠️ Android : chaque composant doit rester **≤ 255**, et le suffixe de pré-version est
ignoré dans `versionCode`. Deux builds `1.0.0-rc.1` et `1.0.0-rc.2` ont donc le même
`versionCode` : Google Play refuse le second. Pour une app publiée, on incrémente le
correctif, ou on fixe `version_code` dans `[package.metadata.android]`.

## Du binaire au code : commit gravé dans l'app

Chaque app construite par `naflow build android` (ou par l'action GitHub) porte le **commit
git** de son code (suivi de `-dirty` s'il y avait des modifications non commitées) et la
**date du build** (`SOURCE_DATE_EPOCH` si défini, pour des builds reproductibles) :

- dans les journaux au démarrage : `app dev.naflow.demo 0.2.0 (commit 3f2a9c1b7d04, 2026-12-09) — Naflow 0.2.0` ;
- dans le code : `naflow::modules::application::info()`, champs `commit` et `build_date`,
  par exemple pour un écran « À propos » ou un rapport de bug.

Un APK trouvé sur un téléphone se relie donc toujours à son commit.

## Tags et branches

- `main` est toujours dans un état publiable : la CI doit passer.
- Chaque version a un **tag git annoté** `vX.Y.Z`, posé sur le commit
  `chore(release): vX.Y.Z`.
- Le workflow `release.yml` (tests, construction de l'APK, release GitHub avec les notes
  extraites du CHANGELOG, l'APK et son empreinte SHA-256) est lancé par le bouton
  « Publier une version » ou par un tag poussé à la main.
- Corrections d'une ancienne version (après 1.0) : branche `release/X.Y` depuis le tag.

## Processus de release

### En un clic (recommandé)
Sur GitHub : onglet **Actions** → **Publier une version** → **Run workflow**, puis saisir
la version (ex. `0.2.0`). Ça marche aussi depuis l'app GitHub sur téléphone. Le workflow :
1. lance les tests sur `main` ;
2. exécute `scripts/release.sh` : version dans `Cargo.toml`/`Cargo.lock`, section datée du
   CHANGELOG, commit `chore(release): vX.Y.Z` poussé sur `main`, tag `vX.Y.Z` ;
3. construit l'APK signé et crée la release GitHub.

Si la version saisie est déjà celle de `Cargo.toml` (version restée sans tag), il pose
seulement le tag, puis publie. Pour la **v0.1.0**, saisir la version `0.1.0` et le commit
`14bf5a4` (champ facultatif « commit »).

Seul un humain lance ce workflow : l'agent autonome ne publie jamais.

### À la main

```bash
# 1. Le CHANGELOG contient les entrées sous [Unreleased] (le script refuse s'il est vide)
# 2. Préparer la version : vérifie l'arbre, lance les tests, met à jour Cargo.toml,
#    Cargo.lock et le CHANGELOG, puis crée le commit et le tag annoté
scripts/release.sh 0.2.0

# 3. Publier
git push origin main --follow-tags
```

Après la release :
1. Mettre à jour [docs/verification.md](docs/verification.md) avec les tests effectués.
2. Cocher les éléments terminés dans [docs/roadmap.md](docs/roadmap.md).
