# ADR 0005 — cosmic-text et police Inter embarquée

| Statut | Date |
|---|---|
| Acceptée | 2026-12-08 |

## Contexte
Le texte est la partie la plus difficile d'un moteur d'interface : mise en forme
(ligatures, écritures complexes), emoji couleur, repli entre polices, retour à la ligne,
curseur.

## Décision
**cosmic-text** (mise en forme avec rustybuzz, rasterisation avec swash). La police
**Inter** est embarquée pour un rendu identique partout, avec repli sur les polices du
système (`/system/fonts` sous Android, `/System/Library/Fonts` sous iOS) pour les emoji et
les écritures non latines. Les mesures sont arrondies au pixel supérieur pour éviter les
retours à la ligne parasites.

## Conséquences
- ➕ Rendu identique sur toutes les plateformes, prise en charge Unicode complète.
- ➖ 2,4 Mo de polices embarquées (non compressées), moins une fois l'APK compressé.
- ➖ Le chargement des polices système coûte au démarrage (à mesurer sur appareil) ; on
  peut le désactiver avec `NAFLOW_NO_SYSTEM_FONTS`.

## Alternatives écartées
- **API texte natives** (CoreText, Android Text) : rendu différent sur chaque OS.
- **Pas de repli système** : plus d'emoji ni d'écritures non latines.
