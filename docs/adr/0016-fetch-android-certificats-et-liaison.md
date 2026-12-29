# ADR 0016 — `fetch` sur Android : certificats du système, et client lié seulement s'il sert

| Statut | Date |
|---|---|
| Acceptée | 2026-12-29 |

## Contexte
La [RFC 0007](../rfc/0007-fetch-natif-sur-par-defaut.md) laissait deux questions pour la
phase F2 :
- **Les certificats racine sur Android.** Sur desktop, `rustls-native-certs` lit le magasin
  du système. Il ne sait pas le faire sur Android. `rustls-platform-verifier` le sait, mais
  il demande une initialisation par JNI et un composant Java à embarquer. Il tire aussi
  `webpki-root-certs`, sous une licence (CDLA-Permissive-2.0) absente de `deny.toml`.
- **Le poids.** Mesuré sur l'APK de la démo, qui n'utilise pas `fetch` : `ureq`, `rustls` et
  `ring` ajoutaient **0,92 Mo** (4 526 443 → 5 448 043 octets, +20 %) dès que le backend
  Android citait le client. L'éditeur de liens ne pouvait pas les retirer, car le backend
  est un objet de trait toujours présent.

## Décision
- **Certificats sur Android** : lire les fichiers du magasin du système.
  - D'abord `/apex/com.android.conscrypt/cacerts`, mis à jour par le module Conscrypt
    depuis Android 14 ; à défaut, `/system/etc/security/cacerts`.
  - Chaque fichier est un PEM suivi d'un texte descriptif, lu par `rustls-pki-types`
    (le texte autour est ignoré).
  - Les autorités **ajoutées par l'utilisateur** ne sont pas lues. C'est le comportement
    par défaut d'une app Android, qui ne leur fait confiance que si sa configuration de
    sécurité réseau le dit.
  - Sans aucun certificat lu, la connexion TLS échoue avec une erreur : il n'y a pas de
    repli sur une liste embarquée.
- **Client lié seulement s'il sert** : seule `fetch::configure` nomme le client. Elle
  l'installe dans un `OnceLock`, et c'est elle qui installe aussi la politique.
  - Le backend appelle ce client par défaut ; le téléphone simulé garde sa réponse sans
    réseau.
  - Une app qui ne déclare pas `fetch` n'appelle pas `configure`. C'est le cas du
    `.naflow/lib.rs` généré pour une app TypeScript sans le module. Le client disparaît
    alors du binaire.
  - Mesuré : l'APK de la démo revient à 4 551 019 octets, soit +24 Ko (+0,5 %) au lieu de
    +0,92 Mo. Il reste la politique et `url`.
- **Compilation** : `ring` compile du C. `naflow build android` passe par cargo-apk, qui
  fournit le compilateur du NDK. Les jobs `cargo check --target …-android` de la CI
  reçoivent `CC_<cible>` et `AR_<cible>` du NDK du runner.

## Conséquences
- `fetch` fonctionne sur Android avec le même client que sur desktop, et la même politique.
  Il est essayé sur l'émulateur de la CI :
  - l'app `examples/essai-modules` joint le site de test servi sur l'hôte (`10.0.2.2`) ;
  - elle vérifie que des certificats racine ont été lus.
  - **Une poignée de main TLS réelle n'est pas essayée sur l'appareil**, car la CI ne
    dépend pas d'Internet. C'est dit dans `docs/verification.md`.
- Une app Rust qui veut `fetch` appelle `naflow::modules::fetch::configure` au démarrage.
  Une app TypeScript n'a rien à faire, car `naflow` l'écrit pour elle.
- iOS reste sans client (`Unsupported`) : le Security framework demande une autre lecture
  des certificats.
- `cargo check --target aarch64-linux-android` en local demande désormais `CC_…` vers le
  NDK, comme en CI.

## Alternatives écartées
- **`rustls-platform-verifier`** : licence de `webpki-root-certs` hors de `deny.toml`, JNI
  et composant Java en plus. À reconsidérer si les autorités de l'utilisateur deviennent un
  besoin.
- **`webpki-roots`** (liste de Mozilla embarquée) : même licence. De plus, la liste ne suit
  pas les mises à jour du système, et elle ignore les autorités retirées par Android.
- **Une fonctionnalité Cargo `fetch`**, activée par `naflow sync` dans le `Cargo.toml` de
  l'app : elle aurait aussi retiré le code. Mais elle oblige à modifier les dépendances de
  l'utilisateur, et elle complique les tests de l'espace de travail. Le lien par `configure`
  obtient le même poids sans rien écrire.
- **`aws-lc-rs`** (échange de clés post-quantique) : demande cmake et NASM pour Android et
  iOS. `ring` reste, avec un `#[allow(deprecated)]` justifié.
