# Rust · MoE et QMV — 2026-09-20

[Journal du mois](../2026-09.md) · [Recherches](../README.md)

### OPT-2026-09-20-RUST-PERF-52 — Vérification exacte couche-major — en cours

- Hypothèse issue de l'audit fourni, recoupée avec le code : le vérificateur
  exact avance encore chaque token dans les 40 couches avant le suivant. Sans
  modifier un kernel, avancer les huit tenseurs mono-token dans une couche
  avant de passer à la suivante conserve les récurrences GDN/KV propres à
  chaque couche et rapproche les lectures d'un même jeu de poids.
- Baseline appariée la plus récente, Qwen3.6-35B-A3B EXL3 2,49 bpw, préfixe
  `[1,2,3]`, vérification `[4..11]`, batterie 100 % : chemin token-major avec
  tête M=8 **159,950 ms** médiane (156,112–161,647), logits FP16 et 80 états
  identiques à l'ancien chemin différé.
- Prototype minimal prévu : garder chaque opération sensible en M=1 et le même
  ordre temporel *dans chaque couche* ; seule la boucle tokens/couches est
  transposée. Comparaison ABBA d'au moins six passages par variante, de chaque
  logit FP16 et des 80 états. Rejet au premier octet différent ou si le gain
  n'est pas stable. Aucun débit DFlash end-to-end ne sera extrapolé. Statut :
  **en cours**, journalisé avant code.
- Première commande interrompue avant compilation : lancée depuis `native/`,
  elle a résolu `MLXL3_MLX_ROOT` sous `native/.venv` au lieu de la racine.
  Aucun kernel ni timing n'a été exécuté. La relance utilise le chemin absolu
  du runtime MLX du dépôt.
- Première série ABBA, six mesures par variante, batterie 100 % : token-major
  médian **161,909 ms** (143,916–162,827), couche-major **149,137 ms**
  (141,490–171,693), soit **1,086×**. Les 12 passages produisent exactement les
  mêmes **1 986 560 logits FP16** et les mêmes **80 états**. Le signal est
  positif mais les plages se recouvrent et un outlier couche-major existe ; une
  seconde série indépendante est requise avant intégration.
- Seconde série indépendante : token-major médian **144,678 ms**
  (137,309–146,584), couche-major **143,745 ms** (140,090–158,833), soit
  seulement **1,006×**. L'identité complète reste vérifiée, mais le gain du
  simple réordonnancement n'est pas stable ; il n'est pas suffisant seul.
- Sous-essai suivant, journalisé avant code : `ProjectionBundle::Grouped`,
  utilisé par QKV et gate/up, sérialise encore chaque ligne malgré le QMV exact
  multi-lignes de PERF-51. Étendre le shader mappé avec un axe de lignes doit
  grouper ces dispatchs sans changer l'accumulation de chaque sortie. Comparer
  toutes les sorties FP16 du bundle à huit appels M=1, puis le modèle complet
  couche-major au token-major. Rejet au premier écart ; le réordonnancement
  couche-major sera retiré si le bundle groupé n'apporte pas un gain stable.
- Microbenchmark réel couche 0, bundle QKV+Z 2048→(6144+4096), M=8 : huit
  appels groupés M=1 **1,584 ms**, nouvel axe de lignes **0,804 ms**, soit
  **1,97×**. Les deux sorties, **81 920 valeurs FP16**, sont identiques bit à
  bit. Ce résultat justifie le test modèle complet mais ne constitue pas encore
  un gain du vérificateur.
- Intégration expérimentale suivante : uniquement dans les 30 couches GDN,
  batcher QKV/Z/A/B et la projection de sortie avec les QMV exacts, tout en
  exécutant convolution et récurrence token par token dans leur ordre canonique.
  Les normes, résiduels et MoE restent mono-token. Cette frontière minimale
  isole le partage des poids ; elle sera comparée au token-major sur logits et
  80 états avant toute extension aux dix couches d'attention.
- Première exécution arrêtée par la validation de forme avant mesure : les
  sorties SwiGLU concaténées gardaient `[1,8,Hv,Dv]` au lieu d'être repliées en
  `[1,8,Hv×Dv]` pour `out_proj`. Aucun timing ni résultat numérique n'est
  attribué à ce passage ; le reshape identique au chemin canonique est ajouté.
- Première série modèle après correction, six passages ABBA par variante :
  token-major médian **145,190 ms** (140,824–165,353), couche-major avec
  projections GDN groupées **113,266 ms** (110,779–116,259), soit **1,282×**.
  Les 12 passages conservent exactement les 1 986 560 logits FP16 et les 80
  états. Le signal est net ; une seconde série indépendante doit confirmer la
  stabilité avant extension ou intégration.
- Seconde série indépendante : token-major médian **137,759 ms**
  (135,110–138,697), candidat **108,866 ms** (107,657–111,032), soit
  **1,265×**. Les intervalles ne se recouvrent pas et l'identité logits+états
  est de nouveau complète. Le gain est **validé pour M=8** ; les largeurs
  1/2/4 restent à contrôler avant intégration.
- Contrôle des largeurs **M=1/2/4/8** réussi sur le modèle réel : pour chaque
  largeur, tous les logits FP16 et les 80 tenseurs d'état correspondent octet
  pour octet au chemin token-major. Le candidat peut passer aux contrôles
  complets ; cela reste une vérification physique bornée, pas une preuve de
  tous les prompts ni de Metal.
- Contrôles du jalon : format, Clippy strict tous targets/features, 23 tests
  lib, 1 CLI, 14 contrats et build release MLX/chat réussis. Kani 0.68/CBMC
  6.11 vérifie **17/17 harnesses**, zéro échec et 2/2 couvertures ; il ne
  compile pas MLX/Metal. Les nouveaux axes Metal et la transposition des états
  sont donc couverts par les différentiels physiques M=1/2/4/8 et les deux
  séries ABBA, pas par Kani. Statut : **validé et prêt à intégrer** ; coût cible
  M=8 ramené de 137,759 à 108,866 ms dans la série indépendante, encore au-dessus
  du budget ~75 ms nécessaire à 100 tok/s même avec acceptation parfaite.

### OPT-2026-09-20-RUST-PERF-53 — Attention cible : projections exactes M=8 — en cours

- Suite de PERF-52 : les dix couches d'attention exécutent encore Q/Gate/K/V et
  `o_proj` huit fois. Hypothèse : utiliser les QMV groupés multi-lignes pour ces
  seules projections, puis avancer RoPE, append KV et SDPA causal en M=1 dans
  l'ordre canonique, partage les poids sans modifier le masque ni la réduction
  d'attention.
- Baseline indépendante : vérificateur PERF-52 **108,866 ms** médian
  (107,657–111,032), contre token-major 137,759 ms, batterie. Protocole : série
  ABBA, logits FP16 et 80 états octet par octet, M=1/2/4/8. Rejet à tout écart
  ou si le gain n'est pas reproductible. Les MoE restent mono-token afin
  d'isoler la projection d'attention. Statut : **en cours**, journalisé avant
  code.
- Exactitude physique M=1/2/4/8 : tous les logits FP16 et les 80 états restent
  identiques au token-major. Première série ABBA M=8 : token-major médian
  **141,809 ms** (139,389–145,197), candidat GDN+attention **104,353 ms**
  (103,519–105,943), soit **1,359×** face à la référence du même processus.
  Par rapport aux 108,866 ms indépendants de PERF-52, l'attention apporte
  environ 4,5 ms supplémentaires ; répétition indépendante requise.
- Répétition indépendante : token-major médian **143,504 ms**
  (139,091–145,417), candidat **104,722 ms** (103,746–107,606), soit
  **1,370×**, toujours strictement identique. Les projections d'attention sont
  donc **validées** ; le coût cible reste toutefois ~30 ms au-dessus du budget
  optimiste de 75 ms.
- Contrôles finaux : le différentiel physique M=1/2/4/8 réussit après retrait
  du prototype MoE divergent. Format, Clippy strict, 23 tests lib, 1 test CLI,
  14 contrats et build release MLX/chat réussissent. Kani 0.68 / CBMC 6.11
  vérifie **17/17 harnesses**, zéro échec et 2/2 couvertures ; il ne couvre pas
  MLX/Metal, validés séparément par le différentiel bit à bit. Statut :
  **validé et intégré**, prêt à publier.

### OPT-2026-09-20-RUST-PERF-54 — MoE exact multi-lignes du vérificateur — en cours

- Observation : après PERF-53, les normes et résiduels sont déjà disponibles
  couche par couche, mais chaque MoE traite encore huit tokens séparément. Pour
  M=8, le chemin existant `Exl3SwitchGlu` reste sous le seuil TensorOps 64 et
  utilise le même QMV mappé par route ; le batch peut donc mutualiser dispatchs,
  routeur et projections partagées sans changer l'accumulation des experts.
- Baseline : candidat PERF-53 **104,722 ms** médian, référence token-major
  **143,504 ms**. Essai : calculer chaque RMSNorm post-attention séparément,
  concaténer seulement ses huit lignes pour `Mlp::forward`, puis restaurer les
  résiduels dans l'ordre. Contrôler M=1/2/4/8, logits et 80 états bit à bit,
  puis deux séries ABBA. Rejet immédiat à tout écart. Statut : **en cours**,
  journalisé avant code.
