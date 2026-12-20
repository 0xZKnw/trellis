# Rust · DFlash et EXL3 — 2026-09-20

[Journal du mois](../2026-09.md) · [Recherches](../README.md)

### OPT-2026-09-20-RUST-PERF-82 — top-32 du sélecteur DFlash — rejeté

- Observation : PERF-81 montre qu'aucun poids raisonnable ne corrige les deux
  divergences du top-16. Le sélecteur lit déjà tout le vocabulaire ; conserver
  32 candidats augmente seulement les petits buffers/edges du sélecteur, pas le
  draft ni la vérification target.
- Hypothèse : inclure les candidats classés 17–32 permet au score de transition
  de récupérer au moins la divergence de rang 0 et de passer de neuf à huit
  blocs. Une vérification économisée (~60–70 ms) doit largement couvrir le
  surcoût du sélecteur.
- Baseline : top-16, N=5, **39/45 (86,7 %)**, neuf blocs, **1,342×** froid.
  Protocole : élargir uniquement K/Candidates 16→32, vérifier la sortie target
  exacte, mesurer trois alternances de 48 tokens et rejeter sans réduction des
  blocs ou gain de débit reproductible. Statut : **en cours**, journalisé avant
  code.
- Résultat E2E exact : **39/45 (86,7 %)**, neuf blocs et 63,483 tok/s sur le
  passage exploratoire, contre 65,078 tok/s pour top-16 dans la même campagne.
  Aucun token supplémentaire n'est accepté et le petit surcoût ne produit
  aucun gain réel.
- Décision : **rejeté**. Buffers, boucles, helpers et clés Metal reviennent à
  top-16 ; aucune modification exécutable de cet essai n'est conservée.

### OPT-2026-09-20-RUST-PERF-83 — profil target DFlash exact M=6 — diagnostic

- Objectif : localiser le coût des neuf vérifications restantes après PERF-79.
  Les profils M=8 de PERF-62 datent d'avant plusieurs kernels et ne séparent pas
  la matérialisation des huit captures DFlash.
- Protocole : instrumentation temporaire sur le modèle physique, six tokens et
  contexte identique, avec synchronisation après corps 40 couches+caches,
  captures et `lm_head`. Sept répétitions ; les barrières servent uniquement à
  classer les goulots et ne seront pas sommées au débit E2E. Retirer le test
  après mesure avant toute modification de production. Statut : **diagnostic
  en cours**, journalisé avant code.
- Résultat, sept répétitions après warmup : corps 40 couches **50,715 ms** médian
  `[49,989; 50,486; 50,501; 50,715; 50,784; 50,980; 52,082]`, captures
  **0,200 ms** et `lm_head` **10,153 ms**. Les captures sont négligeables ; le
  corps représente ~83 % du temps séparé et reste le seul levier assez gros.
- Aucun gain revendiqué et aucune somme avec l'E2E, car les barrières changent
  le graphe. Instrumentation retirée. Statut : **diagnostic terminé**.

### OPT-2026-09-20-RUST-PERF-84 — quatre SIMD-groups expert K=3 — rejeté

- Observation : les experts Qwen de ce checkpoint sont K=3 (trellis
  `[128,32,48]`) et `expert_mapped` leur attribue huit SIMD-groups par
  threadgroup. Quatre groupes divisent les threads et la mémoire threadgroup,
  au prix de deux fois plus d'itérations input par groupe.
- Hypothèse : sur M5 et M=6, l'occupation gagnée dépasse les itérations
  supplémentaires et réduit le corps de 50,7 ms ; le même changement peut aussi
  aider le decode M=1. Aucune arithmétique d'une sortie n'est modifiée.
- Baseline : PERF-79 **1,342×**, PERF-83 corps **50,715 ms**. Protocole : K=3
  M5 seulement, différentiel physique exact M=1/2/4/6/8 puis trois alternances
  E2E. Rejet au premier écart ou sans gain absolu et relatif reproductible.
  Statut : **en cours**, journalisé avant code.
- Résultat : le différentiel physique échoue à M=8 sur l'état de vérification
  exact. Le regroupement différent des réductions change l'arrondi flottant ;
  l'hypothèse « aucune arithmétique modifiée » était donc fausse au sens bit à
  bit requis par le chemin lossless. Aucun benchmark de débit n'a été lancé.
- Décision : **rejeté** au premier écart comme prévu. Le dispatch K=3 revient à
  huit SIMD-groups et la largeur M=6 temporaire est retirée du test.

### OPT-2026-09-20-RUST-PERF-85 — largeur DFlash adaptative — diagnostic

- Observation : PERF-79 vérifie neuf blocs de six lignes ; huit blocs acceptent
  cinq propositions et un bloc diverge immédiatement. Cette vérification de six
  lignes entièrement rejetée est du travail target perdu, mais une heuristique
  non corrélée au rejet déplacerait seulement ce coût ailleurs.
- Hypothèse : la marge ou le rang du token target dans les logits draft permet
  d'identifier le bloc fragile avant vérification et d'y réduire seulement la
  largeur. Le target vérifie toujours chaque token retenu, donc une éventuelle
  politique reste lossless ; seul le débit change.
- Protocole : instrumenter temporairement une génération exacte pour relever,
  par position et par bloc, rang du token target, rang du choix DFlash et marge
  top-1/top-2. Aucune métrique de débit avec cette copie CPU diagnostique. Ne
  modifier la production que si un signal observable *avant* le verify sépare
  les rejets ; sinon rejeter et retirer l'instrumentation. Statut : **diagnostic
  en cours**, journalisé avant code.
- Résultat : le bloc divergent au premier token présente des marges draft
  `[1,156; 1,172; 3,000; 4,250; 2,359]` et le token target est au rang 3 de
  la première ligne. Mais un bloc entièrement accepté a des marges encore plus
  faibles `[0,797; 0,281; 1,211; 0,672; 1,094]`, et un autre bloc accepté finit
  avec une marge 0,055. Aucun seuil de marge observable avant le verify ne
  sépare donc le rejet sans raccourcir aussi de bons blocs.
- Décision : **rejeté**. Aucune largeur adaptative heuristique n'est ajoutée ;
  la copie CPU diagnostique est retirée et aucun débit de cette passe instrumentée
  n'est retenu.

### OPT-2026-09-20-RUST-PERF-86 — `lm_head` M=6 avec sortie fusionnée — en cours

- Observation : PERF-83 mesure **10,153 ms** par `lm_head` M=6, soit ~17 % de
  chaque vérification. Le kernel QMV possède déjà un épilogue Hadamard+échelle
  exact prévu pour huit tiles, mais le chemin batch écrit actuellement les
  accumulations FP32 puis relit toute la matrice via plusieurs opérations MLX.
- Hypothèse : pour le gros head M5, `splits=1`, utiliser NT=8 et l'épilogue
  existant supprime ces buffers/passes sans changer l'ordre des accumulations ni
  les arrondis FP16 de l'épilogue. Le changement reste limité au batch M=6 et
  aux sorties très larges.
- Baseline : PERF-79 **1,342×**, head M=6 **10,153 ms**. Protocole : activer la
  fusion uniquement pour M=6, sortie divisible par 128 et >=65 536, exiger les
  logits FP16 et 80 états strictement identiques M=1/2/4/6/8, puis mesurer le
  head isolé et trois alternances E2E. Rejet au premier écart ou sans gain
  reproductible. Statut : **en cours**, journalisé avant code.
- Exactitude : le différentiel physique M=1/2/4/6/8 conserve tous les logits
  FP16 et les 80 états octet par octet.
- Résultat E2E, trois alternances : greedy **49,273 tok/s**, DFlash
  **62,444 tok/s** (**1,267×**), target **0,598–0,600 s**. La baseline PERF-79
  donnait 0,571–0,597 s et 1,342× à froid ; la fusion exacte M=6 n'améliore donc
  pas le coût target et régresse légèrement dans cette série.
- Décision : **rejeté**. La condition M=6 et sa largeur de test temporaire sont
  retirées ; aucun gain n'est revendiqué.

### OPT-2026-09-20-RUST-PERF-87 — `lm_head` draft M=8 avec sortie fusionnée — en cours

- Observation : les ~0,152 s de draft sur neuf blocs incluent à chaque bloc la
  projection du hidden DFlash par le `lm_head` target M=8. PERF-62 mesurait ce
  head à **13,568 ms** avant NT4 ; même quelques millisecondes économisées neuf
  fois ont plus d'effet que la fusion M=6 rejetée.
