# Rust · décodage et préfill Qwen — 2026-09-12

[Journal du mois](../2026-09.md) · [Recherches](../README.md)

### OPT-2026-09-12-RUST-PERF-01 — Synchronisations Qwen Rust par couche — validé, code local

- Hypothèse : le port Rust synchronise actuellement `hidden` puis l'état dans
  chaque couche Qwen, soit des dizaines de barrières CPU/GPU par token, alors
  que le moteur Python validé synchronise le graphe complet au point de
  sampling. Regrouper ces évaluations à la frontière du token doit restaurer
  une part importante du decode sans changer aucun calcul ni ordre numérique.
- Antécédents consultés : `src/mlxl3/kernels/qmv.py`, `src/mlxl3/linear.py`,
  `src/mlxl3/moe.py`, `src/mlxl3/recurrent.py`, ainsi que
  `docs/performance/general/decode-investigation-2026-09-10.md`,
  `docs/performance/general/general-performance-2026-09-07.md` et
  `docs/performance/general/prefill-investigation-2026-09-11.md`. Aucun essai historique ne mesure
  cette barrière propre au nouveau port Rust.
- Baseline/candidat : runtime Rust release, checkpoint local
  `models/Qwen3.6-35B-A3B-EXL3-2.49bpw`, température 0, MCP désactivé, prompt
  fixe, 32 tokens maximum ; un tour de chauffe puis au moins trois tours
  mesurés si la stabilité thermique le permet. Comparer texte/token IDs et
  logits imposés avant/après ; parité requise. Commande orchestrée via le
  protocole `mlxl3-rs bridge`, preuves sous `build/rust-perf-01-*.jsonl`.
- Conditions initiales : Apple M5 10 cœurs GPU, Metal 4, macOS local ; batterie
  100 %, débranchée. Température non mesurée. Le moteur GUI est fermé et aucun
  autre modèle n'est chargé. État d'intégration : analyse seulement, aucune
  mesure ni modification de kernel/runtime pour cet essai.
- Baseline mesurée avec 24 tokens de prompt et 32 générés : tour de compilation
  decode 8,72 tok/s, prefill 3,83 tok/s, TTFT 6,278 s ; trois tours chauds
  decode 8,39 / 8,10 / 8,80 tok/s (médiane **8,39**), prefill 6,82 / 5,96 /
  5,79 tok/s (médiane **5,96**), TTFT 3,519 / 4,029 / 4,149 s (médiane
  **4,029 s**). Les quatre sorties sont identiques. Pic reporté 13,064 GB,
  uniquement taille résidente estimée du checkpoint dans ce runtime, pas une
  mesure du processus. Preuve `build/rust-perf-01-baseline.jsonl`.
- Première vérification interrompue avant compilation : `cargo` n'est pas dans
  le `PATH` non interactif de cette session (`command not found`). Aucun test
  candidat ni résultat de performance ; localiser la toolchain déjà utilisée
  par le build de release puis relancer exactement les mêmes contrôles.
- Deuxième lancement encore interrompu avant compilation : le binaire Cargo
  absolu a été trouvé mais son `rustc` frère n'était toujours pas dans `PATH`.
  Relance suivante avec le dossier complet de la toolchain stable préfixé ;
  toujours aucune donnée candidat à ce stade.
- Troisième lancement a atteint le build script puis s'est arrêté avant les
  tests : `MLXL3_MLX_ROOT` absent. Aucun binaire candidat produit. Réutiliser
  exactement le chemin MLX 0.32.2 enregistré par le build d'app, sans installer
  ni changer de dépendance.
- Build candidat réussi avec la toolchain stable et MLX 0.32.2. Le filtre de
  tests `qwen` ne sélectionne actuellement aucun test Rust (0 exécuté) : il ne
  constitue pas une validation. Contrôle différentiel réel effectué avec
  l'ancien runtime `build/rust-runtime/mlxl3` et le candidat
  `target/release/mlxl3-rs`, tokens imposés `1,2` : sorties JSON/logits de
  2 978 940 octets strictement identiques, SHA256 commun
  `ae5f577e91d448fbb78b8cb88f05a6e6a1eee6bdfc2e88e70958e0990bd48243`.
  Le warning `rust-objcopy` sans `libLLVM.dylib` n'empêche ni le build ni
  l'exécution ; il concerne uniquement le strip de debug.
- Candidat, même protocole : tour de compilation decode 28,70 tok/s, prefill
  13,86 tok/s, TTFT 1,734 s ; trois tours chauds decode 27,38 / 29,50 / 28,93
  tok/s (médiane **28,93**, **+244,9 %** contre 8,39), prefill 29,41 / 29,69 /
  29,43 tok/s (médiane **29,43**, **+393,8 %** contre 5,96), TTFT 0,817 /
  0,809 / 0,816 s (médiane **0,816 s**, **−79,7 %** contre 4,029 s).
  Sorties identiques entre tous les tours et au runtime baseline ; preuve
  `build/rust-perf-01-candidate.jsonl`. Batterie toujours débranchée, charge
  descendante non enregistrée, température non mesurée ; l'amplitude dépasse
  largement le bruit possible mais les pourcentages restent ceux de ce prompt.
- Décision : conserver la synchronisation unique sur les logits à la frontière
  de chaque token et supprimer les synchronisations par couche. Cela ne porte
  encore ni le QMM TensorOps du Python ni le prefill par séquence ; aucun gain
  n'est revendiqué pour les autres architectures. App installée inchangée,
  aucune publication.

### OPT-2026-09-12-RUST-PERF-02 — Sampling greedy entièrement Metal — validé fonctionnel, code local

- Hypothèse : avec température 0/top-k 1 et pénalité neutre, le runtime Rust
  matérialise aujourd'hui tout le `log_softmax` vocabulaire en FP32 sur CPU puis
  y cherche le maximum. Le moteur Python calcule le même `log_softmax` et son
  argmax sur Metal, puis ne lit qu'un index scalaire. Ajouter l'opération MLX
  native déjà disponible doit réduire le temps decode sans approximation.
- Baseline : candidat validé de RUST-PERF-01, même Qwen3.6 35B A3B, prompt fixe
  24 tokens, 32 générés, trois tours chauds : decode médian 28,93 tok/s,
  prefill 29,43 tok/s, TTFT 0,816 s. Batterie débranchée ; température non
  mesurée. Protocole identique, preuve candidate prévue
  `build/rust-perf-02-candidate.jsonl`.
