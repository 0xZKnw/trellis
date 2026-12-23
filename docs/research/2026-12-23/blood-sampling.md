# Blood, échantillonnage et Agent — 2026-12-23

## BLOOD-SAMPLE-01 — validé sur le DMG 3.0.9

**Question.** Conserver les tirages de la cible Blood en vérifiant plusieurs
propositions par bloc, puis permettre à Pi de traiter les appels d'outils.

### Avant l'essai

- Antécédents : AGENT-DF2-308-Q5/TOOLS, Blood round 6 (greedy seul).
  Sur 662983e7 avec portage Agent local, le serveur impose MLX. Profil du
  tour Agent : 7 570 jetons traités, aucun réutilisé, 3,41 s de préfill,
  7,53 s de décodage, 68,5 tok/s. Ce tour ne sert pas de témoin apparié.
- M5, batterie au départ, 5 bpw EXL3 v2, draft LFM3 DFlash2. Référence
  Blood locale d8c65b11 (application signée d3b39f82), cible seule, puis
  candidat sans/avec draft. Hypothèse : classer les logits pénalisés sur
  Metal pour chaque ligne ; tirer dans l'ordre et arrêter au premier écart
  avec le draft sans consommer d'aléa sur le suffixe rejeté. Largeur 3
  initiale, bornes 1 et 6. Plafond de 4 sorties/bloc à largeur 3 ; les
  179 tok/s greedy à contexte court ne constituent pas une cible garantie.
- D'abord bridge : contrôler témoin sans propositions à T=0,2/k=80/
  répétition 1,05, puis parité à graine fixe sur plusieurs invites et
  réglages, compteurs, arrêts, limites, cache, vérification numérique
  des scores et états utilisés. Tolérance : égalité des jetons sur les
  cas de référence ; comparer séparément les différences de calcul en lot.
  Qualifier Pi empaqueté avec ses outils réels sur données jetables, y
  compris reprise après un outil, activation/désactivation et 8 bpw MLX.
- Pilote après contrôle : un échauffement exclu, quatre paires alternées
  cible seule/draft à largeur 3 sur 96 jetons de code et texte, seed 411,
  mêmes options, même modèle, sans compilation ni autre génération.
  Relever TTFT, préfill, débit de décodage, durée totale, compteurs,
  dispersion et alimentation. Conserver les échecs et séparer les résultats
  du bridge de ceux de Pi. Preuves locales sous `build/blood-sampling/`.
  Publication Desktop après qualification du paquet.

### Résultats — 2026-12-23

- Contrat Agent : `kani --harness agent_model_controls
  apps/MLXL3Rune/src/model_controls.rs`, 239 contrôles, 21 couvertures,
  aucun échec. La largeur fixe 1..6 (Blood) prime sur la préférence 1..15
  (MLX) sans modifier cette dernière. Les valeurs sont des i64 symboliques,
  avec capacités et demande booléennes. Ceci ne vérifie pas le processus
  enfant, le GPU ni les tirages. Trace `control-kani.log`.
- Reproduction sur `lfm3_blood` signé 3.0.8, `bridge --context-length
  4096 --dflash2 DIR --draft-width 3`, invite Fibonacci, seed 411, T=0,2,
  k=80, répétition 1,05, `dflash2:true` : 32 sorties, 0 bloc, 0 proposition,
  0 acceptation (`original.jsonl`). Le témoin ignore bien la demande. La
  commande `shutdown` envoyée après `complete` est inconnue du sidecar ;
  fermer l'entrée pour les contrôles suivants. Aucun débit retenu à froid.
- Rune après remontée des compteurs : `cargo test --release --locked`
  392 réussis, 37 ignorés (`rune-stats.log`), dont le contrôle du cumul
  des deux appels et du rejet en cas de chronologies désordonnées.
  Packaging : 4 tests réussis, empreinte du sidecar vérifiée en présence et
  absence. Kani `desktop_compatibility` : 68 contrôles, 3 couvertures,
  sans preuve de la lecture des fichiers ni du calcul des empreintes.