- Hypothèse : NT=8 + épilogue Hadamard/échelle fusionné, uniquement pour M=8 et
  les sorties >=65 536, évite les passes globales du head draft et réduit le
  temps draft tout en gardant exactement les mêmes logits.
- Protocole : différentiel strict M=1/2/4/8, puis trois alternances E2E ; comparer
  le temps draft à **0,152–0,162 s** et le speedup apparié à **1,342×**. Rejet
  au premier écart ou sans baisse reproductible du draft. Statut : **en cours**,
  journalisé avant code.
- Exactitude : le différentiel strict M=1/2/4/8 réussit, y compris tous les
  logits et états M=8.
- Résultat E2E : draft **0,233–0,244 s**, DFlash **56,582 tok/s** médian et
  **1,243×** face au greedy apparié, contre 0,152–0,162 s et 1,342× avant.
  NT=8 augmente fortement la pression registres et annule le bénéfice des
  passes mémoire supprimées.
- Décision : **rejeté** ; le QMV M=8 revient à NT4 et l'épilogue embarqué est
  désactivé. Aucun gain revendiqué.

### OPT-2026-09-20-RUST-PERF-88 — épilogue QMV Metal séparé mais fusionné — en cours

- Observation : PERF-86/87 prouvent que l'épilogue Metal existant reproduit
  exactement Hadamard+échelle, mais NT=8 ralentit le QMV. Le QMV NT4 rapide peut
  rester intact et fournir son FP32 à un unique kernel 128 threads au lieu du
  cast, Hadamard et multiply MLX séparés.
- Hypothèse : fusionner uniquement ces trois passes réduit les deux `lm_head`
  M=6/M=8 sans pression registres QMV ni changement arithmétique.
- Protocole : helper Metal limité aux sorties >=65 536, batch 6/8, `splits=1` ;
  différentiel strict M=1/2/4/6/8 puis trois alternances E2E. Rejet au premier
  écart ou sans réduction reproductible de target/draft. Statut : **en cours**,
  journalisé avant code.
- Exactitude : différentiel strict M=1/2/4/6/8 réussi.
- Résultat : première série fusionnée **64,586 tok/s**, target 0,568–0,571 s,
  puis contrôle apparié B/A/A/B sous dérive thermique : fusion **62,514 / 65,063
  tok/s**, baseline **63,292 / 62,914 tok/s**. Les temps target/draft se
  recouvrent également ; l'ordre des variantes explique davantage la mesure
  que l'épilogue.
- Décision : **rejeté, non concluant côté débit**. Le helper et le commutateur
  temporaire sont retirés ; aucun gain n'est poussé.

### OPT-2026-09-20-RUST-PERF-89 — LUT exacte du codebook K=3 sparse — en cours

- Observation : les experts Qwen K=3 dominent le corps target. Pour seulement
  huit codewords possibles, chaque produit recalcule encore le hash entier,
  construit deux FP16 et les additionne. Une LUT constante de huit valeurs
  tient dans 16 octets et élimine ce calcul dans gate/up/down.
- Hypothèse : indexer les huit bits FP16 pré-calculés par le codec Rust réduit
  le coût sparse sans changer aucun produit ni ordre de FMA. Le changement
  profite aussi au decode Qwen ordinaire et à tout expert EXL3 K=3.
- Protocole : LUT uniquement dans `expert_mapped` K=3 ; différentiel strict du
  modèle M=1/2/4/8 puis trois alternances E2E. Rejet au premier bit différent
  ou sans gain reproductible sur target et débit. Statut : **en cours**,
  journalisé avant code.
- Résultat : la génération de warmup termine prématurément sur EOS avant tout
  timing, donc les logits ne sont pas ceux de la baseline. Cause : K=3 encode
  trois bits de transition du treillis, mais l'état/codeword décodé reste sur
  16 bits ; le réduire à huit entrées était une hypothèse invalide.
- Décision : **rejeté immédiatement**, LUT retirée. Le différentiel batch contre
  token-major n'était pas une preuve suffisante ici car les deux chemins
  partageaient la même LUT modifiée ; l'E2E a correctement capté la dérive.

### OPT-2026-09-20-RUST-PERF-90 — tête draft limitée aux N positions utiles — validé

- Source : ticket 21 de `MLXL3_Audit_Decode_28_Optimisations.md`, relu et croisé
  avec PERF-74. PERF-74 limitait seulement les grilles du sélecteur ; il ne
  supprimait aucune ligne du `lm_head` M=8.
- Hypothèse : après les six couches bidirectionnelles M=8, projeter uniquement
  les lignes 1..N+1 par le head target et limiter le selector aux mêmes lignes
  supprime 3/8 des lignes vocabulaire à N=5, sans changer les cinq propositions.
- Baseline : PERF-79 draft **0,157–0,162 s**, target **0,571–0,597 s**,
  DFlash **63,716 tok/s** et **1,342×**. Protocole : comparer les cinq tokens
  sélectionnés à l'ancien M=8, vérifier l'E2E exact, puis trois alternances et
  un A/B/B/A si positif. Rejet au premier token différent ou sans baisse du
  draft. Statut : **en cours**, journalisé avant code.
- Exactitude : les campagnes gardent **39/45 (86,7 %)** propositions acceptées,
  neuf blocs et la séquence complète strictement égale au greedy target. Le
  slice est appliqué après les six couches draft ; leur contexte bidirectionnel
  M=8 reste donc inchangé.
- Première série de trois alternances : draft **0,138–0,154 s**, DFlash médian
  **59,945 tok/s** contre greedy **42,236 tok/s**, soit **1,419×** ; le target
  varie de 0,595 à 0,682 s sous chauffe, d'où le contrôle dédié.
- Deuxième A/B/B/A sans recompilation : head N=5 **67,195 / 66,796 tok/s**,
  draft **0,130 / 0,129 s** ; head M=8 puis slice **63,563 / 64,666 tok/s**,
  draft **0,157 / 0,155 s**. Le temps draft baisse de **16,8–17,2 %** et le
  débit livré gagne **3,3–5,7 %** à température entrelacée. Speedup apparié
  N=5 **1,410× / 1,401×**, contrôle M=8 **1,357× / 1,366×**.
- Décision : **validé et intégré localement**. Le commutateur A/B est retiré ;
  le nombre de positions est dérivé de N et inclus dans les clés/shapes Metal.
  Confirmation finale de production sur trois alternances : greedy médian
  **47,218 tok/s**, DFlash médian **66,652 tok/s**, soit **1,412× (+41,2 %)**,
  draft **0,129–0,132 s**, toujours 39/45 acceptés et sortie exacte.
- Contrôles finaux réussis : `git diff --check`, format Rust, Clippy strict tous
  targets/features, 23 tests lib, 1 test CLI, 14 contrats, build release
  MLX/chat, différentiel physique du head limité contre M=8 puis slice, E2E
  physique exact et rollback sélectif exact pour les largeurs 1 à 8. Kani 0.68
  / CBMC 6.11 vérifie **17/17 harnesses**, zéro échec et 2/2 couvertures.
  Kani couvre ici le Rust pur, pas le shader Metal ; ce dernier est contrôlé
  par les différentiels physiques bornés et n'est pas formellement prouvé.
  Statut : **validé, intégré et prêt à publier**.

### OPT-2026-09-20-RUST-PERF-91 — projection KV-only du cache draft — validé

- Source : ticket 19 de `MLXL3_Audit_Decode_28_Optimisations.md`. À chaque
  `append_captured`, les six couches calculent actuellement les 6 144 sorties
  QKV, puis jettent les 4 096 sorties Q et ne conservent que K/V [4096,6144).
- Hypothèse : permettre au kernel Q4 existant de projeter une plage de sorties
  alignée à 256 réduit de deux tiers ce QKV de commit/préfill sans changer les
  poids, l'ordre des accumulations ni les BF16 K/V.
- Baseline : PERF-90, greedy médian **47,218 tok/s**, DFlash médian
  **66,652 tok/s**, **1,412×**, draft **0,129–0,132 s**, 39/45 propositions
  acceptées. Protocole : comparer bit à bit la plage KV au QKV complet puis
  slice, vérifier la séquence E2E exacte, et mesurer trois alternances. Rejeter
  au premier écart ou sans baisse reproductible du coût cache/débit. Statut :
  **en cours**, journalisé avant code.
- Exactitude : la projection [4096,6144) reproduit octet par octet le slice K/V
  de l'ancien QKV complet sur le vrai paquet DFlash ; l'E2E conserve **39/45
  (86,7 %)** propositions et une séquence strictement égale au greedy target.
