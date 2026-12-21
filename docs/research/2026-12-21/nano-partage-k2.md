# Nano · déquantification K2 partagée sur trois positions — 2026-12-21

**Confirmation sur M5, 24 Gio, batterie.** Sur les trois tâches Python,
le témoin MTP2 NT1 instrumenté (N) dépasse 30 tok/s dans 18/18 passages
hors chauffe. Le candidat retenu avant confirmation (P, réutilisation des
experts de la troisième position et déquantification K2 partagée) gagne
17/18 paires et passe le seuil 17/18 fois. Son minimum de 28,28 tok/s sur
la recherche binaire empêche de valider le critère prévu. Les 42 sorties
restent identiques au classique. Voir les [résultats de confirmation](#confirmation-74b).

## NEMOCHONK-20261221-73 — qualité validée sur les entrées, prometteur conservé

**Question.** Les gains du microtest [72d2](nano-experts-communs.md)
résistent-ils aux rotations et à la construction du graphe complet ?

### Avant l’essai

- **73a**. 34 séparait les experts communs et uniques sur MCG. La table de
  l’[issue 325 §3](https://github.com/0xZKnw/trellis/issues/325) et 72d2
  permettent de mélanger les trois multiplicités. Sur la base R de
  [71b](nano-mtp2-relectures.md), utiliser le même nombre de lancements
  de produits que R, voire moins si une route n’ajoute aucun expert.
  Attribuer chaque expert à sa première apparition, sans retarder A jusqu’à
  la fin des lectures de B ou C. Même ordre groupé des rotations et
  des produits ; une permutation FP32 finale avant les sommes. Conserver
  l’ordre et la propriété des admissions de R. Mesurer la construction de
  la table, la remise en ordre et le nombre d’experts distincts réellement
  soumis. Ne pas combiner avec le découpage S au cours de cette comparaison.
- R et P sur un même binaire. P = R + `NEMO_SHARE=1` privé. Base locale
  `build/nano71/r` (`reuse-abc.patch 43ea6e31…`), `shared.metal 81358a0f…`,
  source initiale `433b40d5ff75b21ee8244dfbfa72452d37b060bf` et chaîne
  69–71. M5 24 Gio, macOS 27.2, MLX 0.32.2, Rust 1.98.1, WynnD EXL3-SC
  2,12 bpw QAD révision `40f865717ce39936684c4bd5489d67441ef16908`,
  inventaire `7175be8f…`. `build/nano73/p` isolé, sans intégration.
- **73b**. Paramètres Cargo et tests de 71b. Vérifier la table hôte contre
  les 30 couples (expert, position), les tuiles N, les bornes, les routes
  invalides, une mutation de rang et le contrat de placement Kani puis
  `nemochonk::`. Tester la chaîne réelle W1, activation, W2, rotations et
  ordre sur des routes synthétiques : disjointes, toutes communes permutées,
  doubles et triples, groupe vide. Vérifier la finitude et les bits des
  30 × 768 produits contre les projections individuelles. Avant performance,
  mêmes tests M5 de 71b, 313 plans, 89 × 262 144 logits et états confirmés,
  bridge (4 requêtes) et CLI (26→64, 44→68, 52→100, 60→154, 42→209)
  par bras. Même texte, ID, arrêt, décisions, routes et lectures que R.
  Réconcilier les compteurs avec les multiplicités de 72a.
- **73c conditionnel** : pilote de trois paires, ordres et mesures de 71c
  R/P, gardes CPU/GPU, plafond processus 12 Go, batterie ≥25 % économie
  désactivée. Aucune compétition avec 72, compilation ou preuve. Traces
  `build/nano65/qad73*`, journaux `build/nano73`. Auditer le chemin et
  les coûts ; la confirmation à six passages restera distincte.

### Résultats — 21 décembre

- **73a préparé** `build/nano73/shared.patch 01a801f6…` et `shared.sha`,
  application à blanc sur R, format OK. `Cache::trio` construit `share::plan`,
  les 60 premiers mots de chaque table sélectionnent les échelles et
  les latents, les travaux suivants lient les poids au rang initial dans
  la ligne propriétaire. La grille de `grouped/shared.rs` utilise le shader
  `81358a0f…`, 256 fils, 8 SIMD, 1/8 partitions W1/W2. `restore` replace
  les lignes puis sépare A, B, C ; admission et lectures inchangées.
  Mutation de `inverse` dans `mut/`. `products.py 745c2bfe…` (PYTHONPATH de
  72 + `build/nano72:` en tête), tests des trois multiplicités, cinq traces,
  cinq corruptions et contrôles de 72, ty et Ruff OK. Aucun débit de P mesuré.
- **73b en file sous verrou GPU** : `checks.log`, `crosshair check
  products.count --report_all --per_condition_timeout 5`, puis Kani
  `nano_shared_job` et `nemochonk::`, mutation et suites de 72b sur
  P. Délai de 420 s par commande Cargo. Garder les sorties séparées.
- **File interrompue avant exécution** `checks.log` : Python 3.12 ne gère
  pas `select.kqueue()` comme gestionnaire de contexte. Aucun contrôle ou
  modèle lancé par cette commande. Reprendre directement dans `checks2.log`
  après réception de la fin de 72c, sous le même verrou.
- Reprise 73b : 72c relu intégralement, `shared.sha` conforme.
- **73b interrompu au lint**. `crosshair.log` : les quatre postconditions
  de `products.count` et `final.eligible` ne donnent pas de contre-exemple.
  `kani.log` : 99 succès, 5/5 couvertures sur quatre `usize` symboliques
  pour la validité, les bornes et les tuiles d’un travail de 1 à 3 lignes.
  `kani-all.log` : 29/29 harnais, 191/191 couvertures, 4 221 succès et 35
  obligations internes inatteignables (arithmétique pointeurs, format). La
  construction de la table complète et Metal ne sont pas prouvés. `cpu.log`
  1 027 réussis/28 ignorés, trois cibles vides ; 2 051 répartitions, cas
  invalides et mutation de rang détectée (9,2 au lieu de 0,0). `clippy.log`
  refuse `chunks_exact(7)` dans l’oracle de test, avant la suite native.
- **73b2**. Passer cet oracle à `as_chunks::<7>()` dans les deux copies.
  Refaire la mutation et le test ciblé CPU, puis Clippy, tests natifs et
  build. Réutiliser Kani et les autres tests CPU car seule la lecture de la
  table par le test sous `cfg(test)` change. Figer `shared2.patch` dans
  `products.py` et refaire format, ty, Ruff, autotest Python. `checks3.log`.
- `shared2.patch faf5d94c…`, `shared2.sha`, `products.py 671d5641…` :
  diff limité au test, pas de changement dans les contrats. Kani signale
  `caller_location` et un appel étranger hors chemins atteints. Application à
  blanc, fmt, ty, Ruff et autotests OK. Après succès des contrôles sous verrou,
  copier les deux binaires vérifiés puis exécuter `products.py physical
  qualify` (`qualification.log`) avec la garde batterie de 72b.
- **73b2 interrompu avant lint** : `mutation2.log` compile bien `mut` et
  détecte (9,2) au lieu de (0,0). `focused.log` réexécute le même exécutable
  `mlxl3_native-f4f5cc3d0656ac57` (`714eb343…`) en 0,07 s sans compilation
  et échoue à l’identique. Les sources divergent uniquement sur la mutation.
  Les deux commandes avaient le même répertoire cible et la même option
  `profile.test.package.mlxl3-native.debug=0`. Contrôle positif invalide.
- **73b3** : conserver le négatif, retirer cette option pour le positif
  comme en 71 et 72, vérifier explicitement la recompilation depuis `p`
  et des exécutables distincts. Reprendre uniquement le test ciblé et les
  étapes non exécutées de 73b2, vérifier aussi la provenance des builds
  natifs. `checks4.log`, `focused2.log`. Sources et oracles inchangés.
- **73b3 hôte réussi**. Le test ciblé recompile `nano73/p`, 1/1 réussi,
  binaire `d46bb39f72b0c2af` SHA-256 `e17d9e33…` distinct du mutant
  `714eb343…`. `clippy2.log`, `native.log` et `build.log` compilent tous
  `nano73/p` : Clippy strict et compilation réussis, compatibilité future
  de `block 0.1.6` signalée ; 983/558 lib, 119/21 binaire, 2/6 CLI,
  soit 1 104 réussis et 585 ignorés. `shared2.sha` conforme.
  `engine 948a47cc2c0412d94155423b852951ae2ef39d3c5cf73fcca902885521a47610`,
  `tests 26b23a445d3a0934b1cebdc93922e94b1ad91d84c041edbdd64ef9d9fc3f0daa`.
  `products.py physical qualify` en cours, batterie 64 %.
- **73c en attente conditionnelle** : à la sortie du lanceur 73b3,
  vérifier les deux groupes complets, la fin de relecture de `qualification.log`
  et `shared2.sha`. `products.py search intervals lru story` revalide les
  oracles avant chaque groupe. Si le pilote aboutit, `final.py` sans argument
  relira les douze groupes et affichera la sélection 74a. `queue.log`,
  `pilot.log` et `selection.log`. La confirmation 74b reste séparée.
- **73b3 validé sur ces entrées** : `qualification.log b2072b92…`,
  `qad73phys 7f09711c…` et `qad73qual 780ad156…`. 2/2 tests physiques,
  10/10 CLI, 8/8 requêtes bridge. Sur P, sorties des cinq groupes de 30
  produits (115 200 valeurs FP32) finies et identiques bit à bit à la
  voie individuelle après W1, activation, W2, rotations et restitution.
  Les deux bras passent les 313 plans, les 89 × 262 144 logits et les
  états aux frontières confirmées. Même préfixe 24/13/4, 1 148 appels,
  6 017/6 017 prélectures utiles, 53 paires récupérées et 51/3 transferts.
  Pics physiques R/P 7 593 843 072 / 7 604 853 096 octets. Mêmes textes,
  ID, arrêts, lectures et routes que R de 71. Sur les trois codes,
  15 487 + 23 168 + 34 749 = 73 404 experts distincts par fenêtre cumulés
  pour 96 600 contributions (101 494 travaux), soit 23 196 répétitions
  évitées dans chaque projection. Il s’agit du travail logique programmé ;
  les octets lus en DRAM ne sont pas mesurés. Pas d’inférence de débit
  à partir de ces contrôles. Passage à 73c, batterie 62 %.
- **73c terminé** : `build/nano73/queue.log 64c60a30…`, `pilot.log
  c1d5bb0a…` avec 32/32 passages conformes et les ordres complets.
  `qad73{search,intervals,lru,story}` : `cb2dcbb2…`, `ab0b7fef…`,
  `6c24f04b…`, `edde6899…`. Batterie 62→58 %, économie désactivée, aucune
  alerte thermique enregistrée, GPU hors rendu à zéro avant et jusqu’à
  83 points après. CPU au départ hors WindowServer jusqu’à 92,4 % (Python).
  Pics processus R/P 7 696 751 000 / 7 699 225 008 octets, MLX
  7 386 666 760 / 7 386 804 752, swap entrant nul. Médianes des trois
  répétitions hors chauffe, σ échantillonnal, dérive premier→dernier.

|Tâche|R puis P (tok/s ± σ)|Moyenne R/P|Dérive R/P (%)|P gagne : paires ; deux voisins ; durée totale|Vérification R/P (ms/token)|Premier token R/P (s)|Processus R/P (s)|
|---|---|---|---|---|---|---|---|
|Recherche|31,584 ± 0,094 ; 31,925 ± 0,488|31,619 / 31,676|−0,11 / −0,20|2/3 ; 1/2 ; 2/3|29,914 / 29,609|2,093 / 2,077|5,972 / 5,933|
|Intervalles|33,079 ± 0,265 ; 33,500 ± 0,348|32,938 / 33,485|+1,44 / −0,96|3/3 ; 2/2 ; 0/3|28,507 / 28,093|2,173 / 2,183|6,984 / 7,005|
|Classe|33,360 ± 0,111 ; 34,341 ± 3,231|33,404 / 32,546|+0,63 / +0,41|2/3 ; 1/2 ; 2/3|28,273 / 27,511|2,606 / 2,593|9,172 / 9,023|
|Récit|21,886 ± 0,146 ; 23,329 ± 0,123|21,898 / 23,324|+0,75 / +0,56|3/3 ; 2/2 ; 3/3|42,729 / 39,949|1,744 / 1,748|13,444 / 12,832|

**Audit**. Sur le code P dépasse 30 dans **8/9** passages contre 9/9 pour
R. `qad73lru/run05` à 28,816 entre 34,341 et 34,482 est conservé. Sur les
trois passages P, 34 749 experts, 47 583 travaux et mêmes lectures, sans
swap. Le tour moyen passe de 82,506 à 98,324 puis 82,169 ms ; l’attente
A de 27,642 à 36,009 puis 27,222 ms, la préparation B+C de 8,912 à
15,718 puis 8,984 ms. Le tour médian est aussi ralenti. Table et remise
en ordre restent à 0,029 et 0,093–0,095 ms/tour côté hôte. Ces compteurs
ne permettent pas d’attribuer la variation au SSD ou au GPU. Sur les
intervalles P gagne 106,9 / 4,5 / 35,4 ms en décodage. Le chargement prend
103,6 / 16,7 / 58,6 ms supplémentaires et le processus complet dure
3,2 / 19,4 / 36,8 ms de plus. La réduction des travaux K2 ne garantit pas
une réponse plus rapide.
Sur `run02/05/06` de la classe, l’incrément du compteur de décompressions
du processus pendant le décodage est respectivement 30 744 / 53 085 /
28 250. Ce constat motive la relecture descriptive 74c ci-dessous.

## NEMOCHONK-20261221-74 — terminé, seuil strict manqué par P

**Question.** Après les variations entre 70e et 71c, le meilleur ensemble
reste-t-il au-dessus de 30 tok/s sur les trois tâches de code dans une
nouvelle série indépendante ? Le changement dépasse-t-il le témoin N ?

### Avant l’essai

- **74a**. 71c montre des lectures évitées et un temps de préparation en
  baisse, avec 9/9 passages >30 pour **chacun** de N et R. 70e n’observait que
  4/18 pour N. Ne pas additionner ces résultats. Fixer la référence N du
  binaire instrumenté 71b (`af760f9d…`, sans `NEMO_KEEP_C`). R est le
  candidat de base. Avant lecture des résultats 72c et 73c, retenir S ou P
  si, **face à leur R respectif**, ils remportent ≥5/9 paires et améliorent
  la médiane de débit sur ≥2/3 codes, sans baisse médiane de débit >2 %
  ni hausse médiane de premier token >2 % sur un code. Si les deux passent,
  départager par le nombre de paires, puis la médiane des trois rapports
  de débits ; S en cas d’égalité exacte. Si aucun ne passe, confirmer R.
  Ne pas combiner S et P : S sépare des produits que P lance ensemble.
- Utiliser **les binaires qualifiés** et les oracles 71b, 72b et 73b,
  sans recompilation ni modification d’option. Contrôler à nouveau les
  empreintes des fichiers, les traces et les résultats des parcours réels
  avant la campagne. Les exécutables peuvent différer ; 74 mesure le tout,
  et ne peut pas isoler l’effet d’un changement. S’il manque une qualification
  ou un pilote, suspendre la sélection. `build/nano73/final.py`, contrôles
  de sélection, ordres, erreurs de relecture, interruptions et limites.
- **74b**. Après les trois pilotes, une seule confirmation, sans relance
  selon le résultat. 44→68, 52→100, 60→154, mêmes matériel, batterie,
  gardes, limites et ordre des tâches que 71c. Après une chauffe de chacun,
  six paires par tâche : `NXXN NXXN NXXN` (X = ensemble retenu). Chacun
  des six passages de X est ainsi encadré par deux témoins N. Vérifier ID,
  texte, arrêt, décisions, routes, lectures et compteurs spécifiques.
  Rapporter moyenne, médiane, dispersion, dérive des demi-séries, minimum,
  nombre strictement >30, gain contre les deux voisins et en temps total,
  mémoire, puissance et limites. Critère strict pour ces entrées : 18/18
  passages de X >30. Un seuil observé sur batterie ne garantit ni un gain
  causal ni une performance en dehors de ces entrées. `build/nano65/qad74*`,
  journaux dans `build/nano73`. Aucun changement du décodage par défaut.

### Résultats 74 — 21 décembre

- **74a préparation** `final.py d535ec7d…` : autotests de la sélection, des
  limites, des six encadrements et de sept corruptions, ty et Ruff OK.
  Vérifier la relecture bout en bout hors GPU sur une série synthétique,
  en réutilisant 71c uniquement comme données de test jetables (N/R, puis
  erreur d’option et inversion) ; ne pas en tirer de mesures. CrossHair sur
  `final.eligible` dans la file de 73b.
- **Relecture synthétique réussie** : 14 emplacements dans un répertoire
  temporaire pointant vers les deux premiers passages hors chauffe de
  `qad71search` ; mauvaise option et inversion rejetées (`changed arm`,
  `status`), relecture identique après restauration. Aucune inférence.
- **74a, contrôle complémentaire avant sélection**. Le contrôle N/R n’a
  utilisé qu’un exécutable. Tester la bascule réelle des deux identités
  avec les sorties déjà obtenues de N (71) et S (72) pour les intervalles,
  ordre de chauffe inversé, dans un répertoire temporaire. Vérifier la
  sérialisation JSON, le refus d’une mauvaise empreinte et d’un statut
  incomplet, et la restauration des chemins après erreur. Aucune mesure.
- **Bascule N/S vérifiée** sur 14 emplacements synthétiques pointant vers
  `qad71intervals/run03` et `qad72intervals/run02`. Relecture JSON identique,
  `incomplete or changed` et `changed binary` attendus, identité restaurée.
  `nsrc.sha`, `abc.sha` et `hot.sha` conformes ; pilotes inchangés.
- **74b en file sous condition** : sur notification de fin de la file 73c
  (événement processus `NOTE_EXIT`, attente bornée 900 s), refuser toute
  sélection incomplète. Vérifier `build/nano73/confirm.sha` (18 artefacts)
  et les sources 70–73 avant la première mesure. `PYTHONPATH=build/nano72:build/nano71:build/nano70:build/nano69:build/nano67:build/nano65
  .venv/bin/python -u build/nano73/final.py search intervals lru` refait la
  sélection et la validation et contrôle chaque résultat. `queue74.log`,
  `confirmation.log` ; vérifier l’identité finale et la sélection retenue.
- **74a terminé** `selection.log a586aa76…`. Les deux candidats sont
  admissibles. P remporte 7/9 paires sur R contre 6/9 pour S sur son R.
  Rapports de débit médian P/R : 1,0108 ; 1,0127 ; 1,0294. Premier token
  P/R : 0,9925 ; 1,0048 ; 0,9948. La règle préenregistrée retient P.
  **74b en cours**, batterie à 58 % en fin de pilote. Garder les mesures
  de confirmation indépendantes du pilote, y compris si elles déçoivent.
- **74c préenregistré avant relecture**. L’audit 69h portait sur le premier
  token d’un récit. Vérifier si, en décodage sur les trois codes, les
  variations de `process_decompressions` coïncident avec les temps de
  lecture. Relire uniquement les groupes terminés hors chauffe, séparément
  par tâche, série et bras : N de 70e, N/R de 71c, R/S de 72c, R/P de 73c
  puis N/X de 74b seulement après sa clôture. Calculer le delta entre le
  premier et le dernier échantillon, la médiane des deltas et des temps
  d’attente A et de préparation B+C par tour. Pour chaque paire de passages
  du même groupe et bras, compter les cas où plus de décompressions
  accompagnent un débit moindre et ceux où les attentes augmentent.
  Séparer les égalités ; les paires ne sont pas indépendantes. Rejeter
  les traces incomplètes ou incohérentes et contrôler la direction avec
  des exemples synthétiques. Cette observation n’affecte ni la sélection
  ni le seuil et n’établit pas de causalité. `build/nano73/pressure*.log`.
- **74c première lecture** `pressure1.py 6add705d…`, `pressure.log`,
  `.venv/bin/python -I build/nano73/pressure.py 70final 71 72 73`.
  Les 72 passages des 21 groupes concordent avec les compteurs et durées.
  Plus de décompressions accompagne un débit inférieur / une attente cumulée
  plus longue dans 32/45 et 38/45 comparaisons de 70e, 12/18 et 14/18 en
  71c, 9/18 et 8/18 en 72c, 9/18 et 9/18 en 73c. Aucune égalité. Le lien
  constaté en 70e et sur le passage lent de la classe en 73c ne se retrouve
  donc pas systématiquement. Six corruptions refusées, format et ty OK,
  Ruff `RUF007` demande `pairwise` pour les deltas consécutifs.
- **74c2** : remplacer le `zip` des compteurs décalés par `pairwise`,
  exiger une relecture identique octet par octet des 21 groupes. Appliquer
  ensuite ce lecteur à 74 après confirmation, même critère. CrossHair sur
  `pressure.delta` après la série GPU : bornes signées `integer_t` de
  `task_vm_info.decompressions`, validité et différence.
- **74c2 lecteur prêt** `pressure.py 56f501e0…` ; Ruff, format, ty et
  les contrôles d’erreur réussissent. `cmp pressure.log pressure2.log`
  confirme la restitution des 21 groupes (`37e898eb…`).

### Confirmation 74b

- **74b terminé** `confirmation.log 6086682d…`, `queue74.log f4d0365f…`,
  `confirm.sha 3c202206…` contrôlé avant et après. Groupes de 14 passages
  `qad74search 8360dd70…`, `qad74intervals f0d0b031…`, `qad74lru c14954cb…`.
  Les **42/42** sorties, chauffes comprises, ont les mêmes ID, octets et
  EOS que le classique. Les décisions, lectures et compteurs de chaque
  bras correspondent à sa qualification. Recalcul indépendant des débits
  par `(tokens − 1) / decode_s` et relecture des références réussis.
  Batterie 58→53 %, économie désactivée, aucune alerte thermique enregistrée,
  GPU hors rendu à zéro avant et jusqu’à 73 points en sortie ; pic CPU avant
  hors WindowServer 85,6 % (Python). Puissance électrique et fréquences
  non mesurées. Pics processus N/P 7 694 768 536 / 7 695 915 368 octets,
  MLX 7 407 327 000 / 7 386 772 888, swap entrant nul. Seuil processus de
  12 Go respecté, maximum du surveillant 7 695 915 368 octets.

Six mesures par bras hors chauffe ; débits en tok/s. Dérive = rapport
des médianes de la deuxième et de la première moitié, moins un.

|Tâche|Médiane N / P|Moyenne N / P|σ N / P|Minimum N / P|Dérive N / P (%)|>30 N / P|P devant N : paires ; deux voisins ; durée totale|
|---|---|---|---|---|---|---|---|
|Recherche|31,535 / 32,102|31,493 / 31,494|0,156 / 1,580|31,205 / 28,276|−0,08 / +0,23|6/6 ; 5/6|5/6 ; 5/6 ; 3/6|
|Intervalles|32,914 / 33,754|32,895 / 33,716|0,308 / 0,199|32,419 / 33,348|−0,95 / −0,28|6/6 ; 6/6|6/6 ; 6/6 ; 4/6|
|Classe|33,855 / 34,692|33,761 / 34,662|0,206 / 0,097|33,424 / 34,484|+0,80 / +0,08|6/6 ; 6/6|6/6 ; 6/6 ; 6/6|

|Tâche|Vérification N / P (ms/token)|Tour N / P (ms)|Budget pour 30 (ms/tour)|Premier token N / P (s)|Processus N / P (s)|
|---|---|---|---|---|---|
|Recherche|30,016 / 29,435|88,526 / 86,963|93,056|2,081 / 2,081|5,938 / 5,907|
|Intervalles|28,644 / 27,895|81,292 / 79,271|89,189|2,173 / 2,173|7,001 / 6,938|
|Classe|27,929 / 27,224|83,690 / 81,672|94,444|2,598 / 2,593|9,064 / 8,944|

**Décision 74b**. N instrumenté de 71b dépasse 30 dans **18/18** passages
de cette série. Le N antérieur de [70e](../2026-12-20/nano-verification-qad.md)
ne l’avait fait que 4/18, sur une autre session et un autre binaire.
P termine à **17/18** et manque donc son critère. P bat ses deux voisins
dans 17/18 cas, et gagne 13/18 durées totales. Médianes de décodage
+1,80 / +2,55 / +2,47 % et processus −0,53 / −0,90 / −1,32 % face à N.
Les moyennes de recherche sont pratiquement égales. Comparaison de
l’ensemble réutilisation C et partage K2, avec exécutables distincts.
Conserver P pour le débit médian et N comme référence ; le maintien du
seuil entre sessions reste non concluant. Pas de relance sélective.

**Audit 74c2 terminé**. `pressure74.log 6f85a226…`, 36 mesures, 90
comparaisons sans égalité. Plus de décompressions accompagne un débit
inférieur dans 34/45 cas pour N et 24/45 pour P, une attente plus longue
dans 31/45 et 19/45. CrossHair `pressure.delta --report_all
--per_condition_timeout 5` ne trouve pas de contre-exemple aux trois
postconditions (`pressure-crosshair.log f9337a05…`). Cette recherche
symbolique ne vérifie ni les lectures ni les compteurs du noyau macOS.

Sur `qad74search/run03`, 17 753 décompressions contre 17 929 dans `run04`
à 32,331 tok/s. Même chemin P, 15 487 experts, 21 073 travaux et aucune
lecture C non anticipée. Tour moyen 98,729 contre 86,347 ms ; attente A
37,312 contre 31,307 et préparation B+C 17,679 contre 10,889 ms. La
table et la remise en ordre coûtent 0,026 et 0,083 ms côté hôte. Le tour
médian passe aussi à 103,603 contre 81,288 ms. L’écart se concentre
dans les attentes et la préparation ; les compteurs disponibles ne
permettent pas d’en identifier la cause. Il manque 5,674 ms/tour sur
ce passage pour franchir 30. Qualité validée sur ce périmètre, aucune
activation, publication ou installation.

**Périmètre**. Mesures CLI `engine nemo <snapshot> -p <prompt> -n <limite>`,
processus séparés et répertoire `MLXL3_HOME` isolé. Dans les deux bras :
`MLXL3_NEMO_MTP_HEAD=bundled`, `MLXL3_NEMO_MTP_WINDOW=compact-io`,
`NEMO_PROBE=v`, `NEMO_HOLD=1`, `NEMO_TWO=1`. P ajoute `NEMO_KEEP_C=1`
et `NEMO_SHARE=1`. Ces réglages privés correspondent exclusivement aux
binaires `build/nano71/engine` et `build/nano73/engine` identifiés dans
`confirm.sha`. Le modèle, les invites, les limites et les options sont
consignés dans les configurations `build/nano65/configs/qad74*.json`.
Les trois tâches avaient servi au réglage. Cette nouvelle série vérifie la
répétabilité sur ces entrées courtes. Le long contexte, l’échantillonnage,
les requêtes simultanées et les autres machines restent hors de ce contrôle.

### 74d · coût de la tête, issue 325 §4 — analyse terminée

**Question.** Les temps de `state.draft` suffiraient-ils à eux seuls à
combler les passages sous 30 ? Les budgets de 70a supposaient trois tokens
par tour. Ici les durées et les nombres de tours proviennent des traces
réelles, avec refus et EOS. Aucun changement de modèle, d’ordre ou de
sélection. Aucune nouvelle mesure GPU.

- Lire hors chauffe N de 70e, P de 73c (y compris le récit) et N et P
  de 74b, séparément par tâche, groupe et bras. Même matériel, révision
  et environnement que ci-dessus. Contrôler les statuts et l’ordre,
  les oracles classiques, les durées en ns et les tours non bonus contre
  les résumés ; refuser les tailles incohérentes et durées invalides.
- `generate.rs` chronomètre `state.draft` dans `timed::<0>` ; il inclut les
  deux propositions éventuelles, la projection compacte et sa lecture
  côté hôte. Il exclut `advance` et la vérification. Pour `k` tokens après
  le premier en `r` tours, temps total `t` dont `d` de proposition, calculer
  `k/(t−d)` en secondes en laissant tous les autres temps et les décisions
  inchangés. Donner les débits médians, nombres >30 avant et après calcul,
  et le déficit par tour des passages restant sous le seuil. Contrôle de
  sensibilité distinct : avec le coût moyen du tour d’origine conservé,
  quel débit donnerait `ceil(k/3)` tours ? Ne pas additionner ces effets.
- Ce sont deux scénarios comptables optimistes. Une tête auxiliaire ne
  supprime pas tout `draft` et peut changer les propositions et les attentes.
  Valider cas synthétiques, seuil exact, traces tronquées et durées
  corrompues. `build/nano73/headroom.py`, Ruff, ty et CrossHair sur la
  décision entière du seuil. Produire `headroom.log` après validation
  complète et en vérifier la relecture depuis l’archive. La décision de
  74b reste inchangée quelle que soit cette analyse.

**Résultats 74d, 21 décembre**. `.venv/bin/python -I build/nano73/headroom.py`
(`4a900fe2…`, `headroom.sha d29eb486…`, `headroom.log f795e4e7…`).
Dans les colonnes de débit : médiane en tok/s et nombre de passages
strictement au-dessus de 30. Seule la colonne « Mesuré » est chronométrée.
Les deux autres colonnes décrivent des calculs indépendants.

|Série, mode|Tâche|Mesuré|Propositions gratuites, mêmes décisions|Acceptation parfaite, même temps moyen par tour|
|---|---|---:|---:|---:|
|70e N|Recherche|28,79 · 0/6|30,47 · 5/6|30,05 · 4/6|
|70e N|Intervalles|29,58 · 1/6|31,42 · 5/6|33,16 · 6/6|
|70e N|Classe|30,63 · 3/6|32,42 · 6/6|32,43 · 6/6|
|73c P|Recherche|31,92 · 3/3|33,72 · 3/3|33,31 · 3/3|
|73c P|Intervalles|33,50 · 3/3|35,52 · 3/3|37,56 · 3/3|
|73c P|Classe|34,34 · 2/3|36,28 · 3/3|36,36 · 3/3|
|73c P|Récit|23,33 · 0/3|24,92 · 0/3|44,99 · 3/3|
|74b N|Recherche|31,54 · 6/6|33,26 · 6/6|32,91 · 6/6|
|74b N|Intervalles|32,91 · 6/6|34,84 · 6/6|36,90 · 6/6|
|74b N|Classe|33,86 · 6/6|35,73 · 6/6|35,85 · 6/6|
|74b P|Recherche|32,10 · 5/6|33,91 · 5/6|33,50 · 5/6|
|74b P|Intervalles|33,75 · 6/6|35,76 · 6/6|37,84 · 6/6|
|74b P|Classe|34,69 · 6/6|36,66 · 6/6|36,73 · 6/6|

**Interprétation.** Sur `qad74search/run03`, supprimer les 4,720 ms/tour
de `draft` donnerait 29,696 tok/s. Il manquerait encore 0,954 ms/tour.
Passer de 24 à 23 tours à coût constant donnerait 29,505 tok/s. Une
projection plus rapide à acceptation identique ne suffit donc pas dans ce
scénario. Dans 70e, deux passages resteraient sous le seuil même après
soustraction complète de `draft` : recherche 06 et intervalles 13, déficits
de 1,837 et 1,843 ms/tour. Le récit de 73c resterait à 10,23–10,92 ms/tour
du seuil. Le calcul à acceptation parfaite est particulièrement optimiste
en prose : une nouvelle séquence d’acceptations changerait les routes,
les coûts et le cache. Priorité aux attentes A et à la préparation B+C pour
la régularité du code. La piste d’une tête différente qui changerait à la
fois le coût et les décisions reste ouverte. Aucune tête 2 bits testée.

**Contrôles**. 18 empreintes (10 groupes et 4 paires de références),
66 passages et leurs résumés réconciliés. Calcul indépendant en secondes
par token avec fractions : 198/198 valeurs et décisions concordantes,
66 déficits à 1 ns par tour près. `--test` couvre le seuil exact, 1 ns,
le dernier tour partiel et sept corruptions. Une mutation du seuil vers
`≥30` échoue bien sur le cas exact. Format et Ruff, `uvx --offline ty check`
réussis. `PYTHONPATH=build/nano73 timeout 36 uvx --offline --from
crosshair-tool crosshair check headroom.margin --report_all
--per_condition_timeout 5` : trois postconditions sans contre-exemple
pour 1 à 2 047 tokens, `0 ≤ temps soustrait < temps total` en ns entières
(`headroom-crosshair.log 8cf0de5a…`). Cette vérification symbolique ne
porte pas sur les effets d’une modification du modèle.

### Conservation locale

- **Conservation**. À la clôture, archiver localement les patches, pilotes,
  fiches, oracles et traces 70–74 hors poids et binaires. Contrôler chaque
  empreinte et l’application des patches sur une copie jetable de 69f,
  jusqu’aux deux variantes indépendantes sur 71. Ne pas publier l’archive.
- **Premier contrôle de reconstruction interrompu** : depuis un répertoire
  temporaire *dans* `build/nano73`, `git apply --no-index` sort avec 0
  mais la copie de 69f reste à 542 fichiers au lieu de 543 pour N (21
  différences dans les couples chemin/empreinte). Reprendre en dehors du
  dépôt avec `git apply --verbose --no-index --whitespace=error` et comparer
  tout `native/`, `Cargo.toml`, `Cargo.lock` et `build.rs` à chaque étape.
- **Reconstruction hors dépôt réussie** : `build/nano73/reconstruct.log`
  `7a4a3678…`. Sur 69f, `mtp2-nt1.patch b6880b62…` puis
  `reuse-abc.patch 43ea6e31…` donnent 543/543 fichiers identiques à chaque
  étape. Sur deux copies indépendantes de R, `hot.patch 73c8687e…` donne
  543/543 pour S et `shared2.patch faf5d94c…` donne 546/546 pour P. Les
  trois fichiers Cargo et de construction sont identiques à 69f. Ceci ne
  garantit pas une application directe à la branche principale.
- **Écart de base constaté** : l’arbre `native` et les trois fichiers de
  construction de 69f comptent 545 fichiers contre 546 à `433b40d5…`.
  Les deux arbres diffèrent sur 34 fichiers communs ; 69f ajoute trois
  modules privés et ne contient ni `native/bridge-build` ni le shader
  `nemo_dsa_index_tile.metal`. Pour conserver cette provenance exacte,
  produire `base69f.patch` depuis `git archive 433b40d5…` sur ce seul
  périmètre et vérifier les 545 fichiers après reconstruction dans un
  dossier jetable. Ce delta de conservation comprend des versions anciennes
  de code sans rapport avec l’optimisation et ne doit pas servir de patch
  d’intégration.
- **Delta d’archive vérifié** `build/nano73/base69f.log` et `base69f.patch`
  `e918c47edaa973c3494cb10ef89785270d9f790c3ff25f7529d89b9ceca308d3`.
  Les 41 changements appliqués à une exportation jetable reproduisent les
  545 fichiers attendus par chemin et SHA-256, sans différence binaire.
- **Vérification finale prévue** : créer `build/nano73/nano70-74-local.zip`
  avec manifeste interne `SHA256SUMS`, 43 configurations et groupes
  (39 complets, 3 échecs et 1 interruption), extrait de 385 lignes du
  registre et références classiques. Conserver les anciennes versions des
  pilotes et les journaux d’erreur. Extraire en répertoire isolé, vérifier
  le manifeste, `headroom.py --test`, le rapport 74d à l’octet près, et
  la détection d’une divergence de texte et d’une fin de trace manquante.
  La fiche et le plan seront inclus avant la mention de l’empreinte du ZIP.
- **Archivage terminé, 21 décembre** : `build/nano73/nano70-74-local.zip`,
  15 235 593 octets, SHA-256
  `ed48e0eccf39ec4ac9d2cca06a86cf407573bbe2dfc0273cbbd268791c8410fc`.
  Les 43 groupes correspondent à leurs configurations. Registre filtré
  `build/nano65/ledger70-74.jsonl` **dans le ZIP**. L’archive contient des
  chemins locaux et des relevés système. Elle reste privée, sans poids ni
  exécutables compilés. Instructions dans `build/nano73/ARCHIVE.md`.
  Extraction isolée par `unzip`, 2 283/2 283 empreintes internes conformes
  (`shasum -a 256 -c SHA256SUMS`), copies locales et CRC conformes.
  `headroom.py --test` et relecture hors ligne identique `f795e4e7…`.
  Sur une copie jetable du dernier passage, texte divergent, dernier
  échantillon manquant et statut non terminal donnent tous un échec
  explicite sans rapport de succès. Copie rétablie relue à l’identique.
  Journal hors ZIP `build/nano73/archive-check.log 26f0dcc5…`. Les 39
  médianes et décomptes de 74d concordent avec le rapport ; arrondis
  contrôlés avant archivage. Les essais 73 et 74 sont clos.
- **Intégration** : aucune modification des sources du moteur dans le
  dépôt principal, aucune installation. Les 15 jobs des cinq runs GitHub
  inspectés sur `433b40d5…` (50676582498, 50676582500, 50676582551,
  50676582526 et 50676582600) ont réussi sur cette base. Les contrôles
  des prototypes et des pilotes archivés sont locaux uniquement.

### Références de qualité de 73 et 74

Sorties gloutonnes classiques sur la même révision WynnD dans
`build/nano65/qad68ref` et `build/nano65/qad69newqual/reference` (classe).
Préfixes SHA-256 du texte brut et des ID au format JSON compact. Chaque
passage CLI doit aussi restituer la même cause d’arrêt.

|Entrée|Tokens entrée → sortie|Arrêt|Texte (octets)|SHA texte|SHA ID|
|---|---:|---|---:|---|---|
|Arc-en-ciel|26 → 64|Limite|288|`cb3b8534a66c64f3`|`679eed88458c8198`|
|Récit|42 → 209|EOS|895|`5879baccd5c63b9a`|`2fe0adbe8d3afa3e`|
|Recherche|44 → 68|EOS|205|`0d1d7794e5dfcc60`|`9bf991f5ce423ed7`|
|Intervalles|52 → 100|EOS|411|`194d0fb23d0b3bd3`|`0d20bf5e22a247b8`|
|Classe|60 → 154|EOS|657|`7340823c396187f1`|`27a0c021260ee39c`|

Les contrôles fonctionnels de [69c et 69h](../2026-12-20/nano-mtp1-hybride.md)
portent sur ces mêmes textes : 5 544 recherches, 54 241 séquences de tuples
et 177 147 séquences LRU. Les intervalles fournis sous forme de listes
peuvent ressortir en listes. En français, l’explication de l’arc-en-ciel est
coupée et contient « la déviant » ; le récit contient trois paragraphes
au lieu de deux. Une reproduction exacte conserve ces limites.