- Première régression `tests/rust` avec le Python 3.9 système : 153 réussis,
  235 échecs (notamment absence de tomllib, numpy, yaml), 26 ignorés.
  Reprendre avec `MLXL3_TEST_PYTHON` pointant sur le venv 3.12 du projet.
- Deuxième passage : 383 réussis, 5 échecs (inventaires environnement,
  MLX et Windows, liste des preuves et coûts de planification), 26 ignorés.
  Clippy sans MLX (`chat`) a signalé deux auxiliaires compilés sans
  appelant dans les tests CPU. Restreindre leur compilation à MLX ou Kani,
  contrôler les inventaires et refaire ces vérifications.
- Clippy strict `--no-default-features --features chat --all-targets`
  réussi après correction. Harnais `df14_pair` et `ar11_commit_rng` :
  respectivement 91 et 105 contrôles, 3 couvertures chacun, aucun échec
  (`cfg-kani.log`). L'enregistrement de la variable privée Agent doit
  aussi inclure le proxy.
- Oracle numérique avant le pilote : sur une copie instrumentée, inspecter
  les 128 000 scores bruts finis pour chaque étape engagée d'un court
  préfixe commun. Critère de contrôle avant mesure : maximum absolu ≤ 0,1,
  RMS ≤ 0,02 et décisions identiques sur ce préfixe. L'état après rejet
  est observé par les logits suivants ; ce contrôle n'établit pas l'égalité
  de chaque élément du cache. Les tests de rang Metal doivent aussi passer
  contre leur référence CPU, y compris les pénalités sur les doublons.
- Candidat `b964542a5b52ab3517c797b177d1b96da83b729346f74514320b687a21eb77de`,
  Blood 0.0.19 : 18 tests hôte, `check .` et `lint .` réussis. Vérification
  directe `qualify.py --mode check` : 30 comparaisons de texte et compteurs
  réussies, dont 22 à largeur 3, 4 à largeur 1 et 4 à largeur 6 ; réutilisation
  de 35 jetons, arrêts chaîne/liste, budgets courts (`check1.log`).
  Compléter avec k=0 et 129, et tester les sept lignes à 128 000 scores
  contre tri CPU, k=80, répétition 1,05, présence 0,25 (tolérance de score
  1e-5 × (1 + |référence|), identifiants exacts).
- `blood test sampling_metal --release` : 15/15, dont les sept lignes
  traitées dans un seul encodeur (`metal-test.log`). Sur la même invite
  Fibonacci que le témoin, k=0, 129 et 80 : texte identique avec et sans
  draft, 32 jetons, 54 propositions, 12 acceptations par cas ; à k=80
  texte identique au binaire initial (`full-logits.jsonl`). Les dix tests
  du banc, dont les cas d'échec, passent. CrossHair et Nagini absents.
  Inventaire Windows revu : filtre LFM3 du Mac hors périmètre du port
  Windows ; `inventory::windows_ports` passe. Onze tests `kani_ci::`
  passent, six ignorés ; les 26 nouvelles obligations sont enregistrées
  séparément de la liste de référence. Clippy Rust des régressions réussi.
- Oracle `oracle/out/report.json`, 24 étapes, préfixe commun 73, 7 blocs,
  19 propositions, 16 acceptations : 128 000 scores finis par étape,
  maximum absolu et RMS nuls, y compris les deux reprises après rejet.
  Les deux sorties de 96 jetons du pilote sont identiques avec/sans draft
  (`pilot-validation.jsonl`).
- `qualify.py --mode bench` sur batterie (51 % avant essai), macOS 27.2,
  `b964542a` : médianes de décodage sur 4 paires après chauffe, code
  59,88 → 119,82 tok/s (plages 57,75–62,03 et 113,69–121,22 ; 60/103),
  texte 60,92 → 81,02 tok/s (60,14–64,07 et 79,28–82,26 ; 41/157).
  Parité des 16 sorties, pic RSS relevé 2 115,7 Mio (`pilot1.log`).
  Résultats sur ces deux invites courtes uniquement. Clippy MLX a relevé
  deux wrappers de tests et une comparaison de bornes à corriger. Contrôler
  aussi les graines u64 que le proxy peut transmettre au-delà de i64.
