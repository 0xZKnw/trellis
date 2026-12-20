# Rust · modèles natifs — 2026-09-12

[Journal du mois](../2026-09.md) · [Recherches](../README.md)

### OPT-2026-09-12-RUST-01 — Port natif Rust/Metal — socle validé, migration en cours

- Demande : réécriture Rust sur une nouvelle branche GitHub. Branche
  `codex/rust-rewrite`, base `de318a8`, checkout isolé `../mlxl3-rust`.
- Hypothèse : une orchestration native peut réduire le coût CPU ; aucun gain
  de decode, prefill, TTFT ou RAM n'est établi par le changement de langage.
- Antécédents lus : journal complet, audit-runtime-2026-09-04 et roadmap decode.
  Les shaders MSL existants restent la référence ; ne pas changer leur calcul
  et leur ordonnanceur simultanément pour revendiquer un gain.
- Premier contrôle : codec CPU Rust (K=1..8, trois codebooks), lecture des
  checkpoints sans allocation GPU, registre compatible, découpage thinking,
  puis packing/décodage/QMV Metal appelés directement par Rust sans Python.
- Protocole : tests CPU déterministes, parité différentielle Python/Rust,
  tests Metal sur M5 avec erreurs propagées, tests CLI en dossiers temporaires.
  Aucun benchmark modèle complet avant les architectures et caches natifs.
- Environnement : M5/macOS local, Rust stable installé sans changer le PATH
  du shell. Versions exactes et résultats à consigner après exécution.
- Résultats/performance : non mesurés. Intégration : chantier de branche ;
  moteur de production, modèles et app installée inchangés.
- Première validation : cinq tests unitaires CPU puis test GPU exhaustif des
  196 608 codewords, K=1..8 pack/unpack réussis. Release compilée Rust 1.98.1.
  Douze contrats checkpoint/registre/CLI supplémentaires réussis. Pas de mesure
  de débit. Le test différentiel Python+Metal suivant est interrompu au premier
  accès GPU par le nouveau sandbox (`no Metal device`) ; relance hors sandbox
  nécessaire pour cette validation matérielle, mêmes données et même code.
- Checkout déplacé dans `work/mlxl3-rust` pour respecter les droits d'écriture
  actuels, branche inchangée. Route native MLX étudiée : libmlx 0.32.2 déjà
  installée, aucune dépendance Python du dylib. FFI mince Rust/C++ en cours
  pour conserver les kernels/fusions de production lors du portage modèle.
- Contrôle différentiel direct Metal, relancé avec accès GPU : **124 cas
  réussis**, comprenant 196 608 codewords CPU, tous K pack/unpack, codecs GPU
  et 72 QMV non nuls en FP16. Comparaison bit-à-bit avec les références Python.
  Le risque de différence FMA MUL1 trouvé à la lecture n'est pas reproduit dans
  cette matrice exécutée avec le compilateur Metal actuel. Pas un test modèle.
- Port du registre : parent relatif/override vide corrigés, CRLF coupé entre
  fragments corrigé dans Rust et dans la référence Python sur cette branche.
  **14 contrats Rust** et **10 parités de streaming Python/Rust** réussis.

### OPT-2026-09-12-RUST-02 — Couches et LFM2 via MLX natif — parité LFM2 validée

- Objectif : supprimer Python de l'orchestration, réutiliser les sources QMV
  de production à l'identique via libmlx 0.32.2 et une FFI Rust/C++ limitée.
  Aucun nouveau kernel mathématique pour revendiquer artificiellement un gain.
- Baseline : branche Python de `de318a8`, mêmes poids/sources MSL/MLX local.
  Candidat : feature Rust `mlx`, couches EXL3 sérialisées et architecture LFM2
  dense. Qwen, Gemma, quantification et GUI ne sont pas encore portés.
- Protocole : comparaison bit-à-bit de projections synthétiques tous K/CB,
  puis tokens imposés LFM2.5-1.2B-Thinking EXL3 4bpw, logits et caches à chaque
  étape. Première vérification token-par-token des deux côtés ; ce n'est pas
  une comparaison du prefill groupé Python à un nouveau prefill Rust.
- Conditions : même M5/macOS/MLX ; les tests matériels exigent accès Metal hors
  sandbox. Contexte/longueur imposés dans les commandes de preuve. Aucun gain
  de performance et aucune parité modèle encore établis à cette étape.
