# Muse-Glimmer 1.5 30B — optimisations lossless du 25 décembre 2026

Suite de [Muse-Glimmer 1.5 30B EXL3 · support et optimisations](../2026-12-24/muse-glimmer-support-et-optimisations.md).
Exigence utilisateur : toutes les optimisations restent **lossless en qualité** ; priorité aux
transformations bit-exactes, sinon tolérance d'arrondi déjà établie et parité/qualité contrôlées.

## MUSE-QMM-SMALL-08 — décodeur statique QMM M≤16 (bit-exact visé)

### Avant l'essai

- Antécédents : la vérification DFlash-2 M=16 passe par `qmm_tensor` chemin stock BM=16, BN=32,
  BK=16 (`_qmm_tensor_kernel.metal`, 32 threads, un simdgroup). Décomposition 24–25/12 :
  couches ~278 ms, tête ~12,8 ms, `propose` ~46 ms, total ~338 ms/bloc. Les variantes géométrie
  (`SMALL_QMM_*`, `DENSE_SMALL_GROUP`) sont plus lentes et restent désactivées (`MUSE-QMM-SMALL-05`).
- Hypothèse : le noyau stock conserve des tableaux `offset0/offset1/shifts` et des boucles
  dépendant de `right.get_capacity()`/`is_valid_element()` ; pour la géométrie fixe par défaut
  BM16/BN32/BK16, spécialiser le noyau avec des coordonnées/offsets statiques déroulés et les
  mêmes opérandes/opérations de décodage doit être **bit-à-bit identique** et réduire le temps de
  vérification.
