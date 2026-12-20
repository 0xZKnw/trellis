# Rust · Qwen et Ling — 2026-09-19

[Journal du mois](../2026-09.md) · [Recherches](../README.md)

### OPT-2026-09-19-RUST-PERF-31 — Campagne générale : baseline et profil Qwen complet — en cours

- Hypothèse de diagnostic : le moteur Rust actuel possède déjà les gains de
  synchronisation, QMV/QMM, routage et chargement documentés ci-dessus ; une
  nouvelle optimisation doit donc partir des coûts réellement dominants du
  modèle complet, et non répéter les réglages de command buffers, compilation
  FFN/QMV, gather/Hadamard ou top-k déjà rejetés.
- Cible initiale : Qwen3.6-35B-A3B EXL3 2,49 bpw, puis validation de toute
  piste générale sur Ling 3 Tiny et les autres architectures compatibles.
  Priorité : decode, prefill, TTFT, RAM, chargement, CPU/dispatch/allocations.
- Baseline prévue : binaire `main` `ce5ede9`, bridge natif, un warmup exclu,
  au moins cinq générations chaudes de 256 tokens avec prompt fixé, puis
  tailles de prefill séparées. Relever débit moteur/client, TTFT, tokens,
  hash du texte, mémoire MLX et RSS. Les comparaisons de candidats seront
  alternées A/B/A avec binaire de contrôle archivé et sorties forcées/parité.
- Profil prévu : trace Qwen synchronisée existante sur une passe mono-token et
  une passe multi-token, complétée par échantillonnage CPU du bridge. Les
  barrières de profil modifient le débit et ne seront utilisées que pour
  classer les sous-blocs. Instruments/xctrace et le compilateur Metal ne sont
  pas disponibles via le Command Line Tools actuellement sélectionné ; aucune
  durée GPU fine ne sera inventée.
- Conditions initiales : Apple M5, 24 Gio, Mac sur batterie (86 %, décharge),
  aucun autre moteur MLX/modèle détecté. Les variations thermiques/fréquence
  seront traitées par répétitions proches, sans additionner des gains issus de
  séries incompatibles. Résultats et classement des dix hotspots à ajouter
  avant toute modification du moteur.
- Statut : **en cours**, diagnostic local uniquement ; aucune optimisation,
  installation, publication ou revendication de gain à ce stade.
- Baseline exécutée : cinq runs chauds 27/256, decode médian **43,719 tok/s**
  (43,508–44,105), prefill chaud médian **167,21 tok/s**, TTFT chaud médian
  **161,97 ms**, hash identique sur les cinq sorties. Le premier run après
  warmup subit encore une compilation/JIT (TTFT 1,472 s). Chargement moteur
  5,421 s, modèle 13,064 GB annoncé ; `/usr/bin/time` ne comptabilise pas
  correctement le footprint unifié du processus enfant et n'est pas retenu
  comme mesure RSS. Preuves `build/perf-31/qwen-baseline.{json,time}`.
