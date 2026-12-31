# ADR 0018 — Copie corrigée de `wgpu-hal` 31.0.1 pour le simulateur iOS

| Statut | Date |
|---|---|
| Acceptée | 2026-12-31 |

## Contexte
Au premier lancement sur un simulateur iPhone (job « iOS sur simulateur »,
[ADR 0017](0017-ios-simulateur-en-ci.md), PR #104), plusieurs étapes ont réussi :
- l'app est construite, signée, installée et lancée ;
- wgpu trouve le GPU (`Apple iOS simulator GPU`, Metal) ;
- le journal arrive dans le fichier.

Puis le processus s'arrête net :

```
-[MTLSimDevice newIndirectCommandBufferWithDescriptor:maxCommandCount:options:]:1256:
failed assertion `not supported in the simulator'
```

En cause, une nouveauté de wgpu 31. À l'ouverture du device, le backend Metal lance une
« sonde » qui exécute un *indirect command buffer* (ICB) et relit un pixel, pour savoir
s'il peut accélérer les multi-draws. Il exclut d'avance les appareils qui avortent au lieu
d'échouer la sonde, mais seulement ceux dont le nom contient « virtual ». Le simulateur
iOS n'y est pas : il avorte. Le défaut n'est corrigé ni dans 31.0.1 (la dernière version
publiée), ni dans `trunk` au 2026-12-31. wgpu 30 n'avait pas cette sonde.

## Décision
- **Copier `wgpu-hal` 31.0.1** de crates.io dans `vendor/wgpu-hal`. La copie garde les
  licences MIT et Apache-2.0 d'origine. Elle est branchée par `[patch.crates-io]` dans le
  `Cargo.toml` de l'espace de travail, et exclue de l'espace de travail (`exclude`), donc
  ni nos tests ni clippy ne la parcourent.
- **Une seule ligne changée**, marquée `NAFLOW-PATCH` : `render_icb_probe_allowed` rend
  `false` dans un build pour le simulateur (`cfg!(target_abi = "sim")`). wgpu emploie déjà
  ce test ailleurs pour le simulateur. Sans sonde, les multi-draws gardent la boucle par
  draw, comme sur les appareils virtuels. Naflow n'en dépend pas.
- **`vendor/wgpu-hal/NAFLOW-PATCH.md`** décrit le changement et la vérification de la
  copie (`diff -r` avec la source publiée). Il dit aussi comment retirer la copie quand
  wgpu sera corrigé.

## Conséquences
- La démo et les exemples du dépôt passent l'ouverture du device sur le simulateur.
  Rien ne change ailleurs : iPhone, Mac, Android, Linux et Windows ont le même code
  qu'avant.
- **Limite** : `[patch.crates-io]` ne vaut que pour l'espace de travail qui compile. Une
  app créée par `naflow new`, qui dépend de Naflow par git, ne la reçoit pas. Depuis
  B-107b, le `Cargo.toml` généré porte donc son propre `[patch]` : `wgpu-hal` pointe vers
  `vendor/wgpu-hal` du dépôt de Naflow, en git ou en copie locale (`--naflow-local`).
  L'exemple TypeScript, projet autonome, le porte aussi. Les apps créées avant B-107b
  doivent l'ajouter à la main.
- Une copie à tenir : à chaque mise à jour de wgpu, recopier la nouvelle version et
  réappliquer la ligne, ou supprimer la copie si le défaut est corrigé. Dependabot ne
  met plus `wgpu-hal` à jour seul. Le défaut est à signaler à wgpu (B-107d).
- `cargo deny check` passe : licences inchangées, source locale.

## Alternatives écartées
- **`STRICT_WEBGPU_COMPLIANCE` sur le simulateur** (seul réglage de wgpu qui coupe la
  sonde) : wgpu refuse alors l'adaptateur du simulateur, qui n'a pas
  `CORE_FEATURES_AND_LIMITS` (il lui manque des capacités du WebGPU complet). On
  n'aurait plus aucun GPU.
- **Revenir à wgpu 30** : changements d'API dans tout le rendu, et on perd les
  corrections de la 31, pour un défaut d'une ligne.
- **Garder le job en échec** et attendre wgpu : iOS ne serait toujours pas testé, ce qui
  va contre la priorité 9.