- Contrôle qualité prévu : argmax Rust unitaire sur GPU, puis sortie complète
  identique au candidat précédent. Le chemin CPU existant reste utilisé pour
  sampling non greedy ou pénalité de répétition non neutre. État : aucun code
  ni résultat pour cet essai.
- Premier contrôle unitaire : sampling greedy réussi, mais le smoke Array a
  échoué sur une attente de test incorrecte (`[3]`) : l'argmax est bien réalisé
  sur le dernier axe d'une matrice 2×2 et retourne donc `[1,1]`, comme MLX-LM.
  Le code d'opération n'a pas échoué. Corriger uniquement l'oracle du test puis
  relancer ; aucune mesure modèle candidate avant ce contrôle vert.
- Après correction de l'oracle, smoke Array GPU et test sampling réussis.
  Candidat : tour de compilation 29,32 tok/s ; trois tours chauds decode 28,90 /
  30,00 / 29,53 tok/s (médiane **29,53**, +2,09 % contre RUST-PERF-01),
  prefill médian 29,69 tok/s et TTFT médian 0,8086 s. Sorties complètes
  identiques. Preuve `build/rust-perf-02-candidate.jsonl`.
- La série n'est pas alternée et la machine se réchauffe : le petit écart decode
  reste **non concluant comme pourcentage**. Décision fonctionnelle validée :
  conserver le chemin Metal, qui supprime objectivement la copie CPU du
  vocabulaire entier ; fallback CPU inchangé pour sampling/pénalité non neutres.
  App installée inchangée, aucune publication.

### OPT-2026-09-12-RUST-PERF-03 — Référence du moteur Python sur le même Mac — validé

- Objectif : mesurer le moteur Python actuel qui contient les kernels validés,
  au lieu de prendre les anciens chiffres ~50 decode/~500 prefill comme une
  baseline interchangeable. Cela permettra de porter seulement les chemins
  manquants du Rust et de comparer sous les mêmes conditions.
- Protocole Python existant : `mlxl3 benchmark qwen3.6-35b-a3b
  --prompt-tokens 128 --max-tokens 32 --warmup-runs 1 --repeats 3`, température
  0, sans MCP/réseau, sortie `build/rust-perf-03-python-reference.json`.
  Apple M5 sur batterie, niveau/thermique à relever avec le rapport. Aucune
  modification de moteur dans cet essai ; résultats non mesurés.
- Résultat à 134 tokens de prompt / 32 générés, après un warmup : prefill
  322,62 / 323,69 / 321,13 tok/s (médiane **322,62**), decode 53,66 / 53,40 /
  53,00 tok/s (médiane **53,40**), TTFT médian **416,25 ms**, pic MLX
  **12,433 GB**. Batterie 95 %, débranchée ; température non mesurée. Preuve
  `build/rust-perf-03-python-reference.json`.
- Conclusion : la cible decode ~50 tok/s est confirmée sur le moteur Python,
  mais le ~500 tok/s prefill n'est pas la valeur comparable de ce prompt court.
  Le Rust après RUST-PERF-02 reste à ~55 % du decode Python et son prefill
  token-par-token n'est pas comparable au QMM séquentiel Python.

### OPT-2026-09-12-RUST-PERF-04 — Hadamard/scales EXL3 compilés comme en Python — rejeté

- Hypothèse : le Rust exécute actuellement cast, scale, reshape, Hadamard puis
  scale de sortie comme opérations MLX séparées autour de chaque QMV. Le chemin
  Python validé utilise deux fonctions `mx.compile` (`_reference_scaled_hadamard_*`)
  qui gardent exactement le même ordre/arrondis mais fusionnent ces graphes.
  Réutiliser ces deux graphes via l'API C++ MLX doit réduire les dispatchs de
  tous les linéaires EXL3, particulièrement en decode.
- Baseline : runtime RUST-PERF-02 sauvegardé sous
  `build/rust-perf-02-runtime` (SHA256
  `9b23d145c849e01238a555187ec8d35806239f574259debee804d74f282a9e38`),
  Qwen decode chaud médian 29,53 tok/s. Candidat : mêmes 24/32 tokens, un
  warmup + trois tours, batterie débranchée, température non mesurée.
- Qualité prévue : smoke des deux opérations, logits imposés `1,2` strictement
  comparés au runtime sauvegardé, puis sortie chat identique. Aucun kernel
  Metal nouveau ni mode rapide ; calculs FP16/Hadamard identiques au Python.
- Premier build/smoke GPU réussi. `cargo fmt --check` a seulement signalé deux
  lignes à reformater et le compilateur une variable devenue inutilisée après
  fusion ; corrections mécaniques appliquées avant le contrôle de logits. Pas
  encore de résultat modèle candidat.
- Premier contrôle modèle **rejeté avant benchmark** : le candidat échoue au
  chargement avec `Cannot reshape array of size 2048 into shape (1,96,128)`.
  Le smoke de largeur 128 avait tracé le graphe C++ avec `shapeless=true` ; les
  dimensions calculées dans la lambda ont donc été réutilisées à tort pour les
  largeurs suivantes. Baseline intacte et aucune mesure de performance issue
  de ce candidat. Relance prévue avec le mode par défaut sensible aux shapes,
  identique au décorateur Python `@mx.compile` utilisé comme référence.
- Relance sensible aux shapes : build réussi, mais le contrôle différentiel a
  été **interrompu par une erreur de protocole** avant chargement du candidat :
  `cargo build --release` sans `--features mlx,chat` a remplacé le binaire par
  la variante minimale qui n'expose pas `forward`. Le filtre de smoke utilisé
  n'a sélectionné aucun test (0 exécuté), donc aucun succès ne lui est attribué.
  Relancer build, smoke et `forward` avec les deux features explicites ; aucune
  donnée de performance candidate à ce stade.
- Candidat corrigé construit avec `--features mlx,chat`. Le listing confirme
  l'existence du smoke GPU (il n'était pas exécuté dans la commande précédente).
  Contrôle modèle Qwen tokens imposés `1,2` désormais **strictement identique**
  au runtime RUST-PERF-02 : 2 978 940 octets et SHA256 commun
  `ae5f577e91d448fbb78b8cb88f05a6e6a1eee6bdfc2e88e70958e0990bd48243`.
  Benchmark encore non mesuré ; exécuter explicitement le smoke puis la série.
