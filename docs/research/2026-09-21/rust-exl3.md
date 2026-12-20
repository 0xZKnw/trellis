# Rust · EXL3 — 2026-09-21

[Journal du mois](../2026-09.md) · [Recherches](../README.md)

### OPT-2026-09-21-RUST-PERF-111 — repacking interne du head EXL3 par paires N — rejeté

- Source : ticket D04 du rapport du Bureau, après D01/D02/D23 intégrés et D09
  rejeté. L'adresse QMV du head reste `(tile_k * TILES_N + tile_n) * PACKED_U32` ;
  pour une même sortie elle saute donc une grande plage en parcourant K. Ce
  constat d'indexation ne prouve pas à lui seul une perte de bande passante.
- Antécédents : PERF-104/105 (MB=3) et PERF-106 (extraction 32 bits) rejetés ;
  aucun essai de repacking de tuiles du head n'est documenté. Xcode complet,
  `xctrace` et l'outil `metal` sont absents du Mac (CommandLineTools seuls),
  donc aucun compteur L1/DRAM matériel n'est disponible ici.
- Hypothèse : conserver les codewords mais disposer les tuiles du seul
  `lm_head` en `[groupe_N/2, tuile_K, N_local(2), mots]` peut réduire les sauts
  du QMV M=1/5/6. Prototype de **ce seul head** : deux copies transitoires en
  RAM sont permises pour l'A/B, mais un résultat positif ne sera pas intégré
  tant que le QMM/prefill n'utilise pas la même disposition sans copie
  permanente supplémentaire.
- Baseline de référence : PERF-109 greedy **44,636 tok/s**, DFlash **67,325
  tok/s** chaud ; la série D09 a dérivé de 68,847 à 75,921 tok/s sur batterie.
  Protocole : inversion du repacking octet par octet, sorties du head M=1/5/6/8
  identiques, microbenchmark alterné ancien/nouveau, puis A/B/B/A E2E 48
  tokens N=5 avec un seul modèle à la fois. Mesurer aussi taille du buffer,
  charge et pic mémoire. Rejeter si aucun gain E2E reproductible. Statut :
  **en cours**, prototype avant code.
- Prototype du seul `lm_head` (trellis 128×15 520×96 en I16, **381 419 520
  octets ≈ 0,355 GiB**) : inversion du repacking octet par octet et sorties
  FP16 M=1/5/6/8 identiques à l'original. Microbenchmark alterné, quatre
  warmups puis 20 mesures/variante : M=1 **3,314 → 3,254 ms** ; M=5 **7,748
  → 7,689 ms** ; M=6 **7,839 → 7,738 ms** ; M=8 **10,374 → 10,230 ms**.
  Baisse isolée de **0,76 à 1,81 %** suivant la largeur, alors que ce seul
  prototype garde une seconde copie de 0,355 GiB et devrait aussi adapter le
  QMM/prefill pour remplacer l'original. À neuf blocs, même l'économie M=5
  mesurée de 0,059 ms/appel ne représenterait qu'environ 0,53 ms sur ~650 ms
  de decode spéculatif, sous les variations observées du banc E2E. Décision :
  **rejeté pour le head seul, non intégré** ; un test E2E de ce sous-cas n'aurait
  pas de pouvoir discriminant. Le repacking des experts (autre mécanisme, accès
  sparse) reste non testé, pas rejeté par extrapolation. Source de mesure :
  `MLXL3_HEAD_REPACK_BENCH=1 cargo test --release --all-features
  head_pair_repack_matches_original -- --ignored --nocapture` avec MLX 0.32.2,
  SDK 26.2, un processus GPU, sur batterie. Pic RAM processus et compteurs
  GPU **non mesurés**. Le prototype head est retiré.

### OPT-2026-09-21-RUST-PERF-112 — validation du seuil DFlash +50 % à 128 tokens — validé (diagnostic)

- Répétition de validation, pas une optimisation nouvelle : PERF-109 mesurait
  1,508× (48 tokens, N=5, un prompt) ; la campagne D09 a trouvé 1,428–1,599×
  selon passage et régime, sans gain causal D09. Avant de citer « +50 % » dans
  une communication, vérifier la tenue sur une sortie plus longue avec le code
  `main` inchangé (`ffb81a2`).