- Résultat : **rejeté**. Les largeurs M=1/2/4 restent exactes, mais M=8 produit
  de nombreuses divergences dans les logits FP16 par rapport au chemin
  token-major. Le seuil M=8 change donc le chemin d'exécution MoE et ne conserve
  pas l'arithmétique canonique ; aucun timing n'a été retenu. Le batch MoE
  complet est retiré, tandis que PERF-53 reste inchangé et exact.

### OPT-2026-09-20-RUST-PERF-55 — Expert partagé MoE multi-lignes — en cours

- Hypothèse : la divergence PERF-54 vient du routage/expert sparse à huit
  lignes, pas des projections d'expert partagé qui sont indépendantes par
  ligne. Conserver gate, top-k et experts routés en huit appels M=1, mais
  calculer `shared_expert` et son multiplicateur en M=1/2/4/8 doit mutualiser
  leurs lectures de poids tout en gardant l'arithmétique lossless.
- Baseline : PERF-53 **104,722 ms** médian pour huit positions, référence
  token-major **143,504 ms**. Protocole : séparer sans duplication les chemins
  routé/partagé du MoE, comparer logits FP16 et 80 états octet par octet pour
  M=1/2/4/8, puis deux séries ABBA. Rejet immédiat au premier écart. Statut :
  **en cours**, journalisé avant code.
- Première compilation interrompue par une accolade fermante manquante dans le
  helper de vérification ; aucun modèle, kernel ni timing exécuté. Correction
  syntaxique uniquement avant reprise du protocole inchangé.
- Exactitude physique M=1/2/4/8 : tous les logits FP16 et les 80 états sont
  identiques octet par octet au token-major. Deux séries ABBA M=8 donnent
  respectivement **94,658 ms** (93,190–95,924) contre 136,622 ms, puis
  **98,081 ms** (93,340–105,459) contre 144,954 ms, soit **1,44–1,48×** face à
  la référence du même processus. Comparé à PERF-53 (104,722 ms), l'expert
  partagé économise environ **6,6–10,1 ms** selon la passe. Statut :
  **validé**.
- Contrôles finaux : format, Clippy strict, 23 tests lib, 1 test CLI,
  14 contrats et build release MLX/chat réussissent. Kani 0.68 / CBMC 6.11
  vérifie **17/17 harnesses**, zéro échec et 2/2 couvertures. Comme auparavant,
  Kani n'exécute pas MLX/Metal ; le graphe GPU est couvert par les différentiels
  physiques exacts et les séries ABBA. Statut : **validé et intégré**, prêt à
  publier.

### OPT-2026-09-20-RUST-PERF-56 — Gate et top-k MoE multi-lignes — en cours

- Hypothèse : PERF-54 a seulement démontré que le calcul groupé des experts
  sparse diverge à M=8. La projection gate, le softmax et le kernel top-k sont
  indépendants par ligne et peuvent produire les routes des huit positions en
  un seul graphe, puis alimenter huit appels experts M=1 inchangés. Cette
  frontière complète PERF-55 sans toucher l'accumulation sparse.
- Baseline : PERF-55 **94,658–98,081 ms** médian pour huit positions. Protocole :
  batcher gate/softmax/top-k, découper indices et scores par ligne, exécuter les
  experts routés en M=1, puis comparer logits FP16 et 80 états pour M=1/2/4/8
  et deux séries ABBA. Rejet immédiat au premier écart. Statut : **en cours**,
  journalisé avant code.
- Résultat : **rejeté**. M=1/2/4 reste exact, mais M=8 diverge massivement
  dans les logits FP16 avant toute mesure. La projection gate/softmax/top-k
  multi-lignes change donc l'arithmétique ou les routes à cette largeur. Aucun
  timing n'est retenu ; gate, top-k et experts sparse reviennent entièrement
  en M=1, tandis que l'expert partagé PERF-55 reste intégré.

### OPT-2026-09-20-RUST-PERF-57 — Experts sparse batchés, routes M=1 — en cours

- Diagnostic PERF-56 : la gate Qwen est une matrice dense FP16 ; son matmul
  M=8 peut choisir un GEMM dont l'arrondi diffère du GEMV M=1. Pour isoler le
  calcul coûteux, produire gate/softmax/top-k séparément pour chaque ligne,
  concaténer ces routes exactes, puis exécuter uniquement `Exl3SwitchGlu` sur
  les huit lignes. L'expert partagé reste celui de PERF-55.
- Baseline : PERF-55 **94,658–98,081 ms** médian. Protocole : logits et 80
  états octet par octet pour M=1/2/4/8, puis deux séries ABBA. Cet essai est
  rejeté si le kernel expert multi-lignes change un seul résultat. Statut :
  **en cours**, journalisé avant code.
- Exactitude physique M=1/2/4/8 : tous les logits FP16 et les 80 états restent
  identiques octet par octet. Deux séries ABBA M=8 donnent **86,274 ms**
  (85,245–99,513) contre 138,620 ms, puis **86,132 ms** (85,483–86,212) contre
  139,159 ms, soit **1,61–1,62×** face au token-major. Par rapport à PERF-55,
  le batch sparse exact apporte encore environ **1,10–1,14×**. Statut :
  **validé**.
- Contrôles finaux : format, Clippy strict, 23 tests lib, 1 test CLI,
  14 contrats et build release MLX/chat réussissent. Kani 0.68 / CBMC 6.11
  vérifie **17/17 harnesses**, zéro échec et 2/2 couvertures ; MLX/Metal reste
  hors de sa portée et est vérifié ici par les différentiels physiques exacts.
  Statut : **validé et intégré**, prêt à publier.

### OPT-2026-09-20-RUST-PERF-58 — Normes et résiduels cible multi-lignes — en cours

- Observation : les 40 couches calculent encore input RMSNorm, résiduel,
  post RMSNorm et résiduel MLP dans huit graphes mono-ligne, bien que chaque
  opération ne réduise que le dernier axe et n'échange aucune donnée entre
  positions. Concaténer les huit hidden, appliquer ces opérations une fois,
  puis redécouper uniquement à la frontière des routes M=1 doit supprimer des
  centaines de dispatchs sans changer l'ordre arithmétique interne d'une ligne.
- Baseline : PERF-57 **86,132–86,274 ms** médian pour huit positions. Protocole :
  M=1/2/4/8 avec logits FP16 et 80 états strictement identiques, puis deux
  séries ABBA. Rejet à tout écart. Statut : **en cours**, journalisé avant code.
- Résultat : exact sur M=1/2/4/8, mais **rejeté pour absence de gain stable**.
  Deux séries donnent **87,399 ms** (85,138–88,621), puis **85,393 ms**
  (85,292–86,435), contre 86,132–86,274 ms pour PERF-57. Les plages se
  recouvrent et le premier passage régresse ; le batch normes/résiduels est
  retiré. Aucun gain n'est revendiqué.

### OPT-2026-09-20-RUST-PERF-59 — Routeur MoE groupé après gates exactes — validé

- Diagnostic PERF-56 : la projection dense de gate en M=8 change les arrondis,
  mais cela ne démontre pas que le softmax précis et le top-k changent une fois
  les logits mono-token préservés. Hypothèse : calculer les huit gates en M=1,
  concaténer leurs logits puis lancer un seul softmax/top-k par couche réduit les
  dispatchs sans changer aucune route ni aucun score.
- Baseline : PERF-57 **86,132–86,274 ms** médian pour huit positions, modèle
  Qwen3.6-35B-A3B EXL3 2.49 bpw sur M5, batterie. Protocole : comparaison exacte
  des logits FP16 et des 80 états pour M=1/2/4/8, puis deux séries ABBA avec le
  test physique ignoré. Rejet au premier écart ou si le gain n'est pas stable.
  Statut : **en cours**, journalisé avant code.
- Première commande interrompue avant compilation : `cargo` n'était pas dans le
  `PATH` de ce shell (`command not found`). Aucun test ni timing n'a été produit ;
  reprise avec le binaire Rust installé explicitement, protocole inchangé.
- Deuxième commande interrompue par le build script : `MLXL3_MLX_ROOT` n'était
  pas défini. Aucun test physique ni timing n'a démarré ; reprise avec le paquet
  MLX 0.32.2 déjà installé dans `.venv`, protocole inchangé.
- Le benchmark AB temporaire n'a pas compilé à sa première tentative, car
  `QwenSnapshot` n'est volontairement pas clonable. Aucun test/timing produit ;
  le test conserve une nouvelle vue du snapshot après chaque restauration sans
  modifier l'API de production, puis reprend le même protocole.
- Sa correction initiale a modifié par erreur le snapshot du test voisin et
  laissé celui du benchmark inchangé ; compilation encore interrompue, sans
  exécution. Les deux déclarations sont corrigées explicitement avant reprise.