- Smoke GPU explicitement exécuté avec `--ignored` : réussi. Candidat, un tour
  de compilation puis trois tours chauds : decode 28,21 / 28,36 / 27,53 tok/s
  (médiane **28,21**, **−4,49 %** contre 29,53), prefill médian **28,43** tok/s
  (−4,26 %) et TTFT médian **0,8445 s** (+4,44 %). Sorties identiques ; preuve
  `build/rust-perf-04-candidate.jsonl`.
- Décision : **rejet et retrait**. La compilation locale fidèle au Python
  ralentit le graphe Rust déjà différé entre tokens ; conserver la chaîne MLX
  primitive et tester ensuite un écart structurel plus haut niveau.

### OPT-2026-09-12-RUST-PERF-05 — Cache de la détection GPU comme le Python — validé, code local

- Hypothèse : le Python protège `_is_m5_gpu()` avec `@cache`, tandis que le
  Rust recrée un `metal::Device::system_default()` et lit son nom dans chaque
  `expert_mapped`. Qwen appelle ce chemin deux fois par couche MoE et par token.
  Mettre en cache ce booléen immuable avec `OnceLock` supprime donc des appels
  Objective-C/Metal répétés sans toucher au calcul ni aux kernels.
- Baseline : runtime RUST-PERF-02 sauvegardé, même Qwen 24 tokens prompt / 32
  générés, decode chaud médian 29,53 tok/s ; un warmup + trois tours candidat,
  batterie débranchée et température non mesurée. Preuve prévue
  `build/rust-perf-05-candidate.jsonl`.
- Qualité prévue : tests Rust, logits `1,2` strictement identiques au binaire
  sauvegardé, sortie complète identique. État : aucun résultat candidat.
- Tests Rust réussis et logits imposés `1,2` strictement identiques au runtime
  sauvegardé (SHA256 commun
  `ae5f577e91d448fbb78b8cb88f05a6e6a1eee6bdfc2e88e70958e0990bd48243`).
  Première série candidate : decode chaud 31,46 / 31,56 / 33,22 tok/s
  (médiane **31,56**, +6,87 %), prefill médian **32,41** tok/s (+9,18 %) et
  TTFT médian **0,7407 s** (−8,40 %). Preuve
  `build/rust-perf-05-candidate.jsonl`; sorties identiques.
- Le candidat a été exécuté après d'autres séries et la machine est sur batterie :
  ces pourcentages sont **préliminaires**. Répétition explicite prévue avec le
  binaire baseline sauvegardé immédiatement dans les mêmes conditions, afin de
  séparer le gain du cache du bruit/thermique avant décision.
- Validation alternée baseline puis candidat : baseline chaude decode 29,00 /
  28,22 / 28,59 tok/s (médiane **28,59**), prefill médian **28,75** tok/s,
  TTFT médian **0,8351 s** ; candidat chaud 32,52 / 32,50 / 32,85 tok/s
  (médiane **32,52**, **+13,74 %**), prefill médian **33,30** tok/s
  (+15,83 %) et TTFT médian **0,7211 s** (−13,65 %). Preuves
  `build/rust-perf-05-baseline-recheck.jsonl` et
  `build/rust-perf-05-candidate-recheck.jsonl`.
- Décision : conserver. C'est le même cache immuable que le Python et il retire
  des appels Objective-C/Metal du chemin chaud sans changer les sorties. App
  installée inchangée, aucune publication.

### OPT-2026-09-12-RUST-PERF-06 — Cache de kernels par spécialisation comme le Python — rejeté

- Hypothèse : les factories Python `@cache` retrouvent leur
  `CustomKernelFunction` par quelques entiers. Le bridge Rust/C++ recrée à
  chaque dispatch une clé ordonnée qui copie et compare nom, listes d'arguments,
  header et source Metal entiers. Utiliser le nom de spécialisation déjà unique
  comme clé évite ces copies dans le chemin chaud ; rendre aussi le nom du seul
  kernel générique `grouped` dépendant de sa shape garantit l'absence de collision.
- Baseline : runtime RUST-PERF-05 sauvegardé (SHA256
  `e673f285514b957a6e9f3b9ec7a5a7379c0b29e4914553c7a80cc859e54c4484`),
  série alternée précédente decode médian 32,52 tok/s, prefill 33,30 tok/s,
  TTFT 0,7211 s. Même protocole Qwen 24/32 ; batterie débranchée, thermique non
  mesuré. Preuve candidate prévue `build/rust-perf-06-candidate.jsonl`.
- Qualité prévue : smoke GPU, logits `1,2` identiques, sortie complète identique.
  Aucun shader ni paramètre numérique ne change. État : aucun résultat candidat.
- Logits Qwen `1,2` strictement identiques au baseline (SHA256 commun
  `ae5f577e91d448fbb78b8cb88f05a6e6a1eee6bdfc2e88e70958e0990bd48243`).
  Première série candidate chaude : decode 32,80 / 33,05 / 33,49 tok/s
  (médiane **33,05**), prefill médian **33,64** tok/s et TTFT médian
  **0,7137 s** ; preuve `build/rust-perf-06-candidate.jsonl`. L'écart contre la
  dernière série PERF-05 n'est qu'environ +1–2 %, donc encore **non concluant**.
  Répéter immédiatement le binaire PERF-05 sous le même état thermique avant
  de conserver ou retirer cette simplification.
- Contrôle alterné avec le binaire PERF-05 exécuté juste après : decode chaud
  33,97 / 33,82 / 33,95 tok/s (médiane **33,95**), prefill médian
  **34,28** tok/s et TTFT médian **0,7004 s** ; preuve
  `build/rust-perf-06-baseline-recheck.jsonl`. Le candidat à 33,05 tok/s est
  donc **−2,65 %** plus lent, malgré l'ordre thermique qui aurait dû l'avantager.
- Décision : **rejet et retrait**. La copie de clé n'est pas le bottleneck ;
  conserver la clé complète qui protège aussi les collisions de métadonnées.

### OPT-2026-09-12-RUST-PERF-07 — Un graphe decode Qwen jusqu'à l'argmax — rejeté

