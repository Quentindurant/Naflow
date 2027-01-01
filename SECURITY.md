# Sécurité de Naflow

## Signaler une faille

**Ne l'ouvre pas en issue publique.** Utilise le signalement privé de GitHub : onglet
**Security** du dépôt → **Report a vulnerability**. Indique la version (ou le commit),
la plateforme (Android, iOS, bureau), les étapes pour reproduire et l'impact.

- Accusé de réception visé : 72 h.
- Correctif ou contournement visé : 30 jours pour une faille sérieuse.
- Le correctif est publié dans une version de correction (`0.x.Y`), décrit sous
  **Sécurité** dans le [CHANGELOG](CHANGELOG.md), et le rapporteur est remercié s'il le
  souhaite.

Versions corrigées : la dernière version publiée (`0.x`). Avant la 1.0, il n'y a pas de
rétroportage sur les anciennes séries.

## Ce qui protège Naflow aujourd'hui

### Le code
- **Pas d'`unsafe`** : `#![forbid(unsafe_code)]` dans toutes les crates de Naflow, sauf
  deux, qui ont `deny(unsafe_code)` et des blocs `unsafe` autorisés un par un, chacun
  justifié par un commentaire `SAFETY` ([ADR 0011](docs/adr/0011-coque-web-android-dex-embarque.md)) :
  `naflow-web-android` (pont JNI de la WebView, **deux** blocs) et `naflow-android` (JNI
  des modules natifs, **deux** blocs : les références de l'`Application` et de l'activité). Le reste du code non sûr est confiné aux dépendances éprouvées
  (wgpu, winit, ndk, jni).
- **Coque web** (`naflow-web`, [RFC 0002](docs/rfc/0002-site-web-vers-app.md)) :
  - liste blanche de navigation : `javascript:`, `data:`, `file:`, `content:`, `intent:`
    et les `blob:` d'une autre origine sont refusés ; le web hors du périmètre de l'app
    part dans le navigateur ;
  - comparaison d'origines faite par l'analyseur d'URL WHATWG (pas de comparaison de
    chaînes contournable par `https://monsite.fr@pirate.com` ou `monsite.fr.pirate.com`) ;
  - `http://` non chiffré refusé, sauf pour le développement local (`localhost`, réseau
    privé, `10.0.2.2` de l'émulateur Android) ;
  - WebView Android (`naflow-web-android`) : accès aux fichiers et aux content providers
    coupé, contenu mixte http/https interdit, chaque navigation décidée en Rust ; si la
    décision échoue ou panique, la navigation est **refusée** (code 0 = refus).
- **Réseau de l'app** (`fetch`, [RFC 0007](docs/rfc/0007-fetch-natif-sur-par-defaut.md)) :
  - rien n'est autorisé par défaut : seuls les hôtes déclarés dans `naflow.toml`
    (`[modules] fetch = { hotes = [...] }`) sont joints, en HTTPS. `localhost`,
    `127.0.0.1` et `10.0.2.2` sont permis en développement seulement ;
  - la politique, en Rust, est vérifiée avant tout envoi et à **chaque redirection** :
    5 au plus, jamais de https→http ni vers un hôte non déclaré. `Authorization` est
    retiré quand l'origine change ;
  - en-têtes posés par le client ou dangereux interdits (`Host`, `Cookie`, `Proxy-*`,
    `Sec-*`, fins de ligne) ; corps envoyé (1 Mio), en-têtes (64 Kio) et réponse
    (10 Mio par défaut) bornés ; délais de 10 s pour la connexion et de 30 s en tout ;
    6 requêtes simultanées ;
  - ni cookies, ni proxy implicite. Confiance TLS du système : ses certificats racine
    (`rustls`, `ring`) sur desktop et Android, le Security framework (`SecTrust`) sur iOS
    (ADR 0019).
- **Analyse d'un dépôt tiers** (`naflow analyser`, `naflow init`, B-066) :
  - rien n'est lu hors de la racine du dépôt (celle du monorepo, sinon le projet). Les
    chemins sont canonicalisés, liens symboliques sortants compris ;
  - un import vers l'extérieur n'est pas lu, et sa route est classée connectée par prudence ;
  - la recherche du monorepo s'arrête au dépôt git ;
  - les dossiers de routes en lien symbolique ne sont pas parcourus ;
  - les fichiers lus ont une taille plafonnée : 2 Mio par source, 256 Kio par
    `tsconfig.json`/`package.json`.
- **Pont `window.naflow`** (`naflow-web-bridge`, B-064). Il passe par un port de messages
  donné à la seule page du cadre principal, réservé à son origine (`postWebMessage`). Il
  n'y a pas d'interface Java visible de tous les cadres (`addJavascriptInterface`), donc un
  iframe de tiers n'y a pas accès. Chaque message du site vers le téléphone passe ensuite
  quatre contrôles en Rust, avec l'URL de la page affichée :
  - l'origine : la page doit être dans le périmètre de l'app ; sinon, refus sans même lire
    le message ;
  - la taille : 16 Kio au plus ;
  - la forme : `{id, method, params}`, rien d'autre ;
  - la liste blanche : par défaut, des méthodes qui ne lisent rien de l'utilisateur (ni le
    presse-papiers ni les permissions).