- Contrôle A/B/B/A, deux répétitions par passage : KV-only **67,420 / 67,542
  tok/s**, QKV complet **67,176 / 66,746 tok/s**. Le draft passe de
  **0,131–0,133 s** à **0,126–0,127 s** (-3,8 à -5,3 %) ; le contexte mesuré
  passe de 0,007–0,008 s à 0,006–0,008 s. Le débit livré gagne environ
  **0,8 %** sur les médianes de campagne, malgré la dérive du target seul.
- Décision : **validé et intégré localement**. Le commutateur A/B est retiré ;
  le même kernel Q4 reçoit seulement une origine de sortie alignée, sans
  nouvelle abstraction ni nouvel ordre d'accumulation. Contrôles complets et
  publication requis.
- Contrôles finaux réussis : `git diff --check`, format Rust, Clippy strict tous
  targets/features, 23 tests lib, 1 test CLI, 14 contrats et build release
  MLX/chat. Kani 0.68 / CBMC 6.11 vérifie **17/17 harnesses**, zéro échec et
  2/2 couvertures. Kani ne couvre pas Metal ; la plage GPU est validée par le
  différentiel physique borné et l'E2E exact, sans constituer une preuve
  formelle non bornée. Statut : **validé, intégré et prêt à publier**.

### OPT-2026-09-20-RUST-PERF-92 — captures Q4 à la largeur retenue — bloqué/rejeté

- Source : ticket 20 de `MLXL3_Audit_Decode_28_Optimisations.md`.
  `append_captured` complète aujourd'hui chaque commit à huit lignes avant la
  projection de contexte puis les six projections KV, alors que le chemin
  courant en retient le plus souvent six et parfois une seule.
- Hypothèse : paramétrer le kernel Q4 TensorOps existant par M=1..8 et supprimer
  ce padding réduit proportionnellement le travail row-wise des captures sans
  toucher aux huit positions bidirectionnelles du réseau draft lui-même.
- Baseline : PERF-91, KV-only **67,420 / 67,542 tok/s**, draft
  **0,126–0,127 s**, contexte 0,006–0,008 s, 39/45 acceptés. Protocole :
  différentiel BF16 M=1..8 contre l'ancien calcul pad-to-8 puis slice, E2E exact,
  puis A/B entrelacé. Rejet au premier écart ou si le débit/cache ne baisse pas.
  Statut : **en cours**, journalisé avant code.
- Résultat : le premier différentiel M=1 échoue avant exécution à la compilation
  Metal. `MPPTensorOpsMatMul2dImpl.h` impose statiquement que M soit multiple de
  8 ou 16 ; le TensorOps Q4 actuel ne peut donc pas matérialiser M=1..7. Garder
  M=8 avec des lignes masquées ne supprimerait pas le matmul et n'est pas le
  gain visé.
- Décision : **bloqué/rejeté pour le kernel TensorOps actuel**. Le prototype est
  retiré avant tout benchmark E2E. Il faudrait un second micro-kernel Q4 non-MPP
  pour M<8, chantier nettement plus lourd à comparer au très faible coût cache
  observé (0,006–0,008 s) ; aucun code exécutable n'est conservé.

### OPT-2026-09-20-RUST-PERF-93 — EXL3 petit-M, deux lignes par décodage — validé

- Source : ticket 14 de `MLXL3_Audit_Decode_28_Optimisations.md`. Le QMV batch
  place actuellement chaque ligne sur `grid.y` et redécode donc les mêmes
  codewords pour chacune des six lignes de vérification.
- Hypothèse : pour M=6/8, un micro-tile MB=2 partage chaque décodage de poids
  entre deux lignes tout en conservant les accumulateurs et l'ordre des FMA par
  ligne. Le surcoût registres reste borné à deux lignes, contrairement à MB=4.
- Baseline : PERF-91/92, DFlash **67,420 / 67,542 tok/s**, target par génération
  **0,568–0,576 s**, sortie exacte. Protocole : différentiel physique EXL3
  batch M=8 et largeurs de vérification 1..8, puis profil target M=6 et A/B
  E2E entrelacé. Rejet au premier écart ou si spills/occupation annulent le gain.
  Statut : **en cours**, journalisé avant code.
- Exactitude : le différentiel physique M=8 donne zéro mismatch sur 65 536
  sorties et le test des largeurs de vérification 1..8 reste strictement égal au
  chemin token-major. L'E2E conserve 39/45 propositions et la séquence greedy
  target exacte.
- A/B/B/A, deux répétitions par passage : MB=2 **73,038 / 72,368 tok/s**, MB=1
  **69,019 / 68,313 tok/s**. Le débit médian des quatre exécutions passe
  d'environ 68,7 à **72,1 tok/s (+5,0 %)** ; le corps target passe de
  **0,556–0,565 s** à **0,517–0,526 s (-6,5 à -7,1 %)**. Le ratio apparié
  DFlash/greedy du candidat est **~1,450×**. Le draft et l'acceptation restent
  inchangés, ce qui localise le gain dans le vérificateur EXL3.
- Décision : **validé et intégré localement** pour M=6/8 avec MB=2 et NT<=2.
  Le commutateur A/B est retiré. Contrôles complets, confirmation production et
  publication immédiate requis.
- Confirmation production après retrait du commutateur, trois alternances :
  greedy médian **49,967 tok/s**, DFlash médian **73,055 tok/s**, soit
  **1,462× (+46,2 %)** ; target **0,518–0,521 s**, draft 0,124 s, 39/45
  acceptés et sortie exacte.
- Contrôles finaux réussis : `git diff --check`, format Rust, Clippy strict tous
  targets/features, 23 tests lib, 1 test CLI, 14 contrats, build release
  MLX/chat, différentiel M=8 et largeurs physiques 1..8. Kani 0.68 / CBMC
  6.11 vérifie **17/17 harnesses**, zéro échec et 2/2 couvertures. Kani ne
  couvre pas le shader Metal ; l'égalité GPU est un contrôle différentiel borné,
  pas une preuve formelle non bornée. Statut : **validé, intégré et prêt à
  publier**.

### OPT-2026-09-20-RUST-PERF-94 — mutualisation des routes par expert — diagnostic terminé

- Source : ticket 15 de `MLXL3_Audit_Decode_28_Optimisations.md`. Pour six
  lignes et top-8, le chemin vérifie 48 routes et `expert_mapped` redécode les
  poids séparément pour chaque route, même quand plusieurs lignes partagent le
  même expert.
- Hypothèse : si le recouvrement des routes adjacentes est élevé, regrouper les
  lignes par expert permet un micro-tile analogue à PERF-93 pour gate/up/down.
- Baseline : PERF-93 **73,055 tok/s**, target 0,518–0,521 s. Protocole : relever
  sur GPU, sans timing, nombre d'experts distincts, multiplicité moyenne/max et
  histogramme sur chaque couche M=6 ; n'implémenter un tri/gather que si le
  travail partagé dépasse clairement son coût. Instrumentation retirée avant
  toute mesure de débit. Statut : **diagnostic en cours**, journalisé avant code.
- Résultat sur 160 appels/couches M=6 : **29,29 experts distincts** en moyenne
  pour 48 routes, **29,75 routes** appartiennent à un expert répété, soit
  **13,29 paires partageables** par couche. Multiplicité maximale moyenne 4,33,
  maximum observé 6.
- Décision : le recouvrement est suffisant pour tester le regroupement #15.
  L'instrumentation et sa synchronisation CPU sont retirées ; aucun débit de
  cette passe diagnostique n'est retenu. Statut : **diagnostic terminé**.

### OPT-2026-09-20-RUST-PERF-95 — chemin expert segmenté à M=6 — rejeté

- Hypothèse : le plan GPU `route_plan` et le QMM segmenté déjà utilisés au
  préfill peuvent mutualiser les poids des ~13 paires par couche sans ajouter
  immédiatement un second kernel. C'est le premier palier minimal du ticket 15.
- Baseline : PERF-93 **73,055 tok/s**, target 0,518–0,521 s. Protocole : activer
  le chemin segmenté existant uniquement à M=6, vérifier logits/états et sortie
  E2E exacts, puis A/B. Le rejeter si le padding BM32 des ~29 experts coûte plus
  que la réutilisation ; dans ce cas seulement, passer à un micro-kernel MB=2.
  Statut : **en cours**, journalisé avant code.
