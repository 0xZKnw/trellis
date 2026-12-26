# Préremplissage expérimental de Qwen4 EXL3

Expérience antérieure à [LFM](../../lfm-photon/README.md). Aucun transfert de ses poids. Code local sur 7e4cbf879baec926b95f556956c433491c157bcd modifié, Mac M5, Qwen4 35B A3B EXL3 v2 12 Go, pas de réutilisation de cache, sortie gloutonne. [Utilisation du bridge](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/benchmarks/README.md#experimental-mixed-resolution-qwen4-prefill). Application installée inchangée.

| Variante | LongBench v2, extrait de 39 questions | Bonnes réponses du témoin encore correctes | Médiane au premier texte | Médiane des rapports appariés |
|---|---:|---:|---:|---:|
| Complet | 19 | 19/19 | 26,61 s | 1 |
| AC2 Ultra | 21 | 19/19 | 23,74 s | 1,19 |
| AC2 Balanced | 20 | 17/19 | 17,33 s | 1,56 |
| AC2 Fast | 18 | 15/19 | 11,82 s | 2,29 |
| AC4 Balanced | 17 | 15/19 | 11,66 s | 2,32 |
| AC4 Fast | 20 | 13/19 | 5,53 s | 4,85 |

AC2 regroupe 1/4, 1/2 ou 3/4 des tuiles de 64 tokens à raison de huit lignes pour une après la troisième couche. [Pilote](pilot.json), [extension](extension.json), [résumé](summary.json). AC4 omet également des tuiles avant l'entrée. [Mesures](accelerated/results.json), [résumé](accelerated/summary.json), [plan AC4](accelerated/ac4.rs.txt), [retour à AC2 sur copie](accelerated/reproduce-ac2.patch.txt). Comparaison entre sessions sur les mêmes prompts, contrôles complets et Ultra sur quatre questions, variations de temps observées. Les réponses correctes gagnées masquent des réponses perdues. Ce petit échantillon de documents de 18 000 tokens source au plus a servi au développement.

AC5 local conserve Ultra et Fast. Balanced vise maintenant 3/8 de tuiles omises et 1/4 regroupées, avec bonus aux voisines des correspondances fortes. Les tests de [budget](balanced/kani.log) et de [cache sur Mac](balanced/metal.log) ont été exécutés. Qualité et accélération de ce dernier Balanced non mesurées. Les poids Qwen4 sont restés intacts. Les [lectures fractionnées des corrections tierces](balanced/memory.log) n'évaluent que le chargement de ces tenseurs. Voir les entrées AC dans [la fiche de recherche Qwen4](../../../../research/2026-12-13/qwen4-photon-et-selection.md).