- Hypothèse : le Rust synchronise les logits Qwen puis lance `log_softmax` et
  `argmax` dans une seconde évaluation. Le générateur Python conserve au
  contraire le prochain token dans le graphe Metal jusqu'à la frontière de
  streaming. Exposer un `forward_lazy` uniquement au decode doit fusionner
  modèle + normalisation + argmax en une seule évaluation, sans modifier le
  prefill (toujours eager par token pour borner le graphe et la RAM).
- Baseline : binaire RUST-PERF-05 sauvegardé ; sa dernière série chaude donne
  decode médian 33,95 tok/s, prefill 34,28 tok/s et TTFT 0,7004 s. Même Qwen,
  prompt 24 tokens, génération 32, un warmup + trois tours, batterie
  débranchée, thermique non mesuré. Preuve prévue
  `build/rust-perf-07-candidate.jsonl`.
- Qualité prévue : forward eager/différentiel inchangé, test/sortie complète
  identique. Le chemin lazy n'est utilisé qu'après le premier token sélectionné.
  État : aucun résultat candidat.
- Test du sampler réussi et forward eager `1,2` strictement identique au
  baseline (SHA256 commun
  `ae5f577e91d448fbb78b8cb88f05a6e6a1eee6bdfc2e88e70958e0990bd48243`).
  Première série candidate chaude : decode 47,52 / 48,08 / 47,15 tok/s
  (médiane **47,52**), prefill médian **48,29** tok/s et TTFT médian
  **0,4973 s** ; sortie complète identique, preuve
  `build/rust-perf-07-candidate.jsonl`.
- Le saut decode est important mais la baseline immédiate a dérivé pendant les
  séries sur batterie. État encore **préliminaire** : relancer RUST-PERF-05 puis
  le candidat afin de quantifier le gain alterné avant validation.
- Première alternance a révélé une dérive majeure indépendante du patch : le
  binaire PERF-05 est lui aussi monté à **47,99 tok/s** médian, puis le candidat
  relancé juste après est retombé à **34,25 tok/s**. Batterie 83 %, débranchée ;
  `pmset -g therm` ne rapporte aucun warning, mais ces deux fenêtres ne sont pas
  comparables. Preuves `build/rust-perf-07-baseline-recheck.jsonl` et
  `build/rust-perf-07-candidate-recheck.jsonl`.
- État **non concluant** : effectuer une seconde mesure PERF-05 sous le régime
  ralenti actuel. Si elle rejoint ~34 tok/s, ne revendiquer aucun gain PERF-07 ;
  si elle reste ~48, retirer le lazy decode comme régression.
- Seconde mesure du binaire PERF-05 sous le même régime : decode chaud 47,23 /
  47,90 / 46,10 tok/s (médiane **47,23**), prefill médian **48,12** tok/s et
  TTFT médian **0,4990 s** ; preuve
  `build/rust-perf-07-baseline-recheck-2.jsonl`. Le baseline reste donc proche
  de 48 tok/s alors que le candidat relancé était à 34,25 tok/s.
- Décision : **rejet et retrait** du lazy decode. Construire un graphe modèle
  jusqu'à l'argmax est instable/coûteux après retrace ; le premier résultat à
  47,52 tok/s était une coïncidence de la dérive observée aussi sur le baseline.
  Le meilleur code validé reste RUST-PERF-05.

### OPT-2026-09-12-RUST-PERF-08 — Broadcast MoE sans copies comme le Python — validé, code local

- Hypothèse : le chemin Python forme les activations gate/up routées avec
  `broadcast_to(...).reshape(...)`, donc une vue sans copie. Le Rust concatène
  actuellement `2 × top_k` clones du token dans chaque couche MoE, créant une
  opération et un buffer inutiles avant chaque expert QMV. Porter l'opération
  MLX native `broadcast_to` doit réduire decode, TTFT et scratch sans changer
  un calcul numérique.
- Baseline : binaire RUST-PERF-05 sauvegardé ; dernière série stable decode
  médian 47,23 tok/s, prefill 48,12 tok/s, TTFT 0,4990 s. Même Qwen 24/32,
  un warmup + trois tours, batterie 83 % ou moins et débranchée, thermique non
  mesuré. Preuve candidate prévue `build/rust-perf-08-candidate.jsonl`.
- Qualité prévue : smoke `broadcast_to`, logits `1,2` strictement identiques et
  sortie complète identique. État : aucun résultat candidat.
- Smoke GPU réussi ; logits `1,2` et sortie complète strictement identiques au
  baseline (SHA256 logits commun
  `ae5f577e91d448fbb78b8cb88f05a6e6a1eee6bdfc2e88e70958e0990bd48243`).
  Première série candidate chaude : decode 47,86 / 45,06 / 47,81 tok/s
  (médiane **47,81**), prefill médian **46,05** tok/s, TTFT médian
  **0,5215 s** ; preuve `build/rust-perf-08-candidate.jsonl`.
- Face à la dernière baseline à 47,23 tok/s le decode ne gagne que 1,24 % et
  prefill/TTFT baissent d'environ 4 %, donc résultat **non concluant**. Relancer
  le binaire PERF-05 immédiatement avant décision ; aucun gain mémoire n'est
  revendiqué sans mesure de scratch MLX.
- Baseline immédiate suivante a de nouveau changé de régime : decode médian
  **34,55** tok/s, prefill **34,54** tok/s, TTFT **0,6950 s**, preuve
  `build/rust-perf-08-baseline-recheck.jsonl`. La machine alterne donc des
  plateaux ~34 et ~48 tok/s sans warning thermique, rendant la comparaison 32
  tokens invalide. Protocole complémentaire décidé avant exécution : pour
  baseline puis candidat, un warmup 64 tokens et une génération mesurée jusqu'à
  128 tokens, afin de comparer après montée en fréquence sur une fenêtre plus
  longue.
- Série soutenue baseline : warmup 64 tokens à 34,31 tok/s, puis 128 tokens à
  **34,05 tok/s** decode, **33,78 tok/s** prefill et **0,7116 s** TTFT. Série
  soutenue candidate : warmup 64 tokens à 34,69 tok/s, puis 128 tokens à
  **34,32 tok/s** decode (**+0,81 %**), **35,35 tok/s** prefill (**+4,64 %**)
  et **0,6793 s** TTFT (**−4,54 %**). Preuve brute commune
  `build/rust-perf-08-sustained.jsonl` ; batterie, modèle, prompt et options
  identiques, baseline immédiatement avant candidat.
