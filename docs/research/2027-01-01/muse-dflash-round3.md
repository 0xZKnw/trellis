# Muse DFlash2 — round 3 : pistes lossless issues de l’état de l’art Metal/EXL3

Base : branche `perf/muse-dflash-priority2` au commit `8e23c89e` (PR #336
ouverte, CI verte), Blood 0.0.24, M5 24 Gio, macOS 27.4, secteur AC.
Contrainte commune : **strictement lossless** — mêmes décisions de la cible,
mêmes scores/tirages/RNG/KV/continuations à l’AR pour les tests existants,
mêmes SHA de logits CLI 523 ; toute variante non concluante est abandonnée
sans PR. Un seul processus GPU lourd à la fois ; les sous-agents préparent le
code et les probes, le parent sérialise les mesures GPU.

## MDF3-1 — `muse_split` : poids décodés dans un cooperative tensor (sans mémoire threadgroup)

**Question.** Dans `muse_split` (≈90 % du bloc glouton), les poids Mul1 sont
décodés dans `buf`, un tableau half threadgroup de 1024 éléments par groupe
SIMD, puis relus par TensorOps après deux `simdgroup_barrier` par paire de
tuiles. Metal 4 / WWDC26 « Optimize custom machine learning operations with
Metal tensors » (session 330) documente `get_right_input_cooperative_tensor`
pour alimenter `matmul2d` directement depuis les registres, sans aller-retour
mémoire threadgroup ; `muse_small` utilise déjà cette voie, `muse_split` non.

- Hypothèse : pour le descripteur `matmul2d_descriptor(16, 32, 32, …)` (BK=32)
  utilisé par `muse_split`, écrire les 1024 poids décodés dans le cooperative
  tensor droit (`get_right_input_cooperative_tensor<half, half, float>()` ou
  équivalent compatible) et appeler `op.run(left, right, acc)` **sans changer**
  le descripteur, l’ordre des `op.run`, ni les valeurs half produites, doit
  supprimer les écritures threadgroup, les barrières et une partie des
  lectures, tout en conservant le bit-à-bit.
- À vérifier : capacité/layout exact du cooperative tensor pour BK=32 (ou
  impossibilité : dans ce cas noter l’API/erreur et ne pas modifier le
  descripteur) ; fallback threadgroup si le layout n’est pas compatible ; ne pas
  toucher à l’ordre des huit accumulations ni aux réductions.
- Validation : oracle Metal par élément `muse_qmm_tests` (`TB_MUSE_QMM_METAL=1`,
  9 taux, formes réelles, mutations), `muse_sample_tests`, CLI 523, CBMC
  `verify_muse_qmm.sh` si les expressions changent.
- Mesure : probe Swift/Metal ABBA `.bench/probe/pair` avant/après sur les 7
  formes réelles, puis paires AB/BA gluantes/sampled si gain reproductible.
### Résultats — 2027-01-01

- **Retenu (gain noyau et modèle établis).** `muse_split` décode les deux
  tuiles K16 dans le cooperative tensor droit (`get_right_input_cooperative_tensor`,
  capacité 32 vérifiée) avec le même descripteur `(16,32,32)`, le même ordre
  `op.run` et la même réduction des 8 splits ; plus de `buf`, plus de
  `simdgroup_barrier`. Un contrôle de layout déroulé choisit le chemin rapide
  et garde un fallback par coordonnées publiques (`muse_at`/`muse_address`).
  La première version à boucle de layout dynamique était plus lente
  (`A/B=0,976`) ; la vérification dépliée + fallback hors boucle donne le gain
  complet. Probe ABBA 7 formes réelles : médiane **A/B=1,0771**
  (min 1,0182, max 1,1294) ; avec 4 formes rate 7/10 : 1,0447. Parité
  bit-à-bit 0 écart sur 11 formes ; `muse_qmm_tests` 4/4 ; CBMC `verify_muse_qmm`
  0/278 échec, 12/12 couvertures. Mesures batterie (pas AC) ; validé ensuite
  en modèle fusionné : **glouton largeur 15 +6,2 % de débit** (voir bilan
  fusionné ci-dessous). Logs : `mdf3-1-*.txt` et JSON `r3-*.jsonl`.


