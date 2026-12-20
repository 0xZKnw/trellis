# Rust · DFlash2 — 2026-09-19

[Journal du mois](../2026-09.md) · [Recherches](../README.md)

### OPT-2026-09-19-RUST-PERF-45 — DFlash 2 Qwen3.6-35B-A3B — en cours

- Demande : intégrer le drafter DFlash 2 officiel à la cible locale
  `Qwen3.6-35B-A3B-EXL3-2.49bpw`, sans modifier la distribution du modèle
  cible, puis viser **100 tok/s** en decode. Le package Apache-2.0
  `incoai/Qwen3.6-35B-A3B-Splash` contient un drafter Q4 de six couches
  (capture des couches cible 1/6/11/16/22/27/32/37), sept propositions et une
  vérification cible de huit lignes.
- Baseline production pertinente : PERF-42/43 mesure le moteur Qwen actuel à
  **44,3–47,0 tok/s** decode, **172,9–181,7 tok/s** prefill chaud et
  **148,8–156,4 ms** TTFT sur Apple M5 24 Go, avec forte dérive batterie et
  thermique. Une nouvelle baseline secteur/thermique stabilisée sera mesurée
  avant toute revendication DFlash.
- Blocages confirmés avant code : le chemin EXL3 natif accepte aujourd'hui
  seulement `M=1` ou `M>=24`, tandis que DFlash vérifie `M=8`; Qwen ne calcule
  le `lm_head` que sur la dernière ligne et fait avancer immédiatement ses 30
  états GDN/convolution et ses 10 caches KV. Le drafter officiel est fourni en
  format fixe `splash-packed-q4-moe`, pas en EXL3/safetensors.
- Plan d'essais indépendants : (1) contrôleur d'acceptation exact et borné,
  vérifié par tests/Kani ; (2) QMM EXL3 `M=8` et logits cible par ligne, avec
  parité autoregressive ; (3) états Qwen transactionnels commit/rollback ;
  (4) chargeur et exécution du drafter Q4 officiel ; (5) boucle greedy exacte,
  puis rejection sampling exact ; (6) A/B/A long avec taux d'acceptation,
  coût draft/verify/commit, decode, prefill, TTFT, pic et hash de sortie.
- Garde-fous : chaque jalon doit rester inactif ou revenir au decode normal si
  le drafter manque ; aucune mesure Splash M5 Pro n'est reprise comme résultat
  MLXL3. Le jalon est rejeté à la moindre divergence greedy, distribution
  sampling invalide, corruption d'état ou régression stable. Statut initial :
  **en cours**, aucun code DFlash publié et aucun gain revendiqué.
- Jalon 1 : contrôleur greedy exact ajouté, sans branchement au moteur. Il
  accepte uniquement le plus long préfixe identique aux choix de la cible et
  termine toujours le cycle par le token cible suivant ; les longueurs
  incohérentes sont rejetées. Test Rust ciblé réussi, Clippy strict réussi.
  Kani 0.68 / CBMC 6.11 vérifie exhaustivement les longueurs 0 à 7 et des
  tokens `u32` symboliques : préfixe maximal, borne d'acceptation et token
  final cible, **216 propriétés réussies**, 2/2 couvertures atteintes, aucun
  échec (une branche standard inaccessible). Ce contrôle ne prouve ni Metal,
  ni les logits, ni les caches ; ceux-ci restent à implémenter et valider.

### OPT-2026-09-19-RUST-PERF-46 — Qwen : transaction d'état DFlash — en cours

- Hypothèse : les arrays MLX sont fonctionnels et leur clonage duplique le
  handle, pas les données. Une transaction légère peut donc capturer l'offset,
  les 30 couples convolution/récurrence GDN et les 10 couples KV, puis les
  restaurer sans copie GPU. C'est requis pour rejeter un suffixe spéculatif
  sans laisser le modèle cible dans un état futur invalide.
