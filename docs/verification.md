# Matrice de vérification

Ce document dit **exactement** ce qui a été vérifié, et comment. Il est mis à jour à chaque
version.

Légende : ✅ vérifié · 🟡 compile seulement · ⏳ non testé · ❌ absent

## v0.1.0 (2026-12-08)

### Plateformes

| Plateforme | Compilation | Exécution | Comment |
|---|---|---|---|
| Linux x86_64 | ✅ | ✅ (headless, GPU logiciel) | 14 tests automatiques, captures d'écran |
| Android ARM64 (`aarch64-linux-android`) | ✅ | ⏳ | APK construit et signé ; manifeste, `versionCode`, symboles `android_main` et `ANativeActivity_onCreate` vérifiés |
| Android ARMv7 / x86_64 | 🟡 | ⏳ | `cargo check` |
| iOS appareil (`aarch64-apple-ios`) | 🟡 | ⏳ | `cargo check` (l'édition de liens demande un Mac) |
| iOS simulateur (`aarch64-apple-ios-sim`) | 🟡 | ⏳ | `cargo check` |
| macOS Apple Silicon | 🟡 | ⏳ | `cargo check` |
| Windows x86_64 | 🟡 | ⏳ | `cargo check` |

### Fonctionnalités

| Fonctionnalité | État | Preuve |
|---|---|---|
| Signaux, effets, memo, batch, scopes | ✅ | 6 tests unitaires `naflow-reactive` |
| Mise à jour ciblée (pas de re-rendu global) | ✅ | `compteur_reagit_aux_taps`, bench |
| Pas de fuite à la navigation | ✅ | `navigation_entre_onglets_sans_fuite` |
| Listes à clés | ✅ | `ajout_cochage_suppression_de_taches` |
| Liste virtualisée de 100 000 éléments | ✅ | `liste_virtualisee_et_inertie`, bench |
| Saisie de texte UTF-8 (curseur, effacement) | ✅ | `edition_de_texte_utf8` |
| Défilement inertiel et rebond | ✅ | `liste_virtualisee_et_inertie`, `rebond_en_haut_de_liste` |
| Animations à ressort, 0 frame au repos | ✅ | `animations_a_ressort_convergent` |
| Rendu GPU déterministe, 1 draw call | ✅ | `rendu_gpu_pixel_identique`, bench |
| Emoji couleur, accents, retour à la ligne | ✅ | Captures d'écran (contrôle visuel) |
| Clavier virtuel Android / iOS | ⏳ | Code présent, non testé sur appareil |
| Cycle de vie (arrière-plan / retour) | ⏳ | Code présent, non testé sur appareil |
| Accessibilité, multi-touch, safe area | ❌ | [roadmap.md](roadmap.md) |

## Comment mettre à jour ce document

À chaque release : relancer `cargo test --workspace --release`, le bench et les
vérifications de cibles de la CI, puis reporter les résultats ici. Si tu testes sur un
vrai appareil, indique le modèle et la version de l'OS.

| Date | Appareil | OS | Version Naflow | Résultat |
|---|---|---|---|---|
| — | *(aucun pour l'instant)* | | | |