## MDF3-2 — Partage des mots treillis entre voies (staging partagé/shuffles) dans le chemin échantillonné

**Question.** Le chemin échantillonné exact (`qmm_coal_fast`/`qmm8c`/
`qmv_coal16` et `MoeProjectionBatch`/`moe_qmv_mul1_batch_tile`) charge chacun
des mots 32 bits du treillis depuis la mémoire globale : 32 voies demandent
4 mots par tuile K16 pour `qmm_coal_fast` alors que la tuile n’a que
`4*rate` mots uniques (20–32), et chaque voie de `moe_qmv_mul1_batch_tile`
charge `p0,p1,p2` alors que la tuile en compte `8*K`. ExLlamaV3
(`exl3_gemv_kernel.cuh`) et les retours d’expérience CUDA/EXL3 décrivent deux
variantes : staging des mots en mémoire partagée (`SMEM_STAGE`) ou résolution
par `simd_shuffle` entre voies. MDF2-1a (cache local par voie) a échoué, mais
le partage **entre voies** est une piste distincte non testée.

- Hypothèse : charger chaque mot unique une seule fois par groupe SIMD (via
  lane shuffles ou staging partagé), puis reconstruire les paires 64 bits et
  appliquer exactement les mêmes `mul1_lookup_pair`/`moe_mul1_pair_half2`,
  sans changer les sommes, les arrondis ni l’ordre d’accumulation. Conserver
  les mêmes sorties bit à bit pour `TB_MUL1_PARITY=1` (24 combinaisons) et
  `muse_sample_tests`.
- Variantes à comparer dans un probe avant intégration : staging shared avec
  barrière(s) par tuile, shuffles sans barrière, éventuellement préchargement
  logiciel de la tuile suivante (prefetch ring) si les LDG restent dominants.
- Portée : `engine/patches/exl3/kernels.blood` et
  `engine/src/shared/nano_projection_batch.blood` uniquement ; aucun
  changement du format de poids ni des résultats numériques.
- Mesure : probe Metal/Swift des noyaux isolés puis paires AB/BA largeur 7/15
  échantillonnées en AC ; rejet si plus lent.
### Résultats — 2027-01-01

- **Rejeté, non intégré.** La preuve Python exhaustive (provenance symbolique
  des bits) et le probe de parité confirment l’exactitude bit-à-bit de
  `stage_window`/`moe_fast_weights_stage` et des variantes shuffles, mais le
  probe Metal donne des rapports `base/stage` de 0,89 à 0,97 sur tous les
  noyaux (`coal_qmm8` 0,93–0,96, `coal_qmm16` 0,93–0,98, `moe_k3` 0,94–0,95,
  `moe_k5` 0,89–0,96) et les shuffles sont encore plus lents (0,63–0,97,
  cohérent avec le retour warpGrid sur le plafond des shuffles). Les barrières
  et accès threadgroup ajoutés coûtent plus que les LDG économisés, les
  lectures redondantes étant déjà servies par le cache. Aucun changement
  conservé ; commit de travail `97ef5511` non repris. Logs
  `mdf3-2-parity.txt` et `mdf3-2-probe-all.txt`.


## MDF3-3 — Attention GQA du draft (`md_attention`) et audit des noyaux draft

**Question.** `MDF2-3` a montré qu’un groupement de 4 têtes de requête par
threadgroup dans `muse_attention` réduit les lectures KV et accélère le noyau
cible (×1,10–1,35) à sorties bit-à-bit identiques. Le draft `md_attention`
fait encore une tête par threadgroup (`g.x = 0..31`, `head=(g.x/4)*32`) alors
que quatre têtes de requête partagent la même tête KV ; sa fenêtre est de
2048 positions et le draft comporte 5 couches. `md_dense` (9,5 ms sur 2 blocs
restants dans le profil antérieur) utilise encore `simdgroup_matrix` et charge
la même entrée pour chaque tuile de 8 colonnes.