- Exactitude : le différentiel physique M=1/2/4/8 conserve tous les logits FP16
  et les 80 états octet par octet. Deux séries ABBA isolant seulement le routeur
  donnent **84,588 ms** groupé contre 85,906 ms série, puis **88,248 ms** contre
  89,050 ms : gain reproductible de **0,8–1,3 ms** (**1,009–1,016×**) pour huit
  positions malgré la chauffe. Le commutateur AB temporaire est retiré ; seules
  les huit gates M=1 suivies d'un softmax/top-k M=8 restent en production.
- Statut : **validé et intégré**. Contrôles de jalon en cours avant publication ;
  le gain est un microbenchmark cible réel et ne prédit pas encore un débit
  DFlash2 bout en bout tant que sa boucle d'acceptation n'est pas intégrée.
- Premier contrôle de jalon arrêté par `cargo fmt --check` sur une ligne vide
  laissée après retrait du benchmark temporaire. Aucun autre contrôle n'a été
  lancé par cette commande ; formatage mécanique puis reprise complète.
- Contrôles finaux réussis : format, Clippy strict tous targets/features,
  23 tests lib, 1 test CLI, 14 contrats, build release et différentiel physique
  M=1/2/4/8. Kani 0.68 / CBMC 6.11 vérifie **17/17 harnesses**, zéro échec et
  2/2 couvertures ; ses bornes portent sur le Rust pur et n'incluent pas MLX ou
  Metal, couverts ici par le différentiel exact sur le modèle réel. Statut :
  **validé, intégré et prêt à publier**.

### OPT-2026-09-20-RUST-PERF-60 — TensorOps MoE dès 64 routes — rejeté

- Observation : le bundle cible M=8 produit 64 routes (`8 × top_k 8`), mais
  `Exl3SwitchGlu` ne sélectionne le QMM segmenté qu'à partir de 64 lignes, soit
  512 routes. Le kernel, son plan trié et ses buffers sont dimensionnés en
  slots/routes ; le seuil de lignes peut donc priver la vérification du chemin
  TensorOps existant.
- Hypothèse : choisir le chemin segmenté lorsque `rows × top_k >= 64` partage
  mieux les poids experts et réduit les QMV, sans nouveau kernel. Baseline :
  PERF-59 **84,588 ms** groupé contre 85,906 ms série dans sa première ABBA,
  puis 88,248 contre 89,050 ms sous chauffe, modèle Qwen3.6-35B-A3B EXL3
  2.49 bpw sur M5, batterie.
- Protocole : modifier uniquement le seuil, exiger l'identité octet par octet
  des logits FP16 et des 80 états M=1/2/4/8 avant toute mesure, puis deux séries
  ABBA. Rejet immédiat au premier écart, crash ou gain non stable. Statut :
  **en cours**, journalisé avant code.
- Résultat : **rejeté avant timing**. M=1/2/4 reste sur le chemin canonique,
  mais M=8 diverge massivement dans les logits FP16 dès que les 64 routes passent
  par le QMM TensorOps segmenté. Ce chemin ne peut donc pas remplacer le QMV
  mappé dans la vérification lossless, même si sa géométrie accepte les buffers.
  Le seuil `rows >= 64` est restauré ; aucune modification exécutable conservée.

### OPT-2026-09-20-RUST-PERF-61 — routeur dense M=8 en un dispatch — validé

- Observation : après PERF-59, chaque couche MoE conserve huit appels séparés
  à la projection dense FP16 `[2048, 256]` afin de reproduire exactement le
  résultat M=1 ; seuls softmax et top-k sont regroupés. Sur les 40 couches, cela
  laisse 320 petits dispatchs de gate dans une vérification de huit tokens.
- Hypothèse : un kernel Metal à grille 2D peut calculer les huit lignes dans un
  seul dispatch tout en gardant, pour chaque ligne, le même ordre de réduction
  que le GEMV M=1. Le gain visé est au moins 1 ms par bundle sans aucun écart de
  logits, routes ou états. Baseline : PERF-59, **84,588 ms** dans la première
  ABBA et **88,248 ms** sous chauffe, modèle Qwen3.6-35B-A3B EXL3 2.49 bpw sur
  M5, batterie.
- Protocole : tester d'abord les sorties brutes du gate contre huit appels M=1,
  puis exiger l'identité octet par octet des logits et 80 états pour M=1/2/4/8.
  Deux séries ABBA seulement après identité complète ; supprimer le prototype
  au premier écart non corrigeable sans chemin spécial fragile. Statut :
  **en cours**, journalisé avant code.
- Incident de validation : la première commande s'est arrêtée avant compilation,
  car `cargo` n'était pas dans le `PATH` non interactif. Aucun test n'a été
  exécuté ; reprise avec `/Users/justin/.cargo/bin/cargo` explicite.
- Deuxième incident de commande : le manifest est à la racine, pas dans
  `native/`; `cargo fmt --manifest-path native/Cargo.toml` a donc échoué avant
  compilation. Reprise depuis la racine avec `Cargo.toml`.
- Troisième incident de commande : le filtre qualifié
  `qwen35::tests::verification_widths_match_token_major` a compilé le crate mais
  sélectionné **0 test** (17 tests de lib filtrés). Il ne constitue donc aucune
  validation ; reprise avec le nom court découvert dans la liste Cargo.
- La reprise avec `--features mlx` a correctement sélectionné le code GPU mais
  le build script s'est arrêté avant compilation faute de `MLXL3_MLX_ROOT`.
  Reprise avec le paquet local `.venv/lib/python3.12/site-packages/mlx` déjà
  utilisé par les builds de l'app.
- Premier build du prototype avec l'environnement MLX correct : échec de
  compilation Rust avant exécution (`array::metal_kernel` non importé dans
  `lfm2.rs`). Correction limitée à l'import du module, puis même test relancé.
- Premier test GPU exécuté : échec à M=1 avant comparaison, car le chemin de
  vérification appelle aussi le helper réservé aux batches 2–8. Aucun résultat
  numérique obtenu. Le chemin M=1 reste sur `Projection::forward`; le kernel
  candidat n'est appelé que pour M≥2.
- Résultat du premier différentiel complet : M=1/2/4 identiques, mais **M=8
  diverge fortement** dans les logits finaux. Aucun timing conservé. Le kernel
  ne peut pas être intégré tel quel ; analyse réduite aux sorties brutes du gate
  avant toute autre modification de production.
- Test isolé sur un tenseur déterministe `[8,2048]` : sorties du gate strictement
  identiques pour M=2/4/8. Sur les activations réelles du différentiel M=8, le
  premier gate fautif ne diffère que sur **1 valeur FP16 / 2 048** ; cette unique
  différence suffit à changer une route proche de la frontière. Le défaut vient
  donc de l'ordre de réduction du GEMV MLX sur certaines valeurs, pas de
  l'adressage 2D du kernel.
- Révision : le kernel reproduit maintenant la géométrie exacte du GEMV M=1 de
  MLX 0.32.2 (`BM=4, BN=1, SM=1, SN=32, TM=4, TN=4`) tout en portant les
  lignes proposées sur la seconde dimension de grille. Le test gate isolé et le
  différentiel physique complet passent désormais pour M=1/2/4/8 : logits FP16
  et 80 états strictement identiques. L'instrumentation comparative temporaire
  est retirée avant benchmark.
- Contrôle avant ABBA : `cargo fmt --check` a demandé deux reformattages Rust
  purement mécaniques ; aucun benchmark n'a été lancé avec ce diff non formaté.
- Première ABBA physique, six paires alternées, sortie et états comparés à
  chaque passe : série **90,240 ms**, gate groupé **87,123 ms**, soit **1,036×**
  et **−3,117 ms** pour huit tokens. Échantillons série `[84,713; 87,950;
  89,542; 90,240; 90,733; 90,805]` ms, groupé `[84,268; 84,398; 86,908;
  87,123; 87,561; 89,121]` ms. Une seconde ABBA est requise sous la chauffe
  courante avant décision.
- Deuxième ABBA sous chauffe : série **87,123 ms**, gate groupé **86,425 ms**,
  soit **1,008×** et **−0,698 ms**. Échantillons série `[85,635; 86,768;
  86,786; 87,123; 87,626; 89,252]` ms, groupé `[85,098; 85,908; 86,191;
  86,425; 86,555; 87,384]` ms. Les deux séries sont positives et toutes leurs
  sorties/états sont identiques. Le benchmark temporaire est retiré ; le test
  gate M=2/4/8 et le différentiel modèle M=1/2/4/8 restent. Statut : **validé,
  intégré localement**.
- Contrôles finaux réussis : format, Clippy strict tous targets/features,
  23 tests lib, 1 test CLI, 14 contrats, build release MLX/chat, différentiel
  gate M=2/4/8 et différentiel modèle M=1/2/4/8. Kani 0.68 / CBMC 6.11
  vérifie **17/17 harnesses**, zéro échec et 2/2 couvertures. Ces propriétés
  bornées concernent le Rust pur ; Kani ne couvre ni MLX ni Metal, vérifiés ici
  uniquement par les différentiels physiques exacts. Statut : **validé,
  intégré et prêt à publier**.

