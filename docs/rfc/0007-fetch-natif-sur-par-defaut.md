# RFC 0007 — `fetch` natif, sûr par défaut

- **Statut** : Acceptée, F1 réalisée (B-106b1 : déclaration des hôtes et politique ; B-106b2a : client desktop et API Rust ; B-106b2b : `fetch` en TypeScript, politique installée au démarrage) ; F2 réalisée (B-106e1 : Android, [ADR 0016](../adr/0016-fetch-android-certificats-et-liaison.md) ; B-106e2 : iOS, [ADR 0019](../adr/0019-fetch-ios-confiance-du-systeme.md), vérifié sur le simulateur) ; F3 réalisée (B-106d1 : la conversion garde `fetch`, `init --natif` déclare les hôtes ; B-106d2 : `naflow check` sur les URL en dur)
- **Date** : 2026-12-28
- **Version cible** : 0.4 → 0.6
- **Backlog** : B-106 (remplace B-027), débloque la suite de B-101 (pages qui lisent une API)
- **Liée à** : [RFC 0003](0003-depot-github-vers-app.md) (dépôt Next.js + NestJS → app),
  [RFC 0004](0004-couche-typescript-multi-langage.md) (TypeScript),
  [RFC 0005](0005-parite-expo-et-au-dela.md) (module `fetch` du catalogue),
  [ADR 0010](../adr/0010-noyau-rust-langages-en-couches.md) (noyau Rust),
  [ADR 0014](../adr/0014-file-du-thread-de-l-interface.md) (retour sur le thread de l'interface)

## 1. Le problème

Une app TypeScript Naflow ne peut aujourd'hui **rien lire sur le réseau**. QuickJS n'a ni
`fetch`, ni `XMLHttpRequest`, ni minuteries. Les conséquences touchent directement les
priorités du propriétaire :

- **Priorité 1** (Next.js + NestJS → mobile) : le cas visé est un front Next.js qui parle
  à son API NestJS. Presque toute vraie page appelle l'API, comme `prix.tsx` du projet de
  référence. `naflow init --natif` refuse donc `fetch` (B-101c4), et ces pages restent des
  ébauches.
- **Priorité 2** (TypeScript sans Rust) : un développeur JavaScript attend `fetch`, tel
  qu'il le connaît.
- **Priorité 5** (sûr par défaut) : une app qui peut joindre **n'importe quel hôte** est
  une porte ouverte. Exemples : une dépendance compromise qui exfiltre des données, un
  texte venu du serveur qui fait appeler une autre adresse, du trafic en clair sur un Wi-Fi
  public.

Le module `fetch` existe déjà dans le catalogue de `naflow.toml` (permission `INTERNET`
sur Android), sans implémentation.

## 2. Objectifs

1. **`fetch` standard en TypeScript** : `const r = await fetch(url, { method, headers,
   body })`, puis `r.ok`, `r.status`, `r.headers.get(…)`, `await r.json()` et
   `await r.text()`. Le code d'une page Next.js qui lit son API passe tel quel.
2. **La requête est faite en Rust**, hors du thread de l'interface : une frame n'attend
   jamais le réseau ([ADR 0010](../adr/0010-noyau-rust-langages-en-couches.md)). La
   réponse revient par la file de l'[ADR 0014](../adr/0014-file-du-thread-de-l-interface.md),
   et la promesse JavaScript est tenue à la frame suivante.
3. **Sûr par défaut**, sans réglage :
   - HTTPS seulement (sauf `localhost` en développement) ;
   - **liste blanche d'hôtes** déclarée dans `naflow.toml` ;
   - tailles, délais et redirections bornés ;
   - pas de cookies ;
   - en-têtes sensibles interdits.
4. **Un refus se comprend** : l'erreur dit quoi faire (« hôte `api.x.fr` non déclaré :
   ajoute-le à `[modules] fetch = { hotes = [...] }` de naflow.toml »). `naflow check` le
   signale avant le build quand l'adresse est écrite en dur.
5. **Testable sans téléphone ni Internet** : un backend simulé pour les tests headless, et
   le vrai client testé contre un serveur local.
6. **La même API en Rust** (`naflow::fetch`) qu'en TypeScript.

Hors objectifs pour cette RFC : WebSocket, envoi de fichiers en flux, cache HTTP,
service workers, cookies de session (voir § 6).

## 3. Conception

### 3.1 Déclaration dans `naflow.toml`

```toml
[modules]
fetch = { hotes = ["api.boulangerie.fr", "*.cdn.boulangerie.fr"] }   # hosts
```

- `hotes` (alias `hosts`) est **obligatoire** quand le module est actif : rien n'est
  autorisé par défaut. `fetch = true`, sans hôte, est une erreur de `naflow check`, qui
  explique quoi écrire.
- Un hôte est un nom DNS exact. `*.domaine` autorise ses **sous-domaines**, pas le domaine
  lui-même. Les adresses IP, les ports et les schémas sont refusés dans la liste :
  `https` est imposé, et le port est celui de l'URL.
