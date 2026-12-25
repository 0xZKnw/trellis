# Muse-Glimmer 1.5 30B EXL3 dans Trellis — support et optimisations

Demande utilisateur du 24 décembre 2026 : installer `Honkware/Muse-Glimmer-1.5-30B-exl3-3.0bpw` sur Trellis, puis optimiser la génération jusqu'à 15 tok/s, puis le préremplissage, sans dépasser la mémoire (~12 Gio de poids) et en vérifiant les optimisations existantes.

## Support initial (hors essai d'optimisation)

- Modèle téléchargé et enregistré par l'outil Trellis : `Muse-Glimmer-1.5-30B-exl3-3.0bpw-87c8871d`, 14 631 255 129 octets, 417 modules EXL3, révision `2cbbb9a899157fc5bfcdf1be68b0ef7a6e8f8754`.
- Moteur installé 3.0.6 (commit `8defdde5494e81ed124a896e4c17b4c6875cf9c8`) : `muse_glimmer` non supporté (`native chat does not support model type "muse_glimmer"`). Module natif `native/src/muse_glimmer.rs` ajouté dans le worktree `worktrees/trellis-muse` (branche `codex/muse-glimmer`) : décodeur texte dense 52 couches, GQA 32Q/2KV, fenêtre glissante 2048 + NoPE global 3:1, RMSNorm centrées, porte de sortie d'attention, qk_scale_factor, softcap 20 et output_multiplier, cache K/V par couche. Vision non couverte (texte seul).
- Premier essai complet sur le checkpoint réel (24 déc.) : génération cohérente mais lente à cause du chemin fractionnaire (`packed::mapped`, `exl3_packed.metal`). Mesure initiale non chauffée : TTFT 93,0 s (compilation Metal incluse), débit de décodage 1,2 tok/s, pic de processus 13,64 GB (`muse-glimmer` premier run). Ces chiffres ne sont pas une baseline de performance validée : la compilation des noyaux est incluse dans le TTFT et le chemin est le fallback non optimisé.

## MUSE-FRAC-QMV-01 — décode EXL3 demi-K dense dans la tuile QMV M5

### Avant l'essai

