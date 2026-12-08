# ADR 0006 — winit + NativeActivity : zéro Java/Kotlin

| Statut | Date |
|---|---|
| Acceptée | 2026-12-08 |

## Contexte
Une app Android classique demande une Activity Java ou Kotlin et Gradle. Une app iOS
demande un projet Xcode. Cette complexité est exactement celle qu'on veut supprimer.

## Décision
**winit 0.30** pour toutes les plateformes. Sur Android, `NativeActivity` (fournie par le
système) charge directement la bibliothèque Rust : il n'y a **aucune ligne de Java ou de
Kotlin**, et `cargo-apk` construit l'APK sans Gradle. La macro `naflow::main!` génère les
points d'entrée (`android_main` sur Android, `start()` ailleurs).

## Conséquences
- ➕ APK de 4,2 Mo construit en une commande, sans Gradle.
- ➕ Un seul chemin de code pour le cycle de vie (`resumed` / `suspended`).
- ➖ Les API Android uniquement accessibles en Java (WebView, notifications…) passeront par
  JNI ou par une petite Activity générée ([RFC 0002](../rfc/0002-site-web-vers-app.md)).
- ➖ NativeActivity a des limites (saisie de texte riche) : GameActivity est à évaluer.

## Alternatives écartées
- **Activity Kotlin + JNI** : plus flexible, mais réintroduit Gradle.
- **GameActivity** : meilleure gestion de l'IME, mais demande du code C++/Java ; à
  réévaluer en 0.3.