- Changement prévu : un snapshot opaque et typé, avec validation stricte du
  nombre/type de couches à la restauration. Aucun branchement au decode normal
  et aucune allocation de tenseur supplémentaire hors clonage de handles.
- Baseline fonctionnelle : après un préfixe fixé, `snapshot → tokens d'essai →
  restore → mêmes tokens` doit produire exactement les mêmes logits et états
  que le premier passage ; un snapshot d'un autre modèle/état doit être rejeté.
  Baseline performance : decode Qwen PERF-42/43 **44,3–47,0 tok/s** ; ce jalon
  ne doit pas modifier ce chemin et aucun gain de decode n'est revendiqué.
- Protocole : test réel Qwen sur quelques tokens avec comparaison bit-à-bit des
  logits et de chaque état restauré ; tests négatifs de structure ; build,
  Clippy strict et Kani sur les invariants Rust qui n'appellent pas MLX. Le coût
  snapshot/restore sera mesuré séparément avant intégration. Statut : **en
  cours**, journalisé avant code ; aucune publication.
- Résultat : **validé et intégré comme primitive inactive**. Sur le vrai
  Qwen3.6-35B-A3B EXL3 2.49 bpw, après le préfixe `[1,2,3]`, une branche
  `[4,5]`, un rollback puis le rejeu produisent exactement les mêmes logits
  FP16 aux deux pas et les mêmes octets pour les **80 tenseurs** conv/GDN/KV.
  Le test GPU ciblé réussit en 11,97 s, chargement du modèle compris.
- Vérification : format et Clippy strict réussis ; tests Rust complets et E2E
  Desktop réussis lors du jalon de nettoyage adjacent. Kani 0.68 / CBMC 6.11
  vérifie 15/15 harnesses, zéro échec (`build/dflash-cleanup-kani.log`), mais
  ne compile pas le feature MLX : le clonage de handles, Metal et ce rollback
  sont donc validés par différentiel physique, pas formellement prouvés.
- Le chemin autoregressif existant n'appelle jamais `snapshot`/`restore` : coût
  normal nul. La mesure microsecondes et le coût sous spéculation seront faits
  avec le contrôleur complet, afin de ne pas présenter un timing isolé comme
  un gain de decode. Publication prévue dans le jalon DFlash suivant.

### OPT-2026-09-19-RUST-PERF-47 — EXL3 : vérification cible `M=8` — en cours

- Hypothèse : le QMM TensorOps EXL3 existant, aujourd'hui réservé à `M>=24`,
  peut traiter les huit lignes de vérification DFlash en un graphe. Le padding
  à 32 lignes gaspille 75 % du calcul, mais évite d'abord un nouveau décodeur
  de poids et fournit une référence mesurable avant d'écrire un QMV batch.
- Baseline fonctionnelle : sur une projection réelle du Qwen3.6-35B-A3B
  EXL3 2.49 bpw, comparer `forward(M=8)` aux huit appels `M=1` : dimensions,
  valeurs FP16, argmax et timing chaud. Le contrôle final exigera aussi les
  mêmes tokens et le même état en exécution autoregressive complète.
- Protocole : autoriser temporairement `M=8` dans le QMM, ajouter un test GPU
  ignoré et mesurer plusieurs répétitions après warmup. **Rejet immédiat** si
  le QMM n'est pas plus rapide ou si l'écart numérique change les tokens ; si
  l'écart FP16 existe sans changer les tokens, il restera uniquement une
  référence de performance et ne sera pas intégré au chemin lossless.
- Baseline modèle : PERF-42/43, **44,3–47,0 tok/s** decode, **172,9–181,7
  tok/s** prefill et **148,8–156,4 ms** TTFT, avec dérive batterie/thermique.
  Statut : **en cours**, journalisé avant code ; aucune publication.