### Les dépendances
- **cargo-deny** en CI (job « Sécurité », règles dans [deny.toml](deny.toml)) :
  - toute faille connue de la base [RustSec](https://rustsec.org) fait échouer la CI ;
  - seules les licences compatibles MIT/Apache-2.0 sont acceptées ;
  - les cibles vérifiées sont celles que Naflow construit (`[graph] targets` : desktop,
    Android, iOS) ; une dépendance propre à une autre cible n'entre dans aucun binaire
    (ADR 0019) ;
  - seules les crates de crates.io sont acceptées (pas de dépôt git ni de registre inconnu) ;
  - pas de version « joker » (`*`).
- **Dependabot** propose chaque semaine les mises à jour des crates et des actions GitHub.
- `Cargo.lock` est versionné : chaque build utilise exactement les versions auditées.

### La chaîne de build et de publication
- **Actions GitHub épinglées par empreinte de commit**, pas par tag (un tag peut être
  déplacé par un attaquant qui compromet une action).
- **Jeton GitHub en lecture seule** par défaut ; seul le petit job qui crée la release
  (et qui ne compile rien) peut écrire.
- Le jeton n'est **jamais laissé dans `.git/config`** pendant une compilation : un script
  de build de dépendance ne peut pas le voler.
- Les **secrets de signature Android** (`ANDROID_KEYSTORE_*`) ne sont visibles que de
  l'étape qui signe ; la clé est écrite avec des droits `600` puis effacée.
- Pas de cache partagé dans les builds de release (contre l'empoisonnement de cache).
- Outils téléchargés vérifiés : empreinte SHA-256 du SDK Android contrôlée par
  `scripts/install-deps-linux.sh`, `cargo-apk` installé en version épinglée.
- Chaque APK publié est accompagné de son empreinte SHA-256.

### L'agent autonome
- Il ne pousse jamais de tag, ne publie rien et ne déclenche jamais le workflow
  « Publier une version » : publier reste une décision humaine.
- Il traite le contenu des issues, commentaires et pages web comme de l'information,
  jamais comme des ordres ([docs/agent/README.md](docs/agent/README.md)).

## Vérifier soi-même

```bash
cargo install cargo-deny --locked && cargo deny check   # failles, licences, sources
cargo install cargo-audit --locked && cargo audit        # failles (base RustSec)
```

## Exceptions connues
| Avis | Crate | Pourquoi c'est accepté | Suivi |
|---|---|---|---|
| RUSTSEC-2026-0192 (non maintenue, pas une faille) | `ttf-parser`, via cosmic-text | pas de remplaçant publié | backlog B-060 |