- Médianes cible → draft, code : TTFT 33,3 → 35,8 ms, préfill 1 691 →
  1 570 tok/s, durée 1,621 → 0,829 s ; texte : 32,9 → 35,3 ms,
  1 805 → 1 679 tok/s, 1,593 → 1,208 s (`bench-20261223T200057Z-80244`).
  Les graines > i64 échouaient au test avant correction ; `as_u64` et
  les tests de bornes portent la suite hôte à 19/19. Clippy MLX strict
  réussi et régression 388 réussis, 26 ignorés (`regression3.log`).
  Kani MLX/Chat sur `blood_fixed_width_capability_is_bounded`,
  `blood_dflash_activation_respects_sampling_support` et
  `blood_max_tokens_accepts_minus_one_or_positive` : 99 contrôles sans
  échec, 11/11 couvertures (`proxy-kani.log`), entrées symboliques Rust.
- Suite native `--release --features mlx,chat` : bibliothèque 1 011 réussis,
  602 ignorés ; binaire 131 réussis, deux échecs, 21 ignorés. Le template
  de test affiche les booléens Python `True/False`. Les compteurs absents
  ajoutaient deux champs nulls à la chronologie. Corriger l'attendu Jinja
  et ne transmettre que les paires de compteurs numériques cohérentes.
- Archive de construction initiale incomplète : Blood exige les lots de
  tests des manifestes (`metal/*_tests.blood` absent). Archive locale
  corrigée de 68 fichiers, sans cache ni modèles, `blood-309-complete.tar.gz`
  SHA-256 `7c06baee09d9b64fd12a33514981689a011e31c5091ec6ef398fcf06cec34ee3`.
  Recompilation hors cache `blood build lfm3.main --release`, binaire
  `41a6d06585d36558d9b6d1ffe060058ecb361b80e5135a3547fcba719d5c5924`.
  30/30 comparaisons du bridge réussies ; 9/9 supplémentaires aux largeurs
  2/4/5, k=0/129/80, graine u64 maximale, même texte avec/sans draft,
  32 sorties. CLI Blood : 0 et 7 refusés (`release-w*.jsonl`).
  Inventaires 5/5 et Clippy strict MLX après correction des compteurs.
- Reprise du binaire `--release --features mlx,chat` : 133 réussis,
  21 ignorés (`native-suite2.log`). Blood extrait de l'archive privée :
  `check .` et `lint .` terminés avec succès (conseils `unmarked_copy`
  des poignées Metal), 19/19 LFM3 et 15/15 sampling_metal. Contrôle HTTP
  préalable (`http_width.py`, moteur de contrôle et `41a6d065`) sur
  `u64::MAX` : 24 jetons identiques sans/avec/sans draft pour 1, 3 et 6 ;
  override d'environnement 9 ramené à 6 avec avertissement, largeurs
  HTTP incohérentes refusées par 400, chemin du draft non exposé.
  Préparer les artefacts depuis `8defdde5494e81ed124a896e4c17b4c6875cf9c8`.
- DMG monté, binaire signé `69edde75` : 30/30 comparaisons du bridge
  et contrôles HTTP réussis. Mesures `bench-20261223T202441Z-49612` :
  parité sur les 16 sorties, 70,34 → 134,04 tok/s code et 71,50 →
  88,60 texte, mais passage batterie → secteur au cours de l'essai.
  Résultats non retenus pour annoncer le gain. Refaire le même protocole
  une fois sur secteur stable, sans modification de l'app ni du modèle.