- Exactitude bornée : les logits des largeurs 1..8 restent identiques au chemin
  token-major et la séquence E2E reste lossless. Cependant, les captures changent
  assez pour ramener l'acceptation de 39/45 à 38/50 dans cette campagne.
- Performance : **42,946 tok/s** contre 73,055 tok/s en baseline, target
  **0,958 s** contre 0,518–0,521 s. Le padding BM32 de ~29 segments distincts
  domine très largement la mutualisation.
- Décision : **rejeté** ; seuil et chemin préfill reviennent inchangés. Le #15
  exige bien un micro-kernel MB=2 sans padding BM32. Aucun code exécutable de
  cet essai n'est conservé.

### OPT-2026-09-20-RUST-PERF-96 — experts groupés par paires MB=2 — rejeté

- Hypothèse : trier les 48 routes sur GPU avec le `route_plan` existant, puis
  traiter chaque segment expert par paires dans un QMV dédié partage le décodage
  des poids sans le padding BM32 rejeté par PERF-95. Les accumulateurs et FMA
  restent indépendants et dans l'ordre original pour chaque route.
- Baseline : PERF-93 **73,055 tok/s**, target 0,518–0,521 s ; PERF-94 mesure
  13,29 paires partageables/couche. Protocole : différentiel complet logits et
  états M=6/8 contre le chemin route-major, E2E exact, puis A/B/B/A. Rejeter au
  premier bit différent ou si tri/gather et pression registres annulent le gain.
  Statut : **en cours**, journalisé avant code.
- Exactitude : le différentiel des largeurs 1..8 et l'E2E restent lossless,
  avec 39/45 propositions acceptées pour le micro-kernel MB=2.
- Performance : NT=2 atteint seulement **61,286 tok/s**, target 0,638–0,641 s.
  NT=4 augmente la pression registres et tombe à **49,887 tok/s**, target
  0,816–0,824 s, contre 73,055 tok/s et 0,518–0,521 s pour PERF-93.
- Décision : **rejeté**. Malgré 13,29 paires théoriques, tri/gather, dispatchs
  clairsemés et occupation réduite coûtent plus que le décodage de poids évité.
  Le kernel, la route expérimentale et le changement de plan sont intégralement
  retirés. Le ticket 15 est donc testé mais non intégré ; aucun gain n'est
  revendiqué.

### OPT-2026-09-20-RUST-PERF-97 — préparation attention de vérification batchée — rejeté

- Source : premier palier du ticket 16 de
  `MLXL3_Audit_Decode_28_Optimisations.md`. L'attention M=6 normalise et applique
  RoPE à Q/K, concatène K/V et met à jour le cache séparément pour chaque
  ligne avant six SDPA exacts.
- Hypothèse : calculer les normes et RoPE sur les six lignes, concaténer le
  bloc K/V une seule fois, puis conserver un SDPA par ligne sur le préfixe exact
  supprime des dispatchs et copies sans modifier l'ordre de réduction de
  l'attention. Ce jalon n'essaie pas encore un SDPA causal batché, susceptible
  de changer les arrondis.
- Baseline publiée : PERF-93, greedy **49,967 tok/s**, DFlash
  **73,055 tok/s**, **1,462× (+46,2 %)**, target **0,518–0,521 s**, draft
  0,124 s, 39/45 acceptés. Protocole : relever d'abord une baseline au commit
  courant, comparer logits et 80 états pour les largeurs 1..8, puis A/B/B/A
  et trois alternances E2E exactes de 48 tokens. Rejet au premier écart ou si
  le gain relatif ne dépasse pas le bruit thermique. Statut : **en cours**,
  journalisé avant code.
- Exactitude : le différentiel physique des largeurs 1..8 reste strictement
  identique au chemin token-major et les trois séquences E2E sont exactes.
- Mesure : baseline fraîche **72,974 tok/s** médians, target 0,517–0,523 s ;
  candidat **72,556 tok/s**, target 0,518–0,536 s, toujours 39/45 acceptés.
  Les préparations batchées ne diminuent pas le temps target au-delà du bruit.
- Décision : **rejeté**. Le calcul par ligne est restauré ; aucun code
  exécutable n'est conservé. Un vrai kernel d'attention multi-requêtes reste
  distinct de ce palier, mais n'est justifié qu'après un profil attention isolé.

### OPT-2026-09-20-RUST-PERF-98 — résiduel et RMSNorm compacts du vérificateur — rejeté

- Source : palier minimal du ticket 17 du rapport. Chaque couche applique
  actuellement deux RMSNorm et les additions résiduelles sur six petits
  tenseurs séparés, avec slices et concaténations autour des blocs déjà
  batchés.
- Hypothèse : concaténer les six lignes une fois par couche, appliquer
  RMSNorm/résidu sur `[1,M,H]`, puis ne redécouper qu'à la frontière MoE
  conserve exactement la réduction sur la dernière dimension et supprime des
  dispatchs MLX. Ce premier palier évite un refactor complet des interfaces.
- Baseline fraîche : greedy **50,630 tok/s**, DFlash **72,974 tok/s**,
  **1,441×**, target 0,517–0,523 s, draft 0,124–0,125 s, 39/45 acceptés.
  Protocole : différentiel physique largeurs 1..8, E2E exact, puis trois
  alternances de 48 tokens et A/B/B/A si le candidat dépasse le bruit. Rejet
  au premier écart de logits/états. Statut : **en cours**, journalisé avant
  code.
- Exactitude : les largeurs 1..8 et les trois sorties E2E restent strictement
  identiques au chemin token-major.
- Mesure : **73,067 tok/s** médians, target 0,516–0,524 s, contre
  **72,974 tok/s** et 0,517–0,523 s juste avant. L'écart de 0,13 % est du
  bruit et ne réduit pas le goulot target.
- Décision : **rejeté** ; les petits tenseurs sont restaurés et aucun code
  exécutable n'est conservé. Le refactor compact complet n'est pas justifié
  par ce premier palier mesuré.

### OPT-2026-09-20-RUST-PERF-99 — préparation Metal directe des routes MoE — validé

- Source : ticket 8 du rapport. Le petit-M construit aujourd'hui `x_gu` par
  broadcast/reshape, rassemble `gu_suh`, multiplie en FP16 puis lance le
  Hadamard avant chaque gate/up expert.
- Hypothèse : un kernel Metal produit directement les deux lignes transformées
  de chaque route depuis `x`, `selected` et `gu_suh`, avec exactement les
  arrondis Hadamard radix-16/radix-8 déjà utilisés par le chemin segmenté.
  Cela remplace plusieurs opérations MLX dans chaque couche MoE M=1..8 sans
  modifier le kernel EXL3 ni l'ordre de réduction des experts.
- Baseline : greedy **50,630 tok/s**, DFlash **72,974 tok/s**, **1,441×**,
  target 0,517–0,523 s. Protocole : différentiel direct de la préparation puis
  logits/80 états pour M=1..8, trois alternances E2E et A/B/B/A si positif.
  Rejet au premier bit différent ou sans gain reproductible. Statut : **en
  cours**, journalisé avant code.
- Contrôle préliminaire : le kernel direct reproduit bit à bit la chaîne MLX
  indépendante sur 3 lignes, 2 routes, 5 experts et 256 dimensions ; les
  largeurs de vérification 1..8 restent exactes. Une première exécution E2E
  isolée donne **73,578 tok/s**, target 0,513–0,522 s, contre 72,974 tok/s,
  mais ce petit écart n'est pas encore validé.
- Incident de protocole : la tentative A/B/B/A a lancé quatre commandes cargo
  en sessions longues simultanées au lieu de les attendre séquentiellement,
  chargeant quatre fois le Qwen 35B et saturant la RAM unifiée. Les huit PID
  cargo/test ont été arrêtés immédiatement ; aucune mesure de cette campagne
  parallèle n'est valide ni conservée.
- État : **interrompu à la demande de l'utilisateur**, prototype local non
  publié. La reprise devra exécuter strictement un seul processus de benchmark
  à la fois et vérifier le PID précédent avant l'alternance suivante.
- Reprise séquentielle A/B/B/A, deux répétitions par processus et contrôle
  d'absence du PID précédent avant chaque lancement : ancien chemin
  **73,264 / 74,234 tok/s**, kernel direct **74,684 / 74,760 tok/s**. Les
  médianes des quatre mesures passent de **73,749** à **74,722 tok/s
  (+1,32 %)** ; target passe globalement de 0,511–0,517 s à 0,506–0,508 s.
  Le greedy profite aussi de la préparation générale, donc ce gain absolu ne
  porte pas à lui seul le ratio DFlash à 1,5×.
