# ADR 0001 — Rust et rendu propre plutôt que widgets natifs

| Statut | Date |
|---|---|
| Acceptée | 2026-12-08 |

## Contexte
On veut des performances maximales et un rendu identique sur Android et iOS. React Native
s'appuie sur les widgets natifs de chaque OS : le rendu diffère d'une plateforme à l'autre
et il faut un pont entre JavaScript et natif. Flutter dessine tout lui-même avec son propre
moteur, en Dart.

## Décision
Le framework est écrit en **Rust**, compilé en natif, sans VM ni ramasse-miettes.
L'interface est **dessinée par Naflow lui-même sur le GPU**, comme Flutter.

## Conséquences
- ➕ Rendu identique au pixel près sur toutes les plateformes, contrôle total des animations.
- ➕ Pas de pont ni de sérialisation entre langages, et une mémoire prévisible.
- ➖ Il faut réimplémenter ce que l'OS offre « gratuitement » : accessibilité, saisie de
  texte avancée, conventions de chaque plateforme (geste retour, défilement).
- ➖ L'aspect « natif » de chaque OS doit être reproduit volontairement (thèmes).

## Alternatives écartées
- **Widgets natifs via JNI / Objective-C** (approche React Native) : deux implémentations
  à maintenir, rendu incohérent, coût des appels entre langages.
- **WebView** (approche Cordova / Capacitor) : réservée au cas « site web → app »
  ([RFC 0002](../rfc/0002-site-web-vers-app.md)).