- Smoke GPU FFI `array::tests::native_array_and_kernel_smoke` : réussi,
  incluant transpose non contiguë, matmul, conversion FP16, kernel et erreurs.
  Build complet ensuite bloqué par `metal::device_info` non exporté du dylib ;
  détection M5 déplacée vers Metal natif. Validation complète à reprendre.
- Build `mlx,chat` réussi avec cible macOS 26.2. `check_parity.py --mlx`
  réussit **92 cas exacts** : 20 codecs CPU et 72 projections complètes
  (128×128, 1024×512, 2048×128 ; K1..8 × CB0..2, split-K inclus).
  Cinq tests tokenizer réussis dont prompt, IDs et décodage strictement égaux
  à Transformers pour une conversation LFM2.5-1.2B multilingue de quatre tours.
  Prochaine validation : modèle complet, huit tokens imposés du protocole.
- Première parité modèle : **rejetée**, step 0, cache couche 10 (7 octets
  différents sur 1024, écarts d'un bit). L'ordre lexicographique visitait 10
  avant 2 : correction du diagnostic pour identifier la première couche
  divergente en ordre d'exécution. Ce n'est pas une tolérance assouplie.
- Tri corrigé : couches 0..9 exactes, première divergence confirmée couche 10.
  Hypothèse : QKV groupé Python choisit un split-K différent des projections
  Rust séparées (512 sorties K/V vs 3072 groupées). Diagnostic une fois avec
  groupement Python désactivé ; son succès ne vaudrait pas parité production.
- Diagnostic confirmé : tous les logits et caches exacts au premier token
  sans groupement Python. Port du groupement QKV et de son shader mapped
  inchangé ; même split-K et même profondeur SIMD que la baseline groupée.
  Revalidation prévue des huit tokens contre production (groupement actif).
- **Validé numériquement** : groupement QKV natif intégré, huit tokens
  `1,2,3,19,225,4096,17,7`, tous logits et états KV/ShortConv bit-à-bit égaux
  au moteur Python de production. `cargo clippy --features mlx,chat
  --all-targets -- -D warnings` réussi. Preuve reproductible :
  `PYTHONPATH=src .venv/bin/python native/check_model_parity.py MODEL
  --binary target/debug/mlxl3-rs` (Python du dépôt parent pour ce worktree).
- Prochain contrôle fonctionnel : build release, génération greedy CLI sur
  le même LFM2, conversation suivie et `/clear`. Timing affiché expérimental,
  pas de benchmark comparable ni de gain revendiqué (prefill séquentiel).
- Chat réel : première réponse achevée « Bonjour. », 180 tokens, streaming
  thinking/réponse correct. Deux tours puis `/clear` et `/exit` réussis ; le
  second tour mentionne le prénom du premier mais atteint la limite 256.
  26 tests Rust passés (12 unitaires + 14 contrats), 11 checks Python passés.
  Le garde de provenance avait d'abord échoué sur un seul saut de ligne final ;
  ignore désormais uniquement les espaces/sauts finaux, pas le contenu des shaders.
- Extension de validation : 42 projections groupées K1..6/8 × trois CB × deux
  formes (dont QKV 2048/512/512) contre production ; 72 projections simples
  répétées pour vérifier l'intégration. Contrôle des arrêts Unicode ajouté au
  tokenizer ; génération CLI vidant le suffixe UTF-8 à la limite de tokens.
- Matrice étendue **validée : 134 cas exacts** (20 CPU + 72 projections
  simples + 42 groupes, chacun comprenant deux/trois sorties). Arrêts Unicode
  testés à chaque position d'une chaîne accentuée avec emoji : réussite.
  Inspection I16 de trellis ajoutée comme dans Python, avec contrat dédié ;
  bornes de grilles Metal protégées contre l'overflow.
- Contrôle de généralisation prévu : LFM2.5-2.6B EXL3 4bpw, mêmes huit tokens
  imposés, mêmes checks logits/caches, pour ne pas valider une seule taille.
- Généralisation **validée** : LFM2.5-2.6B EXL3 4bpw, huit étapes, tous les
  logits et tous les états bit-à-bit exacts contre production. Aucun changement
  spécifique de modèle requis. Clippy complet revalidé après les derniers
  gardes de bornes et d'I16. État : moteur Rust expérimental local, pas installé
  dans l'app et aucun gain temporel comparatif revendiqué.
- Vérification finale : 26 tests Rust réussis, lint sans warnings de notre
  code, tests de tokenizer/Unicode et provenance MSL réussis. Dépendance
  `block 0.1.6` signale une incompatibilité future Rust (pas une erreur actuelle).
  Build release actualisé et arrêt borné CLI revalidés avant publication.
  Aucun benchmark GPU ou quantificateur ne reste en cours. Les prochains ports
  (Qwen/Gemma/MoE, prefill groupé, quantification, GUI) restent à réaliser.

### OPT-2026-09-12-RUST-03 — Primitives Qwen3.5 MoE — en cours

- Hypothèse / changement : porter d'abord les deux primitives qui structurent
  le checkpoint local `Qwen3.6-35B-A3B-EXL3-2.49bpw` : mise à jour récurrente
  Gated DeltaNet Dk/Dv=128 et routeur 256→top-8. Réutiliser les shaders de
  production et la FFI MLX existante, sans nouveau backend ni copie CPU.
- Antécédents : `src/mlxl3/recurrent.py`, `src/mlxl3/moe.py`, implémentations
  `mlx_lm.models.qwen3_5` et `gated_delta.py` relues. Le checkpoint est bien
  Qwen3.5-MoE texte : 40 couches (30 linéaires, 10 attention), 256 experts,
  top-8, état récurrent FP32. MTP exclu conformément aux choix précédents.
- Baseline / candidat : Python `load_exl3_model` commit `de318a8` contre
  branche Rust `59ecef4`, mêmes entrées déterministes et même libmlx 0.32.2.
- Protocole prévu : parité bit-à-bit sortie + état GDN sur état nul et non nul,
  puis indices/scores du routeur y compris égalités/NaN ; enfin intégration
  token imposé et comparaison couche par couche. Aucun benchmark avant parité.
- Environnement : M5, macOS 27.0/SDK cible 26.2, GPU local. Résultats : non
  mesurés côté performance. Première étape validée le 12 septembre : le shader
  Gated DeltaNet empaqueté compile via libmlx 0.32.2 et ses sorties FP16 ainsi
  que son état FP32 sont bit-à-bit identiques à `mlx_lm` sur état nul et non
  nul. Commande : `native/check_parity.py --binary target/debug/mlxl3-rs
  --mlx`, 142/142 cas réussis (134 projections existantes + 2 GDN + 6 routeur).
  Le routeur natif restitue exactement indices et scores FP16 avec/sans
  normalisation, y compris égalités, zéros signés et NaN. L'intégration d'une
  couche Qwen complète reste non réalisée. Essai suivant enregistré avant
  modification : porter le QMV expert mappé déjà utilisé par Python (K=2/3/4,
  matrices synthétiques, routes répétées gate/up, sortie brute FP32 puis sortie
  FP16), et exiger la parité bit-à-bit avant le SwiGLU fusionné. Résultat :
  validé bit-à-bit sur les six variantes ; la matrice globale passe désormais
  148/148 cas. Le prochain essai sera le prepare SwiGLU+Hadamard puis la
  réduction pondérée du down, toujours face aux helpers Python inchangés.
  Première compilation interrompue avant benchmark : le générateur Rust des
  sept étages Hadamard avait deux références `str` aux durées de vie distinctes
  lors de leur permutation ; aucune exécution GPU ni mesure. Correction prévue :
  une durée de vie commune, sans changement du shader.
  Deuxième exécution validée : prepare SwiGLU/down et réduction pondérée sont
  bit-à-bit identiques aux helpers MLXL3 Python ; matrice 150/150. Essai suivant
  enregistré : chaîner les deux QMV mappés et ces transforms dans une structure
  `Exl3SwitchGlu`, puis comparer sa sortie finale à `EXL3SwitchGLU` sur un bloc
  synthétique top-2. Résultat : validé bit-à-bit, matrice 151/151 ; le chemin
  expert complet reste entièrement sur MLX/Metal. Aucun benchmark de vitesse
  avant la parité d'une couche réelle. Essai réel enregistré avant modification :
  charger uniquement le MLP MoE de la couche 0 du checkpoint Qwen local, entrée
  FP16 déterministe `[1,2048]`, et comparer sa sortie au même assemblage Python
  (gate dense, top-8, experts EXL3, expert partagé) bit-à-bit ; aucune génération
  ni chargement simultané de deux modèles complets.
  Première compilation de ce jalon interrompue : référence vers un nom de
  scale legacy temporaire dans le loader Rust ; aucune donnée modèle chargée
  et aucune mesure. Correction limitée à posséder la chaîne avant l'appel.
  Deuxième exécution validée le 12 septembre : `native/check_qwen_moe.py`
  compare le MLP MoE réel de la couche 0 et obtient une égalité FP16 bit-à-bit.
  Le script ne matérialise côté Rust qu'une couche d'experts, et aucune mesure
  de débit n'est revendiquée. Prochaine étape : bloc Gated DeltaNet complet de
  couche 0 avec état nul/non nul, avant assemblage des 40 couches. Protocole
  enregistré : deux entrées FP16 déterministes `[1,1,2048]`, mêmes poids réels,
  comparaison bit-à-bit des sorties, du cache convolutionnel FP16 et de l'état
  récurrent FP32 après chaque token ; arrêt au premier désaccord.
  Résultat : validé sur les deux tokens avec égalité bit-à-bit de la sortie et
  des deux caches (`native/check_qwen_gdn.py`). Essai suivant enregistré :
  assembler la couche linéaire 0 complète avec les deux RMSNorm corrigées par
  le sanitizer Qwen (`weight + 1`), les résidus et le MLP MoE déjà validé ; une
  entrée réelle déterministe, comparaison FP16 exacte avant tout benchmark.
  Résultat : couche linéaire 0 validée bit-à-bit, sortie et deux caches inclus
  (`native/check_qwen_layer.py`). Essai suivant enregistré : couche attention
  complète 3 sur deux tokens, RoPE partiel 64/256 à offsets 0 puis 1, caches KV,
  résidus et son MLP MoE ; égalité bit-à-bit requise, débit non mesuré.
  Première exécution interrompue dans l'oracle Python avant calcul : l'API
  `mx.fast.rope` 0.32.2 exige `scale=1.0` explicite. Aucun résultat candidat ;
  protocole inchangé après correction de l'appel de référence.
  Deuxième exécution validée : couche attention 3 exacte sur deux tokens,
  sorties FP16 et caches K/V compris (`native/check_qwen_attention.py`). Les
  deux types de couche du modèle sont donc couverts isolément. Essai suivant
  enregistré : assemblage des 40 couches, embedding/norm/head puis comparaison
  couche par couche et logits pour un token imposé ; surveiller la RAM processus
  pendant le chargement et ne pas lancer de benchmark de vitesse avant parité.
  Premier essai complet rejeté : oracle Python produit en 7,57 s avec empreinte
  mémoire pic rapportée 12,95 GB ; candidat Rust contrôlé en 66,32 s via le
  processus Python de comparaison, mais 239045/248320 logits FP16 diffèrent.
  Les chiffres mémoire du wrapper ne couvrent pas correctement tous les enfants
  et ne sont pas comparables. Aucune conclusion de performance. Diagnostic
  enregistré : tracer les sorties après chaque couche dans deux processus
  successifs et identifier la première divergence, sans modifier les tolérances.
  Une relance du diagnostic a été interrompue avant chargement : `python`
  n'est pas présent dans le `PATH` de ce worktree. Aucun calcul ni résultat ;
  relance inchangée avec l'interpréteur `.venv` absolu du dépôt parent. Cette
  relance localise la première divergence dès `layer_0` : 1 923/2 048 valeurs
  FP16 diffèrent, première valeur 40979 contre 40981 en représentation brute.
  Le test isolé de cette même couche étant exact, la prochaine vérification
  compare son entrée et les chemins exacts des deux oracles avant tout patch.
  Essai enregistré avant modification : inclure l'embedding du token 1 dans
  les deux traces, exiger son égalité bit-à-bit, puis conserver le diagnostic
  couche par couche inchangé. Si l'embedding est exact, comparer les états de
  couche 0 et l'effet des frontières d'évaluation, sans toucher aux kernels.
  Résultat : embedding exact ; la première divergence reste `layer_0` avec
  les mêmes 1 923/2 048 valeurs. Le loader et la sélection de token sont donc
  écartés. Prochaine comparaison : appel réel de `Qwen3_5MoeDecoderLayer`
  contre l'oracle manuel isolé, en inspectant notamment le masque SSM et les
  conversions de dtype ; aucun changement de tolérance ni benchmark prévu.
  Inspection terminée : le masque initial est bien `None` et les dtypes sont
  FP16, mais `fuse_compatible_linear_groups` groupe en production Q/K/V,
  GDN QKV/Z et gate/up partagé. Les oracles isolés et le candidat Rust les
  exécutaient séparément, ce qui explique qu'ils soient exacts entre eux mais
  pas face au modèle chargé. Candidat enregistré : réutiliser `Exl3Group` via
  un seul helper de projections groupées/fallback, puis rerun de la trace dès
  la couche 0 ; exiger ensuite les 40 couches et logits exacts. Premier rerun
  après groupement toujours rejeté, avec exactement 1 923 divergences dès la
  couche 0. Vérification suivante enregistrée : rejouer l'ancien oracle manuel
  sur entrée aléatoire pour confirmer que le groupement Rust est réellement
  sélectionné, puis tracer les sorties internes QKV/Z/MLP face au modèle Python.
  L'oracle aléatoire reste exact après le patch, donc le helper groupé ne casse
  pas ce cas. Sa variante avec l'embedding réel s'est arrêtée avant calcul GPU :
  NumPy ne sait pas importer directement le buffer BF16 brut. Aucun résultat ;
  convertir explicitement par MLX en FP16 comme le loader de production.
  Relance corrigée : sortie et caches de couche 0 toujours exacts sur l'embedding
  réel face à l'oracle manuel. Essai diagnostic suivant enregistré : générer une
  trace Python production avec seulement le groupement GDN QKV/Z désactivé par
  son option existante, puis comparer au même Rust. Cela isole cette fusion sans
  charger deux modèles simultanément ni modifier le candidat. Résultat : même
  divergence couche 0 ; cette fusion est écartée. Un diagnostic ponctuel des
  poids de norme a ensuite trouvé la cause : 1 723/2 048 coefficients de la
  norme d'entrée et 1 576/2 048 de la post-norme diffèrent. Le sanitizer Python
  calcule `BF16 + 1` puis convertit en FP16 ; l'oracle manuel et Rust faisaient
  `BF16 -> FP16` puis `+1`. Candidat enregistré : helper Qwen unique reproduisant
  l'ordre du sanitizer sur toutes les normes concernées (entrée/post, Q/K et
  finale), puis trace complète et logits bit-à-bit ; garder les groupes EXL3
  puisqu'ils reproduisent le graphe de production. Résultat après correction :
  embedding et couches 0 à 4 exacts ; première divergence déplacée à la couche
  linéaire 5, 1 013/2 048 valeurs, première 8974 contre 8972. Le correctif de
  sanitizer est donc validé sur les deux types de couche. Essai suivant
  enregistré : charger seulement la couche 5 Rust, lui fournir exactement la
  sortie Python de la couche 4 et comparer à `layer_5`, puis inventorier K/CB
  de ses projections contre les couches exactes ; caches initiaux nuls.
  Résultat ciblé : même divergence 1 013/2 048, donc l'état des couches
  précédentes est écarté. L'inventaire couche 0/1/2/4/5/6 est identique sur
  les projections structurantes (GDN et partagé K4/MCG, experts K3/MCG).
  Essai suivant enregistré : exposer seulement dans l'opération codec de
  diagnostic les cinq frontières de la couche 5 (norme entrée, GDN, résidu,
  post-norme, MLP), produire les mêmes frontières Python et arrêter à la
  première divergence. Le chemin normal conserve une seule implémentation.
  Première compilation interrompue : la méthode de trace a été insérée sur
  l'autre type de couche portant le même `forward`, donc `LinearLayer::trace`
  est absent. Aucun modèle ni GPU exécuté. Déplacer ce refactor dans
  `LinearLayer` et restaurer l'autre couche, sans changer le protocole.
  Deuxième compilation et trace ciblée réussies : norme d'entrée couche 5
  exacte ; première divergence dans la sortie Gated DeltaNet, 977/2 048
  valeurs (première position 7). Résidu/MLP non interprétés après ce point.
  Essai suivant enregistré : comparer les références Python groupée/non
  groupée déjà produites et tracer QKV/Z, convolution puis update récurrente
  de la GDN couche 5. Cela départage projection, convolution et kernel d'état.
  Résultat : QKV, Z, A/B, convolution, Q/K/V normalisés, beta, softplus, decay,
  sortie récurrente et RMSNorm sont tous exacts. Première divergence à la
  sortie finale de la GDN. Essai suivant enregistré : tracer le produit gated
  FP16 juste avant `out_proj`; s'il est exact, isoler `out_proj`, sinon corriger
  l'ordre précis SwiGLU. Pas de modification du calcul avant ce résultat.
  Résultat : une seule valeur gated diffère sur 4 096 (index 3 242), puis son
  amplification par `out_proj` explique les 977 écarts. Essai suivant enregistré :
  rejouer sur Z/RMS exacts l'expression MLX inline, `nn.silu` compilé et le helper
  Qwen compilé, comparer leurs bits à la référence et au Rust. Corriger ensuite
  la frontière de compilation, pas le QMV déjà établi exact. Résultat diagnostic :
  expression inline 43383 contre référence 43382 à l'index 3 242 ; `nn.silu`
  compilé et helper Qwen tous deux exacts. Le bridge utilise désormais cette
  frontière compilée ; la couche 5 ciblée repasse entièrement bit-à-bit exacte.
  Essai suivant enregistré : trace complète des 40 couches et logits avec ces
  deux corrections, arrêt au premier écart ; aucune mesure de performance.
  Résultat : embedding, 40 couches, norme finale et 248 320 logits sont tous
  bit-à-bit exacts (`native/diagnose_qwen_trace.py`). Répétition finale prévue
  avec `native/check_qwen_model.py`, oracle logits indépendant déjà produit,
  pour vérifier le contrat public sans données de diagnostic additionnelles.
  Répétition réussie : 248 320/248 320 logits FP16 exacts pour le token 1,
  66,85 s de temps mur en build debug ; ce temps inclut le chargement et n'est
  pas un benchmark d'inférence. Essai suivant enregistré : séquence imposée
  `1,2,3` dans une seule instance Python puis Rust, logits exacts à chaque pas,
  afin de valider caches GDN/KV et offsets avant branchement au chat natif.
  Résultat : trois étapes, chacune 248 320 logits FP16, toutes exactes. Les
  caches GDN/KV et offsets natifs sont validés sur cette séquence courte.
  Étape fonctionnelle enregistrée : ajouter `reset` aux caches Qwen et choisir
  LFM2/Qwen par `model_type` dans l'unique boucle de chat existante, sans dupliquer
  tokenizer/streaming/sampling. Smoke release Qwen borné à quelques tokens,
  puis `/clear` seulement si le smoke non interactif réussit. Première validation :
  26 tests Rust réussis, mais Clippy interrompt la chaîne avant build release sur
  deux variantes d'enum trop grandes (`ProjectionBundle`, `Layer`). Aucun smoke
  modèle lancé. Correction prévue : boxer seulement les variantes lourdes comme
  indiqué par le lint, puis relancer lint/build/tests sans changer le graphe MLX.
  Deuxième lint encore interrompu avant build : après avoir boxé la variante
  linéaire, la variante attention est devenue la plus grande. Boxer les deux
  variantes de `Layer`; aucune exécution modèle ni mesure entre ces deux lints.
  Lint strict et build release réussis après les deux boxes. Smoke non interactif
  Qwen réussi : prompt « Salut », 4 tokens générés, streaming thinking actif,
  fin propre. Mesures indicatives seulement (prefill séquentiel) : 2,4 tok/s,
  decode 10,2 tok/s, TTFT 5 094 ms après chargement ; un seul run, aucune
  comparaison Python. Dernier contrôle fonctionnel prévu : `/clear` entre deux
  prompts courts dans le même processus, pour vérifier le reset des 40 caches.
  Contrôle réussi : deux prompts de 2 tokens générés séparés par `/clear`, puis
  `/exit`; aucun crash, état résiduel ni erreur. Les débits courts 8,3/8,5 tok/s
  ne constituent pas un benchmark. Avant publication du jalon : corriger les
  anciens oracles ciblés qui reproduisaient l'ancien ordre FP16/+1, relancer
  leurs parités, tests Rust, Clippy et provenance.
  Validation finale réussie : anciens oracles corrigés pour l'ordre BF16/+1 et
  le SwiGLU précis ; GDN couche 0 sur deux pas, couche linéaire 0, attention
  couche 3 sur deux pas et MoE couche 0 tous bit-à-bit exacts. Suite codec/MLX
  **151/151**, tests Python **11/11**, tests Rust **26/26** (plus 3 tests matériel/
  tokenizer ignorés explicitement), Clippy strict et build release réussis.
  Le chat Qwen natif, son streaming et `/clear` sont donc validés localement.
  Intégration : prototype de branche uniquement ; GUI/app installée et moteur
  Python de production inchangés. Prefill Rust encore séquentiel, aucun gain de
  vitesse revendiqué ni comparé au moteur existant.