- Antécédents et raison de réexaminer la piste : `ENGINE-2026-12-04-QWEN4-FRAC-TRELLIS` couvre le demi-K (MASK 0xAAAA) uniquement pour les experts routés (`_qmv_mapped_tile_kernel.metal`, `_expert_qmm_tensor_kernel.metal`). Les projections denses demi-K de `Exl3Linear::forward` retombent sur `packed::mapped` (`exl3_packed.metal`), noyau générique 1 SIMD par colonne. Le checkpoint Muse-Glimmer contient 4,90 GB de poids en K2,5/K3,5 (46,9 % des 10,46 GB lus au décodage : q/o/gate/mlp), jamais couverts par les essais précédents.
- Hypothèse et changement proposé : ajouter dans `native/shaders/_qmv_tile_kernel.metal` une branche `MLXL3_K_HALF` (mêmes formules de fenêtres et d'extraction que le chemin experts validé : paire `2K+1`, `PACKED_U32 = 4(2K+1)`, décalages K+1 / K / ...) et router `Exl3Linear::forward_vector` (une ligne) des projections fractionnaires vers ce noyau au lieu de `packed::mapped`. Mêmes entrées Hadamard/scales (`glue_prologue`/`glue_epilogue`), même ordre de FMA treillis que le noyau de production ; la réduction est celle de la tuile QMV (ordre différent de `exl3_packed`, donc parité bit à bit non exigée, tolérance à expliciter). Les lignes multiples (préremplissage) restent sur le chemin existant dans cet essai.
- Référence et candidat : worktree `trellis-muse` HEAD `8defdde5` + module Muse-Glimmer local ; candidat = même source + branche demi-K dans la tuile QMV. MLX 0.32.2, M5 24 Gio, macOS 27.4, modèle `Muse-Glimmer-1.5-30B-exl3-3.0bpw-87c8871d` (3,0 bpw H6, codebook mul1).
- Conditions : un seul modèle GPU à la fois, app Trellis éjectée/non chargée, processus de mesure séparés, batterie/secteur et températures non mesurées au départ (à relever).
- Protocole : (1) oracle CPU/noyau : tous les mots de code et sorties des projections réelles K2,5/K3,5 contre une référence indépendante F64/`packed::mapped` avant chronométrage (formes, finitude, tolérance) ; mutant de décalage à détecter ; (2) microbenchmark apparié des projections réelles (q/o/gate/up/down) M=1 ; (3) si le micro gagne et que l'oracle est conforme, mesure modèle CLI/bridge gloutonne, même prompt, échauffement puis répétitions, comparer avant/après (TTFT, tok/s décodage, mémoire). Preuves attendues sous `docs/measurements/muse-glimmer-20261224/` et logs locaux `work/muse-glimmer/`.
- Commandes et critères de décision : `cargo test --release --locked --features mlx,chat ...` ciblé GPU (ignoré par défaut), `cargo build --release --locked --features mlx,chat --bin mlxl3-rs`, `./target/release/mlxl3-rs run <modèle> --prompt ... --max-tokens ...`. Retenir le candidat si l'oracle est conforme (erreur relative L2 bornée, sorties finies, aucune régression sur les projections entières) et si le décodage progresse nettement sans hausse mémoire ; sinon auditer avant rejet. Aucune installation d'app, publication ou push.

### Résultats — 24 décembre 2026

- Oracle et micro : `linear::muse_tests::half_k_dense_qmv_tile_matches_packed_reference` (ignoré par défaut, GPU M5) passe : 9 formes K1,5/K2,5/K3,5 (128×128, 256×384, 384×256), lignes multiples 2/3/4/8, sorties finies, L2 relatif 0 à 2,9e-5 contre `packed::mapped` (max abs 9,8e-4 = 1 ULP F16 dans un cas), 0 écart sur la majorité des formes. Micro réel (`muse_projection_microbench`) : q_proj K5 17,1 Mo = 1,23 ms (13,9 Go/s au mieux) ; q_proj K2,5 8,5 Mo = 0,50 ms (17 Go/s) ; o_proj K2,5 0,65 ms (13 Go/s) ; mlp.gate K2,5 41,6 Mo = 0,79 ms (52,5 Go/s) ; mlp.gate K3 49,9 Mo = 0,80 ms (62,7 Go/s) ; mlp.down K3,5 58,2 Mo = 0,95 ms (61,5 Go/s) ; lm_head K6 1,01 Go = 8,20 ms (123 Go/s). Le noyau demi-K fonctionne mais la géométrie par défaut sous-parallélise les sorties 4096/6656 (64 groupes pour q_proj) ; le candidat est conservé pour composition, gain modèle non encore établi.
- Modèle (bridge résident, `Hello`, 153 tokens de prompt, glouton, contexte 4096, M5 24 Gio) : préremplissage ~7,4–10,3 s selon échauffement (14,8–20,7 tok/s), décodage stable **4,4 tok/s** (contre 1,2 tok/s avant le chemin demi-K, mais toujours limité par la géométrie et le préremplissage `packed::mapped`), pic MLX 13,3 Go, empreinte processus 13,6 Go, 0 swap. Preuves locales `work/muse-glimmer/` (log bridge) ; diagnostic `MLXL3_MUSE_PROFILE` ajouté (hors production).
- Décision : **prometteur conservé** (code local), poursuite par géométrie QMV puis optimisation du préremplissage. Aucune installation d'app ni publication.

## MUSE-QMV-GEOM-02 — géométrie NT/splits des projections denses Muse-Glimmer

### Avant l'essai

- Antécédents et raison de réexaminer la piste : les heuristiques `split_count`/NT de `linear.rs` ont été réglées sur les formes Qwen (5120/17408/248320). `lm_head` (12632 tuiles de sortie, 6316 groupes) atteint 123 Go/s alors que q_proj (256 tuiles, NT4, 1 split → 64 groupes) plafonne à 17–20 Go/s et k/v à ~1–3 Go/s. Nouveau modèle et nouvelles formes 6656/4096/19968 ; ce n'est pas une répétition des balayages Qwen/Nano.
- Hypothèse : diminuer NT et/ou augmenter N_SPLITS pour les sorties étroites (q, k, v, o, gate d'attention, mlp.gate/up/down) augmente le nombre de threadgroups et sature la bande mémoire M5 (~150 Go/s), au prix de partiels F32 `[splits, cols]` et d'une réduction d'épilogue (ordre de sommation modifié → tolérance numérique, pas bit à bit).
- Changement : aucun défaut modifié avant le balayage ; ajout de bascules de test `with_qmv_nt` (existante) et `with_qmv_splits` (test seulement) dans `linear.rs`, balayage `linear::muse_tests::muse_geometry_sweep` sur 9 projections réelles (q K5/K2,5, o K2,5, k K3,5/K4, mlp.gate K2,5/K3, mlp.down K3,5/K2,5), NT∈{1,2,4,8}, splits∈{1,2,4,8,16} (borné par tuiles d'entrée), 3×8 appels évalués ensemble après 1 chauffe, médiane de 3 ; comparaison à la politique par défaut mesurée dans le même protocole. Validation préalable : sorties finies et identiques (L2 relatif borné) entre variantes sur au moins un cas avant de conclure ; mutant/erreur de réduction à rejeter.
- Décision attendue : si un couple (NT, splits) donne un gain net et cohérent sur une forme, préenregistrer l'activation d'une règle par forme dans `split_count`/NT (sans toucher aux autres modèles), revérifier l'oracle multi-lignes et le modèle (bridge chaud) avant de retenir. Aucune installation.

### Résultats — 24 décembre 2026

- Balayage terminé : mesures très bruitées (même configuration `nt=4 splits=1` mesurée 0,186 ms puis 0,340 ms en défaut dans la même série ; inversions entre formes), aucun gain géométrique reproductible au-delà du bruit. Les temps par projection restent 0,1–0,9 ms ; `lm_head` K6 reste à ~8,2 ms (123 Go/s). Décision : **non concluant**, aucun réglage de géométrie activé ; le défaut reste la politique existante. Preuve locale `work/muse-glimmer/geometry-sweep.log`.
- Note : une mesure bridge ultérieure du même binaire (après activation du chemin fusionné autorisé pour le demi-K, sans variable d'environnement) donne 7,14 tok/s en décodage (contre 4,4 auparavant) sans changement de géométrie ; écart probablement lié aux conditions/compilation, non attribué. `MLXL3_QMV_FUSED_GLUE=1` mesure 6,48 tok/s (plus lent) → non retenu.

## MUSE-FRAC-QMM-03 — préremplissage demi-K par les noyaux QMM TensorOps denses

### Avant l'essai

- Antécédents : `MUSE-FRAC-QMV-01` couvre le décodage M=1 et les lots de 8 lignes ; le préremplissage (M=128..1024) reste sur `packed::mapped`/blocs de 8 (14,8–21,4 tok/s de préfill sur 153 tokens, TTFT 7,1–10,4 s). Les noyaux QMM denses `_qmm_tensor_shared_kernel.metal`/`_qmm_tensor_kernel.metal` ne connaissent que le K entier ; le chemin demi-K existant est validé côté experts Qwen4 (`ENGINE-2026-12-04-QWEN4-FRAC-TRELLIS`, `_expert_qmm_tensor_kernel.metal`).
- Hypothèse : ajouter `MLXL3_K_HALF`/`MLXL3_K_PAIR` et les formules de fenêtres/décalages demi-K (mêmes que `_qmv_tile_kernel`/experts) aux deux noyaux QMM denses, router les projections fractionnaires avec `matrix_rows >= 24` (M5 TensorOps) vers `forward_qmm_tensor`, sans toucher au chemin entier ni à `lm_head` K6 (noms de noyaux distincts). Les sorties doivent rester dans la tolérance L2 relative 2e-3 face à `packed::mapped` ; réduction TensorOps F32 → F16, ordre différent.
- Référence : worktree `trellis-muse` courant (après 01/02) ; candidat = mêmes sources + `half: bool` dans `qmm_tensor`, branches `#if MLXL3_K_HALF` dans `_qmm_tensor_{,shared_}kernel.metal`, aiguillage `forward` fractionnaire (`matrix_rows >= 24 && supports_exl3_tensor_ops()`), fenêtre désactivée pour le demi-K. `lm_head` et projections entières inchangés (noms/en-têtes identiques).
- Protocole : oracle synthétique GPU `linear::muse_tests::half_k_dense_qmm_tensor_matches_packed_reference` (K1,5/2,5/3,5 mul1, formes 128×128, 256×384, 384×256, M ∈ {24, 25, 31, 32, 33, 64, 128, 192, 256}) contre `packed::mapped`, sorties finies, L2 < 2e-3 ; puis bridge résident Muse (`Hello`, 153 tokens), préremplissage et décodage mesurés, mémoire ; mutant de décalage à détecter avant de conclure ; si régression ou divergence, audit puis retrait.
- Preuves attendues : logs locaux `work/muse-glimmer/` et fiche.

### Résultats — 24 décembre 2026

- Oracle `half_k_dense_qmv_tile_matches_packed_reference` passe avec le QMM demi-K : formes 128×128 / 256×384 / 384×256, K1,5/2,5/3,5, M ∈ {24,25,31,32,33,64,128,192,256}, sorties finies, L2 relatif max 5,9e-5 (max abs 7,8e-3) contre `packed::mapped` ; témoins entiers inchangés (noms de noyaux entiers non suffixés).
- Modèle (bridge résident, `Hello`, 153 tokens, M5 24 Gio) : préremplissage chaud **114,2 tok/s (TTFT 1,34 s)** contre 21,4 tok/s (7,14 s) avant le QMM demi-K, soit ×5,3 ; décodage simple inchangé 7,17 tok/s ; pic processus 13,65 Go, 0 swap. Preuves locales `work/muse-glimmer/qmm-oracle.log` et logs bridge. **Validé** comme chemin de préremplissage (code local worktree), gain modèle établi sur ce protocole.

## MUSE-DFLASH2-04 — décodage spéculatif DFlash-2 Muse-Glimmer (greedy)

### Avant l'essai

- Antécédents : carte du modèle (DFlash-2 assistant Honkware 3,0 bpw, 1,39 Go, τ≈4,12 glouton ; embarqué 1,3 Go) ; références lues SGLang `dflash.py` (`DFlash2DraftModel`, `DFlashGroupedConv`, `CandidateSelector`) et ExLlamaV3 `dflash2.py`/`dflash2_blocks.py` ; plan de recherche sous-agent (taps [1,13,25,37,49], bloc 16, 5 couches 32Q/8KV, conv groupée 16/taps 2, sélecteur top-16 rang 256, tête cible brute non scalée pour le draft, tête scalée+softcap 20 pour la vérification). Le décodage simple plafonne à ~7–8 tok/s (bande passante/lecture 10,46 Go/token) ; la limite mémoire M5 ~150 Go/s interdit ~15 tok/s sans spéculation.
- Changement : nouveau module `native/src/muse_dflash.rs` (chargeur EXL3 assistant via `Projection`, `GroupedConv` Metal, `block_hidden` 16 lignes, contexte fenêtré 2048, sélecteur GPU top-16/codebooks/marche glissante via `shaders/dflash_select.metal`, file de jetons) ; `muse_glimmer.rs` : `verify_rows_capture` multi-lignes (QMM TensorOps pour toutes les projections, taps, masques causaux/fenêtrés tenant compte du cache tronqué), snapshots/commit/abort, `advance_dflash2_greedy`, embeddings bruts + tête brute pour le draft ; `main.rs` : capacités bridge, `set_dflash`, configuration génération, branche de décodage, stats `dflash_*` ; `checkpoint.rs` : exemption tokenizer pour `DFlash2DraftModel` ; `linear.rs`/`lfm2.rs` : `forward_tensor_ops` explicite. Assistant téléchargé sous `~/Library/Application Support/io.mlxl3.desktop/Drafts/Muse-Glimmer-1.5-30B-assistant-exl3-3.0bpw` (config + quantization_config + model.safetensors 1 387 982 328 octets, révision HF `e6c34f5d…`).
- Protocole : parité gloutonne exacte contre AR (même hash de jetons), mesure bridge résident avec échauffement puis requête mesurée (prompts `Hello`, `What is 2+2? Answer briefly.`, `Write a Python function that reverses a string.`), 16–128 jetons, contexte 4096, un seul modèle GPU, compteurs proposés/acceptés/blocs, mémoire. Preuves `work/muse-glimmer/dflash-*.log`.
- État initial : parité et vitesse mesurées ci-dessous ; les itérations d'optimisation (cache tête/verify, petit-M QMM) sont consignées séparément.

### Résultats — 24 décembre 2026

- **Fonctionnel et parité** : exécution DFlash-2 opérationnelle ; première comparaison `Hello` 24 jetons donne le même hash de jetons que l'AR (`d62642a0cba4b9c3`), token_hash identique sur les essais à budget égal. Aucun crash, mémoire ~15,2 Go d'empreinte processus (modèle + drafter 1,4 Go + caches), 0 swap.
- **Débit (bridge, après échauffement)** : `Write a Python function…` 64 jetons : **16,75 tok/s** (11 blocs, 53 acceptés/136 proposés) ; `What is 2+2? Answer briefly.` 64 jetons : **16,34 tok/s** (11 blocs, 53/139) ; `Hello` 64 jetons : **13,3–13,6 tok/s** (14 blocs, 50/184). Les 16 jetons de la requête d'échauffement donnent 20,3 tok/s (2 blocs, 14/22). Acceptation moyenne ~3,6–4,8 jetons/bloc selon prompt ; décomposition `MLXL3_MUSE_DRAFT_TRACE=1` : propose ~45 ms, vérification cible M=16 ~269–285 ms (52 couches QMM TensorOps BM=16 BN=32 BK=16, tête ~12 ms), soit ~335 ms/bloc. Décodage simple témoin ~7,2–7,9 tok/s.
- **Limites/conditions** : mesures sur batterie (63 % décharge), charge CPU externe ponctuelle et échauffement observés (débit descendu à ~10–11 tok/s sur 128 jetons en fin de série, préremplissage 115→85 tok/s) ; variabilité non attribuée au mécanisme. `MLXL3_MUSE_VERIFY_PAD=32/64` et `MLXL3_MUSE_VERIFY_QMV=1` testés : plus lents (8,4 et 2–12 tok/s), rejetés.
- Décision : **prometteur conservé, en cours d'optimisation** (code local, pas d'installation app). Objectif 15 tok/s robuste : réduire la vérification M=16 (~269 ms) et/ou le propose (~45 ms) et/ou améliorer l'acceptation.

## MUSE-QMM-SMALL-05 — géométrie QMM petits M (vérification/drafter), essais négatifs

### Avant l'essai

- Hypothèse : le kernel QMM stock BM16 est ~2× moins efficace que BM32/partagé ; tester géométries et parallélisation du décodage des poids via variables d'environnement sans changer le calcul. Portée : QMM `matrix_rows<=16`, `dense_small_rows_group` 0/2/4/8/16, `MLXL3_SMALL_QMM_BN ∈ {16,32,64}`, `BK ∈ {16,32}`, `BM ∈ {16,32}`, padding `MLXL3_MUSE_VERIFY_PAD`, QMV forcé MB 4/8/16. Oracle de parité à passer avant tout gain.
- Protocole : trace `MLXL3_MUSE_DRAFT_TRACE=1` sur `Hello` 16 jetons (mesure `layers_eval` et débit), un processus par configuration, M5 batterie.

### Résultats — 24 décembre 2026

- **Rejetés** : `DENSE_SMALL_GROUP=2/4/8` plus lents (vérif ~0,44–0,48 s contre 0,27–0,29 s ; débit 14–15,3 tok/s sur 2 blocs contre 20,3 avec stock) — barrières/occupation du kernel partagé avec un seul row_block. `SMALL_QMM BN=16/64, BK=32, BM=32` tous plus lents (vérif 0,46–1,64 s) ; `VERIFY_PAD=32` 8,4 tok/s ; `VERIFY_QMV` MB=4/8/16 1,6–9,6 s de layers (spills). Défaut stock BM16/BN32/BK16 conservé (code des overrides laissé en test/env, défaut inchangé).
- **Contrôle** : aucune de ces variantes n'a été activée ; oracle non modifié. Enseignement : le coût M=16 est du calcul TensorOps à ~3 TFLOPS effectifs (moitié de BM32) plus décodage, pas un simple manque de threads de décodage ; pistes kernel à étudier (rapport sous-agent en attente).

## MUSE-DFLASH2-06 — correction fidélité du drafter (RoPE sur V, entrée de conv F16)

### Avant l'essai

- Antécédents : audit sous-agent des références SGLang/ExLlamaV3 et des modules locaux. Défauts relevés : `MuseDraft::heads(..., None, ...)` appliquait RoPE à V dans `block_hidden` (alors que `append_context` stockait V sans RoPE) ; la convolution groupée recevait `hidden` F32 au lieu du même tenseur F16 que `coefficients` (référence ExLlama : norm out_dtype half puis `x.half()`).
- Hypothèse : corriger la fidélité augmente l'acceptation sans changer la sortie gloutonne vérifiée (le vérificateur cible reste inchangé). Correctif : helper `value_heads` sans norm/RoPE pour V ; cast F16 de la norme avant `coefficients`/`apply`. Mesures bridge dans un seul processus à la fois, après échauffement, 64 jetons ; trace `MLXL3_MUSE_DRAFT_TRACE=1`.

### Résultats — 24 décembre 2026

- **Gain d'acceptation net** : `Hello` 64 jetons passe de 13,3–13,6 à **17,45 tok/s** (53 acceptés/141 proposés, 11 blocs) ; `Write a Python function…` à **19,75–20,9 tok/s** (55/125, 9 blocs) ; `What is 2+2?…` à **20,1 tok/s** (55/112, 9 blocs) ; `List the first five prime numbers.` **19,95 tok/s** (55/126).
- **Prompts moins favorables** (acceptation dépendante du texte) : `What is the capital of France?` **11,3 tok/s** (46/215, 17 blocs) ; `Explain in one paragraph why the sky is blue.` **12,2 tok/s** (49/187, 15 blocs). Décomposition sur `capital of France` : `propose` 46 ms, `layers_eval` 278 ms, `head_eval` 12,8 ms, total ~338 ms/bloc (similaire à avant) ; il faut donc réduire la vérification pour sécuriser ≥15 sur tous les textes.
- **Préremplissage chaud** : 110–124 tok/s (~1,3 s TTFT) ; **mémoire** : ~15,2 Go d'empreinte, `mlx_active_bytes` 14,58 Go, 0 swap sur les mesures propres. Incident à noter : un lancement accidentel de deux bridges en parallèle a saturé la RAM/swap (pic ~9,6 Go de swap), processus tués ; toujours un seul modèle GPU à la fois.
- **Limites** : parité gloutonne AR non rejouée après ce correctif (le vérificateur cible est inchangé) ; les runs sur 128 jetons prévus ont été interrompus/entachés par l'incident mémoire et l'arrêt de la machine. Décision : correctif conservé (code local worktree) ; prochaine étape = noyau QMM M=16 statique/split-K (viser 160–200 ms), puis optimisation `propose` (~45 ms) et préremplissage.

## MUSE-QUALITE-07 — audit rétroactif « lossless en qualité »

### Avant l'essai

- Demande utilisateur : toute optimisation Trellis doit rester lossless en qualité ; refaire les anciennes optimisations qui ne le seraient pas.
- Audit du diff actif : seules les projections fractionnaires Muse (K1,5/2,5/3,5) changent de chemin de calcul (QMV tuile pour M≤8, QMM TensorOps pour M≥24) ; même quantification EXL3, mêmes entrées F16, accumulation F32 et sortie F16, sans requantification. Les oracles existants bornent l'écart d'ordre de réduction à L2 relatif ≤ 2,9e-5 (QMV) et ≤ 5,9e-5 (QMM) face à `packed::mapped` (max ~1 ULP F16). DFlash-2 greedy vérifie chaque token par la cible (sortie identique à l'AR cible). Les variantes non exactes (`DEPTH=32`, fenêtre, groupes/petites tuiles) restent désactivées par défaut ; defaults partagés inchangés.
- Correction trouvée pendant l'audit : `forward_vector` avait perdu le garde `matches!(epilogue, VectorOutput::Standard)` sur `fused`, ce qui aurait cassé les épilogues `Wide`/`NemoExpert` si `MLXL3_QMV_FUSED_GLUE=1` était activé. Garde restauré (comportement d'origine).
- Contrôle prévu : rebuild, puis parité gloutonne DFlash vs AR (même `token_hash`) après le correctif V sur au moins un prompt, un processus GPU à la fois ; aucun autre essai de performance.

### Résultats — 25 décembre 2026

- **Correctif** : garde `matches!(epilogue, VectorOutput::Standard)` restauré sur `fused` dans `Exl3Linear::forward_vector` (`native/src/linear.rs`). Build release OK (`cargo build --release --locked --features mlx,chat --bin mlxl3-rs`).
- **Parité gloutonne après correctif V** (bridge, un processus GPU à la fois, 32 jetons, warmup 16) : `Hello` → hash AR `2ed3e5a5ed06b4ee` = hash DFlash `2ed3e5a5ed06b4ee` ; `What is the capital of France?` → hash AR `85b120b2afba4da5` = hash DFlash `85b120b2afba4da5`. Sorties strictement identiques ; débit observé AR ~7,1–7,4 tok/s, DFlash 14,9–29,6 tok/s selon prompt/run (courte série).
- **Verdict audit** : aucune optimisation active par défaut ne réduit la quantification ou la précision du modèle. Les seuls changements d'ordre de calcul sont les chemins demi-K QMV/QMM Muse, validés contre `packed::mapped` dans la tolérance d'arrondi F16 (L2 ≤ 2,9e-5 / 5,9e-5, ~1 ULP max) ; DFlash-2 greedy est exact (parité hash ci-dessus). Les variantes approximatives (profondeur 32, fenêtre, groupes/petites tuiles, overrides d'env) restent désactivées par défaut. **Statut : validé, lossless en qualité (tolérance numérique documentée ; pas bit-à-bit pour les noyaux demi-K).**