- Protocole : `MLXL3_DFLASH_TOKENS=128 MLXL3_DFLASH_REPEATS=3
  MLXL3_DFLASH_PROPOSALS=5 cargo test --release --all-features
  benchmarks_dflash_end_to_end_greedy -- --ignored --nocapture --test-threads=1`,
  Qwen3.6-35B-A3B EXL3 2.49 bpw + DFlash2 local, MLX 0.32.2, M5 sur batterie ;
  séquence greedy exacte obligatoire, un seul processus modèle. Mesurer débit,
  préfixes acceptés, target/draft et variation entre répétitions. Cette matrice
  reste limitée à un prompt ; si le seuil échoue, ne pas l'annoncer comme
  propriété du projet. Statut initial : **en cours**.
- Résultat : greedy **46,970 / 47,956 / 47,630 tok/s**, DFlash **63,682 /
  63,935 / 61,669 tok/s** ; médianes **47,630 contre 63,682 tok/s**, soit
  **1,337× (+33,7 %)**, et séquences strictement identiques. Acceptation
  **101/140 (72,1 %)**, 28 blocs ; draft 0,372–0,384 s, target 1,612–1,673 s.
  Batterie 84→82 % pendant la campagne, un seul modèle, aucun OOM. Conclusion
  **validée pour ce prompt et ce budget seulement** : le seuil +50 % observé
  à 48 tokens **ne tient pas** à 128 tokens. Ne pas le présenter comme gain
  général de MLXL3 ou de l'app. Aucun code de production modifié.

### OPT-2026-09-21-RUST-PERF-113 — largeur DFlash sur sortie longue — rejeté

- Nouvelle condition par rapport au balayage PERF-73/79 : leurs N=2..7
  portaient sur la sortie courte de 48 tokens et avaient retenu N=5. PERF-112
  montre qu'à 128 tokens l'acceptation tombe de 86,7 à 72,1 % et le ratio de
  +50,8 % environ à +33,7 %. L'hypothèse testée est qu'une largeur plus courte
  peut éviter les suffixes rejetés en seconde partie de génération.
- Baseline N=5, 128 tokens, trois répétitions : greedy médian **47,630 tok/s**,
  DFlash médian **63,682 tok/s**, 101/140 propositions. Protocole paramétré
  N=3, N=4, puis contrôle N=5 adjacent, deux ou trois répétitions par processus,
  même prompt/poids/code et texte exact ; éventuellement N=7 seulement si le
  signal justifie. Mesurer tok/s réel, préfixes acceptés, nombres de blocs et
  temps draft/target. Un seul modèle en mémoire à chaque moment. Rejet si la
  différence se noie dans la dérive, même si le ratio DFlash/greedy fluctue.
  Aucun code modifié avant ce balayage. Statut : **en cours**.
- Première sous-série longue : N=3 **58,163 / 58,328 tok/s**, 89/117 acceptés
  et 39 blocs ; N=4 **62,592 / 62,404 tok/s**, 98/124 et 31 blocs ; contrôle
  N=5 **59,077 / 64,261 tok/s**, 101/140 et 28 blocs. Un passage N=5 a subi
  une baisse simultanée du greedy (42,076 contre 48,530 tok/s) ; le meilleur
  contrôle proche reste 64,261, au-dessus des N=3/4. Le raccourcissement de
  largeur ne récupère donc pas les +50 %. Essai N=6/7 ajouté avant mesure :
  vérifier si moins de blocs compensent leur vérification plus large sur
  128 tokens, malgré le résultat court défavorable de PERF-73/79. Deux
  répétitions par variante, puis contrôle N=5 adjacent.
- Seconde sous-série : N=6 **56,352 / 56,407 tok/s**, 102/162 acceptés,
  27 blocs ; N=7 **55,020 / 55,064 tok/s**, 103/182, 26 blocs ; contrôle N=5
  **63,491 / 62,312 tok/s**, 101/140, 28 blocs. Les séquences sont égales au
  greedy pour chaque variante ; pas de changement de qualité. La baisse de
  deux blocs au plus ne compense ni le travail M=7/8 ni les propositions
  rejetées. Toutes les commandes utilisent `MLXL3_DFLASH_TOKENS=128`,
  `MLXL3_DFLASH_REPEATS=2`, `MLXL3_DFLASH_PROPOSALS=N`, `--test-threads=1`,
  MLX 0.32.2 et SDK 26.2. Batterie environ 82 % au départ, valeur finale
  **non mesurée** ; logs en sortie terminal, pas de fichier brut conservé.
  Décision : **rejeté** pour N≠5 dans ce workload ; conserver N=5. Aucun code
  exécutable modifié ou intégré, et le gain global +50 % n'est pas atteint à
  128 tokens par simple changement de largeur.