- Profil modèle complet : capture CPU `sample` de cinq secondes au milieu
  d'une génération 768 tokens. Le thread principal est dans `Qwen35Moe::
  run_tokens`/`array.eval` pour **2 673/3 082 échantillons (86,7 %)** ; au
  sein de cette phase, 961 échantillons attendent une condition GPU et 780
  construisent/soumettent le graphe. La sélection de token représente 61
  échantillons. Le profil est perturbant et ne donne pas les temps GPU purs.
  Preuves `build/perf-31/qwen-decode-cpu.sample` et
  `qwen-decode-sampled-run.json` (42,234 tok/s sous échantillonnage).
- Classement initial des dix coûts, fondé sur la capture et la structure réelle
  (40 couches = 30 GDN + 10 attention ; 256 experts, top-8), à confirmer pour
  chaque candidat : (1) exécution/attente du graphe GPU complet ; (2) QMV
  experts gate/up/down des 40 MoE ; (3) projections/état GDN des 30 couches ;
  (4) branche experte partagée des 40 MoE ; (5) `lm_head` 248 320 sorties ;
  (6) construction/soumission CPU des nombreux graphes/kernels ; (7) dix
  attentions et croissance KV ; (8) transformées Hadamard/scales/épilogues
  séparés ; (9) allocations/destructions/copies temporaires MLX observées par
  `sample` ; (10) sampler/synchronisation finale par token. Ce classement ne
  prétend pas répartir le temps GPU sans Instruments.
- Limites : batterie 86→83 %, aucune trace GPU fine (`xctrace`/`metal`
  absents du Command Line Tools sélectionné), aucun autre processus MLX.
  Statut : **diagnostic terminé**, aucun gain intégré par PERF-31.

### OPT-2026-09-19-RUST-PERF-32 — Greedy : argmax direct sans log-softmax — en cours

- Profil déclencheur : pendant cinq secondes de decode Qwen complet, le thread
  principal passe 2 673/3 082 échantillons dans l'évaluation MLX ; la sélection
  apparaît 61 fois et matérialise actuellement `log_probs` avant un `argmax`
  GPU. Le vocabulaire compte 248 320 entrées. Le chemin température/repetition
  penalty doit rester strictement inchangé.
- Hypothèse : pour `temperature=0` ou `top_k=1` sans pénalité, `argmax(logits)`
  évite le log-softmax complet. La transformation est monotone mais les égalités
  et non-finis imposent une validation sur le modèle réel ; rejet immédiat si
  un token/hash diffère.
- Baseline : PERF-31, cinq runs chauds 27/256 sur batterie : decode médian
  **43,719 tok/s** (43,508–44,105), prefill chaud **167,21 tok/s** médian hors
  premier JIT, TTFT chaud **161,97 ms** médian, hash de texte constant
  `55b6be28...d6a5bc6`. Chargement moteur 5,42 s, poids résidents annoncés
  13,064 GB. Preuve `build/perf-31/qwen-baseline.json`.
- Protocole candidat : archiver le binaire baseline, modifier uniquement le
  fast path greedy partagé du bridge, rebuild release, contrôler 256 tokens
  greedy/hash, puis A/B/A avec cinq runs de 256 tokens par binaire. Mesurer
  decode, prefill, TTFT et empreinte processus ; ne conserver que si le gain
  dépasse le bruit sans régression de fidélité.
- Statut : **en cours**, code non encore modifié.
- Candidat B1, contrôle A, candidat B2, cinq runs 27/256 chacun : decode
  médian **43,743 / 43,716 / 43,502 tok/s** ; prefill chaud médian
  **167,47 / 165,76 / 161,59 tok/s** ; TTFT chaud **161,41 / 163,22 /
  167,29 ms**. Les quinze générations ont le même hash que la baseline.
  L'empreinte poids annoncée reste 13,064 GB. Preuves
  `build/perf-31/qwen-argmax-{b1,a,b2}.json`.
- Le candidat ne dépasse pas le bruit et le second passage est plus lent avec
  la dérive batterie/thermique. Décision : **rejeté** ; fast path restauré au
  log-softmax de référence, aucun commit/push d'optimisation.

### OPT-2026-09-19-RUST-PERF-33 — Cache de factories Metal par identité de kernel — en cours

- Profil déclencheur : la capture PERF-31 observe, dans chaque token, des
  allocations/libérations de chaînes, comparaisons d'une clé C++ comprenant
  le source Metal complet, et créations répétées de descripteurs de custom
  kernel. La factory MLX est déjà cachée, mais sa recherche recopie et compare
  `name + input names + output names + header + source` à chaque dispatch.
- Hypothèse : les noms de kernels MLXL3 peuvent constituer l'identité de la
  factory si toutes les spécialisations dynamiques y figurent. Une recherche
  par nom court évite les copies/comparaisons du source sans changer le graphe,
  les poids, les dimensions de dispatch ou l'arithmétique GPU.
- Changement prévu : compléter les noms aujourd'hui ambigus (QMV groupé et
  QMM expert segmenté), puis indexer le cache C++ par nom. Aucun nouveau cache,
  thread ou dépendance. Vérifier par revue exhaustive des 11 sites de dispatch,
  tests Metal, parité forcée Qwen et hashes greedy ; benchmark A/B/A 27/256.
- Baseline de contrôle : binaire PERF-31 archivé SHA256 `3c25f59e...53d2cfac`,
  decode médian récent **43,716 tok/s**, prefill chaud **165,76 tok/s**, TTFT
  **163,22 ms** dans `qwen-argmax-a.json`. Conditions batterie, dérive connue.
- Statut : **en cours**, aucune modification appliquée à ce stade.
- Résultats A/B/A, cinq runs chauds 27/256 : candidat B1 **44,229 tok/s**
  decode, **167,84 tok/s** prefill, **161,09 ms** TTFT ; contrôle A
  **43,602 tok/s**, **161,97 tok/s**, **166,95 ms** ; candidat B2
  **43,619 tok/s**, **162,25 tok/s**, **166,66 ms**. Les quinze sorties ont
  le même hash. Le passage B2 ne reproduit pas le +1,4 % apparent de B1 et
  décroît avec la batterie/chauffe. Preuves
  `build/perf-31/qwen-factory-cache-{b1,a,b2}.json`.
- Contrôles : quatre tests Metal physiques réussis et parité Qwen forcée sur
  huit étapes bit-à-bit (`build/perf-31/qwen-factory-cache-parity-8.log`).
- Revue historique tardive : cette hypothèse est la même que
  `OPT-2026-09-14-RUST-PERF-06`, déjà rejetée à **-2,65 %**. La répétition
  n'aurait pas dû être lancée ; le rapprochement exact n'a été retrouvé
  qu'après le benchmark. Le nouveau résultat confirme l'absence de gain.
- Décision : **rejeté**, code restauré, aucun commit/push. Les mesures et cet
  écart au protocole restent consignés pour empêcher une nouvelle répétition.

### OPT-2026-09-19-RUST-PERF-34 — Qwen GDN : convolution causale mono-token — en cours

- Profil déclencheur : Qwen exécute 30 couches Gated DeltaNet par token. Chacune
  construit actuellement un `concatenate` état+QKV, lance une convolution
  depthwise de longueur 4, puis crée un `slice` pour le nouvel état avant le
  SiLU. Le roadmap `docs/performance/general/decode-roadmap-2026-09-04.md` identifie précisément
  cette séquence comme prochaine fusion utile ; aucun essai historique du
  kernel convolution+état Rust n'a été trouvé.
- Hypothèse : pour `T=1`, un kernel Metal par canal calculant exactement la
  convolution FP16 et le décalage d'état remplace concat+conv+slice par un seul
  dispatch à deux sorties. Le SiLU MLX reste séparé au premier essai afin de
  réduire le risque numérique. Le chemin multi-token/prefill reste inchangé.
- Baseline : PERF-31, Qwen 2,49 bpw, prompt 27 / génération 256, decode médian
  **43,719 tok/s**, prefill chaud **167,21 tok/s**, TTFT chaud **161,97 ms**,
  hash `55b6be28...d6a5bc6`. Batterie et chauffe variables ; comparaison A/B/A
  de cinq runs avec binaires archivés et sortie identique requise.
- Protocole : test physique kernel contre `concatenate+conv1d` sur formes
  déterministes, `native/check_qwen_gdn.py` sur deux états réels, parité modèle
  forcée huit étapes incluant tous les caches, puis benchmark A/B/A. Rejet si
  un bit des sorties/états réels diverge ou si le gain ne se reproduit pas.
- Statut : **en cours**, aucun code candidat appliqué à ce stade.
- Contrôles du candidat : kernel synthétique exact contre MLX, GDN réelle
  couche 0 exacte sur deux états, puis modèle complet exact sur huit tokens
  imposés, logits et caches bit-à-bit. Preuves
  `build/perf-31/qwen-causal-conv-{gdn,parity-8}.log`.
- A/B/A, cinq runs 27/256 : candidat B1 **43,831 tok/s** decode,
  **168,02 tok/s** prefill, **160,98 ms** TTFT ; contrôle A
  **43,427 tok/s**, **163,49 tok/s**, **167,34 ms** ; candidat B2
  **43,164 tok/s**, **165,85 tok/s**, **163,66 ms**. Les quinze sorties ont
  le hash de référence. Batterie 78→76 %, dérive thermique visible.
- Le +0,9 % apparent face au contrôle n'est pas reproduit par B2, qui termine
  sous A et sous la baseline initiale. La réduction des opérations du graphe
  n'abaisse donc pas le temps modèle mesurable dans ces conditions.
- Décision : **rejeté**, code et test candidat retirés, aucun commit/push.
  Preuves `build/perf-31/qwen-causal-conv-{b1,a,b2}.json`.

### OPT-2026-09-19-RUST-PERF-35 — Splash/Inco et adressage incrémental QMV — rejeté

- Recherche déclenchée par l'utilisateur : analyse du moteur Apple Silicon
  Splash/Inco (dépôt Apache-2.0 et billet technique, état du 17 septembre
  2026). Son avantage annoncé repose notamment sur DFlash2/speculative decode,
  exclu de cette campagne car l'utilisateur exige un décodage exact sans
  spéculation. Les idées transférables sans perte sont : plans Metal fixes par
  forme, poids déjà disposés pour leur consommateur, arènes préallouées, et
  fusion complète du Gated DeltaNet. Leur kernel GDN fusionne convolution,
  SiLU, normalisations q/k, gates, récurrence et normalisation/gate de sortie ;
  cela explique pourquoi le seul sous-kernel convolution de PERF-34 n'a pas
  produit de gain modèle. Le format Q4 privé et le command graph Splash ne sont
  pas directement réutilisables par un moteur EXL3 construit sur les graphes
  MLX, et une réécriture de runtime n'est pas engagée silencieusement.
- Premier candidat général et réversible avant la fusion GDN : dans les QMV
  dense et expert mappé, calculer la base de la tuile K une seule fois par
  itération puis l'avancer d'un stride constant. Le kernel actuel répète
  `(tile_k * TILES_N + tile_n) * PACKED_U32` pour chaque tuile de sortie ; le
  changement conserve codewords, ordre des FMA, réduction, dispatch et poids.
  Aucun repacking, nouvelle copie ni allocation.
- Baseline : binaire archivé PERF-31, Qwen3.6-35B-A3B 2,49 bpw, prompt 27 et
  génération 256 : decode médian initial **43,719 tok/s**. La batterie et la
  température dérivent ; décision uniquement sur une alternance B/A/B récente
  d'au moins cinq runs, texte/hash identique, plus tests QMV et parité modèle.
- Protocole : vérifier d'abord les kernels Metal physiques et huit tokens Qwen
  forcés, puis B/A/B. Rejeter si l'écart ne se reproduit pas ou reste dans le
  bruit. Si rejeté, passer à la fusion GDN complète indiquée par Splash, sans
  conserver ce micro-changement.
- Statut : **en cours**, journalisé avant modification ; aucune publication ni
  revendication de gain.
- Le candidat passe la parité Qwen complète sur huit étapes bit-à-bit. Mesures
  longues 27/512, cinq runs par passage : candidat B1 **41,410 tok/s**,
  contrôle A1 **40,841 tok/s**, candidat B2 **41,175 tok/s**, puis contrôle A2
  **42,533 tok/s**. Les vingt sorties ont le même hash ; pic MLX identique
  13,064 GB. Le prefill chaud est respectivement **156,79 / 157,22 / 153,92 /
  162,57 tok/s** et ne montre aucun gain. Batterie 76→70 %, dérive thermique
  et énergétique importante. Preuves `build/perf-31/qwen-qmv-address-*.json`
  et `qwen-qmv-address-parity-8.log`.
- Le dernier contrôle dépasse le candidat de 3,3 % : les +1,39/+0,82 % vus
  autour d'A1 ne sont pas reproductibles et ne peuvent pas être attribués au
  code. Décision : **rejeté**, shaders restaurés, aucun commit/push.

### OPT-2026-09-19-RUST-PERF-36 — Qwen GDN : invariants persistants — rejeté

- Profil et inspiration Splash : la part CPU de PERF-31 montre beaucoup de
  construction/destruction de graphes et d'arrays ; Splash alloue et prépare
  ses ressources fixes au chargement. Dans chaque appel mono-token de chacune
  des 30 couches GDN Qwen, MLXL3 recrée actuellement trois scalaires MLX
  (`1/Dk`, `1/sqrt(Dk)`, zéro) et reconstruit `exp(A_log)` alors que ces quatre
  valeurs sont invariantes pour toute la vie du modèle.
- Hypothèse : matérialiser une seule fois au chargement les trois scalaires et
  `-exp(A_log)`, puis les réutiliser, supprime 90 petites allocations/objets de
  graphe par token et le calcul invariant des 30 vecteurs A. Le signe est
  déplacé avant la multiplication, opération exactement équivalente sur ces
  poids finis ; aucun ordre de réduction, poids, cache ou kernel EXL3 ne change.
- Protocole : parité GDN deux états puis modèle Qwen huit étapes bit-à-bit ;
  benchmark B/A/B 27/512 avec cinq runs et contrôle archivé. Mesurer decode,
  prefill, TTFT et pic. Rejeter si le gain ne se reproduit pas ; ce candidat
  reste distinct de la future fusion Metal GDN.
- Baseline récente pertinente : contrôle A2 PERF-35 **42,533 tok/s** decode,
  prefill chaud **162,57 tok/s**, TTFT **168,20 ms**, pic 13,064 GB, batterie
  70 % en décharge. Statut : **en cours**, aucune modification appliquée avant
  cette entrée.
- Parité : GDN couche 0 sur deux états, puis modèle complet huit étapes,
  sorties et caches **bit-à-bit**. Mesures B/A/B 27/512, cinq runs : decode
  **49,696 / 48,563 / 48,320 tok/s** ; prefill chaud **187,34 / 186,82 /
  186,47 tok/s** ; TTFT **144,68 / 146,42 / 146,40 ms** ; pic identique
  13,064 GB et hash identique. Batterie 70→66 %, forte remontée globale de
  fréquence par rapport à PERF-35 puis dérive dans la série. Preuves
  `build/perf-31/qwen-gdn-invariants-{b1,a,b2}.json`, `*-gdn.log` et
  `*-parity-8.log`.
- B1 paraît +2,33 %, mais B2 est **−0,50 %** face au contrôle central : le gain
  n'est pas reproduit. Décision : **rejeté**, code restauré ; les allocations
  minuscules/invariants sont vraisemblablement masqués ou déjà fusionnés par
  MLX. Aucun commit/push.

### OPT-2026-09-19-RUST-PERF-37 — Qwen GDN : gates Metal fusionnées — rejeté

- Étape minimale vers la fusion complète observée dans Splash : remplacer les
  deux graphes élémentaires séparés `sigmoid(b)` et
  `exp(-exp(A_log) * softplus(a + dt_bias))` par un kernel Metal mono-token à
  deux sorties (`beta` FP16 et decay FP32). Les projections, la convolution,
  les normalisations, la récurrence et les caches restent inchangés.
- Hypothèse : 30 couches GDN par token peuvent éviter au moins une frontière de
  dispatch/compilation chacune. Le calcul doit reproduire les arrondis FP16 de
  `a + dt_bias` puis `logaddexp`; aucune approximation `fast`, table ou
  spéculation. Le chemin multi-token garde le graphe MLX actuel.
- Protocole : test GDN réel deux états exigeant sortie et caches bit-à-bit,
  puis modèle Qwen huit étapes bit-à-bit. Si la formule MSL ne reproduit pas la
  référence, rejet immédiat ou correction avant tout benchmark. Si exacte,
  B/A/B 27/512 cinq runs ; pic, TTFT et prefill suivis.
- Baseline de proximité : contrôle PERF-36 **48,563 tok/s**, prefill chaud
  **186,82 tok/s**, TTFT **146,42 ms**, pic 13,064 GB ; batterie 66 % en
  décharge. Statut : **en cours**, journalisé avant code.
- La première formule MSL a été rejetée avant benchmark : le `sigmoid` calculé
  en FP32 différait d'un ULP FP16 sur plusieurs entrées et faisait diverger la
  GDN réelle. La correction reproduit l'opérateur MLX : exponentielle et
  branche stable en `half`, ainsi que son `logaddexp` et son `log1p` compensé.
  Le test GPU synthétique passe alors bit-à-bit, de même que la GDN réelle sur
  deux états et le modèle sur huit étapes.
- B/A/B 27/512, cinq runs : decode **44,673 / 44,187 / 44,122 tok/s** ; prefill
  chaud **168,75 / 166,32 / 166,74 tok/s** ; TTFT **164,56 / 162,92 /
  164,90 ms** ; pic identique 13,064 GB et tous les hashes identiques. Batterie
  66→61 %. Preuves `build/perf-31/qwen-gdn-gates-{b1,a,b2}.json`,
  `qwen-gdn-gates-gdn.log`, `qwen-gdn-gates-parity-8.log`.
- B1 est +1,10 %, mais B2 est **−0,15 %** et le TTFT n'est pas amélioré : un
  dispatch Metal supplémentaire remplace des expressions que MLX fusionne déjà
  efficacement. Décision : **rejeté**, kernel/test retirés, aucun commit/push.

### OPT-2026-09-19-RUST-PERF-38 — Qwen GDN : gates intégrées à la récurrence — validé

- Suite directe de PERF-37 : ne plus produire `g` et `beta` dans un kernel
  séparé. Pour le decode `T=1`, le kernel récurrent existant reçoit directement
  `a`, `b`, `A_log` et `dt_bias` et calcule les deux scalaires du head avant la
  mise à jour d'état. La formule half/FP32 exacte validée dans PERF-37 est
  réutilisée ; la géométrie et l'ordre des FMA récurrentes restent inchangés.
- Hypothèse : supprimer réellement le dispatch et les deux buffers
  intermédiaires sur chacune des 30 couches peut rendre visible le bénéfice que
  PERF-37 masquait. Le calcul des deux scalaires est répété par row-group, coût
  minuscule face aux 16 384 valeurs d'état du head et sans synchronisation
  inter-groupe.
- Protocole : test dédié des gates contre le graphe MLX, GDN deux états et
  modèle huit étapes bit-à-bit, puis B/A/B 27/512 cinq runs. Le prefill `T>1`
  garde le chemin de référence. Statut : **en cours**, aucune revendication.
- Contrôles numériques initiaux réussis : test GPU du kernel intégré contre le
  graphe de gates + kernel récurrent, GDN réelle couche 0 sur deux états, puis
  modèle Qwen complet huit étapes ; sorties et caches bit-à-bit. Le chemin
  trace et le prefill multi-token continuent explicitement d'utiliser les
  opérations MLX de référence.
- B/A/B 27/512, cinq runs : decode **44,698 / 43,972 / 44,576 tok/s**, soit
  **+1,65 % / +1,37 %** face au contrôle central ; prefill chaud **169,42 /
  163,18 / 168,05 tok/s** ; TTFT **161,04 / 166,76 / 162,76 ms** ; pic identique
  **13,064 GB**, tous les hashes identiques. Batterie 61→57 % en décharge ; les
  deux passages candidat encadrant le contrôle reproduisent le gain malgré la
  dérive. Preuves `build/perf-31/qwen-gdn-integrated-{b1,a,b2}.json`,
  `qwen-gdn-integrated-{gdn,parity-8}.log`.
- Décision performance : **validé** pour Qwen GDN decode. Vérifications
  complètes : test GPU dédié, GDN réelle sur deux états et modèle Qwen huit
  étapes bit-à-bit ; 190 cas de parité MLX exacts ; 35 tests Rust réussis
  (12 tests matériels explicitement ignorés par la suite standard) ; format,
  Clippy strict et `git diff --check` réussis. Kani 0.68 / CBMC 6.11 vérifie
  **14/14 harnesses**, zéro échec, sur le cœur Rust sans features MLX. Kani ne
  couvre pas Metal, MLX ni leur FFI : ces chemins sont validés par les tests
  différentiels physiques précédents, pas formellement prouvés. Preuve Kani
  `build/perf-31/qwen-gdn-integrated-kani.log`. Intégration : code inclus dans
  le commit d'optimisation dédié et destiné à `main` ; application installée et
  release non modifiées dans cet essai.

### OPT-2026-09-19-RUST-PERF-39 — Ling KDA : beta intégré à la récurrence — validé

- Suite générale de PERF-38 et de l'analyse Splash/Inco : Ling matérialise
  encore le vecteur de decay FP32 et le beta FP16 avant son kernel récurrent
  vectoriel. Le candidat transmet au même kernel les sorties brutes déjà
  calculées et les constantes `A_log`, `dt_bias` et `lower_bound`, puis y
  reproduit exactement les transformations élémentaires. Les projections,
  poids EXL3, caches, ordre des FMA et sampling restent inchangés.
- Hypothèse : sur les couches KDA, retirer les graphes/buffers intermédiaires
  de sigmoid, cast et decay réduit les dispatches de decode. Le matmul de beta
  reste nécessaire et n'est pas fusionné. Le prefill multi-token conserve le
  chemin de référence tant que l'égalité numérique n'est pas établie.
- Baseline : binaire `b7de3f8` archivé avant modification, modèle
  `Ling-3.0-tiny-EXL3-4bpw`. Protocole prévu : sortie et états Ling bit-à-bit
  sur tokens imposés, test GPU synthétique, puis A/B/A d'au moins cinq runs
  sur la même longueur ; decode, prefill, TTFT, pic et hashes suivis. Rejet à
  la moindre divergence inexpliquée ou si le gain ne se reproduit pas.
- Conditions : Apple M5 24 Go, sur batterie et température dérivante ; niveau
  de batterie et alternance consignés. Statut : **en cours**, journalisé avant
  baseline, modification et benchmark ; aucune publication.
- Revue avant modification : contrairement à Qwen, le decay Ling contient 128
  valeurs par head et est partagé par 128 lignes d'état. Le recalculer dans la
  géométrie actuelle répéterait ses exponentielles 32 à 128 fois. Pour éviter
  cette régression prévisible, ce premier candidat n'intègre que le sigmoid et
  cast FP16 de beta, scalaire par head ; le decay reste matérialisé une fois.
  Une fusion decay correcte nécessitera une géométrie/threadgroup distincte et
  fera l'objet d'un essai séparé. Baseline A mesurée : **97,672 tok/s** decode,
  prefill chaud médian **100,080 tok/s**, TTFT médian **839,5 ms**, pic déclaré
  4,428 GB, hashes identiques ; batterie 55 %. Preuve
  `build/perf-39/ling-gates-control-a.json`.
- Candidat : le kernel vectoriel reçoit les logits beta FP32, reproduit le
  sigmoid MLX puis son cast FP16 avant la récurrence. Test GPU synthétique :
  sortie FP16 et état FP32 bit-à-bit contre le graphe de référence. Sur huit
  tokens imposés du modèle réel, logits complets baseline/candidat identiques,
  SHA256 commun
  `7bfec320150e5c307ecf2fec425fd4a22e06035c91cbaa68de8a193a400d7446`.
- Alternance A/B/A/B, cinq runs 84/128 : decode **97,672 / 102,008 / 100,373 /
  101,697 tok/s**. Les deux candidats sont à **+4,44 % / +1,32 %** face au
  contrôle précédent et restent groupés autour de 102 tok/s. Prefill chaud
  **100,079 / 104,652 / 102,916 / 104,589 tok/s** ; TTFT **839,53 / 802,88 /
  816,43 / 803,41 ms**. Pic déclaré identique 4,428371 GB et hash de génération
  identique sur les vingt runs. Batterie 55→49 %, en décharge. Preuves
  `build/perf-39/ling-gates-{control-a,candidate-b1,control-a2,candidate-b2}.json`.
- Décision : **validé** pour le decode Ling. Suite : 20 tests lib, 1 test CLI
  et 14 tests contractuels réussis ; 13 tests matériels ignorés par la suite
  standard, dont le nouveau test exécuté séparément avec succès. Format,
  Clippy strict et `git diff --check` réussis. Kani 0.68 / CBMC 6.11 : **14/14
  harnesses**, zéro échec, cœur Rust sans features MLX. Kani ne vérifie pas le
  shader, MLX ou leur FFI ; leur contrôle est différentiel sur GPU physique.
  Preuve `build/perf-39/ling-gates-kani.log`. Intégration : commit dédié pour
  `main`, sans rebuild de l'app ni release dans cet essai.

### OPT-2026-09-19-RUST-PERF-40 — Ling KDA : bloc récurrent partagé/fusionné — rejeté

- Suite de PERF-39 et de l'architecture Splash/Inco : la géométrie actuelle
  relit q/k pour chacune des 128 lignes d'état. Le candidat decode `T=1`
  charge q/k une fois en mémoire threadgroup, calcule les 128 decay une fois
  par groupe à partir du gate brut, puis chaque thread traite plusieurs lignes
  avec le même ordre FP32 de réduction et de mise à jour. Beta brut reste
  intégré comme dans PERF-39. Huit groupes par head sont prévus afin de garder
  de l'occupation sans répéter 128 fois les transcendantes.
- `exp(A_log)` sera matérialisé une fois au chargement et réutilisé. Le chemin
  multi-token reste inchangé. Aucun poids, quantification, cache, sampler ou
  approximation mathématique n'est modifié ; les opérateurs Metal doivent
  reproduire exactement sigmoid/exp MLX.
- Baseline : commit `4c87e3d`, à archiver avant modification ; dernier A/B/A/B
  PERF-39 candidat **101,697–102,008 tok/s** decode, prefill chaud
  **104,589–104,652 tok/s**, TTFT **802,88–803,41 ms**, pic 4,428371 GB.
- Protocole : test GPU synthétique sortie/état bit-à-bit, huit tokens Ling
  imposés contre le binaire archivé, puis A/B/A/B 84/128 à cinq runs. Rejet
  immédiat pour divergence ou gain non reproduit. Apple M5 24 Go sur batterie,
  température non instrumentée. Statut : **en cours**, journalisé avant code ;
  aucune publication.
- Premier prototype full-decay : test nul puis état non nul synthétique
  réussis, mais le modèle réel diverge dans l'état récurrent dès le deuxième
  token (couche 0, 4 578 floats, erreur max 3,73e-9), puis dans les logits au
  troisième token. Cause : les élémentaires du decay fusionné ne reproduisent
  pas tous les arrondis des kernels MLX séparés. Décision : variante
  **rejetée avant benchmark** malgré son faible écart ; les transcendantes et
  le `A_log` pré-évalué sont retirés.
- Variante corrigée en cours : conserver le decay MLX exact, mais utiliser la
  nouvelle géométrie partagée pour charger q/k/decay huit fois par head au lieu
  de 128, tout en gardant beta fusionné. Ce changement isolera le gain mémoire
  de la réorganisation sans modifier le calcul des gates.
- La variante corrigée est bit-à-bit exacte sur le test GPU avec état non nul
  et sur huit tokens réels (SHA256 logits identique
  `7bfec320150e5c307ecf2fec425fd4a22e06035c91cbaa68de8a193a400d7446`).
  Mesures B/A/B, cinq runs : decode **98,970 / 99,972 / 99,908 tok/s**,
  prefill chaud **99,522 / 103,228 / 101,841 tok/s**, TTFT **844,31 / 813,92 /
  825,03 ms**. Un run candidat à 89,50 tok/s est un outlier, mais même sans
  lui le second candidat reste au niveau du contrôle, pas au-dessus. Batterie
  43 %, en décharge. Preuves `build/perf-40/ling-shared-*.json`.
- Décision finale : **rejeté**. La baisse des lectures q/k ne compense pas la
  perte d'occupation due aux boucles de lignes ; code partagé et test retirés.
  PERF-39 reste le chemin production. Aucun commit/push de ce prototype.

### OPT-2026-09-19-RUST-PERF-41 — Ling KDA : pré-évaluation de A — rejeté

- Variante minimale issue du plan fixe Splash, distincte du full-decay rejeté
  en PERF-40 : calculer `exp(A_log)` une fois au chargement, puis fournir
  exactement cet array FP32 au graphe MLX de decay inchangé. Aucun élémentaire
  sigmoid/exp n'est déplacé dans Metal et la récurrence reste celle de PERF-39.
- PERF-36 a déjà rejeté une idée voisine sur Qwen ; Ling diffère car son decay
  vectoriel est construit dans chaque couche KDA. Ce nouvel essai ne sera gardé
  que s'il est bit-à-bit et reproduit un gain A/B/A ou B/A/B.
- Baseline : binaire production `4c87e3d`, mesures récentes PERF-40 contrôle
  **99,972 tok/s** decode, **103,228 tok/s** prefill chaud, **813,92 ms** TTFT.
  Protocole 84/128 cinq runs, huit tokens imposés, pic et hashes suivis. Apple
  M5 24 Go sur batterie 43 %. Statut : **en cours**, journalisé avant code.
- Parité : huit tokens imposés bit-à-bit, hash commun
  `7bfec320150e5c307ecf2fec425fd4a22e06035c91cbaa68de8a193a400d7446`.
  B/A/B cinq runs : decode **98,814 / 102,873 / 97,558 tok/s**, prefill chaud
  **100,934 / 105,524 / 99,210 tok/s**, TTFT **832,43 / 796,23 / 847,01 ms**,
  pic identique 4,428371 GB. Batterie 41 %. Preuves
  `build/perf-41/ling-ascale-*.json`.
- Décision : **rejeté** et code retiré. L'évaluation anticipée brise la fusion
  paresseuse de la chaîne élémentaire MLX et ajoute une lecture intermédiaire ;
  la suppression d'un `exp` apparent régresse de 3,9 à 5,2 %. Aucun push.

### OPT-2026-09-19-RUST-PERF-42 — Qwen GDN : gates partagées par threadgroup — rejeté

- Suite de PERF-38 : dans le kernel récurrent Qwen `T=1`, chaque thread
  recalcule actuellement le même sigmoid beta et le même decay scalaire du
  head. Avec 64 threads par groupe et huit groupes par head, cela répète les
  transcendantes 512 fois. Le candidat les calcule une fois par threadgroup,
  les place dans 6 octets de mémoire partagée puis synchronise avant la boucle
  récurrente. Équations, arrondis et ordre des FMA restent identiques.
- Hypothèse : le coût d'une barrière est inférieur aux exponentielles répétées.
  Le chemin non fusionné et le prefill restent inchangés. Baseline production
  commit `4c87e3d`, binaire archivé
  `build/perf-40/ling-beta-fused-baseline-bin`; mesures fraîches à faire car
  batterie 41 % et température non instrumentée.
- Protocole : test kernel/GDN et huit tokens Qwen bit-à-bit, puis B/A/B 27/512
  cinq runs ; decode, prefill, TTFT, pic et hashes. Rejet si la barrière
  régresse ou si le gain ne se reproduit pas. Statut : **en cours**, journalisé
  avant modification ; aucune publication.
- Parité GPU et huit tokens Qwen bit-à-bit, hash commun
  `c06b13baecf5d4b0eb189418e974f63a5259a8732a16d29badb47b85dd69d373`.
  B/A/B cinq runs : decode **45,721 / 46,973 / 44,945 tok/s**, prefill chaud
  **173,488 / 181,680 / 172,943 tok/s**, TTFT **155,85 / 148,83 / 156,36 ms**,
  pic identique 13,064372 GB. Batterie 39→36 %. Preuves
  `build/perf-42/qwen-shared-gates-*.json`.
- Décision : **rejeté**, shader restauré. La barrière threadgroup coûte plus
  que les calculs redondants sur M5 et dégrade aussi TTFT/prefill. Aucun push.

### OPT-2026-09-19-RUST-PERF-43 — Qwen GDN : gates diffusées dans le SIMDgroup — rejeté

- Révision motivée par PERF-42 : supprimer la barrière coûteuse. Seule la lane
  0 de chacun des deux SIMDgroups calcule beta/decay, puis
  `simd_broadcast_first` diffuse leurs bits aux 31 autres lanes. Cela réduit
  les transcendantes 32×, sans mémoire threadgroup ni synchronisation entre
  SIMDgroups ; chaque groupe traite déjà des lignes indépendantes avec les
  mêmes gates.
- Baseline production `4c87e3d`, contrôle frais PERF-42 **46,973 tok/s**,
  prefill **181,680 tok/s**, TTFT **148,83 ms**, pic 13,064372 GB ; batterie
  36 %, dérive forte donc B/A/B obligatoire. Parité kernel/GDN et huit tokens
  Qwen bit-à-bit avant benchmark. Statut : **en cours**, journalisé avant code.
- Parité kernel et huit tokens bit-à-bit, hash commun
  `c06b13baecf5d4b0eb189418e974f63a5259a8732a16d29badb47b85dd69d373`.
  B/A/B cinq runs : decode **45,767 / 45,910 / 44,306 tok/s**, prefill chaud
  **178,343 / 178,054 / 174,429 tok/s**, TTFT **151,59 / 151,85 / 155,01 ms**,
  pic identique 13,064372 GB. Batterie 32 % puis secteur reconnecté en fin de
  série ; forte dérive sur B2. Preuves `build/perf-43/qwen-simd-gates-*.json`.
- Décision : **rejeté**, shader restauré. B1 est dans le bruit du contrôle et
  B2 régresse ; même sans barrière, masquer les transcendantes aux lanes
  inactives n'apporte pas de gain modèle. Aucun push.

### OPT-2026-09-19-RUST-PERF-44 — Ling KDA : boucle de lignes sans barrière — rejeté

- Révision de PERF-40 selon les résultats PERF-42/43 : garder le decay MLX
  exact et supprimer toute mémoire/barrière threadgroup. Pour `T=1`, chaque
  SIMDgroup charge q/k/decay une fois dans ses registres puis traite plusieurs
  lignes d'état. Beta est calculé par lane 0 et diffusé avec
  `simd_broadcast_first`. La grille conserve huit threadgroups par head, soit
  assez d'occupation, et réduit les lectures q/k/decay de 4×.
- Baseline production `4c87e3d`, dernier contrôle Ling **102,873 tok/s** decode,
  **105,524 tok/s** prefill chaud, **796,23 ms** TTFT ; secteur maintenant
  attaché, batterie 32 % non chargée. Test état non nul et huit tokens exacts,
  puis B/A/B cinq runs. Statut : **en cours**, journalisé avant code.
- Test GPU état non nul et huit tokens réels bit-à-bit, hash commun
  `7bfec320150e5c307ecf2fec425fd4a22e06035c91cbaa68de8a193a400d7446`.
  B/A/B cinq runs : decode **100,715 / 102,305 / 98,984 tok/s**, prefill chaud
  **102,347 / 106,027 / 100,027 tok/s**, TTFT **820,96 / 792,45 / 839,98 ms**,
  pic identique 4,428371 GB. Secteur attaché puis batterie en charge 32→36 %.
  Preuves `build/perf-44/ling-looped-*.json`.
- Décision : **rejeté**, code retiré. Réduire les threadgroups et boucler les
  lignes perd davantage en occupation qu'il ne gagne en lectures répétées.
  PERF-39 reste la meilleure géométrie Ling. Aucun push du prototype.

### Clôture de la passe Splash/Inco — 2026-09-19

- Conservé et publié : PERF-38, gates Qwen intégrées au kernel récurrent,
  commit `b7de3f8`, **+1,37 à +1,65 % decode** ; PERF-39, beta Ling intégré,
  commit `4c87e3d`, **+1,32 à +4,44 % decode**. Sorties forcées exactes et pic
  déclaré inchangé pour les deux.
- Rejeté et absent du code final : adressage QMV, invariants pré-évalués,
  kernel gates séparé, decay Ling fusionné, géométries partagées/bouclées et
  diffusion Qwen. Les mesures PERF-35–44 empêchent de les retester sans
  nouvelle géométrie ou nouveau matériel.
- Le test PERF-39 est renforcé avec un état récurrent non nul. Vérification
  finale : 20 tests lib, 1 test CLI et 14 contrats réussis ; test GPU ciblé
  réussi ; format, Clippy strict et `git diff --check` réussis. Kani 0.68 /
  CBMC 6.11 : **14/14 harnesses**, zéro échec, cœur Rust sans features MLX.
  Kani ne couvre toujours ni MLX, ni Metal, ni leur FFI ; les kernels sont
  contrôlés par différentiel physique, pas formellement prouvés. Preuve
  `build/perf-44/final-kani.log`.