### OPT-2026-09-20-RUST-PERF-62 — profil cible après gate batchée — diagnostic

- Objectif : localiser le coût résiduel du bundle exact M=8 avant toute nouvelle
  optimisation. PERF-61 mesure **86,425 ms** médian sous chauffe pour la cible,
  auxquels s'ajoutent environ **5,39 ms** pour le draft ; le plafond à 100 %
  d'acceptation est donc environ **87,1 tok/s**, pas 92 tok/s.
- Protocole prévu : sur le Qwen3.6-35B-A3B EXL3 2.49 bpw local, séparer par
  synchronisation physique le corps 40 couches de la projection `lm_head`, puis
  mesurer le `lm_head` seul sur le même hidden évalué. Une instrumentation de
  test temporaire sera supprimée après diagnostic. Conditions : M5 sur batterie,
  applications utilisateur actives et chauffe non contrôlée ; les temps servent
  à classer les goulots, pas à annoncer un gain. Statut : **en cours**.
- Mesure, sept répétitions : corps des 40 couches **71,992 ms** médian
  `[71,657; 71,824; 71,988; 71,992; 72,044; 72,161; 75,689]`, `lm_head`
  EXL3 M=8 seul **13,568 ms** médian `[13,452; 13,495; 13,529; 13,568;
  13,648; 13,660; 14,481]`. Le corps représente donc environ 84 % du temps
  séparé et reste la priorité, mais le head pèse encore environ 16 %.
- Aucun gain revendiqué : les synchronisations ajoutées changent la frontière
  de graphe. L'instrumentation temporaire est retirée. Statut : **diagnostic
  terminé**, données conservées pour sélectionner PERF-63.

### OPT-2026-09-20-RUST-PERF-63 — profil par famille de couche M=8 — diagnostic

- Hypothèse de diagnostic : parmi les **71,992 ms** du corps PERF-62, les 30
  couches Gated DeltaNet et les 10 couches attention n'ont pas le même coût ;
  choisir sans mesure entre récurrence, attention et MoE risquerait de refaire
  une piste déjà rejetée. Aucun changement de production prévu à ce stade.
- Protocole : une passe temporaire avec synchronisation après chaque couche,
  classement séparé des couches linéaires et attention, même contexte de trois
  tokens et bundle exact M=8. Les barrières ajoutent du coût et interdisent de
  sommer ces durées avec PERF-62 ; elles servent seulement à comparer les deux
  familles. Instrumentation retirée immédiatement après mesure. Statut :
  **en cours**.
- Résultat : médiane par couche avec barrière, **3,838 ms** pour les 30 couches
  Gated DeltaNet contre **3,324 ms** pour les 10 couches attention. Plages
  observées respectives **3,365–4,498 ms** et **3,064–4,186 ms**. Les couches
  linéaires sont un peu plus chères, mais les plages se recouvrent fortement,
  ce qui indique que leur MoE commun reste probablement majoritaire.
- Aucun gain revendiqué et aucune somme avec les 71,992 ms de PERF-62 : les 40
  barrières doublent presque le temps. Instrumentation retirée. Statut :
  **diagnostic terminé**.

### OPT-2026-09-20-RUST-PERF-64 — profil attention/GDN contre MoE — diagnostic

- Hypothèse de diagnostic : le coût commun aux deux familles vient surtout du
  MoE exact M=8 ; mesurer séparément sous-couche attention/GDN et MLP sur chaque
  couche permet de décider entre un nouveau kernel récurrent et une réduction
  de dispatch experts. Même modèle, contexte et bundle que PERF-63, avec
  synchronisations temporaires aux frontières. Les valeurs absolues ne seront
  pas additionnées au débit sans barrières. Statut : **en cours**.
- Résultat médian par couche : Gated DeltaNet **1,208 ms**, attention complète
  **0,878 ms**, MLP des couches linéaires **2,359 ms**, MLP des couches attention
  **2,354 ms**. Le MoE commun représente environ deux tiers du temps d'une
  couche synchronisée et ne dépend pratiquement pas de sa famille ; c'est le
  prochain goulot à décomposer. Aucun gain revendiqué, instrumentation retirée.
  Statut : **diagnostic terminé**.

### OPT-2026-09-20-RUST-PERF-65 — profil interne du MoE exact M=8 — diagnostic

- Hypothèse de diagnostic : après les gates batchées de PERF-61, les 64 routes
  d'experts sparse ou l'expert partagé doivent dominer le MoE à **~2,36 ms** par
  couche. Mesurer séparément routeur, experts sparse et expert partagé sur les
  40 couches, avec synchronisation temporaire, orientera le prochain kernel.
  Même modèle/contexte/bundle ; aucune somme avec le chemin sans barrières et
  aucune modification de production avant résultat. Statut : **en cours**.
- Résultat médian par couche avec barrières : routeur gate/softmax/top-k
  **0,210 ms**, experts sparse gate/up/down **0,857 ms**, expert partagé
  **0,289 ms**. Les routes sparse représentent environ 63 % de ces trois
  sous-blocs mesurés et sont le seul prochain candidat assez lourd.
- Aucun gain revendiqué ; instrumentation supprimée. Statut : **diagnostic
  terminé**.

### OPT-2026-09-20-RUST-PERF-66 — quatre tiles par threadgroup expert M=8 — validé

- Observation : le chemin mapped des 64 routes utilise actuellement `NT=2`
  dès que le nombre global de tiles dépasse 1 024, donc 2 048 threadgroups pour
  gate/up et 4 096 pour down à chaque couche. Les sorties tiles sont
  indépendantes ; `NT=4` divise ces lancements par deux mais double les
  accumulateurs par thread et peut réduire l'occupation.
- Hypothèse : réserver `NT=4` aux mapped-QMV ayant au moins 64 routes sur M5
  réduit le sous-bloc sparse sans changer une opération, un poids ou l'ordre de
  réduction d'une sortie. Baseline cible complète PERF-61 : **86,425 ms** sous
  chauffe ; sous-bloc sparse PERF-65 : **0,857 ms** médian par couche avec
  barrières. Protocole : exactitude M=1/2/4/8, puis deux ABBA cible complète ;
  rejet au premier écart ou si le gain n'est pas reproductible. Statut :
  **en cours**.
- Exactitude : différentiel modèle M=1/2/4/8 réussi, avec logits FP16 et 80
  états octet par octet identiques au chemin token-major. Les deux ABBA
  comparent aussi chaque sortie et état entre NT2 et NT4.
- Première ABBA : NT2 **86,462 ms** contre NT4 **81,168 ms**, soit **1,065×**
  et **−5,294 ms**. Échantillons NT2 `[84,808; 85,233; 85,308; 86,462;
  89,155; 89,592]`, NT4 `[80,445; 80,807; 80,865; 81,168; 83,006;
  84,597]` ms.
- Deuxième ABBA sous chauffe : NT2 **84,944 ms** contre NT4 **82,508 ms**,
  soit **1,030×** et **−2,436 ms**. Échantillons NT2 `[83,909; 83,915;
  84,129; 84,944; 87,386; 87,838]`, NT4 `[81,444; 81,621; 81,747;
  82,508; 85,086; 131,711]` ms ; le dernier outlier candidat est conservé et
  n'inverse pas la médiane.
- Décision : **validé, intégré localement**. Le commutateur AB temporaire est
  retiré ; la règle production reste minimale (`M5`, au moins 64 lignes mapped,
  largeur divisible par quatre tiles).
- Contrôles finaux réussis : format, Clippy strict tous targets/features,
  23 tests lib, 1 test CLI, 14 contrats, build release MLX/chat et différentiel
  physique M=1/2/4/8. Kani 0.68 / CBMC 6.11 vérifie **17/17 harnesses**,
  zéro échec et 2/2 couvertures. Ses propriétés bornées ne couvrent pas MLX ou
  Metal ; le chemin GPU est couvert par le différentiel modèle exact, pas par
  une preuve formelle. Statut : **validé, intégré et prêt à publier**.

### OPT-2026-09-20-RUST-PERF-67 — huit tiles par threadgroup expert M=8 — rejeté

- Hypothèse : après le gain NT4 de PERF-66, `NT=8` divise encore par deux les
  threadgroups sparse. Il porte toutefois 64 accumulateurs FP32 par thread et
  peut faire chuter l'occupation ou provoquer du spill ; ce risque impose un
  essai isolé plutôt qu'une généralisation.
- Baseline appariée : production NT4 de PERF-66, **81,168–82,508 ms** médian
  suivant la série pour la cible complète M=8. Protocole : NT4/NT8 alternés sur
  le même modèle et état, égalité stricte des logits/80 états à chaque passe,
  deux séries seulement si la première gagne. Rejet au premier écart, erreur
  Metal ou médiane non meilleure. Statut : **en cours**.
- Résultat : exact mais nettement plus lent. NT4 **82,843 ms** médian
  `[82,194; 82,554; 82,827; 82,843; 83,781; 83,909]` contre NT8
  **111,210 ms** `[109,696; 109,884; 110,480; 111,210; 112,235; 601,130]`,
  soit une régression médiane de **25,5 %** et un outlier extrême. Le surcoût
  d'accumulateurs/pression registres domine la réduction de threadgroups.