- Hypothèse 1 : regrouper 4 têtes de requête par threadgroup dans
  `md_attention` (`8 × MD_BLOCK` au lieu de `32 × MD_BLOCK`), charger K/V une
  fois par position, conserver exactement la boucle `t=sg; t+=8`, la mise à
  jour online `next=max(peak,score)`, la fusion `sg=0..7` et l’arrondi
  `float4(half4(result/sum))` par tête.
- Hypothèse 2 (audit séparé, à ne retenir que si bit-à-bit et gain clair) :
  réemploi de la ligne masque/embed, réduction des conversions `md_embed`,
  ou fusion de `md_norm`/`md_conv` sans changer les arrondis ; ne pas
  modifier `md_top`/`md_edges`/`md_pick` sans oracle.
- Validation : oracle Metal bit-à-bit ancien/nouveau pour `md_attention` dans
  `muse_draft_gpu_tests.blood`, tests composants draft, `muse_sample_tests`,
  CLI 523 inchangé, CBMC `verify_muse_draft.sh` si expressions modifiées.
- Mesure : probe/Swift ou profil d’étapes draft avant/après, puis paires
  AB/BA AC si gain reproductible ; le gain vitesse n’est pas présumé acquis
  (noyau court).
### Résultats — 2027-01-01

- **Retenu (parité bit-à-bit, gain vitesse non isolé).** `md_attention`
  regroupe 4 têtes de requête par threadgroup (`8 × MD_BLOCK`), avec K/V
  chargés une fois par position et mise à jour online/arrondi par tête
  strictement conservés ; oracle Metal bit-à-bit ajouté (6 positions, toutes
  lignes/têtes) dans `muse_draft_gpu_tests.blood`. Composants 26/26 dans le
  worktree puis 27/27 fusionné ; `muse_sample_tests` 1/1 avec tirages/KV
  identiques ; CLI 523 identique ; preuve `verify_muse_draft.sh` OK. Le draft
  `md_attention` ne pesait que ~3,7 ms sur 2 blocs dans le profil antérieur :
  pas de gain modèle isolé revendiqué (`md_dense` et les autres noyaux draft
  laissés tels quels après audit). Commit intégré : `603631ec`. Logs
  `mdf3-3-*.txt`.


## MDF3-4 — Protocole de vérification : suppression des attentes redondantes et largeur adaptative

