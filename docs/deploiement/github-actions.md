# Un APK à chaque push (GitHub Actions)

L'action **Naflow — APK Android** construit l'APK signé de ton app dans ta propre CI
GitHub : c'est l'équivalent d'EAS Build, sans service tiers ni abonnement
([RFC 0003](../rfc/0003-depot-github-vers-app.md), [RFC 0005](../rfc/0005-parite-expo-et-au-dela.md)).

Un projet créé par `naflow new` a déjà son workflow : `.github/workflows/android.yml`.
Pousse-le sur GitHub, et l'APK apparaît dans l'onglet **Actions**, artefact `apk-…`.

**Le dépôt d'un site existant** (Next.js, NestJS, Vite…) : à sa racine, `naflow init
https://monsite.fr` ajoute l'app mobile dans `mobile/` (coque web du site déployé) et
`.github/workflows/naflow-android.yml` (le même workflow, avec `project: mobile`). Le code
web ne change pas, et un workflow existant n'est jamais écrasé. Pour une app Next.js, la
commande montre aussi les routes qui pourront être embarquées plus tard
([`naflow analyser`](../guide/next.md)).

## Le workflow

```yaml
name: Android
on:
  push:
  workflow_dispatch:
permissions:
  contents: read
jobs:
  apk:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - id: naflow
        uses: Quentindurant/Naflow@main          # ou une version publiée : @v0.2.0
        with:
          keystore-base64: ${{ secrets.ANDROID_KEYSTORE_BASE64 }}
          keystore-password: ${{ secrets.ANDROID_KEYSTORE_PASSWORD }}
      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
        with:
          name: apk-${{ github.sha }}
          path: ${{ steps.naflow.outputs.apk }}
```

## Entrées et sorties

| Entrée | Par défaut | Rôle |
|---|---|---|
| `project` | `.` | Dossier qui contient `naflow.toml` (pour un dépôt avec plusieurs apps) |
| `debug` | `false` | `true` : build de débogage |
| `keystore-base64` | (vide) | Clé de publication `.jks` en base64 (`base64 -w0 cle.jks`), **en secret** |
| `keystore-password` | (vide) | Son mot de passe, **en secret** |
| `next` | (vide) | Dossier d'une app Next.js du dépôt (`apps/web`, `.`) : son rapport `naflow analyser` va dans le résumé du job. `naflow init` le remplit quand il trouve Next.js |
| `next-embarquees` | (vide) | Avec `next` : routes qui doivent rester embarquées, séparées par des espaces ou des retours à la ligne (`/ /produits/[id]`). Le job **échoue** si l'une d'elles devient connectée ou disparaît ; la raison est dans le journal |

| Sortie | Valeur |
|---|---|
| `apk` | Chemin de l'APK construit |
| `signature` | `publication`, ou `développement` (clé jetable : ne pas publier sur un store) |
| `next-report` | Avec `next` : chemin du rapport JSON de `naflow analyser` ([format](../guide/next.md#rapport-json---json)) |

## Ce que fait l'action

1. Installe Rust stable et la cible Android, puis **cargo-apk 0.10.0** et la **CLI `naflow`**
   de la version de Naflow choisie (`@main`, `@v0.2.0`…), en versions verrouillées
   (`--locked`).
2. Avec `next` : lance `naflow analyser`, met le tableau des routes (embarquées, connectées
   et pourquoi) dans le résumé du job, et le rapport JSON dans la sortie `next-report`.
   Le rapport ne fait pas échouer le build, sauf avec `next-embarquees` : une route de la
   liste qui n'est plus embarquée arrête le job.
3. Lance `naflow doctor --corriger` : vérifie le SDK et le NDK du runner et ajoute les cibles
   Rust des `architectures` de `naflow.toml`.
4. Lance `naflow build android` : `sync`, puis compilation, signature et APK. Un résumé
   (nom, taille) s'affiche dans la page du job.

## Sécurité

- Les entrées passent par des variables d'environnement et ne sont jamais interpolées dans
  un script, ce qui exclut l'injection de commande par un nom de dossier.
- La clé de publication n'existe sur le disque que le temps du build : fichier lisible par
  le seul propriétaire, supprimé ensuite, même en cas d'échec.
- Les actions utilisées sont épinglées par empreinte de commit. Dans ton dépôt, active
  Dependabot pour `github-actions` afin de les garder à jour.
- `@main` suit la dernière version de Naflow. Pour un build reproductible, épingle une
  version publiée (`@v0.2.0`) ou une empreinte de commit.

## Vérifié

La CI de Naflow utilise cette action sur la démo du dépôt (`uses: ./`), à chaque push,
avec `next: examples/next-nest/apps/web` et trois routes dans `next-embarquees` : elle
vérifie les totaux et une raison dans `next-report`, et qu'une route connectée attendue
embarquée fait échouer `naflow analyser` (voir [verification.md](../verification.md)).