### OPT-2026-09-21-RUST-PERF-114 — D04 repacking des experts sparse — rejeté

- Suite distincte de PERF-111 : le `lm_head` repacké par paires ne gagnait que
  0,76–1,81 % dans son microbenchmark et a été rejeté. Les poids d'experts sont
  lus avec des routes sparse ; leur localité et leurs `tile_ns` diffèrent du
  head dense. Le rejet du head n'est donc pas une mesure des experts.
- Hypothèse : sur une couche MoE réelle Qwen 2.49 bpw, réordonner les seules
  tuiles trellis en `[groupe_N/2, tuile_K, paire, mots]` et adapter l'adresse
  du kernel mapped peut accélérer gate/up et down sans modifier codewords ni
  FMA. Prototype limité à **une couche et un seul processus**, pas tout le
  modèle, pour contrôler la RAM ; copies transitoires permises pour l'A/B.
- Baseline : PERF-112, 128 tokens N=5, **63,682 tok/s** DFlash et **47,630
  tok/s** greedy, +33,7 %, 101/140 acceptés ; ce benchmark n'est pas un
  résultat du repacking. Protocole : inversion octet par octet, sorties exactes
  pour 8/48 routes gate/up et down, puis microbenchmark alterné. Si le gain
  isolé est net, étudier QMM/prefill et mémoire avant une intégration complète
  et A/B E2E ; sinon retirer. Versions et températures mesurées dans les
  résultats, ne pas extrapoler le cas d'une couche aux 40 couches. Statut :
  **en cours**, journalisé avant code.
- Premier différentiel de la couche 0 : repacking et inversion octet par octet
  exacts pour gate/up et down ; sorties FP32 du QMV identiques bit-à-bit aux
  deux tailles (8 et 48 routes). Microbenchmark alterné dans un seul processus
  (4 warmups, 24 mesures/variante) : gate/up slots 8 **0,326 → 0,316 ms**,
  down slots 8 **0,457 → 0,268 ms**, gate/up slots 48 **0,483 → 0,492 ms**,
  down slots 48 **0,371 → 0,367 ms**. Le fort signal down à 8 routes ne se
  retrouve pas à 48 et peut être bruit/cache. Ce résultat ne démontre aucun
  gain DFlash M=6, ni un gain de modèle. Commande :
  `MLXL3_EXPERT_REPACK_BENCH=1 cargo test --release --all-features
  sparse_expert_pair_repack_matches_original -- --ignored --nocapture`; batterie
  ~80 %, MLX 0.32.2, SDK 26.2. Répéter le microbenchmark avec contrôle
  thermique avant de décider ; un seul processus GPU. Statut **en cours**.
- Deux répétitions supplémentaires avec le même binaire et les mêmes entrées :
  slots 8 gate/up **0,253 → 0,256** puis **0,254 → 0,250 ms** ; slots 8 down
  **0,219 → 0,218** puis **0,220 → 0,220 ms** ; slots 48 gate/up **0,486 →
  0,484** puis **0,488 → 0,486 ms** ; slots 48 down **0,365 → 0,364** puis
  **0,369 → 0,365 ms**. Le premier 0,457 → 0,268 ms à 8 routes était donc un
  transitoire/cache, pas un gain reproductible. L'économie stable est nulle à
  ~1 % et la forme DFlash slots 48 reste neutre. Décision : **rejeté**, aucun
  E2E n'est justifié ; prototype et commutateur d'adresse retirés, aucune
  disposition supplémentaire conservée. Les chemins autres qu'un simple
  groupement par paires N ne sont pas invalidés par cet essai. Aucun pic RAM
  physique ni compteur GPU mesuré, absence de Xcode Instruments.

### OPT-2026-09-21-RUST-PERF-115 — D34 choix Q4 par forme du draft — non concluant