**Question.** Le protocole DFlash2 de Muse enchaîne `append` (draft) et
vérification cible avec des command buffers et des `cb.wait()` intermédiaires ;
des pistes d’amont (onnxruntime-genai #3110 : adaptive widths 7/15,
max_verify_rows ; nefon #109 : budgets adaptatifs) suggèrent aussi d’ajuster
la largeur selon le budget/la charge. Peut-on réduire les attentes CPU/GPU
redondantes et/ou choisir une largeur adaptative **sans changer les jetons
finaux, les tirages, le RNG ni les décisions de la cible** ?

- Hypothèse 1 : fusionner l’attente d’`append` avec la première commande de
  vérification suivante, ou fusionner append + proposition/vérification dans
  un même command buffer quand les dépendances de buffers le permettent ;
  conserver les barrières mémoire exactes et les signatures de sortie.
- Hypothèse 2 : auditer `muse_proposal_count`/`active_width` et les largeurs
  fixes 7/15 sur les cas réels ; n’implémenter une règle adaptative que si
  les tests `muse_sample_tests` (largeurs 1/3/7/15, RNG/KV/continuations
  bit-à-bit AR) restent exacts et si les mesures paires montrent un gain.
  Ne pas changer la loi de tirage pour gagner en acceptation.
- Validation : `muse_sample_tests`, `muse_ring_tests`, `muse_draft_tests`,
  tests d’intégration/bridge, CLI 523, profils de commandes (attentes/temps
  CPU) et paires AB/BA AC ; pas de modification de quantification.
### Résultats — 2027-01-01

- **Retenu (suppression d’attente sûre et testée ; gain isolé non mesuré).**
  `pending_append` reporte l’attente de l’append brouillon au prochain
  `propose`/`chunk`/`prefill_vision`/`reset`/`close` ; ordre GPU et barrières
  inchangés. Tests `muse_sample_tests` (largeurs 1/3/7/15 + anneau),
  `muse_speculation_tests`, `muse_ring_tests`, `muse_draft_tests`,
  `muse_integration_tests`, `muse_probe_tests` : 23/23 dans le worktree,
  12/12 fusionnés ; `verify_muse_votes.sh` CBMC OK 32/32 couvertures,
  `verify_muse_draft` et `verify_muse_ring` OK. La largeur adaptative est
  écartée pour cette passe (analyse : coût dominé par le plan padded=16
  identique en largeurs 7 et 15, pas de données de politique). Commit intégré :
  `de40783d`. Logs `mdf3-4-tests.txt`, `r3-verify-votes.txt`.


## MDF3-5 — Plan M=8 pour `MuseQmm` quand `count <= 8` (vérification largeur 7, draft lm_head/append)

**Question.** `muse_qmm_plan` arrondit tout `count <= 16` à `padded=16`, `bm=16`.
Or la vérification DFlash2 de largeur 7 a `count = 8` (ancre + 7 propositions),
le `lm_head` du draft est appelé avec `count = width = 7`, et `append` reçoit
souvent `retained <= 8` ; toutes ces projections TensorOps calculent donc
16 lignes (deux fois le travail utile) via `muse_split` BM=16. Metal 4
accepte les descripteurs `matmul2d_descriptor(8, 32, …)` (fixtures et
kernels NAX utilisent BM=8) et les retours d'expérience EXL3/NAX
mentionnent un chemin `M=8` demi-M sans code mort.

- Hypothèse : ajouter un plan `padded=8, bm=8` pour `count <= 8`, avec des
  noyaux `muse_qmm_split8_m8` (descripteur BM=8, BN=32, BK=32, même boucle,
  mêmes mots/décodages/ordre d'accumulation et même réduction des 8 splits)
  et `muse_qmm_small8` (BM=8, SK=1) ; réutiliser les buffers de scratch
  `tmp_in`/`tmp_out` de 16 lignes sans changer leur taille ; adapter les
  indices de pipelines et la sélection de plan. Conserver strictement les
  mêmes valeurs half/FP32 par ligne que BM=16 (oracle bit-à-bit M8 vs M16
  sur lignes 0..7, tous taux/formes, y compris zéros/padding).
- Validation : `muse_qmm_tests` avec oracle M8/M16 bit-à-bit,
  `TB_MUL1_PARITY=1`, `muse_sample_tests`, CLI 523, CBMC
  `verify_muse_qmm.sh` adapté ; mesure du nombre de lignes/partials et probe
  Swift/Metal puis paires AB/BA (échantillonné largeur 7, glouton largeur 7
  et 15, draft seules) en AC.
### Résultats — 2027-01-01

- **Retenu (parité validée, gain modèle non isolé).** Plan `padded=8, bm=8`
  pour `count <= 8` avec `muse_qmm_split8_m8`/`muse_qmm_small8`, coopération
  avec MDF3-1 (`template<uint BM> muse_split<8/16>`, même cooperative tensor,
  stride partiel 512 floats) et oracle Metal bit-à-bit M8/BM16 avec lignes
  8..15 empoisonnées. `muse_qmm_tests` 5/5 (oracle M8 inclus), CBMC
  `verify_muse_qmm` 0 échec et 13/13 couvertures dans le worktree ; fusionné
  avec MDF3-1 : 0 échec, 14/14 couvertures, composants 27/27. Aucune
  régression modèle en échantillonné largeur 7/15 (voir bilan fusionné) ;
  le gain spécifique M8 n’est pas isolé dans le bruit. Commit initial
  `3e303024`, fusionné dans `7b730f71`. Logs `mdf3-5-qmm-tests.txt`,
  `mdf3-5-qmm-cbmc.txt`.



## Bilan fusionné — mise à jour PR #336 (2027-01-01)

Commits ajoutés sur `perf/muse-dflash-priority2` après `8e23c89e` :
`603631ec` (MDF3-3), `de40783d` (MDF3-4), `d2f70058` (MDF3-1), `7b730f71`
(MDF3-5 fusionné avec MDF3-1). MDF3-2 n’est pas intégré.

- **Validation fusionnée** : composants 27/27 (`TB_MUL1_PARITY=1`,
  `TB_MUSE_QMM_METAL=1`, `TB_MUSE_DRAFT_METAL=1`, `TB_METAL_RECOVERY=1`,
  `r3-components.txt`) ; tests modèle/speculation/intégration/probe 12/12
  (`r3-model-tests.txt`) ; `muse_sample_tests` 1/1 avec checkpoint +
  assistant et sorties identiques ; `muse_gpu_tests.blood` 2/2 ;
  CLI 523 : SHA des 202 048 logits `3d336b0b…5b70d9` et stdout identiques
  (`r3-cli-sha256.txt`) ; `ci_suite.py engine` **390 tests passés**
  (`r3-ci-engine.txt`) ; CBMC `verify_muse_qmm` 9 taux, 0 échec, 14/14
  couvertures (`mdf3-merged-qmm-cbmc.txt`), `verify_muse_ring` 0/20 échec
  5/5, `verify_muse_draft` 4/4 + mutation rejetée, `verify_muse_votes`
  32/32 (`r3-verify-*.txt`).
- **Mesures modèle** (`bench_trellis.py`, M5 24 Gio, **batterie**,
  `ext_load=0`, sorties strictement identiques `token_hash ff685bd7…`,
  `answer_sha deb64b64…` pour tous les runs) :
  - **glouton largeur 15** (`text:144:64:0`, paires 2, pr336 vs r3) :
    41,532/39,858 contre 43,650/42,805 t/s de décodage (moyennes 40,70 →
    43,23 t/s), soit **+6,2 % de débit** ; préfill dans le bruit
    (`r3-greedy-df15s-p2.jsonl`) ;
  - **échantillonné largeur 15** (`text:340:64:0.7`, paires 2) :
    21,370/21,010 contre 20,993/21,248 t/s (moyennes 21,19 → 21,12,
    neutre dans le bruit ; `r3-df15s-p2.jsonl`) ;
  - **échantillonné largeur 7** (`text:340:64:0.7`) : paires 2
    17,011/19,198 contre 18,281/18,963 t/s (moyennes 18,11 → 18,62) mais
    paires 4 : ratios r3/pr336 0,953, 1,014, 0,993, 1,005 (médiane 0,999),
    gain non établi (dérive thermique) ; `r3-df7s-p{2,4}.jsonl`.
  - Conditions : mesure sur batterie faute de secteur disponible ; refaire
    les paires AC avant toute communication de chiffre définitif.
- **Sources web consultées** : Apple WWDC26 session 330 et spécification MSL
  (cooperative tensors comme entrées `matmul2d`), ExLlamaV3
  `exl3_gemv_kernel.cuh` (staging shared/shuffles, prefetch, evict-first),
  DeeStiz/quench #223 (staging de tuiles EXL3, réutilisation multi-lignes),
  warpGrid #446 (plafond des `simd_shuffle` vs accès directs), TensorFold
  `moe_exl3.metal` (`uint4` + shuffles), lxe/inference-optimization
  (prefetch L1), Microsoft ONNX Runtime exl3_gemm, Zeuss5/cuda-exl3
  (tuilage M), Inkling-2-Mini EXL3 (plan M=8), onnxruntime-genai #3110 et
  nefon #109 (largeurs adaptatives). Les pistes non retenues faute de gain
  mesuré (MDF3-2, largeur adaptative) restent documentées ci-dessus.
