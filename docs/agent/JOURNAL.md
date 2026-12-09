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

## 2026-12-09 — Mise en place de l'agent
- Élément : demande du propriétaire (« un agent qui améliore le projet en continu, en autonomie »).
- Fait : `CLAUDE.md`, `docs/agent/` (README, PRIORITES, BACKLOG, JOURNAL), RFC 0004
  (couche TypeScript, noyau Rust), ADR 0010, `scripts/install-deps-linux.sh` (SDK/NDK Android, cargo-apk,
  Vulkan logiciel ; testé de zéro : SDK + NDK installés en 29 s, APK construit avec), tâche planifiée.
- Vérifié : CI verte sur `main` (tests, 3 cibles Android, 2 cibles iOS, Windows, MSRV, APK).
- Prochain passage : commencer par le haut du backlog (B-001).
