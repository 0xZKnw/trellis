# Nano · réutilisation des experts de la troisième position — 2026-12-21

## NEMOCHONK-20261221-71 — prometteur conservé, débit non concluant

**Question.** Peut-on vérifier une troisième position sans relire un expert
déjà présent ou chargé pour les deux premières, même en cas d’éviction ?

### Avant l’essai

- [69f](../2026-12-20/nano-mtp1-hybride.md) transfère les experts évincés de A
  vers B. [70d2](../2026-12-20/nano-verification-qad.md) anticipe C, puis
  simule sur une copie l’admission de B. `qad70nqual2` donne encore
  129/151/221/220 paires manquantes non anticipées pour `lower_bound`,
  `merge_intervals`, `LRUCache` et le récit. Dans `Cache::trio`, ces défauts
  passent par `Prediction::fetch` ou `packed` au moment de préparer C.
  La prélecture masque B et A et exclut le cache initial. Cette piste
  concerne les lectures hôte. Le partage du produit GPU de l’issue 325 §3
  reste distinct.
- **71a** : préparer une copie privée `build/nano71/` du prototype N de
  70d2, sans toucher à la campagne 70. Si N franchit le critère 70e, qualifier
  ce complément après la comparaison des trois profondeurs. Sinon garder la
  préparation et privilégier MTP1. Pour C, conserver les évictions de A que
  B ne récupère pas, emprunter les résidents et les nouveaux poids de B,
  puis récupérer les évictions de B seulement si les deux propositions sont
  validées. Éviter la simulation de B, conserver les droits de propriété
  des tableaux MLX immuables et la limite de dix places par position, sans
  modifier la fréquence, les admissions ni la réduction. Contrôle N et
  candidat R sur le même binaire avec une option privée `NEMO_KEEP_C=1`.
- Base `433b40d5ff75b21ee8244dfbfa72452d37b060bf`, modifications locales
  exclues du moteur privé, N `mtp2-nt1.patch b6880b62…` sur K. M5 24 Gio,
  macOS 27.2, MLX 0.32.2, Rust 1.98.1, WynnD EXL3-SC 2,12 bpw QAD
  `40f865717ce39936684c4bd5489d67441ef16908`, inventaire `7175be8f…`.
  Mêmes options 70d2, budget processus 12 Go, 2 016 places confirmées.
- **71b**, avant vitesse : `cargo fmt --all -- --check`, Clippy strict et
  tests `--locked --offline --no-default-features --features chat` hôte et
  `--release --features mlx,chat` lib, binaire et `nemochonk_cli` avec les
  paramètres 70b ; tests de transfert, formes, erreurs et mutation ; Kani
  ciblé puis `cargo kani --lib --no-default-features --harness nemochonk::`.
  Contrôler 313 projections, 89×262 144 logits finis bit à bit et états
  confirmés, préfixes 0/1/2, 4 requêtes bridge par mode et 5 CLI par mode
  avec les mêmes oracles qu’en 70d2 (26→64, 44→68, 52→100, 60→154,
  42→209). Refuser tout changement de décision, d’identifiant, de texte,
  d’arrêt, de hit confirmé et toute nouvelle lecture C hors anticipation
  sur ces entrées. `build/nano71/*.log`, `build/nano65/qad71*`.
- **71c**, si les contrôles passent : 1 chauffe par bras puis 3 paires par
  tâche, NR/RN/NR recherche et récit, RN/NR/RN intervalles et classe.
  Garde 70d2, un seul modèle, mesures isolées des compilations, batterie
  ≥25 % sans économie ou séries distinctes sur secteur. Comparer les temps
  de préparation, de vérification par token, de tour et de processus,
  premier token, débits, pics MLX et processus, dérives, lectures et swap.
  Auditer les régressions ; réserver toute conclusion durable à une
  confirmation de six passages. Aucun changement de défaut.

### Résultats — 21 décembre

- **71a préparé**, le pilote 70d2 a franchi le critère 70e sur les trois
  tâches. `build/nano71/r`, `reuse.patch 960d064c…` appliqué à blanc sur N,
  `src.sha 334958c7…`, même Cargo.lock `4135f3e3…`. N et R utilisent la
  même recherche des dix pointeurs de C, mémorisés entre l’identification
  et le calcul. N simule toujours B ; R garde les évictions A→C et récupère
  B→C uniquement si le préfixe de longueur deux est engagé. Les compteurs
  `rescued` détaillent ces deux transferts, `triple.missing` compte les
  paires à lire. Une éviction simulée dans N sur une fenêtre refusée peut
  disparaître sans transfert en R. `mut/` attribue à tort à B les experts
  exclusifs de C. Aucune mesure avant la fin de 70e et la qualification.
- `compare.py 9dd92340…`, test des deux branches et huit corruptions,
  Ruff et ty OK après correction de trois diagnostics de typage sur les
  dictionnaires de test. Options `PYTHONPATH=build/nano70:build/nano69:build/nano67:build/nano65 .venv/bin/python -u build/nano71/compare.py test`,
  puis `physical qualify` et, si conforme, `search intervals lru story`.
  Le pilote revalide les trajectoires 70d2, y compris les résultats relus
  avant la reprise. CrossHair et contrôles natifs différés à la fin de 70e.
- **71b révision avant compilation** : inclure la capture commune
  [72a](nano-experts-communs.md), `reuse-abc.patch 43ea6e31…` vérifié à
  blanc, `build/nano71/abc.sha`. Reprendre la mutation de `owner` dans la
  copie 71a, fonction et test inchangés. Tester la source instrumentée pour
  tous les contrôles positifs, pas de réutilisation des binaires 70.