- Décision : **rejeté après une série**, comme prévu par le protocole ; NT8,
  son commutateur et son benchmark temporaire sont retirés. Production reste
  sur NT4 de PERF-66.

### OPT-2026-09-20-RUST-PERF-68 — épilogue sparse Hadamard/réduction fusionné — rejeté

- Observation : après chaque down sparse, `finish_and_reduce` matérialise un
  Hadamard FP16 de 64×2048, deux multiplications puis une somme top-8. PERF-65
  inclut cette chaîne dans les **0,857 ms** sparse, mais PERF-09 n'avait testé
  qu'une compilation MLX explicite, pas un kernel Metal fusionné.
- Hypothèse : un threadgroup par bloc de 128 sorties peut reproduire le radix
  16 puis radix 8 du Hadamard MLX, ses arrondis FP16, les scales/scores et la
  somme top-8 en un dispatch, sans buffer Hadamard intermédiaire. Périmètre
  initial : mapped sparse avec au moins 64 slots ; chemins decode M=1 et prefill
  segmenté inchangés.
- Baseline : production NT4 PERF-66, cible M=8 **~81–83 ms**. Protocole : rejet
  immédiat si logits/80 états M=1/2/4/8 diffèrent ; sinon deux ABBA complètes
  fusion/référence. Le kernel est retiré si l'ordre FP16 exact n'est pas
  reproductible ou si les deux médianes ne gagnent pas. Statut : **en cours**.
- Premier différentiel modèle : M=1/2/4 passent par la référence, M=8 diverge
  fortement dans les logits. Aucun timing lancé. Le kernel n'est pas éligible
  en l'état ; un différentiel isolé de l'épilogue doit déterminer si l'écart
  vient du Hadamard ou de la somme FP16 avant décision finale.
- Le premier différentiel isolé confirme une erreur dans le Hadamard : même avec
  `top_k=1`, **435/8 192** valeurs diffèrent ; avec scales/scores unitaires,
  **500/8 192** diffèrent. La suite de butterflies radix-2 ne reproduit donc
  pas les arrondis du kernel MLX, malgré des résultats proches.
- Révision minimale : le prototype reproduit ensuite exactement le radix-16,
  cast FP16 intermédiaire puis radix-8 de MLX avec huit threads. Le Hadamard
  seul devient exact (**0/8 192** écarts), tout comme l'épilogue production
  top-8 (**0/1 024** écart) ; le différentiel complet logits + 80 états
  M=1/2/4/8 réussit aussi octet par octet.
- ABBA cible complète : référence **83,459 ms** médiane
  `[81,752; 82,383; 83,277; 83,459; 83,673; 88,411]` contre fusion
  **84,892 ms** `[83,243; 84,102; 84,408; 84,892; 85,400; 86,358]`, soit
  **−1,7 %**. Le faible nombre de threads et les registres nécessaires aux
  16 sorties annulent les dispatchs/buffers économisés.
- Décision : **rejeté après une série**, conformément au protocole. Kernel,
  commutateur et tests temporaires supprimés ; production reste strictement
  identique à PERF-66. Le résultat négatif établit aussi qu'une fusion exacte
  doit préserver le découpage radix-16/radix-8 de MLX, pas sept butterflies
  radix-2 génériques.

### OPT-2026-09-20-RUST-PERF-69 — NT4 QMV batch pour grandes sorties — en cours

- Observation : PERF-62 mesure encore **13,568 ms** pour le `lm_head` M=8,
  soit près de 16 % de la cible. Son QMV batch 2048→248 320 utilise `NT=2`
  dès 1 024 tiles, alors que PERF-66 démontre que `NT=4` gagne sur les QMV
  mapped M=8 en divisant les threadgroups, sans changer l'accumulation interne.
- Hypothèse : appliquer `NT=4` uniquement au QMV batch M=8 et aux sorties dont
  le nombre de tiles est divisible par quatre réduit surtout le coût du
  `lm_head`; M=1 et les petits batches restent inchangés. Aucun nouveau kernel,
  seulement la géométrie déjà validée `NT=4`.
- Baseline : production PERF-66, cible complète M=8 **~81–83 ms** ; `lm_head`
  diagnostique **13,568 ms**. Protocole : identité stricte logits + 80 états
  M=1/2/4/8, puis deux ABBA complètes NT2/NT4 si la première gagne. Rejet au
  premier écart Metal/numérique ou si la médiane n'est pas meilleure. Statut :
  **en cours**, journalisé avant code.
- Exactitude : différentiel physique M=1/2/4/8 réussi, logits FP16 et 80 états
  octet par octet identiques au chemin token-major. Les 24 passages ABBA
  comparent également sortie et état entre NT2 et NT4.
- Première ABBA : NT2 **82,504 ms** `[81,448; 82,202; 82,417; 82,504;
  82,823; 88,334]` contre NT4 **80,339 ms** `[79,315; 80,034; 80,127;
  80,339; 80,895; 81,314]`, soit **1,027×** et **−2,165 ms**.
- Deuxième ABBA : NT2 **83,625 ms** `[82,150; 83,268; 83,488; 83,625;
  83,779; 83,877]` contre NT4 **80,526 ms** `[79,753; 80,149; 80,379;
  80,526; 80,622; 81,686]`, soit **1,038×** et **−3,098 ms**.
- Décision : **validé et intégré localement** sur M5 pour `matrix_rows >= 8`
  et largeur divisible par quatre tiles. M=1 et les autres GPU gardent leur
  géométrie précédente. Commutateur et benchmark temporaires supprimés ;
  contrôles complets/Kani requis avant publication.
- Contrôles finaux réussis : format, `git diff --check`, Clippy strict tous
  targets/features, 23 tests lib, 1 test CLI, 14 contrats, build release
  MLX/chat et différentiel physique M=1/2/4/8. Kani 0.68 / CBMC 6.11 vérifie
  **17/17 harnesses**, zéro échec et 2/2 couvertures. Les propriétés Kani
  portent sur le Rust pur ; la géométrie MLX/Metal est couverte par le
  différentiel exact du modèle réel, pas par une preuve formelle. Statut :
  **validé, intégré et prêt à publier**.

### OPT-2026-09-20-RUST-PERF-70 — séquence GDN exacte en un kernel — validé

- Observation : `GatedDelta::forward_verification` batch déjà ses projections,
  mais exécute encore huit convolutions mono-token et huit appels récurrents
  `step_with_gates` par couche. Le shader de production contient pourtant une
  boucle temporelle `T` et indexe déjà q/k/v/a/b à chaque pas ; seule la garde
  Rust le limite artificiellement à `T=1`.
- Hypothèse : produire la convolution causale des huit lignes en une opération,
  puis appeler le même shader gates fusionnées avec `T<=8`, conserve exactement
  l'ordre récurrent interne et supprime 14 dispatchs par couche GDN. Les calculs
  de gate et d'état restent identiques ; aucune spéculation ni approximation.
- Baseline : PERF-69 **80,339–80,526 ms** M=8 ; diagnostic PERF-64 : bloc GDN
  **1,208 ms** par couche avec barrières. Protocole : différentiel strict
  logits + 80 états M=1/2/4/8 avant tout timing, puis deux ABBA si exact et plus
  rapide. Rejet immédiat au premier écart ; chemins decode M=1 et prefill >8
  inchangés. Statut : **en cours**, journalisé avant code.
- Correctif durant l'essai : le premier prototype compilait encore le shader
  avec `T=1`, alors que les buffers contenaient plusieurs lignes ; M=2 a donc
  échoué nettement. Le header et la clé de cache Metal incluent désormais le
  vrai `T`. Après ce correctif de géométrie, le différentiel physique complet
  M=1/2/4/8 réussit : logits FP16 et 80 états identiques octet par octet.
- Première ABBA M=8 : série mono-token **81,455 ms** médiane
  `[79,857; 80,279; 80,711; 81,455; 88,073; 89,369]` contre séquence fusionnée
  **75,632 ms** `[71,448; 73,194; 75,118; 75,632; 77,829; 81,426]`, soit
  **1,077×**.
- Deuxième ABBA M=8 : série mono-token **84,435 ms** médiane
  `[78,691; 78,705; 81,864; 84,435; 86,234; 90,731]` contre séquence fusionnée
  **72,540 ms** `[71,769; 71,902; 72,067; 72,540; 77,873; 80,673]`, soit
  **1,164×**. Chaque passage compare les logits et les 80 états exactement.
- Décision : **validé et intégré localement** pour la vérification exacte
  `T<=8`. Le benchmark et le commutateur série temporaires sont retirés. À
  titre de borne, 72,540 ms de target plus 5,39 ms de draft donneraient
  **~102,7 tok/s** si les huit propositions étaient toujours acceptées ; ce
  n'est pas une mesure bout en bout et ne préjuge ni de l'acceptation réelle,
  ni de l'orchestration/rollback/streaming. Contrôles complets et Kani requis
  avant publication.