- Sous-essai TensorOps sur `layers.0.linear_attn.in_proj_qkv`, entrée
  déterministe `[8,2048]`, deux warmups puis cinq répétitions : huit QMV
  série **2,055 ms**, QMM paddé à 32 **0,680 ms**, soit **3,02×** sur cette
  projection. Mais **555/65 536** sorties FP16 diffèrent, écart absolu maximal
  **0,0014648438**. Le QMM est donc **rejeté comme vérificateur lossless** ; il
  reste une référence de plafond et n'est pas branché au chemin production.
- Prochain sous-essai : QMV `M<=8` à lignes parallèles, même shader, même
  partition de K et même réduction par ligne afin de viser la parité bit-à-bit.
  Mesurer projection puis tokens/états complets avant intégration. Statut global
  PERF-47 : **en cours**.
- Sous-essai QMV exact sur la même projection et la même entrée, deux warmups
  puis cinq répétitions : batch **0,751 ms**, référence huit branches QMV
  **1,478 ms**, soit **1,97×** dans ce microbenchmark, avec **0/65 536** valeur
  FP16 différente et écart maximal nul. Le résultat peut inclure du cache et
  l'ordonnancement MLX ; ce n'est pas encore un gain modèle.
- Étape suivante journalisée avant code : exposer les huit lignes de logits du
  passage Qwen déjà vectorisé, puis comparer batch contre huit pas séquentiels,
  logits FP16 et 80 tenseurs d'état compris. Un écart du GDN/SDPA invalidera le
  chemin comme vérification exacte ou imposera un kernel séquentiel équivalent.
- Résultat modèle du batch vectorisé : **rejeté**. Après le même préfixe de
  trois tokens, huit pas séquentiels prennent **162,503 ms**, contre **425,245
  ms** en batch (`0,38×`). **1 913 011/1 986 560** logits FP16 diffèrent
  (écart absolu max 0,34179688) et **72/80** tenseurs d'état diffèrent. Les
  opérations GDN/SDPA multi-token n'ont pas l'arrondi exact du chemin `M=1`,
  et le lm_head/MoE batch est ici plus coûteux. Le chemin n'est pas exposé.
- Sous-essai suivant, journalisé avant code : construire les huit pas dans
  l'ordre autoregressif exact avec les kernels `M=1`, sans `eval` entre les
  tokens, concaténer les logits puis synchroniser une seule fois. Attendu :
  parité bit-à-bit par construction et gain limité aux synchronisations et à
  l'ordonnancement du graphe. Si le graphe grossit ou régresse, le rejeter.
- Résultat du graphe autoregressif différé sur le modèle réel : **validé comme
  primitive lossless**. Huit pas séquentiels synchronisés prennent **179,207
  ms**, contre **153,829 ms** avec une seule synchronisation, soit **1,16×**.
  Les **1 986 560** logits FP16 et les **80/80** tenseurs d'état sont identiques
  bit-à-bit. Ce résultat ponctuel correspond à ~52 vérifications/s et ne
  revendique pas encore un débit DFlash complet : draft, sélection, acceptation
  et commit ne sont pas branchés.
- Le fallback QMV `2<=M<24` est également exact sur la projection test
  (**0/65 536** différence) ; il sert aux futurs kernels batch, mais le chemin
  target retenu ici reste token-par-token différé pour préserver l'arithmétique
  GDN/SDPA.
- Vérification du jalon : format et Clippy strict réussis ; **21** tests lib,
  **1** test CLI et **14** contrats réussis. Les deux tests GPU ciblés réussissent
  sur M5. Kani 0.68 / CBMC 6.11 vérifie **15/15 harnesses**, zéro échec et 2/2
  couvertures (`build/perf-47-kani.log`). Kani est exécuté sans le feature MLX :
  il ne prouve ni les graphes MLX, ni Metal, ni les états Qwen ; leur parité est
  couverte par les différentiels physiques bornés décrits ci-dessus. Statut :
  **validé et intégré comme primitive inactive**.

