# ADR 0019 — `fetch` sur iOS : la confiance TLS jugée par le système

| Statut | Date |
|---|---|
| Acceptée | 2027-01-01 |

## Contexte
Sur desktop et Android, le client `fetch` (`ureq` + `rustls` + `ring`) charge la liste des
certificats racine du système ([ADR 0016](0016-fetch-android-certificats-et-liaison.md)).
**iOS ne donne pas cette liste** à une app : seul le Security framework juge une chaîne
(`SecTrust`), avec les autorités du système et celles d'un profil de gestion. Ni
`rustls-native-certs` (qui lirait des fichiers OpenSSL absents sur iOS), ni une liste
embarquée (`webpki-roots`, sous CDLA-Permissive-2.0, et jamais à jour) ne conviennent.

ureq 3 n'accepte pas de vérificateur `rustls` fourni par l'app. Sa seule voie est sa
fonctionnalité `platform-verifier`, qui passe par `rustls-platform-verifier` : sur les
cibles Apple, celui-ci juge la chaîne avec `SecTrust` (crate `security-framework`, MIT ou
Apache-2.0). L'ADR 0016 l'avait écarté pour Android : initialisation par JNI, composant Java
à embarquer, et la crate `webpki-root-certs` (CDLA-Permissive-2.0, absente de `deny.toml`)
dans ses dépendances. Sur Apple, pas de JNI ni de composant. `webpki-root-certs` n'y est
tirée que pour `wasm32`, une cible que Naflow ne construit pas. Mais `cargo deny` vérifiait
toutes les cibles possibles, et la refusait.

## Décision
- **iOS : `RootCerts::PlatformVerifier` de ureq**. La fonctionnalité `platform-verifier`
  n'est activée que pour `target_os = "ios"` : avec le résolveur 2 de Cargo, desktop et
  Android gardent leur client, inchangé. Chaque connexion HTTPS est jugée par `SecTrust` :
  autorités du système, révocation, règles d'Apple. La politique de Naflow (hôtes déclarés,
  redirections, tailles, délais, RFC 0007) s'applique avant, comme partout.
- **`deny.toml` vérifie les cibles que Naflow construit** (`[graph] targets`) : Linux,
  macOS et Windows (développement), Android et iOS (appareil et simulateur). Une dépendance
  propre à une autre cible, jamais compilée, n'est plus vérifiée. La liste des licences
  acceptées ne change pas. Toute nouvelle cible s'ajoute à `targets`.
- **Compilation iOS de la CI sur macOS** : `ring` compile du C, et seuls les outils d'Apple
  le compilent pour iOS. Les jobs `Compilation aarch64-apple-ios(-sim)` passent donc
  d'Ubuntu à `macos-latest`, avec le même contrôle (`cargo check`).
- **Vérifié sur le simulateur iPhone** : l'app d'essai des modules y fait un `fetch` HTTPS
  vers un vrai site (`https://example.com/`) et écrit « certificat accepté par le système ».

## Conséquences
- `fetch` marche sur iOS, avec la même API qu'ailleurs. `root_certificate_count()` n'existe
  pas sur iOS : il n'y a pas de liste à compter.
- Sur un iPhone, un profil de gestion (entreprise) qui ajoute une autorité est respecté,
  comme pour toute app iOS.
- Un défaut de `cargo deny` sur une dépendance réservée à une cible non construite ne se voit
  plus. C'est voulu : elle n'entre dans aucun binaire de Naflow. Elle réapparaîtra si la cible
  est ajoutée.
- Les jobs macOS sont un peu plus lents que ceux d'Ubuntu, et gratuits pour un dépôt public.
- Non vérifié : un iPhone réel, et le refus d'un certificat invalide sur iOS (le vérificateur
  est celui du système ; un essai contre un site de test volontairement invalide est à
  ajouter).

## Alternatives écartées
- **Connecteur TLS maison pour ureq** (un `Connector` avec un `rustls::ClientConfig` et un
  vérificateur `SecTrust` écrit ici) : il faudrait réécrire le transport TLS de ureq, soit
  plus de code à auditer, pour le même résultat que `rustls-platform-verifier`.
- **`NSURLSession`** (la pile HTTP d'Apple) : la plus native, mais une deuxième
  implémentation de la politique (redirections, tailles, en-têtes) et du code Objective-C
  `unsafe` avec délégués.
- **Autoriser CDLA-Permissive-2.0 dans `deny.toml`** : cela élargirait la liste des
  licences, ce que les règles du dépôt interdisent, pour une crate qu'on ne compile même pas.
- **Liste de certificats embarquée** : pas à jour, pas de révocation, et sa licence.
