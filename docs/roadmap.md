# Feuille de route

Les versions suivent [SemVer](../VERSIONING.md). Les dates ne sont pas fixées : une
version sort quand ses critères sont remplis et vérifiés.

## ✅ 0.1.0 — Fondations (2026-12-08)
Moteur complet : réactivité, layout, texte, rendu GPU, gestes, animations, APK Android,
tests headless. Détail dans le [CHANGELOG](../CHANGELOG.md).

## 0.2.0 — Sur de vrais téléphones + CLI v1
- [ ] Tester sur un appareil Android réel et remplir [verification.md](verification.md)
- [ ] Tester sur le simulateur iOS et un iPhone
- [ ] Safe area (encoche, Dynamic Island, barre de gestes)
- [ ] Bouton et geste retour Android
- [ ] CLI : `naflow new`, `naflow dev android`, `naflow build android` ([RFC 0001](rfc/0001-cli-naflow.md), phase 1)
- [ ] Mesure du démarrage à froid

## 0.3.0 — Navigation et saisie
- [ ] Navigation : pile d'écrans, onglets, transitions natives, glisser pour revenir
- [ ] Saisie : sélection, copier-coller, composition IME (chinois, japonais, coréen), types de clavier
- [ ] Multi-touch et gestes (pinch, glisser pour fermer)
- [ ] CLI : `naflow doctor`, `naflow icons`, AAB, `naflow publish android` (phase 2)

## 0.4.0 — Accessibilité et iOS de bout en bout
- [ ] Accessibilité : TalkBack et VoiceOver (AccessKit), tailles de police système
- [ ] CLI : `naflow dev ios`, `naflow build ios`, `naflow publish ios` (phase 3)
- [ ] Thème sombre automatique

## 0.5.0 — Site web → app (prototype)
- [ ] `naflow web <url>` sur Android puis iOS ([RFC 0002](rfc/0002-site-web-vers-app.md), P0–P1)
- [ ] Lecture du manifest, génération des icônes et de l'écran de lancement

## 0.6.0 — Site web → app (production)
- [ ] Cache hors-ligne Rust, préchargement, écran hors-ligne (P2)
- [ ] Pont `window.naflow`, barre d'onglets native (P3)

## 0.7.0 — Modules natifs
- [ ] Notifications push (FCM / APNs), liens profonds (P4)
- [ ] Stockage clé-valeur, `fetch` asynchrone, caméra, fichiers, partage, haptique
- [ ] Pont vers du code Kotlin et Swift (modules tiers)
- [ ] Écrans natifs mêlés aux pages web (P5)

## 0.8.0 — Expérience de développement
- [ ] Hot reload
- [ ] Inspecteur d'interface
- [ ] Peinture incrémentale (performance)

## 1.0.0 — Stabilité
Critères : API stable et documentée, accessibilité complète, testé sur une matrice d'au
moins 10 appareils, une app publiée sur chacun des deux stores avec Naflow, `naflow web`
validé par la revue Apple.