### OPT-2026-09-19-RUST-PERF-48 — DFlash 2 : package Splash et Q4 — en cours

- Hypothèse : réutiliser le format public Apache-2.0 et les géométries exactes
  de `incoai/Qwen3.6-35B-A3B-Splash` évite de reconvertir ou réentraîner le
  drafter. Seul le sous-répertoire `draft/` est requis ; les poids cible Q4 de
  Splash ne seront pas téléchargés ni utilisés par la cible EXL3 MLXL3.
- Géométrie issue du manifeste officiel : 6 couches, hidden 2048, dynamique
  512, QKV 6144, attention 4096, MLP 6144, vocabulaire 248320, projection de
  contexte 16384→2048 et sélecteur rank 256. Q4 affine, groupes de 64,
  StorageN=256. Taille déclarée : six fichiers de 34 324 480 octets et un
  `model.bin` de 273 498 112 octets, soit ~457 MiB de poids draft.
- Changement prévu : téléchargement ciblé, chargeur Rust strict (magic
  `MDFD0004`, layer/type, alignement 16 KiB, arithmétique vérifiée, consommation
  exacte), puis port minimal des kernels Q4 officiels avant le graphe draft.
- Protocole : refuser header, taille, offset ou section incorrect ; comparer les
  offsets calculés à `layout.json` ; test réel du package, tests négatifs
  synthétiques et Kani pour l'arithmétique pure. Aucun débit n'est revendiqué
  avant que le drafter produise et que la cible accepte des tokens. Statut :
  **en cours**, journalisé avant code.
- Jalon chargeur : **validé**. Le lecteur Rust refuse les mauvais magic/type/id,
  les fichiers non réguliers, toute taille inattendue, tout dépassement et tout
  offset non aligné. Les offsets calculés correspondent au manifeste publié
  (`layer qkv=638 976`, `layer down=27 246 592`, codebooks modèle
  `19 218 432/146 358 272`) et les sept fichiers réels du package local sont
  acceptés ; le runtime ne dépend d'aucun poids cible Splash.
- Contrôles : tests synthétiques et package réel réussis, Clippy strict avec
  tous les features réussi. Kani 0.68 / CBMC 6.11 vérifie les 11 propriétés
  d'alignement sur tout `u64` et les 49 propriétés de géométrie/taille Q4 sur
  tout couple `u16`, avec 2/2 couvertures atteintes. Un ICE Kani causé par
  `is_multiple_of` a été éliminé en conservant l'équivalent `%`, puis les deux
  harnesses ont réussi. La passe complète vérifie **17/17 harnesses**, zéro
  échec (un chemin standard inaccessible), dont 162 propriétés pour le plus
  gros contrat et 2/2 couvertures. Cela ne vérifie ni les octets de poids, ni
  Metal.
