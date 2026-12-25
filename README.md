# Naflow

**Des apps mobiles natives en Rust : aussi rapides que possible, aussi simples à
déployer qu'un site web.**

Une seule base de code pour **Android et iOS** (et aussi macOS, Windows et Linux). Un rendu
GPU maison comme Flutter, une réactivité plus fine que React, et aucun runtime.

[![CI](https://github.com/Quentindurant/Naflow/actions/workflows/ci.yml/badge.svg)](https://github.com/Quentindurant/Naflow/actions/workflows/ci.yml)
![Version](https://img.shields.io/badge/version-0.1.0-6750A4)
![Licence](https://img.shields.io/badge/licence-MIT%20%2F%20Apache--2.0-blue)

> **Statut : v0.1.0, prototype.** Le moteur fonctionne de bout en bout (réactivité, layout,
> texte, rendu GPU, gestes, animations, APK Android), mais n'a pas encore été testé sur
> un appareil réel. Ce qui est vérifié, et comment : [docs/verification.md](docs/verification.md).

| Accueil | Compteur animé | Tâches | Liste de 100 000 lignes | Détail (routeur) |
|---|---|---|---|---|
| ![](screenshots/1-accueil.png) | ![](screenshots/2-compteur-anime.png) | ![](screenshots/3-taches.png) | ![](screenshots/4-liste-inertie.png) | ![](screenshots/5-detail.png) |

*Ce sont de vrais rendus GPU du moteur (en mode headless), pas des maquettes.*

## L'ambition

| | React Native | Flutter | PWA | **Naflow** |
|---|---|---|---|---|
| Langage | JavaScript | Dart | JavaScript | **Rust natif, sans runtime ni ramasse-miettes** |
| Mise à jour de l'UI | re-rendu + diff | rebuild + diff | DOM | **signaux : seule la propriété qui change** |
| Rendu identique partout | non | oui | non | **oui, 1 draw call par frame** |
| App au repos | — | — | — | **0 frame, 0 % CPU** |
| Déploiement | Gradle + Xcode + Metro | Gradle + Xcode | trivial, mais hors stores | **une commande** *(en cours, [RFC 0001](docs/rfc/0001-cli-naflow.md))* |
| Site web → app | — | — | c'est déjà un site | **`naflow web <url>`** *(prévu, [RFC 0002](docs/rfc/0002-site-web-vers-app.md))* |
| Projet Next.js / NestJS → app | réécriture | réécriture | partiel | **un clic depuis GitHub, code TS réutilisé** *(prévu, [RFC 0003](docs/rfc/0003-depot-github-vers-app.md))* |
| Langage de l'app | JS/TS | Dart | JS/TS | **Rust aujourd'hui, puis TypeScript, Kotlin, Swift, Python, C#…, toujours sur le noyau Rust** *(prévu, [RFC 0004](docs/rfc/0004-couche-typescript-multi-langage.md), [RFC 0005](docs/rfc/0005-parite-expo-et-au-dela.md))* |
| Fonctionnalités d'Expo (config en un fichier, modules natifs, routeur, rechargement à chaud, OTA, publication) | avec Expo | partiel | — | **toutes, sans service payant obligatoire** *(prévu, [RFC 0005](docs/rfc/0005-parite-expo-et-au-dela.md))* |
| Sécurité par défaut | à configurer | à configurer | navigateur | **aucun `unsafe`, dépendances auditées en CI, navigation web filtrée** *([SECURITY.md](SECURITY.md))* |

Pourquoi et comment : [docs/vision.md](docs/vision.md).

## En 20 lignes

```rust
use naflow::prelude::*;

fn app() -> impl View {
    let count = signal(0);
    col((
        text(move || format!("Compteur : {}", count.get())).font_size(32.0).bold(),
        row((
            button("−1").on_click(move || count.update(|c| *c -= 1)),
            button("+1").on_click(move || count.update(|c| *c += 1)),
        ))
        .gap(12.0),
        show(move || count.get() >= 10, || text("Bravo ! 🎉").color(theme::SUCCESS)),
    ))
    .gap(16.0)
    .center()
    .fill()
}

naflow::main!(app, "Mon app");
```

`app()` ne s'exécute **qu'une seule fois**. Quand `count` change, seul le texte qui le lit
est mis à jour.

## Démarrer

```bash
cargo install --git https://github.com/Quentindurant/Naflow naflow-cli
naflow new mon-app && cd mon-app            # une app prête à lancer et à tester
naflow new mon-app --typescript              # … ou en TypeScript/JSX, rendue en natif
naflow doctor                               # ce qui manque pour Android, et comment le corriger
naflow run android                          # compile, installe et lance sur le téléphone branché
git push                                    # sur GitHub : un APK à chaque push (action Naflow)
```

Tu as déjà un site ? `naflow web https://monsite.fr` crée l'app qui l'affiche (coque web :
liens du site dans l'app, le reste dans le navigateur) et construit son APK, en une commande.

Dans ce dépôt :

```bash
cargo run -p naflow-demo --release          # démo sur desktop
naflow -C examples/demo build android       # APK Android (≈ 4,2 Mo)
scripts/build-ios.sh "iPhone 15"            # simulateur iOS (sur Mac)
cargo test --workspace --release            # 14 tests, dont 8 d'interface de bout en bout
```

Guide complet : [docs/guide/demarrage.md](docs/guide/demarrage.md).

## Mesures (v0.1.0)

| Scénario | Temps |
|---|---|
| Frame après changement d'un signal (effets + layout + peinture) | **0,7 ms** |
| Frame de défilement inertiel | **0,48 ms** |
| Liste de **100 000 lignes**, frame d'inertie | **0,035 ms**, 171 nœuds en mémoire |
| App au repos | **0 frame** |

Mesuré sur un CPU serveur à 2,3 GHz sans GPU. Le budget d'une frame est de 16,7 ms à
60 Hz. Méthode et détails : [docs/performance.md](docs/performance.md).

## Documentation

| | |
|---|---|
| [Vision](docs/vision.md) | Pourquoi Naflow, objectifs mesurables |
| [Architecture](docs/architecture.md) | Les couches et le cycle d'une mise à jour |
| [Guide de l'API](docs/guide/api.md) | Widgets, modificateurs, réactivité, animations |
| [Tests](docs/guide/tests.md) | Tester son interface sans téléphone |
| [TypeScript](docs/guide/typescript.md) | Écrire son app en TypeScript/JSX, rendue **en natif** (pas de WebView) |
| [CLI `naflow`](docs/guide/cli.md) | `new`, `doctor`, `check`, `sync`, `build android`, `run android` |
| [`naflow.toml`](docs/guide/naflow-toml.md) | Configurer son app en un seul fichier (modules, permissions, liens profonds) |
| [Modules natifs](docs/guide/modules.md) | Appareil, application, permissions… (équivalents des `expo-*`), testables sans téléphone |
| [Android](docs/deploiement/android.md) · [iOS](docs/deploiement/ios.md) · [GitHub Actions](docs/deploiement/github-actions.md) | Déploiement ; un APK à chaque push |
| [Feuille de route](docs/roadmap.md) | De 0.1 à 1.0 |
| [ADR](docs/adr/README.md) · [RFC](docs/rfc/README.md) | Décisions et propositions (dont [Next.js/NestJS → app](docs/rfc/0003-depot-github-vers-app.md) et [parité Expo](docs/rfc/0005-parite-expo-et-au-dela.md)) |
| [Sécurité](SECURITY.md) | Signaler une faille, ce qui protège Naflow |
| [Index complet](docs/README.md) | |

## Un agent qui fait avancer le projet

Un agent Claude améliore Naflow **en continu et en autonomie** : il choisit l'élément le
plus utile du [backlog](docs/agent/BACKLOG.md), le réalise avec tests et docs, ouvre une
pull request et la fusionne si la CI est verte. On le pilote en écrivant ses souhaits dans
[docs/agent/PRIORITES.md](docs/agent/PRIORITES.md). Ce qu'il fait est noté dans le
[journal](docs/agent/JOURNAL.md). Le fonctionnement complet est dans
[docs/agent/README.md](docs/agent/README.md).

## Traçabilité

- **[CHANGELOG.md](CHANGELOG.md)** : chaque changement, version par version.
- **[VERSIONING.md](VERSIONING.md)** : SemVer, tags `vX.Y.Z`, correspondance avec les stores,
  processus de release (`scripts/release.sh`).
- **[CONTRIBUTING.md](CONTRIBUTING.md)** : Conventional Commits, définition de « terminé ».
- **CI** : chaque commit est testé, audité (failles, licences) et compilé pour 6 cibles.
- **Publication en un clic** : onglet Actions → « Publier une version » ; la release contient
  l'APK et son empreinte SHA-256.

## Limites actuelles

Accessibilité (TalkBack / VoiceOver), multi-touch, safe area, saisie de texte avancée
(sélection, IME asiatiques), navigation avec transitions, modules natifs (caméra,
notifications…), hot reload. Tout est planifié dans la [feuille de route](docs/roadmap.md).

## Licence

Au choix : [MIT](LICENSE-MIT) ou [Apache 2.0](LICENSE-APACHE).