- Décision : **validé, code local**. Conserver la vue MLX employée par le moteur
  Python : elle supprime une concaténation et ne régresse pas la charge longue.
  Le gain decode est modeste et aucun gain RAM n'est revendiqué, car la métrique
  disponible ne mesure pas séparément les buffers scratch. Logits et texte sont
  strictement identiques. App installée et publication inchangées.

### OPT-2026-09-12-RUST-PERF-09 — Sortie/réduction MoE fusionnée comme le Python — rejeté

- Hypothèse : le Python applique `@mx.compile` à l'ensemble Hadamard de sortie,
  échelle par expert, pondération de routage et réduction top-k. Le Rust expose
  ces étapes comme une chaîne d'opérations génériques distinctes dans
  `finish_and_reduce`. Porter exactement cette frontière de compilation doit
  réduire les dispatchs et buffers intermédiaires de chaque couche MoE, surtout
  au decode `M=1`, sans changer les kernels QMV ni le résultat numérique.
- Baseline : runtime RUST-PERF-08 sauvegardé (SHA256
  `b9ffd7dcb5f73e9f52db8335e4c3c55f04f2f3d97a2fbb29b3add23c6fc44f3b`),
  série soutenue 128 tokens à 34,32 tok/s decode, 35,35 tok/s prefill et
  0,6793 s TTFT. Même Qwen, prompt, options et batterie débranchée ; comparer
  baseline puis candidat sur 64 tokens de warmup et 128 tokens mesurés.
- Qualité prévue : tests Rust, logits `1,2` et texte strictement identiques au
  binaire sauvegardé. État : aucun résultat candidat.
- Build et smoke GPU réussis ; logits `1,2` strictement identiques au baseline
  (2 978 940 octets, SHA256 commun
  `ae5f577e91d448fbb78b8cb88f05a6e6a1eee6bdfc2e88e70958e0990bd48243`).
  Série soutenue baseline : warmup 64 à 34,73 tok/s, puis 128 tokens à
  **34,37 tok/s** decode, **34,97 tok/s** prefill et **0,6872 s** TTFT.
  Candidat : warmup 64 à 34,37 tok/s, puis 128 tokens à **34,15 tok/s** decode
  (**−0,65 %**), **34,75 tok/s** prefill (−0,63 %) et **0,6908 s** TTFT
  (+0,53 %). Texte strictement identique ; preuve
  `build/rust-perf-09-sustained.jsonl`.
- Décision : **rejet et retrait**. La compilation explicite de cette chaîne ne
  réduit pas le coût du graphe Rust déjà différé et ajoute une petite régression.

### OPT-2026-09-12-RUST-PERF-10 — Isoler le gain des blocs récurrents Python compilés — validé, diagnostic

- Hypothèse : les QMV/mapped-QMV, split-K, regroupements et transformations MoE
  Rust correspondent désormais au chemin Python. La différence structurante
  restante au decode Qwen est `compile_recurrent_layers`, qui compile chaque
  bloc Gated DeltaNet avec son état explicite. Mesurer le Python avec puis sans
  `MLXL3_COMPILED_RECURRENT_LAYERS` quantifie la part réellement récupérable
  avant tout port complexe.
- Baseline : référence Python RUST-PERF-03 à **53,40 tok/s** decode, 322,62 tok/s
  prefill et 416,25 ms TTFT, même Qwen et protocole 134/32. Répéter dans le même
  processus de benchmark avec compilation activée puis désactivée, batterie
  débranchée ; aucune modification de poids ni de sampling.
- Qualité prévue : texte greedy identique ; ce test est diagnostic et ne modifie
  ni moteur Rust, ni app. État : aucun résultat.
- Mesure dans les mêmes conditions : Python compilé, decode médian
  **48,37 tok/s**, prefill **324,70 tok/s**, TTFT **413,72 ms** ; Python sans
  compilation récurrente, decode **41,51 tok/s**, prefill **285,48 tok/s**,
  TTFT **470,48 ms**. Pics MLX identiques à 12,43 GB et sorties greedy
  identiques. Preuves `build/rust-perf-10-python-compiled.json` et
  `build/rust-perf-10-python-uncompiled.json`.
- Conclusion diagnostic : la compilation explique **+16,50 %** de decode,
  +13,74 % de prefill et −12,07 % de TTFT sur cette fenêtre. Le runtime Rust
  PERF-08 atteint déjà 47–48 tok/s sur son palier rapide, donc son QMV est au
  niveau du Python compilé actuel ; le goulet massif restant est son prefill
  token-par-token. État : **validé, diagnostic seulement**, aucun code intégré.

### OPT-2026-09-12-RUST-PERF-11 — Synchronisation Qwen par blocs au prefill — rejeté

- Hypothèse : le Rust synchronise les logits après chaque token de prompt alors
  que les états GDN/KV créent déjà les dépendances correctes dans le graphe MLX.
  Ne synchroniser que le dernier logits de petits blocs doit amortir les barrières
  CPU/GPU sans changer le calcul, avant le port beaucoup plus large du QMM multi-row.
- Matrice prévue : blocs de 2, 4, 8 puis 16 tokens, même Qwen et prompt de 134
  tokens, 32 tokens générés, un warmup et trois mesures ; arrêter/retirer une
  variante si elle régresse, change les logits ou augmente excessivement la RAM.
  Baseline Rust PERF-08 sauvegardée ; référence soutenue récente 34,37 tok/s
  decode et 34,97 tok/s prefill, mais le critère principal de cette série est le
  prefill alterné sous le même état machine.
- Qualité prévue : logits `1,2`, texte greedy et état final strictement identiques.
  Prototype piloté par `MLXL3_RUST_PREFILL_CHUNK`, à retirer ou figer après choix.
  État : aucun résultat candidat.
- Logits imposés `1,2` strictement identiques au baseline (SHA256 commun
  `ae5f577e91d448fbb78b8cb88f05a6e6a1eee6bdfc2e88e70958e0990bd48243`).
  Sur prompt de 212 tokens, bloc 1 chaud : **47,37 tok/s** prefill,
  **47,13 tok/s** decode et **4,4757 s** TTFT. Bloc 2 : **42,83 tok/s**
  prefill (−9,58 %), **33,54 tok/s** decode (−28,83 %) et **4,9500 s** TTFT
  (+10,60 %), sortie greedy identique. Preuve
  `build/rust-perf-11-matrix.jsonl`.