- Étape suivante, journalisée avant essai : mapper une projection Q4 réelle et
  comparer sur M5 plusieurs kernels compatibles (Splash MPP servant de
  référence, kernel MLXL3 retenu s'il gagne), d'abord en exactitude puis en
  temps chaud. Aucun gain d'inférence n'est encore revendiqué. Statut global :
  **en cours**, chargeur prêt à intégrer.

### OPT-2026-09-19-RUST-PERF-49 — DFlash Q4 M=8 : sélection kernel M5 — en cours

- Hypothèse : le MPP TensorOps Q4 affine, groupe 64 et StorageN=256 est une
  bonne référence pour les huit lignes du draft, mais sa tuile et son nombre de
  groupes persistants ne sont pas supposés optimaux pour le M5 testé. Comparer
  au minimum N128 séquentiel, N128 pipeliné et N256, avec plusieurs grilles.
- Projection réelle : `draft/layer-0.bin:qkv`, forme 2048→6144, huit entrées
  BF16 déterministes. Baseline externe : kernel Splash ; baseline MLXL3 : aucun
  kernel DFlash Q4 avant cet essai. Deux warmups de compilation puis au moins
  cinq mesures chaudes synchronisées par candidat, ordre alterné si la durée le
  permet. Conditions secteur/thermique consignées au résultat.
- Validité : toutes les variantes retenues doivent donner les mêmes octets BF16
  que la référence MPP séquentielle sur le tenseur complet ; un contrôle CPU
  indépendant sur un sous-ensemble vérifiera aussi le décodage affine Q4. Une
  variante divergente ou plus lente est rejetée et ne reste pas dans le chemin
  production. Mesurer séparément compilation/chargement et exécution chaude.
- Ce microbenchmark ne prédit pas encore le débit DFlash complet : attention,
  convolutions, sélecteur, vocabulaire et acceptation restent absents. Statut :
  **en cours**, journalisé avant code.
- Essai de compilation 1 : **rejeté/corrigé avant mesure**. Les constantes de
  forme étaient émises après le corps helper dans le header MLX, donc Metal ne
  pouvait pas résoudre `DFLASH_INPUT`. Aucun kernel n'a été exécuté et aucune
  mesure n'est issue de cet essai. Les `#define` sont désormais placés avant le
  helper ; le nouveau build doit encore être validé.
- Premier passage GPU réel, secteur, M5 10 cœurs/Metal 4 : tous les candidats
  N128/N128-pipeliné/N256 rendent exactement les mêmes **98 304 octets BF16**.
  Le contrôle CPU indépendant sur 512 sorties distingue bien l'ordre des
  nibbles : erreur basse `(max=0, moyenne=0)` contre ordre inversé
  `(max=6,9648438, moyenne=1,636845)`.
- Les chronos ne sont pas encore stabilisés : le premier processus a mesuré
  N128 g48 **0,807 ms**, pipeliné g48 **0,776 ms**, N256 g24 **1,136 ms** ; le
  rejeu chaud immédiatement après donne respectivement **0,367/0,337/0,326
  ms**. Cette dérive dépasse les écarts entre variantes : résultat
  **non concluant** pour le choix final. La prochaine passe alternera l'ordre,
  augmentera le warmup et mesurera plusieurs cycles A/B/A avant intégration.
- Passe alternée, 100 warmups puis 30 échantillons/candidat, répétée deux fois
  sur secteur : N128-pipeliné g40/g48 tient **0,290–0,297 ms**, N128 g40
  **0,294–0,296 ms**, N256 g24 **0,309–0,310 ms**. Le pipelinage apporte donc
  seulement ~1,7–2,0 % sur cette projection ; g40 et g48 sont dans le bruit.
  Les sorties restent identiques. Prochain essai journalisé : enlever les tests
  `is_valid_element` internes lorsque la capacité coopérative couvre exactement
  les 8×N éléments, tout en gardant une variante gardée comme oracle. Comparer
  N128 pipeliné et N256, mêmes 30 échantillons ; rejet si un octet change.
- Essai traversal direct : **rejeté**. Sur le vrai QKV, la suppression des
  gardes provoque un `kIOGPUCommandBufferCallbackErrorPageFault` avant toute
  mesure : la capacité coopérative contient bien des emplacements invalides
  avec ce compilateur/descriptor. Aucune sortie ni performance n'est attribuée
  à cette variante. Les variantes `Fast` sont retirées ; le kernel conservé
  continue d'appeler `is_valid_element`, comme le fallback sûr publié.
- Revalidation après retrait, même protocole : N128-pipeliné g48 **0,290 ms**
  médiane (p10 0,265, p90 0,319), N128 g48 **0,298 ms**, N128 g40 **0,298
  ms**, N256 g24 **0,306 ms**. Sur trois passes chaudes, le choix pipeliné g48
  reste entre **0,289 et 0,291 ms**, soit ~2–3 % devant le N128 gardé non
  pipeliné et ~5–7 % devant N256 g24 ; 98 304/98 304 octets restent identiques.
  **Validé pour cette forme 2048→6144**, sans extrapoler aux autres formes.
- Décision : conserver les trois implémentations sûres pour l'autotuning, avec
  N128-pipeliné/full-grid comme choix provisoire de la forme QKV M5. La mesure
  est un microbenchmark de projection, pas encore un gain de decode du modèle.
  Statut PERF-49 : **validé et prêt à intégrer**, publication après contrôles
  Rust/Metal complets.
- Contrôles finaux du jalon : Clippy strict tous targets/features ; 23 tests
  lib, 1 CLI et 14 contrats réussis. Le test GPU ignoré exécute le QKV réel,
  le contrôle CPU et 15 géométries Metal ; toutes les variantes conservées
  sont bit-à-bit identiques. Kani vérifie séparément 11 propriétés d'alignement
  et 49 propriétés Q4 avec 2/2 couvertures ; il ne couvre pas MLX/Metal, validés
  ici uniquement par différentiel physique. Statut d'intégration : code local
  validé, push du jalon suivant.

### OPT-2026-09-19-RUST-PERF-50 — DFlash 2 : graphe draft MLXL3 — en cours

- Hypothèse : conserver le format et l'arithmétique du drafter Splash, mais
  sélectionner séparément chaque primitive sur M5, permet d'obtenir un graphe
  plus rapide sans lier MLXL3 à l'ordonnanceur Splash. Une primitive MLX native
  ou MLXL3 sera retenue seulement si elle bat le kernel Splash à sortie BF16
  identique ; Splash reste l'oracle de compatibilité, pas une contrainte
  d'implémentation.
- Premier sous-essai : charger strictement les treize sections de chacune des
  six couches et les sections globales, puis implémenter les deux phases de la
  convolution dynamique 8×2048. Comparer le kernel Metal au calcul CPU BF16
  indépendant sur toutes les 16 384 sorties, balayer les groupes persistants et
  mesurer après warmup sur le M5. Rejet de toute variante qui diverge ou plante.
- Baseline utile : Q4 QKV 2048→6144 M=8 validé dans PERF-49 à **0,289–0,291
  ms** médiane pour N128 pipeliné g48. Le débit DFlash complet et le taux
  d'acceptation restent **non mesurés** ; il est interdit d'extrapoler ce timing
  isolé à des tok/s.
- Étapes suivantes déjà bornées : Q/K RMS+RoPE, attention glissante 2048,
  gate/up+SwiGLU fusionné, six couches, sélecteur, puis boucle strictement
  lossless verify/rollback. Chaque alternative sera comparée sur le même graphe
  et le même état. Statut : **en cours**, journalisé avant code ; aucune
  publication de ce jalon.
- Chargeur complet : **validé** sur les 457 MiB officiels. Les six couches et
  les 13 sections par couche, les projections globales, les deux normes et les
  codebooks 248320×256 sont chargés avec les formes attendues en **0,14 s** de
  test (processus complet **0,23 s**). `/usr/bin/time -l` rapporte un RSS max de
  **502 349 824 octets** ; la mesure mélange mappings et runtime de test et ne
  constitue pas encore la RAM incrémentale de l'app.
- Première exécution convolution : **corrigée avant timing**. Le grid MLX avait
  été exprimé en groupes au lieu de threads (`groups×256`) : seules quelques
  sorties étaient écrites. Le différentiel exhaustif l'a détecté ; aucune
  performance n'est attribuée à ce lancement.
- Convolution corrigée : les phases prepare et residual, pour g8/12/16/24/32/
  48/64, donnent les mêmes **32 768 octets BF16** que la référence CPU
  indépendante (16 384 sorties chacune). Après 100 warmups, 50 échantillons :
  médianes **183,375–185,834 µs** ; g24 est nominalement premier à **183,375
  µs**, mais tout l'intervalle est du bruit. Décision provisoire : g24, sans
  supprimer les autres possibilités avant le benchmark du graphe enchaîné.
- Les valeurs ci-dessus incluent `eval()` et la synchronisation par primitive ;
  le vrai graphe draft différé doit amortir ce coût. Étape suivante : Q/K
  RMS+RoPE et attention avec état, puis comparaison primitive MLX versus kernel
  spécialisé. Statut PERF-50 : **en cours**, chargeur et convolution validés
  localement, pas encore publiés.
- Premier graphe des six couches, contexte vide : **validé fonctionnellement**.
  Il enchaîne normes, projections Q4, convolutions, Q/K RMS+RoPE, SDPA GQA,
  gate/up+SwiGLU, down, norme finale et sélecteur. Deux exécutions donnent des
  sorties hidden 8×2048 et selector 8×256 identiques bit-à-bit, sans BF16 non
  fini. Après 20 warmups et 30 mesures : médiane **4,621 ms**, p10 **4,559
  ms**, p90 **4,898 ms** pour les six couches et le sélecteur, hors lm_head,
  sélection, vérification cible, acceptation et commit.
- Diagnostic : ce draft n'est déjà plus le facteur limitant. La vérification
  cible lossless PERF-47 prend **153,829 ms / 8 positions** ; même sept drafts
  tous acceptés donnent un plafond d'environ **50,5 tok/s** avant les autres
  frais. Atteindre 100 tok/s exige donc d'abord une vérification cible M=8 sous
  ~75 ms, sans l'écart numérique du QMM paddé rejeté. Prochain essai : kernel
  Qwen M=8 séquentiel-fusé/streamé qui conserve l'ordre M=1 et supprime les
  relectures et dispatchs inutiles ; le taux d'acceptation sera mesuré seulement
  après la boucle complète. Statut : **en cours**.
- Contrôles du jalon : format et Clippy strict tous targets/features réussis ;
  23 tests lib, 1 test CLI et 14 contrats réussis. Les trois tests GPU réels
  ignorés par défaut valident le chargement officiel, la convolution exhaustive
  et le graphe six couches. Kani 0.68 vérifie **17/17 harnesses**, 0 échec ; il
  couvre le lecteur/planificateur pur mais pas MLX ni Metal, contrôlés ici par
  les différentiels et exécutions physiques. Décision : publier ce jalon draft
  mesuré, tout en gardant PERF-50 **en cours** jusqu'à la boucle lossless et au
  débit DFlash end-to-end.
- Révision du 20 septembre, avant nouvel essai : l'audit externe fourni et la
  lecture directe du kernel Splash `draft_attention_split_phase` montrent que
  les huit K/V courants sont ajoutés sans masque causal entre lignes. MLXL3
  utilise encore SDPA causal à contexte vide et masque les lignes courantes
  futures avec cache. Sous-essai E01 : rendre les huit lignes courantes visibles
  tout en conservant la fenêtre causale uniquement sur l'historique, puis laisser
  un test où la valeur de la ligne 7 doit modifier la sortie de la ligne 0. Le
  débit ne sera interprété qu'après ce contrôle de fidélité. État : **en cours**.
- E01 reproduit puis corrigé : le test qui ne modifie que les V de la ligne 7
  échouait avec le SDPA causal (la sortie de la ligne 0 restait identique), puis
  réussit après passage du bloc courant en non-causal. Avec historique, seules
  les colonnes antérieures respectent la borne glissante ; les huit colonnes
  courantes sont visibles pour chaque requête, comme dans le kernel Splash lu.
  Le graphe six couches reste déterministe et fini ; timing ponctuel médian
  **5,390 ms**, p10 **4,567**, p90 **5,525**. La dispersion interdit d'attribuer
  ici une régression par rapport aux 4,621 ms précédents. Fidélité Splash des
  tenseurs complets et cas anneau restent à qualifier avant de clore E01.
- Extension du même test avec un cache historique d'une position : échec avant
  l'oracle, car le masque FP32 ne peut pas promouvoir la sortie SDPA BF16. Le
  cache draft n'avait donc pas de chemin exécutable validé. Correction minimale
  à la frontière commune : caster le masque additif en BF16 avant SDPA ; relance
  du test causal/non-causal requise avant toute mesure avec contexte.
- Après correction du dtype, le test physique réussit à contexte vide et avec
  une position historique : modifier uniquement V à la ligne courante 7 modifie
  bien la sortie de la ligne 0 dans les deux cas. Cela valide le défaut initial,
  sa correction et l'exécution du cache court ; la parité numérique Splash et
  le wrap à 2048 restent non mesurés.

### OPT-2026-09-19-RUST-PERF-51 — Vérification cible M=8 exacte — en cours

- Hypothèse : la vérification lossless actuelle calcule les huit `lm_head`
  EXL3 comme huit QMV indépendants. Un QMV Metal M=2..8 qui ajoute seulement
  l'indice de ligne à la géométrie existante peut partager l'ordonnancement et
  améliorer la localité des poids sans changer l'ordre arithmétique interne de
  chaque ligne. Le reste du modèle demeure strictement autoregressif M=1.
- Baseline : Qwen3.6-35B-A3B EXL3 2,49 bpw, tokens cibles 4..11 après le préfixe
  1,2,3, Apple M5 ; vérification différée exacte PERF-47 **153,829 ms / 8**.
  Batterie et thermique du nouveau passage seront relevées ; aucun gain n'est
  revendiqué avant une série alternée.
- Protocole : comparer chaque logit FP16 et chaque état cible au chemin huit
  forwards M=1, puis mesurer au moins cinq passages chauds. Rejeter au premier
  écart. La distribution cible, les tokens acceptés et le rollback ne doivent
  pas changer. État : **en cours**, journalisé avant code.
- Première compilation du prototype interrompue correctement : le shader QMV
  partagé référençait `INPUT_DIMS`, absent du header du chemin M=1. Aucun timing
  n'a été retenu ; le define a été ajouté aux deux géométries avant relance.
- Projection réelle Qwen 2048→8192, K=4, M=8 : QMV ligne par ligne **1,872 ms**,
  QMV à grille 2D **0,573 ms**, soit **3,27×** sur ce microbenchmark ; 0/65 536
  sorties FP16 différentes, écart max 0. Le kernel conserve une accumulation
  indépendante et le même ordre par ligne ; seul l'indice de batch est ajouté.
- Vérificateur complet, série appariée ABBA sur batterie : ancien graphe différé
  médian **168,334 ms** (166,859–173,020), tête M=8 partagée **159,950 ms**
  (156,112–161,647), soit **1,052×**. Les 12 passages conservent exactement les
  1 986 560 logits FP16 et les 80 états ; les QMV M=2/4/8/16/23 sont aussi
  identiques ligne par ligne. Décision : conserver ce premier partage exact ;
  il améliore V d'environ 5 % ici, loin du budget 45–75 ms visé. E06/E10 restent
  nécessaires. K=7 reste volontairement sur le fallback série faute de fixture
  locale permettant de qualifier le kernel multi-lignes.
- Contrôles finaux du jalon : `cargo fmt --all -- --check`, Clippy strict
  tous targets/features, 23 tests lib, 1 test CLI, 14 tests de contrats et le
  build release MLX/chat réussissent. Kani 0.68/CBMC 6.11 vérifie **17/17
  harnesses**, 0 échec et 2/2 couvertures ; il ne couvre pas MLX/Metal. Les
  chemins GPU sont donc validés séparément sur le M5 par les différentiels QMV
  M=2/4/8/16/23, le replay exact logits+état Qwen, le test de visibilité
  DFlash vide+cache et le graphe draft complet déterministe/fini. Statut :
  **validé et prêt à intégrer** pour le partage exact du `lm_head` et les
  corrections d'attention ; la vérification cible layer-major et le débit
  DFlash end-to-end restent non implémentés.
