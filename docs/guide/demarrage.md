# Démarrage

## Prérequis

- Rust ≥ 1.97 (`rustup`)
- **Linux** : `libvulkan1` et des pilotes Vulkan (ou `mesa-vulkan-drivers` pour le rendu logiciel)
- **Android** : Android SDK + NDK, Java ; `naflow doctor` vérifie tout et donne les commandes qui manquent
- **iOS** : un Mac avec Xcode, `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`

## Lancer la démo

```bash
git clone https://github.com/Quentindurant/Naflow && cd Naflow
cargo run -p naflow-demo --release          # fenêtre desktop
```

## Créer ton app

```bash
cargo install --git https://github.com/Quentindurant/Naflow naflow-cli   # la commande `naflow`
naflow new mon-app --id fr.monentreprise.monapp
cd mon-app
cargo run                    # sur le bureau
cargo test                   # tests d'interface, sans téléphone
naflow doctor                # ce qui manque pour Android, et comment le corriger
naflow run android           # sur le téléphone branché (débogage USB activé)
```

Le projet créé contient :

| Fichier | Rôle |
|---|---|
| `naflow.toml` | **La** configuration de l'app : nom, identifiant, version, modules natifs, liens ([référence](naflow-toml.md)) |
| `src/lib.rs` | L'interface ; `naflow::main!` crée les points d'entrée Android, iOS et bureau |
| `src/main.rs` | L'app sur le bureau (`cargo run`) |
| `tests/interface.rs` | Un test d'interface sans téléphone ([guide](tests.md)) |
| `Cargo.toml` | Dépendances ; son bloc Android est **généré** depuis `naflow.toml` par `naflow sync` |

Une app Naflow est une bibliothèque Rust : `cdylib` pour Android, `rlib` pour le binaire du
bureau et pour iOS. Toutes les commandes sont décrites dans le [guide de la CLI](cli.md).

```rust
// src/lib.rs : une autre interface, pour se faire la main
use naflow::prelude::*;

pub fn app() -> impl View {
    let nom = signal(String::new());
    col((
        text("Comment t'appelles-tu ?").font_size(20.0).semibold(),
        text_input(nom).placeholder("Ton prénom"),
        show(move || !nom.with(|n| n.is_empty()), move || {
            text(move || format!("Bonjour {} 👋", nom.get())).font_size(28.0).bold()
        }),
    ))
    .gap(16.0)
    .padding(24.0)
    .fill()
}

naflow::main!(app, "Mon App");
```

> Pour fixer la version de Naflow utilisée, dépends d'un **tag** dans `Cargo.toml` :
> `naflow = { git = "https://github.com/Quentindurant/Naflow", tag = "v0.1.0" }`. C'est la
> base de la traçabilité ([VERSIONING.md](../../VERSIONING.md)).

iOS : voir [deploiement/ios.md](../deploiement/ios.md) (un Mac est nécessaire).

## Et après ?
- [API](api.md) : tous les widgets, modificateurs et outils réactifs.
- [Tests](tests.md) : tester ton interface sans téléphone.
- [CLI](cli.md) : toutes les commandes `naflow`.