- Décision : **rejet et retrait**. Le graphe récurrent inter-token plus grand
  provoque un retrace coûteux puis fait retomber le GPU sur le palier lent.
  Les variantes 4/8/16 ont été intentionnellement interrompues avant mesure,
  puisque leur hypothèse est strictement la même et leur graphe encore plus
  grand. Le prochain gain prefill exige un vrai chemin QMM multi-row, pas une
  accumulation de QMV token-par-token.

### OPT-2026-09-12-RUST-PERF-12 — QMM TensorOps EXL3 multi-token en Rust — validé

- Hypothèse : le prefill Rust reste limité à une suite de QMV `M=1` (~47 tok/s)
  alors que le Python sélectionne son QMM TensorOps M5 à partir de 24 lignes
  (~325 tok/s end-to-end). Porter d'abord le kernel QMM dense existant, sans
  réinventer son algorithme, doit fournir la primitive multi-row requise avant
  la généralisation des couches Qwen et du MoE segmenté.
- Première portée : `Exl3Linear` dense, lignes multiples, M5/macOS compatible
  TensorOps ; garder QMV inchangé pour `M=1`. Microbenchmark de matrices réelles
  Qwen sur M=32/64/128, puis comparaison numérique QMM contre une référence
  Python/EXL3 et contre les QMV ligne par ligne. Aucun gain end-to-end ne sera
  revendiqué avant intégration du modèle complet.
- Baseline : prefill Rust Qwen **47,37 tok/s** sur 212 tokens ; Python actuel
  **324,70 tok/s** sur 134 tokens. Batterie débranchée, M5, MLX 0.32.2.
  Contrôles : mêmes formes/dtypes, sorties finies, tolérances FP16 documentées,
  commandes et mesures brutes conservées. État : aucun code ni résultat.
- Premier build réussi, mais la validation a été **interrompue avant le kernel
  candidat** : le nouveau cas du script appelait par erreur l'oracle mono-ligne
  `qmv_exl3` avec une matrice M32, qui l'a correctement rejetée. Corriger
  l'import/appel vers `qmm_exl3` puis relancer ; aucune mesure ni conclusion de
  qualité issue de ce passage.
- Validation corrigée : `python native/check_parity.py --mlx` passe **178 cas**,
  dont les nouvelles matrices TensorOps M=32, K=1..8 et codebooks 0..2. Les
  sorties Rust et Python ont les mêmes motifs binaires FP16 (`uint16`) sur tous
  ces cas. Le kernel compile et s'exécute donc correctement sur le M5 ; état :
  **prototype local validé numériquement**, pas encore intégré au prefill Qwen
  end-to-end et aucun gain modèle revendiqué à ce stade.
- Intégré ensuite au modèle complet par PERF-13. État final : **validé et
  intégré localement** ; les gains end-to-end sont consignés ci-dessous.

### OPT-2026-09-12-RUST-PERF-13 — Prefill Qwen multi-token QMM — validé

- Hypothèse : le principal écart restant vient du prefill Rust qui exécute le
  modèle token par token et ne peut donc jamais sélectionner le QMM TensorOps.
  Faire traverser un bloc de 32 tokens dans les projections, l'attention, le
  Gated DeltaNet et le MoE doit supprimer cette sérialisation sans modifier le
  chemin decode M=1.
- Changement prévu : réutiliser le QMM TensorOps validé par PERF-12 pour les
  projections EXL3 groupées et séparées ; généraliser uniquement les formes
  temporelles déjà supportées par le kernel GDN et les kernels MoE mappés ;
  conserver le chemin mono-token actuel pour le decode.
- Baseline end-to-end : Qwen Rust **47,37 tok/s prefill**, **47,13 tok/s
  decode** sur 212 tokens ; Python actuel **324,70 tok/s prefill**, **48,37
  tok/s decode** sur son protocole 134 tokens. M5, MLX 0.32.2, batterie.
- Protocole : build/tests Rust, parité primitive, puis benchmark CLI avec le
  même modèle et le même prompt 212 tokens. Contrôles : sortie finie, cache
  causal et états GDN valides, decode non régressé ; mesures alternées si le
  plateau thermique change. État : **en cours**, aucun résultat.
- Première commande de contrôle **interrompue avant compilation** : elle visait
  à tort `native/Cargo.toml`, alors que le manifeste est à la racine. Aucun code
  ni kernel n'a été exécuté par ce passage ; relancer avec `Cargo.toml`.
- Le build corrigé passe, avec un avertissement de paramètre devenu inutile
  après factorisation (retiré aussitôt). La parité n'a pas démarré car la
  commande remplaçait `PATH` au lieu de le préfixer et ne trouvait plus
  `python`; aucun résultat kernel supplémentaire issu de ce passage.
- La vue QMM des poids groupés est maintenant contrôlée elle aussi : build
  release réussi puis `native/check_parity.py --mlx` passe **187 cas**, dont 9
  nouveaux cas groupés M=32 (K=2/3/4, trois codebooks), avec égalité bit-à-bit
  FP16 face aux projections Python contiguës. L'avertissement `rust-objcopy`
  reste limité au strip optionnel (`libLLVM.dylib` absent) ; le binaire produit
  et tous les contrôles s'exécutent. État : primitive dense/groupée validée,
  intégration modèle end-to-end encore en cours.
- Premier lancement end-to-end après intégration (prompt CLI court, 8 tokens de
  sortie) : **5,6 tok/s prefill**, **15,5 tok/s decode**, **4297 ms TTFT**. Ce
  passage inclut la compilation à froid de toutes les nouvelles variantes QMM
  par forme et n'est donc pas comparable à la baseline chaude ; résultat
  **non concluant**, à répéter à chaud puis sur le prompt 212 tokens. La sortie
  est finie et le modèle ne crashe pas.