- Contrôles finaux réussis : format, `git diff --check`, Clippy strict tous
  targets/features, 23 tests lib, 1 test CLI, 14 contrats, build release
  MLX/chat et différentiel physique M=1/2/4/8. Kani 0.68 / CBMC 6.11 vérifie
  **17/17 harnesses**, zéro échec et 2/2 couvertures. Kani couvre le Rust pur ;
  le shader Metal et la géométrie temporelle sont couverts par le différentiel
  physique exact, pas par une preuve formelle. Statut : **validé, intégré et
  prêt à publier**.

### OPT-2026-09-20-RUST-PERF-71 — débit DFlash2 bout en bout — validé, activation rejetée

- Observation : le dépôt possède le lecteur du package Splash, le draft Q4,
  le sélecteur et la vérification cible exacte, mais `main.rs` génère encore
  exclusivement token par token. Le microbenchmark draft à contexte vide et
  la borne calculée de PERF-70 ne mesurent donc pas un DFlash2 fonctionnel.
- Hypothèse : raccorder le conditionnement par captures cible, la proposition
  DFlash2 officielle, la vérification exacte, l'acceptation greedy, le commit /
  rollback et le streaming permet de mesurer le débit réellement délivré sans
  modifier la sortie greedy. La version minimale réutilisera les structures et
  kernels existants ainsi que la sémantique de référence amont ; aucun nouveau
  framework ni chemin approximatif.
- Baselines connues, non comparables comme résultat final : decode ordinaire
  Qwen **~43,719 tok/s** (ancienne session PERF-31), draft partiel
  **~4,621 ms** (contexte vide), target M=8 PERF-70 **72,540–75,632 ms**.
  Protocole : prompts fixes greedy, warmup, alternance DFlash désactivé/activé,
  au moins trois générations utiles ; mesurer tokens émis / temps decode,
  acceptation par position, coût draft/target/rollback, TTFT et mémoire. La
  séquence DFlash doit être exactement identique au greedy ordinaire. Statut :
  **en cours**, journalisé avant raccord et benchmark.
- Premier smoke physique (12 tokens, 1 répétition) : compilation Rust/Metal
  réussie et exécution arrivée jusqu'au verify cible, puis arrêt contrôlé avant
  mesure avec `invalid DFlash target logits`. La tête renvoie légitimement
  `[1,T,V]` alors que le nouveau row-argmax validait seulement `[T,V]`.
  Statut : **échec diagnostique, corrigé localement** en normalisant toute forme
  dont la dernière dimension vaut `V` et qui contient 1 à 8 lignes ; aucune
  métrique de ce passage n'est retenue.
- Le smoke corrigé est exact sur 12 tokens : greedy **46,487 tok/s**, DFlash2
  **57,283 tok/s**, 14/14 propositions acceptées, soit **1,232×**. Cette série
  reste trop courte pour conclure et n'est pas retenue comme chiffre principal.
- Mesure utile, même prompt anglais, greedy déterministe, 48 tokens, warmup puis
  trois alternances greedy/DFlash2, Mac M5 :
  - passage 0 : **46,947 / 37,201 tok/s**, 39/63 acceptées (**61,9 %**),
    draft 0,160 s, target 0,690 s, rollback 0,412 s ;
  - passage 1 : **46,995 / 44,482 tok/s**, 39/63 (**61,9 %**), draft
    0,177 s, target 0,752 s, rollback 0,127 s ;
  - passage 2 : **41,085 / 41,570 tok/s**, 39/63 (**61,9 %**), draft
    0,189 s, target 0,808 s, rollback 0,132 s.
- Médianes : greedy **46,947 tok/s**, DFlash2 **41,570 tok/s**, soit
  **0,885×** (**−11,5 %**). Chaque passage compare toute la séquence de 48
  tokens ; aucun écart n'a été observé. Le prefill capturé vaut 0,152–0,177 s
  et la matérialisation initiale du contexte draft 0,007–0,010 s sur ce prompt.
- Interprétation : la vérification M=8 est bien accélérée, mais à 61,9 %
  d'acceptation le snapshot/restore puis recalcul exact du préfixe retenu coûte
  0,127–0,132 s après échauffement. Il faut un commit sélectif des états
  GDN/KV, sans second passage cible, avant d'espérer un gain bout en bout.
  La borne parfaite **~102,7 tok/s** de PERF-70 n'est donc pas représentative.
- Décision : **validé comme benchmark lossless, rejeté pour activation
  production**. Le raccord minimal et le test physique restent disponibles
  pour la prochaine optimisation du commit sélectif ; CLI/GUI continuent le
  greedy ordinaire. Statut d'intégration : code local, contrôles finaux requis
  avant publication.

### OPT-2026-09-20-RUST-PERF-72 — commit sélectif DFlash2 sans recalcul — validé

- Observation : PERF-71 mesure DFlash2 à **41,570 tok/s** contre greedy
  **46,947 tok/s**, avec 61,9 % d'acceptation. Après échauffement, le second
  passage cible nécessaire au rollback/recommit coûte encore 0,127–0,132 s
  sur neuf blocs et transforme le gain de vérification batchée en régression.
- Hypothèse : conserver, uniquement pendant le verify DFlash, l'état GDN exact
  après chacune des huit positions puis tronquer les KV/conv à la longueur
  acceptée permet de committer le préfixe sans restaurer ni recalculer le
  target. Le chemin greedy et le verify ordinaire ne doivent payer aucun buffer
  d'historique supplémentaire.
- Baseline/protocole : même prompt et mêmes 48 tokens que PERF-71, warmup puis
  trois alternances greedy/DFlash2. Exiger l'égalité de toute la séquence et de
  l'état committé avec un recalcul de référence pour chaque largeur 1..8 avant
  timing. Mesurer tok/s, acceptation, draft, target et coût de commit ; rejeter
  au premier écart. Statut initial : **en cours**, journalisé avant code.
- Implémentation : le verify DFlash conserve l'état GDN FP32 exact après chaque
  position et la base des caches attention. Le commit garde directement l'état
  retenu, tronque KV et convolution puis corrige l'offset. Le chemin greedy et
  le verify non DFlash ne créent aucun historique supplémentaire.
- Contrôle d'état physique : pour chaque largeur retenue de 1 à 8, les **80
  tableaux d'état** du vrai Qwen cible sont identiques au recalcul exact du
  préfixe (`selective_dflash_commit_matches_exact_prefix`). Aucun écart.
- Mesure bout en bout, trois alternances, 48 tokens exacts :
  - passage 0 : greedy **48,405 tok/s**, DFlash2 **54,456 tok/s**, 39/63
    propositions acceptées (**61,9 %**), draft 0,160 s, target 0,702 s,
    commit 0,001 s ;
  - passage 1 : **48,325 / 54,170 tok/s**, 39/63, draft 0,159 s, target
    0,708 s, commit 0,001 s ;
  - passage 2 : **48,293 / 54,619 tok/s**, 39/63, draft 0,158 s, target
    0,702 s, commit 0,001 s.
- Médianes : greedy **48,325 tok/s**, DFlash2 **54,456 tok/s**, soit
  **1,127× (+12,7 %)**. Les trois séquences complètes sont strictement
  identiques. Le prefill capturé vaut 0,152–0,155 s et la construction initiale
  du contexte draft 0,008 s. Le coût de commit remplace le rollback/recalcul de
  0,127–0,132 s de PERF-71 par environ **0,001 s**.
- Décision : **validé et intégré localement** dans le chemin de benchmark exact.
  Le gain est réel mais n'atteint pas 100 tok/s avec cette acceptation ; le
  CLI/GUI n'activent pas encore automatiquement DFlash2. Contrôles finaux et
  Kani requis avant publication.
- Contrôles finaux réussis : `git diff --check`, format Rust, Clippy strict
  tous targets/features, **23 tests lib + 1 CLI + 14 contrats**, build release
  MLX/chat, différentiel physique des 80 états pour les largeurs 1..8 et trois
  passages physiques bout en bout. Kani 0.68 / CBMC 6.11 vérifie **17/17
  harnesses**, zéro échec et 2/2 couvertures. Kani couvre le Rust pur ; les
  kernels Metal et l'état MLX sont couverts par les différentiels physiques,
  pas par une preuve formelle complète. Statut : **validé et prêt à publier**.

### OPT-2026-09-20-RUST-PERF-73 — largeur de vérification DFlash — validé

- Observation : PERF-72 atteint **54,456 tok/s** contre **48,325 tok/s**
  (`+12,7 %`), mais le target verify M=8 domine encore à environ **0,702 s**
  sur neuf blocs, contre 0,160 s pour le draft, avec seulement **61,9 %** des
  propositions acceptées. Le sélecteur greedy a été comparé au code MLX
  officiel DFlash2 : top-k, score unary + transition et marche depuis l'ancre
  sont identiques ; aucune correction évidente n'y est disponible.
- Hypothèse : limiter la vérification exacte aux N premières propositions peut
  réduire le coût target lorsque les chaînes longues cassent tôt. La doc MLX
  DFlash recommande aussi des blocs `<=5` avec les matmuls quantifiés, mais ce
  conseil n'est qu'un indice : MLXL3 emploie ses propres kernels EXL3 et doit
  être mesuré physiquement.
