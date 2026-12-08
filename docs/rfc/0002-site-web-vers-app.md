# RFC 0002 — `naflow web` : transformer un site web en vraie app

| | |
|---|---|
| **Statut** | Proposée |
| **Date** | 2026-12-08 |
| **Version cible** | 0.2 → 0.6 (priorité relevée le 2026-12-08) |
| **Dépend de** | RFC 0001 (CLI, build, signature, publication) |
| **Voir aussi** | [RFC 0003](0003-depot-github-vers-app.md) : import d'un projet Next.js / NestJS depuis GitHub |

## Problème

La PWA est aujourd'hui le chemin le plus simple vers « une app », mais elle reste un site :
- elle n'apparaît pas dans l'App Store, et l'installation sur iOS passe par « Ajouter à
  l'écran d'accueil » ;
- ses capacités sont limitées sur iOS ;
- elle n'a ni navigation native, ni gestes natifs, ni écran de lancement soigné, ni vraie
  gestion du hors-ligne.

Les outils existants (TWA/Bubblewrap, Capacitor, Tauri 2 mobile, services d'emballage en
ligne) couvrent une partie du besoin. Mais ils demandent soit Node et des projets
Gradle/Xcode, soit ne visent qu'Android, soit passent par un service payant.

## Objectif

```bash
naflow web https://monsite.fr
# → lit le manifest du site, génère icônes et écran de lancement,
#   produit l'APK/AAB et l'IPA signés, prêts pour les stores.
```

L'app obtenue doit être :
1. **Simple** : une commande, zéro configuration si le site a un `manifest.json`.
2. **Compatible** : tout ce qui marche dans le navigateur mobile marche dans l'app.
3. **Fluide** : lancement instantané, pas de flash blanc, transitions et gestes natifs,
   hors-ligne.
4. **Publiable** : conforme aux règles des stores (voir *Contraintes*).
5. **Évolutive** : on peut remplacer des écrans web par des écrans natifs Naflow, un par un.

## Contraintes (à connaître dès le départ)

- **Le moteur web** : afficher n'importe quel site avec notre propre moteur reviendrait à
  écrire un navigateur complet (c'est l'échelle de projets comme Servo). On utilise donc la
  **WebView du système** : Android System WebView (Chromium, mis à jour via le Play Store)
  et **WKWebView** sur iOS, qui est de toute façon imposée par Apple pour afficher du
  contenu web.
- **Règles de l'App Store** : Apple refuse les apps qui ne sont qu'un site « emballé »
  (règle 4.2, *fonctionnalités minimales*). Les fonctions natives ajoutées par Naflow
  (navigation native, hors-ligne, notifications, partage, biométrie…) ne sont donc pas un
  bonus : elles conditionnent la publication.
- **La fluidité du site lui-même** reste bornée par son JavaScript et son CSS. Naflow
  améliore la **fluidité perçue** (lancement, transitions, cache, préchargement), il ne
  peut pas accélérer un script lent.

## Architecture

```
┌──────────────────────────────────────────────────────────┐
│ Coque native Naflow (Rust, rendu GPU)                    │
│  écran de lancement · barre d'onglets · barre de titre   │
│  écran hors-ligne · transitions · geste/bouton retour    │
├──────────────────────────────────────────────────────────┤
│ WebView système (Chromium / WKWebView)  ← contenu du site │
│   ⇅ pont JS  window.naflow.*  (typé, TypeScript généré)   │
├──────────────────────────────────────────────────────────┤
│ Cœur réseau Rust : cache hors-ligne, préchargement,      │
│ règles par URL (naflow.toml), mises à jour en arrière-plan│
├──────────────────────────────────────────────────────────┤
│ Modules natifs : notifications push, partage, haptique,  │
│ biométrie, caméra, fichiers, liens profonds              │
└──────────────────────────────────────────────────────────┘
```

### Configuration automatique depuis le site
| Source | Utilisation |
|---|---|
| `manifest.json` → `name`, `short_name` | Nom de l'app |
| `manifest.json` → `icons` (sinon favicon / `apple-touch-icon`) | Icônes Android adaptatives et icônes iOS |
| `theme_color`, `background_color` | Barres système, écran de lancement |
| `start_url`, `scope` | URL de départ ; ce qui sort du périmètre s'ouvre dans le navigateur |
| `shortcuts` | Barre d'onglets native et raccourcis d'icône |
| Balises OpenGraph | Textes et visuels de la fiche store (brouillon) |

### `naflow.toml` (optionnel, pour aller plus loin)
```toml
[web]
url = "https://monsite.fr"
offline = ["/", "/produits/*"]           # pages disponibles hors-ligne
prefetch = true                          # précharge les liens visibles
pull_to_refresh = true

[web.tabs]                               # barre d'onglets native
Accueil = { url = "/", icon = "home" }
Panier = { url = "/panier", icon = "cart" }

[web.native]                             # migration progressive
"/panier" = "ecrans::panier"             # cet écran est natif (Rust), le reste reste web
```

### Pont JavaScript `window.naflow`
```js
await naflow.share({ title, url });
await naflow.haptics.impact("light");
const token = await naflow.notifications.register();
const ok = await naflow.biometrics.authenticate("Confirmer le paiement");
naflow.navigate("/panier");              // transition native
```
- Les types TypeScript sont générés (`naflow web --types`).
- **Sécurité** : le pont n'est exposé qu'aux origines déclarées dans `scope`, les permissions
  sont déclarées, et le contenu de tiers n'y a jamais accès.

## Phases

| Phase | Contenu | Version |
|---|---|---|
| P0 | Prototype Android : WebView plein écran, URL de départ, bouton retour, liens externes, écran de lancement | 0.2 |
| P1 | iOS (WKWebView), lecture automatique du manifest, génération des icônes | 0.3 – 0.4 |
| P2 | Cœur réseau Rust : cache hors-ligne, écran hors-ligne, préchargement | 0.4 |
| P3 | Pont `window.naflow` (partage, haptique, biométrie), barre d'onglets native | 0.4 |
| P4 | Notifications push (FCM / APNs), liens profonds (`assetlinks.json`, `apple-app-site-association`) | 0.5 |
| P5 | Migration progressive : écrans natifs Naflow mêlés aux pages web | 0.6 |

## Points techniques à trancher
- **Android** : la WebView doit être créée sur le thread UI Java, alors que l'app Naflow
  tourne dans une NativeActivity. Deux options : piloter la WebView en JNI depuis Rust
  (sans code Java), ou générer une petite Activity Java/Kotlin compilée par la CLI.
- **Réutiliser `wry`** (la bibliothèque WebView de Tauri, qui gère Android et iOS) ou écrire
  notre propre couche ? Le prototype P0 doit trancher.
- **Composer la WebView et le rendu GPU Naflow** (coque native par-dessus ou à côté du
  contenu web) : il faut gérer les vues natives superposées sur chaque plateforme.

## Alternatives écartées
- **Notre propre moteur de rendu HTML/CSS** : irréaliste à court terme, et Apple l'interdit
  pour du contenu web sur iOS.
- **TWA (Trusted Web Activity) seule** : Android uniquement, c'est Chrome qui affiche, et on
  ne peut pas ajouter de coque native.
- **Service d'emballage en ligne** : contraire au principe « pas d'enfermement ».

## Critères de réussite
- `naflow web https://exemple.fr` produit un APK installable en moins de 5 minutes sur une
  machine neuve (après `naflow doctor`).
- Aucun flash blanc au lancement, et un écran hors-ligne propre en mode avion.
- Une app de démonstration acceptée sur TestFlight (revue externe).
