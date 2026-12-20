# Archives et format initial — 2026-09-10

[Journal du mois](../2026-09.md) · [Recherches](../README.md)

> Archive. Pour ajouter une recherche, utiliser le [modèle actuel](../modele.md).

# MLXL3 — journal des optimisations

## Format des nouvelles entrées

```text
### OPT-AAAA-MM-JJ-NN — Nom — statut
- Hypothèse / changement :
- Étape : exploration sans vitesse / qualification / validation finale ; périmètre affecté :
- Antécédents consultés / raison de retester, le cas échéant :
- Baseline / candidat (commit + diff ou options) :
- Environnement : matériel, OS, dépendances, alimentation, conditions connues.
- Protocole : modèle/bpw, shapes ou contexte, tokens, warmup, répétitions.
- Commandes et preuves :
- Résultats avant → après, unités et dispersion :
- Qualité / exactitude vérifiée ; contrôles non effectués :
- Validations reprises (preuve + identité + absence d'impact) / invalidées / à refaire :
- Conclusion / limites / prochaine condition de réexamen :
- Intégration : prototype / code local / app / publication, selon vérification.
```

## Historique à consulter avant de proposer une piste

Journal initialisé le 10 septembre 2026 à partir des rapports existants.
**Ce résumé n'est pas une transcription exhaustive des anciens essais.**
Pour les domaines concernés, lire également ces archives et rechercher la
piste dedans ; elles restent la source des protocoles et résultats détaillés.

| Domaine | Rapports existants |
| --- | --- |
| Decode général, Qwen, LFM | [10 septembre](../../../docs/performance/general/decode-investigation-2026-09-10.md), [R&D du 7 septembre](../../../docs/performance/general/general-performance-2026-09-07.md), [roadmap decode](../../../docs/performance/general/decode-roadmap-2026-09-04.md), [audit runtime](../../../docs/performance/general/audit-runtime-2026-09-04.md) |
| Qwen3.8 dense | [Essais decode Qwen3.8](../../../docs/modeles/qwen/qwen38-decode-local.md) |
| Gemma | [Decode](../../../docs/modeles/gemma/gemma-decode-investigation.md), [SDPA512](../../../docs/modeles/gemma/gemma-sdpa512-investigation.md) |
| Prefill après outils/MCP | [R&D prefill](../../../docs/performance/general/tool-prefill-rd-2026-09-05.md) |
| Quantification EXL3 Metal | [Optimisations quantification](../../../docs/performance/general/metal-quantization-optimization.md), [LFM2.6](../../../docs/modeles/lfm/lfm26-local-quantization.md), [Ling](../../../docs/modeles/ling/ling-local-quantization.md) |
| UI, streaming, sessions | [R&D du 7 septembre](../../../docs/performance/general/general-performance-2026-09-07.md), [audit v1](../../../docs/performance/general/audit-v1-2026-09-06.md), [validation v1](../../../docs/engine/v1-validation.md) |

Les statuts ci-dessous décrivent les conclusions des rapports à leur date,
pas une vérification de la version actuellement installée ou publiée.
Les chemins `build/` sont des preuves locales temporaires, non garanties dans Git.
