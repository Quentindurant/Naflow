# wgpu-hal 31.0.1, corrigé pour le simulateur iOS (ADR 0018)

Copie de `wgpu-hal` 31.0.1 telle que publiée sur crates.io (licences MIT et Apache-2.0
d'origine, `LICENSE.MIT` et `LICENSE.APACHE`), branchée par `[patch.crates-io]` dans le
`Cargo.toml` de l'espace de travail. **Une seule modification**, marquée `NAFLOW-PATCH` :

- `src/metal/adapter.rs`, `render_icb_probe_allowed` : la sonde des « indirect command
  buffers » n'est pas lancée dans un build pour le simulateur (`cfg!(target_abi = "sim")`).
  Le simulateur iOS fait avorter le processus à la création de l'ICB
  (`-[MTLSimDevice newIndirectCommandBufferWithDescriptor:maxCommandCount:options:]:
  failed assertion 'not supported in the simulator'`), au lieu de faire échouer la sonde.
  Sans sonde, les multi-draws gardent la boucle par draw, comme sur les appareils
  virtuels. Rien ne change sur un iPhone, un Mac, Android ni ailleurs.

Vu dans la CI de Naflow (job « iOS sur simulateur », PR #104). Le défaut est aussi dans la
branche `trunk` de wgpu au 2026-12-31. À retirer dès qu'une version de wgpu le corrige :
supprimer ce dossier et la section `[patch.crates-io]`.

Vérifier la copie : `diff -r vendor/wgpu-hal ~/.cargo/registry/src/*/wgpu-hal-31.0.1` ne doit
montrer que ce fichier, `src/metal/adapter.rs` et l'absence de `.cargo-ok`.
