# Muse DFlash2 et assistant — campagne 2026-12-28

Base active : worktree Blood `worktrees/trellis-blood-muse`, branche locale
`feat/muse-dflash`, `HEAD 7cb3a4d0` (v3.1.3, propre avant la campagne).
Matériel : Apple M5, 10 cœurs GPU, 24 Gio unifiés, macOS 27.4, secteur.
Un seul processus GPU à la fois ; verrou, pression et swap relevés par les
harnais. Aucun commit, push ou fusion sans demande.

Objectif : accélérer DFlash2 + assistant Muse-Glimmer 1.5 30B EXL3 3 bpw sur
Blood, **strictement lossless**. Le préfill n'est pas la priorité de cette
campagne. Toute sortie finale par la cible doit rester identique : en glouton,
mêmes jetons et mêmes logits/votes de vérification ; en échantillonné, parité
bit à bit avec l'AR déjà exigée par MS1/MS2 (mêmes scores, même RNG, mêmes
décisions). Le draft ne modifie que les propositions.

## MDF-00 — Référence, profil par étapes et garde-fous

**Question.** Quelle est la répartition exacte du temps de vérification et de
proposition DFlash2 dans Blood v3.1.3 sur M5, et quelles empreintes servent de
référence aux essais suivants ?

### Avant l'essai

- Antécédents : M5-00, M5-M4, M5-M5, M5-MS1/2/5/6/6b dans
  [blood-m5.md](../2026-12-27/blood-m5.md) ; profils `docs/research/2026-12-27/data/m5b-profile.jsonl`
  et `combo0-m7-profile.jsonl`. Sur le profil antérieur, `muse_qmm_split8`
  représente 92,5 % du temps GPU résiduel en glouton ×15. Les variantes M5a/b
  ont déjà intégré le décodec par paires et la banque K32 de `muse_split`.
  Les essais d'échantillonnage exact (MS1/MS2/MS5a) utilisent un autre chemin
  (`qmm8c`, `moe_qmv_mul1_batch_k3/k6`, `MoeProjectionBatch`) et ne sont pas
  couverts par split8.
- Hypothèse : le coût par bloc est dominé par le décodage Mul1 et le flux des
  poids dans `muse_qmm_split8` ; le profil par étapes doit quantifier la part
  de chaque forme, du draft et de l'append.
- Référence : binaire `build/bin/lfm3_blood` construit depuis `7cb3a4d0` avec
  Blood 0.0.24 local
  (`$HOME/Documents/Code/Trellis/tools/blood-0.0.24/blood`), empreintes
  SHA-256 du binaire, des configs et des fichiers de poids cible/assistant.
  Modèle cible :
  `~/Library/Application Support/io.mlxl3.desktop/Models/Muse-Glimmer-1.5-30B-exl3-3.0bpw-87c8871d`.
  Assistant :
  `~/Library/Application Support/io.mlxl3.desktop/Drafts/Muse-Glimmer-1.5-30B-assistant-exl3-3.0bpw`.
- Conditions : Apple M5 24 Go, macOS 27.4, secteur, aucun autre GPU. Les
  commandes utilisent le verrou partagé et isolent HOME/caches comme les
  harnais existants.
- Protocole :
  1. Tests composants Metal de référence (sans poids) :
     `TB_MUSE_QMM_METAL=1 TB_MUSE_DRAFT_METAL=1 TB_METAL_RECOVERY=1
     blood test lfm3/muse_qmm_tests.blood lfm3/muse_draft_gpu_tests.blood
     lfm3/muse_ring_tests.blood lfm3/muse_draft_tests.blood --release --timeout 420 --show-output`.
  2. Construction d'un binaire instrumenté unique
     `python3 -B -I tools/inference/bench_metal.py build .bench/bin/profile-base --blood ...`.
     Profils légers puis étapes (`TB_PROFILE_STAGES`) sur `text:340:24:0`
     largeur 15 (glouton) et `text:340:24:0.7` largeur 7 (échantillonné),
     événements bruts conservés sous `.bench/log/` et JSON dans
     `docs/research/2026-12-28/data/`.
  3. Mesures de référence non instrumentées avec `bench_muse.py` : DFlash2
     ×15 glouton, cas `text` (`--tokens 24` puis 64 pour le débit),
     `--pairs 1`, et DFlash2 ×7 T=0,7 `text` 24 jetons, avec `--warmup` si
     disponible et contrôle des signatures. Une seule paire de référence
     diagnostique ; les paires AB/BA ne seront lancées que pour comparer un
     candidat.
