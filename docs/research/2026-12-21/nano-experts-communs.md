# Nano · experts communs et calcul pendant les lectures — 2026-12-21

## NEMOCHONK-20261221-72 — prometteur conservé

**Question.** Sur WynnD, combien de produits K2 à trois positions pourraient
partager le décodage des poids et combien pourraient démarrer pendant les
lectures ? [Issue 325, §3 et §6](https://github.com/0xZKnw/trellis/issues/325).

### Avant l’essai

- [25 et 34](../../performance/general/nemochonk-mcg-20261217.md) traitaient
  deux routes MCG avec des largeurs mixtes. [67q](../2026-12-20/nano-mtp1-turboderp-sc.md)
  avançait les lectures de B. `Cache::trio` de [71](nano-mtp2-relectures.md)
  utilise trois fois dix produits SC K2 de largeur uniforme. Le mode Scheduled
  insère l’attente Metal de A dans `ScUpload::begin` avant les produits des
  dix experts. L’ancien `launch_hot` n’est pas appelé dans cette branche.
  Inspirations relues : Strata `498e8344` `nc_kernels.metal:2289–2376`
  (table par expert sur 512), Maya `53cb580f` `nc_gpu_backend.cu:33398–33448`
  (travail résident pendant le transfert, matériel et format différents).
- **72a** : instrumenter la copie privée 71 **avant sa première compilation**,
  même sonde dans N et R. Sur chaque vraie fenêtre triple et chacune des 28
  couches, relever les trois routes et le nombre de résidents de A avant
  lecture. Garder les données brutes dans le JSON CLI après le chronométrage
  du décodage. Contrôle de forme, unicité dans chaque ligne, domaine 0…511,
  réconciliation des manquants de A avec les compteurs disponibles et
  comparaison des routes entre bras. Mesurer par couche la multiplicité
  1/2/3 et les couches avec 0, 1…9 ou 10 résidents. Donner le plafond logique
  des lectures de poids économisables (1 592 320 octets par paire) sans
  en déduire une accélération. Tester aussi des données invalides et des
  cas synthétiques aux limites, Ruff/ty et CrossHair si applicable.
- Référence, modèle, empreintes, machine, compilations, contrôles et campagnes
  N/R identiques à 71b/c (`build/nano71`, `build/nano65/qad71*`). Une
  capture par tâche issue de la qualification, contrôle par relecture ; pas
  d’inférence dédiée. La sonde ajoute des écritures et un parcours du cache
  communs aux deux bras. Mesurer toute adaptation GPU séparément. Aucun
  changement du moteur installé ni du dépôt de production.

### Résultats — 21 décembre

- **72a en cours** : `build/nano71/routes.py 08fdd0bc…`, `compare.py 912d684c…`,
  tests des routes disjointes, identiques, doubles et de l’exemple de
  l’issue, contrôle d’une capture à 28 couches et dix corruptions, huit
  corruptions 71b, format, Ruff et ty réussis. Vérifier les manquants de
  chaque fenêtre de 71b par rapport aux lectures de A du chronomètre.
  CrossHair `build/nano71/crosshair.log` ne trouve pas de contre-exemple
  aux deux bornes de `valid` ; ne couvre pas la collecte ni la sérialisation.

### Avant 72b — calcul des résidents

- **S** = R + `NEMO_HOT_A=1`, sur une nouvelle copie `build/nano72/s`.
  Sur les fenêtres triples de §6 uniquement, commencer les lectures de B
  puis de A comme R, soumettre les résidents de A pendant ces lectures
  **avant** l’attente Metal de A, puis les absents derrière la même barrière.
  `ScUpload` garde les fichiers, les tableaux privés et l’événement jusqu’à
  la jonction ; aucune lecture des nouveaux poids avant cette barrière,
  aucune admission si la lecture échoue. Garder la prélecture C et les
  transferts 71. `pipeline::can_overlap` exige 2 à 8 résidents. Préserver
  les paquets K2 M5 pour les deux sous-lots (le garde `n == 10` de 71
  désactive cette voie pour les sous-lots), inverser la permutation avant
  la somme, sans modifier la réduction. Mesurer les soumissions en plus,
  attentes, rangs et copies. Pour les autres répartitions, garder le lot de dix.
- Mesure isolée de §6 ; la mutualisation GPU de §3 sera à décider après
  72a. R et S dans le même binaire. Aucune activation si R diverge en 71b.
  Même base et configuration 71b instrumentée, contrôles et cinq entrées
  71b, oracles physiques bit à bit, bridge et CLI. Ajouter les 1 024 masques
  de résidence, Kani sur la distribution des rangs (dix éléments, déroulage
  11), mutation, contrôle physique de 0 à 10 résidents sur une même couche
  et erreur d’E/S, tentative CBMC sur l’interface Metal C++20. Commandes
  Cargo 71b, preuves `build/nano72/*.log`, `build/nano65/qad72*`.
- **72c conditionnel** : si correct, pilote alterné R/S avec les mêmes
  gardes, conditions, trois paires, ordres et mesures que 71c, chauffe
  par bras. Contrôler le nombre de soumissions contre la distribution de
  72a ; distinguer l’attente résiduelle de la durée du tour entier.
  Audit du chemin en cas de régression. Évaluer une composition retenue
  face à N à six répétitions avant de conclure à un gain durable.

### Résultats 72b — 21 décembre

- **Préparation** : `build/nano72/hot.patch 73c8687e…`, `hot.sha`, application
  à blanc et fmt OK. `ScUpload::during` crée le propriétaire avant de
  soumettre les résidents et pose ensuite l’attente dans la même file ;
  `Drop` rejoint sur les chemins d’erreur. La sonde lit l’état du groupe
  d’E/S juste avant d’encoder l’attente. Il s’agit d’une observation hôte,
  elle ne démontre pas à elle seule une exécution simultanée sur GPU.
- **C++ non vérifié formellement** : `/usr/bin/clang++ -std=c++20 -O2
  -fPIC -fvisibility=hidden -E` avec les deux répertoires d’inclusion du
  `build.rs` et cible 26.2, puis `cbmc build/nano72/bridge.ii --function
  mlxl3_nano_fence --unwind 21 --unwinding-assertions` ; CBMC 6.11.0
  échoue à lire `libc++/__type_traits/integral_constant.h:25`, code 6,
  `build/nano72/cbmc.log`. ESBMC absent. Tester le délai de 150 ms,
  l’abandon et l’erreur d’envoi indépendamment de la parité modèle.
- Pilote `build/nano72/overlap.py 2368ebe1…` : autotest R/S, rejet de six
  corruptions, ty et Ruff OK (deux C408 corrigés). Les options du lanceur
  sont celles de 71 avec `build/nano71:` ajouté à `PYTHONPATH`.
  Les deux pilotes emploient `q.group` et les vérifications déjà testées
  pour 70d2, avec relecture des mesures et des signatures. Compléter
  l’audit par un résumé commun des six passages hors chauffe par tâche :
  compter les dépassements stricts de 30, les paires et l’encadrement par
  deux témoins, le temps total et les conditions des huit processus.
- `results.py cc993f11…`, format, Ruff, ty, reconstitution de l’ordre et
  quatre corruptions OK. `results.py 71 search intervals lru story` puis
  `results.py 72 search intervals lru story` après les séries correspondantes.
  CrossHair `overlap.counts results.valid` (4 s par condition), trois
  postconditions sans contre-exemple, `build/nano72/crosshair.log`.

### Résultats 72a — 21 décembre

`build/nano71/routes.py build/nano65/qad71qual`, `routes.json 99965789…`.
Les deux bras donnent les mêmes routes et le même nombre de résidents
avant A dans chaque couche. Chaque somme de manquants de A correspond
à son compteur de fenêtre. Multiplicités sur les 28 couches : un expert
utilisé trois fois compte une fois dans la troisième colonne de multiplicité.

|Entrée|Contributions|×1 / ×2 / ×3|Répétées|Mo logiques par tour réutilisables|A 0 / mixtes / 10 résidents|A éligibles à S|
|---|---:|---:|---:|---:|---:|---:|
|FR|34 440|16 083 / 4 404 / 3 183|31,27 %|418,28|2 / 847 / 299|558|
|Recherche|20 160|11 727 / 2 847 / 913|23,18 %|310,04|0 / 574 / 98|410|
|Intervalles|31 080|17 014 / 4 396 / 1 758|25,46 %|340,50|1 / 854 / 181|614|
|Classe|45 360|26 361 / 6 165 / 2 223|23,39 %|312,89|3 / 1 307 / 202|997|
|Récit|113 400|47 825 / 13 949 / 12 559|34,45 %|460,79|10 / 2 337 / 1 433|1 302|

**72a validé pour ces traces** : sur le code la couche 7 répète 3,33 à
6,40 % des poids, les maxima par tâche vont de 36,49 à 39,20 %. Au total
23 196 répétitions sur 96 600 contributions. Les fenêtres avec 2 à 8
résidents de A sont 2 021/3 220. Le plafond de §3 concerne les poids
fournis au produit K2, sans supposer que le GPU les relit tous en mémoire
unifiée. §6 s’applique sans changer ces produits ; mesurer le surcoût des
deux sous-lots et de la remise en ordre. Aucun gain de débit déduit ici.

### Avant 72d — partage de la déquantification, §3

- **Hypothèse** : l’économie potentielle de 23–25 % des déquantifications
  sur le code peut compenser le coût de l’indexation et des regroupements.
  [34](../../performance/general/nemochonk-mcg-20261217.md) avait fractionné
  les lots MCG en plusieurs produits. [65j](../2026-12-19/nano-decodage-ar-et-cible-30-tok-s.md)
  avait retenu un lecteur par paquets pour un seul vecteur SC K2. Reprendre
  son banc MLX sur WynnD sans modifier les poids. Une entrée par expert à
  sa première apparition (A, B ou C), conserver l’ordre de démarrage A/B/C
  et au plus dix banques par appel. Déplier les 1/2/3 activations dans
  Metal, 4/2/1 tuiles N pour 32/32/24 accumulateurs FP32. Un groupe ne
  décode qu’une fois le paquet, et chaque produit conserve ses propres
  `fma`, réductions et partitions. Les indices du routeur sont déjà connus
  de l’hôte dans `Cache::trio`. Pas de fusion du routeur dans ce microtest.
- **Protocole avant lancement** : `build/nano72/packet.py` sous le verrou
  et les gardes 71b, MLX 0.32.2, poids réels K2 de WynnD vérifiés (même
  inventaire), entrées FP16 déjà tournées déterministes, W1 [768,4096]
  sans partition et W2 [4096,768] à 8 partitions. Cas disjoint, tout en
  commun dans des ordres différents, exemple de l’issue, et 12 fenêtres
  déterministes extraites de `qad71qual/r` (4 tâches × 3 couches). Oracle
  indépendant `nemo_expert_k2.metal` de 71b sur les trois positions
  séparées, vérifier tous les résultats intermédiaires FP32 finis bit à
  bit après inversion des rangs ; mutation, tailles, erreurs, horloges,
  Ruff, ty, CrossHair sur le pilote. Pas de preuve formelle du shader.
- Si conforme, mesurer **sur les 12 fenêtres réelles seulement**, chauffe
  puis six permutations des trois variantes : référence, partage avec
  sortie groupée brute, partage avec concaténation et `take` des résultats
  partiels (borne de coût avant rotation finale). Relever médianes, écarts
  et dérive par fenêtre pour W1 et W2. Lectures, construction des tables,
  rotations, ordonnanceur modèle et cache exclus ; ce microtest décide de
  l’intérêt d’une intégration ultérieure, sans conclure au débit. Exécuter
  séparément des mesures modèle et des compilations. Preuves `qad72pack*`.

### Résultats 72d — 21 décembre

- `build/nano72/packet.py 72a911e1…`, `shared.metal 81358a0f…`.
  Tests d’adressage (chaque cellule et ses quatre tuiles une fois,
  position et expert rétablis), sept corruptions et unités OK. Ruff et ty
  OK après correction de RUF017 et de la lecture de version MLX. CrossHair
  sur `packet.valid_job` avant corrections périphériques, 5 s par condition,
  deux bornes sans contre-exemple (`pack-symbolic.log`). Lancer `packet.py
  check` sous le même `PYTHONPATH` que `overlap.py`, limite 2 Go et 150 s.
- **72d interrompu avant projections** : `qad72packcheck/err` et
  `pack-check.log`, `KeyError` sur couche 57. Le checkpoint numérote les
  blocs M et * et le moteur les positions du motif complet. Selon `sc.rs`,
  couches moteur 7/39/57 → blocs 4/22/32. Corriger la correspondance, contrôler
  les 28 blocs contre l’index, puis relancer le même protocole sous
  `qad72pack2{check,time}`. Aucun résultat de performance du premier essai.
- **72d2 composant validé sur les échantillons** `packet.py 65df1715…`
  après correction du masquage de `blocks` détecté par le test et ty/Ruff.
  Correspondance 28/28, autotests, ty et Ruff OK ; CrossHair (bornes
  inchangées) `pack2-symbolic.log`. `qad72pack2check/status.json f1ba6104…`,
  batterie 77 %, 593 183 872 octets processus et 411 074 672 MLX. Par
  variante 1 843 200 et 2 764 800 valeurs W1/W2 identiques bit à bit
  dans l’ordre du routeur, 30 permutations inversées détectées. Passer
  à `packet.py time` avec la même vérification avant chronométrage.
- **72d2 micro terminé, prometteur conservé** : `qad72pack2time/status.json
  67ccb9ed…`, `out`, `build/nano72/pack2-time.log` relus. 77 % batterie,
  aucune alerte thermique enregistrée, pics processus/MLX 593 036 416 /
  435 634 288 octets. 12 fenêtres (milieu de chaque trace, 86 répétitions
  sur 360 contributions), mesure hôte synchronisée du lot divisée par 12,
  6 ordres après chauffe. Médiane ± écart type échantillonnal en µs par
  fenêtre d’une couche ; dérive des médianes des deux moitiés.

|Produit|Direct|Partagé brut|Partagé remis en ordre|Dérives (%)|Gagnés brut / réordonné|
|---|---:|---:|---:|---|---|
|W1|339,82 ± 16,39|317,78 ± 19,13|322,18 ± 22,54|−2,02 / +1,79 / +0,41|5/6 ; 5/6|
|W2|356,13 ± 25,87|335,75 ± 4,43|348,64 ± 1,32|−1,11 / −2,53 / −0,18|6/6 ; 6/6|

Les deux produits gagnent souvent malgré des pointes sur W1 et le témoin
W2. Les activations et tables sont préparées hors mesure. Dans une intégration,
conserver le même ordre de regroupement entre W1 et W2, puis permuter une
seule fois les 30 × 768 valeurs finales. L’effet sur la génération reste à
mesurer après qualification de la nouvelle voie et de son coût de préparation.

### Suite de 72b

- Démarrage sous verrou après 72d2, `build/nano72/checks.log`. Cargo.lock
  `4135f3e3…`, `nano_hot_order` puis `nemochonk::`, mutation des deux
  origines de la partition sur copie isolée puis tests hôte, Clippy,
  tests `mlx,chat` et compilation, paramètres de 71b, 420 s par commande.
- **Hôte 72b terminé** `kani.log` : 6/6 couvertures dont 0/1/2/8/9/10
  résidents, 647 succès et 6 obligations internes inatteignables (pointeurs
  de taille nulle et format). `kani-all.log` : 29/29 harnais, 192/192
  couvertures, 4 769 succès, 41 obligations internes inatteignables,
  `caller_location` et appel étranger signalés hors chemins atteints.
  `mutation.log` : rangs 2,3 au lieu de 0,1 détectés ; suite originale
  sur 1 024 masques, CPU 1 027 réussis/28 ignorés (3 cibles sans tests),
  natif 1 104/585. Clippy strict et build OK (compatibilité future `block
  0.1.6`). `engine e6e3b3d5b53330e40322548472f968067f9973c0124aa88c4a2664140a68f223`,
  `tests 2560f3dd8fb82c03c4a58129e7453751afc8f07543818a7d2f7d0d4e0ab327e6`.
  Lancer `overlap.py physical qualify`, batterie 74 %, `qualification.log`.
- **72b validé sur ces entrées** `qad72phys 13899931…`, `qad72qual e02eccf0…`,
  3/3 tests physiques (dont attente différée, soumission en erreur, lectures
  refusées et produits de 0 à 10 résidents), 10/10 CLI, 8/8 requêtes bridge.
  313 plans, 89 × 262 144 logits finis et états bit à bit, mêmes ID, textes,
  arrêts, décisions et prélectures que les oracles 71. Préfixes 24/13/4,
  558/558 soumissions attendues en FR, 410/614/997 sur le code et 1 302
  sur le récit ; toutes voient encore les lectures en attente avant
  l’encodage de la barrière. Pics physiques R/S 7 568 873 832/7 566 760 296
  octets. Les limites des réponses classiques restent celles de 70b.
- **72c en cours** : `overlap.py search intervals lru story`, `pilot.log`,
  71 % batterie. Garder la file de compilation 73b après les quatre groupes.
- **72c terminé** : `build/nano72/{pilot,summary}.log`, relecture
  `results.py 72 search intervals lru story`, empreintes dans le résumé.
  32/32 conformes. Batterie 71→67 %, sans alerte thermique enregistrée,
  GPU hors rendu à zéro avant, jusqu’à 84 points après ; `corespotlightd`
  à 119,2 % après un passage récit. Pics R/S processus 7 692 310 936 /
  7 692 868 040 octets, MLX 7 386 339 096 / 7 386 223 376, swap nul.
  Médianes des trois répétitions, σ échantillonnal, dérive premier→dernier.

|Tâche|R puis S (tok/s ± σ)|Dérive R/S (%)|S gagne (paires ; deux voisins)|Attente A R/S (ms/tour)|Envoi et remise en ordre S (ms/tour)|Vérification R/S (ms/token)|Premier token R/S (s)|Processus R/S (s)|
|---|---|---|---|---|---|---|---|---|
|Recherche|31,397 ± 0,111 ; 31,601 ± 0,334|+0,04 / +2,12|2/3 ; 1/2|33,279 / 31,173|1,280 et 0,056|30,126 / 29,890|2,101 / 2,099|5,889 / 5,917|
|Intervalles|33,332 ± 0,029 ; 33,275 ± 0,308|+0,15 / +0,24|1/3 ; 1/2|26,447 / 24,220|1,229 et 0,056|28,326 / 28,152|2,187 / 2,192|6,938 / 6,918|
|Classe|33,736 ± 0,064 ; 34,105 ± 0,155|−0,35 / −0,80|3/3 ; 2/2|28,247 / 26,047|1,519 et 0,072|28,009 / 27,685|2,610 / 2,628|9,105 / 9,078|
|Récit|21,695 ± 0,042 ; 21,906 ± 0,417|−0,12 / +3,18|3/3 ; 2/2|13,393 / 11,526|1,171 et 0,048|42,994 / 42,562|1,760 / 1,762|13,523 / 13,386|

**Audit**. S réduit l’attente A de 2,1–2,2 ms/tour sur le code. L’envoi
supplémentaire, le rassemblement FP32 et la hausse de préparation B/C
(+0,25 à +0,34 ms/tour) en absorbent une partie. Les 410/614/997 lots
éligibles ont bien utilisé les sous-lots K2 sans nouvelle lecture. Le
temps d’encodage du `take` exclut son exécution GPU. 6/9 paires et 4/6
encadrements gagnés en code, 6/9 en durée totale, 9/9 >30 dans chaque bras.
S satisfait les conditions pour [74](nano-partage-k2.md) ; l’effet sur le
débit reste à confirmer face à N. Aucun changement de défaut.
Moyennes R/S hors chauffe (tok/s, même ordre) : 31,456/31,544 ;
33,317/33,412 ; 33,765/34,189 ; 21,685/22,122. Le surveillant relève
au plus 7 693 523 400 octets processus avec les chauffes. Sur les passages
chronométrés de S, `dispatch_group_wait(DISPATCH_TIME_NOW)` indique encore
une lecture en cours pour 6 063/6 063 soumissions de code et 3 904/3 906
du récit. Cette sonde peut aussi inclure la notification de fin de lecture.