- Mesure comparable dans un bridge résident, après warmup, trois répétitions du
  prompt exact de 212 tokens et 32 tokens greedy : médiane **154,09 tok/s
  prefill** contre 47,37 (**+225,29 %**), **1,3761 s TTFT** contre 4,4757 s
  (**−69,25 %**) et **49,17 tok/s decode** contre 47,13 (**+4,33 %**). Les trois
  répétitions donnent le même SHA256 de texte que la baseline PERF-11 :
  `5aed1d0102507d0399f27be1efab3b223301bde26a23adcf8ecd537ffe38434c`.
  Pic MLX inchangé à **13,0644 GB**. Commande :
  `python3 benchmarks/benchmark_bridge.py <Qwen> --native-binary
  target/release/mlxl3-rs --max-tokens 32 --repeats 3` avec le filler PERF-11
  répété 14 fois. M5, MLX 0.32.2, batterie, thermique non contrôlée.
- Décision : **validé, code local**. Le prefill Qwen utilise des blocs QMM de
  32 tokens ; les résidus <24 et le decode gardent le chemin QMV mono-token.
  L'attention causale, les états GDN et le MoE multi-token sont validés par le
  texte greedy strictement identique. Publication de ce lot encore à faire.
- Contrôle différentiel étendu après le benchmark : build release réussi et
  `native/check_parity.py --mlx` passe **189 cas** bit-à-bit, incluant désormais
  le Gated DeltaNet T=32 avec état initial non nul et le routeur MoE 32×256.
  L'avertissement de strip `rust-objcopy` reste non bloquant et inchangé.
- Suite finale locale : **18 tests unitaires passés** (5 GPU explicitement
  ignorés), test sampler passé, **14 contrats passés**, doc-tests passés et
  `git diff --check` propre. État : prêt à pousser sur
  `codex/rust-performance` ; aucune app installée ni release produite.

### OPT-2026-09-12-RUST-PERF-14 — Taille de bloc Qwen QMM — validé

- Hypothèse : le bloc conservateur de 32 tokens laisse du coût de lancement et
  de routage MoE non amorti. Des blocs de 64 puis 128 peuvent augmenter le
  prefill sans changer les kernels ni le decode ; arrêter dès régression.
- Baseline PERF-13, même bridge/prompt 212/32 et trois répétitions : **154,09
  tok/s prefill**, **49,17 tok/s decode**, **1,3761 s TTFT**, texte SHA256
  `5aed1d...934c`. Pic **13,0644 GB**.
- Protocole : changer uniquement la constante de chunk, build release, warmup
  puis trois répétitions ; contrôler le hash greedy, le pic et le decode. M5,
  MLX 0.32.2, batterie, thermique non contrôlée. Premier candidat : 64.
  État : **en cours**, aucun résultat candidat.
- Bloc 64, trois répétitions : médiane **112,99 tok/s prefill**, **32,81 tok/s
  decode**, **1,8771 s TTFT**, hash et pic inchangés. Le decode simultanément
  tombé de 49 à 33 tok/s montre un changement de palier machine ; comparaison
  brute **non concluante**. Revenir immédiatement à 32 et mesurer sous le même
  palier avant toute décision ; 128 n'est pas lancé à ce stade.
- Retour immédiat au bloc 32 sous le même palier bas : médiane **102,29 tok/s
  prefill**, **32,95 tok/s decode**, **2,0728 s TTFT**, hash/pic inchangés.
  Comparaison alternée valide donc le bloc 64 à **+10,46 % prefill** et
  **−9,44 % TTFT**, avec −0,43 % decode (bruit). Tester maintenant 128 sous le
  même protocole ; 64 est le meilleur candidat conservé jusque-là.
- Bloc 128 : les trois répétitions passent de **111,92 à 191,25 puis 228,76
  tok/s prefill**, pendant que le decode remonte de 31,60 à 45,20 tok/s. Hash
  et pic inchangés. La transition de palier en plein processus empêche une
  comparaison propre ; résultat provisoirement **non concluant**. Revenir à 64
  immédiatement pour obtenir une référence au palier remonté.
- Bloc 64 remesuré au palier haut : médiane **169,26 tok/s prefill**, **48,63
  tok/s decode**, **1,2528 s TTFT**, hash/pic inchangés. Face au bloc 32 au même
  palier (154,09/49,17/1,3761), cela confirme **+9,85 % prefill** et **−8,96 %
  TTFT**, avec −1,10 % decode compatible avec le bruit. Remesurer 128 maintenant
  que le palier est stable.
- Bloc 128 au palier haut stable : médiane **235,68 tok/s prefill**, **48,63
  tok/s decode**, **0,8998 s TTFT**, hash/pic inchangés. Face à 64 : **+39,24 %
  prefill**, **−28,18 % TTFT**, decode inchangé à <0,01 %. Une cause simple est
  aussi éliminée : 128 découpe 212 en 128+84, tous deux QMM, tandis que 64 laisse
  un résidu de 20 sur le chemin token-par-token. Tester 256 (un bloc de 212)
  avant de figer la valeur.
- Bloc 256 sur 212 tokens : médiane **242,23 tok/s prefill**, **48,39 tok/s
  decode**, **0,8755 s TTFT**, hash/pic inchangés, soit encore +2,78 % prefill
  et −2,70 % TTFT face à 128 (decode −0,49 %, bruit). Sur un second prompt de
  **1018 tokens**, bloc 256 : médiane **231,93 tok/s prefill**, TTFT 4,3896 s,
  hash stable et pic inchangé ; le decode court traverse encore un changement
  de palier et n'est pas utilisé. Tester 512 sur ces 1018 tokens.
- Bloc 512 sur 1018 tokens : médiane brute **221,93 tok/s prefill**, TTFT
  4,5875 s, hash/pic inchangés, mais le decode chute simultanément de 43,38 à
  **27,59 tok/s** (premier run 6,19), signal d'un nouveau changement de palier.
  Résultat **non concluant** ; revenir à 256 et comparer immédiatement. Le bloc
  512 n'est pas conservé sans A/B au même palier.
- Retour bloc 256 sur 1018 tokens : médiane **236,81 tok/s prefill**, **41,31
  tok/s decode**, **4,2990 s TTFT**, hash/pic inchangés. Malgré les variations
  de fréquence, 256 dépasse 512 de **+6,71 % prefill** et garde un decode bien
  supérieur sur cette alternance ; 512 est rejeté.
- Décision : **bloc 256 validé et intégré**. Sur le prompt court comparable il
  améliore PERF-13/32 de 154,09 à 242,23 tok/s (**+57,20 %**) et le TTFT de
  1,3761 à 0,8755 s (**−36,38 %**), sans changement de hash, de pic mémoire ni
  de chemin decode. Build release validé ; publication encore à faire.