- Décision : **validé**. Le commutateur A/B et l'ancien assemblage sont
  retirés ; le chemin petit-M utilise le kernel direct. Confirmation de
  production, contrôles complets et publication requis.
- Confirmation de production après retrait du commutateur, un seul processus
  et trois alternances : greedy médian **51,896 tok/s**, DFlash médian
  **74,645 tok/s**, soit **1,438× (+43,8 %)** ; target 0,507–0,508 s, draft
  0,122–0,123 s, 39/45 acceptés et trois sorties exactes. Par rapport au
  73,055 tok/s de PERF-93, le débit DFlash absolu gagne **2,18 %** ; le ratio
  baisse parce que le même kernel accélère davantage le greedy M=1.
- Contrôles finaux réussis : `git diff --check`, format Rust, Clippy strict
  tous targets/features, **23 tests lib + 14 contrats**, build release MLX/chat,
  différentiel Metal indépendant M=1/M=6 top-8, largeurs physiques 1..8 et
  trois passages E2E exacts. Kani 0.68 / CBMC 6.11 termine sans échec sur les
  harnesses Rust existants ; il ne couvre pas le shader Metal, dont l'égalité
  est un contrôle différentiel fini et non une preuve formelle non bornée.
  Statut : **validé, intégré et prêt à publier**.

### OPT-2026-09-20-RUST-PERF-100 — masque d'attention draft partagé — rejeté

- Source : jalon minimal du ticket 23. Les six couches du draft reconstruisent
  actuellement le même `Vec<f32>` de masque 8×contexte, le transfèrent et le
  convertissent en BF16 à chaque bloc.
- Hypothèse : valider que les six caches ont la même longueur, construire le
  masque une seule fois dans `forward_hidden` et partager son handle MLX entre
  les six SDPA supprime allocations, copies et dispatchs sans changer un seul
  élément du masque. Aucun cache circulaire n'est ajouté à ce stade.
- Baseline après PERF-99 : greedy **51,896 tok/s**, DFlash **74,645 tok/s**,
  **1,438× (+43,8 %)**, draft 0,122–0,123 s, target 0,507–0,508 s. Protocole :
  test unitaire des bornes de masque 0/2047/2048/2049, E2E exact puis A/B/B/A
  strictement séquentiel. Rejet au premier écart ou sans gain reproductible.
  Statut : **en cours**, journalisé avant code.
- Exactitude : le test des bornes 0/2047/2048/2049, la visibilité entre les
  huit lignes draft et la séquence E2E restent strictement identiques.
- Mesure A/B/B/A, un seul processus à la fois et deux répétitions par
  processus : ancien chemin **73,339 / 73,566 tok/s**, masque partagé
  **73,707 / 73,477 tok/s**. Les médianes des quatre mesures sont
  **73,453** contre **73,592 tok/s (+0,19 %)** ; draft reste 0,124–0,128 s.
- Décision : **rejeté**. Le faible écart est du bruit thermique et ne réduit
  pas le temps draft de manière stable. Le partage, le commutateur A/B et ses
  tests sont retirés ; aucun code exécutable de cet essai n'est conservé.

### OPT-2026-09-20-RUST-PERF-101 — gate/up Q4 draft groupés — rejeté

- Source : premier palier du ticket 22 du rapport. Chacune des six couches
  lance aujourd'hui deux dispatchs Q4 M=8 successifs sur la même entrée pour
  gate et up, puis un SwiGLU MLX séparé.
- Hypothèse : un seul kernel Metal couvrant les deux matrices conserve les
  sorties BF16 exactes tout en supprimant six dispatchs et une partie du coût
  de préparation. Ce palier ne fusionne pas encore l'épilogue SwiGLU afin
  d'attribuer le gain et de limiter la pression registres.
- Baseline après PERF-99 : greedy **51,896 tok/s**, DFlash **74,645 tok/s**,
  **1,438× (+43,8 %)**, draft 0,122–0,123 s, target 0,507–0,508 s. Protocole :
  différentiel physique bit à bit des sorties gate/up groupées contre deux
  projections indépendantes, séquence E2E exacte, puis A/B/B/A strictement
  séquentiel avec vérification d'absence du PID précédent. Rejet au premier
  écart ou si le gain est inférieur au bruit thermique. Statut : **en cours**,
  journalisé avant code.
- Exactitude : le kernel groupé reproduit bit à bit les deux sorties BF16
  calculées par les projections indépendantes ; la séquence E2E, 39/45
  propositions acceptées, reste identique.
- Mesure A/B/B/A strictement séquentielle, deux répétitions par processus :
  groupé **73,450 / 71,561 tok/s**, indépendant **72,985 / 73,558 tok/s**.
  Les médianes par variante sont **72,506** contre **73,272 tok/s (-1,05 %)**.
  Le temps draft ne baisse pas (0,127–0,128 s contre 0,124–0,127 s). Un run
  groupé à 63,788 tok/s, accompagné d'une chute greedy similaire, est traité
  comme chauffe et non comme signal du kernel.
- Décision : **rejeté**. Réunir les dispatchs sans partager le calcul interne
  réduit l'occupation et ne compense pas le lancement économisé. Le kernel,
  la méthode, le commutateur A/B et le test sont tous retirés ; aucun code
  exécutable de cet essai n'est conservé. La fusion SwiGLU complète reste une
  expérience distincte, mais doit partager les sommes d'entrée ou éviter les
  sorties intermédiaires pour avoir une chance de gagner.

### OPT-2026-09-20-RUST-PERF-102 — épilogue `lm_head` + argmax exact — rejeté

- Source : ticket 18 du rapport, après les épilogues NT8 et Metal séparé de
  PERF-86/87/88. Le vérificateur M=6 ne consomme les logits target que via un
  argmax par ligne, mais matérialise actuellement 1 489 920 logits puis les
  rescane dans un second kernel.
- Hypothèse : conserver le QMV NT2/MB2 déjà validé, puis fusionner dans un seul
  épilogue le Hadamard 128, le scale FP16, les frontières BF16→FP16 et la
  réduction argmax par blocs supprime les logits finaux et leur scan sans la
  pression registres qui avait fait régresser NT8. Un second petit étage réduit
  uniquement 1 940 maxima par ligne.
- Baseline après PERF-99 : greedy **51,896 tok/s**, DFlash **74,645 tok/s**,
  **1,438× (+43,8 %)**, target 0,507–0,508 s. Protocole : comparer chaque ID
  aux logits matérialisés pour M=1..8 et des égalités synthétiques, exiger la
  séquence E2E exacte, puis A/B/B/A avec un seul processus de modèle à la fois.
  Rejet au premier ID différent ou sans baisse reproductible du temps target.
  Statut : **en cours**, journalisé avant code.
- Exactitude : l'épilogue reproduit tous les argmax du chemin matérialisé pour
  M=2/6/8 et la séquence E2E reste identique avec 39/45 acceptés.
- Mesure A/B/B/A strictement séquentielle, deux répétitions par processus :
  fusion **70,387 / 73,958 tok/s**, contrôle **72,314 / 72,875 tok/s**. Les
  médianes par variante sont **72,173** contre **72,595 tok/s (-0,58 %)** ; le
  target fusionné varie 0,510–0,538 s contre 0,519–0,548 s sans baisse stable.
- Décision : **rejeté**. Le Hadamard MLX natif est déjà plus efficace que le
  kernel 128-thread proposé et le petit scan supprimé ne compense pas les
  barrières de l'épilogue. Helper Rust, shader, API, commutateur et tests sont
  entièrement retirés ; aucun code exécutable n'est conservé.

### OPT-2026-09-20-RUST-PERF-103 — profil du sélecteur DFlash — diagnostic terminé

- Source : prérequis minimal aux tickets 24 et 25. Le draft complet coûte
  0,122–0,128 s sur neuf blocs, mais aucune mesure récente ne sépare les six
  couches, le `lm_head` limité et les trois étages du sélecteur.
- Hypothèse : une synchronisation temporaire après réseau, tête et sélection
  permet de déterminer si fusionner les transitions/greedy ou réécrire le
  top-16 peut économiser les ~26 ms nécessaires pour atteindre 1,5×.
- Protocole : une seule génération de 48 tokens, trois répétitions dans un seul
  processus, mêmes 39/45 propositions ; relever chaque composant. Les barrières
  rendent le total non comparable au débit normal. Retirer l'instrumentation
  immédiatement ; n'implémenter #24/#25 que si leur coût mesuré est matériel.
  Statut : **diagnostic en cours**, journalisé avant code.