- Protocole prévu : ajouter uniquement un réglage de benchmark, balayer N=1..7
  sur le même prompt, 48 tokens et greedy déterministe, puis confirmer les
  meilleurs N par trois alternances contre la baseline. Mesurer tok/s bout en
  bout, acceptation, blocs et temps draft/target/commit. Exiger l'égalité exacte
  de toute la séquence avec le greedy ordinaire ; rejeter toute largeur qui
  diverge. Aucun gain ne sera extrapolé au CLI/GUI. Statut : **en cours**,
  journalisé avant code.
- Balayage d'orientation, un passage de 32 tokens exacts par largeur : N=1
  **42,081 tok/s**, N=2 **52,827**, N=3 **56,103**, N=4 **51,624**, N=5
  **64,269**, N=6 **56,293**, N=7 **65,398**. Toutes les séquences égalent le
  greedy. Les baselines greedy ont varié de 42,892 à 49,526 tok/s pendant ce
  balayage ; ces chiffres courts ne suffisent donc pas à départager N=5 et
  N=7. Confirmation prévue sur 48 tokens et trois alternances pour ces deux
  largeurs. Statut intermédiaire : **non concluant**.
- Confirmation 48 tokens, trois alternances exactes : N=5 donne
  **59,116 tok/s** contre greedy **48,678 tok/s**, soit **1,214× (+21,4 %)**,
  avec 38/50 propositions acceptées (76,0 %), 10 blocs, draft 0,171–0,172 s,
  target 0,621–0,627 s et commit 0,001 s. N=7 donne une médiane de
  **52,182 tok/s** contre greedy **45,032 tok/s** sur une machine qui ralentit
  pendant la seconde série, avec 39/63 acceptées, 9 blocs et target
  0,704–0,766 s. Toutes les sorties sont identiques au greedy.
- Décision : **validé**. N=5 remplace N=7 comme largeur par défaut du benchmark
  exact ; le gain médian contre sa baseline passe de +12,7 % à **+21,4 %**.
  Il reste un chemin de benchmark et n'est pas annoncé comme actif dans le
  CLI/GUI.
- Revalidation finale après retrait de PERF-74, trois nouvelles alternances :
  greedy médian **47,545 tok/s**, DFlash **59,345 tok/s**, soit **1,248×
  (+24,8 %)**, toujours 38/50 acceptées et trois séquences exactes. Draft
  0,170–0,177 s, target 0,618–0,637 s, commit 0,001 s. Les deux campagnes
  indépendantes placent donc le gain validé entre **+21,4 % et +24,8 %**, avec
  un débit DFlash médian stable de 59,116–59,345 tok/s.
- Contrôles finaux : `git diff --check`, format Rust, Clippy strict tous
  targets/features, **23 tests lib + 1 CLI + 14 contrats**, build release,
  différentiel physique des 80 états puis trois passages physiques exacts.
  Kani 0.68 / CBMC 6.11 vérifie **17/17 harnesses**, zéro échec et 2/2
  couvertures. Kani ne couvre pas les kernels Metal/MLX ; ceux-ci restent
  vérifiés par les différentiels physiques bornés. Statut : **validé et prêt à
  publier**.

### OPT-2026-09-20-RUST-PERF-74 — sélecteur DFlash limité au préfixe — rejeté

- Observation : avec N=5, le draft calcule encore top-k, arêtes et marche du
  sélecteur pour sept positions alors que les deux dernières sont jetées. Les
  six couches draft restent M=8 car leur TensorOps est spécialisé, mais le
  sélecteur Metal peut borner ses grilles et sorties sans toucher aux poids ni
  à la qualité.
- Hypothèse : compiler le sélecteur avec le nombre de propositions réellement
  vérifié réduit un peu le temps draft, sans modifier les cinq premiers choix
  car la marche greedy est causale.
- Protocole : même prompt, N=5, 48 tokens, trois alternances ; égalité stricte
  avec greedy, comparaison aux **59,116 tok/s** et 0,171 s draft de PERF-73.
  Rejeter si le débit ne progresse pas au-delà du bruit ou si un token diverge.
  Statut initial : **en cours**, journalisé avant code.
- Résultat : sorties exactes, mais draft **0,173–0,181 s** et débit médian
  **57,570 tok/s** sur une machine ralentie, contre 0,171–0,172 s et
  59,116 tok/s avant changement. La réduction des grilles de sélection est
  noyée par la compilation/ordonnancement et n'apporte aucun gain mesurable.
- Décision : **rejeté** ; le sélecteur limité a été retiré. Seule la largeur
  de vérification N=5 de PERF-73 est conservée.

### OPT-2026-09-20-RUST-PERF-75 — NT4 grandes projections au verify M=6 — rejeté

- Observation : PERF-73 retient cinq propositions, donc six lignes target.
  `Exl3Linear::forward_qmv_batch` n'active pourtant le parcours NT4 M5 qu'à
  partir de huit lignes ; le `lm_head` 2048→248320 repasse ainsi sur NT2.
  PERF-69 avait validé NT4 à M=8 avec −2,2 à −3,1 ms par verify exact.
- Hypothèse : étendre uniquement ce seuil M5 de 8 à 6 conserve l'arithmétique
  de chaque sortie et réduit le `lm_head` M=6. Aucun changement de draft,
  d'acceptation ou de sampling.
- Baseline : PERF-73 revalidé à greedy **47,545 tok/s**, DFlash N=5
  **59,345 tok/s**, draft 0,170–0,177 s, target 0,618–0,637 s sur dix blocs.
  Protocole : ajouter M=6 au différentiel exact target, puis trois alternances
  E2E de 48 tokens. Rejeter au premier écart de logits/80 états ou si le temps
  target ne baisse pas au-delà du bruit. Statut : **en cours**, journalisé
  avant code.
- Exactitude : le différentiel physique M=1/2/4/6/8 conserve les logits FP16
  et les 80 états octet par octet.
- Mesure E2E, trois alternances de 48 tokens : greedy **46,385 tok/s** médian,
  DFlash **58,676 tok/s** médian, acceptation **38/50 (76 %)**. Le temps target
  reste à **0,622–0,629 s** sur dix blocs, contre **0,618–0,637 s** avant le
  changement ; aucun gain ne dépasse le bruit, et le débit reste sous les
  **59,345 tok/s** de PERF-73.
- Décision : **rejeté**. Le seuil M=8 et la matrice de test initiale sont
  restaurés ; aucune modification exécutable de cet essai n'est conservée.

### OPT-2026-09-20-RUST-PERF-76 — NT4 du down MoE à 48 routes — rejeté

- Observation : avec cinq propositions, chaque couche MoE vérifie six tokens.
  Les `gate_proj`/`up_proj` traitent 96 lignes et utilisent déjà le chemin NT4,
  mais le `down_proj` traite exactement 48 routes et retombe sur NT2 à cause du
  seuil `rows >= 64` de `expert_mapped`.
- Hypothèse : autoriser le même kernel NT4 M5 dès 48 routes divise les groupes
  du down sparse sans changer l'accumulation d'une sortie. Les chemins M=1 et
  hors M5 restent inchangés.
- Baseline : PERF-75 revalide DFlash N=5 à **58,676 tok/s**, target
  **0,622–0,629 s**, draft **0,174–0,176 s**, acceptation **76 %**. Protocole :
  différentiel physique exact M=1/2/4/6/8, puis trois alternances E2E de
  48 tokens. Rejet au premier écart ou si le débit/temps target ne gagne pas
  au-delà du bruit. Statut : **en cours**, journalisé avant code.
- Exactitude : le différentiel physique M=1/2/4/6/8 conserve les logits FP16
  et les 80 états octet par octet.
- Mesure E2E, trois alternances de 48 tokens : greedy **43,783 tok/s** médian,
  DFlash **54,097 tok/s** médian, acceptation **38/50 (76 %)**. Le temps target
  régresse à **0,631–0,707 s** et le draft à 0,175–0,192 s sous chauffe ; même
  le meilleur passage reste inférieur à PERF-73.
- Décision : **rejeté**. Le seuil `rows >= 64` et la matrice de test initiale
  sont restaurés ; aucune modification exécutable de cet essai n'est conservée.

### OPT-2026-09-20-RUST-PERF-77 — NT4 des projections groupées au verify M=6 — rejeté

- Observation : `Exl3Group::forward_qmv_batch` conserve NT2 lorsque sa largeur
  concaténée dépasse 1 024 tiles, même sur M5 et six lignes, alors que les
  projections linéaires non groupées M=8 bénéficient déjà de NT4 (PERF-69).
- Hypothèse : sélectionner la géométrie NT4 existante uniquement sur M5,
  `matrix_rows >= 6` et largeur divisible par quatre réduit les projections
  groupées du verify sans toucher au decode M=1 ni à l'arithmétique d'une
  sortie.