### OPT-2026-09-12-RUST-04 — LFM2 MoE natif — en cours

- Hypothèse / changement : étendre l'unique implémentation LFM2 Rust au type
  `lfm2_moe`, en conservant opérateurs, caches, chat et couches denses existants.
  Réutiliser `Exl3SwitchGlu` pour les couches expertes ; ajouter seulement les
  noms LFM `w1/w3/w2` et la sélection top-k biaisée requise par l'architecture.
- Antécédents consultés : `mlx_lm.models.lfm2_moe`, `src/mlxl3/moe.py`, port
  LFM dense validé dans RUST-02 et primitives MoE exactes de RUST-03. Le modèle
  local est LFM2.5-8B-A1B, 24 couches, 32 experts/top-4, deux couches denses,
  biais expert et normalisation des scores.
- Baseline / candidat : moteur Python de `a654a64` contre branche Rust au même
  commit, checkpoint EXL3 3.10 bpw local. Aucun kernel expert nouveau : même
  chemin Metal déjà validé sur Qwen, avec routeur biaisé 32 voies.
- Protocole prévu : d'abord bloc MoE réel couche 2 (routes, scores et sortie
  FP16 exacts), puis token imposé couche par couche et enfin plusieurs tokens
  avec tous caches. Build/chat seulement après parité ; aucun benchmark ni gain
  revendiqué pendant ce port. Environnement : M5/macOS, MLX 0.32.2, alimentation
  et thermique non contrôlées puisque seules des comparaisons exactes sont prévues.