- **Mesure retenue** : M5, macOS 27.2, secteur avant et après,
  économie d'énergie désactivée, `bench-20261223T202613Z-50044/summary.json`,
  exécutable signé `69edde752b3896d3a426ef327620ae5be0dcef7ebf5c791b0c3afa9841e05498`.
  Quatre paires alternées par invite comme prévu, mêmes sorties, 16 mesures.
  Code : 70,53 (69,97–71,49) → 136,90 (134,68–137,28) tok/s,
  60/103 acceptés, médianes TTFT 30,56 → 32,31 ms, préfill 1 841 →
  1 740 tok/s, durée 1,377 → 0,726 s. Texte : 70,74 (69,37–71,17) →
  88,09 (87,66–89,28) tok/s, 41/157 acceptés, TTFT 30,74 → 33,28 ms,
  préfill 1 928 → 1 781 tok/s, durée 1,374 → 1,112 s. Pic RSS relevé
  2 126,9 Mio. Gain de décodage pour ces deux invites ; coût initial
  légèrement supérieur. Pas d'extrapolation aux longs contextes.

## BLOOD-PI-02 — validé sur le DMG 3.0.9

### Avant l'essai

Le débit du bridge court de BLOOD-SAMPLE-01 ne représente pas le travail
d'un Agent. Comparer les moteurs avec le même test Rune
`packaged_lfm3_dflash_agent_switches_width_between_turns`, les mêmes outils
Pi embarqués et un répertoire neuf à chaque session. Vérifier la lecture,
les deux fichiers écrits et le maintien des options, comptabiliser les
propositions et acceptations au travers des deux appels HTTP par tour.
Tester le chemin de secours MLX 5 bpw et Blood sur le même binaire. Comparer
les réglages réellement utilisés (MLX 15 puis 7 et Blood 3 puis 3 ; dernier
tour sans draft), sans prétendre isoler un effet du moteur seul. Après les
passages de validation, ordre MLX / Blood / Blood / MLX si les tâches sont
réussies, analyse séparée par tour : temps client, TTFT, jetons de préfill
évalués, cache, jetons générés et débit moteur. Ces tâches ne contraignent
pas la réponse finale mot à mot ; une différence de longueur ou d'acceptation
limite la comparaison. Contrôle 8 bpw une fois. Preuves `build/blood-sampling/`.

Témoin non apparié : le test du nouveau client sur le moteur MLX installé
3.0.5 réussit les trois tours (`installed-control-0-native.log`). Aucun
résultat de performance retenu sur ce contrôle isolé.

Paquet de contrôle 3.0.9, ancien convertisseur réutilisé uniquement pour ce
test : Pi 1.8.0, moteur `metal · lfm3-blood` automatique confirmé,
`read` réussi (54/93), `write` réussi (58/93), deuxième `write` sans
draft (0/0), fichiers relus, même port, réglages préservés, aucune balise
brute (`pi-preview-0-5.log`). Refaire sur la distribution avec graines u64.
Les contrôles MLX 5 et 8 bpw réussissent les mêmes trois tâches avec Pi
(`pi-mlx-0-native.log`, `pi-mlx-1-8.log`). Ces contrôles ne sont pas
chronométrés pour comparaison.
Le lecteur local `pi_report.py` accepte ces trois traces et rejette sept
mutations (dont préfixe incomplet, chronologie client, compteurs et cache
incohérents, débit non fini). Vérifier sur l'app montée signée que Pi et
les largeurs se comportent comme dans les tests de l'app de contrôle,
puis lancer la comparaison prévue en début de fiche.

DMG : 3/3 sessions de validation réussies (`mounted-report.json`).
Comparaison MLX/Blood/Blood/MLX après branchement secteur : temps client
cumulés des trois tours 11,103 / 6,888 / 6,474 / 10,619 s
(`paired-report.json`), outils vérifiés. Largeurs, cache et longueurs
différentes : comparaison de parcours uniquement.
Sur les deux sessions Blood, décodage lecture 120,93 et 123,26 tok/s,
écriture 124,27 et 128,68, écriture sans draft 64,13 et 64,32.
Temps au premier jeton moteur de la lecture plus long sur Blood (1,40–1,73 s
contre 1,06–1,14 s) ; sur l'écriture suivante, 0,05 s contre 0,90–0,93 s.
4 640 et 4 628 jetons évalués sur les trois tours Blood, 13 956 et 14 026
sur MLX, grâce à la réutilisation différente du préfixe. Lecture puis
écriture : 53/87 et 55/90, puis 53/87 et 54/87 acceptés sous Blood ;
aucune proposition après désactivation. Largeurs MLX 15/7, Blood 3/3.
`http-final.log` confirme les bornes sur le DMG. Signatures strictes,
manifestes et contenu du runtime identiques à l'archive moteur, Pi 1.8.0,
`tracked_changes=false`. Essais terminés, volume éjecté et GPU libéré.