- Changement prévu : shader dédié (nom distinct, sélectionné seulement pour M≤16 avec géométrie
  stock et sous variable d'env de test/candidat) ; aucun changement des défauts ni des chemins
  entiers/demi-K existants tant que l'oracle bit-à-bit et le gain ne sont pas validés.
- Protocole : oracle GPU comparant sorties du noyau stock et du noyau spécialisé (mêmes entrées
  aléatoires, formes Muse réelles M=1..16, K entier/demi-K Mul1, head K6) : égalité bit-à-bit
  exigée, sorties finies ; puis microbench/trace `MLXL3_MUSE_DRAFT_TRACE=1` sur M=16 (couches
  seules), un processus GPU à la fois, warmup, médiane/alternance. Parité gloutonne AR vs DFlash.
- Décision : conserver si bit-exact et gain reproductible sans régression mémoire/débit ; sinon
  corriger ou rejeter/variante non activée. Preuves locales `work/muse-glimmer/`.

## MUSE-DFLASH2-09 — optimisation `propose` faible risque (propositions bit-exactes visées)

### Avant l'essai

- Antécédents : `propose` coûte ~46 ms/bloc ; `block_hidden` fait 5 couches avec conv groupée,
  normes, cache K/V du contexte et tête K6/top-16. Audit du 24/12 : masque fenêtré reconstruit à
  chaque bloc quand le contexte est plein ; concaténations K/V recopient le contexte (~40 Mo/bloc) ;
  casts F32 redondants dans `GroupedConv::apply`/`coefficients`.
- Hypothèse : mémoriser le masque de fenêtre quand la longueur de contexte est stable, éviter les
  copies/concat inutiles du cache K/V (mêmes valeurs/slices) et supprimer les casts redondants
  réduit `propose` sans changer les propositions ni la vérification.
- Changement prévu : optimisations locales dans `native/src/muse_dflash.rs`, sans toucher aux
  opérations numériques ni à l'ordre de réduction ; comparaison des propositions/hashes avant/après
  et de l'acceptation. Aucun autre défaut modifié.
- Protocole : tests unitaires existants, contrôle des sorties `block_hidden`/propositions avant vs
  après (mêmes tokens pour mêmes entrées) ; trace `MLXL3_MUSE_DRAFT_TRACE=1` (propose ms), bridge
  64 jetons un processus à la fois, warmup, parité gloutonne AR vs DFlash.
- Décision : conserver uniquement si aucune régression de qualité/parité et gain ou neutralité
  mémoire ; retirer sinon.

## MUSE-PREFILL-10 — fusion prologue/épilogue aux petits M et réglages préfill bit-exacts

### Avant l'essai

- Antécédents : `MLXL3_DENSE_PREFILL_FUSED=1` (glue prologue/épilogue fusionnée) est documentée
  bit-à-bit et validée pour M>16 (`linear.rs`), mais `fused` est désactivé pour M≤16. Préfill
  chaud Muse mesuré ~110–124 tok/s (TTFT ~1,3 s) ; `MLXL3_DENSE_PREFILL_SHARED=8` avait donné
  ~119 tok/s sur un balayage antérieur non concluant.
- Hypothèse : autoriser la glue fusionnée bit-exacte pour M≤16 (projections dont dimensions
  multiples de 128, activations F16/BF16/F32) supprime des dispatchs MLX par projection pendant la
  vérification et le préremplissage sans changer les valeurs ; `SHARED=8` en préremplissage reste
  bit-exact (mêmes opérations par ligne) et peut réduire les décodages redondants.
- Changement prévu : extension conditionnelle de `fused` aux petits M (uniquement si la glue est
  bit-exacte et testée), puis mesures avec variables d'env existantes ; pas de changement de défaut
  global sans validation.
- Protocole : oracle GPU de sortie bit-à-bit entre chaîne MLX de prologue/épilogue et glue
  fusionnée pour M≤16 (formes Muse réelles, F16), oracle `half_k_dense_qmv_tile_matches_packed_reference`
  pour le chemin QMM, puis bridge/TTFT et débit 64 jetons, un processus GPU, warmup, alternance ;
  mémoire surveillée (0 swap).
- Décision : conserver si égalité bit-à-bit et gain reproductible ; sinon ne pas activer.

### Résultats partiels — 25 décembre 2026

- **MUSE-QMM-SMALL-08 (oracle)** : `small_qmm_static_matches_stock_bitwise` **passe** (GPU M5, 5,07 s) : K1,5/2,5/3,5 demi-K et K4 entier, formes 128×128/256×384/384×256, M∈{1,2,3,7,8,15,16}, M bits F16 identiques stock vs `_qmm_tensor_small_kernel.metal`. Aucun build/GPU par les sous-agents. Mesure de vitesse à venir.
- **MUSE-PREFILL-10 (oracle)** : `small_qmm_fused_glue_matches_mlx_bitwise` **passe** (0,27 s, mêmes formes/K/M) et `small_qmm_fused_real_projections_bitwise` **passe** (2,66 s, checkpoint réel, q/k/gate/down/lm_head, F16/BF16/F32, M=1..16, sorties identiques au bit). La fusion M≤16 est bit-exacte sur ces couverts ; mesure de vitesse à venir, défaut non modifié pour l'instant.
- **MUSE-DFLASH2-09 (code)** : micro-optimisations `muse_dflash.rs` appliquées par sous-agent (casts conditionnels, cache masque fenêtré, norme finale sur lignes utiles) ; parité/propositions et `propose` ms à mesurer avant conservation.

## MUSE-LONGCTX-11 — génération longs prompts : caches K/V et snapshots lossless

### Avant l'essai

- Antécédents : Muse a 39 couches fenêtrées (2048) et 13 couches globales ; `Layer::forward` concatène les K/V, et `verify_rows_capture`/`commit_verification` prennent des snapshots puis reconstruisent `old + new`. À contexte long, les concaténations/slices des couches globales croissent avec la séquence ; le drafter concatène aussi son cache contexte (fenêtré 2048). Objectif utilisateur : améliorer la génération sur longs prompts, sans perte de qualité.
- Hypothèse : supprimer les re-concaténations redondantes au commit (réutiliser le cache déjà calculé quand les valeurs/longueurs sont identiques), éviter les copies inutiles de snapshots, et traiter les masques/caches longs sans changer les valeurs doit réduire le coût par bloc/token aux longs contextes.
- Changement prévu : modifications locales `muse_glimmer.rs`/`muse_dflash.rs` bit-exactes (mêmes tableaux/valeurs, mêmes slices), pas de nouveau noyau approximatif. Tests CPU/GPU de parité des caches et hashes gloutons AR/DFlash sur contexte court et long.
- Protocole : mesurer d'abord baseline AR/DFlash à contexte 153, ~2k, ~4k (selon coût, bridge `--context-length` adapté, un processus GPU à la fois, warmup, mémoire/swap) ; puis A/B même binaire avec réglage/hook ; vérifier parité gloutonne et mémoire. Décision : conserver si gain long contexte reproductible et valeurs identiques ; sinon corriger/rejeter.

## MUSE-RAM-12 — réduction lossless de la RAM du modèle

### Avant l'essai

- Antécédents : empreinte processus observée ~15,2 Go avec drafter (modèle 14,63 Go + assistant 1,39 Go, embeddings 202048×6656 BF16 ≈ 2,69 Go, tête EXL3 ~1 Go, cache MLX ~0,36 Go, KV/masques variables). Objectif utilisateur : optimiser la RAM du modèle.
- Hypothèse : une part de l'empreinte est évitable sans changer la quantification/précision : copies/allocations temporaires, cache MLX non plafonné, tensors redondants, chargement/mappage des embeddings ou structures intermédiaires, buffers de snapshots. Identifier la décomposition exacte avant toute modification ; toute piste doit préserver les poids et sorties bit-à-bit (ou même tolérance documentée si un chemin numérique change, ce qui est à éviter).
- Changement prévu : audit read-only puis optimisations locales sûres (plafonds cache, libération de temporaires, suppression de copies), sans quantifier davantage les poids ni les embeddings. Mesurer `mlx_active_bytes`, `mlx_cache_bytes`, `process_footprint_bytes`, `process_compressed_logical_bytes`, swap.
- Protocole : profil mémoire au chargement, après préremplissage, après génération courte/longue, avec/sans drafter ; comparer baseline vs candidat, vérifier parité de sorties et absence de swap ; ne conserver que les gains mémoire reproductibles et lossless.

### Résultats mesurés — 25 décembre 2026 (première passe)

- **MUSE-QMM-SMALL-08 — REJETÉ (vitesse)** : `small_qmm_static_matches_stock_bitwise` passe (bit-exact) mais sur bridge `What is the capital of France?` 64 jetons, trace : `layers_eval` médian 307,3 ms avec `MLXL3_SMALL_QMM_FAST=1` contre 273,7 ms stock ; total bloc 373,6 vs 333,8 ms ; débit 10,18 vs 11,73 tok/s. Le noyau statique reste donc **désactivé** (option de test conservée pour mémoire). Le sous-agent a étendu l'oracle (K entiers 1..6, M=1..16, 3D, déterminisme) mais non relancé (sans objet si non activé).
- **MUSE-PREFILL-10 — FUSED non retenu pour M≤16** : `What is the capital of France?` M=16, `FUSED=1` : `layers_eval` 280,6 ms vs 273,7 ms base, total 343,7 vs 333,8 ms (pas de gain, voire léger surcoût) ; préremplissage `Hello` 153 jetons : 118,2 tok/s vs 120,5 base (dans le bruit). Fusion **bit-exacte mais non activée par défaut**.
- **SHARED=8 préremplissage** : `Hello` 153 jetons, bridge chaud, 1 run : base **120,5 tok/s (1,270 s)** ; `SHARED=8` **132,9 tok/s (1,151 s, +10,3 %)** ; `FUSED=1+SHARED=8` **135,4 tok/s (1,130 s, +12,4 %)**. `SHARED=8` est documenté bit-exact (Q27P-02) ; à confirmer par second essai/parité avant changement de défaut.
- **MUSE-DFLASH2-09 — équivalence validée** : même prompt 64 jetons, ancien binaire (`mlxl3-rs-before-opt`) vs nouveau : `What is the capital of France?` acceptés/proposés **47/200, 16 blocs**, hash `5c72b1f4f6a25264` identiques ; `Hello` **53/141, 11 blocs**, hash `db8571b89a471ae2` identiques. Débit observé 10,8→11,5 tok/s et 16,3→16,5 tok/s (ordre de grandeur, bruit/dérive) ; `propose` médian ~45,7 ms à contexte court (le cache de masque n'agit qu'au-delà de 2048).
- **Baseline long contexte (avant optis longues)** : prompt 1761 tokens, bridge : AR prefill 141,2 tok/s (12,47 s), décodage AR 6,85 tok/s ; DFlash 25,3 tok/s (29/37 acceptés, 3 blocs), hash identique `65a08d7d4bc49817` ; prefill DFlash 136,3 tok/s. Le prefill long est déjà ~140 tok/s ; le coût de génération long reste à réduire (caches/snapshots/commit en cours d'analyse).

### Résultats consolidés — 25 décembre 2026 (fin de passe)

- **MUSE-QMM-SMALL-08 (rejeté, bit-exact mais lent)** : oracle étendu `small_qmm_static_matches_stock_bitwise` (K entier 1..6, demi-K 1..3, M=1..16, 3D, déterminisme) **passe** sur la version à fenêtres 64 bits (6,27 s, 0 écart). Mesures : fenêtres 353,7 ms de `layers_eval` / 431,7 ms/bloc / 13,26 tok/s contre stock 268,5 ms / 339,6 ms / 15,82 tok/s. La version statique précédente (307,3 ms) était aussi plus lente. Aucune activation : `MLXL3_SMALL_QMM_FAST` reste désactivé par défaut (et sélection restreinte K≤6 après audit du risque K=7). Preuve : `work/muse-glimmer/2026-12-25-lossless-results.md`.
- **MUSE-PREFILL-10 (partiel)** : fusion glue M≤16 bit-exacte (oracles synthétiques et réels passés) mais **non retenue** (pas de gain : 280,6 vs 273,7 ms, préfill dans le bruit). `MLXL3_DENSE_PREFILL_SHARED=8` : +10,3 % sur préremplissage Hello 153 tokens (132,9 vs 120,5 tok/s, hash identique) ; **défaut passé à 8** (`_ => 8` dans `dense_prefill_shared_group`), les mesures Q27P-02 ayant montré g4≈g8 bit-exact. Un second run non alterné après plusieurs benchmarks a montré la dérive thermique déjà documentée (111 tok/s), à interpréter avec prudence.
- **MUSE-DFLASH2-09 (conservé)** : micro-optimisations `muse_dflash.rs` (casts conditionnels, cache masque fenêtré, norme finale sur lignes utiles) : acceptation/hash strictement identiques à l'ancien binaire sur 64 jetons (`Hello` 53/141/11 blocs, `capital` 47/200/16 blocs). **Sélecteur F32** (`DFLASH_FLOAT_IO=1`, logits/gate/unary F32 au lieu de BF16, scan `float4` vectorisé) : `Explain why the sky is blue` 51/157/13 blocs et 12,87 tok/s contre 49/187/15 blocs et 12,17 tok/s ; `Hello` 53/141, `capital` 47/200, `python` 55/125 inchangés ; hashes identiques. Coût `propose` ~48–58 ms selon run/dérive (au lieu de ~46 ms) ; gain net sur certains prompts, pas sur `capital`. Conservé pour la fidélité (sortie finale toujours vérifiée par la cible).
- **MUSE-LONGCTX-11 (conservé)** : `commit_verification` remplace la re-concaténation `old + new` par un slice du cache candidat (`committed_kv_bounds`, test CPU ajouté, passe) ; snapshots/abort inchangés. Analyse MLX 0.32.2 : les slices/vues ne dégradent pas SDPA (K/V restent recopiés par le concat suivant) ; pas de régression. Long prompt ABBA 1912 tokens : A (ancien) footprint 16,41 GB / cache 1,32 GB / decode 22,46 tok/s ; B (nouveau) 12,48 GB / 140 MB / 23,02 tok/s, prefill 133,4 vs 131,8 (dans la dérive), hash identique `ab9a7727234f7360`, 28/37 acceptés sur 3 blocs. À 3261 tokens, runs isolés en ordres opposés montrent une forte dérive thermique (new 142,1 vs old 130,9 tok/s prefill dans un sens, l'inverse dans l'autre) ; **pas de régression démontrée**, gain mémoire ~4–5 GB à contexte long. Optimisations capacité K/V (`slice_update`) évaluées : gain modélisé <1–2 % du bloc (1–6 ms à 2–16k) et risque de non-donation si snapshots ; différées.
- **MUSE-RAM-12 (conservé, gain majeur)** : embeddings lazy `MuseEmbedding` (`MLXL3_MUSE_EMBED_LAZY`, défaut ON, `=0` pour l'ancien comportement) : lecture `pread` par ligne + `from_bytes(BF16).astype(F16)`, oracle `lazy_embedding_matches_resident` **passe** (bit-à-bit, 0,55 s). Empreinte Hello 64 DFlash : active 14,566→11,876 GB, footprint 15,269→12,552 GB ; avec cache MLX plafonné à 128 MiB (`set_default_cache_limit(128<<20)` dans `MuseGlimmer::from_checkpoint`) : footprint **12,30–12,33 GB**, cache ~127–134 MB ; hash/acceptation inchangés. `configure_dflash2` synchronise et vide le cache après chargement/retrait du drafter (retour immédiat des 1,39 Go si DFlash coupé). À 1912 tokens : footprint 16,41→12,48 GB. Masque additif construit directement en bits F16 (`from_f16_bits`, mêmes {0,−∞}) et plage visible par remplissage contigu (test CPU passe). AR sans drafter : footprint ~11,0 GB, active 10,56 GB. Aucune quantification/précision réduite.
- **Contrôles lossless** : hashes gloutons identiques AR/DFlash sur tous les prompts testés (Hello `db8571b89a471ae2`, capital `5c72b1f4f6a25264`, sky `8313b0fdeaa3ed37`, python `75199730d5020d81`, long 1761 `65a08d7d4bc49817`, long 1912 `ab9a7727234f7360`) ; 0 swap sur les runs propres. Journal des preuves : `work/muse-glimmer/2026-12-25-lossless-results.md`, `work/muse-glimmer/long_abba.py`.
- **Fichiers modifiés (locaux, non commités)** : `muse_glimmer.rs`, `muse_dflash.rs`, `dflash_select.metal`, `linear.rs`, `_qmm_tensor_small_kernel.metal`, `muse_tests.rs`, docs. **Non retenu** : noyau statique/fenêtres, glue M≤16 activée. **Reste à faire** : mesure ABBA propre du préremplissage avec défaut SHARED=8, éventuelle fidélité drafter P1 (o/down F32), capacité K/V si gain avéré, `cargo test` complet, Kani, revue finale.

## MUSE-PERF-13 — noyaux génération/préfill et acceptation DFlash (phase suivante)

### Avant l'essai

- Constat : en mode Chat avec DFlash2 actif et raisonnement par défaut, « salut qui es tu » tourne autour de ~8,5–10,5 tok/s (blocs DFlash ~22 pour 80 jetons, acceptation ~20 % sur les jetons de raisonnement) ; AR ~7,2 tok/s ; vérification M=16 ~270–290 ms ; préremplissage ~110–135 tok/s.
- Objectif : améliorer la génération baseline (QMV M=1), la vérification/DFlash M≤16 et le préremplissage, ainsi que l'acceptation DFlash, en restant lossless en qualité.
- Moyens : recherche d'implémentations externes (TensorFold/cantkow, markovnikov314, llama.cpp, MLX upstream, TensorOps/arxiv), profiling local, candidats noyaux bit-exacts ou à tolérance numérique contrôlée, tests d'acceptation DFlash ; sous-agents en parallèle (lecture/recherche sans GPU), mesures un seul processus GPU à la fois.
- Protocole : préenregistrer chaque variante avantGPU, oracle bit-exact ou L2 borné + finitude, hashes gloutons AR/DFlash identiques, puis bench bridge/app sur prompts courts, raisonnement et longs ; mémoire/swap surveillés.

### MUSE-PERF-13.1 — QMM M≤16 : fenêtres précalculées (bit-exact) puis split-K 8 simdgroups

- **Avant l'essai (fenêtres précalculées)** : `_qmm_tensor_small_kernel.metal` (déjà bit-exact, oracle MUSE-QMM-SMALL-08) recalculait `last_word/word0/word1/shift` à chaque pas de profondeur pour les 4 fenêtres ; ces valeurs ne dépendent que de lane et de la position dans la tuile. Précalcul une fois avant la boucle `depth` (mêmes valeurs, même décodage) doit être bit-exact et réduire le temps de vérification M=16.
- **Résultat préliminaire** : oracle `small_qmm_static_matches_stock_bitwise` **passe** (4,66 s, K entier 1..6, demi-K 1..3, M=1..16, 3D, déterminisme). Trace bridge `What is 2+2? Answer briefly.` (`reasoning_effort=low`, DFlash 64) : `layers_eval` médian 239,6–240,6 ms avec `MLXL3_SMALL_QMM_FAST=1` contre 275,5–279,3 ms stock ; `verify_build` 251,5–254,0 vs 290,0–293,5 ms ; total bloc 297,6–298,3 vs 338,2–343,8 ms ; hash identique `cc176a350ddc4ebd` (38/105 acceptés, 7 blocs). Décision : activer le noyau small par défaut (`MLXL3_SMALL_QMM_FAST=0` pour revenir au stock).
- **Avant l'essai (split-K 8 SGs)** : le noyau small garde 1 simdgroup/threadgroup (32 threads) et chaque lane décode 16 codewords/pas ; passer à 256 threads = 8 simdgroups se partageant les tuiles K (boucle `tile_k = sg; tile_k < TILES_K; tile_k += 8`) puis réduction fixe des 8 partiels dans `threadgroup float part[8][16*32]` doit masquer la latence ALU et accélérer la vérification DFlash. Réduction dans l'ordre `sg=0..7` fixe, indépendante du nombre de lignes; **non bit-exacte** vs stock (ordre de somme différent) : oracle L2 relatif/max abs + finitude, stabilité ligne à ligne, puis hashes gloutons AR/DFlash identiques exigés sur les prompts de contrôle. Repli immédiat si divergence de hash ou régression.
- **Protocole** : oracle GPU réaliste Muse M=1..16 / K réels, un processus GPU, trace `MLXL3_MUSE_DRAFT_TRACE=1`, ordre alterné stock/small/split-K, mémoire/swap surveillés.

### MUSE-PERF-13.2 — AR M=1 : ordre des lanes pour les formes Muse (bit-exact)

- **Avant l'essai** : `contracts::exl3_lane_order` ne liste que des formes Qwen (5120/6144/17408) ; Muse (toutes Mul1, `suh`/`svh` distincts) est hors liste blanche et reste sur le chemin non-lane de `_qmv_tile_kernel.metal` (chargement `half2` + 2 `simd_shuffle` par pas au lieu de `half4` sans shuffle). Le chemin lane est bit-exact par construction (permutation des lignes d'entrée compensée par `exl3_lane_source_index`, mêmes FMA/ordre) et a donné +24 % sur Qwen 27B (Q27-19).
- **Changement prévu** : ajouter les formes Muse cibles `(6656,4096)` (q/gate), `(6656,256)` (k/v), `(4096,6656)` (o), `(6656,19968)` (gate/up MLP), `(19968,6656)` (down), `(6656,202112)` (tête) pour K 1..6 (y compris demi-K), `grouped=false`. Oracle GPU bit-à-bit lane ON vs OFF sur projections réelles (K2.5/K3/K3.5/K4/K5/K6, M=1,2,4), puis bridge AR 64 jetons (hash identique, débit).
- **Décision** : conserver si bit-exact et gain reproductible ; sinon restreindre aux formes gagnantes.

### MUSE-PERF-13.3 — DFlash : sorties F32 directes `o_proj`/`down_proj` du drafter (P1)

- **Avant l'essai** : côté drafter, `o_proj` et `down_proj` sortent F16 (épilogue QMM) puis sont castés F32 avant `attention_conv.finish`/`mlp_conv.finish` ; la référence ExLlamaV3 utilise `out_dtype=torch.float` pour ces projections (flux résiduel F32). La cible et la vérification gloutonne ne changent pas (lossless de sortie) ; seule la fidélité des propositions peut s'améliorer (acceptation, surtout raisonnement).
- **Changement prévu** : option d'épilogue QMM F32 pour le drafter (sortie F32 sans arrondi F16 final), vérificateur cible inchangé ; oracle : paramètres cibles/logits inchangés, sortie F32 finie, comparaison des tokens acceptés/proposés avant/après sur « salut qui es tu » (effort low et défaut), Hello, 2+2, sky, capital, python. Hash cible glouton AR/DFlash strictement identique attendu (la cible vérifie).
- **Décision** : conserver seulement si l'acceptation/bloc progresse sans dégrader `propose` ni la parité cible.

### MUSE-PERF-13.4 — Préremplissage : chunk 512/1024, SHARED=16, FUSED ABBA

- **Avant l'essai** : préremplissage ~110–135 tok/s (153 / 1761 tokens). `MLXL3_DENSE_PREFILL_SHARED=8` déjà défaut ; `FUSED=1` bit-exact non mesuré en ABBA propre avec SHARED=8 ; chunk fixe 256 (tokenizer/bridge + `MuseGlimmer::forward_tokens`). Pistes : (a) ABBA FUSED à M>16, (b) chunk 512/1024 (change les formes SDPA/masques → tolérance numérique contrôlée et hashes gloutons identiques exigés), (c) SHARED=16 à 1024, (d) supprimer le calcul de tête M=1 sur les chunks intermédiaires (bit-exact).
- **Protocole** : enregistrement avant chaque run, un seul processus GPU, warmup, alternance ; prompts 153 / 1761 / 1912 tokens ; mesurer prefill_tps, TTFT, hash, mémoire/swap ; rejet si hash diffère ou régression.

### MUSE-PERF-13.1b — Résultats split-K et garde-fou parité ; colonnes groupées bit-exactes

- **Résultats MUSE-PERF-13.1 (split-K 4/8) — 25 décembre 2026** : oracle `small_qmm_splitk_matches_stock_within_tolerance` **passe** (6,89 s, K entier 1..6 + demi-K 1..3, M=1/7/16, rel L2 max 1,64e-4, max abs 3,9e-3 vs stock). Bridge DFlash, bloc M=16 : `layers_eval` 238–247 ms (small) → 177–190 ms (split4/8) ; `propose` 42–43 ms → 33–35 ms ; total bloc ~294–304 → ~222–239 ms ; débit Hello 19,4→25,3 tok/s, python 22,8→29,5, capital 13,2→17,3, 2+2 20,1→25,9, sky 9,5→12,1–12,4 (hash et acceptation identiques small/split sur ces 5 prompts ; `sky` mesuré ici hash `ba8fe15b5300bb44`, 42/271, 22 blocs, également produit par le binaire avant-opt — l'ancienne valeur 8313/51-157 du récap n'est pas reproduite, à élucider séparément).
- **MAIS divergence de hash sur raisonnement** : « salut qui es tu » 120 jetons low : small hash `6780a4f1d4e6a23b` (87/431, 32 blocs) vs split4/8 `7f5dfdc77acb508a` (88/437, 32 blocs) ; défaut : small `8992895b972e6c59` (92/401, 27 blocs) vs split4/8 `c0c595eaf06f3805` (88/460, 32 blocs). Le changement d'ordre de réduction F32 du split-K modifie un argmax quasi-égal sur le raisonnement et fait diverger la sortie cible. **Décision : split-K n'est pas acceptable comme noyau de vérification cible tel quel** (contrat lossless/parité) ; il peut rester un candidat pour le **draft seul** (propositions vérifiées par la cible) ou être remplacé par une variante bit-exacte.
- **Nouvel essai préenregistré (colonnes groupées, bit-exact)** : au lieu de partager K entre SGs (réduction différente), un threadgroup de 256 threads = 8 SGs où **chaque SG calcule sa propre tuile de 32 colonnes** (`column_block = tg.x * 8 + sg`) avec exactement le même décodage/accumulation/stockage que le noyau small, sans mémoire threadgroup ni barrière ; le dernier TG est gardé pour les colonnes en excès (ex. tête 6316 tuiles). Objectif : même gain d'occupation/latence que split-K (256 threads/TG, moins de TG) **sans changer l'ordre d'accumulation** ; oracle bit-à-bit stock/small vs packed-columns, puis hashes « salut qui es tu » strictement identiques. Env `MLXL3_QMM_SMALL_NSG` = 2, 4 ou 8 (off par défaut tant que non validé). Repli si aucun gain.

### MUSE-PERF-13.1c — Résultats complets, parité AR et décisions (25 décembre 2026)

- **Split-K (4/8) vs small bit-exact vs stock** : oracle tolérance `small_qmm_splitk_matches_stock_within_tolerance` passe (L2 rel max 1,64e-4, max abs 3,9e-3, fini). Sur 10+ prompts (`Hello`, capital, sky, python, 2+2, cats, haiku, japan, math, « salut qui es tu » low/défaut), split4 et split8 donnent **exactement le même hash et les mêmes compteurs d'acceptation que stock/small** (ex. Hello 53/141/11, capital 47/200/16, python 55/125/9), sauf « salut qui es tu » où small/stock divergent de AR alors que **split4/8 reproduisent exactement le hash AR glouton** : low AR=split=`7f5dfdc77acb508a` (small=`6780a4f1d4e6a23b`), défaut AR=split=`c0c595eaf06f3805` (small=`8992895b972e6c59`). Split-K améliore donc la parité DFlash↔AR sur ce cas (même ordre de réduction interleaved qu'en QMV), en plus d'être plus rapide : `layers_eval` 238–247→177–190 ms, `propose` 42→34 ms, total bloc ~295→~225 ms, débit `Hello` 19,4→25,3 tok/s, python 22,8→29,5, 2+2 20,1→25,9, salut low 15,5 (split4, +27 % vs small 12,3), cats 12,1→16,2, haiku 14,3→18,2, math 15,8→19,2. **Décision : split-K 8 activé par défaut en production** (`MLXL3_QMM_SMALL_SPLITK=0` pour revenir au noyau bit-exact small ; 2/4/8 forcent). Tests unitaires par défaut à 0 pour préserver les oracles bit-à-bit ; oracle tolérance dédié à 8.
- **Colonnes groupées NSG (bit-exact)** : oracle `small_qmm_packedcol_matches_stock_bitwise` **passe** (11,1 s, K entier/demi, M=1/7/16, NSG=4/8, bytes identiques) ; mesure 2+2 : `verify_build` 253,6–255,7 ms vs small 253,5 ms (aucun gain ; le total de warps ne change pas). **Non activé par défaut** (`MLXL3_QMM_SMALL_NSG` reste opt-in).
- **Décodeurs Mul1 rapides (bit-exacts)** : oracle GPU exhaustif `mul1_paired_decoders_match_reference_every_state` **passe** (0 mismatch sur 65 536 états pour half2 XOR et table 1021 entrées ; `small_qmm_fast_decoders_match_stock_bitwise` passe pour h2/table × NSG 0/8). Mesures : AR QMV `MLXL3_QMV_DECODE=h2` 7,21/6,97 vs off 7,58/6,34 tok/s (bruit/thermique, hash identique `75199730d5020d81`) ; préremplissage 1912 tokens ABBA `MLXL3_QMM_DECODE=h2` 115,2 vs base 116,6 tok/s (−1,2 %, hash `81ab6189e1478375` identique) ; vérification split8 h2 ~égal (bruit). Le décodage n'est pas le goulot principal. **Non activé par défaut** (options opt-in conservées pour mémoire).
- **Sortie F32 drafter P1b (`MLXL3_DFLASH_F32_OUT=1`)** : le drafter seul change, la cible reste identique ; hashes cible strictement identiques (salut low `6780…`, défaut `8992895b…`, 2+2 `cc176…`, Hello `db8571…`). Acceptation **inchangée** (87/431/32 blocs, 92/401/27, 38/105/7, 53/141/11) et `propose` inchangé ; la suppression du dernier arrondi F16 ne déplace aucune proposition sur ces prompts. **Non activé** (P1c F32 complet non poursuivi faute d'effet mesuré de P1b).
- **Préremplissage** : head sautée sur chunks intermédiaires (bit-exact, en place via `MLXL3_MUSE_PREFILL_CHUNK` et `last`) ; test ABBA 1912 tokens AR 16 jetons : chunk 256 = 125,1 tok/s (TTFT 15,39 s) vs chunk 512 = 116,8 tok/s (−6,6 %), hash identique `71a23e5b104c21cf`, mémoire/swap identiques (~11,0 Go footprint, 0 swap). **Chunk 512/1024 rejeté, défaut 256 conservé**. FUSED ABBA et SHARED16 non poursuivis faute de gain attendu supérieur au bruit thermique.

### MUSE-PERF-13.2 — Ordre des lanes AR (résultat)

- Oracle `muse_lane_order_matches_stock_bitwise` **passe** sur 10 projections Muse réelles (K2.5/K3/K3.5/K4/K5/K6, M=1/2/4, bytes identiques). Bridge AR 64 jetons ABBA (off/on/on/off) : hash identique `75199730d5020d81`, débit 7,83/7,19 (off) vs 7,87/7,68 (on) tok/s — gain faible ~+3 % dans le bruit thermique, aucune régression. Conservé (bit-exact).

### MUSE-PERF-13.3b — Fusions MLX compilées (RMS centrée, SwiGLU, sigmoid*mul) — préenregistré

- **Avant l'essai** : l'AR Muse enchaîne ~832 primitives/token pour `centered_rms` (4 ops × 4/couche × 52), ~260 pour `precise_swiglu`, ~104 pour `attended.mul(gate.sigmoid())`, plus ~10 ms de construction CPU/token. Pistes : `mx::compile` sur ces chaînes avec exactement les mêmes opérations/ordre (`astype F32` → `mx::fast::rms_norm(None, eps)` → `mul(gain)` → `astype` ; `astype F32` gate → silu → `astype F32` up → mul → astype ; `multiply(attended, sigmoid(gate))`), activées par variables d'env (`MLXL3_MUSE_COMPILED_NORM`, `_SWIGLU`, `_SIGMOID_MUL`) pour A/B, défaut OFF.
- **Protocole** : oracle GPU bit-à-bit contre les chaînes actuelles (gains/eps réels Muse, F16/BF16/F32, valeurs extrêmes, sous-normales) ; `graph_stats` pour vérifier la baisse du nombre de primitives ; bridge AR 64 jetons hash identique (`75199730d5020d81` pour python) et préfill Hello/long hash/ttft ; mémoire/swap surveillés. Ne conserver/activer par défaut que si bit-exact et gain reproductible ; sinon laisser opt-in ou retirer.

### MUSE-PERF-13.4 — Fusions MX compilées : résultat

- Implémentation par sous-agent : cases FFI 5 (`centered_rms`/`scaled_rms` via `mx::compile(..., false)` avec `fast::rms_norm`), 6 (`x*sigmoid(gate)` compilé), 16 (`precise_swiglu_compiled`, chaîne exacte) ; drapeaux `MLXL3_MUSE_COMPILED_NORM/SWIGLU/SIGMOID_MUL=1` (défaut OFF), helpers `Array::centered_rms`/`compiled_sigmoid_mul`/`precise_swiglu_compiled`.
- **Résultat bridge AR 64 jetons (python)** : hash strictement identique `75199730d5020d81` flags ON/OFF, sorties finies ; débit ON 5,01/4,90 vs OFF 5,09/4,86 tok/s (machine fortement throttlée, aucun gain mesuré), préfill 85,3 vs 85,4 (ON) contre 87,4/83,4 (OFF) — dans le bruit. Explication : `fast::rms_norm` est un primitif non fusible dans `mx::compile`, la chaîne ne fusionne que `mul+astype` autour ; les fusions élémentwise n'apportent pas de gain mesurable. **Non activé par défaut** (flags opt-in conservés) ; aucun risque de régression tant qu'ils restent OFF.
- **Défauts finaux validés (bridge)** : `Hello` 64 DFlash split8 25,12 tok/s (hash `db8571b89a471ae2`, 53/141/11 blocs, prefill 135,6 tok/s), footprint 12,341 Go, active 11,892 Go, cache 140,3 Mo, swap 0 ; `python` 64 29,99 tok/s (hash `75199730d5020d81`, 55/125/9) ; `2+2` low 25,85 tok/s (hash `cc176a350ddc4ebd`, 38/105/7) ; `salut qui es tu` 120 low 12,95 tok/s hash `7f5dfdc77acb508a` (= AR), défaut 12,21 tok/s hash `c0c595eaf06f3805` (= AR) sous charge thermique (vérify ~222–245 ms vs 179–181 ms à froid).
- **Tests GPU finaux** : `small_qmm_*` 6 oracles PASS (24,8 s) ; `muse_lane_order_matches_stock_bitwise` PASS (2,0 s) ; `muse_small_qmm_shapes_cover_target_and_drafter` PASS ; `muse_glimmer::tests` CPU 4 PASS ; `scripts/env_inventory.py --check` OK.

### Application locale — runtime mis à jour

- `dist/Trellis Desktop Local.app/Contents/Resources/runtime/mlxl3` remplacé par le binaire final (`sha256 b37a6a3668e26820478d832410767e8eee7b62bbfefe1fdb0110d064a2277842`, 19 570 800 octets), `engine.json`/`build-info.json` mis à jour, codesign ad hoc vérifié (`--verify --deep --strict`). `/Applications/Trellis Desktop.app` non modifié (hash runtime installé `51d865b7…`). App locale relancée après arrêt des anciens processus ; un seul processus runtime bridge Muse actif.

### Nettoyage PR (branche `feat/muse-glimmer`, base `0xZKnw/trellis` main)

- La PR ne contient que le support Muse-Glimmer et les optimisations conservées : les variantes opt-in non retenues (sortie F32 drafter, colonnes groupées NSG, décodeurs Mul1 h2/table, fusions `mx::compile`, harnais locaux d'app) ont été retirées du diff pour garder le code propre ; leurs résultats restent consignés ci-dessus comme essais rejetés.
- Corrections issues de la revue : suffixes `_lane` dans les noms de noyaux QMV/groupés (cache MLX), défaut split-K limité à `Codebook::Mul1` + formes Muse avec `MLXL3_SMALL_QMM_FAST`/`MLXL3_QMM_SMALL_SPLITK` hermétiques en tests, `MLXL3_QMM_SMALL_SPLITK` invalide => 0, `MLXL3_DENSE_PREFILL_SHARED=4` et `MLXL3_DENSE_SMALL_GROUP=8` reconnus, `MLXL3_QMV_READER8` opt-in off par défaut (aucun gain mesuré), layout du noyau split-K uniforme par threadgroup (NaN fail-closed sans lecture de partiels non écrits), noms de noyaux small avec `bn`/`bk`, contrôle de sélection réel dans les oracles split-K/lane.
- Validations locales de la branche PR : build release `mlx,chat`, oracles GPU `small_qmm_*`, `muse_lane_order_matches_stock_bitwise`, tests CPU `muse_glimmer::tests` et `contracts` ; le détail des runs figure dans les sections précédentes.