- Première primitive validée : routeur biaisé LFM 32 voies/top-4, indices et
  scores FP16 bruts bit-à-bit identiques au kernel Python. La matrice MLX passe
  **152/152** cas. Le bloc LFM utilise ensuite les primitives expertes déjà
  validées, avec normalisation et facteur effectués dans le même ordre MLX ;
  prochaine preuve : MoE réel couche 2 avant toute exécution du modèle complet.
- Révision du protocole avant exécution : ne pas ajouter un codec de diagnostic
  permanent uniquement pour ce bloc. Le checker LFM complet existant exerce le
  même chemin et compare tous logits/caches ; commencer par un seul token. En
  cas d'écart seulement, ajouter une trace éphémère couche 2 pour localiser la
  divergence, puis la retirer. Cela réduit le code de test sans relâcher le
  critère bit-à-bit.
- Premier modèle complet réussi : token imposé `1`, tous les logits FP16 et
  tous les caches conv/KV du LFM2.5-8B-A1B EXL3 3.10 bpw sont bit-à-bit égaux
  au moteur Python. Aucune trace supplémentaire n'est donc ajoutée. Répétition
  suivante enregistrée : huit tokens du protocole LFM dense, même instance et
  états conservés, afin de valider routing changeant et progression des caches.
- Séquence complète réussie : `1,2,3,19,225,4096,17,7`, huit sorties vocabulaire
  et tous les états des 24 couches bit-à-bit exacts. Le port LFM MoE est donc
  validé numériquement sur ce checkpoint. Étape suivante enregistrée : Clippy,
  build release, chat borné puis `/clear`; timings purement indicatifs puisque
  le prefill natif reste token-par-token.