- Après relecture du rapport du Bureau : D01/D02/D23 sont intégrés ; D03,
  D09 et les deux essais D04 sont rejetés sous leurs formes testées. D34 est
  distinct du balayage QKV historique : les petites projections 2048→512,
  les projections 4096→2048 et 6144→2048 utilisent encore le réglage QKV
  `N128Pipelined` sans mesure spécifique à leurs formes.
- Hypothèse : `N128` ou `N256` avec nombre de groupes adapté réduit le temps
  réel de certaines projections du draft, en conservant exactement les mêmes
  sorties BF16. Baseline E2E : PERF-112, 128 tokens, N=5, greedy médian
  **47,630 tok/s**, DFlash **63,682 tok/s**, +33,7 %, batterie M5, MLX
  0.32.2 et SDK 26.2. Ce chiffre n'est pas un résultat de D34.
- Protocole prévu : un seul processus GPU, poids réels de la couche 0,
  entrées BF16 fixes de 8 lignes ; comparer `N128`, `N128Pipelined` et `N256`
  avec géométries valides sur projections petites/moyennes/grandes. Vérifier
  les sorties octet par octet, réchauffer, alterner les ordres et relever des
  médianes/dispersion par forme. N'intégrer une variante que si le signal
  dépasse le bruit puis vérifier le draft complet et l'E2E exact A/B/B/A.
  Si l'écart isolé est faible ou inverse, rejeter et retirer le prototype.
  Aucune revendication de +50 % à 128 tokens sans nouveau test apparié.
- Premier microbenchmark avec les quatre formes, MLX 0.32.2/SDK 26.2,
  `cargo test --release --all-features benchmarks_real_q4_shape_kernels --
  --ignored --nocapture --test-threads=1` : toutes les variantes reproduisent
  exactement les sorties BF16. Médianes en ms (`N128Pipelined` actuel →
  `N128` → `N256`) : 2048→512 **0,230 → 0,230 → 0,255** ;
  4096→2048 **0,281 → 0,278 → 0,363** ; 6144→2048 **0,312 →
  0,312 → 0,383** ; 2048→6144 **0,294 → 0,288 → 0,304**.
  Dispersion p90 importante sur les petites formes : **non concluant** pour
  les écarts de 0–0,006 ms ; `N256` régresse de manière nette pour les formes
  moyennes. Le QKV N128 gagne peut-être ~2 % isolé mais avait déjà été étudié
  historiquement. Répéter avec le même binaire pour voir si l'écart tient avant
  tout changement de production. Pic RAM processus non mesuré.
- Répétition immédiate, même binaire/poids/entrées : médianes en ms dans le
  même ordre : 2048→512 **0,442 → 0,466 → 0,581** ; 4096→2048 **0,554 →
  0,527 → 0,672** ; 6144→2048 **0,425 → 0,476 → 0,577** ; 2048→6144
  **0,305 → 0,308 → 0,321**. Les p90 montent jusqu'à **1,856 ms** ; au
  moment du contrôle, Mac sur batterie à **78 %**, Deezer Renderer ~75 % CPU,
  WindowServer ~45 %, swap utilisé ~2,83 Go. Cela ne prouve pas la cause de
  l'instabilité GPU, mais rend ces écarts de quelques microsecondes non
  attribuables à D34. Les sorties BF16 restent identiques octet par octet sur
  les quatre formes et trois kernels ; aucun gain E2E ni gain +50 % n'est
  mesuré. Décision : **non concluant pour N128**, **N256 défavorable** sur les
  formes moyennes testées ; aucun changement de production. Le test
  temporaire a été retiré, le code de production est inchangé. Reprendre
  seulement avec une machine moins chargée et un A/B E2E si un micro-signal
  net réapparaît ; logs uniquement dans la sortie terminal, non archivés.

### OPT-2026-09-21-RUST-PERF-116 — D36 épilogue sparse à 32 lanes — interrompu

- Source : D36 du rapport du Bureau, distinct de PERF-68. Ce dernier
  reproduisait l'épilogue MLX exactement avec seulement 8 threads et 16
  valeurs par thread, mais régressait de **1,7 %** E2E. Le code courant
  `finish_and_reduce` matérialise Hadamard FP16, deux multiplications FP16
  puis une réduction top-k. Le header MLX 0.32.2 confirme le radix-16,
  cast FP16, puis radix-8 et multiplication de scale pour les blocs N=128.