- Baseline : production PERF-73 **59,345 tok/s** ; mesures chaudes récentes
  PERF-75 target **0,622–0,629 s** et PERF-76 meilleur target **0,631 s**.
  Protocole : différentiel physique exact M=1/2/4/6/8, puis trois alternances
  E2E de 48 tokens. Rejet au premier écart ou sans amélioration reproductible.
  Statut : **en cours**, journalisé avant code.
- Exactitude : le différentiel physique M=1/2/4/6/8 conserve les logits FP16
  et les 80 états octet par octet.
- Mesure E2E, trois alternances de 48 tokens : greedy **47,812 tok/s** médian,
  DFlash **57,427 tok/s** médian, acceptation **38/50 (76 %)**, target
  **0,636–0,640 s**. La cible est plus lente que PERF-75 et le débit reste sous
  PERF-73 malgré une baseline greedy revenue à son niveau normal.
- Décision : **rejeté**. La géométrie NT2 production et la matrice de test
  initiale sont restaurées ; aucune modification exécutable n'est conservée.

### OPT-2026-09-20-RUST-PERF-78 — sélection globale Viterbi DFlash — rejeté

- Observation : le sélecteur calcule déjà les 16 candidats, leurs scores
  unaires et toutes les transitions 16×16 pour sept positions, mais choisit
  ensuite gloutonnement le meilleur token local. Une erreur précoce réduit
  directement le nombre de tokens acceptés et force une nouvelle vérification
  target complète.
- Hypothèse : le chemin Viterbi maximisant la somme globale unary+transition
  sur les sept positions exploite les scores déjà calculés, sans nouveau
  dispatch ni modèle, et peut augmenter l'acceptation. L'inférence reste
  lossless : chaque proposition est toujours vérifiée par le modèle cible et
  le premier token divergent est rejeté.
- Baseline : PERF-73 **59,345 tok/s**, **38/50 (76 %)** acceptés, dix blocs,
  target **0,618–0,637 s** pour 48 tokens. Protocole : remplacer uniquement le
  choix final mono-thread, exiger l'égalité complète des tokens target E2E,
  puis trois alternances de 48 tokens. Rejet si l'acceptation ou le débit ne
  progresse pas de manière reproductible. Statut : **en cours**, journalisé
  avant code.
- Résultat E2E exact, trois alternances de 48 tokens : greedy cible
  **45,941 tok/s** médian, DFlash Viterbi **51,534 tok/s**, acceptation
  **37/55 (67,3 %)** et onze blocs. Le texte reste strictement identique au
  greedy target, mais le chemin global choisit moins bien les premiers tokens
  utiles que le sélecteur glouton et ajoute une vérification complète.
- Décision : **rejeté**. Le shader glouton et sa clé Metal d'origine sont
  restaurés ; aucune modification exécutable de cet essai n'est conservée.

### OPT-2026-09-20-RUST-PERF-79 — calibration du poids de transition — validé

- Observation : le sélecteur glouton additionne les logits unaires et le score
  de transition avec un poids implicite de 1. La quantification BF16/Q4 et le
  port Metal peuvent changer leur échelle relative ; le calcul des deux scores
  est déjà payé.
- Hypothèse : calibrer un unique coefficient global de transition augmente la
  probabilité que les premiers tokens proposés coïncident avec le modèle cible,
  sans coût significatif et sans modifier la validation lossless.
- Baseline : poids 1, PERF-73 **38/50 (76 %)**, dix blocs, **59,345 tok/s**.
  Protocole : matrice courte `{0; 0,25; 0,5; 0,75; 1; 1,25; 1,5; 2}` sur le
  même prompt et 48 tokens ; retenir seulement un candidat qui réduit les blocs
  ou améliore l'acceptation, puis le confirmer sur trois alternances exactes.
  Le commutateur de benchmark sera retiré après décision. Statut : **en cours**,
  journalisé avant code.
- Exploration, un passage exact par coefficient : poids 0 → **67,3 %** et
  51,111 tok/s ; 0,25 → **86,7 %** et 66,024 tok/s ; 0,5 → **86,7 %** et
  66,048 tok/s ; 0,75/1/1,25/1,5/2 → **76 %** et dix blocs. Seuls 0,25 et 0,5
  suppriment une vérification target entière sur ce corpus.
- Confirmation sur trois alternances exactes : poids 0,25, greedy cible
  **47,467 tok/s** médian et DFlash **63,716 tok/s**, soit **1,342×** ; neuf
  blocs, **39/45 (86,7 %)** acceptés, draft **0,157–0,162 s**, target
  **0,571–0,597 s**. Poids 0,5 confirme la même séquence et acceptation mais
  sa série plus chaude est moins stable (**60,760 tok/s** médian).
- Décision : **validé** avec le poids 0,25, codé comme constante Metal. Le
  commutateur d'exploration est retiré. Par rapport à PERF-73, le débit médian
  monte de 59,345 à 63,716 tok/s (**+7,4 %**) et le speedup sur le greedy du
  même passage monte de 1,248× à **1,342×**. La sortie reste strictement égale
  au greedy target ; contrôles complets et Kani requis avant publication.
- Revalidation après retrait du commutateur, Mac plus chaud : greedy
  **39,211 tok/s**, DFlash **52,451 tok/s**, soit **1,338×**, toujours neuf
  blocs et 86,7 % acceptés. La baisse absolue affecte les deux chemins ; le gain
  relatif est stable à 0,4 point de la série froide.
- Contrôles finaux réussis : `git diff --check`, format Rust, Clippy strict tous
  targets/features, 23 tests lib, 1 test CLI, 14 contrats, build release
  MLX/chat, E2E physique exact et rollback sélectif exact pour les largeurs
  retenues 1 à 8. Kani 0.68 / CBMC 6.11 vérifie **17/17 harnesses**, zéro
  échec et 2/2 couvertures. Kani couvre ici le Rust pur, pas le shader Metal ;
  le caractère lossless du chemin GPU est contrôlé par le différentiel physique
  et ne constitue pas une preuve formelle non bornée. Statut : **validé, intégré
  et prêt à publier**.

### OPT-2026-09-20-RUST-PERF-80 — largeur verify après calibration — rejeté

- Observation : PERF-73 avait retenu cinq propositions avec le poids de
  transition 1. PERF-79 augmente l'acceptation à 86,7 % et peut déplacer
  l'optimum entre coût target par bloc et nombre de blocs.
- Hypothèse : une largeur de six ou sept propositions amortit mieux les neuf
  vérifications restantes et rapproche le débit de 1,5×, sans aucun changement
  de correction puisque le target vérifie toujours tout le bloc.
- Baseline : N=5, poids 0,25, **63,716 tok/s** froid / **52,451 tok/s** chaud,
  neuf blocs, 86,7 % acceptés et speedup **1,342× / 1,338×**. Protocole : balayage
  N=1..7 sur 48 tokens, puis trois alternances exactes du meilleur candidat.
  Rejeter toute largeur qui augmente les blocs ou n'améliore pas le ratio face
  au greedy du même passage. Statut : **en cours**, journalisé avant mesure.
- Balayage exact, un passage par largeur : N=1 **0,861×**, N=2 **1,060×**,
  N=3 **1,128×**, N=4 **1,255×**, N=5 **1,347×**, N=6 **1,108×** et N=7
  **1,137×**. N=5 conserve neuf blocs et 86,7 % ; N=6/7 tombent à
  63,3/61,9 % et augmentent fortement le temps target.
- Décision : **rejeté**, l'optimum N=5 de PERF-73 reste inchangé. Aucun code
  exécutable ni défaut de correction ; seul ce résultat négatif est conservé.

### OPT-2026-09-20-RUST-PERF-81 — calibration de transition par position — rejeté

- Observation : le poids global 0,25 enlève une vérification mais laisse six
  propositions rejetées sur 45. Le sélecteur produit sept positions avec des
  distributions différentes ; un poids unique peut corriger un rang tout en
  dégradant un autre.
- Hypothèse : identifier les rangs de première divergence puis calibrer le
  coefficient seulement à ces positions augmente l'acceptation jusqu'à huit
  blocs sans changer le coût du sélecteur ni la correction lossless.
- Baseline : PERF-79, N=5, **39/45 (86,7 %)**, neuf blocs, **1,342×** froid.
  Protocole : instrumenter temporairement le test E2E pour relever le rang de
  chaque première divergence, balayer uniquement les positions concernées,
  puis confirmer toute combinaison gagnante sur trois alternances exactes.
  Retirer toute instrumentation et rejeter si neuf blocs restent nécessaires.
  Statut : **en cours**, journalisé avant code.
- Diagnostic : la trace d'acceptation est stable à
  `[5,5,5,5,0,5,4,5,5]`. Les coefficients des positions 0 puis 4, balayés
  séparément sur `{0; 0,1; 0,25; 0,5; 0,75; 1; 1,5; 2}`, ne changent aucun
  token, aucun rang de divergence et aucun nombre de blocs.
- Décision : **rejeté**. Le tableau de poids et la trace temporaire sont retirés ;
  la constante globale 0,25 de PERF-79 reste en production. Le résultat suggère
  que les cibles divergentes ne figurent pas dans les 16 candidats, ou que leur
  score reste dominé sur toute la plage mesurée.