- Trois répétitions, 48 tokens et neuf blocs : réseau draft **0,057–0,058 s**,
  `lm_head` limité **0,089–0,091 s**, sélecteur complet **0,005–0,006 s**.
  Les barrières portent le draft instrumenté à 0,151–0,156 s et interdisent de
  comparer son débit au chemin asynchrone normal, mais classent clairement les
  composants.
- Décision : les tickets 24/25 ne peuvent récupérer au maximum que ~6 ms dans
  ce scénario, très loin des ~26 ms requises pour atteindre 1,5×. Le sélecteur
  n'est donc pas réécrit maintenant. La tête vocabulaire domine le draft ;
  l'instrumentation et toutes ses synchronisations sont retirées. Aucun gain
  revendiqué. Statut : **diagnostic terminé**.

### OPT-2026-09-20-RUST-PERF-104 — micro-tile EXL3 MB=3 pour M=6 — rejeté

- Source : prolongement mesuré du ticket 14 après MB=2 validé en PERF-93.
  PERF-103 attribue 0,089–0,091 s sur neuf blocs au `lm_head` draft ; la tête
  target M=6 est également répétée neuf fois. Le kernel actuel redécode chaque
  tile de poids trois fois, une fois par paire de lignes.
- Hypothèse : `MB=3, NT=1` garde 24 accumulateurs de sortie et 12 valeurs
  d'entrée par thread, contre 32+8 pour `MB=2, NT=2`, tout en ne redécodant les
  poids que deux fois par tile. La grille a davantage de threadgroups mais une
  pression registres comparable ; chaque ligne conserve son ordre de FMA.
- Baseline production : greedy **51,896 tok/s**, DFlash **74,645 tok/s**,
  **1,438× (+43,8 %)**, target 0,507–0,508 s. Protocole : différentiel physique
  M=6 contre MB=2, largeurs 1..8 et E2E exact, puis A/B/B/A strictement
  séquentiel. Rejet au premier bit différent ou si target/débit ne gagnent pas
  de façon reproductible. Statut : **en cours**, journalisé avant code.
- Exactitude : logits FP16 et 80 états M=1/2/4/6/8 restent identiques au chemin
  token-major ; les quatre générations gardent 39/45 propositions et la même
  séquence target.
- Mesure A/B/B/A, deux répétitions et un seul processus à la fois : MB=3
  **71,739 / 71,707 tok/s**, MB=2 **72,899 / 73,491 tok/s**. Les médianes par
  variante sont **71,723** contre **73,195 tok/s (-2,01 %)** ; target MB=3
  reste 0,530–0,533 s contre 0,515–0,526 s.
- Décision : **rejeté**. Malgré une redécompression de poids en moins, NT=1
  augmente le nombre de threadgroups et perd le parallélisme sur N. MB=2/NT=2
  reste la meilleure géométrie M=6 mesurée. Commutateur et largeur de test
  temporaire retirés ; aucun code exécutable de l'essai n'est conservé.

### OPT-2026-09-20-RUST-PERF-105 — micro-tile EXL3 MB=3/NT=2 — rejeté

- Révision motivée de PERF-104 : MB=3/NT=1 perd 2,01 % parce qu'il augmente la
  grille malgré le partage des poids. Conserver NT=2 réduit les threadgroups à
  un tile-N équivalent, soit un tiers de moins que MB=2/NT=2, et garde deux
  décodages de poids par tile au lieu de trois.
- Risque : 48 accumulateurs FP32 et 12 entrées par thread contre 32+8 pour la
  production peuvent réduire l'occupation ou provoquer du spill. Aucun autre
  chemin ni paramètre n'est changé.
- Baseline appariée PERF-104 : MB=2 **73,195 tok/s**, target 0,515–0,526 s.
  Protocole : même différentiel M=1/2/4/6/8 puis A/B/B/A, toujours avec un seul
  processus de modèle. Rejet au premier écart ou si le gain ne résiste pas aux
  quatre passages. Statut : **en cours**, journalisé avant code.
- Exactitude : le différentiel logits/80 états M=1/2/4/6/8 passe sans écart et
  la génération conserve 39/45 propositions ainsi que la sortie target.
- Arrêt anticipé motivé après un candidat et son contrôle : MB=3/NT=2 tombe à
  **62,150 tok/s** au meilleur des deux runs, target **0,622–0,688 s**, contre
  MB=2/NT=2 **72,901 tok/s**, target **0,518–0,534 s**. La régression est de
  **14,7 %** sur le meilleur débit et affecte directement le target ; elle est
  beaucoup trop large pour justifier les quatre passages prévus.
- Décision : **rejeté**. Les 60 registres environ par thread provoquent une
  perte d'occupation ou du spill qui domine la grille réduite. Commutateur et
  largeur M=6 temporaire retirés ; aucun code exécutable n'est conservé.

### OPT-2026-09-20-RUST-PERF-106 — extraction QMV K=6 en mots 32 bits — rejeté

- Observation : PERF-103 attribue **0,089–0,091 s** sur neuf blocs au
  `lm_head` limité ; le checkpoint encode cette tête 2048→248320 en K=6/MCG.
  Le kernel QMV batch reconstruit actuellement deux fenêtres par tuile avec des
  concaténations et décalages `ulong`, y compris un second décalage pour le
  quatrième codeword de chaque groupe.
- Hypothèse : reconstruire exactement les mêmes 32 bits depuis les deux mots
  avec des décalages/or 32 bits, uniquement pour les gros QMV batch K=6,
  supprime les opérations entières 64 bits sans changer codewords, poids, FMA,
  réduction ni géométrie. L'ancien essai `OPT-2026-09-07-10` concernait le QMM
  générique et avait régressé ; ce nouvel essai est motivé par le profil QMV
  K=6 répété et reste donc explicitement distinct.
- Baseline production : greedy **51,896 tok/s**, DFlash **74,645 tok/s**,
  **1,438× (+43,8 %)**, target 0,507–0,508 s. Protocole : différentiel physique
  M=1/2/4/6/8, puis A/B/B/A strictement séquentiel avec un seul processus de
  modèle. Rejet au premier bit différent ou si lm_head/target/débit ne gagnent
  pas de manière reproductible. Statut initial : **en cours**, journalisé avant
  code.
- Exactitude : le différentiel physique M=1/2/4/6/8 passe ; logits FP16 et les
  80 états restent identiques au chemin token-major. Les quatre générations
  conservent 39/45 propositions et la séquence target exacte.
- A/B/B/A séquentiel, deux répétitions par processus : extraction 32 bits
  **61,812 / 61,831 tok/s**, ancien `ulong` **63,797 / 64,138 tok/s**. Les
  médianes par variante sont **61,822** contre **63,968 tok/s (−3,35 %)**.
  Le draft candidat prend 0,160–0,165 s puis 0,161–0,163 s, contre
  0,142–0,143 s et 0,142 s pour le contrôle. Le target régresse également de
  0,590–0,595 s à 0,598–0,612 s selon le passage.
- Décision : **rejeté**. Sur ce M5, les expressions `ulong` d'origine sont
  mieux abaissées que la reconstruction manuelle 32 bits malgré leur apparence
  plus coûteuse. Le shader, le commutateur et la largeur M=6 temporaire du test
  sont intégralement retirés ; aucun code exécutable de l'essai n'est conservé.

### OPT-2026-09-20-RUST-PERF-107 — partage MB=2 du `lm_head` draft M=5 — validé

- Source : ticket D02 de
  `MLXL3_Decode_50_Upgrades_Priorises_2026-09-20.md`. PERF-90 limite le head
  draft aux cinq lignes utiles, mais `forward_qmv_batch` réserve encore MB=2
  aux seuls M=6/8 ; M=5 redécode donc les mêmes poids cinq fois.
- Hypothèse : une grille MB=2 à trois groupes traite M=5 en `2+2+1`, partage le
  décodage sur les quatre premières lignes et garde explicitement la queue
  impaire. La ligne inexistante charge des zéros et n'écrit rien ; les cinq
  lignes valides conservent exactement leurs FMA, réduction et épilogue.