- **71b en cours** : fmt et intégrité des cinq fichiers `abc.sha` OK.
  `compare.py 912d684c…` vérifie maintenant aussi les routes de 72a.
  `build/nano71/checks.log` sous `gpu.lock`, délais 420 s par commande,
  options 69c `-j4 --locked --offline --no-default-features`, suites et
  mutation 70d, `MLXL3_HOME` isolé, `--test-threads=1` en natif.
  `crosshair.log` : `uvx --offline --from crosshair-tool crosshair check
  compare.conserved routes.valid --report_all --per_condition_timeout 4`
  ne trouve pas de contre-exemple aux quatre postconditions sur les compteurs.
- **71b hôte terminé** : `checks.log`, `cpu.log` 1 026 réussis/28 ignorés
  (trois cibles sans tests dont doc-tests), `native.log` 1 103/585,
  Clippy strict et build OK (compatibilité future `block 0.1.6`).
  `mutation.log` : mauvais propriétaire détecté (cinq entrées au lieu de
  deux), original réussi dont 59 049 répartitions de C et erreurs. Kani
  `kani.log` 4/4 couvertures sur deux routes dont une optionnelle et une
  clé u32 arbitraires, `kani-all.log` 28/28, 186/186 couvertures, 4 122
  succès et 35 obligations internes inatteignables (format, pointeurs,
  alignement, allocation), avertissements `caller_location`, appel étranger.
  Ne prouve ni le transfert complet ni MLX. `engine` `af760f9dbc365505a95dd1c08233127912b977478bea6e0ce66eec64f8e2da05`,
  `tests` `aedcd9684b7f4e2b85b2b2537c634c98688266406e87885129486442faab41a7`.
  Lancer `compare.py physical qualify`, batterie 85 %, `qualification.log`.
- **71b contrôles physiques et parcours validés** `qualification.log ec6b68af…`,
  `qad71phys b4eac202…`, `qad71qual 9d0b075f…` : 2/2 tests physiques,
  313 plans, 89 × 262 144 scores finis et états bit à bit par bras. Préfixes
  24/13/4, 1 148 appels, 6 017/6 017 prélectures utiles, A→B 53, R récupère
  51 A→C et 3 B→C. Pics surveillés des tests N/R 7 594 350 952/7 594 187 112
  octets. 10/10 CLI, 8/8 requêtes bridge. ID, texte et arrêts CLI identiques
  au classique, mêmes limites linguistiques et de types que 70b, aucune
  divergence des routes. C n’a plus de lecture tardive dans les cinq cas.
  Les défauts N→R sont 2 643→2 544, 1 949→1 820, 2 631→2 480, 3 931→3 710,
  5 847→5 627 ; sur le code cela évite 501 appels de paire logiques, soit
  797,75 Mo, sans mesure du trafic SSD. Ces contrôles ne mesurent pas la vitesse.
- **71c en cours** : `compare.py search intervals lru story`, `pilot.log`,
  batterie 83 %, aucun changement de mode, une chauffe par bras puis trois
  paires. Chaque groupe est relu avant de passer au suivant.
- **71c terminé**. `build/nano71/{pilot,summary}.log`, relecture `results.py
  71 search intervals lru story`, empreintes des `build/nano65/qad71*/status.json`
  dans ce résumé. 32/32 conformes, batterie 83→78 %, économie désactivée,
  pas d’alerte thermique enregistrée, calcul GPU avant lancement ≤1 point
  au-dessus du rendu. Pic N/R processus 7 697 160 600/7 693 769 112,
  MLX 7 407 310 616/7 386 306 328 octets, swap nul. Médianes des trois
  passages hors chauffe ; écarts types échantillonnaux.

|Tâche|N puis R (tok/s ± σ)|Dérive N/R (%)|R gagne (paires ; deux voisins)|Préparation N/R (ms/tour)|Vérification N/R (ms/token)|Premier token N/R (s)|Processus N/R (s)|
|---|---|---|---|---|---|---|---|
|Recherche|30,769 ± 0,081 ; 30,961 ± 0,437|−0,39 / −2,67|2/3 ; 2/2|11,98 / 11,36|30,69 / 30,52|2,096 / 2,107|5,996 / 5,991|
|Intervalles|31,748 ± 0,669 ; 31,644 ± 0,564|−2,03 / −0,81|2/3 ; 1/2|10,05 / 9,45|29,68 / 29,84|2,209 / 2,220|7,091 / 7,090|
|Classe|32,536 ± 0,027 ; 32,426 ± 0,105|−0,04 / −0,04|1/3 ; 1/2|9,72 / 9,07|29,04 / 29,06|2,650 / 2,631|9,307 / 9,320|
|Récit|20,602 ± 0,141 ; 20,761 ± 0,543|−1,15 / −2,54|2/3 ; 1/2|6,87 / 6,56|45,14 / 44,81|1,793 / 1,790|14,015 / 13,918|

**Audit** : les transferts agissent sur les 501 paires attendues, A/B
inchangés, mêmes regroupements K2 et mêmes routes, aucune nouvelle copie
des poids sur GPU. La préparation baisse d’environ 0,6 ms par tour de code,
mais l’attente A ne diminue pas (33,04→33,11 ; 26,86→27,13 ; 28,70→28,83 ms)
et le temps du routeur varie. 5/9 paires et 4/6 encadrements gagnés en code.
Les 9/9 passages de R **et** 9/9 de N dépassent 30. La différence de niveau
avec 70e concerne aussi le témoin. Conserver R pour la composition et pour
la réduction de lectures ; aucun gain de débit isolé établi. Prototype privé.
Moyennes N/R hors chauffe (tok/s, même ordre) : 30,741/30,807 ;
31,765/31,833 ; 32,528/32,479 ; 20,678/20,760. Le maximum du
surveillant sur les 32 processus, chauffe comprise, est de 7 697 160 600 octets.