## BLOOD-RANK-03 — non concluant, hors distribution

### Avant l'essai

Le chemin échantillonné `b964542a` effectue un tri bitonique complet de
chaque tuile de 2 048 puis fusionne les k premiers. Les 66 barrières par
tuile et la sérialisation des quatre lignes à largeur 3 n'existaient pas
sur le chemin greedy des mesures Blood. Tester une sélection Metal exacte
plus légère (réduction des tris et des synchronisations), sans changer la
tête, les pénalités, la précision, les égalités, ni l'ordre des tirages.
Même référence CPU et mêmes tests que BLOOD-SAMPLE-01, puis comparaison
à `b964542a` sur code et texte à 96 jetons, largeur 3, 4 paires alternées
après échauffement, réglages identiques. Garder la variante si le débit
progresse de façon cohérente sans régression de qualité. Le gain et la
complexité seront évalués ensemble. Preuves sous `build/blood-sampling/`.

Variante `rank3` : tuile 512 et fusion parallèle à 128 threads, deux
niveaux supplémentaires ; `check` et `lint` réussis. Vérifier la parité
des lignes et du bridge avant la comparaison. Répéter ces contrôles sur
le candidat retenu après intégration du correctif de graines.

15/15 tests Metal réussis, 30/30 comparaisons du bridge réussies
(`rank-test.log`, `rank-check.log`). Matrice identique à BLOOD-SAMPLE-01.

**Non concluant, hors distribution.** `compare_rank.py`, quatre paires
après chauffe, batterie, mêmes sorties et compteurs pour `b964542a` et
`f05f32e1`. Médianes code 108,04 → 121,09 tok/s, texte 80,19 → 76,24.
Forte dispersion (code 100,93–123,26 et 103,27–130,52), sens du gain
variable (`rank-pairs.jsonl`). Audit : le chemin k=80 lance bien la
sélection FP32 à 256 threads par tuile, même lecture des 80 éléments
finaux, pas de repli CPU. Les 250 groupes au lieu de 63 augmentent les
tampons intermédiaires et passent de six à huit dispatches de fusion par
ligne, sans attente CPU supplémentaire. Aucun défaut de câblage identifié.
Conserver la variante pour étude, livrer le tri initial plus simple.
Pour la qualification finale reconstruire la version avec graines u64
depuis l'archive privée des sources, puis contrôler la parité, les bornes
HTTP et répéter le protocole de BLOOD-SAMPLE-01 sur le binaire livré.

## BLOOD-SOURCE-04 — distribution vérifiée sur le clone public

Après publication, les tags 3.0.9 et moteur 3.0.6 ne contenaient que
l'adaptateur Rust. Importer à l'identique les 68 fichiers de l'archive
`7c06baee` de BLOOD-SAMPLE-01. Vérifier les empreintes des fichiers depuis
un checkout propre et comparer le binaire recompilé puis signé avec celui
du DMG. Réexécuter les tests hôtes. Aucun nouvel essai GPU ni mesure de
performance ; les résultats précédents concernent le binaire signé du DMG.
Conserver l'archive standard de l'updater et vérifier séparément l'assemblage
autonome contenant les deux exécutables.

Résultats : les 68 entrées correspondent à l'archive de référence.
Sur la copie isolée, `blood check .`, 19/19 tests LFM3 et
`blood build lfm3.main --release -o …/lfm3_release` donnent `41a6d065…`
puis `69edde75…` après copie sous le nom `lfm3_blood` et signature ad hoc.
`cmp` confirme l'identité avec le binaire du DMG téléchargé depuis GitHub.
Le vérificateur de distribution exige le checkout propre d'origine : refus
attendu dans la copie d'intégration modifiée, succès dans le clone du tag
`8defdde5` avec le DMG et l'archive moteur téléchargés.