- Baseline fraîche après PERF-106 rejeté : ancien M=5 **63,797 / 64,138 tok/s**
  dans les deux contrôles séquentiels, draft 0,142–0,143 s, 39/45 propositions
  acceptées. Protocole : oracle token-major indépendant pour M=1/2/3/4/5/6/7/8,
  contrôle direct du head limité, puis A/B/B/A E2E, un seul processus modèle à
  la fois. Rejet au premier écart ou sans gain reproductible. Statut initial :
  **en cours**, journalisé avant code.
- Exactitude : l'oracle physique indépendant passe pour chaque largeur M=1 à
  M=8 ; logits FP16 et 80 états sont identiques au chemin token-major. Le head
  limité M=5 égale aussi les cinq lignes correspondantes du head M=8. Toutes
  les campagnes E2E gardent 39/45 propositions et la séquence target exacte.
- Microbenchmark head isolé, 3 warmups puis 27 appels évalués par processus,
  A/B/B/A séquentiel : MB=2 **8,676 / 8,729 ms/appel**, MB=1
  **9,611 / 9,608 ms/appel**. Les médianes passent de **9,610** à **8,703 ms
  (−9,44 %, 1,104×)**.
- E2E : la première A/B/B/A donne MB=2 **63,677 / 62,542 tok/s** contre MB=1
  **62,518 / 62,971 tok/s**, soit **+0,58 %** sur les médianes de variante. Une
  paire adjacente supplémentaire au même régime donne **64,936** contre
  **64,862 tok/s (+0,11 %)**. Le draft candidat baisse de 0,140–0,147 s à
  0,130–0,137 s sur ces passages. Un contrôle isolé à 72,728 tok/s, après un
  changement brutal de régime machine, est explicitement exclu de la
  comparaison appariée.
- Décision : **validé et intégré localement**. MB=2 couvre maintenant M=5..8 ;
  la dernière paire impaire charge des zéros et n'écrit aucune sixième ligne.
  Le gain E2E court est modeste et ne doit pas être présenté comme +9,44 % :
  ce chiffre appartient au head isolé. Le commutateur et le microbenchmark
  temporaire sont retirés ; le différentiel permanent couvre désormais toutes
  les largeurs M=1..8.
- Confirmation production après retrait du commutateur, trois répétitions :
  greedy médian **45,158 tok/s**, DFlash médian **65,463 tok/s (1,450×)**,
  draft 0,129–0,133 s, target 0,585–0,588 s, 39/45 propositions et trois
  séquences exactes. Cette confirmation fixe l'état intégré ; elle ne remplace
  pas les comparaisons A/B ci-dessus pour attribuer le petit gain causal.
- Contrôles finaux réussis : `cargo fmt --all -- --check`, `git diff --check`,
  `cargo clippy --all-targets --all-features -- -D warnings`, 23 tests lib + 1
  test CLI + 14 tests de contrats, build release, et Kani 0.68.0 / CBMC 6.11.0
  (**17/17 harnesses vérifiés, 0 échec**, deux propriétés de couverture par
  harness concerné). Kani couvre les propriétés Rust bornées existantes ; la
  garde Metal de la ligne impaire est couverte par les différentiels physiques
  finis M=1..8, pas par une preuve exhaustive du shader.

### OPT-2026-09-20-RUST-PERF-108 — partage MB=2 des projections EXL3 groupées — validé

- Source : ticket D01 de
  `MLXL3_Decode_50_Upgrades_Priorises_2026-09-20.md`, placé avant D23/D09/D04
  dans l'ordre d'attaque confirmé. Le QMV standard partage déjà le décodage
  des poids entre deux lignes, mais `Exl3Group::forward_qmv_batch` soumet encore
  une ligne par groupe Y avec `MLXL3_BATCH_ROWS=1`.
- Hypothèse : sur le chemin groupé `IDENTITY_MAP=1`, MB=2 peut réutiliser chaque
  tuile de treillis pour deux activations indépendantes sans toucher aux maps
  d'experts. Les `suh` restent appliqués avant le kernel ; le shader ne partage
  que les poids et garde deux ensembles d'accumulateurs.
- Baseline production après PERF-107 : greedy médian **45,158 tok/s**, DFlash
  médian **65,463 tok/s**, draft 0,129–0,133 s, target 0,585–0,588 s, 39/45
  propositions exactes. Protocole prévu : bundle QKV/Z réel M=6 puis largeur
  M=8, comparaison bit-à-bit contre les projections série, microbenchmark
  apparié MB=1/MB=2 et A/B E2E strict, un seul processus modèle à la fois.
  Rejet immédiat au premier écart numérique ou sans gain reproductible.
- Exactitude : le bundle réel `linear_attn.in_proj_qkv` + `in_proj_z` de la
  couche 0 passe bit-à-bit contre les deux projections série pour M=6 et M=8.
  Les quatre générations complètes gardent 39/45 propositions et exactement
  la même séquence greedy.
- Microbenchmark bundle M=8, A/B/B/A séquentiel, cinq appels évalués par
  processus après deux warmups : MB=2 **0,646 / 0,716 ms**, MB=1
  **0,909 / 0,946 ms**. Les médianes de variante passent de **0,928** à
  **0,681 ms (−26,5 %, 1,36×)**. Le temps des projections série, donné seulement
  comme repère, variait de 1,337 à 1,473 ms.
- E2E DFlash, 48 tokens, cinq propositions, deux répétitions par processus,
  A/B/B/A strict : MB=2 **66,352 / 67,221 / 67,593 / 67,049 tok/s** ; MB=1
  **64,647 / 64,655 / 64,344 / 65,616 tok/s**. Les médianes supérieures des
  quatre passages sont **67,221 contre 64,655 tok/s, soit +3,97 %**. Le temps
  target baisse de 0,588–0,598 s à 0,565–0,577 s hors un premier passage à
  0,570 s ; draft et commit restent comparables.
- Décision : **validé et intégré localement** pour M=6/8 sur le seul chemin
  groupé `IDENTITY_MAP=1`. Le mapping d'experts n'est pas modifié. Le
  commutateur A/B temporaire a été retiré.
- Confirmation production après retrait du commutateur, trois répétitions :
  greedy médian **44,856 tok/s**, DFlash médian **67,792 tok/s (1,511×)**,
  target 0,562–0,566 s, draft 0,129 s, 39/45 propositions et trois séquences
  exactes. Face à la confirmation PERF-107 à 65,463 tok/s, le débit observé
  monte de **3,56 %** ; l'attribution causale reste fondée sur l'A/B/B/A à
  +3,97 %. Cette série chaude ne remplace pas les anciens records absolus de
  73–75 tok/s mesurés sous un autre régime machine ; elle valide le delta
  adjacent, pas un nouveau plafond absolu.
- Contrôles finaux réussis : `cargo fmt --all -- --check`, `git diff --check`,
  Clippy strict tous targets/features, 23 tests lib + 1 test CLI + 14 contrats,
  build release, oracle GPU M=6/8, et Kani 0.68.0 / CBMC 6.11.0 (**17/17
  harnesses, 0 échec**). Kani borne les propriétés Rust existantes ; le shader
  Metal est validé par les différentiels physiques finis, pas prouvé
  exhaustivement.

### OPT-2026-09-20-RUST-PERF-109 — préparation GDN conv/SiLU/QK-norm fusionnée — validé

- Source : ticket D23 de
  `MLXL3_Decode_50_Upgrades_Priorises_2026-09-20.md`, troisième chantier de
  l'ordre confirmé après D02 et D01. PERF-70 fusionne déjà la boucle récurrente
  T≤8, mais chaque couche GDN matérialise encore concaténation, conv1d, SiLU,
  deux slices/reshapes et deux RMSNorm avant cette récurrence.
- Antécédents : PERF-34 a rejeté convolution + état seule faute de gain E2E,
  bien que son calcul soit exact ; PERF-37 a rejeté des gates dans un dispatch
  séparé ; PERF-38/70 montrent qu'une fusion gagne lorsqu'elle retire vraiment
  plusieurs frontières. Le nouvel essai ne refait donc pas PERF-34 : il fusionne
  convolution, SiLU et les deux normalisations/scales Q/K en un dispatch, sans
  inclure les projections EXL3 ni la récurrence.
- Hypothèse : un SIMDgroup par head et par position peut reproduire le kernel
  depthwise MLX (accumulation FP32 ordonnée), puis le SiLU FP16 et la réduction
  RMS canonique à 32 lanes pour Dk=128, tout en produisant directement Q/K/V et
  le nouvel état convolutif. Cela retire les intermédiaires répétés sur les 30
  couches GDN.
