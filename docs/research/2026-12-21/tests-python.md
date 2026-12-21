# Tests Python — 2026-12-21

## TESTS-CPU-20261221 — validé localement sur le périmètre testé

**Question.** Quels coûts et doublons peut-on retirer de pytest en conservant
les contrôles de comportement et en renforçant la détection des erreurs ?

### Avant l'essai

- [CI-2026-12-01-FAST](../2026-12-01/desktop-et-ci.md) a déjà parallélisé
  pytest ; [PY-RUST-20261220](../2026-12-20/ci-cargo-et-kani.md) a changé
  les outils de packaging. Ici on cible le travail répété dans les tests
  (sous-processus, lectures, fixtures), sans augmenter le parallélisme.
- A : clone `433b40d5ff75b21ee8244dfbfa72452d37b060bf` ; B : même clone
  avec le seul diff exécutable. Fichiers locaux hors Git et modifications du
  journal exclus. Mac M5 10 cœurs, macOS 27.2 sur batterie, Python 3.12.16,
  pytest 9.1.1, xdist 3.9.0 isolé. Aucun modèle, token ou GPU à mesurer.
- `build/tests-1221/{base,candidate}` : `MLXL3_SKIP_METAL_CHECK=1`,
  `MLXL3_TEST_PYTHON` du venv, `PYTHONPATH` incluant `extra`,
  `PYTEST_ADDOPTS=--durations=40 scripts/check-e2e.sh --pytest-only` :
  diagnostic initial et validation finale, journaux `build/tests-1221/*.log`.
  Avant édition, préciser le lot retenu. Vérifier les cas couverts, erreurs,
  mutations et contrôles statiques avant toute comparaison de temps.
  Chronométrage ciblé séquentiel `python -m pytest -q`, chauffe A et B puis
  ABBA, durée pytest en secondes. Pas d'extrapolation au moteur ou à la CI.

### Lots retenus avant modification

- P : `scripts/build-engine.sh`, `tests/test_engine_builder.py` : supprimer
  les branches après refus systématique Metal/hybride et leurs 13 cas ignorés,
  garder les refus, le packager réel et les comparaisons d'archives. Vérifier
  chaque fichier MLX manquant avant Cargo et remplacement du runtime (rouge
  attendu pour libjaccl), les options, signatures simulées et contenus.
  `zsh -n`, pytest builder, manifeste et packaging. Pas de modification Rust.
- C : `tests/test_compare_native.py` : remplacer les sondes Python ordinaires
  lancées trois fois par passe par des commandes légères, conserver la sonde
  bloquante et les délais réels. Fusionner les assertions dupliquées et
  exiger ordre, résultats non vides et cause précise des refus. Rejouer les
  contrats de [divergence](../2026-10-05/moteur-et-desktop.md) et le client
  `test_v2_snapshot.py` du faux bridge, muter une sonde dans le clone.
  Chronométrage ABBA sur `tests/test_compare_native.py -k 'mtp or dflash or
  candidate_depth or direct_comparison'` (cas de configuration hors attentes).

### Résultats — 2026-12-21

- `base.log` : 2 862 réussis, 146 ignorés, 589 sous-tests, 10 avertissements,
  58,27 s sur A. `red.log` : 5 succès et un échec attendu sur le script
  initial : le témoin `previous runtime` est remplacé par `fixture engine`
  malgré l'absence de `libjaccl.dylib`. Correction P à vérifier.
- P : `builder.log`, 96/96 réussis après correction, `zsh -n` OK. mypy
  signale deux accès historiques à `extractfile` sans vérifier `None` :
  préciser les assertions puis reprendre le contrôle.

### Extension S avant modification

`base.log` : 9,65–9,75 s par test de prétraitement Flash en parallèle.
[TRELLIS-MUL1-MTP1-20261212-M0c](../2026-12-12/mia-v2-decodage-et-prefill-exl3.md)
montre l'utilité de l'oracle des 162 configurations. Conserver les trois
paires et la normalisation locale de route. Les cas k=2 et k=5 fournissent
exactement les mêmes macros (`int(k == 3)`), soit 108 jeux distincts par
paire. Prétraiter par source avec remise à zéro des macros entre inclusions,
refuser les sorties vides/tronquées. Vérifier les 648 résultats contre des
invocations indépendantes `clang -E -P -x c++ -D…`, puis muter un cas.
Même chauffe et ABBA séquentiel sur `tests/test_flash_{gpu_hot,pair_kernel,qmv54}.py`
avec C, résultats dans `build/tests-1221/`. Aucun shader de production modifié.

- S : `ps.log` 39 réussis dont la mutation et les contrôles d'isolation
  et de sortie vide ; `shader-diff.log` 648/648 sorties non vides identiques
  après `strip()` sous Apple Clang 21.0.0, matrice distincte identique à
  l'ancienne après dédoublonnage. mypy initial `--follow-imports=skip`
  ne voit pas la terminaison de pytest.skip ; reprendre avec les annotations
  de pytest et le type explicite de la liste de directives.
- Précision **avant chronométrage** : les identifiants des refus changent.
  Sélectionner les deux versions de C avec `-k 'not (deadline or protocol_failures
  or abnormal_bridge_exit or slow_shutdown)'` pour couvrir les mêmes parcours
  sans attente volontaire. Mesurer S séparément avec le même ordre.
- C : `cli.log` 75/75 avant centralisation du contrôle des PID ; `mutant.log`
  échec attendu en remplaçant `therm` par `batt` dans le clone, mutation
  retirée. Ruff ISC004 corrigé, mypy OK sur six fichiers. `crosshair.log`
  (CrossHair 0.0.118, `check benchmarks.compare_native.record_failure
  benchmarks.compare_native.bounded_deadline --report_all --per_condition_timeout=6`) :
  borne du délai confirmée par l'outil ; les deux contrats d'échec restent
  non confirmés. Aucune preuve des I/O, de Clang ou des scripts shell.
- `focused.log` : 114 réussis, 0 ignoré, après contrôle du nombre de
  processus lancés et nettoyage du groupe de la CLI. `crosshair check
  flash_shader.shader_tokens --analysis_kind=asserts` : aucun contrat
  analysable ; le contrôle des 648 sorties est une comparaison finie.
- `python-tools.log` : 143 réussis, 94 ignorés Linux, puis échec de
  l'inventaire. `--inventory` examiné sur le clone : uniquement le constructeur
  (tableau des deux dylibs, branches retirées : libjaccl 3→1, libmlx 4→1,
  mlx 11→7). Actualiser ces trois comptes, rejouer le script et la suite
  finale sur le clone. Le contrôleur d'inventaire reste inchangé.
- P intégration prévue sur `build/tests-1221/engine` (même SHA + le seul
  script) : reproduire le job d'archive de `rust.yml` avec MLX 0.32.2 local,
  `~/.cargo/bin/cargo` 1.98.1 hors PATH, `CARGO_NET_OFFLINE=true`,
  `scripts/build-engine.sh`, contrôle des charges MLX, `runtime-info`,
  `test_metallib_override.py`, test Swift d'archive sur fixtures jetables
  avec SDK 26.5. Ni installation ni publication. Vérifier aussi, dans
  un dossier temporaire, que le harnais C tue son groupe en cas de blocage.

### Mesures et contrôles complémentaires

- `build/tests-1221/{S,C}{0A,1B,2A,3B,4B,5A}.log`, secondes pytest
  séquentiel. Chauffe S 12,63 / 0,35 ; C 28,28 / 16,47. Ordre ABBA :
  S 11,90 / 0,37 / 0,34 / 13,89 (moyennes 12,895 → 0,355 s, 27 puis
  28 succès) ; C 28,41 / 17,29 / 17,22 / 27,84 (28,125 → 17,255 s,
  54 succès et 17 désélectionnés de chaque côté). Durées locales indicatives :
  deux mesures par variante, dérive S, contrôles auxiliaires dont la reprise
  de `check-python-tools.sh` pendant la fin de la campagne. Les trois paires
  passent de 972 lancements Clang à 6, hors nouvelle régression synthétique.
- `hang.log` : CLI bloquée et enfant disparus après l'échec attendu à 2 s.
  `token-contract.log` : CrossHair n'a pas confirmé en 5 s par condition
  la conservation des caractères hors espaces et la non-vacuité des tokens
  (`token_contract.py`). Vérification exhaustive finie de ces propriétés
  sur 111 111 chaînes de 0 à 5 caractères de `a1_+\n\t ()#` (saut de ligne
  et tabulation inclus). Inventaires MLX (379 fichiers) et env (506 variables)
  conformes, reprise `python-tools-final.log` réussie.

### Clôture

- `final.log` : 2 865 réussis, 589 sous-tests, 133 ignorés (94 Linux,
  29 sans Torch, 7 Flash physique, 1 Ling et 2 MLX repris séparément),
  10 avertissements Modal. Delta : +2 cas de bibliothèque absente, +1
  contrôle du harnais shader ; le test dédié de profondeur héritée est
  fusionné dans les quatre profondeurs et le refus sans tête MTP est ajouté.
  13 cas désactivés supprimés. 58,27 → 56,14 s pour la suite parallèle :
  un passage par état, compilation du packager de durée variable, gain global
  **non concluant**. Mémoire non mesurée. Retenir la réduction locale du
  travail et les contrôles supplémentaires.