`Trellis-Standalone-v3.0.6-macOS-arm64.zip` : les cinq fichiers du runtime,
`lfm3_blood`, licence et notices du DMG, avec une liste de contrôle interne.
Après extraction par `ditto`, les 22 empreintes, les signatures et les
deux `runtime-info` sont conformes. ZIP publié sur `engine-v3.0.6` puis
retéléchargé et comparé octet par octet (`16c7de5b…`, 72 116 599 octets).
L'archive standard de l'updater conserve `faa341d8…`. Aucun modèle inclus.

Le premier script liait le binaire sous le nom `lfm3_blood` (`79104e32…`
avant signature) ; le nom de sortie modifie l'identifiant Mach-O. Le nom
`lfm3_release` d'origine donne `6c0c62ba…` avec le linker Xcode 27200.0,
et `41a6d065…` avec le linker 27106.1 des Command Line Tools. Le script
conserve donc ce nom et les deux constructeurs lancent Blood avant de
sélectionner Xcode pour Swift. `MLXL3_RUNE_REUSE_RUNTIME=1 scripts/build-rune-app.sh`
sans override Blood : binaire signé identique à la 3.0.9 (`69edde75…`),
empreinte du manifeste conforme. Le moteur, Pi et le convertisseur sont
réutilisés pour ce contrôle. Le constructeur Swift historique a seulement
été vérifié en syntaxe et sur le refus d'overrides incorrects. Six mutations
du manifeste ou des sources rejetées sans écraser un binaire existant.
Tests des workflows 4/4 ; `shellcheck` du constructeur et `actionlint`
du workflow Blood réussis. Aucune preuve formelle du packaging shell.

Clone GitHub vierge `b4423e6169fe742454b79217e5ef4ff53d2e72a4` :
les 68 fichiers de `native/blood` correspondent à l'archive de référence.
`blood check .`, `scripts/build-lfm3-blood.sh`, signature puis comparaison
du résultat : `41a6d065…` → `69edde75…`, identité octet pour octet avec
le Blood du DMG. `blood test compute_graph generation jinja kv_cache lfm3 sampling --release --timeout 120` :
129/129 tests hôtes réussis, aucun ignoré, arbre Git resté propre.
Le clone est sous `trellis-integration/proof-public-blood`, les artefacts
de contrôle sous `release-309/build/source-proof/`. Les tags initiaux
restent sur `8defdde5` ; les deux notes lient les sources complémentaires.

CI [51434787366](https://github.com/0xZKnw/trellis/actions/runs/51434787366) :
intégrité réussie, compilation du shim refusée par le SDK de Xcode 26.6
(`MTLGPUFamilyApple11` absent). Aligner `DEVELOPER_DIR` sur Xcode 27.2
comme le workflow Rune et vérifier compilation et tests hôtes. Aucun
changement dans les 68 fichiers, les binaires ou la cible de déploiement.
Le premier ajustement du chemin seul (`a2c5b285`, run 51435897200 annulé)
ne suffit pas : l'image macos-26 ne fournit pas Xcode 27. Sélectionner
l'image dédiée `xcode-27` et vérifier localement la sélection du SDK
avec des outils système 27, une simulation 26 et un override explicite.
Vérifié localement : avec le SDK 27.2 du système, résultat inchangé
`41a6d065…`. Simulation de 26.6 sans override : repli sur Xcode 27.3,
résultat identique au build Xcode explicite. Override invalide et absence
de SDK compatible refusés sans remplacement du binaire. Les 129 tests
hôtes passent avec Xcode 27.3. Tests de workflows 4/4 et ShellCheck OK ;
actionlint local ne connaît pas encore le label officiel `xcode-27`,
seul diagnostic exclu lors de la vérification.