### OPT-2026-09-12-RUST-PERF-15 — QMM MoE segmenté par expert — en cours

- Hypothèse : le prefill Rust trie déjà implicitement les mêmes routes mais
  exécute encore un QMV expert par slot. Le moteur Python trie les routes par
  expert et réutilise chaque tuile de poids décodée pour toutes les lignes du
  segment. Porter ce chemin existant doit fermer une partie de l'écart entre
  **242,23 tok/s Rust** et **324,70 tok/s Python**, sans modifier le decode M=1.
- Changement prévu : réutiliser le kernel TensorOps segmenté Python, construire
  sur GPU l'ordre, son inverse et la table de segments, puis appliquer gate/up
  et down aux routes triées. Aucun aller-retour CPU et aucun nouvel algorithme.
- Baseline : bloc 256, prompt exact de 212 tokens, 32 tokens greedy, trois
  répétitions chaudes : **242,23 tok/s prefill**, **48,39 tok/s decode**,
  **0,8755 s TTFT**, pic **13,0644 GB**, hash texte
  `5aed1d0102507d0399f27be1efab3b223301bde26a23adcf8ecd537ffe38434c`.
- Protocole : parité primitive bit-à-bit avec le chemin Python segmenté sur
  routes répétées, puis build/tests et benchmark résident identique. Garder le
  chemin mappé actuel pour moins de 24 lignes et pour tout M=1 ; retirer le
  candidat s'il change le texte, le pic ou régresse le prefill alterné.
- Environnement : Apple M5, MLX 0.32.2, batterie, thermique non contrôlée.
  État : **en cours**, aucun résultat candidat.
- Premier contrôle interrompu avant compilation : `cargo fmt --check` a détecté
  uniquement la mise en forme de la constante de bloc 256 déjà intégrée dans
  `main.rs`. Aucun kernel candidat ni benchmark n'a été exécuté. Appliquer le
  formateur officiel puis reprendre le même build ; protocole inchangé.
- Build release après formatage : réussi. L'avertissement `rust-objcopy` reste
  le strip optionnel déjà documenté (`libLLVM.dylib` absent) ; le binaire est
  produit. Aucun résultat numérique ni débit n'est encore attribué au kernel.
- Parité primitive réussie : `native/check_parity.py --mlx` passe **190 cas**,
  dont le nouveau SwitchGLU segmenté sur 64 tokens, quatre experts et top-2.
  La sortie complète est identique bit-à-bit FP16 au moteur Python segmenté ;
  les 189 cas antérieurs restent exacts. Passer au benchmark modèle résident.
- Premier benchmark modèle 212/32, trois répétitions : la première inclut la
  compilation des nouvelles variantes (**124,00 tok/s**), puis les deux tours
  chauds atteignent **450,02** et **449,59 tok/s prefill**. Médiane **449,59
  tok/s**, soit **+85,61 %** face au bloc 256 à 242,23 tok/s ; TTFT médian
  **0,4718 s** contre 0,8755 s (**−46,11 %**). Texte strictement identique,
  hash `5aed1d...934c`, et pic MLX inchangé à **13,0644 GB**. Decode médian
  **45,14 tok/s** ; le chemin M=1 n'appelle aucun nouveau code, et la baisse
  brute face à 48,39 suit les paliers machine déjà documentés, sans causalité
  attribuable. Preuve `build/rust-perf-15-candidate.json`.
- Contrôle suivant enregistré avant exécution : prompt de **1018 tokens**
  (filler PERF-14 répété 76 fois), mêmes 32 tokens greedy et trois répétitions
  résidentes. Exiger hash constant et comparer au bloc 256 à **236,81 tok/s** ;
  cela vérifie quatre blocs successifs et l'absence de gain limité au petit cas.
- Contexte 1018/32 : après le premier tour de compilation à 260,80 tok/s, les
  deux tours chauds atteignent **530,74** et **531,29 tok/s prefill** ; médiane
  **530,74 tok/s**, soit **+124,12 %** face au bloc 256 à 236,81. TTFT médian
  **1,9183 s** contre 4,2990 s (**−55,38 %**), decode médian 46,58 tok/s et pic
  inchangé. Les trois hashes 32 tokens sont identiques entre eux
  (`af6d4bf5...e8770fb`), mais l'ancien contrôle avait seulement 8 tokens :
  comparaison directe impossible. Preuve `build/rust-perf-15-long.json`.
- Contrôle qualité complémentaire enregistré : relancer exactement le même
  prompt avec 8 tokens ; le hash doit rester `8e004879...d19cf` avant de valider.
- Contrôle 1018/8 réussi : trois tours à **528,17 / 529,45 / 529,38 tok/s
  prefill**, hash exact historique `8e0048794f2135a30e5dd2736936612464d9eadba035d5748aa535ce4f4d19cf`
  à chaque fois, pic inchangé et decode médian **46,69 tok/s**. Preuve
  `build/rust-perf-15-long-quality.json`.
- Décision : **validé, code local**. Le prefill chaud atteint **449,59 tok/s**
  sur 212 tokens et **529,38 tok/s** sur 1018 tokens, contre respectivement
  242,23 et 236,81 avant segmentation. Le decode M=1 reste inchangé dans le
  code, la parité primitive et les hashes end-to-end passent, et la RAM poids
  rapportée ne bouge pas. Lancer la suite complète avant publication.
- Suite Rust réussie : **18 tests unitaires passés**, 5 GPU ignorés comme
  prévu, sampler passé, **14 contrats passés**, doc-tests et clippy strict
  réussis. La commande composée s'est ensuite arrêtée sur un ancien nom de
  script `native/check_sampler.py` qui n'existe pas ; aucun test réel n'a
  échoué et les contrôles sampler/contrats venaient déjà de Cargo. Reprendre
  seulement format/diff puis publier le lot validé.
- Contrôle final après garde de compatibilité (>256 experts conserve le chemin
  mappé) : build release réussi, parité **190/190** bit-à-bit et `git diff
  --check` propre. Le warning de strip optionnel reste inchangé. État final :
  **validé, prêt à publier** sur `codex/rust-performance` ; app installée et
  release inchangées.