- `python-tools-final.log` : 143 réussis, 94 ignorés Linux, autotests et
  vérifications d'inventaire réussis. Format et lint Ruff, `mypy
  --check-untyped-defs` 2.5.0, `compileall`, `bash -n`, `zsh -n`,
  `git diff --check` OK. GitHub sur le SHA de base : Regression checks
  50782081747 et Native Rust checks 50780210955 réussis (jobs inspectés).
  Diff local non envoyé, aucune CI distante du candidat.
- `engine.log`, `runtime.json`, `dependencies.log`, `engine.sha256`,
  `bundle-verify.log` : 3.0.4 `433b40d5ff75-dirty`, release arm64 `mlx,chat`,
  libmlx liée, trois signatures et quatre tailles/empreintes conformes.
  Avertissement de compatibilité future de `block` 0.1.6. `metallib.log`
  2/2 réussis ; `swift.log`, `updater.log` : installation isolée de l'archive
  réelle, relocalisation, exécution, refus et repli OK. La garde des fichiers
  manquants ne garantit pas une transaction en cas d'erreur d'installation
  ou de signature ultérieure.
- Empreintes SHA-256 sous `build/tests-1221/final.sha256` (Python `ab825fde…`,
  constructeur `6f97b149…`, C `bcf4b630…`, S `8ee733ea…`). Moteur
  `e746368164575bdd5ff5959ed07dec08ca883b1ddb51846d7a326fc9d6864ecd`,
  archive `69f6feaea0c14f0f7fda1597437385a4a912dd1a1f29e21a172d908d9cf36484`.
  Journaux locaux temporaires dans `build/tests-1221/`, clones, dépendances
  isolées et artefacts volumineux supprimés après contrôle. Aucun changement
  d'app installée, de modèle, de kernel ou de publication.

## TESTS-CPU-20261221-2 — en cours

### Avant l'essai

- Nouvelle demande : réduire le **temps de la suite complète** après le
  premier lot (`final.log`, 56,14 s). A = même SHA et diff du premier
  lot (`build/tests-1221/final.sha256`), B = A + changements ci-dessous,
  clones isolés `build/tests-speed2/{A,B}`. Même Python et Mac sur batterie
  (37 % au départ), `pytest-xdist` 3.9.0 et `execnet` 2.1.2 dans `extra`.
  Pas de mesure GPU, de modèle, de changement de délai de production.
- [CI-2026-12-01-FAST](../2026-12-01/desktop-et-ci.md) utilise `-n auto`
  mais la distribution commence par environ 74 tests consécutifs par cœur
  sur le M5. Limiter la taille des lots à un test (`--maxschedchunk=1`,
  xdist garde deux tests en attente) et répartir les 40 pannes synthétiques
  de [Q4-MTP-20261212-F](../2026-12-12/q4-mtp.md) individuellement avec
  contrôle du motif. Vérifier la commande séquentielle et le mode parallèle.
- [DECODE-PROFILE-08](../2026-10-31/flash-controleur-p08.md) : remplacer
  les pauses systématiques du faux moteur par des rendez-vous bornés avec
  le traceur ; maintenir les vrais signaux, délais et tests d'arrêt. Ne pas
  réduire les 64 géométries ni le budget du codec lent de
  [HARNESS-2026-10-07-QMM-START](../2026-10-07/moteur-et-ci.md). Examiner la
  place du test QMM dans la durée globale après répartition.
- Validation : pytest ciblé, comparaison des identifiants sélectionnés et
  des erreurs, mutation sur copie, Ruff, mypy, syntaxe zsh et recherche
  CrossHair sur le contrat de cycles s'il est pertinent. `scripts/check-e2e.sh
  --pytest-only` mêmes variables que lot 1, chauffe A et B puis ABBA, logs
  sous `build/tests-speed2/`, collecter aussi la durée par worker. Conserver
  si couverture égale et travail mieux réparti. Le venv local sans xdist
  retombe sur une exécution séquentielle : activer les dépendances de test
  déjà déclarées dans l'extra dev après qualification.

### Résultats — 2026-12-21

- `0A.log` : 2 865 réussis, 133 ignorés, 589 sous-tests, 55,64 s ; les
  quatre tests de signaux se terminent tous sur gw3 à 98–99 %. `focused.log` :
  150/150 réussis (`-n 8 --maxschedchunk=1`), Ruff et zsh OK ; trois
  diagnostics mypy sur les types des dictionnaires, reproduits sur A, sont
  corrigés par annotations. La sonde `pytest_xdist_auto_num_workers(None)`
  n'accepte pas `None` : utiliser les workers réellement relevés par pytest.
  Les doubles Qwen4 n'importent que la bibliothèque standard (`-S`).
- `1B.log` première chauffe : 30,55 s, 2 902 succès, 133 ignorés et 549
  sous-tests. Quatre workers distincts pour les signaux. `mutant.log` :
  un refus pour un motif différent est détecté sur `duplicate`, mutation
  retirée. Les 40 scénarios restent présents, comparés par AST ; trois tests
  à sous-tests deviennent 40 tests pytest. `mypy` OK, `crosshair check
  benchmarks.qwen4_mtp_compare.valid_cycles --report_all --per_condition_timeout=6`
  5 contrats confirmés par l'outil sur entiers, sans preuve des processus.
- **B2 avant modification** : QMM complet (8,35 s) démarre en fin de liste
  et termine à 99 %, suivi uniquement d'un contrôle de lancement. Le placer
  en tête sous xdist via marqueur pytest, sans toucher à la sélection ni au
  CLI. Vérifier également l'unicité des 64 cas et le statut du rapport.
  Authentifier la collecte par comparaison de tous les identifiants avant
  et après hors migration Qwen4 (contrôlée séparément), en parallèle et
  séquentiel. Chauffe B2 puis ABBA (B = B2) en réutilisant le build Cargo
  de chaque clone. Mesures de durée cumulée par worker via `--durations=0`
  et `-vv`, hors étapes trop courtes pour la résolution du journal.

### Révision demandée avant B2 : portage Rust en solo

La demande s'étend à toute la suite de tests active. B2 Python non lancé :
QMM passe directement sous Cargo. Ne pas modifier les archives ou transformer
les tests en appels à pytest depuis Rust. Référence A inchangée, B final à
comparer en incluant la compilation et les deux suites, et séparément à chaud.

## TESTS-RUST-20261221 — migration validée localement sur le périmètre CPU testé

- 108 modules pytest suivis, 151 fichiers Python suivis sous `tests/` au
  départ, plus le helper shaders du premier lot. Les fichiers non suivis
  antérieurs restent exclus. Suite de [PY-RUST-20261220](../2026-12-20/ci-cargo-et-kani.md)
  : une crate de tests autonome pour éviter de compiler MLX. Priorité aux
  contrôles réels du protocole QMM et des ponts natifs, faux processus,
  puis contrats des outils et inventaires. Le code Python de production
  reste exercé via CLI ou liaison aux fonctions importées.
- Avant portage : comparer les oracles des fichiers aux tests Rust, toutes
  formes, fautes, succès, refus, erreurs persistées et nettoyage. Tester le
  harnais sur processus interrompu, bloqué et non nul. Pour QMM,
  [PR23-01](../2026-10-05/moteur-et-desktop.md) : garder les 65 536 mots
  FP16, 64 géométries, 1 887 232 valeurs, 8 erreurs de transport et contrôles
  de forme. Pour Qwen4, conserver les 40 pannes et les 2 580 cas de cycles.
  Pour `compare_native`, conserver les deux ordres courts et longs, modes,
  délais, erreurs, divergences et snapshots. Supprimer l'ancien module
  uniquement après contrôle. Pas de modèle ni d'inférence physique.
- `cargo test --locked`, `cargo fmt --check`, `cargo clippy --locked
  --all-targets -- -D warnings`, `cargo kani --lib` dans `tests/rust`,
  mutants isolés, intégration CI, puis validation `scripts/check-e2e.sh
  --pytest-only` et ABBA des suites CPU avec les mêmes journaux. Les nombres
  de tests paramétrés et les boucles de cas sont distingués. Logs locaux
  `build/tests-speed2/`, mêmes conditions que ci-dessus.

### QMM et supervision

- `rust-initial.log` : 5/5, 0 ignoré, 12,77 s après 4,76 s de compilation
  (`cargo test --offline --manifest-path tests/rust/Cargo.toml --test regression`,
  rustc 1.98.1). Groupe de processus contrôlé sur erreur, signal, blocage
  et descendant restant. 64 géométries uniques, 63 488 mots finis et 2 048
  refus selon `half`, cas de divergence ajoutés. `kani-shape.log` : Kani
  0.68.0/CBMC 6.11.0 sur `codec_shape`, 32 obligations sans échec, 3/3
  couvertures, trois longueurs symboliques 0–255 sans hypothèses. Portée
  limitée au calcul de lignes, hors processus et tailles réelles.
- Audit avant variante : la désérialisation générique `Vec<u16>` est
  instanciée dans le binaire de test non optimisé. Activer `opt-level=2`
  sur le package de test, conserver les assertions et contrôles de débordement,
  comparer le coût de compilation et le temps à chaud avec les CLI inchangés.
- `rust-qwen.log` : 49/49 dont 40 pannes Qwen4, 2 succès CLI, les
  2 580 tuples de cycles, 20 scénarios de préfixes et la reprise QMM.
  5,83 s, compilation incrémentale 1,00 s : périmètre et compilation
  différents, sans attribution du gain. État local. Le binaire par bras
  appelle le même double Rust par `exec`, avec arguments distincts ; les
  empreintes des lanceurs sont contrôlées par le vrai comparateur.
- `rust-native.log` : 26/26, 49 filtrés (`native::`), 6,02 s. Tous les
  ordres, erreurs et délais de `compare_native`, trois exécutions snapshot
  et six rapports publiés ; le double Rust contrôle les options de chaque
  requête et chaque bras. Batterie 32 %. Avant lot packaging : éviter les
  trois compilations concurrentes de `1B.log` par `OnceLock`, comparer
  archives, manifests et préservation de l'installation en cas d'erreur
  comme au premier lot. Inclure les contrôles d'index, de mode DFlash et
  de transport JSON dans la crate. Valider le lot par Cargo puis injecter
  une erreur de parité dans la copie B avant retrait des anciens modules.
- `rust-package.log` : sélection Cargo incorrecte (plusieurs filtres avant
  `--`), aucun test. `rust-package-2.log` : 4/6 réussis, deux erreurs de
  lecture TOML (parseur de valeur au lieu de document) ; `clippy-1.log` :
  emprunt inutile sur `dup2_stdin`. Corriger et reprendre avec `transport::`.
- `rust-package-3.log` : 12/12, 75 filtrés, 1,74 s, `clippy-2.log` et
  rustfmt sans erreur. `kani-all.log` : suite lib identique, 32/32, 3/3,
  avertissements `register_tool` du nightly. Avant suite shaders : porter le
  contrôle des 3 × 108 couples du lot 1 avec les mêmes 6 invocations Clang
  et mutations de macros/route, oracles des deux `qualify` historiques,
  corps figés Trellis K2–8, génération K2–4 et refus de l'entrée mutée.
  Inventaires Windows et environnement : blob Git connu et changement d'un
  octet, classement production/tests et document périmé, CI Linux conservée.
- `rust-mutants.log` : les deux tests sélectionnés échouent comme prévu
  quand la comparaison bit à bit est contournée et que le motif Qwen4
  est remplacé. Mutations limitées à B et retirées.
- `rust-restored.log` : 2/2 après restauration et `git diff --exit-code`
  des deux scripts dans B. Neuf modules retirés après vérification. Pour le
  premier essai global, exécuter Cargo et pytest en série, script historique
  `--pytest-only` alias de `--regression-only`, mesurer le temps externe
  avec `/usr/bin/time -p`. Ne pas confondre temps pytest seul et total.
- `shaders-inventory.log` : 7/7 réussis, 87 filtrés, 0,47 s. `clippy-3.log`
  OK. Six modules de plus retirés, helper Python du premier lot remplacé.
  Les quinze modules représentaient 215 tests réussis dans `0A.log`.
  Avant chauffe : B avec cible Cargo neuve pour la crate de tests, packageur
  déjà compilé dans les deux copies. `PYTEST_ADDOPTS='-vv --durations=0'`,
  batterie, `MLXL3_SKIP_METAL_CHECK=1`. Respecter le préchauffage séparé
  des deux arbres avant ABBA, logs `rust-{0A,1B,2A,3B,4B,5A}.log`.
- `rust-0A.log` : chauffe A 54,32 s réelles, 2 865 réussis, 133 ignorés,
  589 sous-tests. Avant deuxième lot : conserver les 28 scénarios MTP et
  DFlash, SIGUSR1 et récupération, 7 protocoles invalides, les 9 cas du
  bridge Qwen et son refus d'écrasement, le rapport Flash et les erreurs
  des deux microbenchmarks. Vérifier les deux chemins de bibliothèque
  absente avec le binaire local `build/rust-runtime/mlxl3` de SHA-256
  `88fa92121f3c94d9dd94365da9f075b9975a0f4a384454d7676178cd03c6ae56`
  (pas de mesure GPU). Garder ces deux tests explicitement ignorés par
  défaut, exécutés avec `--ignored` dans le job qui construit le moteur.
- `rust-1B.log` : 34,31 s réelles dont 6,51 s de compilation, 94 tests
  Rust en 9,04 s, 2 650 réussis, 133 ignorés et 549 sous-tests pytest en
  17,97 s. Lot 15 modules validé localement, pas d'ABBA intermédiaire :
  B final inclura le deuxième lot. Avant essai B final : exécuter les deux
  suites indépendantes en parallèle à chaud. Conserver les codes d'échec
  de chaque suite, le mode séquentiel explicite `MLXL3_PYTEST_JOBS=0`
  et tous les délais. Vérifier les échecs séparément avec des doubles
  de commande. Nouvelle chauffe B puis ABBA, logs `rust-final-*`.
- `speculative.log` : 9/20, dont les deux contrôles Metal réussis. Une
  erreur de type dans les données du mock (null au lieu d'objet) et dix
  échecs au premier lancement simultané du double fraîchement lié, délai
  de 200 ms avant `ready` ou PID absent. Avant reprise : envoyer `{}` et
  lancer une fois `fixture ping` avant les délais ; distinguer explicitement
  les timeouts de génération des échecs au démarrage.
- `speculative-2.log` : 19/20, `count` DFlash a encore expiré avant
  `ready`. `contract-qmm.log` : les deux postconditions Python restent
  non confirmées par CrossHair (6 s/condition). Reprise : lancer le binaire
  Rust directement pour les deux ponts, garder 200 ms pour tous les cas de
  délai (`silent`, `endless`) et utiliser le délai du succès pour les erreurs
  de contenu (1 ou 2 s), en contrôlant le diagnostic attendu.
- `speculative-3.log` : 20/20 avec `--include-ignored`, y compris les deux
  refus explicites de metallib. Cinq modules de plus retirés (61 réussis
  et deux ignorés dans A). Contrôle supplémentaire du lanceur sur les deux
  alias, `-n 0`, échecs simples et simultanés.
- `runner.log` réussi ; `rust-final-1B.log` **échec** en parallèle : 108
  réussis, deux ignorés et cinq erreurs Rust (groupe de processus encore
  visible à la sortie du comparateur Qwen4), 2 589 réussis, 131 ignorés
  et 543 sous-tests pytest. 23,45 s non exploitables. Audit : ce comparateur
  seul lance six sondes introuvables par bras avec `PATH` vide, y compris
  juste avant de sortir. Fournir des commandes neutres existantes et
  conserver la détection immédiate du groupe, les PID et les codes de sortie.
  Essai corrigé `rust-final-1B2.log` puis ABBA si succès. Avant reprise,
  inclure le changement de modèle MTP (16 scénarios, 60 × 8 comparaisons,
  2⁶⁴ compris) et les contrôles d'états et rapports Flash. Contrôler les
  identifiants pytest restants hors des 22 modules migrés.
- `switch.log` : reprise ciblée réussie (Qwen4, changement de modèle, états
  Flash), `clippy-6.log` OK. 78 succès concernés dans A. Total transféré :
  354 tests pytest réussis, deux ignorés et 46 sous-tests, ventilés dans
  les tests Cargo et leurs boucles.
- `rust-final-1B2.log` : 132 réussis/2 ignorés, 2 511 réussis/131 ignorés,
  543 sous-tests, 20,36 s réelles dont 2,48 s de compilation superposée.
  Diagnostic des identifiants : Python système sans `Counter.total` ; avec
  3.12, 2 636 identifiants de chaque côté, une ligne fusionnée avec la
  sortie Rust. Isoler la sortie Cargo dans un journal temporaire et la
  restituer après `wait`, y compris sur échec. Avant ABBA, revalider les
  codes retour, l'identité des 2 636 cas pytest et les deux tests ignorés.
- `runner-2.log` : 3/3, les deux codes de sortie et les deux refus du
  moteur sont couverts. Après séparation du texte de libtest fusionné dans
  le journal antérieur, les 2 636 identifiants et résultats sont identiques.
  Nouvelle observation de l'alimentation : secteur, 31 %, instant de la
  transition inconnu. Ne pas attribuer une variation à un seul changement.
- **Lot Desktop et inventaire, avant portage** : référence `rust-0A.log`,
  49 succès des modules `copy_test_runtime`, `desktop_swift_toolchain`,
  `native_coverage`, `nemo_mtp`. Conserver les deux noms d'app, la sélection
  SDK et la cible Swift, les mutations d'inventaire dans Git jetable, les
  plages/offsets des 4 142 entrées MTP et les erreurs réseau simulées.
  Vérifier la longueur du header via Kani sur u64, puis Cargo ciblé, Clippy,
  puis suite intégrée dans B. Ne pas mêler ce lot à l'ABBA de 22 modules.
- **ABBA à chaud, 22 modules validés localement** : `rust-final-{2A,3B,4B,5A}.log`,
  `/usr/bin/time -p scripts/check-e2e.sh --pytest-only` : 55,10 / 20,14 /
  20,28 / 55,46 s, moyennes 55,28 et 20,21 s (−63,4 %). Pytest seul :
  54,72 / 19,59 / 19,94 / 55,17 s. B : Cargo 0,08 / 0,06 s de préparation,
  12,67 / 12,42 s de tests en parallèle avec pytest. Mêmes décomptes que les
  chauffes A et B2, même multiensemble des 2 636 identifiants/résultats hors
  migrations sur les quatre exécutions. SHA-256 des lanceurs A et B :
  `5df687a41b23676c0a1c84b685da459c6bbe83afa1c7842fdea0aa4a03321f7f`,
  `7f9ddfd45e950792e370bdae5bd7ed5549e7385d19ce6c8f83c9187002171e08`.
  `regression-65ce927dc683b2bd` : `e387900203d61881120bd72a1b159dd86480b1207b3cbe18237185693970ccb2`,
  `fixture` : `66fbbfaac9eeab78cbc1bd9b707eb39cadec99731674fe647ec6f5dced346dec`.
  Deux répétitions par version sur clones sans les fichiers non suivis
  antérieurs, changement d'alimentation possible. Mesure du lot seulement,
  hors Desktop, compilation froide et contrôles physiques.
- `desktop.log` : 9/10, l'inventaire réel inclut les sources préexistantes
  non suivies dont `benchmarks/lfm_hierarchical.py`. Garder le refus et
  comparer avec l'ancien test dans ce checkout puis relancer dans B isolé.
  `kani-header.log` : 39 obligations, 3/3 couvertures sur deux u64 sans
  hypothèse pour taille alignée non vide et préfixe exclu ; hors lecture.
- Avant lot suivant : tester les oracles synthétiques Qwen GDN, experts
  mappés, projections, opérateurs et AR Flash. Même matrice de pannes que
  dans A, compte exact des mots, SIGUSR1 et rapports après interruption.
  Lancer dans B avec Python 3.12 et dépendances du premier lot, sans GPU.
- `python-inventory.log` : même refus sur l'ancien test, 5 succès et deux
  sous-tests. `desktop-2.log` : 10/10 dans B, `clippy-7.log` OK. Les quatre
  modules sont retirés après ce contrôle. 38 succès pytest à couvrir pour
  les cinq oracles physiques simulés.
- `physical.log` : 4/5. Le vrai validateur AR lève `ValueError` sur un
  compteur incomplet et un mode incohérent ; corriger ces deux attentes
  précises, puis reprendre. `clippy-8.log` sans diagnostic.
- Avant lot mémoire Flash : 220 + 22 + 89 cas de la référence. Vérifier
  les neuf compteurs, 65 bornes entières, budgets stricts et inclusifs,
  groupes de processus, FIFO et signaux TERM/KILL, 13 campagnes sans GPU,
  seuils d'admission et vrai échantillonneur. Muter un seuil sur copie et
  restaurer. Conserver les temporisations des tests de silence. Cargo ciblé,
  CrossHair `u64` avec 6 s par contrat puis contrôle d'ensemble.
- `physical-2.log` : 4/5, le transport refuse `null` avec `RuntimeError`
  avant la validation du contenu. Vérifier ce message exact dans la reprise.
  `contract-u64.log` : CrossHair n'a pas confirmé la postcondition.
- `physical-3.log` : 5/5 réussis, avec les onze modes AR, les six variantes
  par oracle, les interruptions et les sept sorties du binaire opérateurs.
  Les cinq modules pytest sont retirés. Vérification CPU des contrôles,
  aucune validation numérique sur matériel.
- `memory.log` : 7/7, `clippy-9.log` OK. Les 242 cas d'analyse et de
  campagne RAM couvrent bien les deux interruptions FIFO et les erreurs
  d'échantillonnage. Mutation prévue dans B : `>` devient `>=` pour les
  plafonds absolus, sélection `memory::deltas_and_qualification`.
- `admission.log` : 3/3, dont les sept campagnes avec le vrai superviseur,
  `clippy-10.log` OK. `memory-mutant.log` : échec attendu sur le plafond
  inclusif de 12 Go. Restaurer et contrôler le diff et `memory::` dans B.
- Avant lot routes et profils : 77 succès dans A (`flash_fixed_width`,
  `flash_shared_pool`, `flash_splash60`, `flash_grouped65`, `flash_cache_width`).
  Tester les 48 couches et 24 cellules, regroupements et seuils 15/16 et
  20 %, succès, régressions et dérive, erreurs de contexte, forme et compteurs.
  Garder les scripts historiques intacts. Comparer les retours des vraies
  fonctions depuis Cargo, puis contrôler la commande des deux suites.
- `memory-restored.log` réussi, 10/10 et `git diff --exit-code` du script
  dans B vierge après restauration. Les trois modules pytest sont retirés.
- `flash.log` : 5/5, 157 filtrés ; `clippy-11.log` réussi. Les cinq
  modules sont retirés. Total 39 modules. Avant contrôle combiné : synchroniser
  B, construire avec une cible de tests neuve, puis deux passages à chaud,
  garder `/usr/bin/time -p`, options de l'ABBA, secteur 48 %, et comparer tous
  les identifiants pytest hors modules portés à `rust-0A.log`. Ce contrôle
  distinct ne remplace pas l'ABBA du lot 22. Lancer aussi le contrôle des
  outils Python et Kani lib sur cette version, séparément des mesures.
- `kani-all-2.log` : les deux harnais passent, 32 + 39 obligations,
  6 couvertures atteintes. Même avertissement nightly qu'au premier passage.
- Avant lot Flash suivant : `test_flash_profile_export`, `test_flash_cache53`,
  `test_flash_resident_gate`, `test_flash_calibration`, `test_flash_cache_profile`
  (162 succès dans A). Conserver le partage des étapes entre événements et
  résumé pour les mutations DFlash, 70 cas d'acceptation, comptabilité des
  horloges, GZip et refus de réécriture, bancs de 48 couches, 10 températures,
  4 bras et 2 prompts. Contrôler séparément les CLI et le refus des données
  non finies ; ne toucher ni aux rapports archivés ni aux scripts mesurés.
- `rust-39-{cold,warm1,warm2}.log` : 24,50 s (11,14 s de compilation
  neuve de la crate), puis 18,52 et 19,02 s réelles. Rust 160 succès, deux
  ignorés, pytest 2 016 succès, 131 ignorés, 526 sous-tests. Les 2 141
  identifiants restants et leurs verdicts correspondent à A trois fois sur
  trois. SHA-256 `fixture` `ad256fe2ea1f3616982aab3da1d279215f91d572632f9a072a4548e222be04cf`,
  tests `39fa23588f3e4eb348203263377e37e93252c4c50cf6a7c57e72b50e7a4d8366`.
- `python-tools-39.log` : 143 réussis, 94 ignorés Linux seulement, inventaire
  379 fichiers. `flash-profile.log` : 14/14 ; `clippy-12.log` refuse
  `chunks_exact(5)`, remplacer par `as_chunks::<5>()` et recontrôler.
- Avant superviseurs : transférer les 15 cas du superviseur qualité, les
  11 délais (dont le processus silencieux à 20 ms) et les 8 diagnostics
  de variance. Même contrôle d'absence de PID, journal isolé, matrices,
  échecs et non-écrasement. Garder les tests physiques sans modèle dans
  leur forme d'origine tant que leur équivalent n'est pas vérifié.
- `flash-profile-2.log` : probabilité 1/1 ; `clippy-13.log` OK. Cinq
  modules supplémentaires retirés après contrôle, soit 44/108.
- `supervisor.log` : 4/4, `clippy-14.log` OK ; trois modules retirés (47/108).
  Avant lot pool : vérifier les 12 contrôles du driver contre l'oracle AR
  externe et les huit tests de cache cyclique. Rejouer les 720 réservations
  de la graine 138. Comparer à une recherche linéaire en Rust des emplacements
  et compteurs de génération, avec baux, attentes, changements de phase.
  Garder les validations des poids, du délai et des erreurs persistées.
- `pool.log` 4/4, `clippy-15.log` OK ; 720 réservations conformes au
  balayage Rust sans cache de candidats. Deux modules retirés (49/108).
  Cette matrice déterministe ne prouve pas les évictions hors de la trace.
- Avant lot suivant : les quatre superviseurs draft historiques, cinq
  conditions d'arrêt chacun ; vérifier le code de nettoyage réel, rapport
  et arrêt du processus, interdiction du faux succès. Pour `smallm_profile`,
  quatre ordres, deux chauffes, huit mesures synthétiques, 16 comparaisons,
  dérive et entrées défectueuses. Contrôle de la suite B après portage,
  agents externes et GPU absents.
- `smallm.log` : 2/2 (19 cas et 16 sous-tests pytest initiaux), `clippy-16.log`
  OK. Deux modules retirés. Avant contrôle du lot 51 : vérifier que les jobs
  CI ciblés ne peuvent pas réussir sur une sélection Cargo vide et valider
  les workflows. Activer dans `.venv` les dépendances dev déjà retenues
  (`pytest-xdist==3.9.0`, `execnet==2.1.2`), contrôler leurs versions. Vérifier
  le chemin courant du lanceur dans B, compilation neuve puis à chaud, avec
  et sans `MLXL3_TEST_MLX_ENGINE` (chemin absolu du même moteur). Conserver
  séparés les résultats de vitesse et les validations du moteur.
- `workflows-51.log` : 30/30, versions xdist 3.9.0, execnet 2.1.2 et pytest
  9.1.1 confirmées. `rust-51-cold.log` : échec après 27,08 s (12,35 s de
  compilation), 178 réussis, deux ignorés, un groupe encore visible à la
  sortie de `mlxl3-package desktop`. Pytest : 1 781/131 ignorés, 510 sous-tests.
  Les deux passes chaudes et le moteur n'ont pas démarré. Le packager attend
  les deux commandes Git via `output()` ; pas de sous-module ni de filtre
  Git configuré. Le signal destructif immédiat ne permet pas de distinguer
  un groupe transitoire d'une fuite réelle. Cause précise non établie.
- Avant reprise 51b : sonder immédiatement le groupe sans signal destructif
  puis pendant au plus 50 ms dans le délai existant après une sortie normale.
  Tuer et refuser tout groupe persistant, sans grâce en cas de timeout.
  Vérifier la détection sur `sleep 30`, le nettoyage du PID, les sorties
  courtes et 10 répétitions packaging dans B, puis répéter le protocole 51.
  Avant lot suivant (71 succès A) : P09 (deux contrôleurs, redémarrage MTP,
  13 traces XML), Flash référence (160 symboles, BF16, descripteurs, CLI)
  et transformations (signes de Walsh, 197 888 mots indépendants, sous-normaux).
  Prouver l'indexation circulaire via Kani ; contrôle CrossHair de parse_tokens.
- `cleanup-51.log` : 2/2 dont l'orphelin réel ; `flash-crosshair.log`
  (`crosshair check check-flash-reference.parse_tokens --report_all
  --per_condition_timeout=6`) : longueur et vocabulaire non confirmés.
- `packaging-51b.log` : 10/10. `rust-51b-{cold,warm1,warm2,engine}.log`
  dans B : 25,70 s (14,01 s de compilation), 18,09 et 18,90 s à chaud ;
  Cargo 179/2 ignorés, pytest 1 781/131 ignorés et 510 sous-tests ; 181/181
  avec le moteur, hors chronométrage. Sur les quatre passages, les 1 906
  identifiants pytest restants et verdicts correspondent à A. SHA-256
  `fixture` `26fefafe22f8f596a9fbb6b04b6fe2778bc73fed1635d15585391def0b69fd64`,
  tests `5ccf11112ee9da666463f2ce46f3c0f78bdde7e9087f23bf332fa85af6a9115c`,
  moteur `88fa92121f3c94d9dd94365da9f075b9975a0f4a384454d7676178cd03c6ae56`.
  Deux mesures chaudes sans alternance avec A : contrôle de durée uniquement.
- `kani-ngram.log` : `cargo kani --manifest-path tests/rust/Cargo.toml --lib
  --harness circular_ngram`, deux u8 symboliques, 30 obligations réussies,
  3 couvertures (retour circulaire, dernière position, refus). Avertissement
  nightly. `clippy-17.log` OK ; `refs-55.log` 10/11, l'identité P09 stockait
  `/var` au lieu du chemin résolu `/private/var`. Résoudre avant création
  de la liste des sources ; relancer le groupe puis le vérificateur de la lib.
- Avant archives et manifeste (85 cas A) : deux backends, tar reproductible,
  intégrité des licences et octets, versions et tags, refus des entrées
  invalides et de l'écriture concurrente, véritables CLI et projet Git
  jetable, choix du SDK et de la cible. Mesurer ensuite le lot combiné
  dans B à chaud et vérifier les sélections CI et les noms pytest restants.
- `refs-55b.log` : 11/11, `kani-all-3.log` : 3/3 harnais, 101 obligations,
  9 couvertures atteintes. Quatre modules transférés, 55/108.
- `archives-57.log` : 7/7, `clippy-18.log` OK ; 57/108 retirés. Inclure
  les tests d'annonce dans la validation combinée prévue ci-dessus. Avant
  portage Discord/Telegram (22 succès et 74 sous-tests A) : simuler chaque
  API sans réseau, contrôler ordre, URL, autorisations, confidentialité
  sur erreur, limites UTF-16, refus des redirections, événements invalides
  et accusés de réception. Aucun secret ni événement de production.
- `announcements.log` : 5/5, `clippy-19.log` OK ; 59/108. Validation
  combinée B à chaud `rust-59.log` avec metallib et alias historique.
  Prochain lot : 43 succès A (Inkling, Qwen Flash et NT2). Simuler uniquement
  les moteurs et appels GPU ; garder les erreurs de comptage, permutations
  et répétitions de lignes, seuils KL/L2, plans et décalages aux trois
  largeurs, cinq spécialisations NT2, les délais de 150 ms et 1 s et les
  sorties CLI. Vérifier la commande CI de sélection dans le venv courant.
- `rust-59.log` : 204 réussis moteur inclus, 1 603 réussis, 131 ignorés,
  436 sous-tests pytest, 1 728 identifiants et verdicts identiques à A
  après exclusion des modules portés. 21,68 s dont recompilation de 6,30 s :
  ce passage ne constitue pas un temps à chaud. SHA-256 `fixture`
  `fdb0a425e280b47d5f159d9da9a37ffaa7d0f0080bc8fd99b2beb7bf4d537e74`,
  tests `ebd45568b307093da4d43f09e5e784b4828eb63b3c0d7bc84f23d8135413afb6`.
  `nt2.log` : 3/3, `clippy-20.log` OK. Refaire le contrôle B avec
  compilation incrémentale puis deux passages à chaud après ces trois modules.
- `conversion.log` : 5/6. La deuxième sonde silencieuse écrasait le PID de
  la première. Ajouter à la liste et recontrôler les deux PID après arrêt.
  `clippy-21.log` OK ; `extent-crosshair.log` : les deux postconditions
  de `physical_qwen_flash_conversion.checked_extent` sont confirmées par
  recherche symbolique (30 s/condition), sans garantie sur les fichiers.
- `conversion-2.log` : 6/6 sous Cargo 1.98.1 avec le `PYTHONPATH` de la
  CI, `clippy-22.log` OK ; formatage repris pour la ligne de redirection.
  Trois modules retirés (62/108). Avant le lot suivant : six cas pytest de
  `converter_golden`, couvertures des ensembles, contrôle des champs des
  trois harnais, erreurs et empreintes d'octets via Rust. Garder la lecture
  effective des données figées par les trois harnais. Revalider la sélection
  CI du convertisseur et des shaders.
- `rust-62-{incremental,warm1,warm2}.log` : 20,53 s (5,43 s de compilation),
  18,76 et 18,40 s à chaud ; 211 succès et 2 ignorés Cargo, 1 560 réussis,
  131 ignorés et 410 sous-tests pytest. Les 1 685 identifiants pytest restants
  et leurs verdicts correspondent aux trois passages. SHA-256 `fixture`
  `af64a87bd24d67c9d3306b6ad5ffbc82add6239e96872845ac16e9956c337fd4`,
  tests `d84ae5537a92aba664b902306745fc35b2215a6f8c2ac52bbe0c0503967d3e0d`.
- `golden.log` 2/2 (11 préparations, 7 modules, 6 modèles) et `clippy-23.log`
  OK ; 63/108. Avant Flash 50 et 56 : 45 + 44 cas A, mutualiser les matrices
  HCCH et rapports, les deux prompts, modes baseline et MTP, défauts de
  provenance, interruption, délai de 200 ms après ready, dérives, refus
  de réécriture, mémoire et swap. Exécuter les campagnes réelles avec
  leurs doubles, dans un répertoire temporaire, journal privé.
- `trellis-63.log` : sélection CI exacte, 3/3 ; `workflows-63.log` 30/30.
- `campaigns.log` : 7/7, `clippy-24.log` OK ; doubles de pool et campagnes
  50/56 y compris les délais. Deux retraits supplémentaires, 65/108.
  Avant campagne 46 (41 cas dans A) : deux étapes, limite relative de
  256 Mio incluse, quatre contextes, 13 témoins de qualité, erreurs de
  rapport et absence de promotion après rejet. Réutiliser les données de
  rapport et le contrôle de non-mutation des entrées. Puis revalider B
  (moteur inclus), contrôles du dépôt et Kani sur la version obtenue.
- `slots.log` : 4/4 ; `clippy-25.log` OK ; `kani-all-4.log` : 101 obligations,
  9 couvertures atteintes. Total 66/108. Audit du contrôle des outils : le
  répertoire de compilation ajouté sous tests/ occupe 632 Mio localement.
  Les gardes archivées n'accèdent explicitement qu'à `tests/test_flash_drafts.py`
  (AST de `diagnostic_fixture` et pytest réel avec au moins 24 succès).
  Avant répétition du contrôle `python-tools-39` : copier dans le dossier
  temporaire uniquement les modules Python de tests et leurs données, exclure
  la crate et sa compilation. Garder les archives intactes et vérifier que
  les 18 superviseurs se terminent tous sans erreur. Vérifier également
  les chemins des modules retirés dans les workflows et scripts actifs.
- `rust-66-engine.log` : 225 succès Rust avec moteur, 1 424 succès,
  131 ignorés et 410 sous-tests pytest, 1 549 identifiants et résultats
  restants identiques à A. SHA-256 `fixture`
  `4cea7b63929625e3a2c3ee844f66f53fac87ad2de9f3d6dd795d045caa6d18ec`,
  tests `17ec46ea431ef8ba60fa7b4e7b1e3f550f884295d74d7f5f5cafbfe7628fe51a`.
  `python-tools-66.log` terminé avec succès (gardes, 143 succès, 94 ignorés).
  Aucun nom retiré dans les scripts et workflows vérifiés. Les deux contrôles
  tournaient simultanément ; pas de comparaison de vitesse.
- Avant LFM25 : porter `quality`, `candidate`, `modal`, `trace`, `compact_operation`.
  Vérifier la perte et la KL par distributions indépendantes, tous les intervalles
  jusqu'à 16, les délais par ligne et globaux, le processus et ses descendants,
  les artefacts et le refus d'écrasement, les sentinelles d'alias FP16 et les
  séquences avec EOS. Isoler Torch 2.10.0 (cache local) de l'environnement
  sans Torch ; sélection explicite des tests optionnels, vérification du nombre
  en CI et du chemin moteur. Ajouter un contrôle Kani du comptage indépendant
  sur le domaine des tests et exercer CrossHair sur les contrats de production.
- `lfm-crosshair.log` : trois postconditions confirmées par recherche symbolique
  (`scored_count`, `window_count`, 30 s/condition). `torch-install.log` :
  dépendances isolées hors ligne, import Torch 2.10.0 et Transformers 5.16.1 OK.
- `lfm-original.log` : les cinq modules, Torch inclus, passent 89/89.
  `lfm-quality.log` : 6/6 pour qualité et candidat ; `kani-scoring.log` :
  3 couvertures atteintes et vérification bornée réussie pour toute paire
  `i16` sur des longueurs de 0 à 16, déroulage 17. Cela ne couvre ni les
  calculs flottants ni l'exécution des processus.
- `lfm-all.log` : 14/14 avec `--features transformers` (dont le lanceur),
  `clippy-26.log` toutes fonctionnalités OK, 71/108. Kani : 0/129 échecs,
  une assertion inatteignable dans le formatage de panique de `core`, contrôles
  d'inaccessibilité de `caller_location` et d'un appel étranger réussis.
  Rejouer les sélections CI 3 et 10, dont la première sans Torch.
- Avant publication simulée et Image21 : `test_mlxl3_publish` et
  `test_image21_edit_vision`, doubles Hub et HTTP sans réseau, CLI, options,
  refus et progrès, extraction de deux shards et contrôle de toutes les plages,
  cache corrompu et réparation. Tester une mutation du contrôle de longueur
  de réponse dans B. Refaire le contrôle combiné B moteur seul après retrait.
- `lfm-ci-modal.log` 3/3 sans Torch et `lfm-ci-quality.log` 10/10 avec
  les fonctionnalités Transformers et Torch, Cargo 1.98.1.
- `hub.log` : 6/6 pour les 25 cas A. Le mutant B qui accepte un corps
  trop long échoue sur `hub::vision::ranges` (`hub-mutant.log`), fichier
  rétabli, relancer ce contrôle avant retrait.
- Avant capture décodage (107 cas A, 31,82 s de durées cumulées au lot 66,
  hors coût parallèle) : faux natif et traceur Rust, six phases et 48 couches,
  vérifier les 24 variantes de rétention avant oracle, 16 options incorrectes,
  19 échantillons RSS, durée/silence/jointure, interruptions réelles et doubles
  signaux dans les groupes de processus, les refus et les rapports persistés.
  Garder les délais de production pour la terminaison, paralléliser les trois
  cas de 5 s via le lanceur de tests. Puis contrôle combiné et Clippy strict.
- `hub-restored.log` réussi après restauration (diff du fichier vide) ;
  les deux modules sont retirés, 73/108.
- `rust-73-engine.log` : 241 succès, 2 ignorés, échec de l'inventaire dans B
  (`scripts/check-e2e.sh: mlx 0 -> 1`), 1 328 succès, 126 ignorés, 401 sous-tests
  pytest. Le nom de la fonctionnalité Cargo correspond au motif de dépendance
  MLX autonome du scanner. Le contrôle porte uniquement sur les fichiers
  metallib ; nommer le groupe `metallib`, garder l'inventaire strict inchangé.
  Revalider B avec capture, sélection moteur et lanceur. `clippy-27.log` OK.
- `decode.log` : 11/13. Deux contrôles SIGTERM ont bien échoué et joint les
  processus comme demandé par l'oracle A, mais l'assertion supplémentaire
  sur la classe `InterruptedError` reçoit `AssertionError`. Afficher la cause
  et réexaminer la gestion du signal dans le sélecteur avant de conclure.
  Prochain lot : 40 cas de lecture de captures natives, hauteurs et identités,
  MMap, alias et corruption, puis DFlash2, 24 cas de parité, annulation pendant
  l'écriture et arrêt SIGTERM, CLI et vérification des groupes. Vérifier
  `captured_rows` par CrossHair et ajouter ces modules à la validation B.
- `decode-signals.log` : deux `target silence timeout` après SIGTERM. Le
  sélecteur Python 3.12 intercepte `InterruptedError` pendant l'attente de
  `kqueue` et renvoie une liste vide. Le test historique vérifiait seulement
  l'échec et le nettoyage. Garder la couverture du sélecteur réel et placer
  le SIGTERM vérifiant l'exception entre deux attentes par rendez-vous borné
  (2 s) après attachement. Ne pas modifier le contrôleur archivé ; le risque
  de signal absorbé en attente reste présent. `captured-crosshair.log` :
  trois postconditions de `captured_rows` confirmées par recherche symbolique.
- `decode-2.log` : 13/13, 5,86 s, sorties attendues pour les quatre signaux.
  `capture-dflash.log` 5/5, mais `clippy-28.log` a décelé un masquage du
  double `dflash` par le nouveau. Réserver `dflash_check` à ce dernier et
  revalider tous les tests spéculatifs avant retrait. 75/108 sans DFlash2.
  `kani-all-5.log` : 4 harnais, 0 échec sur 230 obligations dont une
  inatteignable dans le formatage de panique décrit ci-dessus, 12 couvertures.
- Avant benchmark Flash : 77 cas A, conserver toutes les fautes de flux,
  MTP, DFlash, contrôle de comparaison, environnement de cache et commandes
  CLI, horloges de 0,2/0,5 s et contrôles sur processus, threads et rapports.
  Évaluer ensuite B à chaud deux fois avec les modules portés et vérifier
  les résultats restants par rapport à A.
- `speculative-76.log` : 36/36 avec les deux moteurs de test distincts ;
  `clippy-29.log` toutes fonctionnalités OK. 76/108.
- `flash-bench.log` : 6/6, `clippy-30.log` OK ; 77/108. B : lancement
  incrémental moteur inclus, puis les deux contrôles à chaud prévus sans
  compilation concurrente. Avant modes et superviseur Flash : 45 et 44 cas,
  matrice aller/retour, parité, interruption, source et environnement, limites
  de swap, échecs de surveillance et vérification de jointure des processus.
- `rust-77-incremental.log` : 265 succès Rust, 2 ignorés, 1 échec
  `double_interrupt` (silence, pas de `KeyboardInterrupt`) ; 1 080 succès,
  126 ignorés, 401 sous-tests pytest. Inventaire OK. Aucun passage à chaud
  lancé. Le lanceur non interactif peut hériter de SIGINT ignoré ; imposer
  au seul contrôleur `int_int` le gestionnaire Python interactif et répéter
  le test avec SIGINT ignoré dans le parent, puis la série complète.
- Empreintes du lot 77 en échec : `fixture`
  `74ad0cbf740eea47377f291afe0d9aa41bdf681d85112ef9984c6c91040f851a`,
  tests `cdb5edde3db2c3f1bd4d389b33796b1fce7c7b35564fe55869f9b788c3c22542`.
  `modes-79.log` 9/9 dont le double SIGINT sous `trap '' INT`,
  `clippy-31.log` OK. 79/108. Série B moteur activé après cette correction.
  Prochain lot : analyse native AR, XML et références, horloges, octets,
  piles absentes et sorties d'erreur ; mémoire au repos et réglages avec
  les réponses simulées, oracles des compteurs et cas silencieux.
- `rust-79-{incremental,warm1,warm2}.log` : 25,85 s puis 20,23 et 20,36 s
  réelles à chaud, 274 succès Rust, 2 ignorés ; pytest 991 succès, 126
  ignorés, 401 sous-tests. Les 1 112 identifiants `tests/test_*` restants
  et leurs résultats correspondent à `rust-0A.log` sur les trois passages.
  SHA-256 `fixture` `c6ce146a78d2f483749ceaaeed95c86b5e15b5e9ab75f4debd500775259febaa`,
  tests `962495c875af207e33695ce7ec31d42fa4ad9a77485009ac82befa50e774748e`.
  Rust détermine désormais le temps global, pas de gain établi depuis le lot 62.
  `idle-80.log` : 3/3, dont SIGUSR1, silence borné et rapports partiels.
  Suite : les deux modules small-M (dépendance croisée), conserver le
  délai de 3 s, huit processus en succès, inventaire de 80 lignes,
  interruptions, parité bit à bit, variantes de réutilisation et contrôles
  de formes. Inclure Ling si le modèle est présent, sinon ignorer explicitement.
  Revalider B avec le moteur, le format, Clippy, Kani et les outils Python.
- `ar-81.log` 2/2 (six CLI et dix fichiers XML) ; 81/108. Réutiliser
  l'oracle Mul1 Flash pour les 65 536 entrées small-M et vérifier sous Kani
  la somme des octets après multiplication modulo 2³² sur tout `u16`.
  Le répertoire Ling manque dans A et B. Tester le chemin du parseur avec
  une configuration jetable, conserver la sélection locale conditionnelle.
- `kani-mul1.log` : 0/69 en échec, 2/2 couvertures pour les 16 bits de
  l'entrée ; ni l'arrondi FP16 ni Metal ne sont prouvés. Vérifier le contrat
  `benchmark_smallm.layout` avec CrossHair, délai de 30 s par condition.
- `kani-all-6.log` 5/5, 0 échec sur 299 obligations (une inatteignable
  dans `core`), 14/14 couvertures. `smallm-crosshair.log` : postcondition
  non confirmée. `smallm-83.log` : erreur E0277 à la compilation de
  l'oracle des mesures, `Value` ne satisfait pas `Copy` ; répéter les
  couples de scalaires avant sérialisation, relancer les sélections.
- `smallm-83b.log` : 16/16 (dont 121 cas A regroupés et l'oracle Flash).
  `ling-fixture.log` 2/2 avec config temporaire dans B et lanceur ; le vrai
  modèle n'est pas installé. `clippy-32.log` : utiliser `as_chunks::<2>`
  pour les mots du tableau, revalider. 84/108.
  Prochain lot : 92 cas ColdReady, 139 profil Flash ; construire les
  événements en Rust, réutiliser les données historiques d5a776e5, valider
  les 48 couches, 16 pas, erreurs des décomptes, export CSV, plages,
  horaires et chevauchements, budgets et compteurs. Rejouer CrossHair sur
  `tests/cold_legacy_contracts.py` (contrats de la CI, 20 s par condition).
- `rust-84.log` : 290 réussis / 3 ignorés, pytest 813 réussis / 125 ignorés,
  401 sous-tests. SHA-256 `fixture` `ce4ba93a6ee3bd2b3daac9d551fbdb4c250c8a05a6d1779cdfb1d08d7534d79c`,
  tests `7f705d7f5dffef8e11129892fe64a2188e915eb2721b6578adc9fe34a3b7e79d`.
  `cold-crosshair.log` : deux postconditions confirmées ; `cold.log` 6/6
  incluant l'export et les résumés Flash. 85/108.
- TEST-RUST-PAR-86 : les attentes longues avec libtest (10 cœurs) déterminent
  désormais le temps total. B, version 86, après validation incrémentale et
  sans compilation concurrente, comparer les commandes combinées comme au
  lot 79 avec moteur et `/usr/bin/time -p`, `RUST_TEST_THREADS=10` (A),
  16 (B) et 20 (C) en ABCCBA. Garder les délais et l'isolation, contrôler
  les mêmes résultats, les temps de lancement et toute instabilité ; conserver
  la possibilité de sérialiser, respecter un réglage utilisateur explicite.
- `profile-86.log` 20/20 y compris le moniteur partagé, `clippy-33.log` OK,
  86/108. Batterie 98 % au départ. Série `par-86-*.log` dans B, arrêter
  à la première erreur. En parallèle de la lecture des résultats, préparer
  les tests d'analyse GPU Instruments : identifiants, jointures, références,
  intervalles exhaustifs et pseudo-aléatoires, erreurs, publication atomique.
  Garder les obligations CrossHair sur le Python réel et réviser leurs chemins
  dans la CI ; pas d'activité GPU.
- `par-86-{0-10,1-10,2-16}.log` : 30,41 s incrémental, 22,14 s à chaud
  à 10 (307/3 ignorés, 582/125 ignorés et 401 sous-tests pytest) ; à
  16, 306/3 ignorés, échec `slotstream::supervised`, arrêt de la série.
  `fixture` identique au lot 84, tests `9dd9ff9d817444d86fab077bfc81806044a94b32d9d17c4819aa42b24d4d6aba`.
  Le conflit en cours d'exécution interrompt un `touch` déjà en train de
  sortir : `killpg` renvoie EPERM tandis que `poll()` voit le fils actif.
  Réserver `touch` au refus avant lancement ; utiliser `sleep 30` pour le
  conflit en cours avec vérification de SIGTERM, garder les courses simulées
  et l'erreur de permission réelle dans `termination`. Le superviseur archivé
  reste inchangé. Reprendre ABCCBA sous `par-87` après la validation ciblée.
  `metal-87.log` : 4/4 dont 784 paires exhaustives et 500 listes déterministes.
- `slot-87.log` 8/8. `metal-crosshair.log` : ordre des noms sur 4×4 et
  union de deux intervalles confirmés par recherche symbolique ; les deux
  postconditions Unicode (longueur ≤128) non confirmées. 87/108. Suite :
  profils AR natifs sur processus jetables, contrôler les formats de flux,
  métadonnées et délais, le groupe réellement ciblé, sondes de processus
  et traitement des interruptions. Conserver les délais de nettoyage.
- `par-87-0-10.log` : 28,17 s incrémental, 311/3 ignorés, 533/125 ignorés,
  401 sous-tests. `par-87-1-10.log` : échec du pytest historique sur le
  PGID recyclé, 532 succès ; 311 Rust OK, série interrompue.
  `fixture` inchangé depuis 84, tests `68dbc85e5c0ee49425b5fe759fa1c8e841290b0f333a9fb10763436d75c391f3`.
  Le processus simulé persiste pendant les 50 ms : entre la condition de
  boucle et `snapshot()` le délai peut expirer. Utiliser une horloge
  déterministe pour les seuls doubles de `cleanup`, contrôler en plus
  l'expiration entre deux lectures ; garder les horloges réelles pour
  processus et signaux. Reprendre ABCCBA sur 88 après validation ciblée.
- `ar-88.log` : 7/8, processus détaché disparu mais erreur d'index dans
  l'assertion du message. `clippy-34.log` : le faux enregistreur doit
  quitter avant sa cible pour reproduire le cas détaché ; borner à 30 s,
  garder vérification de disparition du PID, témoin et secours par identité,
  annoter ce seul `spawn` par `expect` et retester.
- `ar-88b.log` : 8/8, `clippy-35.log` OK. 88/108. B `par-88` :
  protocole ci-dessus. Prochain groupe : inventorier les workflows, versions
  des actions, filtres, sources CBMC, contrôles Swift et fichiers lus par
  Rust ; conserver le décodage YAML avec PyYAML déjà requis, assertions
  et génération en Rust. Tester la sélection Linux sur copie et les
  mutations des filtres, puis réexécuter le contrôle des outils Python.
- `par-88-{0-10,1-10,2-16,3-20}.log` : 28,47 s incrémental,
  21,65 et 20,69 s à chaud (319/3 ignorés, 503/125 ignorés et 343
  sous-tests). Premier 20 threads 20,69 s, 316 succès, 3 échecs Qwen,
  arrêt. `fixture` `4cc13d86e7a1ebf93f0824dab8f758eab2fdb40108afa2ac153ae7e6a830aeb2`,
  tests `d54947870e203060af904d49b3b3fe05df14b438706186d867132fcd96756bd6`.
  Performance non concluante ; ne pas changer le défaut. `bench_balance`
  signale `trailing output`, `sampling` et `reverse` s'arrêtent un bras
  trop tôt sans motif enregistré dans la sortie du test. La lecture
  non bloquante après wait peut retourner None si EOF tarde ; le double
  ne produit aucune ligne à l'arrêt sauf dans `tail`. TEST-RUST-EOF-89 :
  fermer explicitement le flux du double après flush avant la sortie,
  améliorer le diagnostic et vérifier à 20 threads les 42 scénarios
  dont `tail`, puis la suite au réglage habituel, sans toucher à la CLI.
  `workflows-89.log` 4/4. Valider aussi sur B la détection d'un filtre
  absent. TEST-RUST-KANI-90 : migrer les deux modules Kani en lots
  (inventaire, manifeste, partitionnement, parsing, CLI, ordonnanceur).
  Conserver les 221 ajouts nommés du test initial comme données figées,
  vérifier les suppressions individuelles, les cas CLI sur Linux avec
  prlimit et isoler les appels cargo. Vérifier `shard_for` par CrossHair
  et l'oracle des partitions par Kani. Aucun benchmark de proveur.
- `qwen-89.log` 44/44 sur la sélection `qwen::` à 20 threads ;
  `mutate-89.log` 3/4 sans `tests/*.rs`, puis 4/4 après restauration.
  89/108. `shards-crosshair.log` : postcondition non confirmée (20 s).
  Tester les parcours Linux aussi sur macOS avec un substitut qui vérifie
  les arguments de prlimit et passe la commande au double Cargo Rust ;
  l'application de la vraie limite d'espace reste spécifique à Linux.
- `manifest-90.log` 12/13 : les budgets du double sont des entiers 7 et
  5, attendus par erreur sous forme flottante. `kani-partition.log` :
  `cargo kani --manifest-path tests/rust/Cargo.toml --lib --harness
  partition_bounds` interrompu au solveur à 100 s (total u16, indice et
  nombre de parts u8), non vérifié. Réessayer à 360 s avec le même
  domaine et compléter par les contrôles d'intégration.
- `clippy-36.log` : `chunks_exact_to_as_chunks` sur les groupes de cinq,
  corriger et vérifier l'absence de reste. TEST-RUST-CAL-93 : migrer
  les deux suites de calibration LFM25/EXL3, matrices 72 panneaux,
  sélection/erreurs, 4 864 clés, Hessiennes 3×3 contre produits externes
  f64 (tolérance 2e-6 relative et absolue), 250 lignes de 2 048 entiers,
  audit de conversion et hooks. Torch 2.10.0 CPU hors ligne, aucune
  opération distante. Rejouer les trois contrats de cartes d'experts
  de la CI via CrossHair, 20 s par condition. Regrouper les imports Torch.
- `manifest-91.log` 20/20 (`-- kani_ci:: workflows:: --include-ignored
  --skip address_space`), dont CLI et gestion de SIGTERM avec substitut
  prlimit macOS. 91/108. Le test supplémentaire de RLIMIT_AS reste
  obligatoire sous Linux dans check.yml et non exécuté ici (pas de
  prlimit ni conteneur). `check-python-tools.sh` garde les archives ;
  les contrôles Kani et workflows passent dans le groupe Cargo Linux.
- `linux-groups-91.log` sur B macOS : 20 succès, 6 ignorés Linux ;
  `python-tools-91.log` réussi. `kani-partition2.log` : même domaine,
  succès, 3/3 couvertures. `cal-crosshair.log` : trois postconditions
  non confirmées. Conserver les tests exhaustifs des clés.
- `cal-93.log` 6/6 `--features torch lfm25::calibration::` (0,90 s hors
  compilation) ; `clippy-37.log` toutes fonctionnalités réussi. 93/108.
  `python-tools-91.log` 113 pytest archivés, Kani 0/56 échecs au
  deuxième passage ciblé. Revalider B avec moteur, sans campagne de
  chronométrage additionnelle, après retrait des deux modules.
- TEST-RUST-FLASH-94 : regrouper les sept cas physiques de budget Flash
  dans un seul test Rust explicite quand les deux variables sont définies,
  hors concurrence avec le reste. Conserver 30/75/180 s, SIGUSR1 et les
  huit sondes. Vérifier le protocole et les refus sur un moteur jetable,
  dont une mutation de la comptabilité ; GPU non mesuré.
- `combined-93.log` B : 338 succès, 11 ignorés Rust, 442 succès,
  22 ignorés, 343 sous-tests pytest. `fixture` SHA-256
  `9c47e8914c6e32aab49c8566634dfbdcc8909c263ef0838bfb6105b7f8c97883`,
  tests `c66b1e64ec79bb90c2ba65c2b3d6baed89ee23db27925eeb68b352a63981c1e9`.
- `flash-94.log` 2/2 (double de moteur et lanceur), `clippy-38.log` OK,
  zsh -n OK. 94/108, validation physique en attente du checkpoint et du
  moteur explicitement configurés. Performance PAR-86 non concluante,
  défaut inchangé. Pas de nouvelle série chronométrée.
- TEST-RUST-DRAFT-95 : migrer `experimental-draft-head` en un lot,
  oracle Scalaire Rust, 8 débits × 3 livres × deux signes, rotations
  Hadamard explicites (5e-5 relatif, 2e-5 absolu), MLX CPU,
  transactions d'export et d'élagage. Reprendre Mul1 vérifié au lot 84 ;
  vérifier l'adressage des 256 éléments par Kani. Comparer les artefacts
  à la quantification indépendante et tester les échecs de publication.
- `tile-95.log` 0/44 échecs, 2/2 couvertures sur u8 (position et
  reconstruction dans la tuile 16×16). `draft-95.log` 4/4 dont MLX CPU,
  `clippy-39.log` OK ; 95/108. TEST-RUST-Q4-96 : migrer la comparaison
  du bridge Q4 avec la même frontière simulée, garder contrôle des
  options CLI, intégrité des identifiants, compteurs, mesures et erreurs.
- `packed-96.log` 1/2 : assertion trop stricte sur le nom de la sous-classe
  `JSONDecodeError` ; rétablir la capture `ValueError` d'origine.
  `clippy-40.log` OK. Conserver uniquement les doubles tokenizer et Wire
  dans `tests/fixtures/q4_wire.py` ; les assertions sont dans Cargo.
- `packed-96b.log` 2/2 (49 scénarios de qualification et 13 de
  validation du flux), Ruff et format du double OK. 96/108. Vérifier
  la suite combinée sur B à ce point, sans chronométrage additionnel.
- TEST-RUST-LFM-97 : fenêtres historiques et mutations, capture Torch,
  restauration des 38 biais à l'octet, vrai petit LFM Transformers
  BF16 sur CPU (atol 0,01, rtol 0,02), hooks et worker Modal local,
  sans accès réseau. Valider les sélections CPU et optionnelles groupées.
- `combined-96.log` 345 réussis/12 ignorés Rust, 399 réussis/15 ignorés
  et 286 sous-tests pytest. `fixture` SHA-256
  `afa3990d8703c3a989d0f8fc693fd1281ad41e5a775c89fd784b30e6f93b8388`,
  tests `b051789767da102e81c508a2e8be00f0c96378b6af48bc2bfb9d535f1778d4f4`.
- `reference-97.log` réussi avec `--features transformers`,
  `ref-crosshair.log` 2 postconditions confirmées, Clippy 41 OK. 97/108.
  TEST-RUST-ROUTER-98 : préserver les doubles des enfants Modal locaux
  et les cas de réutilisation, échec et publication. Lancer les contrôles
  de lot en arrière-plan, sans GPU ni accès distant.
- `reference-97.log` 4/4 ; `router-98.log` 3/3. 98/108. Suite du lot
  routeur : métriques complètes indépendantes f64 à 2e-13, sélection,
  preuves tronquées et CLI atomique, cas de validation et finaux ;
  relancer les contrats CrossHair de la CI et le lot en arrière-plan.
- `score-99.log` 6/6 ; `router-crosshair.log` quatre conditions confirmées
  par recherche symbolique. 99/108. TEST-RUST-FIT-100 : rassembler en
  deux imports Torch les équations normales et exports physiques, comparer
  aux moindres carrés augmentés (1e-11 relatif et absolu), garder la
  corruption après écriture, les interruptions et les contrôles d'identité.
  CrossHair sur les gardes de seuil, Kani sur le classement des scores
  finis avec ex æquo ; validation du lot routeur avec --features torch.
- `fit-kani.log` : 0/176 échecs (1 chemin de formatage de panique
  inatteignable), deux couvertures, 4 scores f64 finis, deux indices
  distincts ordonnés, unwind 5. `fit-crosshair.log` : quatre conditions
  confirmées. `fit-100.log` 8/9 : le rapport de shards est un dictionnaire,
  correction de l'assertion et des deux diagnostics de `clippy-42.log`
  (itération QR et type des entrées). Relancer le groupe.
- TEST-RUST-CAPTURE-101 : grouper les scénarios CPU Torch du capteur
  (doubles de modèles et chargeur existants) ; vérifier copies, contrats
  de formes et hooks, caches, transitions, sorties et erreurs depuis Rust.
  Garder les délais et l'absence de charge GPU/réseau, vérifier les bornes
  `cache_capacity` via CrossHair et les valeurs des pages dans Cargo.
- `fit-100b.log` 9/9, dont les 20 scénarios d'export. 100/108.
  `capture-crosshair.log` : deux postconditions confirmées. Ruff :
  ordre d'import et format du retour du double corrigés.
- `capture-101a.log` 2/2 (CLI, hooks). Étendre à toutes les phases,
  aux contrôles de référence et au décodage, avec empreintes indépendantes.
- `capture-101b.log` 4/4 (ajout pages, sorties et chargement). TEST-RUST-
  SETTINGS-102 : vérifier les quatre profils × deux graines (12 fenêtres,
  29 projections), les refus, le KL fermé (1e-14, décalage 1e-12), la
  restauration d'allocations Torch et les doubles de conversion avec Modal
  local. Relancer les deux recherches CrossHair de la CI et le lot LFM
  optionnel. Valider ensuite ensemble moteur, inventaire et sélections CI
  sur la copie isolée B, sans série de chronométrage.
- `capture-101c.log` 15/15 avec `--features transformers`, y compris
  les contrôles passifs et les restaurations après exception. Clippy 43
  toutes fonctionnalités réussi. 101/108. Surveiller le délai de 15 s
  du lot des captures en présence des autres tests Torch.
- `settings-crosshair.log` vide : limite externe de 110 s atteinte,
  propriétés non vérifiées. Séparer les deux recherches pour identifier
  les conditions confirmées avant expiration (20 s par condition, plafond
  180 s par processus, sortie non tamponnée).
- TEST-RUST-TUNING-104 : migrer ensemble les deux modules de diagnostic
  de cache en conservant la source historique, les contrôles sans réseau
  Modal, les refus d'entrées, l'ordre des enfants et les rapports d'échec.
  Oracle Rust pour le format EX3ATUNE, contrôle des bornes et des clés ;
  regrouper avec les validations de SETTINGS-102.
- `settings-102.log` et `clippy-44.log` : erreur de macro JSON avant
  les tests. Sortir l'indexation du tableau de la macro et relancer.
- `settings-102b.log` 42/43, sortie informative du convertisseur dans
  les lignes JSON ; isoler stdout pendant l'appel, garder les verdicts
  et réessayer. Clippy 45 OK ; `settings-args.log` 2 conditions confirmées,
  `settings-proj.log` 4 non confirmées par CrossHair.
- `tuning-104.log` 10/10 avec `--features transformers -- lfm25::settings::
  lfm25::tuning::`, `clippy-46.log` OK. 104/108. Relancer dans B les
  régressions moteur avec les modules migrés retirés et les contrats
  `cold_stage` et `cache_name` sous CrossHair, 20 s par condition.
- `tuning-crosshair.log` : 4 conditions confirmées. TEST-RUST-ROUTES-105 :
  réutiliser la vérification hors réseau du SDK pour l'image de récupération,
  garder les doubles de modules et de chargement, les contrôles de rejeu,
  les positions (1 à 24 et bornes invalides, CrossHair) et les trois dtypes
  sur le vocabulaire complet CPU. Vérifier les erreurs et la préservation
  du préfixe du cache, puis relancer le groupe LFM avec Transformers.
- `combined-104.log` B moteur : 364 réussis/22 ignorés Rust, 198 réussis,
  1 ignoré/286 sous-tests pytest. `fixture` SHA-256
  `71bb0e4a253fb4a6b0c7c898dd961ca0b750f100d8fc2df552f810af570c5e97`,
  tests `75d7775bf1e7850dab108bcca82f0ced22b01eccac51278d29bea7119bd718ef`.
  `routes-crosshair.log` : deux postconditions confirmées.
- TEST-RUST-IMAGE-106 : migrer les 27 cas Image21 en gardant la matrice
  complète matériel × taille × variante × mémoire et le double MLX/MFlux,
  les 224 projections, le préprocesseur `cc` (10 s), les échecs de
  décodage et la restauration des limites. Comparer les appels à l'oracle
  Rust ; aucune image réelle, aucun GPU. Kani sur les deux fenêtres de
  limitation (résolutions autorisées, profils matériels symboliques).
- `routes-105.log` 53/54, Clippy 47 OK. Comme pour Q4, JSONDecodeError
  est un ValueError. Normaliser uniquement la sous-classe à la frontière
  de récupération, puis vérifier la sélection entière.
- `routes-105b.log` 54/54 avec Transformers. 105/108. `image-kani.log`
  aucune des 4 obligations en échec, 3/3 couvertures. Renommer la variable
  réservée `gen` signalée par rustfmt avant le lancement.
- TEST-RUST-STUDIO-107 : remplacer aussi le convertisseur factice par
  un processus Rust. Conserver les tests de terminaison SIGTERM à 20 s,
  le timeout enfant à 1 s, les requêtes invalides et le contrôle de place
  à l'octet pour Flash et Inkling. Exercices sur arborescences temporaires
  sans téléchargement ; contrôler les appels du lanceur et les rapports
  persistés. CrossHair sur les prédicats du script avec les paramètres CI.
- `image-106.log` 5/6 : les clés du dictionnaire JSON triées par serde
  modifiaient l'ordre du manifeste synthétique. Rétablir l'ordre du modèle
  dans la fixture, sans relâcher la comparaison des 224 appels. Clippy 48 OK.
- `image-106b.log` 6/6, 106/108. `studio-ink.log`, `studio-flash.log` :
  7 conditions confirmées par recherche symbolique. Journaux récupérés
  après redémarrage, pas de répétition.
- `studio-107.log` 7/8, Clippy 49 OK : macOS résout `/var` en
  `/private/var`. Initialiser les dossiers de test avec leur chemin
  canonique, comme `tmp_path`, puis relancer le groupe Studio.
- TEST-RUST-DRAFTS-108 : porter les équations BF16, le sélecteur, les
  captures, les fichiers de poids, erreurs CLI, rapports et mutations de
  chaîne native du dernier module. Vérifier la parité CPU sur les deux
  familles, Kani sur l'arrondi des bits finis. Conserver une copie à
  l'identique pour les seuls superviseurs (chemin historique dans leur
  copie jetable, AST et ≥24 succès pytest), sans modifier les archives.
  Vérifier la sélection du lanceur, des workflows et l'ensemble dans B
  avec moteur après les retraits. Pas de benchmark.
- `studio-107b.log` 7/8 : une exclusion sans correspondance est signalée
  dans un job déjà ouvert (`convert`, ligne 1132). Distinguer par leur nom
  les échecs avant et après `jobs.mkdir` ; exiger aussi le diagnostic de
  chaque échec Flash. Relancer avec la sélection conversion de la CI.
  Première redirection Kani erronée (`../../../build`, aucun lancement) ;
  corriger le chemin depuis `tests/rust`.
- `draft-kani.log` : Kani 0.68, CBMC 6.11, 0/54 échecs et 3/3
  couvertures sur tous les motifs u32 pour l'oracle Rust (signe, arrondi
  à distance minimale, parité, idempotence, refus hors domaine).
  `studio-107c.log` : second filtre refusé par Cargo, aucun test lancé ;
  passer les deux filtres après `--` dans `studio-107d.log`.
- `studio-107d.log` 14/14 (8 Studio + 6 conversion, `HF_HUB_OFFLINE=1`,
  `PYTHONPATH` torch210:tests:scripts:benchmarks). 107/108. Sélection
  unique de ces deux groupes dans `quantization.yml`.
- `drafts-108.log` : 8/8. `clippy-50.log` demande `as_chunks::<4>()`
  après le contrôle de longueur. Rejouer avec le lanceur, incluant la
  présence/absence de tests locaux hors Git et la propagation de l'erreur
  de collecte 5. Conserver le module historique sous
  `tests/fixtures/archived_flash_drafts.py` hors collecte active. Valider
  la copie à l'identique, la suite B et les gardes archivées. 108/108.
- `drafts-108b.log` 9/9 dont les huit combinaisons de lancement ;
  `clippy-51.log` toutes fonctionnalités, rustfmt, `zsh -n`, `git diff
  --check` et format Ruff des fixtures OK. `cmp` identique au blob de
  départ, SHA-256 `c083cec0797fe76ae0db62d609af082884ed1fbd07dc4b34d26ff56baa4f2487`.
  Les sept modules `test_*.py` locaux non suivis sont exclus de B et
  restent détectés dans la copie principale.
- `combined-108.log` : B `scripts/check-e2e.sh --regression-only`, venv,
  `MLXL3_SKIP_METAL_CHECK=1`, `MLXL3_TEST_MLX_ENGINE` absolu vers
  `build/rust-runtime/mlxl3` (`88fa92121f3c94d9dd94365da9f075b9975a0f4a384454d7676178cd03c6ae56`).
  390 succès, 24 ignorés (16 Torch, 6 Linux, Ling et Flash physique).
  `sources-108.sha256` : 88/88 fichiers de crate identiques dans B.
  SHA-256 `fixture` `004078f2917d9a8c7158fde99ac774780943696b600c4e6e2e8d42e028a3b4c4`,
  tests `cef5a002e1ee635f0436833469ec52b66974a1be7df4281bcd00af859e39b9ed`.
  `python-tools-108.log` dans B : 113 pytest archivés, 379 fichiers MLX,
  gardes réussies dont trois exécutions des 76 tests historiques Flash.
- Contrôle final de l'alias `--pytest-only` dans B : même environnement,
  ajouter `build/tests-speed2/torch210` au `PYTHONPATH` (Torch 2.10.0,
  Transformers 5.16.1). Vérifier que les 16 cas optionnels ignorés lors
  de `combined-108` sont détectés et passent aussi avec les autres groupes
  et le moteur, aux mêmes délais et sans changement de parallélisme.
- `kani-all-108.log` : répétition de `cargo kani --lib` interrompue au
  plafond de 180 s sur `partition_bounds` ; les cinq premiers harnais ont
  0/299 échecs (une branche de formatage de panique inatteignable),
  14/14 couvertures. Le harnais de partition inchangé avait terminé en
  173,83 s dans `kani-partition2.log` (plafond 360 s). Les quatre suivants
  n'ont pas été atteints dans la répétition ; résultats ciblés antérieurs
  dans `tile-95.log`, `fit-kani.log`, `image-kani.log` et `draft-kani.log`.
  Pas de succès global revendiqué, aucun processus Kani/CBMC restant.
  `fixtures-108.sha256` : 12/12 fichiers identiques dans B.
- `combined-108-torch.log` : 406 réussis, 0 échec, 8 ignorés, 0 filtré.
  Les 54 tests LFM25 passent, dont les 16 optionnels. SHA-256 `fixture`
  `a81841e817011bc8c9baa97d32d0423f0445b482ae82ff46bf33f22adfccf9a9`,
  tests `7f9826c4fc5fdbc3ffedef6301dfa26c89711459b8b767ccfd3b8b8b5014c1f5`.
  Les six cas Linux, le modèle Ling local et le budget Flash sur matériel
  physique restent ignorés ici. Contrôles de sélection CI locaux uniquement.

### Décision

Conserver localement les tests Cargo des 108 modules pytest initialement
suivis. Les groupes Rust rassemblent plusieurs cas ; leur nombre ne se
compare pas directement au nombre de tests paramétrés. Python reste requis
pour les appels aux outils de production, les doubles de bibliothèques et
les contrôles historiques. Les harnais matériels autonomes restent séparés.
Les modifications locales préexistantes, dont celles qui font échouer
l'inventaire dans le checkout principal, sont exclues des validations B.
Pas de nouvelle mesure comparative pour le lot complet ; le résultat ABBA
du lot de 22 modules ne s'extrapole pas. Pas de publication ni de changement
de l'application installée.

### Intégration de la PR — 2026-12-21

- TESTS-RUST-PR-108 : depuis `combined-108-torch`, `main` a avancé de
  `433b40d5` à `f1a92484a2e0ce6cc77a83492f68c8287406a65f`. Reporter
  les huit nouvelles obligations Nano de `tests/test_kani_ci.py` dans
  les données figées Rust et vérifier la détection de chaque retrait.
  Résoudre le conflit de suppression dans B uniquement. Vérifier le diff
  du registre MLX et la suite avec moteur + Torch sur la base actualisée,
  les contrôles d'outils, le format et Clippy strict. Relancer la suite
  Kani de la crate avec un plafond de 480 s pour couvrir `partition_bounds`
  après le timeout de 180 s (`kani-all-108.log`). Aucun benchmark.
- Contrôle AST de la version Python sur `f1a92484` : 229/229 noms
  identiques à `kani-added-f1a92484.txt`. Premier `--exact` avant `--`
  refusé par Cargo ; `--test regression -- --exact kani_ci::obligations`
  1/1 réussi, rustfmt et Clippy strict toutes fonctionnalités OK. Diff du
  registre MLX limité aux trois compteurs de `scripts/build-engine.sh`.