- Validation fonctionnelle réussie : Clippy strict, 26 tests Rust et build
  release passent. Chat LFM MoE borné à 4 tokens puis deux prompts séparés par
  `/clear` terminent proprement. Le smoke isolé a affiché ~64,8 tok/s decode et
  548 ms TTFT ; séquences trop courtes, sans paire Python, donc aucune conclusion
  de performance. Intégration : moteur/CLI Rust de branche seulement ; GUI,
  quantification et app installée inchangées.

### OPT-2026-09-12-RUST-05 — Qwen3.5 dense natif — en cours

- Hypothèse / changement : accepter le `qwen3_5` dense du checkpoint local
  Qwen3.8-27B 2.75 bpw en réutilisant intégralement attention, Gated DeltaNet,
  caches, normes et head du port Qwen MoE exact. Seul le MLP devient une variante
  gate/up groupée + SwiGLU + down ; aucune logique vision ni MTP.
- Antécédents consultés : `mlx_lm.models.qwen3_5`, Qwen3NextMLP, RUST-03 et
  inventaire réel du checkpoint. Les 64 couches ont le même cycle trois GDN/
  une attention et les poids conv non sanitisés exigent le même `weight + 1`
  déjà corrigé. Le checkpoint Gemma n'est plus présent, donc aucun port Gemma
  non vérifiable n'est tenté maintenant.