- Baseline production courante chaude après PERF-108 : greedy médian **44,856
  tok/s**, DFlash médian **67,792 tok/s**, target 0,562–0,566 s, draft 0,129 s,
  39/45 propositions exactes. Protocole : différentiel séparé conv, Q, K, V et
  état pour T=1/6/8, puis modèle complet logits + 80 états, microprofil et
  A/B/B/A E2E, un seul processus modèle à la fois. Rejet au premier écart ou
  si le gain complet n'est pas reproductible.
- Premier smoke : compilation Metal refusée avant exécution car les scalaires
  MLX de rang zéro `q_scale`/`k_scale` sont exposés comme valeurs, pas comme
  pointeurs (`q_scale[0]`). Aucun calcul ni benchmark n'a eu lieu. Correction
  locale limitée à leur accès scalaire, puis reprise du différentiel.
- Différentiel isolé corrigé : sur poids convolutionnels réels et activations/
  état FP16 déterministes, Q, K, V et le nouvel état convolutif sont identiques
  bit-à-bit au graphe MLX `concatenate → conv1d → SiLU → RMSNorm → scales` pour
  **T=1, T=6 et T=8**. Le prototype peut donc être raccordé au modèle complet ;
  aucun chiffre de performance n'est encore attribué à ce seul passage.
- Raccord modèle : largeurs de vérification M=1..8, commit partiel DFlash et
  snapshot/rejeu passent bit-à-bit. Premier A/B/B/A E2E chaud, 48 tokens et
  deux répétitions par processus : fusion **66,472 / 66,891 / 67,959 / 67,699
  tok/s**, référence **65,939 / 65,981 / 67,099 / 67,465 tok/s**. La médiane
  conventionnelle des quatre mesures est **67,295 contre 66,540 tok/s
  (+1,13 %)** ; le greedy est quasi neutre (**44,909 contre 44,835 tok/s,
  +0,17 %**). Le signal positif reste petit face à la dérive thermique.
- Essai discriminant suivant, enregistré avant modification : mesurer dans un
  unique test GPU la préparation seule pour T=1/6/8, après warmup, en alternant
  le graphe MLX de référence et le kernel fusionné, avec évaluation forcée de
  Q/K/V/état. Conserver D23 seulement si cette frontière baisse nettement et
  si un second E2E apparié confirme l'absence de régression.
- Microbenchmark apparié, 8 warmups puis 40 mesures par variante : à T=1,
  fusion **0,171 ms** contre référence **0,400 ms (−57,1 %)** ; T=6,
  **0,152 contre 0,409 ms (−62,7 %)** ; T=8, **0,163 contre 0,401 ms
  (−59,5 %)**. Les quatre sorties restent contrôlées bit-à-bit avant mesure.
- Décision : **validé et intégré localement** pour T≤8 hors trace. La trace et
  les grands prefills gardent le graphe MLX existant. Le commutateur A/B
  temporaire est retiré ; la confirmation production et les contrôles finaux
  sont consignés ci-dessous.
- Confirmation production après retrait du commutateur, trois répétitions :
  greedy **43,305 / 44,713 / 44,636 tok/s** (médiane **44,636**), DFlash
  **67,489 / 67,325 / 67,206 tok/s** (médiane **67,325**, 1,508×), target
  0,567–0,569 s, draft 0,128–0,132 s et 39/45 propositions exactes. Cette
  série chaude confirme le palier courant sans constituer un nouveau record ;
  l'attribution causale reste l'A/B à +1,13 % et le microbenchmark à −57/−63 %.
- Contrôles finaux réussis : `cargo fmt --all -- --check`, `git diff --check`,
  Clippy strict tous targets/features, 23 tests lib + 1 test CLI + 14 contrats,
  build release, différentiels GPU T=1/6/8 et modèle/commit/snapshot, ainsi que
  Kani 0.68.0 / CBMC 6.11.0 (**17/17 harnesses vérifiés, 0 échec**). Kani
  couvre les contrats Rust bornés existants ; le shader Metal est couvert par
  les différentiels physiques finis et n'est pas formellement prouvé.

### OPT-2026-09-20-RUST-PERF-110 — Hadamard SIMD de `glu_down_input` — rejeté

- Source : ticket D09 de
  `MLXL3_Decode_50_Upgrades_Priorises_2026-09-20.md`, quatrième chantier de
  l'ordre confirmé. Le kernel courant alloue six tableaux threadgroup de 128
  floats et exécute 23 barrières pour les trois Hadamard gate/up/down.
- Antécédents : PERF-68 a montré qu'un Hadamard radix-2 naïf ne reproduit pas
  le découpage radix-16/radix-8 de l'épilogue MLX ; D09 vise toutefois le
  kernel `glu_down_input`, dont la référence actuelle est précisément sept
  butterflies radix-2 FP32, avec cast après le quatrième étage pour GELU.
  Les fusions d'épilogue et de `lm_head` rejetées ne sont pas répétées.
- Hypothèse : les cinq premiers étages restent à l'intérieur d'un SIMDgroup et
  peuvent utiliser `simd_shuffle_xor`. Les deux étages inter-SIMD utilisent
  quatre tableaux partagés double-bufferisés pour gate/up, ensuite réutilisés
  par down, avec quatre barrières au total. L'ordre add/sub et les casts restent
  inchangés ; le volume partagé baisse de 3 072 à 2 048 octets.
- Baseline chaude après PERF-109 : greedy médian **44,636 tok/s**, DFlash
  médian **67,325 tok/s**, 39/45 propositions. Protocole prévu : différentiel
  synthétique bit-à-bit SiLU/GELU, valeurs extrêmes et slots 8/48 ;
  microbenchmark apparié ancien/nouveau kernel ; puis logits + 80 états M=1..8,
  commit DFlash et A/B/B/A E2E. Un seul processus modèle à la fois. Rejet au
  premier écart ou si le gain de frontière ne produit aucun signal complet.
- 2026-09-21, différentiel GPU candidat/référence : sorties FP16 identiques
  bit-à-bit pour SiLU et GeLU, slots 8/48, largeur 512 et largeur logique GeLU
  384, y compris activations de grande amplitude. Microbenchmark apparié dans
  le même processus (8 warmups, 40 mesures par variante, temps d'évaluation
  MLX inclus) : SiLU 8 slots **0,302 → 0,292 ms**, SiLU 48 slots **0,308 →
  0,295 ms** ; GeLU 8 slots **0,298 → 0,296 ms**, GeLU 48 slots **0,264 →
  0,247 ms**. Signal de kernel modeste ; cela ne démontre pas encore un gain
  de modèle. Commande : `MLXL3_GLU_BENCH=1 cargo test --release --all-features
  glu_down_simd_matches_reference -- --ignored --nocapture` avec MLX 0.32.2
  local et SDK macOS 26.2. Logs en sortie terminal, non archivés séparément.
  Statut toujours **en cours** : essais modèle et benchmark apparié requis.
- Modèle Qwen complet : `verification_widths_match_token_major` passe pour
  M=1..8 (logits FP16 et 80 états), avec un seul processus modèle. Premier
  A/B/B/A DFlash (48 tokens, N=5, deux répétitions par processus, sur batterie
  à 86 %, 39/45 propositions et texte identique au greedy) : SIMD **72,114 /
  71,649 / 75,806 / 75,441 tok/s** ; référence **75,277 / 70,875 / 71,548 /
  73,536 tok/s**. Médianes conventionnelles des quatre passages **73,778**
  contre **72,542 tok/s (+1,70 %)**, mais dérive de régime importante
  (70,875–75,806 tok/s). Le ratio DFlash/greedy par processus varie aussi
  avec le greedy ; ce n'est pas une attribution causale. **Non concluant pour
  l'intégration** à ce stade ; une seconde série appariée doit confirmer.
- Seconde série A/B/B/A séquentielle avec trois répétitions par processus :
  SIMD **73,648 / 71,914 tok/s** (médianes par passage), référence **72,546 /
  75,760 tok/s**. Médianes combinées **72,781** contre **74,153 tok/s
  (−1,85 %)**, soit le signe inverse de la première série. Les runs individuels
  couvrent 68,847–75,921 tok/s selon le régime machine, toujours 39/45 et
  sorties target exactes. Décision : **rejeté, non intégré** ; le gain isolé du
  kernel n'est pas reproductible bout en bout et ne justifie pas le shader,
  l'occupation de registres ni le commutateur. Le prototype est retiré ; aucun
  gain +50 % n'est attribué à D09. Machine sur batterie pendant les deux
  séries, ce qui limite la stabilité des chiffres absolus.
