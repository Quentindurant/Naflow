# Démarrage

## Prérequis

- Rust ≥ 1.97 (`rustup`)
- **Linux** : `libvulkan1` et des pilotes Vulkan (ou `mesa-vulkan-drivers` pour le rendu logiciel)
- **Android** : Android SDK + NDK, `cargo install cargo-apk`, `rustup target add aarch64-linux-android`
- **iOS** : un Mac avec Xcode, `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`

## Lancer la démo

```bash
git clone https://github.com/Quentindurant/Naflow && cd Naflow
cargo run -p naflow-demo --release          # fenêtre desktop
```

## Créer ton app

Une app Naflow est une bibliothèque Rust : `cdylib` pour Android, `rlib` pour le binaire
desktop et iOS.

```toml
# Cargo.toml
[package]
name = "mon-app"
version = "0.1.0"
edition = "2021"

[lib]
name = "mon_app"
crate-type = ["cdylib", "rlib"]

[dependencies]
naflow = { git = "https://github.com/Quentindurant/Naflow", tag = "v0.1.0" }

[package.metadata.android]
package = "fr.exemple.monapp"
build_targets = ["aarch64-linux-android"]

[package.metadata.android.sdk]
min_sdk_version = 26
target_sdk_version = 34

[package.metadata.android.application]
label = "Mon App"
theme = "@android:style/Theme.DeviceDefault.Light.NoActionBar"
```

> En dépendant d'un **tag** (`tag = "v0.1.0"`), tu fixes la version de Naflow utilisée.
> C'est la base de la traçabilité ([VERSIONING.md](../../VERSIONING.md)).

```rust
// src/lib.rs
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

```rust
// src/main.rs
fn main() {
    mon_app::start();
}
```

Ensuite :
- desktop : `cargo run --release` ;
- Android : voir [deploiement/android.md](../deploiement/android.md) ;
- iOS : voir [deploiement/ios.md](../deploiement/ios.md).

## Et après ?
- [API](api.md) : tous les widgets, modificateurs et outils réactifs.
- [Tests](tests.md) : tester ton interface sans téléphone.