- `localhost`, `127.0.0.1` et `10.0.2.2` (l'hôte vu depuis l'émulateur Android) sont
  permis **en développement seulement** (`naflow run`, build de débogage), même en
  `http://`, comme pour la coque web, où seul un serveur de développement en `http://`
  ouvre le trafic en clair (`uses_cleartext_traffic`, dans
  [naflow-config](../../crates/naflow-config/src/lib.rs)). Un build de publication les
  refuse.
- Le module actif ajoute `INTERNET` au manifeste Android, ce qui est déjà le cas. Le trafic
  en clair n'est autorisé que dans le build de débogage.

### 3.2 Le noyau : `naflow-modules::fetch` (Rust)

```rust
pub struct Request { pub method: Method, pub url: String, pub headers: Vec<(String, String)>, pub body: Option<Vec<u8>> }
pub struct Response { pub status: u16, pub headers: Vec<(String, String)>, pub body: Vec<u8>, pub url: String }
pub fn fetch(request: Request, done: impl FnOnce(Result<Response, FetchError>) + 'static);
```

- `done` est appelé **sur le thread de l'interface**, par la file de l'ADR 0014. Le
  backend prend `ui::poster()` au moment de l'appel.
- **Politique d'abord** (`policy.rs`, pure, testée seule). Avant tout octet envoyé, elle
  vérifie :
  - le schéma, l'hôte (liste blanche), la méthode ;
  - les en-têtes : `Host`, `Cookie`, `Connection`, `Content-Length`, `Transfer-Encoding`,
    `Proxy-*` et `Sec-*` sont interdits, car posés par le client ou dangereux ;
  - la taille du corps envoyé (1 Mio par défaut).

  La même vérification est refaite à **chaque redirection** : 5 au plus, jamais de
  `https` vers `http`, jamais vers un hôte non déclaré. C'est plus strict que la lecture
  du manifeste par `naflow web` (#40, `curl --proto-redir =http,https`), qui ne s'exécute
  que sur le poste du développeur.
- **Changement d'origine pendant une redirection** (hôte, schéma ou port différent, même
  vers un hôte déclaré, par exemple de `api.monsite.fr` vers `cdn.monsite.fr` avec
  `*.monsite.fr`) : `Authorization` et les en-têtes marqués sensibles sont **retirés**,
  comme le font le standard fetch et curl. Sans cela, un sous-domaine compromis ou mal
  configuré (un bucket statique) recevrait le jeton de l'API. Une réponse 303, ou une
  301/302 à un `POST`, se suit en `GET` sans corps, comme dans le standard.
- **Bornes** :
  - connexion en 10 s, réponse complète en 30 s ;
  - en-têtes de réponse : 64 Kio ;
  - corps de réponse : 10 Mio par défaut, réglable par
    `fetch = { hotes = […], taille_max = "20 Mio" }` ;
  - 6 requêtes simultanées par app ; au-delà, elles attendent leur tour.
- **Pas de cookies** : rien n'est stocké. Un en-tête `Set-Cookie` reçu est lu mais pas
  rejoué. Le jeton d'une API se passe en `Authorization`, et se garde dans `secure_store`.
- **`User-Agent`** : `Naflow/<version> (<plateforme>)`, sans identifiant de l'appareil.
- **Client HTTP** : `ureq` 3, synchrone, sur un thread de travail par requête (pas de
  runtime async). TLS par `rustls` avec la cryptographie `ring` : pas de `cmake` ni de
  NASM à la compilation pour Android et iOS, contrairement à `aws-lc-rs`. Les licences
  (MIT, Apache-2.0, ISC) sont dans la liste de `deny.toml`. À vérifier par `cargo deny
  check` dès l'ajout.
- **Certificats racine** : ceux du **système**, pour respecter les autorités ajoutées par
  l'utilisateur ou l'entreprise.
  - `rustls-platform-verifier` (MIT/Apache-2.0) : Windows, macOS, iOS, Linux. Sur Android,
    il demande d'être initialisé avec le contexte Java, et son composant Android doit être
    embarqué (question ouverte, § 6).
  - En attendant, sur Android : lecture de `/system/etc/security/cacerts` (et des CA
    ajoutées par l'utilisateur, si l'app le déclare).
- **Backends**, comme les autres modules :
  - **réel** : desktop d'abord, puis Android et iOS ;
  - **simulé** (`MockBackend::answer_fetch(url, réponse)`) : il répond sans réseau, et
    note les requêtes reçues pour les tests.

### 3.3 TypeScript : `fetch` global

- `@naflow/ui` installe `globalThis.fetch`, `Headers` (lecture) et `Response`, sous-ensemble
  du standard : `ok`, `status`, `statusText`, `url`, `headers.get`, `text()`, `json()`.
  `fetch` appelle `__naflow.fetch(json)` et rend une promesse. Le pont la tient quand
  `done` arrive, à la frame suivante (même chemin que `permissions.request`, B-100b).