- Baseline / candidat : production Python du commit `ecf73a4`, même checkpoint
  local de 12 GB, contre moteur Rust sur cette branche. Protocole prévu : oracle
  Python écrit sur disque puis processus libéré, Rust ensuite, afin de ne pas
  garder deux modèles de 12+ GB simultanément. Token 1 puis séquence 1/2/3,
  logits FP16 bit-à-bit ; chat seulement après succès. Performance non mesurée.
- Premier contrôle réussi : oracle Python écrit en processus séparé, puis
  248 320/248 320 logits Rust exacts pour le token 1. Aucun modèle concurrent
  ni comparaison de temps (le candidat était un build debug). Prochaine
  répétition enregistrée : séquence imposée 1/2/3 dans une instance de chaque
  moteur, toujours séquentiellement, pour exercer caches GDN/KV et offsets.
- Séquence stateful réussie : trois fois 248 320 logits FP16 exacts. Les caches
  GDN/KV et offsets du Qwen3.8 dense sont donc validés indirectement à chaque
  étape sans conserver deux modèles en RAM. Étape suivante enregistrée : lint,
  tests, build release, chat court et reset ; aucune mesure comparative.
- Première chaîne finale interrompue par Clippy avant tests/build : la variante
  MoE de l'enum MLP est ~984 octets contre ~248 pour la dense. Boxer uniquement
  la variante MoE comme recommandé, puis relancer la même chaîne ; aucun modèle
  ni benchmark exécuté pendant cet échec.