- Hypothèse : répartir chaque bloc de 128 sur un SIMDgroup de 32 lanes
  (4 valeurs/lane), huit SIMDgroups par threadgroup pour top-k=8, puis
  réduire dans l'ordre canonique diminue registres et dispatchs sans changer
  les sorties. Première étape : scales déjà rassemblés, pour isoler la
  transformation ; lecture directe par route seulement si ce test gagne.
- Baseline E2E : PERF-112, Qwen3.6-35B-A3B EXL3 2.49 bpw, 128 tokens,
  N=5, greedy **47,630 tok/s**, DFlash **63,682 tok/s** (+33,7 %), mais
  ce n'est pas un résultat de D36. Protocole prévu : différentiel isolé
  Hadamard puis épilogue complet sur valeurs FP16 structurées/aléatoires,
  slots 8/48 et top-k 8, y compris routes/échelles/scores non triviaux ;
  rejet au premier écart bit-à-bit. Ensuite microbenchmark alterné, puis
  logits et 80 états M=1..8, puis A/B/B/A 48 et 128 tokens si le gain isolé
  dépasse le bruit. Un seul processus chargeur de modèle à la fois ; Mac
  actuellement sur batterie et activité tierce observée, donc ratio exact
  à confirmer. Aucun changement de poids ni de sampling.
- Premier prototype limité au Hadamard, 32 lanes et quatre valeurs/lane :
  sorties FP16 **identiques bit-à-bit** à MLX pour slots 8/48, largeur 2048,
  entrées structurées signées. Commande :
  `cargo test --release --all-features d36_hadamard_32_matches_mlx --
  --ignored --nocapture --test-threads=1` (MLX local, SDK 26.2).
  Micro-médianes alternées, 40 mesures/variante après 8 warmups : slots 8
  MLX **0,216 ms** contre 32-lane **0,224 ms** ; slots 48 MLX **0,208 ms**
  contre 32-lane **0,203 ms**. Ce test isolé est essentiellement neutre ;
  la raison d'essayer la fusion reste la suppression des multiplications,
  de la réduction et des buffers intermédiaires. Aucun gain E2E revendiqué.
- Deuxième étape du même essai : Hadamard 32-lanes **plus les deux produits
  FP16**, réduction MLX conservée. Pour slots 8 et 48, largeur 2048,
  scales/scores signés déterministes non triviaux : sorties pondérées
  **identiques bit-à-bit** à `hadamard_transform().mul(scales).mul(scores)`.
  Micro-médianes alternées (40 mesures/variante après 8 warmups) : slots 8
  MLX **0,324 ms** contre fusion **0,301 ms** (−7,1 %), slots 48 MLX
  **0,346 ms** contre fusion **0,304 ms** (−12,1 %). Commande :
  `cargo test --release --all-features d36_weighted_hadamard_32_matches_mlx
  -- --ignored --nocapture --test-threads=1`, MLX 0.32.2 et SDK 26.2,
  batterie. Ces temps sont des microbenchmarks, pas des gains de couche ou
  de génération. Étape suivante : conserver le test, brancher le candidat
  uniquement pour A/B ciblé, comparer logits/états et E2E avant décision.
- Contrôle supplémentaire de la réduction MLX inchangée : après la fusion,
  `reshape([rows,8,width]).sum(1)` produit aussi des sorties FP16 bit-à-bit
  identiques pour slots 8/48. Le second passage micro donne slots 8 **0,309
  → 0,297 ms** et slots 48 **0,348 → 0,302 ms**, même entrée et même méthode.
  Prototype branché derrière `MLXL3_D36_EPILOGUE` seulement, désactivé par
  défaut ; aucun gain de modèle ni d'application n'est encore établi.
- À la demande de l'utilisateur, campagne arrêtée avant le différentiel
  modèle référence/candidat et l'A/B E2E. Le test de cohérence interne Qwen
  M=1..8 avec le kernel candidat a réussi, mais il ne compare pas le modèle
  complet à la référence. La compilation du test différentiel modèle a été
  interrompue ; résultat **non mesuré**. Le candidat Metal, son interrupteur
  d'environnement et les tests temporaires ont été retirés avant la release.
  Le micro-gain ne doit pas être présenté comme gain d'inférence validé.