- Critères : consigner les compteurs `blocks/proposed/accepted`, les hashes
  `token_hash`, `answer_sha`, `stream_sha`, `stop`, le pic physique, la
  pression et la hausse de swap. Toute divergence de signature ou de compteur
  arrête la campagne. Les chiffres instrumentés ne servent pas au gain.
- Chemins : `docs/research/2026-12-28/data/mdf00-*.jsonl`,
  `docs/research/2026-12-28/data/mdf00-*.txt`.

### Résultats — 2026-12-28

- Conditions : premier profil AC à 11:05 UTC sous charge externe intermittente
  (Blender/Godot/MTLCompilerService d'une autre session), puis batterie et
  fenêtres calmes. Les mesures absolues de MDF-00 sont donc indicatives et ne
  servent pas de référence de gain ; les comparaisons utiles sont les paires
  appariées ci-dessous.
- Binaires : HEAD `7cb3a4d0` construit sans modification =
  `.bench/bin/base` (`20c789e6…`), binaire instrumenté `.bench/bin/profile-base`
  (`f7d926b8…`) ; compilateur Blood 0.0.24. Modèle/assistant inchangés (voir
  `data/mdf00-env.txt`).
- Composants : 17/17 (qmm, draft, draft GPU, ring) avec
  `TB_MUSE_QMM_METAL=1 TB_MUSE_DRAFT_METAL=1 TB_METAL_RECOVERY=1`.
- Profil glouton ×15 `text:340:24:0` (`data/mdf00-profile-df15.jsonl`) :
  `rest` = 2 blocs, 6 commandes, 3662 dispatchs ; `muse_qmm_split8` 505,95 ms
  sur 557,55 ms GPU en mode étapes (90,7 %), `muse_attention` 16,45 ms,
  `muse_qk` 13,10 ms, `muse_qmm_in` 9,51 ms, `muse_qmm_out` 8,34 ms,
  `muse_norm` 7,59 ms, `md_dense` 5,93 ms ; 928 appels split8 par bloc
  (464 × 2), sortie `token_hash=9f1c29ceec2689e1`, 3 blocs, 28 proposés,
  21 acceptés. Débit léger 28,64 t/s (sous charge, non comparable au 42 t/s
  du 27 décembre).
- Profil échantillonné ×7 `text:340:24:0.7` : deux tentatives interrompues par
  le garde mémoire (`pressure 4`, swap 4,7–6,1 Gio) pendant l'activité
  externe ; aucun résultat exploitable. Le profil échantillonné a été repris
  plus tard avec `mdf3c` (voir MDF-3).
- Mesure non instrumentée : le premier passage `mdf3-pilot-df15s.jsonl` a été
  fait en batterie sous charge ; seules les paires `mdf3-pilot-df15s-p2.jsonl`,
  `mdf3-pilot-df7s-p2.jsonl`, `mdf1a2-pilot-greedy.jsonl` et les paires finales
  `mdf6-*` sont utilisées pour comparer les variantes.
- Limites : aucune mesure AC propre de la référence n'a pu être obtenue avant
  les essais suivants à cause du partage de la machine (autre session
  Blender/ffmpeg/Godot) et du passage sur batterie. Les paires appariées
  AB/BA restent la seule base de comparaison ; l'état AC reste à refaire.

## MDF-1 — Noyau de vérification `muse_qmm_split8` (série paramétrée)

**Question.** Peut-on réduire le décodage Mul1, le stockage en banque et les
synchronisations de `muse_split` sans changer un seul bit des sorties FP16 ni
l'ordre des huit sommes partielles ?

### Avant l'essai

- Antécédents : M5-00 (split8 ≈ 90 % du temps après premier delta), M5-M4c
  (banques directes), M5-M5/M5a/M5b (`muse_split` actuel : 8 groupes SIMD,
  décodec par paires, banque K32 unique, 16 Kio réutilisés en partielles,
  réduction séquentielle 0..7). Ne pas refaire les essais déjà intégrés.
- Contrainte de parité : toute variante doit rester **bit à bit identique**
  au noyau actuel pour les 9 taux (2..12) et toutes les formes/bornes, via
  l'oracle Metal par élément et l'oracle 65536 états Mul1 ; l'ordre des huit
  sommes partielles (`split = 0..7`, départ `+0.0f`) et les arrondis half
  restent identiques. Une variante qui change l'ordre numérique est hors de
  cette série.
- Variantes prévues, chacune préenregistrée avec son diff exact avant
  mesure :
  - MDF-1a : séquence de décodage Mul1/`muse_mul1_pair` (même résultat half
    bit à bit ; oracle des 9 taux × 65536 états, mutation d'un bit).
  - MDF-1b : boucle, banques, barrières et réduction (hoisting des adresses,
    déroulage contrôlé, suppression de barrières redondantes sans changer
    l'ordre des lectures/écritures, épilogue de réduction).
  - MDF-1c : plan/grille/occupation sans changer les sommes (par exemple
    plusieurs blocs de colonnes par threadgroup, répartition identique des
    tuiles K entre les huit sous-groupes) ; toute variante qui modifie
    `SK`, `BK` ou l'ordre d'accumulation est rejetée d'office pour cette
    série.
- Validation commune : `TB_MUSE_QMM_METAL=1 TB_MUSE_DRAFT_METAL=1 TB_METAL_RECOVERY=1`
  sur les tests concernés, oracle étendu aux formes réelles, mutation
  restaurée, `tools/proofs/verify_muse_qmm.sh` adapté si les expressions
  changent, puis parité modèle (scores/logits/KV/propositions) et CLI 523,
  et contrôle méta du noyau sans hypothèse non démontrée.
- Mesure : après oracle, profil étapes et binaire non instrumenté contre
  `profile-base`/`lfm3_blood` de référence sur DFlash2 ×15 glouton et ×7
  échantillonné, même protocole et mêmes entrées que MDF-00 ; paires AB/BA
  sur secteur, un seul GPU. Critère : gain reproductible de durée par bloc à
  sorties identiques, sans régression mémoire/thermique anormale.

### Résultats — 2026-12-28

- Variante retenue : MDF-1a (partage des mots j/j+1), voir ci-dessous.
  Toutes les autres variantes de la série ont été rejetées par le probe :
  formules Mul1 alternatives, banque double 32 Kio, K64 4/8 SG, BN64, etc.
  (voir MDF-1m). Aucun changement de l'ordre des huit sommes ni des arrondis.

#### MDF-1a — Partage des mots treillis entre j pair et j+1 dans `muse_split`

- Observation : dans `muse_split`, pour un même `u` et chaque `j` pair
  (0,2,4,6), `muse_address(j+8,lane,rate)` et
  `muse_address(j+9,lane,rate)` ont les mêmes indices de mots `x,y` et ne
  diffèrent que par `z` (décalage de `(rate+1)/2` bits). Vérifié par
  énumération Python sur les 9 taux supportés (2,3,4,5,6,7,8,10,12), les 32
  voies et les 4 paires. Le noyau actuel recharge deux fois les deux mêmes
  mots pour `j` et `j+1` (16 LDG/voie/tuile K16) et reconstruit deux fois le
  même `ulong`.
- Changement : ne conserver que `muse_address(j+8,lane,rate)` pour `j` pair
  (4 adresses) et les 8 décalages ; dans la boucle interne, charger une seule
  fois `pair = (ulong(w[a.x])<<32) | w[a.y]` par paire `j,j+1`, appeler
  `muse_mul1_pair` deux fois avec `shifts[j]` et `shifts[j+1]`, et écrire les
  quatre demi-flottants aux mêmes emplacements `slot`, `slot+BN`,
  `slot+256`, `slot+BN+256`. Aucun changement d'arithmétique, de banque, de
  barrière ni d'ordre de réduction.
- Validation prévue : oracle Metal par élément étendu aux formes réelles
  (dont `lm_head` 6656×202112 rate12 et `fc` 33280×6656 rate8), 9 taux,
  mutation d'un mot/décalage, `verify_muse_qmm.sh` étendu à l'égalité des
  mots j/j+1 et aux nouvelles expressions, puis tests composants, modèle,
  CLI et bridge ; comparaison bitwise stricte avec `.bench/bin/base`.
- Mesure : microbench Swift/Metal ABBA puis `bench_trellis.py` glouton ×15
  (`text:144:64:0`, `code:455:64:0`) et échantillonné ×7/×15 en paires sur
  secteur si disponible, sinon batterie documentée. Gain microbench observé
  provisoire sur le prototype : +4,7 % médian (gate_up +4,6 %, down +11,7 %
  bruité, draft_fc +5,4 %, lm_head +1,1 %) ; à confirmer sur le modèle.

**MDF-1a intégré et mesuré (2026-12-28).** `muse_split` utilise désormais
`words[4]`, `shifts[8]` et `shifts[j+1] = a.z - odd` (décalage
`(rate+1)/2`) avec un seul chargement de mots par paire `j,j+1`. Oracle
composant : 20/20 à ce stade (21/21 après ajout du test RoPE, voir MDF-6) (tests QMM/draft/ring/mul1, avec `TB_MUL1_PARITY=1` et
formes réelles ajoutées `6656×256` tous taux, `6656×128` taux 15 lignes,
`33280×128` rate8 16 lignes). `verify_muse_qmm.sh` a été adapté (égalité des
mots `j/j+1`, relation des décalages, bornes `ixe+BN+256<512`) et vérifié
avec **CBMC 6.11.0** (bottle Homebrew comme en CI) : les 9 taux passent avec
279 obligations chacun (`** 0 of 279 failed`) et 11/11 couvertures
(`mdf6-cbmc-muse-qmm.txt`). Le test `muse_sample_tests` reste 1/1 après
MDF-1a. Suites CI locales : `ci_suite.py engine` 383 tests réussis
(`mdf6-ci-engine-suite.txt`), tests Python de `tools/build` 19/19
(`mdf6-ci-python-build.txt`).
- Benchmark silencieux sur batterie (ext_load=3–4 avant/après,
  `mdf1a2-pilot-greedy.jsonl`, texte 340/64 largeur 15, 2 paires AB/BA) :
  base 32,88 et 31,60 t/s (1915,8 / 1993,5 ms décodage) contre mdf1a2 34,10
  et 33,94 t/s (1847,4 / 1856,0 ms), soit **−5,3 % de temps de décodage en
  moyenne des paires (−3,6 % et −6,9 %)** ; sorties identiques
  (`token_hash ff685bd7…`, 6 blocs, 58 acceptés, 86 proposés), pression 1,
  swap stable (2998,6 Mio), préfill non modifié dans le bruit. Batterie à
  73–78 %, pas de validation AC. Conserver MDF-1a en local.

### MDF-1m — Microbenchmarks Metal isolés (diagnostic, avant variantes)

**Question.** Dans `muse_qmm_split8`, quelle part revient au décodage Mul1, au
chargement des mots treillis, au produit TensorOps et aux barrières, pour les
formes réelles à M=16 ?

- Outil local `.bench/probe/` (hors dépôt suivi) : Swift + Metal runtime,
  compilation de l'extrait exact `MUSE_QMM_MSL` avec langue 4.0 et fast-math
  désactivé, pipeline `muse_qmm_split8`, tampons partagés préremplis de
  valeurs pseudo-aléatoires, même grille `(N/32, 1, 1) × 256` et même `uint4`
  de forme que `MuseQmm.project_impl`. Mesure `GPUStartTime/GPUEndTime` sur
  commandes séparées après échauffement, répétitions 5–10, médiane.
- Formes : `(6656,19968,5)`, `(19968,6656,6)`, `(6656,4096,5)`,
  `(4096,6656,5)`, `(6656,202112,12)`, `(6656,4096,8)`, `(33280,6656,8)`.
- Variantes diagnostiques compilées dans le même probe (aucun changement du
  dépôt) : `base` (copie exacte actuelle), `no_tensor` (même décodage et mêmes
  écritures, `op.run` retiré, somme de contrôle), `no_mul1` (chargement des mots
  et écriture de valeurs brutes à la place du décodage Mul1, `op.run` conservé),
  `loads_only`, puis si utile double banque avec chevauchement. Les sorties ne
  servent qu'à qualifier le coût ; aucune n'est une optimisation livrée.
- Critère : identifier le poste dominant et l'écart au débit théorique des
  poids (10,4 Go de poids cible + 1,0 Go de tête par vérification). Les
  candidats réels seront ensuite préenregistrés séparément avec oracle
  bit-à-bit avant intégration.
- Preuves : `.bench/log/mdf1m-*.txt` et copie sous
  `docs/research/2026-12-28/data/`.

**Résultats préliminaires — 2026-12-28 (conditions contaminées).** Les
microbenchmarks Swift/Metal `.bench/probe/` ont confirmé que le noyau
`muse_split` soutenu atteint ~80 Gpaires/s et `lm_head` ~117 Go/s quand la
machine est au repos ; mais la machine a été partagée avec des rendus Blender,
Godot et ffmpeg d'une autre session, provoquant des chutes absolues de 1,5 à
4× et des pics de pression mémoire (niveau 4). Les rapports appariés ABBA
retiennent donc uniquement le sens relatif et restent à refaire au calme :
- `muse_qmm_split8` vs copie identique : ratio ~1,00 (bruit ±5 %).
- Décomposition : `tensor_only` ≈ 0,40× le temps de base (TensorOps +
  barrières), `nomul1` ≈ 0,74–0,80×, `noload` ≈ 0,73× (chargements + décalage).
- Variantes essayées dans le probe, toutes **plus lentes ou nulles** :
  formule `pairs*0x10001+0x64000000` (−5 %), décalage 255 par shifts (−4 %),
  extraction 32 bits explicite au lieu du 64 bits (−16 %), banque double
  32 Kio (−4 % à −10 %), K64 8 SG (−6 %), BN64 8 SG (−6 % après grille
  corrigée), spécialisation de taux (+1,6 %, dans le bruit).
- Conclusion : ne pas intégrer ces variantes ; le décodage Mul1 actuel est
  déjà bien compilé. Pistes restantes : regrouper les fenêtres (moins de
  lectures), `M=8` pour `count≤8` (draft/append), et surtout le chemin exact
  échantillonné (`qmm8c`/`MoeProjectionBatch`) hors split8.

## MDF-2 — Proposition DFlash2 et sélecteur (série paramétrée)

**Question.** Peut-on réduire le coût du draft (≈ 13 % du bloc) et du
protocole proposition → vérification sans changer les propositions ni la
sortie finale ?

### Avant l'essai

- Contrainte : pour chaque largeur 1..15 et chaque ancre/position valide, les
  tokens proposés doivent rester identiques bit à bit à la référence, ou à
  défaut la sortie finale et les décisions de la cible doivent rester
  identiques avec justification complète. Les noyaux draft existants doivent
  conserver leurs arrondis (half/bf16/fp32) exacts.
- Pistes à auditer avant tout prototype (voir fiche d'audit à venir) :
  travail inutile pour `width < 15` (bloc non causal complet à 16 lignes,
  normalisation/lm_head déjà limités à `width`), fusion de dispatchs ou
  réduction de barrières `md_*`, sélecteur `md_top`/`md_edges`/`md_pick`,
  réemploi de buffers, cohérence avec la politique de largeur adaptative
  existante (Q7b) si elle s'applique sans changer la sortie.
- Validation : tests draft/draft_gpu existants, oracles dédiés des noyaux
  sélectionneur/conv/norm, comparaison des propositions pour largeurs 1..15
  sur préfixes réels, parité bridge glouton et échantillonné, mémoire.

### Résultats — 2026-12-28

- Audit du draft et du sélecteur réalisé (lecture seule) : propositions
  indépendantes de `width` modulo le préfixe, pas de Q7b Muse, allocations
  scratch 76,4 Mio, `md_dense` mémoire-borné, `md_qk`/`md_attention` faibles.
  Aucune variante draft n'a été intégrée : les gains identifiés (cache ligne
  masque, RoPE draft, fusion append) sont faibles ou touchent le protocole
  (MDF-4). La table RoPE cible (MDF-6) est le seul changement associé.
- Limite : propositions non modifiées ; `muse_draft_gpu_tests` et
  `muse_sample_tests` restent verts après MDF-1a/MDF-3/MDF-6.

## MDF-3 — Vérification échantillonnée exacte (série paramétrée)

**Question.** Le chemin échantillonné exact (`MoeProjectionBatch`,
`project_mul1_verify`, `qmm8c`, `moe_qmv_mul1_batch_k3/k6`, scores/TopK)
coûte ~230 ms par bloc contre ~148 ms en glouton. Peut-on rapprocher ses
coûts sans perdre la parité bit à bit avec l'AR ?

### Avant l'essai

- Contrainte : parité bit à bit avec l'AR sur toutes les positions et
  distributions (MS1/MS2/MS5a/MS6b), KL nulle, mêmes top-k, même RNG,
  mêmes KV ; aucun changement de quantification ni de loi de tirage.
- Pistes à auditer : profil d'étapes actuel (qmm8c 391 ms, k3 220 ms, split8
  66 ms sur le reste de 2 blocs dans les données antérieures) ; formes
  réelles des projections, masque/largeur de lots, fusion, banques, dispatchs,
  réduction des scores/top-k, opportunités de politique de largeur sans
  changer la sortie pour une graine et des réglages donnés.
- Validation : tests `TB_MUL1_PARITY=1`, `muse_sample_tests.blood` avec
  checkpoint/assistant, oracles KL, parité bridge, mutation et CBMC adaptés.

### Résultats — 2026-12-28

- MDF-3a/b/c implémentés et validés bit à bit ; résultats consolidés
  ci-dessous (y compris le gain final largeur 15 avec MDF-1a/MDF-6).

#### MDF-3a — Construction half brute du codebook Mul1 (bibliothèques `lookup`)

**Question.** La conversion `half(1024 + somme)` du codebook Mul1 dans
`engine/patches/exl3/kernels.blood` (`lookup`, book 2) et
`engine/src/shared/nano_projection_batch.blood` (`moe_mul1_lookup`) coûte-t-elle
un temps mesurable sur `qmm8c` (49,9 % du profil échantillonné) et
`moe_qmv_mul1_batch_k3` (28,1 %) ?

- Hypothèse : la somme des quatre octets de `state * 0x83dcd12d` est dans
  `[0,1020]`, donc `1024 + somme` est exactement représentable en half avec
  les bits `0x6400 + somme` (exposant 25, mantisse = somme, sans arrondi).
  Remplacer la conversion entier→half par `as_type<half>(ushort(0x6400u + somme))`
  doit donner le même half bit à bit et supprimer une conversion par poids.
- Portée : uniquement les fonctions `lookup` (branche book=2) et
  `moe_mul1_lookup`, sans changer les sommes, produits, FMA ni aucun ordre
  d'accumulation. Le code `muse_qmm_shader.blood` utilise déjà ce motif.
- Validation avant mesure : oracle Metal exhaustif des 65 536 états (comparer
  ancien et nouveau half bit à bit), tests `TB_MUL1_PARITY=1`,
  `muse_sample_tests.blood` (parité AR bit à bit, RNG, KV), tests composants
  existants, parité CLI/bridge ; mutation d'un bit de `0x6400` rejetée.
- Mesure : profil étapes avant/après (`bench_metal.py`) sur DFlash2 ×7
  échantillonné T=0,7, `qmm8c`/`batch_k3`/`batch_k6` puis binaire non
  instrumenté en paires AB/BA avec le même protocole que MDF-00 ; contrôle du
  glouton (draft `split8` non touché) et de l'AR comme témoin.

**MDF-3a/b/c — Résultats du 2026-12-28.** Code local dans
`engine/patches/exl3/{kernels,exl3}.blood` et
`engine/src/shared/nano_projection_batch.blood` ; aucune modification de
quantification ni de loi de tirage.

- Qualité : `mul1_parity_tests` (`TB_MUL1_PARITY=1`, lots 2/3/4/8/9/16, neuf
  formes/rates, sentinelles) 3/3 ; suite composants QMM/draft/ring avec
  `TB_MUSE_QMM_METAL=1 TB_MUSE_DRAFT_METAL=1 TB_METAL_RECOVERY=1` 20/20 (dont
  oracles étendus) ; `muse_sample_tests` avec checkpoint et assistant 1/1
  (largeurs 1,3,7,15, pénalités, EOS, anneau 2041→2176) : tirages, KV et
  continuations identiques à l'AR bit à bit. CLI 523 IDs synthétiques,
  `--generate 1 --logits` : SHA-256 du fichier de 202048 logits
  `3d336b0b…5b70d9` identique entre `.bench/bin/base` (HEAD) et
  `.bench/bin/mdf3c` (le premier essai sous charge externe avait été
  interrompu ; relance terminée). `qmm16c` R=16 validé par ces mêmes tests
  bit-à-bit, y compris pour `batch=16` (largeur 15).
- Performance qualifiée : Machine sur **batterie** (75–80 %) et partagée avec
  des rendus Blender/ffmpeg d'une autre session ; conditions non conformes au
  protocole AC, donc résultats **indicatifs** à refaire sur secteur. Deux
  paires alternées `bench_trellis.py --case text:340:64:0.7 --context-length
  2048 --pairs 2 --power-source Battery` :
  - largeur 15 (`mdf3-pilot-df15s-p2.jsonl`) : décodage base 18,47 et
    17,52 t/s (3411 et 3596 ms) contre mdf3c 20,24 et 20,14 t/s (3126 et
    3128 ms), soit ≈ +12 % de débit à sorties strictement identiques
    (`token_hash deb64b64…`, 5 blocs, 59 acceptés) ; préfill mêlé
    (3794/4119 vs 4037/4041 ms) et non attribué (chemin inchangé).
  - largeur 7 (`mdf3-pilot-df7s-p2.jsonl`) : base 19,11 et 18,21 t/s
    (3296/3459 ms) contre mdf3c 18,30/18,23 t/s (3442/3455 ms), écart dans le
    bruit de dérive thermique (+2 % de temps au total) ; effet de MDF-3a/b
    sur `qmm8c` R8 et `batch_k3` BT8 non établi séparément. Profils locaux
    largeur 7 `mdf3-profile-{base,mdf3c}-df7s.jsonl` : ordre de grandeur
    qmm8c 606→618 ms et k3 266→275 ms sur 2 blocs restants, non concluant à
    cause de la dérive (split8 inchangé 98,5→98,2 ms).
- Décision : conserver MDF-3a/b/c (bit-à-bit validés, gain net à largeur 15
  lié à `qmm16c`, largeur 7 à confirmer sur secteur) ; refaire les paires AC
  au calme avant de conclure sur le débit. Intégration locale uniquement.
- Preuve mise à jour après le premier passage CI : `tools/proofs/verify_mul1.sh`
  vérifie désormais les nouvelles expressions `coal_weights`/`mul1_lookup_pair`
  (24 appels × 114 obligations, 5/5 couvertures) ; la suite bornée complète
  passe localement avec CBMC 6.11.0 : **37 harnais, 7 932 propriétés,
  595 objectifs couverts** (`mdf6-ci-proofs-bounded.txt`).

**MDF-3b — Port des décodeurs Mul1 regroupés dans `MoeProjectionBatch` et `coal_weights`.**

- Hypothèse : `nano_projection_batch.blood` n'a pas reçu les optimisations
  déjà validées dans `nano_projection.blood` et `grouped.blood` :
  `moe_decode_state` y utilise encore des décalages 64 bits et
  `moe_mul1_lookup` un FMA scalaire par poids. Porter `moe_stream_window`
  (décalages 32 bits constant-foldés), `moe_mul1_half_bits` et le FMA `half2`
  par paire est bit-identique (mêmes états 16 bits, mêmes halfs, même FMA
  lane par lane). Appliquer le même appariement `half2` à
  `coal_weights<Rate, true>` d'exl3 pour les taux Mul1 5/6/7/8 utilisés par
  `qmm8c` et `qmv_coal16`.
- Validation déjà effectuée : `make lfm3` passe ; `TB_MUL1_PARITY=1
  TB_MUSE_QMM_METAL=1 TB_MUSE_DRAFT_METAL=1 TB_METAL_RECOVERY=1` sur
  `mul1_parity_tests`, `muse_qmm_tests`, `muse_draft_gpu_tests`,
  `muse_ring_tests`, `muse_draft_tests` : 20/20. `muse_sample_tests` avec le
  checkpoint cible et l'assistant (largeurs 1,3,7,15, top-k/pénalités, EOS,
  anneau) : 1/1, tirages et KV identiques à l'AR. Comparaison CLI ancien
  binaire `.bench/bin/base` (HEAD 7cb3a4d0) vs nouveau `.bench/bin/mdf3a`
  lancée ; résultat à consigner. Mesure de débit en attente d'une fenêtre sans
  charge concurrente.

**MDF-3c — `qmm16c` pour le vérificateur Mul1 de 9 à 16 lignes.**

- Question : dans `project_mul1_verify`, `fractional` impose `per_group=8` ;
  pour `batch=9..16` (largeur 8..15 en échantillonné), `qmm8c` est lancé deux
  fois et décode/charge les mêmes poids deux fois. `qmm16c` existe déjà
  (32 Kio de shared, 256 threads, R=16) mais ses branches Mul1 book=2 ne
  couvrent que R=8.
- Changement : étendre les branches `qmm_coal_rows` book=2 taux 5/6/7/8 à
  `R==16`, et choisir `per_group=16` dans `qmm_impl` quand `fractional` et
  `batch>8` (garder 8 pour batch≤8). Chaque rang garde le même ordre de
  boucle `t`, le même décode de poids et la même réduction `simd_sum` ; les
  poids ne sont décodés qu'une fois pour 16 lignes. `qmm16c` existe déjà pour
  le chemin MCG, aucun nouveau pipeline.
- Validation : `TB_MUL1_PARITY=1` (batchs 2..16, formes/rates Mul1, sentinelles),
  `muse_sample_tests` (largeurs 1,3,7,15 et anneau, parité AR bit à bit),
  comparaison CLI/bridge avec `.bench/bin/base`, contrôle des compteurs et
  absence de régression sur batch≤8. Mesure : profil étapes ×15 échantillonné
  si possible et largeur 7 témoin.

## MDF-6 — Table RoPE par chunk pour `muse_qk`

**Question.** `muse_qk` recalcule `pow`, `cos` et `sin` pour chaque tête
(34 groupes), chaque rangée et chaque couche (52) alors que les angles ne
dépendent que de `(position, lane)`. Une table `cos/sin` calculée une fois par
chunk de 1 à 128 rangées peut-elle réduire `muse_qk` sans changer un bit des
rotations ?

### Avant l'essai

- Portée : `engine/src/models/muse/muse_model.blood` (nouveau noyau
  `muse_rope`, champ pipeline, tampon `rope` dans `MoeBank`, appel dans
  `chunk`, `prefill_vision` et helper pour `muse_verify.blood`) et
  `muse_verify.blood` (`muse_verify_rows`), plus mise à jour du test anneau qui
  dispatche `muse_qk` directement.
- Exactitude : mêmes expressions `float(base + row)`, `pow(float2(500000.f),
  -float2(lane, lane + 32)/64.f)`, `cos`, `sin` en F32 stockées dans un
  `float4` que `muse_qk` relit. Aucun changement des arrondis, de la norme
  RMS, de RoPE split-half, de `p.y` (couches glissantes seulement) ni des
  autres buffers. Taille table : `MUSE_BATCH × 32 × 16` octets = 64 Kio.
- Validation : oracle composant (comparer une copie de l'ancien noyau inline
  et le nouveau sur les mêmes entrées, positions 0/1/2047/2048/4095/1 048 575,
  couches glissante et globale), tests Muse existants, parité CLI 523
  (SHA des 202 048 logits) et bridge, paires AB/BA.
- Mesure : profil étapes `muse_qk` avant/après (greedy ×15 et échantillonné
  ×7) et débit global en paires ; ne retenir que si le gain est reproductible
  sans régression des autres postes.

**MDF-6 validation et résultats — 2026-12-28.** Code local dans
`muse_model.blood` (`muse_rope`, `rope_table`, tampon `rope` 64 Kio),
`muse_verify.blood` et test anneau mis à jour. Nouveau test composant
`Muse precomputed RoPE table matches inline qk bitwise` :
`TB_METAL_RECOVERY=1 muse_ring_tests.blood` 6/6, compare bit à bit les
sorties q/kv de `muse_qk` avec table et de l'ancien noyau inline pour
positions 0, 1, 2015, 2047, 2048, 4095, 1 048 574, couches glissante et
globale. Suite composants finale 21/21 (`mdf6-final-components.log`,
21 tests exécutés, 0 échec/saut) ; `muse_sample_tests` avec checkpoint et
assistant 1/1 (tirages/KV/continuations identiques à l'AR) ; CLI 523 IDs
`--generate 1 --logits` : SHA-256 `3d336b0b…5b70d9` identique à la référence
HEAD (le premier passage CLI sous charge externe a duré 1 min 42 s ; le
passage pairload+MDF-6 a confirmé la même empreinte).
- Benchmark final en fenêtre calme (ext_load 3–4 avant/après, batterie
  68–75 %, `mdf6-pilot-df15s-p2.jsonl`, deux paires AB/BA sur
  `text:340:64:0.7`, largeur 15) : base 18,65 et 17,93 t/s (3377,6 et
  3513,7 ms de décodage) contre mdf6 20,38 et 20,06 t/s (3091,9 et
  3140,2 ms), soit **+10,5 % de débit médian** (médianes 18,29 → 20,22 t/s)
  à sorties strictement identiques (`token_hash deb64b64…`, 5 blocs,
  59 acceptés, 75 proposés), pression 1, swap stable ou décroissant
  (4514 → 4434 Mio). Préfill non modifié dans le bruit (4015 vs 4008 ms).
  Ce chiffre combine MDF-3a/b/c, MDF-1a (pairload) et MDF-6, en batterie ;
  il reste à confirmer sur secteur.
- Benchmark final glouton ×15 en fenêtre calme (`mdf6-pilot-greedy-p2.jsonl`,
  `text:144:64:0`, deux paires AB/BA, batterie 68 %, ext_load 3–4) :
  base 36,28 et 35,55 t/s (1736,3 / 1772,0 ms de décodage) contre mdf6 37,31
  et 37,21 t/s (1688,4 / 1693,2 ms), soit **−3,6 % de temps médian**
  (+3,8 % de débit) à sorties identiques (`token_hash ff685bd7…`, 6 blocs,
  86 proposés, 58 acceptés), pression 1, swap stable (4434 → 4426 Mio),
  préfill dans le bruit (2730/2802 vs 2781/2796 ms). Le gain mesuré sur
  MDF-1a seul la veille (`mdf1a2-pilot-greedy.jsonl`) était de −5,3 % ; la
  différence entre les deux fenêtres (horloges batterie) montre la
  dispersion ; les deux paires restent positives. Validation AC à refaire.

## MDF-4 — Protocole bridge, long contexte et largeur

**Question.** Peut-on réduire les coûts fixes par bloc, la latence de
proposition/vérification ou le coût à long contexte sans changement de sortie ?

### Avant l'essai

- Pistes à auditer avant prototype : attentes CPU/GPU, fusion de command
  buffers, copies d'embeddings/lectures, réemploi des buffers, ordre des
  opérations, politique de largeur (si strictement sans effet sur la sortie
  finale à graine fixée), cache de préfixe, `append` après vérification.
- Validation : tests bridge Muse (`muse_stream_tests`, `muse_speculation_tests`,
  tests d’intégration Muse), scénarios de `bench_muse.py` (outils, annulation,
  reprise, tour français), long contexte, empreintes.

### Résultats — 2026-12-28

- Non poursuivi dans cette campagne après audit : la fusion/suppression des
  attentes (`append` non attendu, fusion propose/vérify) et la politique de
  largeur échantillonnée restent des pistes préenregistrées pour une session
  ultérieure, car les mesures fiables sont limitées par le partage de la
  machine (batterie, charge externe). Aucun changement de protocole appliqué.