- Erreurs : une `TypeError`, comme le `fetch` standard, avec le message de la politique
  (hôte non déclaré, HTTP refusé, taille dépassée, délai écoulé). Un statut 404 ou 500
  n'est pas une erreur (`r.ok === false`), comme dans le navigateur.
- **Sortie de l'écran** : une réponse qui arrive après la destruction de l'écran ne touche
  plus rien. Sa promesse est tenue, mais ses effets tombent dans une portée détruite.
  `AbortController` viendra en phase F4.
- `resource(() => fetch(…).then((r) => r.json()))` (signal `{ loading, error, value }`)
  sera la manière idiomatique de lire une API dans un écran (B-106c).

### 3.4 `naflow check` et `naflow init --natif`

- `naflow check` lit les URL **écrites en dur** dans le code TypeScript de l'app
  (`fetch("https://…")`, avec oxc). Il **échoue** sur un hôte non déclaré, ou sur du
  `http://` hors `localhost`. Une URL construite à l'exécution n'est pas vérifiable :
  c'est la politique (§ 3.2) qui la refuse à l'exécution.
- `naflow init --natif` déclare dans `naflow.toml` les hôtes qu'il trouve, et le dit :
  - les URL en dur des fichiers convertis ;
  - les valeurs de `NEXT_PUBLIC_*` dans `.env.production` (lien avec B-101c5).

  Ensuite, la conversion **garde** `fetch` au lieu de le refuser (B-106d).

## 4. Phases

| Phase | Contenu | Vérification |
|---|---|---|
| **F1** (B-106b) | Politique (`policy.rs`) ; module `fetch` Rust, backends simulé et desktop (`ureq` + `rustls`) ; `hotes` dans `naflow.toml` et `naflow check` (déclaration) ; `fetch` global en TypeScript | Tests de la politique sans réseau ; vrai client contre un serveur local (`127.0.0.1`, HTTP) : statut, en-têtes, JSON, taille max, délai, redirection refusée, redirection vers un **second hôte déclaré** (`localhost` ↔ `127.0.0.1`) qui vérifie l'absence d'`Authorization`, 303 suivie en `GET` sans corps ; test headless TypeScript avec le backend simulé ; `cargo deny check` |
| **F2** | Android (certificats du système, trafic en clair en débogage seulement) ; iOS (compilation) | Job « émulateur » : une requête vers un serveur local de la CI (`10.0.2.2`) ; iOS compilé, non testé sans Mac (dit clairement) |
| **F3** (B-106d) | `naflow check` sur les URL en dur ; `init --natif` déclare les hôtes et garde `fetch` | Tests CLI ; de bout en bout : une page qui lit une API convertie, compilée, servie par un serveur local |
| **F4** (B-106c) | `resource()`, `AbortController`, minuteries (`setTimeout`) | Tests headless |

## 5. Alternatives écartées

- **Tout hôte autorisé par défaut** (comme le web) : contraire à la priorité 5. Une liste
  blanche coûte une ligne dans `naflow.toml` et rend une exfiltration visible en revue.
- **Piles HTTP de la plateforme** (`HttpURLConnection` par JNI, `NSURLSession`) : elles
  s'intègrent au système (proxy, ATS), mais demandent deux implémentations de plus, du
  `unsafe` de liaison, et un comportement différent par plateforme. Écartées pour F1.
  Elles restent possibles plus tard derrière la même API, si un besoin le justifie.
- **`reqwest` + `tokio`** : un runtime async complet pour quelques requêtes, plus de
  dépendances et un binaire plus lourd. Un thread par requête suffit avec la limite de 6.
- **`fetch` écrit en JavaScript** sur un `XMLHttpRequest` natif : deux couches pour rien.
  La politique doit vivre en Rust, là où le JavaScript ne peut pas la contourner.
- **Laisser la conversion refuser `fetch` pour toujours** : la plupart des pages réelles
  resteraient des ébauches (priorité 1).

## 6. Questions ouvertes

1. **Certificats sur Android** : embarquer le composant de `rustls-platform-verifier`, qui
   s'ajoute au dex de `naflow-android` comme pour l'ADR 0011 ? Ou lire
   `/system/etc/security/cacerts` ? La seconde est simple, mais ignore les CA ajoutées par
   l'utilisateur. À décider en F2, par un ADR.
2. **Cookies de session** (API qui authentifie par cookie) : un magasin par app, en
   mémoire et par hôte déclaré, en option (`cookies = true`) ? Pas avant un vrai besoin.
3. **Proxys d'entreprise** : `ureq` lit `HTTPS_PROXY` sur desktop, mais rien sur mobile.
4. **Hôtes de développement** : faut-il aussi permettre l'adresse IP du poste sur le réseau
   local (téléphone réel en Wi-Fi), déclarée par `naflow run` ?
5. **Mesure** : coût d'un thread par requête et taille ajoutée au binaire (`rustls` +
   `ring`, estimée à 1–2 Mo). À mesurer en F1 (bench et taille d'APK), sans rien affirmer
   avant.