- Deuxième lint encore interrompu : après ce box, la variante dense de 248 octets
  dépasse à son tour la petite variante. Boxer aussi la dense, comme pour l'enum
  de couches Qwen déjà validé ; aucun changement du graphe MLX.
- Après les deux boxes : Clippy strict, 26 tests Rust et build release réussis.
  Chat Qwen3.8 dense borné à quatre tokens terminé avec streaming thinking.
  Mesures indicatives défavorables : 7,1 tok/s prefill séquentiel, 5,4 tok/s
  decode, TTFT 45,2 s lors de cette première compilation/instance. Ce n'est pas
  un gain ; le port est correct mais pas encore performant face au moteur Python.
  Dernier contrôle fonctionnel prévu : deux prompts d'un token avec `/clear`.
- `/clear` validé : deux générations d'un token terminées dans le même processus,
  sans crash ni état résiduel observable. TTFT 43,1 puis 47,0 s, confirmant que
  le reset invalide/reconstruit aujourd'hui des graphes coûteux ; aucun benchmark
  comparable. Avant publication du jalon, répéter la séquence Qwen MoE 1/2/3
  avec son oracle conservé pour vérifier que l'enum MLP partagé ne régresse pas.
- Régression Qwen MoE réussie : trois étapes et tous les logits bit-à-bit exacts
  avec le build release. État : Qwen dense intégré au moteur/CLI Rust de branche,
  GUI et app installée inchangées ; aucune optimisation de ses temps encore faite.

À lire **avant** toute optimisation ; à mettre à jour **avant et après chaque
essai**, y compris les essais ratés. Voir [AGENTS.md](../../../AGENTS.md).
