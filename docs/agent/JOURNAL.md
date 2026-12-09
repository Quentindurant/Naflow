# Journal de l'agent

Une entrée par passage, **la plus récente en haut**. Format :

```
## AAAA-MM-JJ — <titre>
- Élément : B-xxx (ou priorité n° x)
- Fait : …
- Vérifié : tests, mesures, captures…
- PR : #n (fusionnée / ouverte : raison)
- Découvert : idées ajoutées au backlog (B-yyy…)
- Prochain passage : …
```

## 2026-12-09 — Coque web, étape 1 : politique de navigation (`naflow-web`)
- Élément : priorité n° 1 du propriétaire (web → mobile) → B-004, trop gros pour un passage :
  découpé en B-004a (livré), B-004b (WebView Android + ADR), B-004c (retour, liens externes,
  écran de lancement), B-004d (exemple + APK en CI).
- Fait : crate `naflow-web` : `WebShell` (URL de départ, périmètre selon la règle « within
  scope » du Web App Manifest, périmètre par défaut = dossier de l'URL de départ) et
  `WebShell::decide` → `InApp` / `External` / `Blocked`. Écrite une fois en Rust, elle
  servira aux coques Android et iOS.
- Vérifié : `cargo test --workspace --release` vert, zéro avertissement (7 tests + 1 doctest
  nouveaux, dont les pièges `https://site@pirate.fr`, sous-domaines, ports, `javascript:`
  en majuscules) ; `cargo check` Android ARM64 et iOS.
- CI de `main` verte au départ. PR #2 (`claude/doc-session-agent`, ouverte par le
  propriétaire, pas une branche `auto/*`) laissée telle quelle.
- PR : #3, fusionnée (CI verte sur les 9 jobs). La fusion automatique avait d'abord été refusée par les permissions de la session ; le propriétaire a autorisé l'agent à fusionner et pousser seul.
- Prochain passage : B-004b (WebView Android depuis la NativeActivity, ADR sur l'approche).
  B-001 (fmt/clippy en CI) reste en tête des éléments « qualité » non liés aux priorités.

## 2026-12-09 — Mise en place de l'agent
- Élément : demande du propriétaire (« un agent qui améliore le projet en continu, en autonomie »).
- Fait : `CLAUDE.md`, `docs/agent/` (README, PRIORITES, BACKLOG, JOURNAL), RFC 0004
  (couche TypeScript, noyau Rust), ADR 0010, `scripts/install-deps-linux.sh` (SDK/NDK Android, cargo-apk,
  Vulkan logiciel ; testé de zéro : SDK + NDK installés en 29 s, APK construit avec), tâche planifiée.
- Vérifié : CI verte sur `main` (tests, 3 cibles Android, 2 cibles iOS, Windows, MSRV, APK).
- Prochain passage : commencer par le haut du backlog (B-001).
