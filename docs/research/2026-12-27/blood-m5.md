# Trellis 3.1.2 · M5, inférence et application — 2026-12-27

[Résultats et réglages](resultats-m5.md) · [Sommaire](../2026-12.md) · [Données](data/) · [Protocole du dépôt](../2026-11-01/procedure-de-qualification.md)

Les notes suivent l’ordre des essais. Un identifiant peut donc réapparaître plus bas après l’ouverture d’une autre série. Les titres indiquent l’objet du premier protocole. Les constats d’échec et les mesures intermédiaires sont conservés.

| Domaine | Identifiants de protocole |
|---|---|
| Méthode, profils, composition | 00, 01, F0 (intermédiaire), F1 (composition du matin), F2 (débits), F3 (Desktop), F4 (tests), F5 (paquet), F6 (comparaison du paquet), F7 (app avec moteur empaqueté), F8 (recette) |
| Noyaux partagés | G1 à G3, N8, N9, P0 et P1 |
| LFM3 | L1 à L4 |
| Qwen4 normal | Q1 à Q7 |
| Mistral 5 Nano | N1 à N11 |
| Muse | M1 à M6 (préfill et glouton), MS0 à MS7 (tirage et mémoire) |
| Desktop, Pi, harnais, compilation | D0 à D6, C1, H1, B0, B2 et B3 |
| Images, SVG et embeddings | S0, S1, S2, I1 et E1 |

## M5-00 — Profils initiaux sous Metal

**Question.** Où le moteur natif Blood 0.0.24 passe-t-il le temps au préremplissage, en décodage et en vérification spéculative sur la version 3.1.2 ? Quel coût reste visible dans l’application et Pi ?

### Avant l'essai

Début à 02 h 55 CET. Le dossier initial est un ancien checkout Rust 433b40d5f modifié. Travail dans son worktree isolé `perf/m5-20261227`, basé sur la tête GitHub `5e4273ac9b8717257ea4550ffe69a818df7a9145`, sans inclure les changements locaux ou la branche Blood de transition. Référence A construite en release depuis cet arbre propre hors documentation. Code local uniquement, aucun remplacement de l’installation. Mac M5 24 Gio, macOS 27.2 26B123, Blood 0.0.24 vintage e480e909, dépendances [épinglées](../../../tools/build/blood-deps.lock) aux douze SHA vérifiés, Python 3.12.16 et CBMC 6.11.0. La [CI du point de départ](https://github.com/0xZKnw/trellis/actions/runs/52036221158) est distincte des contrôles locaux.

- [Profils N03](../2026-12-26/nightshift/PROFILES.md), [journal N02, N06, N25, N30, N39, N43, N60, N77, N82, N90, N105 et N115](../2026-12-26/nightshift/EXPERIMENTS.md), [Muse MB-01 à 04](../2026-12-26/muse-blood.md), [mesures](../2026-12-26/nightshift/RESULTS.md), [REL311](desktop-311-bridge.md), tickets [270](https://github.com/0xZKnw/trellis/issues/270), [320](https://github.com/0xZKnw/trellis/issues/320) et [325](https://github.com/0xZKnw/trellis/issues/325). Les profils de 66f2f5d précèdent notamment les chemins Muse TensorOps et Qwen4 MTP actuels. La version 3.1.2 intègre Pi. Les anciens chiffres ne sont pas la référence de gain.
- Hypothèse de diagnostic, les projections et lectures d’experts dominent mais les parts et les chemins depuis N03 ont changé. Vérifier les pipelines réellement exécutés avant de choisir les modifications. Diagnostic séparé pour le coût de compilation, les tests et le parcours bureau. Aucun gain attribué au profilage.
- **Poids inchangés.** LFM3 v2 EXL3 1,7B 5 bpw (64b0bbd9), DFlash2 2e542886. Qwen4 35B-A3B Mia v3 12GB c7f8275c avec ses poids MTP, jamais Cyber. Mistral 5 Nano 95B-A7B WynnD QAD 2,12 bpw. Muse Glimmer 1.5 30B Honkware 3 bpw 43024710 avec assistant 0bf84e09. Aucun téléchargement nécessaire. Contrôler aussi les chemins annexes disponibles, selon les coûts constatés.
- **Commandes.** `make lfm3 LFM3_BIN=.bench/bin/base`, `python3.12 -B tools/inference/bench_metal.py build .bench/bin/metal --blood "$BLOOD"`, puis `python3.12 -B tools/inference/bench_metal.py .bench/bin/metal "$model" --reference .bench/bin/base --case text:$n:$m:0 --output "$out" --raw "$raw"`. Entrées synthétiques, contexte 2048, chauffe 3 jetons, un témoin et deux sondes (légère, puis par passe). Matrice n/m avant gabarit pour LFM3 454/12 et 454/25 largeur 3 avec draft, Qwen4 454/10 et 454/16 largeur 1, Nano 64/8 et 64/12 largeur 1 si vérificateur pris en charge, Muse 144/8. Vérifier mêmes signatures non vides, compteurs, arrêts et absence de cache. Volumes et options effectifs dans les traces. Interpréter le temps par encodeur uniquement comme diagnostic. Profiler séparément Muse DFlash2 si nécessaire, le client généraliste demande MTP hors LFM3.
- **Conditions.** Secteur confirmé à 02 h 57, mode normal, verrou commun `mix-stq1_0/build/lfm3-dflash2/gpu.lock`, aucun autre modèle, compilation ou preuve en parallèle des essais GPU. Au démarrage, essai Qwen4 externe de 262144 positions, verrou occupé, aucune mesure simultanée. Respecter les gardes des outils. Surveiller pression mémoire, swap, alimentation et interférences. Interrompre en pression critique ou +3 Gio de swap pendant un essai comme N00. Profils jetables, données synthétiques, pas de purge système.
- **Qualification commune des variantes à venir.** Vérifier les oracles du composant, formes et nombre d’éléments, finitude et scores sur les mêmes préfixes et états pertinents, puis le vrai bridge avant la vitesse. Cible prioritaire, parité bit à bit. Si changement de calcul, KL(P référence || P candidat) stable en nats sur vocabulaire complet, maximum par position ≤ 0,01, acceptation seulement si gain substantiel et contrôles de génération. Aucune conclusion de KL depuis le texte seul. Mesurer les modes touchés avec `tools/inference/bench_trellis.py` et `bench_pairs.py` ou l’équivalent Muse, processus indépendants, chauffe exclue, même cache, prompts et budgets, température 0, graine 42, ordre AB puis BA, pilote de deux ou trois paires, cinq pour confirmer un effet important, une confirmation ciblée en cas d’ambiguïté. Distinguer TTFT, débit préfill/décodage, temps mur, mémoire physique et bruit. Examiner les régressions par mode, y compris les refus de spéculation et les queues. Les variantes sont préenregistrées séparément.

### Résultats — 2026-12-27

- En attente du verrou pour la partie physique. Sources lues et poids repérés. Performances non mesurées à ce stade. Preuves locales sous `.bench/log/`, fichiers partageables dans [data/](data/).

[Inventaire de la référence](data/reference.txt). Les sept jobs de la CI de départ sont au vert. Le premier inventaire s’est arrêté sur le glob des poids de tête Qwen, qui sont rangés par clé de cache. Inventaire complété pour la clé 8160e75f, sans charger les modèles. Pour la sonde, la construction de A et du diagnostic se fait depuis l’archive Git du commit exact sous `.bench/source/base/`, avec les mêmes bibliothèques. Les sources de travail peuvent donc évoluer sans contamination de A.

## M5-Q1 — Experts K2 sans tuiles en mémoire de groupe

**Question.** Peut-on supprimer le passage des tuiles K2 par la mémoire de groupe dans le préfill des experts Qwen4, en conservant exactement l’ordre des produits ?

### Avant l'essai

- N47 a mesuré 43,1 % des passes de début de requête dans `grouped_qmv_mul1_k2_mpp_opt` après accélération des hyperconnexions. N60 concerne les petits lots de vérification. La voie actuelle de `Q4Batch` appelle le même noyau pour les trois projections des experts routés. La première implémentation MPP de décembre utilise les deux opérandes en mémoire de groupe. Contrairement à ce chemin, [MLX NAX](https://github.com/ml-explore/mlx/blob/main/mlx/backend/metal/kernels/steel/gemm/nax.h) et le convertisseur local remplissent les deux opérandes coopératifs avant le produit. Voir aussi [MLX sur M5](https://machinelearning.apple.com/research/exploring-llms-mlx-m5) et N82 pour la lecture de l’opérande droit de Muse. [ExLlamaV3](https://github.com/turboderp-org/exllamav3/blob/master/doc/env_vars.md) spécialise les chemins selon GPU et formes, ses choix CUDA et gains ne sont pas transposés.
- Variante Q1a dans `engine/src/shared/grouped.blood`, produire les opérandes directement à leurs coordonnées publiques. Variante Q1b si le décodage limite encore, regrouper les états par deux, charger chaque mot une seule fois par groupe SIMD et redistribuer par shuffle. Mêmes lots, quatre splits et ordre de somme, sorties FP32, même table Mul1 et prologue/épilogue. Garder le noyau non optimisé comme oracle et repli. Aucun effet prévu en AR unitaire. Pas d’activation avant qualification.
- Référence, conditions et gardes M5-00. Oracle Metal synthétique de comparaison aux sorties du kernel MPP historique, expert vide, lot partiel, plein et au-delà de 16, décalage d’enregistrement, deux sens 2048 × 512 et 512 × 2048, permutation de slots, sentinelles. Contrôler aussi les coordonnées cycliques K2 par une référence scalaire indépendante, indices source et limites sous CBMC, puis comparer les logits et l’état vivant pour préfixes partagés sur poids v3 et le bridge. Contrôler que la voie optimisée est disponible et que le test détecte une permutation du mot précédent. Profil final par la sonde pour identifier tout repli.
- Pilote après qualité, `bench_trellis.py --case text:454:64:0 --case code:1245:32:0 --context-length 2048`, deux paires AR pour trier les variantes, confirmation cinq paires pour la composition retenue, contrôle MTP sur poids normaux. Relever dispersion, temps, débit, mémoire et signatures selon M5-00. Aucune modification du binaire installé.

### Résultats — 2026-12-27

- Préparation des oracles. Non mesuré.

**M5-Q1, préparation.** Q1a réduit la mémoire partagée déclarée de 12 à 6 Kio par groupe, les seuls résultats partiels. La vérification MTP appelle explicitement le chemin SIMT depuis N06. Q1 n’en accélère donc que la lecture initiale. Oracle comparatif sur deux pipelines sur les mêmes poids, contrôle du moteur aux longueurs 1/17/127/128/129/523 avec suite imposée, harnais d’indexation préparé. ShellCheck et `git diff --check` passent. Compilation, preuve et mesures en attente de fin de la charge GPU externe.

## M5-M1 — Lots de préfill et capacité de l’anneau Muse

**Question.** Les tuiles larges déjà compilées pour Muse permettent-elles d’amortir la lecture et le décodage EXL3 dans le préremplissage, sans perturber le texte, la vision, l’assistant ou les arrêts ?

### Avant l'essai

- [N22, N80, N82, N88, N90, N94](../2026-12-26/nightshift/EXPERIMENTS.md) et [MB-02](../2026-12-26/muse-blood.md). N82 traitait le passage à TensorOps. Le modèle garde une limite de 64 entrées. Le plan de projection `muse_qmm_plan` contient déjà des blocs de 64 lignes pour 128, 192 et 256 entrées. Ils restent inaccessibles depuis `MuseModel.prefill`. Hypothèse, partager chaque tuile de poids de 16 × 32 entre plus de requêtes et réduire les soumissions GPU. Le diagnostic historique N03 précède N82, vérifier la sélection et la part des projections sur A avant les mesures.
- M1a regroupe deux blocs entiers de 64 et M1b quatre si la première variante est correcte et le coût plausible. Augmenter ensemble les tampons du modèle et du draft, la réserve de l’anneau et les bornes. Garder les petits lots de queue inchangés, en particulier les 1–16 lignes de réduction différente. Préserver la limite de 64 pour le repli sans TensorOps et la vision si la parité visuelle n’est pas qualifiée. Prévoir une réduction des tampons en composition si le pic augmente.
- Référence, conditions et gardes M5-00. Oracle élémentaire `TB_MUSE_QMM_METAL=1`, tests de l’anneau `TB_METAL_RECOVERY=1`, assistant `TB_MUSE_DRAFT_METAL=1`. Reprendre les preuves de `verify_muse_ring.sh --cbmc` et `verify_muse_draft.sh` aux tailles augmentées. Vérifier les scores complets finis, les 52 caches et la suite sur les mêmes préfixes face au découpage en 64 du binaire de départ. Faire de même avec l’assistant sur ses états actifs et ses décisions. Refus des budgets invalides. Bridge texte et code, vérification des empreintes, annulation et reprise sur une longueur réelle.
- Après qualité, deux paires par taille sur `bench_trellis.py --case text:454:32:0 --case code:1245:24:0 --context-length 2048` puis cinq sur la configuration retenue. Comparer DFlash2 largeur 15 via le vrai protocole sans confusion avec MTP. Examiner coût de l’arrêt entre deux chunks et pic physique, vérifier le cas court inchangé. Pas de modification de contexte ni des sorties pour départager les candidats.

### Résultats — 2026-12-27

- Préparation en cours, non mesuré.

**M1a prête pour contrôles.** Lot maximal 128 au lieu de 64. La projection K/V de l’assistant soumet huit têtes en mode append et n’accède à Q que pour les seize lignes d’une proposition. Cas numériques 128/129/256/269/523 et DFlash2 128/269/523, 6 cycles largeur 15, avant débordement des deux anneaux. Le test Metal dédié et la preuve d’adressage couvrent les tours d’anneau. Q1a vérifie maintenant aussi les produits bruts FP32 avant épilogue, après écrasement des deux tampons par une sentinelle.

## M5-01 — Chronométrage de Muse dans le bridge

**Question.** Le banc générique peut-il faire la même comparaison A/B avec DFlash2 sur Muse que sur LFM3 ?

### Avant l'essai

- N98 et N112, scripts `bench_trellis.py`, `bench_metal.py` et `bench_muse.py`. L’actuel comparateur Muse utilise deux familles de binaires distinctes. Sur deux versions Blood, le banc généraliste refuse la largeur non nulle de Muse et sa sonde demande MTP. Ce défaut empêche le profil et la qualification de M1 avec le véritable assistant. La requête du bureau et `muse_turn_width` lisent `dflash_mode` dans 1..15. L’échantillonnage non glouton est un repli AR sur Muse.
- Étendre uniquement les deux entrées Blood aux modes de Muse. Tests synthétiques de la commande et du corps JSONL, absence de draft, largeurs limites, configuration de température, repli incorrect, compteurs, réponses interrompues. Contrôler que les chemins LFM3, Qwen et Nano conservent leurs options. Test préalable sur A sans toucher à l’app, puis avec la correction. `python3.12 -B -m unittest discover -s tools/inference -p 'test_bench*.py'`, analyse statique et CrossHair si applicable. La sonde reprend le cas M5-00 Muse avec assistant, 144/24, largeur 15. Aucun gain de modèle attribuable au banc. La version installée ne change pas.

### Résultats — 2026-12-27

- Préparation. Le processus externe de test et son enfant conservent le verrou à 03 h 13. Aucune soumission GPU concurrente.

**01a avant.** Les deux tests ciblés sur le client initial produisent bien une commande incorrecte `--mtp --mtp-depth 1` et une erreur d’absence du contrôle de compteurs Muse. Preuve locale `.bench/log/m5-01-before.txt`, aucun moteur lancé.

**01a après.** 2/2 nouveaux tests sélectionnés réussissent (`.bench/log/m5-01-after.txt`). En plus des valeurs 0/1/15, essais invalides 16, moteur non pris en charge, génération non gloutonne, absence d’assistant et compteurs absents ou incohérents. La sonde réutilise le même client. Mesure physique et revue de la suite à suivre.

**01a style.** Le premier Ruff a signalé 12 appels `dict` dans les nouvelles données de test. Convertis en littéraux puis formatage et analyse Ruff des deux fichiers réussis. `git diff --check` passe.

## M5-N1 — Regroupement des experts et fusion de ReLU²

**Question.** Mistral 5 Nano peut-il partager le travail des experts entre les deux moitiés d’un préfill de 32 jetons et supprimer les écritures temporaires entre W1 et W2 ?

### Avant l'essai

- [N03, N25, N30 et N49](../2026-12-26/nightshift/EXPERIMENTS.md), [72a–d](../2026-12-21/nano-experts-communs.md), [43–46](../2026-12-18/nano-experts-et-memoire.md). N49 donnait 59,9 % du temps GPU instrumenté au produit groupé du préfill sur WynnD QAD. La variante de réduction, le calcul du code Mul1 et la réduction de grille de N49 n’ont pas apporté de gain confirmé. Le nouveau mécanisme étudié porte sur le nombre de décodages de poids, de soumissions et d’intermédiaires. Le moteur Blood lit 320 routes, sépare systématiquement 16+16 et peut donc décoder deux fois les mêmes poids, même si les 320 routes désignent au plus 224 experts. Chaque produit K2 sait déjà traiter 1 à 4 lignes par décodage. 72d traitait trois positions sur d’autres kernels. [ExLlamaV3](https://github.com/turboderp-org/exllamav3/blob/master/doc/env_vars.md) spécialise les parcours MoE par forme et utilise aussi des atomiques FP32 sur certains chemins. La somme ordonnée du moteur sera conservée. [Point de vigilance sur les lots de vérification quantifiés](https://github.com/ggml-org/llama.cpp/issues/25618), [gardes d’alignement de MLX](https://github.com/ml-explore/mlx/issues/3887).
- N1a dans `nano_model.blood`, `nano_prefill.blood`, `expert_pool.blood`, proposer une vague commune si les experts distincts tiennent, sinon conserver le découpage 16+16. Valider le nombre d’identifiants uniques avant les écritures, l’ordre des paires et l’absence de doublon par jeton. Garder les 224 emplacements et les paquets de préchargement de 64. Plus de paires par produit, aucune réduction de la précision ou de la fenêtre. Contrôler les changements d’éviction en décodage après un préfixe et les compteurs d’E/S.
- N1b en composition, réutiliser le kernel `grouped_nano_w1_relu2_in2` du décodage pour la sortie W1, ReLU² et l’entrée W2 de la vague, avec les mêmes arrondis et repli large. Économiser le tampon d’activation cachée retrouvé par l’analyse de durée de vie. Étudier l’intérêt de la composition même si la dérive limite l’attribution séparée. Le gain de mémoire sera rapporté en allocations et en empreinte réelle séparément.
- Même A, mêmes gardes que M5-00, modèle QAD 2,12 bpw. Vérifier la répartition sur routes synthétiques dont limites 16/17/22/23/32, 224/225 experts, erreurs, capacités et débordements. Vérifier le mode 1..4 de chaque produit, les résultats des deux projections après fusion et les cas de débordement d’activation. Tenter CBMC sur les bornes, suite Blood, test du vrai point d’entrée `TB_NANO_K2_CHECKPOINT="$N" blood test lfm3/nano_k2_probe_tests.blood -k 'Nano K2 checkpoint' --release --timeout 900 --show-output` de N49 sur A et B, contrôle des rangées de logits FP32 et de chaque état vivant, continuation. Vérifier aussi la reprise de cache. Comparaison numérique avant bridge et pilote.
- Pilote deux paires par variante avec `bench_trellis.py --case text:64:16:0 --case text:454:32:0 --context-length 2048`, ordonnance AB/BA sur secteur. Cinq paires sur la composition retenue, code distinct et vérification MTP séparés. Distinguer cache de fichiers, pic, temps GPU et débit réel.

### Résultats — 2026-12-27

- Préparation. Aucun chiffre sur les nouvelles variantes.

**N1a prête pour contrôles.** Index direct du dernier rang par expert, validation du lot entier avant modification du cache. Les 224 chargements possibles restent découpés par groupes de 64. Repli 16+reste au-delà de 224. Le plan de test couvre les 32 longueurs et 9 périodes avec permutation des 512 identifiants, et les queues invalides. Le coût provisoire de la variante isolée est de 6,72 Mio environ pour les 160 paires supplémentaires avant fusion, à vérifier. Instantanés isolés pour A, Q1a, M1a et N1a dans `.bench/source/`.

**M5-00, 03 h 21 CET.** Fin naturelle du processus externe de 262144 positions. Verrou libre, pression 1, espace mémoire annoncé 68 %, swap 4282 Mio, secteur. Aucun résultat de ce processus indépendant n'est compté pour la qualification. Début de la compilation de référence A et de sonde. Les commandes sans verrou intégré passent sous la garde N00, copiée localement depuis `.bench/nightshift-20261226/guard.py`, plafond 900 s ici.

**A disponible.** `make lfm3` release 4,07 s, RSS maximal de la commande 1 084 506 112 octets. Compilation du diagnostic 3,58 s, 1 085 046 784 octets. Lancement unique à cache de compilateur isolé, sans conclusion de gain. [Empreintes](data/builds.txt), mesures dans `.bench/log/build-A.log`.

**Premier contrôle Blood interrompu.** Le compilateur refuse un `BLOOD_DB` sous le worktree avant l’analyse. Déplacement du staging et de la base dans un répertoire temporaire dédié hors dépôt comme le build de production, mêmes sources. Aucun test exécuté sur la tentative initiale.

**Q1a contrôle source.** Le premier `blood check lfm3` hors checkout a refusé la réutilisation de la valeur déplacée `gm` par l’oracle. Corriger le basculement de `has_opt` en préservant la propriété des pipelines de la structure. Aucun GPU ni mesure sur cette version.

**Contrôle source corrigé.** `blood check lfm3` réussit avec les trois prototypes Q1a, M1a et N1a et leurs contrôles dans le même staging. Le basculement du test Qwen déplace puis restitue le pipeline sans copier son handle. La compilation des shaders lors du vrai chargement demeure à contrôler.

**Q1a preuve 1 refusée.** CBMC 6.11.0, 1/62 échec, `main.no-body.any` uniquement. Déclaration de génération symbolique à renommer `nondet_uint` selon les harnais voisins, sans changer le domaine ni désactiver de vérification. Pas de preuve sur ce premier passage. Relance ciblée après correction.

**Q1a preuve 2.** 61/61 obligations CBMC, cinq témoins atteints (bornes, rebouclage des mots, dernière ligne, lot partiel, extrémités de tampons). Expressions extraites du shader, tuiles 16 × 32, dimensions 128..2048 multiples de 128, 1..1024 paires. Le modèle d’adressage ne prouve ni le compilateur ni les coordonnées matérielles, le résultat FP32 ou les barrières. `.bench/log/cbmc-q1a{-2,}.log`.

**Q1a oracle Metal.** `TB_QWEN4_GROUPED=1 blood test lfm3/q4_grouped_tests.blood -k 'Qwen grouped TensorOps' --release --timeout 180 --show-output` sur M5, 1 sélectionné et exécuté, 1 réussi, aucun saut. Vérification du contrôle par mutation de l’index précédent (15 → 14) dans une copie temporaire du staging, puis retour au candidat inchangé.

**Q1a mutation rejetée.** L’erreur volontaire de mot cyclique casse le contrôle des produits intermédiaires à la ligne 84, 1/1 échec attendu dans `.bench/log/q1a-mutation.log`. La comparaison est donc bien exécutée sur ce Mac. Lancer le test rétabli avec les poids normaux et la continuation.

**Q1a sur Qwen4 v3.** `TB_QWEN4_GROUPED=1 TB_QWEN4_CHECKPOINT="$Q" blood test lfm3 -k 'Qwen grouped' --release --timeout 900 --show-output`, 2/2 exécutés et réussis. Sur les six préfixes indiqués et six continuations, 12 rangées de logits FP32, finies et bit à bit égales à la référence MPP historique. Les états GDN, PLE et caches sollicités sont inchangés. La divergence de ces rangées est donc nulle, sans extrapolation. Preuve `.bench/log/q1a-checkpoint.log`. La comparaison CLI avec le binaire A et les mesures restent à faire.

**M5-00 Qwen AR.** [523/10, empreintes et compteurs](data/qwen-ar-profile.jsonl). Identiques entre A et les deux sondes, sans réutilisation. 15 commandes avant le premier delta, 1653 ms GPU dans la sonde légère. Part des passes détaillées, experts K2 39,1 %, hyperconnexion descendante 13,5 %, MPP K5 12,2 %, hyperconnexion montante 9,6 %. Suite 18 commandes, 245 ms GPU, QMV K5 30,8 %, K2 groupé 17,5 %, mixage montant 10,7 % et K6 10,4 %. Pression 1. Il s’agit du diagnostic de A.

**M5-00 Qwen MTP.** [523/16, largeur 1](data/qwen-mtp-profile.jsonl). Signatures identiques sur les trois exécutions. 93 commandes et 19177 dispatchs entre le premier et le dernier delta. Le chemin de vérification est bien différent du préfill. Les deux premiers postes détaillés sont `moe_qmv_mul1_batch_k5` (25,2 %) et `grouped_qmv_mul1_k2` (22,3 %). Poursuivre la piste de regroupement des poids et des deux lignes du vérificateur.

**Build isolé Q1a.** 4,01 s pour le moteur et 3,24 s pour la sonde, [SHA-256](data/builds.txt). `tools/inference/models/check_moe_window.py ENGINE MODEL OUT --tokens 523 --timeout 310 --authorize-gpu` sur A et Q1a, IDs synthétiques, sortie complète finie contrôlée puis comparaison binaire. Vérifier également la signature de la génération gloutonne 523/10 entre A et le diagnostic Q1a.

**Q1a CLI.** 523 vrais IDs et contexte 523 en entrée de `--prefill-progress`, 248320 scores finis égaux octet par octet entre A et Q1a. [Empreintes des fichiers](data/logits.txt). Au total 2 979 840 scores vérifiés dans la comparaison interne précédente.

**Q1a bridge et audit intermédiaire.** [Même 523/10](data/q1a-profile.jsonl). Signatures identiques entre A et les deux sondes Q1a, cache nul. Même chemin TensorOps, 15 commandes et 8832 dispatchs. La passe détaillée des experts prend 817,65 ms contre 699,95 ms sur A, préfill instrumenté total 1781 contre 1653 ms en léger. Les autres gros postes sont comparables. Pas de repli ni copie hôte ajoutée. Q1a décode encore les 16 états de chaque lane individuellement (deux lectures par état) et charge plusieurs fois les mêmes valeurs de la liste de paires. C’est le cas prévu pour Q1b. Le pilote A/Q1a déjà prévu mesure l’impact réel.

**Q1b précisions avant adaptation.** Sur la disposition 16 × 16 et 16 × 32 de la bibliothèque, deux lectures de vecteurs de quatre FP16 par voie pour l’opérande gauche, identifiants de paires sortis de la boucle, partage de chaque mot K2 entre les 32 voies du groupe et lookup par deux états. Vérifier la disposition au moyen des coordonnées publiques avant usage, chemin générique Q1a si elle diffère. Même protocole Q1a, ajouter les bornes, le calcul du deuxième symbole et le chargement vectoriel à la vérification d’adressage. Une mutation exclusive de cette branche vérifie qu'elle est prise.

**Q1a pilote.** [AB/BA](data/q1a-pilot.jsonl) 4/4 paires identiques. Texte 523/64, préfill médian 310,79 → 288,21 jetons/s, décodage 34,61 → 34,62, temps mur 3509 → 3641 ms. Code 1319/32, 298,83 → 278,38 jetons/s, temps mur 5351 → 5652 ms. Mêmes projections et repli exclus par le diagnostic. Les opérandes génériques seules sont rejetées comme accélération. Conserver l’oracle et tester le chemin vectorisé Q1b.

**M5-00 Muse AR.** [Même 8 jetons](data/muse-ar-profile.jsonl). Les projections `muse_qmm_32x2` et `32x1` représentent 77,8 % des passes détaillées avant le premier delta. Pas de tuile 64. Décodage AR dominé par `qmv_coal16` et `moe_qmv_mul1_k3`. La première notification contient plusieurs jetons de raisonnement, le split de la sonde ne se confond pas avec le préfill pur.

**M5-01 et M5-00 Muse DFlash2.** [340/24 largeur 15](data/muse-df-profile.jsonl). Signatures cohérentes entre moteur A et sondes. Mode DFlash2, trois cycles, contrôle des compteurs actif. Avant le premier texte, 83,5 % des passes détaillées dans les produits 32×2 et 32×1. Dans la suite, 90,2 % dans `muse_qmm_split8`. Cible prioritaire de décodage. La sonde réutilise la même sélection que le banc de paires.

**Q1b CBMC.** 104/104 obligations, 7/7 témoins atteints. Les deux extrêmes de la disposition rapide sont accessibles dans le modèle des 32 voies. Vérification des quatre FP16 alignés, des deux positions séparées de huit lignes et des indices de redistribution. Fichier `.bench/log/q1b-cbmc.log`.

**Q1b mutation.** Seul le calcul de `prev` dans le chemin vectorisé est modifié. Échec attendu du test Metal à la ligne 84 sur les produits bruts, branche rapide donc effectivement exécutée sur M5. La version d'essai non mutée reste isolée.

**Q1b qualité composant.** 2/2 tests physiques sur le chemin non muté, mêmes produits FP32 bruts et sorties que le MPP original des deux formes, mêmes 2 979 840 scores et mêmes états que pour Q1a. 1 seule instance de Qwen4 standard. Relancer le contrôle final de A contre Q1b, instantané isolé, CLI à 523 puis bridge instrumenté 523/10.

**Q1b CLI.** Build release 3,72 s et diagnostic 3,26 s. [Empreintes](data/builds.txt). Préfill de 523 et [248320 scores identiques à A](data/logits.txt). La ligne de base A vient du fichier fini précédemment contrôlé sur les mêmes IDs.

**Q1b bridge et audit initial.** Les trois exécutions [523/10](data/q1b-profile.jsonl) partagent leurs signatures. Voie vectorisée confirmée, 15 commandes et 8832 dispatchs. La passe K2 monte à 1080 ms contre 700 ms sur A, le total léger à 2061 ms contre 1653. Le temps de `project_out_batch` augmente aussi dans la sonde alors qu’il est inchangé. Examiner la dérive lors du pilote AB/BA sur les deux charges. Examiner ensuite le coût des shuffles, des deux chemins compilés et des registres, plutôt que de rejeter l’ensemble de la piste MPP.

**Q1b pilote rejeté.** [4/4 paires identiques](data/q1b-pilot.jsonl). Texte 523/64, 311,17 → 251,03 jetons/s en préfill, 34,34 → 33,95 en génération, 3523 → 3945 ms. Code 1319/32, 298,82 → 244,91 en préfill, 33,71 → 33,82 en génération, 5339 → 6308 ms. Pression 1. Les relevés ponctuels avant chargement (88 à 99 % GPU sur Q1b, 96 à 97 % sur Q1a), l’activité d’analyse de médias de macOS et la dispersion de certains compteurs par passe excluent un chiffrage absolu en machine inactive. Néanmoins A reste à 311 et 299 jetons/s dans les deux ordres, sans dérive de cet ordre. Après audit, la branche attendue est exécutée, les produits sont identiques, sans allocations ou commandes en plus. Le shader remplace trois lectures coalescées et huit échanges XOR par un chargement de mot et seize redistributions vers des voies calculées, avec davantage d'opérandes simultanés et sans l'anticipation d'une tuile de A. La baisse de mémoire de groupe ne compense pas ces coûts. Conserver les oracles, revenir à A pour le développement suivant.

**M1a anneau.** `tools/proofs/verify_muse_ring.sh --cbmc` sur 128 lignes, vérification native aux extrémités sous ASan et UBSan puis CBMC 20 obligations et 5 témoins. 1..1 048 576 positions, tous les slots valides des lots de 1 à 128, sans alias d'une autre position visible. Limites du modèle, expressions extraites, programmation et exécution GPU exclues.

**M1a DFlash2.** `tools/proofs/verify_muse_draft.sh` donne 12+93 propriétés, 8+4 témoins, mutation interne rejetée. Autres limites du contrôle inchangées. Les preuves Q1a/b des variantes écartées restent avec les instantanés locaux hors du code de production. Les deux tests de comparaison sont maintenus pour les variantes suivantes.

**01a confirmation symbolique.** `crosshair check --report_all --per_condition_timeout 20 --analysis_kind PEP316 bench_trellis.muse_counts` sur CPython 3.12.16, 3/3 postconditions confirmées, ajoutées à l'inventaire CI. Validation de l’arithmétique des compteurs entiers, sans vérifier l’émission effective des événements par Metal ou le système.

**M1a composants.** `TB_MUSE_QMM_METAL=1 TB_MUSE_DRAFT_METAL=1 TB_METAL_RECOVERY=1 blood test lfm3/muse_{ring,qmm,draft,draft_gpu}_tests.blood --release --timeout 360 --show-output`, 16/16 passés, aucun ignoré par le runner. Inclut les formes de produit à 128 et 256, l’anneau physique et les erreurs de l’assistant. Étape suivante, poids complets et assistant (`TB_MUSE_BATCH_CHECKPOINT`, `TB_MUSE_BATCH_DRAFT`).

**M1a modèle complet.** 1/1 test exécuté et passé en release sur M5, `.bench/log/m1a-checkpoint.log`. Les 8 parcours dont les trois avec assistant actif comparent 16 vecteurs de 202048 scores finis (3 232 768 éléments en tout), ainsi que les 52 caches après continuation. Les 3 paires de cycles, leurs décisions et les 5 caches du draft coïncident bit à bit. KL nulle sur ces vecteurs. Étendre à M1b 256 et contrôler l’empreinte. Tester également chaque moteur isolé à 523 jetons avec le CLI de M5-Q1, puis le vrai bridge en greedy avec et sans l’assistant.

**M1b extension ciblée.** Aux longueurs déjà prévues, ajouter 192 et 193 en AR, ainsi que 192 avec assistant. Le plan de 192 utilise trois blocs et quatre groupes, c’est le seul cas à groupe inactif pour les grands lots. Comparer les 22 vecteurs complets et les 4 paires de cycles après les contrôles d’adressage et les oracles GPU.

**M1a CLI.** 523 vrais IDs et contexte 523, `--prefill-progress`, 202048 scores finis, [même empreinte que A](data/logits.txt). Release isolée 4,32 s, [SHA-256](data/builds.txt). Sur les métadonnées des matrices EXL3 hors vision de la cible, 32,49 % des coefficients sont codés en 2,5 bpw, 37,46 % en 3 bpw et 19,01 % en 3,5 bpw. L’assistant a 52 % en 2,5 bpw. Le chemin des taux fractionnaires est donc important pour la suite.

**M1b adressage.** `verify_muse_ring.sh --cbmc` sur 256, ASan/UBSan, 20/20 et 5/5. `verify_muse_draft.sh` sur 256, 105/105 et 12/12. Journaux `.bench/log/m1b-{ring,draft-proof}.log`. Mêmes limites que M1a.

**M1b oracles.** Même sélection de tests GPU que M1a avec la nouvelle taille. 16 sélectionnés et exécutés, 16 réussis. Lancer les parcours réels étendus.

**M1b modèle complet.** 1/1 test sélectionné et réussi, `.bench/log/m1b-checkpoint.log`. Les 22 rangées de scores (4 445 056 valeurs) sont finies et bit à bit égales aux lots de 64. Même contenu des caches comparés, y compris les quatre paires de cycles largeur 15. KL nulle sur cet échantillon, également à 192 et 193 entrées. Le profil de vitesse sera complété séparément de cette validation.

**M1b CLI.** 523 vrais IDs et contexte 523, `--prefill-progress`, 202048 scores finis, [même empreinte que A](data/logits.txt). Release isolée 4,25 s et diagnostic 3,36 s, [SHA-256](data/builds.txt). Précontrôle du bridge avant vitesse, une exécution par binaire A, M1a et M1b, `--case short:0:8:0 --case text:144:8:0` en AR et avec assistant largeur 15, lecture des signatures et des compteurs. Pilote futur en ordre A/B/C puis C/B/A avec contrôle strict des deux paires.

## M5-M2 — Dépaquetage des poids Muse par paires

**Question.** Peut-on lire et calculer deux poids de Muse à la fois sur les matrices à taux entier et demi-entier sans changer les opérations de TensorOps ?

### Avant l'essai

- [N43, N82, N88 et N90](../2026-12-26/nightshift/EXPERIMENTS.md), [MB-02/03](../2026-12-26/muse-blood.md), [profil M5-00](data/muse-df-profile.jsonl). M5-00 confirme le poids de `muse_qmm_split8` en DFlash2, distinct du noyau AR étudié en N43. Les deux états de chaque `muse_window` ont un décalage relatif égal à `rate2`, même si celui-ci est impair. Les kernels de préfill et de petits lots peuvent partager cette propriété. Les sources primaires du moteur Blood sont dans `engine/src/models/muse/muse_qmm{,_shader}.blood`.
- M2a, petits lots (2..16 lignes en préfill, cible de vérification et draft). Un seul décalage du mot de 64 bits, deux états extraits en 32 bits puis FMA FP16 à deux composantes. Conserver la disposition de repli, les huit partitions, la séquence de sommation, les bornes, le sens et l’arrondi. M2b, lots larges à partir de la variante M1 retenue. Produire dans la mémoire de groupe les lignes r et r+8 en une seule lecture de mots, sans changer l’adressage des consommateurs. Variantes séparées pour isoler un éventuel surcoût. Examiner aussi une spécialisation de taux si le coût d’indexation reste important.
- Mêmes poids, A et gardes que M1. `verify_muse_qmm.sh`, tester les 9 taux [2,3,4,5,6,7,8,10,12] en unités de demi-bit, les frontières de mot et les valeurs des états, les 32 voies et les tailles de groupe. Contrôler 65 536 états Mul1 sur Metal, tester une mutation de décalage. Sélection `TB_MUSE_QMM_METAL=1`, test des cas de réduction, codes, demi-taux et formes réelles. Comparer les vecteurs entiers et états sur les mêmes préfixes à la version non modifiée, y compris les décisions DFlash2 et une continuation, puis contrôle de parité du bridge en AR et avec assistant. Les essais M1 seuls ne constituent pas une comparaison au kernel antérieur.
- Après contrôle, `--case text:144:64:0 --case code:453:64:0` en largeur 15, deux paires par candidat. Même pilote de préfill que M1 pour la voie large. Confirmation sur la composition retenue selon M5-00. Ne pas additionner les pourcentages entre modes.

### Résultats — 2026-12-27

- Hypothèse enregistrée, en attente du protocole précédent.

**M1 bridge AR.** [Signatures](data/m1-check-ar.jsonl) appariées strictement pour les deux versions sur 166/8 et 340/8, quatre paires identiques. Le gabarit rend même le tour court supérieur à 128, il faudra un contrôle par IDs plus court pour isoler la queue. Ce précontrôle unique ne qualifie pas le gain. Pression nominale, tâches de fond macOS actives.

**M1 bridge DFlash2.** [Signatures et compteurs](data/m1-check-df.jsonl) appariés strictement pour les deux versions sur 166/8 et 340/8 et quatre paires identiques. Même hachage de jetons qu’en AR sur ces deux cas. Un seul passage, indications favorables sans qualification. Sur le texte de 340 jetons, cette première mesure donne 127,33 → 145,03 → 144,24 jetons/s. Pic physique chargé après chauffe A 11679,12 Mio, M1a 11718,42, M1b 11802,17. Réduire les allocations avant la sélection finale.

**M5-01 suite du banc.** 46/46 tests `python3.12 -B -m unittest discover -s tools/inference -p 'test_bench*.py'` réussis, dont les tests d’isolation, d’erreur et d’interruption. Compteurs réels validés en M5-00 et M1. La compilation des binaires testés reste indépendante du client Python.

**N1a premier essai CPU bloqué.** Blood refuse le manifeste absent de safetensors, 0 test exécuté. À 03 h 35 le nettoyage temporaire de macOS a coïncidé avec la disparition de fichiers de plusieurs dépendances : `stage_workspace` fait un `copy2` qui conserve les dates du 22 décembre des dépendances. Les originaux et instantanés sont intacts. Nouveau staging depuis les sources vérifiées dans un dossier de cache éphémère séparé hors dépôt et hors TMPDIR. Ne pas réutiliser le premier staging.

**N1a CPU.** `blood test lfm3/nano_{prefill,safe,final}_tests.blood --release --timeout 180 --show-output`, 15/15 passent dans le nouvel espace, incluant la comparaison des rangs, les lots 1 à 32, le dépassement 224 et les routes invalides.

**N1a précision de comparaison.** N49 changeait uniquement GROUPED_MSL et `compare_nano.compare` refuse deux shaders identiques. N1a change l’ordonnanceur Blood en gardant exactement le même shader. Employer le parseur strict `compare_nano.parse` pour chaque journal. Exiger cette fois deux empreintes différentes des trois fichiers Blood de production, le même shader et les mêmes poids, les 150 marqueurs et l’égalité de chaque champ des 148 snapshots. La vérification de finitude est assurée par `nano_checked_argmax` dans les deux points d’entrée de production. Aucun assouplissement du contrôle N49 dans le dépôt.

**N1a A.** `.bench/log/n1a-before.log`, 1 test vérifié sur l’archive de départ, 148/148 snapshots analysés par le parseur, 38 797 312 logits et 4 835 344 384 octets d’état. Rejouer sur l’instantané isolé N1a.

**N1a A/B numérique.** [148/148 empreintes de scores et caches identiques](data/nano-parity.txt), calculées sur les mêmes poids, versions Blood de production différentes (empreinte combinée nano_model, nano_prefill, expert_pool et grouped), même shader K2. KL nulle sur ces 38 797 312 composantes de logits. 1/1 test exécuté par version, journaux locaux `.bench/log/n1a-{before,after}.log`. Commande CLI N1a et A comme Q1a, 128 IDs d’entrée pour le contrôle court, puis bridge de diagnostic AR selon M5-00.

**N1a CLI.** 128 IDs, contexte 128, mêmes 262144 valeurs finies que A ([empreintes](data/logits.txt)). Moteur isolé en 4,51 s, sonde en 3,24 s, [SHA](data/builds.txt). Mesurer les soumissions de A et N1a sur le même trajet, sans attribuer un gain de débit à la sonde.

**M5-00 Nano AR.** [Même 8 jetons](data/nano-ar-profile.jsonl). 228 commandes sur la première partie, 7368 dispatchs. La passe groupée K2 représente 59,1 % du temps détaillé. Pour les sept autres jetons, 399 commandes, soit 57 par jeton, dont les attentes incluent les décisions de résidence. La lecture CPU des poids entre commandes n’est pas comprise dans la ventilation GPU.

**N1a bridge et chemin actif.** [124/8](data/n1a-profile.jsonl) signé comme [A](data/nano-ar-profile.jsonl) et les deux sondes. 228 → 116 commandes en première phase et 7368 → 6360 dispatchs. La différence de 112 commandes correspond aux 28 couches routées de quatre chunks. Dans la sonde, la passe K2 passe de 652 à 565 ms. 399 commandes en génération dans les deux cas. Chiffres de diagnostic avant comparaison de bout en bout.

**M5-00 Nano MTP.** [Même 124/12](data/nano-mtp-profile.jsonl). Vérification par paire, 325 commandes dans la suite. Les trois premiers postes détaillés y sont `qmul1_mpp_m16_k6`, `grouped_qmv_mul1_k2_batch`, `moe_qmv_mul1_k3`. La sonde détaillée gonfle le temps de ce chemin de façon importante. Pour décider du mode de génération, utiliser les processus sans instrumentation sur un nombre de sorties comparable.

**M5-00 LFM3 AR.** [512/12, 5 bpw](data/lfm-ar-profile.jsonl), trois signatures identiques. Quatre passes de 128, 238 ms GPU en sonde légère, les trois variantes `qmm_mpp_share_r4s1` occupent 72,2 % des compteurs détaillés. `qmv_coal16` et les projections fusionnées représentent 74,5 % de la suite. Cohérent avec N03.

**M5-00 LFM3 DFlash2.** [512/25, largeur 3](data/lfm-df-profile.jsonl). Signatures identiques. 8 blocs, 15/24 propositions acceptées, 25 commandes après le premier delta. Sur cette partie les quatre principales opérations sont verify_projection 29,8 %, compact_rows 18,8 %, qmm4c 18,3 %, fh_mpp_head 7,9 %. La pression maximale vaut 1. Les huit modes des quatre familles ont désormais une référence sur le chemin du bridge. Profilage validé, sans conclusion de gain.

**M1 pilote.** Les contrôles M1a/M1b ont réussi. Lancer les deux alternances A/B/C et C/B/A en AR puis en DFlash2, texte 454/32 et code 1245/24. À 03 h 41 CET, CPU mediaanalysisd ~219 %, GPU 10 % avant mesures, pas d’alerte thermique. Comparaisons exploratoires uniquement tant que cette charge varie.

**M1 pilote AR.** [Deux paires A/M1a/M1b par cas](data/m1-pilot-ar.jsonl), 8/8 comparaisons strictes, 650/32 et 1449/24 réels. Préfill médian sur texte 138,54 → 171,35 → 168,43 jetons/s et sur code 132,71 → 157,45 → 156,67. TTFT texte 4696 → 3794 → 3860 ms et code 10923 → 9204 → 9250 ms. Durée totale texte 8945 → 8088 → 8213 ms et code 14147 → 12466 → 12598 ms. Décodage AR texte 7,30 → 7,22 → 7,12 et code 7,14 → 7,05 → 6,87 jetons/s, hors modifications arithmétiques sur ce chemin. Pics 10275 → 10300 → 10354 Mio. Dérive entre les deux A et variation machine, confirmer plus tard. Le lot de 128 est devant sur ces cas et ajoute moins de mémoire.

**N1b implémentation.** La variante N1a devient N1b en remplaçant les deux appels à la projection orientée pool, utilisés uniquement dans nano_pf_routed_wave, par un appel FFN commun. Les deux QMV partagent les mêmes listes et la barrière protège la réutilisation des tampons. Empreinte allouée de e_hidden supprimée, 5 Mio par modèle versus N1a. Test dédié TB_NANO_POOL_METAL=1 sur w1, ReLU² et w2 non fusionnés en référence, 1..5, 16, 17 et 32 lignes, entrée décalée, garde de fin et trois échecs d’offset attendus par taille.

**N1b synthétique, premier passage.** 15/16, référence séparée non finie ou sentinelle inchangée à nano_pool_tests:110. Aucun verdict numérique contre N1b. Distinguer une valeur hors plage d’une erreur de lecture avant de rejouer. Garder la contrainte de finitude et les quatre amplitudes d’entrée.

**N1b diagnostic.** 15/16, quatrième ligne, indice 23040, NaN canonique 0x7fc00000 sur les deux versions. Les activations saturées à 256 de la ligne amplifiée dépassent la plage de la dernière FWHT avec une échelle d’entrée W2 de ±1. Pour tester la voie large W1 avec une sortie finale finie, utiliser l’échelle de 1/32 déjà présente en entrée de W2 uniquement sur le jeu synthétique dans les deux bras, laisser identiques les amplitudes d’entrée, la projection W1, le jeu de poids du modèle et la finitude requise.

**N1b composant.** 16/16 sur appareil physique, dont le test chiffré vérifiant 614400 composantes de sortie par comparaison bit à bit, les gardes et les 24 erreurs d’offset (1+2+3+4+5+16+17+32 = 80 lignes). Ajouter une excitation explicite du dépassement de plage W1 puis un mutant avant la qualification.


**N1b excitation complémentaire.** Le test Metal force le dépassement 128 × 1024 à l’addition finale, facteur SVH 1/2048, et vérifie indépendamment 4096 valeurs de l’impulsion après ReLU² et FWHT normalisée (FP16 0x2d38). Mutation ciblée dans un staging jetable, substituer temporairement `suh2` par `svh2` ou l’entrée `suh1` signée dans la liaison 3 de la passe fusionnée, exiger un échec détecté du test de bout en bout puis rejouer l’original. Les contrôles source N1 utiliseront les expressions de bornes de la sélection, l’adressage MSL extrait et les préconditions de 1..32 lignes et 10..224 slots. Contrôle séparé des états MTP par TB_NANO_COUPLED_TEST_CHECKPOINT, puis comparaison de réutilisation via le bridge.

**M1 pilote DFlash2.** [Même pilote avec assistant 15](data/m1-pilot-df.jsonl), 8/8 comparaisons strictes. Préfill médian texte 137,51 → 168,39 → 166,14 jetons/s, code 130,69 → 155,15 → 154,63. TTFT 4729 → 3862 → 3913 et 11091 → 9340 → 9371 ms, totaux 5382 → 4519 → 4586 et 11551 → 9816 → 9854 ms. Décodage 47,53 → 47,25 → 46,04 et 50,00 → 48,35 → 47,69, à surveiller. Empreinte environ 11679 → 11718 → 11804 Mio. Même ordre de préférence en AR et avec assistant. Audit M1b avant choix, vérifier les formes et plafonds des tuiles dans MuseQmm et les traces instrumentées avant de retenir 128.

**N1b repli et première preuve.** 16/16, y compris les 4096 valeurs forcées. CBMC 6.11.0 retourne 1 échec sur 63 obligations, uniquement `main.no-body.any` dû au nom du générateur symbolique. Utiliser le préfixe réservé nondet_ comme dans verify_muse_ring, sans toucher aux hypothèses. Rejouer cette seule preuve.

**N1b preuve et sensibilité.** `CBMC=…/cbmc tools/proofs/verify_nano_pool.sh` 62/62 obligations, 6/6 témoins atteints. Expressions des indices et du traitement des doublons extraites, un pas symbolique sous invariant de rang précédent, découpage et bornes du pool, point d’accès de la voie Metal. Pas de preuve de la compilation Blood, de la fréquence d’éviction ni du calcul FP16. Le mutant de la liaison de la quatrième entrée (suh1 au lieu de suh2) échoue bien à l’égalité binaire (15/16), journaux n1b-proof{,2}, n1b-mutant. Restauré uniquement dans la copie jetable, contrôler l’empreinte et rejouer.

**N1b restauration.** Fichier identique à la source, 16/16 CPU et GPU. Réutiliser les 148 instantanés de A selon la procédure N1a et le nouveau groupe de 4 empreintes.

**N1b A/B numérique.** [148/148 empreintes exactes](data/nano-parity.txt), 38 797 312 composantes et 4 835 344 384 octets d’état. Les empreintes du shader restent identiques, celles des 4 fichiers de production diffèrent. 1/1 test exécuté, pression 2 transitoire, fin à 1. Procéder à la compilation et au contrôle CLI puis bridge comme N1a.

**n1b binaire.** Compilation moteur et sonde effectuée, [empreintes](data/builds.txt), contrôle numérique CLI 128 IDs égal à A ([données](data/logits.txt)). Vérifier le bridge et les passes actives sur M5-00.

**N1b bridge.** [Même 124/8](data/n1b-profile.jsonl) que A et N1a et même suite de jetons. 116 commandes en première phase, 6136 dispatchs contre 6360 en N1a et 7368 sur A. Les 224 dispatchs supplémentaires supprimés représentent deux passes sur chacune des 112 vagues. K2 57,2 % dans la sonde, inchangé à cette tolérance. Builds release 4,98 s et instrumenté 3,20 s. Pour éviter deux rechargements du modèle 95B de référence, un seul pilote A/N1a/N1b, N1b/N1a/A, sans changer les deux cas, les deux paires par cas et les critères de parité.

**M1b audit prévu.** Sur le cas M5-00 Muse AR 144/8, comparer la sonde M1b déjà compilée à A, contrôler la présence de 64×4 et le nombre de commandes. Les conditions de muse_qmm_plan choisissent 64×2 en M1a et 64×4 en M1b uniquement sur les matrices de 4096 lignes ou plus et de moins de 65536 colonnes. La table de vocabulaire et les queues gardent leurs propres formes. Un lot de 256 allonge aussi l’intervalle entre deux points d’annulation. Contrôle du chemin de M1a par sonde si la voie prévue est absente.

**M2 contrôles des poids prévus.** Sur les quatre préfixes AR de 7/16/128/269 jetons et les trois préfixes assistés de 16/128/269, comparaison avec la variante M1a inchangée. Sonder après préfill, après la vérification des 16 lignes (15 propositions) et après une continuation imposée. Comparer les signatures SHA-256 du flux exact des logits du vocabulaire et des historiques K/V actifs de la cible et de l’assistant. Exclure les 64 colonnes de bourrage du vocabulaire. Ajouter une signature des propositions, des décisions et des lignes de l’assistant quand les tampons sont lisibles. Vérifier la détection d’une mutation du décalage sur le test synthétique. Le banc comparerait incorrectement un simple texte si un noyau modifiait des scores sans changer l’argmax.

## M5-M3 — Réutilisation des tampons des couches Muse

**Question.** Peut-on diminuer le surcoût des tampons en lots de 128 sur Muse ?

### Avant l'essai

- N82, N88, N90, MB-02 et M1. Examiner les durées de vie dans MuseModel.block, normalize, chunk, prefill_vision, muse_embeddings, muse_verify_rows et la lecture du modèle par le draft. Les projections et chaque consommation norm, RoPE, attention et SwiGLU sont suivies d’une barrière. Après écriture de state par le chargement des embeddings, norm est disponible. Les deux matrices temporaires MLP de 19968 valeurs par ligne peuvent héberger Q, la porte de l’attention et la sortie projetée tant que ces étapes sont séquentielles. Les prises de l’assistant ne lisent que state après addition du résidu. Ne pas partager les tampons simultanément vivants ni changer les conversions.
- Essai sur M1a. Réaffecter les grands tampons du MLP et norm selon la phase. Une seule allocation et une seule libération pour chacun, aucun doublon de handle. Économie théorique de 128 × (6656 × 6 + 3 × 4096 × 4) octets. Vérifier les bornes, compatibilité du chemin AR sans TensorOps et de la vision, tout le contrôle des logits et états de M2 et des arrêts du bridge, M1 en lots partiels et tours actifs. Séparer la réduction allouée des empreintes physiques. Comparer M1a et M3 dans un pilote de composition AR et DFlash2 comme M1, référence finale A, mêmes gardes.

### Résultats — 2026-12-27

- Préenregistré. Attente du choix de M1.

**N1 pilote AR.** [Deux paires par cas](data/n1-pilot-ar.jsonl), 8/8 comparaisons strictes. 124/16, préfill médian 54,91 → 58,59 → 59,96 jetons/s, TTFT 2260 → 2118 → 2070 ms, total 2972 → 2825 → 2782 ms. 514/32, préfill 95,80 → 105,17 → 105,97 jetons/s, TTFT 5367 → 4889 → 4852 ms, total 6778 → 6306 → 6271 ms. Décodage 21,10 → 21,24 → 21,07 et 21,97 → 21,89 → 21,86. Pic processus 12910,57 → 12917,39 → 12912,09 Mio. A sur le grand cas 95,64 puis 95,96, cohérence satisfaisante. Par rapport à A, N1b gagne environ 9–11 % en préfill pour un coût d’allocation net de 160 × (768×4 + 4096×2 + 4096×4 + 4) − 160×4096×4 = 1802880 octets. Pas de conclusion sur le décodage. Conserver N1b pour composition, qualification étendue, assistance et test de réutilisation.

**N1b assistance.** 1/1 test Metal du checkpoint WynnD QAD (`TB_NANO_COUPLED_TEST_CHECKPOINT="$N" blood test lfm3/nano_mtp_tests.blood -k "Nano coupled Metal" --release --timeout 900 --show-output`), vérification forcée des rejets, du bonus et des reprises contre AR dans la portée du test. Journal .bench/log/n1b-mtp.log.

**M1b chemin confirmé.** [Même 340/8 que A](data/m1b-profile.jsonl). La passe 64×4 représente 44,2 % des compteurs détaillés de début. Pas de repli global, de copie ou d’attente supplémentaire. Les passes 32×2 et 32×1 correspondent notamment aux 64 puis 20 lignes de queue, les lots 256 et 128 partagent la géométrie de chaque sous-produit 64×32×16 et l’ordre de sommation. Le groupement sur quatre SIMD ne compense pas son coût mémoire sur ces cas. M1b correct, non retenu pour la composition, privilégier M1a 128 pour le pic physique plus bas, l’intervalle entre annulations plus court et les deux pilotes. Garder les cas de 192/193 pour la voie 128 + 64 et sa queue. Contrôle de M1a de référence avec les nouvelles signatures de M2 et le même chemin sans TensorOps pour M3.

**M2 sonde de référence.** `TB_MUSE_QMM_PROBE="$M" TB_MUSE_BATCH_DRAFT="$MD" blood test lfm3/muse_probe_tests.blood -k "Muse checkpoint probe" --release --timeout 400 --show-output` sur M1a, 1/1 test. 20 marqueurs, 21 619 136 composantes FP32 et 106 430 464 octets de K/V, toutes finies. L’assistant est sondé avant la réutilisation de logits par la cible. Sa seconde proposition sur le même préfixe n’écrit que dans la queue non validée. Comparer les signatures des cas complets de chaque variante, pas seulement les jetons acceptés. Rejouer sans assistant sur le chemin de secours de M3 avec TB_MUSE_QMM=0.

**M3 référence de repli.** TB_MUSE_QMM=0, 1/1 test exécuté, 8 marqueurs soit 1 616 384 valeurs et 44 941 312 octets de K/V, empreinte f4a9d649d9bcc6ae513917b57db5f8f67b0c97d2a0d031ba4622b690e6a71de8.

## M5-N2 — Coût des refus MTP de Nano

**Question.** Quel est le coût incrémental des profondeurs de préparation et de vérification des jetons sur la version WynnD du Nano Mistral 5 ?

### Avant l'essai

- [N02, N25, N30, N49](../2026-12-26/nightshift/EXPERIMENTS.md) et les deux profils M5-00. N02 avait mesuré le coût du mode MTP1 avec le checkpoint turboderp et un contexte différent. Les nouvelles vagues de N1b sont prêtes et les deux profondeurs ont passé le contrôle numérique des rejets et du bonus. Vérifier la vitesse et les décisions sur les deux profondeurs du checkpoint WynnD QAD ainsi que les mêmes sorties AR. Examiner ensuite le coût réel de la projection et des commandes dans le noyau dominant afin de viser le seuil de rentabilité.
- Comparaison du seul binaire N1b, contexte 2048, `--case text:144:64:0 --case code:256:64:0`, graine 42, pas de réutilisation, deux ordres AR/1/2 puis 2/1/AR. Consigner compteurs et identité avant toute conclusion sur la vitesse, trier les pilotes de chaque voie, garder les modes plus lents sur demande. Pas d’activation implicite du mode échantillonné. Confirmer les configurations candidates sur cinq paires avec les changements retenus et un scénario de réemploi.

### Résultats — 2026-12-27

- Comparaison à lancer après M1b, sans autre inférence ni compilation.

**N2 diagnostic.** [8/8 comparaisons strictes](data/n2-modes.jsonl). Texte 204/64, AR 22,48, profondeur 1 13,22 (20/42 acceptés), profondeur 2 10,66 (23/77) jetons/s. Code 324/64, respectivement 21,08, 19,29 (31/31) et 20,36 (41/43). Totaux texte 5669, 7646 et 8815 ms, code 6407, 6789 et 6696. Pic +108 Mio en MTP. Aucun avantage pour l’instant, même avec 100 % d’acceptation sur le code à profondeur 1. Audit. La tête projette séparément chaque proposition, la vérification charge de nouveau la tête par ligne. Le cœur évalue le lot de vérification via le préfill, en tuiles 16 sur MPP. Un rejet restaure 32 états GDP et rejoue toutes les couches du préfixe retenu. Les deux derniers coûts sont ciblés séparément ci-après, l’un pour les bonnes prédictions, l’autre pour les rejets. Garder les modes opt-in en attendant.

**M2a composant.** 17/17 sur M5, y compris les 9×65536 valeurs de chaque composante de la paire, finitude et signature d’écriture, points de repli, garde et réduction. CBMC 6.11.0 sur verify_muse_qmm, 9×140 obligations, 4/4 témoins, dont l’équivalence d’extraction sur une paire de mots arbitraire pour les neuf taux. Muter le décalage d’un bit dans muse_mul1_pair, exiger un échec du test exhaustif et rétablir le fichier vérifié avant les contrôles du modèle.

**M2a mutation.** Échec attendu, 0/1 test, 14625 au lieu de 49896 au premier écart enregistré. Source rétablie dans le staging, contrôle de l’empreinte puis exécution physique sur l’original.

**M2a restauration.** 17/17 sur la source restaurée. Comparer les signatures du modèle réel à m1a-fp.

**M2a oracle réel.** [Signatures identiques à M1a](data/muse-parity.txt) sur l’ensemble des scores et des états définis plus haut. KL nulle sur ces distributions. La commande CLI de 523 IDs sollicite une queue de 11, donc le noyau modifié. Vérifier ensuite le profil instrumenté DFlash2 sur le cas M5-00.

**m2a binaire.** Compilation moteur et sonde effectuée, [empreintes](data/builds.txt), contrôle numérique CLI 523 IDs égal à m1a ([données](data/logits.txt)). Vérifier le bridge et les passes actives sur M5-00.

**M2a bridge.** [Signatures 340/24 identiques](data/m2a-profile.jsonl). M1a actif sur les projections de 128 lignes avec 49,2 % des compteurs détaillés de début dans 64×2. Le noyau split8 modifié représente 90,6 % des compteurs de la suite. 21/28 acceptées, 3 blocs et 6 commandes de suite, pression transitoire 2. Binaire moteur 3,56 s, sonde 3,21 s. Comparer les moteurs non instrumentés M1a et M2a sur le protocole enregistré M2.

**M3 activation des contrôles.** Comparer M1a et M3 seuls avec l’injection d’activations visuelles reproductibles, aux positions 0/63/64/127/128 d’un préfixe de 129 IDs et une continuation, via `TB_MUSE_QMM_PROBE="$M" blood test lfm3/muse_probe_tests.blood -k "Muse vision probe" --release --timeout 400 --show-output`. Mesurer le delta `current_allocated_size()` au chargement du modèle dans le même test. Ce test contrôle l’injection après l’encodeur, pas l’encodeur lui-même. Vérifier la réutilisation des tampons en AR et avec assistant et caractériser une mutation qui garde deux sorties simultanées en alias.

**M2a pilote.** [Deux paires par cas](data/m2a-pilot-df.jsonl) M1a/M2a, 4/4 comparaisons strictes. Texte 340/64, décodage 60,02 → 61,93 jetons/s (+3,21 % apparié), total 3275 → 3232 ms. Code 657/64, 57,83 → 58,99 (+2,07 %), total 5112 → 5097 ms. Pas de modification significative du préfill et de la mémoire dans cette comparaison. Dérive du contrôle et signature des sorties identique entre les deux prompts synthétiques malgré les tailles différentes. Conserver en composition, non concluant comme gain isolé. Compléter par des scénarios conversationnels réellement différents.

**M3 vision référence.** 1/1 test exécuté sur M1a. Vérifier les deux vecteurs complets et les deux états vivants sur M3.

**M3 injection.** [Même 129/1 puis reprise](data/muse-parity.txt) sur le checkpoint réel, scores et états identiques. 1/1 test par bras. Le delta d’allocation Metal au chargement passe de 10 657 382 400 à 10 645 979 136 octets, soit exactement −10,875 Mio comme prévu. Le test négatif fait volontairement partager par Q et la porte la même adresse dans la copie jetable. Vérifier la détection sur les mêmes deux signatures avant de restaurer les liaisons et de contrôler le modèle entier.

**M3 sensibilité.** Le mutant de l’alias Q/porte produit des scores finis, mais modifie les quatre signatures de contrôle comme attendu. Liaison d’origine restaurée. Lancer les trois contrôles indépendants d’injection, voie de secours et modèle avec assistant sur la source restaurée.

**M3 restauration.** 1/1 test, quatre signatures conformes à M1a et −10,875 Mio à nouveau, voir muse-parity.txt.

**M3 secours.** 1/1 test, huit marqueurs identiques à M1a sans TensorOps, voir muse-parity.txt.

**M3 scores et états.** 1/1 test exécuté AR et DFlash2, mêmes 20 marqueurs que M1a sur [21 619 136 composantes et 106 430 464 octets d’état](data/muse-parity.txt). Le coût en allocation est réduit et l’alias invalide détecté. Garder pour composition. La spécialisation du grand kernel M2b décode en commun les lignes r et r+8 de chaque tuile 16×32, sans modifier la barrière, l’opérande coopératif ni l’ordre de somme. Pilote M1a/M3/M23 sur les cas prévus par M1, M23 combine M1a, M3, M2a et M2b. Avant les mesures, même oracle de M2 sur M23, cas d’injection et contrôles de CLI/bridge sur les deux binaires. Nouveau contrôle M2b du décalage d’adresse pour les 256 couples et des 9 taux.

**M23 composant.** 17/17 sur M5. CBMC 9 × 172 obligations sur verify_muse_qmm, 4/4 témoins. Le kernel regroupe au plus 256 threads, la dernière paire touche bien les indices 255 et 511 du bon demi-tampon. Contrôles de l’injection et du modèle actif avant pilote.

**M23 injection.** Scores et caches identiques sur les deux signatures de A M1a, contrôle physique dans muse-parity.txt.

**M23 scores et états.** 1/1 test exécuté et 20 marqueurs identiques à M1a sur M5, y compris les 15 lignes de proposition et 16 de vérification à chaque préfixe avec assistant.

**M3 CLI.** 523 entrées sur M3, égalité de tous les logits avec M1a (logits.txt). Garder la même référence non instrumentée pour le contrôle en bridge.

## M5-Q2 — Tuiles du vérificateur de Qwen4

**Question.** Pour Qwen4 normal, peut-on encore réduire le coût des projections en vérification exacte du MTP1 avec le kernel de la version Blood ?

### Avant l'essai

- [N06, N46, N60](../2026-12-26/nightshift/EXPERIMENTS.md), M5-00 et Q1. N60 limite le nombre d’accumulateurs à quatre au lieu de seize pour les matrices K5/K6. Le nouveau profil montre que la variante à deux lignes passe 25,2 % des compteurs détaillés post-premier delta dans K5, avant même la tête. La condition d’activation habituelle (ancre + une proposition) est connue au début du kernel. Regrouper exactement deux lignes et retirer les gardes des lignes 3 et 4 sur le chemin où le nombre est garanti. Garder les autres profondeurs et le repli exact de N06. Aucun TensorOps de préfill sur les vérifications, pas de changement dans les choix de l’échantillonneur.
- Q2a, sélectionner le patron complet BT=PT=2 dans moe_qmv_mul1_batch_entry de nano_projection_batch.blood pour la compilation Qwen VERIFY et m.batch == 2. Vérifier les gardes de taille 1/2/3/4/5, les tuiles non spécialisées et le maintien de la seule grille y=1. Le cas de profondeur 2 (3 lignes) est candidat Q2b si la prédiction de profondeur 1 s’avère rentable, sinon auditer avant spécialisation. Examiner le coût de compilation et les contraintes de registres si l’ajout au même pipeline prive de l’avantage attendu. Réduire les couplages avec les matrices Nano, sur leur chemin SIMT distinct.
- Référence A M5-00, modèle standard Qwen4 et tête compacte isolée de clé 8160e75f…, BLOOD 0.0.24. `tools/proofs/verify_qwen_bt4.sh` sur les expressions de masquage/d’indices, échantillonnage et CBMC symbolique conservant toute la portée précédente. `TB_QWEN4_CHECKPOINT="$Q" blood test lfm3/q4_verify_projection_tests.blood lfm3/q4_verify_tests.blood -k "Qwen MTP" --release --timeout 900 --show-output` avec analogues sur les deux capacités 2048 et 8192 avant activation, dont rejets, cache et continuation. Mutant ciblé sur la deuxième ligne. Même contrôle CLI A de 523 et profil du bridge MTP1, puis pilote A/Q2a deux paires AR assistées `--compact-head "$QH" --case text:454:64:0 --case code:1245:32:0` contexte 2048. Débit de vérification MTP, pas un gain de préfill attendu. Cinq paires sur la composition retenue.

### Résultats — 2026-12-27

- Préenregistré sur le chemin vérifié de Qwen4 normal uniquement.

**m23 binaire.** Compilation moteur et sonde effectuée, [empreintes](data/builds.txt), contrôle numérique CLI 523 IDs égal à m1a ([données](data/logits.txt)). Vérifier le bridge et les passes actives sur M5-00.

**M23 profil.** [Même 340/24](data/m23-profile.jsonl). Moteur 3,42 s. Contrôle du bridge M23, même 21/28 en trois blocs. 64×2 présent à 51,8 %, 32×2 à 15 %, 32×1 à 11,3 %. Pression 2 transitoire, même nombre de dispatchs et de commandes que M2a. Précontrôles en AR et avec assistant pour M3 et M23 contre M1a 340/8 par un tour strict du banc avant les mesures.

**M23 et M3 bridge AR.** [Deux paires strictes à 340/8](data/m23-check-ar.jsonl) conformes à M1a. Vérifier DFlash2 séparément.

**M23 et M3 bridge DFlash2.** [Deux paires strictes à 340/8](data/m23-check-df.jsonl) conformes à M1a. Pilote M1a, M3, M23 sur les cas longs annoncés.

## M5-N3 — Conservation des états après un refus MTP

**Question.** Peut-on arrêter de recalculer la partie acceptée d’un lot MTP sur Nano, sans changer l’état GDP ni le tirage ?

### Avant l'essai

- [24, 23 et 22 sur les vérifications](../2026-12-18/nano-verification-et-acceptation-mtp.md), [N25 et N30](../2026-12-26/nightshift/EXPERIMENTS.md) et M5-N2. Sur 42 blocs de texte à profondeur 1, 22 rejets. L’implémentation actuelle copie le GDP avant tout calcul. Après une erreur, elle restaure ce GDP puis soumet à nouveau les 40 couches sur le préfixe conservé. N30 vérifiait la version avec rejeu sur les deux checkpoints, pas la rétention des résultats dans les kernels Blood natifs.
- Variante N3a sur N1b. Conserver les états juste après l’ancre, et après la première proposition si la profondeur atteint 2. Le noyau np_gdp_batch possède déjà l’historique tournant (3 × 16896 F32 par couche) et la matrice finale de chaque tête (24 × 128 × 64 F32 par couche). Écrire les instantanés au même moment. La voie ordinaire n’en écrit pas. Le premier instantané remplace celui de départ. Le deuxième n’est alloué que si trois entrées sont réellement vérifiées. En cas de rejet, blit du seul instantané utile au lieu de restaurer puis rejouer. MQA n’écrit qu’au-delà du curseur conservé. Maintenir les mêmes positions revalidées dans le draft. Préserver la voie SIMT des tirages couplés et les mêmes choix de matrices que le préfill de vérification glouton.
- Contrôler les 32 positions GDP et 8 MQA, les limites d’une à trois entrées, la taille et la sélection des instantanés, les erreurs, les profondeurs changeantes et le retour à l’état normal. Extraire les calculs d’adresse et tester CBMC et les sanitizers sur les bornes. Muter le choix de l’instantané, exiger un échec du témoin de rejet puis restaurer. `TB_NANO_COUPLED_TEST_CHECKPOINT="$N" blood test lfm3/nano_mtp_tests.blood --release --timeout 900 --show-output` avec oracle séquentiel strict sur les logits et chaque état plus la suite. Compléter sur la voie gloutonne par comparaison au préfixe recomputé, y compris les clés et valeurs du draft et sa prochaine proposition. Contrôler la voie de préfill inchangée, N1 et CLI 128. Si le MPP diffère du calcul SIMT pour le MTP glouton, caractériser la divergence et privilégier le chemin exact tant qu’un gain conséquent dans le budget demandé n’est pas établi.
- Conditions M5-00, N1b et N3a sur QAD. Même pilote que N2 en MTP1 puis 2 après contrôle d’identité et des diagnostics Metal. Distinguer les scénarios avec et sans rejet et le contrôle AR. Examiner séparément le coût d’une spécialisation des projections sur les deux ou trois lignes du vérificateur, en fonction de Q2. Pas de publication ni de changement des options par défaut avant qualification.

### Résultats — 2026-12-27

- Préenregistré. Référence N1b conservée dans son propre instantané.

**M23 pilote AR.** [8/8 comparaisons strictes, deux paires par cas](data/m23-pilot-ar.jsonl). M1a → M3 → M23, préfill texte 650/32 169,76 → 168,95 → 179,80 jetons/s et code 1449/24 159,03 → 158,34 → 167,50. TTFT 3829 → 3848 → 3615 ms et 9114 → 9156 → 8652 ms, totaux 8078 → 8127 → 7958 ms et 12318 → 12414 → 11904 ms. Décodage AR 7,30 → 7,24 → 7,14 et 7,18 → 7,06 → 7,07. Pic 10300 → 10286 → 10288 Mio. M3 seul dans la dérive au niveau du débit, bénéfice mémoire réel. M23 gagne environ 5–6 % par rapport à M1a en préfill sur ces cas, le contrôle du débit AR (mêmes noyaux après préfill) invite à confirmer la composition contre A sur sorties plus longues. Poursuivre le pilote DFlash2 après les premiers contrôles de Q2.

**Q2a préparation.** Staging isolé depuis A, seule modification de production dans nano_projection_batch, contrôle renforcé dans q4_verify_projection_tests sur des sommes non nulles, les gardes et deux matrices de plus dont 8192 × 2048 K5. Profil HOME isolé et copie validée de la tête normale via compact_head.parse/stage pour les tests de poids.

**Q2a composant.** 2/2 tests CPU/Metal, oracle face au chemin complet. 2 621 440 contrôles de tuiles/voies exécutés sous ASan et UBSan dans verify_qwen_bt4.sh sans paramètre. Le premier appel n’a pas activé la section CBMC. Relancer avec `--cbmc` pour la vérification symbolique (répétition des contrôles sanitaires induite par le script). Pour la mutation réduire la spécialisation à une seule ligne et exiger la détection de la sentinelle à la seconde.

**Q2a preuve et mutation.** 99/99 obligations sur les largeurs, masques, offsets et réductions pour 1..4 entrées, K2..K6, lignes 128..8192 et colonnes 128..248320 alignées à 128, témoins 5/5 et sanitizers réussis. L’omission de la seconde ligne est détectée dans le test de projection (1/2 passe). Restaurer le fichier du staging, contrôler son identité avec la version de travail et exécuter les deux capacités. Le cas au-delà du préfixe dense sera demandé explicitement pour 8192.

**Q2a restauration.** 2/2 tests sur la spécialisation à deux lignes. Vérification du modèle standard sur les deux capacités.

**Q2a contexte 2048.** 1/1 test sur Qwen4 normal, neuf couples lignes/conservation, 28 rangées de logits avec continuation et états actifs identiques au séquentiel.

**Q2a contexte 8192.** 1/1 test exécuté avec TB_QWEN4_SPARSE=1 en 22,7 s environ. Les neuf cas courts puis le cas à 2050 jetons, quatre lignes et deux conservées donnent 31 rangées de logits parmi lesquelles 28 communes au test court. 59 × 248 320 = 14 650 880 composantes comparées au total, avec égalité des états couverts et continuation après les rejets. Contrôle du bridge et de la vitesse à suivre.

**N3a prêt pour les contrôles.** Conservation dans le noyau avant de passer à la ligne suivante, MQA par curseur. L’instantané additionnel de profondeur 2 fait 31 653 888 octets et n’est alloué qu’à la première vérification de trois entrées. Oracle sur n = 2/3/1/2, tous les préfixes conservés, essai de changement de profondeur 2 → 1 et de la voie sans sauvegarde. Comparer les signatures du modèle glouton recalculé et les scores/états séquentiels du mode couplé.

**N3a contrôle interrompu.** Le premier appel combiné a atteint le garde-fou de +3 Gio de swap à 13,71 s, pression 2, swap 3963 → 7247 Mio, retour à 3888 Mio après extinction du groupe de test. Aucune parité revendiquée. Les deux tests physiques du même fichier ouvraient chacun le 95B avec la même variable, sans garantie du sérialiseur de Blood. Partager explicitement un seul modèle, le réinitialiser et enchaîner les scénarios avec un filtre unique. Le surcoût théorique de la variante ne peut expliquer à lui seul ces 3 Gio. Conserver les mêmes limites et contrôler les pressions. Journal .bench/logs/n3a-reject.jsonl.

**N3a contrôle unifié.** 1/1 test exécuté avec un modèle, pression maximale 1, swap plafond 3872,12 Mio et temps entre 7,5 et 9 s. Cinq fermetures forcées de profondeur 1 ou 2, identiques à la trajectoire séquentielle couplée, puis huit reprises gloutonnes identiques au rejeu (logits de la dernière ligne et continuation, historique et état GDP, prefixe MQA, K/V du draft, vecteur précédent et prochaine proposition). Les deux variantes normales conservent leurs propres arithmétiques. Muter le choix du deuxième instantané après acceptation de la première proposition, vérifier l’échec du cas profondeur 2/rejet 1. Puis restaurer et exécuter les tests du fichier et le témoin N1a sur le chemin inchangé.

**N3a mutation.** 0/1 avec la mauvaise adresse à la seconde profondeur. Blood ne donne que le type metal.Error, donc échec détecté mais cause pas encore isolée. Ajouter le couple profondeur/rejet au journal en cas d’état différent et répéter la mutation sur la seule copie pour vérifier que l’erreur vient bien de la comparaison des états et non d’un défaut d’encodage.

**N3a mutation confirmée.** Message de comparaison à la profondeur 2, rejet 1 dans .bench/log/n3a-mutant2.log, cas attendu, puis restauration bit à bit du fichier.

**N3a restauration.** Les tests de nano_mtp_tests exécutés sur le modèle unique passent sur la source restaurée. Même contrôle complet N1a sur le chemin de préfill et de génération AR.

**N3a contrôle AR.** 8/8 tests ciblés après correction, puis 1/1 sur l’oracle N49 de 148 marqueurs. [38 797 312 composantes et 4 835 344 384 octets d’état identiques](data/nano-parity.txt) sur l’AR et le préfill de contrôle. Pression transitoire 2 pendant le test complet, swap stable. Poursuivre la preuve d’adressage et les contrôles MTP puis le pilote production, sans tirer de débit des tests d’intégrité.

**q2a binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 523 que A. Lancer le profil MTP1 avec le cas 454/16 du protocole M5-00.

**Q2a bridge.** [523/16, mode MTP1](data/q2a-profile.jsonl). Mêmes 5/9 acceptés, signatures et grille que M5-00. Après le premier delta, sur 93 commandes et 19177 dispatchs, 24,1 % des temps détaillés dans la projection K5, 6,9 % dans K6 et 23,1 % dans les experts K2. Construits en 3,87 s (release) et 3,30 s (sonde). La comparaison du débit exige les modes non instrumentés et la tête compacte de référence. Préparer pilote après la preuve N3a.

**N3a bornes.** `CBMC=…/cbmc tools/proofs/verify_nano_gdp.sh` 80/80 obligations, 5/5 témoins et contrôles Clang ASan/UBSan des couches extrêmes. Adresses linéaires des 3 historiques et du dernier état vérifiées sur 24 têtes × 256 voies × 128 entrées × 32 positions GDP et 1..3 lignes, choix à la fermeture après première ou seconde ligne. Le test CPU établit séparément la correspondance des 40 couches avec leurs positions GDP. Ne prouve ni le compilateur MSL, ni les calculs FP32, ni le modèle.

**Q2a pilote MTP1.** [Deux paires par cas sur la même tête compacte](data/q2a-pilot-mtp1.jsonl). Signatures 4/4 conformes. 523/64, décodage 37,83 → 38,75 jetons/s (+2,42 % apparié), préfill 277,36 → 277,35, durée 3556 → 3516 ms. 1319/32, 44,03 → 45,05 (+2,32 %), préfill 266,04 → 266,31, durée 5667 → 5646 ms. Pic 11906,30 → 11906,45 Mio. Deux contrôles A cohérents, candidat prometteur conservé en composition. Ne pas additionner ces résultats à ceux de Q3. Pour Q2b étudier la largeur 3 seulement si la profondeur MTP2 le justifie.

**n3a binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 128 que n1b. Lancer le profil MTP1 avec le cas 64/12 du protocole M5-00.

## M5-Q3 — Hyperconnexions de Qwen4 sur deux tokens

**Question.** Les hyperconnexions peuvent-elles lire leurs deux lignes de vérification ensemble sans modifier la réduction ?

### Avant l'essai

- [Fusions HC du 6 décembre](../2026-12-06/qwen4-decodage-et-kernels-exl3.md), [N06, N47 et N60](../2026-12-26/nightshift/EXPERIMENTS.md) et M5-Q2. Les modes MTP ont besoin du même ordre que le chemin unitaire. Le calcul hc_up_mix_batch de préfill est explicitement exclu de la vérification pour ses écarts sur M5. Dans Q4Ops.mix_rows le groupe y pointe encore vers une seule ligne et recharge les mêmes poids FP16 pour chacune. Le profil de Q2a donne environ 18 % du coût de fin de requête à hc_down et hc_up_mix. Les essais N47 portaient sur une tuile 8×8 de préfill. Les présentes projections s’appliquent aux deux lignes du seul vérificateur.
- Q3a pour 2 lignes, partager chaque poids FP16 lu entre les deux entrées FP32 de la paire, dans les deux sens et pour la porte. Garder la réduction physique à 8 SIMD pour down et pour la porte, une SIMD par sortie pour up, les mêmes contrats de FMA, le même sigmoid et les additions dans le même ordre. Tester sur les formes finales avec ou sans porte. Le reste des longueurs emploie la référence. Q3b si le code vectorisé augmente les registres ou dégrade le temps du produit, examiner séparément chaque passe et les opérations sur les deux lignes avant de trancher.
- Q2a comme référence de travail, A pour la composition finale. Tests Metal avec TB_QWEN4_HC=1, comparaison aux deux lignes envoyées séparément, gardes après les sorties et sur les portes en lecture finale. Adapter verify_qwen_hc et tester l’oracle en changeant une ligne. Puis procédures de Q2a sur Qwen4 normal (contexte 2048 et 8192 dont 2050 actifs, logits et états). CLI, profil MTP1 avec sonde détaillée du même cas. Pilote apparié Q2a/Q3a sur les mêmes deux requêtes que M5-Q2 et confirmation sur la composition retenue. Même régime thermique et mêmes limites, poids inchangés.

### Résultats — 2026-12-27

- Préenregistré. Aucun chiffre sur la nouvelle variante.

**N3a bridge.** [Même 124/12, 4 sur 6 acceptations qu’en M5-00](data/n3a-profile.jsonl). 325 → 261 commandes après le premier delta, dont 6 sauvegardes initiales en moins et 2 rejeux de 29 commandes éliminés. Cette différence est celle attendue sur le même trajet. 10650 dispatchs restants, dont 25,9 % du temps détaillé MPP K6 et 23,7 % K2. Pression nominale dans la sonde, binaires en 4,68 s et 3,26 s. Vérifier également l’identité sur profondeur 2 et sur AR avant les pilotes à deux paires par profondeur.

**N3a MTP2.** [Comparaison stricte du tour court](data/n3a-check-mtp2.jsonl) avec N1b conforme.

**N3a AR.** [Comparaison stricte du tour court](data/n3a-check-ar.jsonl) avec N1b conforme. Comparer les modes 1 et 2 puis AR selon N3.

**N3a MTP1.** [Deux paires](data/n3a-pilot-mtp1.jsonl) dans chaque cas N2, 4/4 conformes. 204/64, décodage 13,29 → 17,16 jetons/s (+29,15 % apparié), préfill 71,39 → 71,37, durée 7601 → 6532 ms. 324/64, décodage 19,95 → 20,12 (+0,88 %), préfill 93,99 → 94,61, durée 6607 → 6557 ms. Pic 13020 Mio inchangé. Le code à forte acceptation paie très peu de rejeux. Candidat conservé pour MTP1, qui reste plus lent que le mode classique en N2. Aucun changement de défaut.

**N3a MTP2.** [Deux paires](data/n3a-pilot-mtp2.jsonl) dans chaque cas N2, 4/4 conformes. 204/64, décodage 10,84 → 15,26 jetons/s (+40,75 % apparié), préfill 71,61 → 71,69, durée 8661 → 6976 ms. 324/64, décodage 21,41 → 22,36 (+4,41 %), préfill 93,38 → 94,43, durée 6414 → 6251 ms. Coût du deuxième repère visible au pic, 13020 → 13051 Mio. Le contrôle N1b sur code est plus rapide que le précédent N2 à 20,36. Comparer à l’AR sur la composition finale. Pas d’activation automatique.

**N3a contrôle AR.** [Deux paires](data/n3a-pilot-ar.jsonl) dans chaque cas N2, 4/4 conformes. 204/64, décodage 23,03 → 23,08 jetons/s (+0,23 % apparié), préfill 72,34 → 72,28, durée 5557 → 5553 ms. 324/64, décodage 21,61 → 21,56 (−0,20 %), préfill 97,30 → 97,18, durée 6248 → 6257 ms. Pic 12912 → 12913 Mio, aucun second repère. Contrôle cohérent. Conserver N3a (MTP1 et MTP2), mode par défaut inchangé. Sur code MTP2 passe légèrement devant AR dans ces pilotes séparés, à confirmer en paires sur le même binaire. Sur texte le gain de MTP n’atteint pas le débit classique.

**Q3a HC.** TB_QWEN4_HC=1, `blood test lfm3/q4_hc_tests.blood --release --timeout 180 --show-output` dans le stage Q3a (Q2a + q4_ops et q4_hc_tests). 2/2 dont 128 longueurs du down de préfill inchangé. Pour t=2, envoi des deux entrées à comparaison parmi trois lignes indépendantes du kernel scalaire ; 2×(512 actives + 4096 sorties), 8 portes non finales, finitude et bits identiques, sentinelles sur la troisième ligne et la porte finale. Vérifier la détection d’une faute sur la deuxième entrée.

**Q3a mutation.** Lecture de la première active à la place de la deuxième dans le stage, échec ciblé `hc_check_pair:88`, 1/2. Fichier rétabli et comparé à l’original. Refaire le test physique.

**Q3a restauration.** 2/2 sur source rétablie.

## M5-L1 — Produits TensorOps de LFM3 sur des blocs K128

**Question.** Peut-on mieux alimenter les unités matricielles du préfill LFM3 en anticipant ou en regroupant les lectures des tuiles ?

### Avant l’essai

- [Profils N03](../2026-12-26/nightshift/PROFILES.md), [N77](../2026-12-26/nightshift/EXPERIMENTS.md) et M5-00. Les projections MCG de 128 lignes avec quatre SIMD, une unique partition K et 32 colonnes expliquent environ 72 % du temps détaillé d’entrée en 5 bpw. N77 a testé une hauteur de pas mémoire de 40 et la décomposition des décalages en mots étroits. Ne pas répéter ces variantes. Dans `engine/patches/exl3/mpp.blood`, chaque pas K=16 fait deux lectures dans le paquet, quatre décodages MCG, une barrière et une multiplication. Les tuiles matérielles S=2 et les lots réduits ont un ordre différent à conserver. Commencer sans augmenter PREFILL_CHUNK, sans toucher aux sommes et sans mémoire permanente supplémentaire.
- L1a, R=4 S=1, précharger les mots du pas suivant avant traitement des mots courants pour séparer la latence des lectures globales de leur consommation. Faire le tour de fenêtre sans lecture spéculative hors bornes, conserver le cas K=7 avec éventuel troisième mot, mesurer le code AIR et le vrai kernel. L1b regrouper deux pas successifs dans un tampon commun double de 4096 octets (contre 2048), garder deux opérations TensorOps consécutives du même format, une seule barrière par paire, et évaluer le cumul avec la prélecture selon L1a. L1c si utile, étendre le descripteur à K=32, condition absolue d’identité FP16 ou nouvelle qualification KL avant toute activation.
- Référence A, Blood 0.0.24, mêmes poids LFM3 5 bpw et DFlash2, 8 bpw si déjà sur la machine. Oracle Metal différentiel sur les cinq taux 4 à 8, largeurs 65 à 128, K court et long, remplissage, gardes, erreurs de buffer ; contrôler les entrées, adresses et alternance avec CBMC sur les expressions extraites du source et provoquer une mutation. Pour le modèle comparer toutes les valeurs finies des logits et les états vivants après préfixes à la frontière des blocs, continuation et chemin de vérification. Vérifier la CLI au minimum à 512, le profil bridge text:454:12:0 et le chemin DFlash2, puis deux paires par taille (512 et 4096 vers 12 ou 16 jetons, contexte 8192 identique dans la paire, ordre AB/BA). Selon les résultats, confirmer l’ensemble sur 5 paires, modes AR et DFlash. Cibler la pression mémoire, les propriétés physiques des pipelines, les éventuelles régressions et les chemins courts inchangés.

### Résultats — 2026-12-27

- Préenregistré avant prototype. Aucune mesure des nouvelles variantes.

**M23 DFlash2 ×15.** [Deux paires par cas](data/m23-pilot-df.jsonl), M1a/M3/M23, 8/8 signatures comparées identiques. M1a → M23, 650/32 préfill 171,50 → 176,35 (+2,84 %), TTFT 3791 → 3686 ms, durée 4466 → 4327 ms, décodage 45,97 → 48,41 (+5,45 %). 1449/24 préfill 159,92 → 164,68 (+2,99 %), TTFT 9062 → 8799 ms, durée 9530 → 9281 ms, décodage 49,21 → 47,89 (−2,67 %). Pic 11718 → 11706 Mio. M3 seul −0,83/−1,43 % en préfill, −0,65/+0,45 % en décodage. Contrôle M1a en décodage texte de 47,68 à 44,26, M3 de 48,41 à 43,01. Fin du service mediaanalysisd pendant la série, charge système et accès à un arborescence de fichiers locale transitoire, aucune autre inférence. Le gain préfill semble cohérent, décodage non concluant. M23 conservé pour comparaison globale, examiner la branche de vérification sur de vrais prompts et des sorties plus longues avant de juger.

**Q3a vérificateur.** Lancement direct refusé (script en mode 0644). Le relancer via `/bin/sh tools/proofs/verify_qwen_hc.sh`, sans modifier le mode du dépôt.

**Q3a adresses.** CBMC 6.11.0, 76 obligations satisfaites, 5/5 témoins dont la dernière sortie et dernière porte de la paire, aucune branche inaccessible signalée. Adresses et emplacements de réduction, tous groupes et voies, 1..128 pour l’ancien down par tuiles et t=2 pour les nouveaux kernels, sans preuve flottante ni du compilateur GPU. Inventaire mis à jour.

**Q3a court.** La comparaison physique MTP aux sorties AR et à la continuation passe au contexte 2048, sur la variante normale et sa tête compacte. Passer au cas long.

**Q3a modèle.** Cas long 8192 dont 2050 actifs, puis vérification des états et de la continuation, 1/1 réussi comme le test à 2048. Même décompte et oracle que Q2a sur Qwen4 normal. Aucune divergence de logits détectée sur ces préfixes.

**q3a binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 523 que A. Lancer le profil MTP1 avec le cas 454/16 du protocole M5-00.

**Q3a bridge.** [523/16, 5 sur 9 propositions](data/q3a-profile.jsonl). Signatures A vérifiées, 93 commandes et 19177 dispatchs après premier delta. Les deux kernels de paire sont employés à 6,4 et 6,1 % du temps de sonde. Même tête compacte normale. Lancer le pilote par rapport à Q2a.

**Q3a pilote MTP1.** [Deux paires par cas](data/q3a-pilot-mtp1.jsonl) 4/4 conformes. 523/64, décodage 38,44 → 40,47 jetons/s (+5,29 % apparié), préfill 277,65 → 277,28, durée 3527 → 3448 ms. 1319/32, 45,28 → 47,20 (+4,23 %), préfill 266,76 → 266,68, durée 5634 → 5608 ms. Pic 11906 Mio inchangé. Prometteur conservé dans la composition, confirmation globale requise. Q3b sans objet pour le moment.

**L1 oracle sur A.** `TB_LFM3_MPP=1 blood test lfm3/mcg_tests.blood --release --timeout 180 --show-output` sur Apple M5, 1/1. MM TensorOps comparé au QMM SIMT sur des vecteurs de la base (un poids isolé, ordre de somme sans incidence), 60 formes, 96 colonnes, 128 et 2048 lignes, 5 taux, longueurs 65/95/96/97/127/128. 583680 valeurs FP16 finies identiques et gardes après chaque lot, dix rejets des entrées trop petites. Les contrôles de référence et de variante exigeront un pipeline MPP présent. Pas de LFM3 8 bpw local dans Models ou les instantanés HF, taux K8 couvert par le test du composant. Outil Metal sous le répertoire développeur de Xcode pour les inspections AIR, à distinguer du binaire diagnostic nommé metal.

**L1 parcours de référence.** `TB_LFM3_PROBE=1 TB_LFM3_CHECKPOINT="$L" TB_LFM3_DRAFT="$LD" blood test lfm3/prefill_probe_tests.blood --release --timeout 450 --show-output` sur A avec instrumentation tests seule, 1/1. [Signatures de référence](data/lfm-reference.txt), [contrôles différentiels](data/lfm-parity.txt). Contexte 1024, mode .Full avec MPP obligatoire, préfixes AR 64/65/127/128/129/255/256/257/512/523 et DFlash2 ×3 65/128/257/512. Chaque préfixe et sa continuation (après un bloc spéculatif en DFlash2) donne une ligne de 128000 logits contrôlés finis, soit 3584000 valeurs et 304756736 octets actifs contrôlés de convolution, KV globaux/glissants et cache FP16 de l’assistant. Comparer les signatures des bits, les nombres et positions sans tolérance. CLI A avec `--tokens` 512 IDs (197i+35 mod 128000) `--context-length 2048 --generate 0 --logits fichier --timings`, puis même entrée pour chaque variante.

**L1 CLI A interrompue.** Option --context-length inconnue du point d’entrée LFM3. Aucun chargement. `engine/src/main.blood:313` fixe la capacité au prompt plus génération, soit 512 pour cette CLI. Retirer cette option pour tous les binaires comparés. Le bridge garde son propre réglage.

**L1 CLI A.** Capacité 512, 128000 logits finis, top-1 3279, SHA-256 0d0dc6af… identique à la référence en mode .Full au même préfixe. Inspection AIR de référence prévue avec le compilateur de Xcode et le même mode sans fast-math.

**L1a AIR A.** Compilateur Apple metal 32023.928, air64-apple-darwin27.2.0, `metal -std=metal4.0 -fno-fast-math -O3 -S -emit-llvm` sur MPP_MSL extrait. Examiner le corps spécialisé qmm_mpp_block_body, le point d’entrée seul est une enveloppe de quatre lignes. Variable w inutilisée dans la boucle interne d’origine.

**L1a composant.** 1/1 Metal sur les 60 formes du témoin. En AIR K=5, les deux charges initiales sont visibles, puis la paire conservée en tête du tour (phi de deux i32), deux nouvelles charges avant le décalage 64 bits, la barrière et le même opérateur de matrice. Une branche uniforme de fin s’ajoute à chaque tour, l’ordonnancement physique reste inconnu. Altérer temporairement le deuxième mot préchargé dans le stage pour tester l’oracle.

**L1a mutation.** Lecture du voisin au lieu du mot terminal du pas suivant, trap mcg_wide_case:62, 0/1 attendu. Rétabli dans le stage. Refaire le contrôle du composant puis la sonde et l’oracle de rollback à largeur 6.

**l1a restauré.** 1/1 composant Metal sur la version rétablie du stage.

**l1a modèle.** 1/1 sonde MPP, les 28 lignes et 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**L1a DFlash2.** `TB_LFM3_CHECKPOINT="$L" TB_LFM3_DRAFT="$LD" blood test lfm3/verify_parity_tests.blood --release --timeout 450 --show-output` 1/1. Pour 2 à 7 lignes et frontières glissantes, égalité des logits complets avec le calcul séquentiel et de la continuation après un rejet forcé, 33 lignes de 128000 valeurs.

**L1a binaire.** 3,64 s release et 3,21 s diagnostic, [empreintes](data/builds.txt), CLI 512/0 identique à A. Préparer `/bin/sh tools/proofs/verify_lfm_mcg.sh` (CBMC 6.11.0) pour l’initialisation et le pas suivant aux largeurs LFM3 et aux dimensions du test.

**L1a adresses.** CBMC 39 obligations satisfaites et 3/3 témoins, aucun résultat inatteignable signalé. Tous les groupes, voies, pas et deux mots pour K4..8 et les dimensions 128/2048/7680 × 96/512/2048/6144/7680. Extraction de l’adresse de départ, de celle du pas et de l’incrément ; lien sémantique avec les chargements sous hypothèse du contrôle de boucle MSL. Pas de preuve des calculs Metal eux-mêmes. Vérifier les profils AR et DFlash2.

**L1a AR.** [512/12](data/l1a-ar-profile.jsonl) signé comme A, trois chemins, référence et deux sondes.

**L1a DFlash2.** [512/25](data/l1a-df-profile.jsonl) signé comme A, 15/24 sur huit cycles. Temps GPU léger avant premier delta AR 224,79 ms, DFlash 242,54 ms. La sonde détaillée AR consacre 71 % du temps aux tuiles ciblées K=4,5,6. Pilote A/L1a aux longueurs de référence, contexte 8192.

**L1a pilote.** [Deux paires AR](data/l1a-pilot-ar.jsonl), 4/4 conformes. 512/12 préfill 2136,70 → 2246,08 jetons/s (+5,12 %), TTFT 240,30 → 228,57 ms, durée 351,32 → 339,18 ms. 4096/12 préfill 1942,64 → 2029,33 (+4,46 %), TTFT 2113,03 → 2022,75 ms, durée 2252 → 2162 ms. Décodage inchangé (+0,37 et +0,10 %), pic 2434 Mio. Retenir la prélecture, étudier L1b et sa composition avec L1a, en vérifiant les variantes sur mêmes oracles et deux durées.

**L1b variante.** Source de travail séparée .bench/source/l1b basée sur A. Regrouper deux lectures et décodages par voie avant une barrière commune, puis deux matmul 16 dans le même ordre. Deux banques, 1024 uint en R4S1. Mutation prévue sur le second pas.

**L1b composant.** 1/1 sur 60 formes GPU, AIR émis en conservant la boucle interne (un seul site statique d’opérateur dans la représentation intermédiaire, deux itérations demandées). Pas d’engagement sur le déroulage final du pilote. Mutation temporaire du décalage d’entrée du produit pour réutiliser le premier pas.

**L1b mutation.** Échec attendu mcg_wide_case:62, 0/1 après substitution de step à step+u pour le décodage et la multiplication. Source de stage restaurée, refaire le contrôle et les deux oracles de modèle.

**l1b restauré.** 1/1 composant Metal sur la version rétablie du stage.

**l1b modèle.** 1/1 sonde MPP, les 28 lignes et 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**L1b rollback.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l1b binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**L1b bornes.** `/bin/sh .bench/source/l1b/tools/proofs/verify_lfm_bank.sh`, extraction du placement des deux tuiles dans chaque banque, progression K et alternance. Entrées symboliques 128 à 7680 par pas de 128, tous les pas de boucle et 128 voies. 43 obligations satisfaites, 3/3 témoins pour CBMC 6.11.0. Pas de preuve des barrières ni de la synchronisation effective GPU.

**l1b AR.** [512/12](data/l1b-ar-profile.jsonl) signé comme A, trois chemins, référence et deux sondes.

**l1b DFlash2.** [512/25](data/l1b-df-profile.jsonl) signé comme A, même protocole que L1a. Pilote direct A/L1b avant examen d’une composition.

**L1b pilote.** [Deux paires AR](data/l1b-pilot-ar.jsonl), 4/4 conformes. 512/12 préfill 2141,01 → 2388,24 (+11,55 %), TTFT 239,78 → 215,02 ms, durée 351,67 → 326,12 ms. 4096/12 préfill 1941,60 → 2140,07 (+10,22 %), TTFT 2114,24 → 1918,40 ms, durée 2257 → 2057 ms. Décodage +0,71 et +2,85 % sur seulement 11 intervalles (chemin inchangé), pic 2434 Mio. Retenir en priorité le regroupement. L1c compare le même regroupement avec un opérateur TensorOps K=32, au lieu de deux K=16. Vérifier toujours 60 formes et parité des logits. L1ab précharge les deux jeux de mots, branchement uniforme avant le dernier groupe de deux pas. Préparer ensuite L1d à quatre pas et L1e à huit pas selon les résultats, protocole L1, ne pas dépasser 16 Kio partagés et une seule banque en lecture par groupe pendant une itération.

**l1c composant.** Oracle sur les 60 formes du témoin et 10 erreurs de capacité conforme, 1/1 Metal.

**L1c AIR et bornes.** Opérateur unique K=32, deux lectures de tuiles dans une boucle, double banque 4096 octets. Vérificateur de banque adapté, CBMC 43/43 obligations, 3/3 témoins pour les mêmes dimensions que L1b, test de mutation du placement déjà réalisé sur les deux tuiles en L1b.

**l1c modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l1c rollback.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l1c binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l1c AR.** [512/12](data/l1c-ar-profile.jsonl) signé comme A, trois chemins, référence et deux sondes.

**l1c DFlash2.** [512/25](data/l1c-df-profile.jsonl) signé comme A, même protocole que L1a.

**L1c pilote.** [Deux paires AR](data/l1c-pilot-ar.jsonl), 4/4 conformes. 512/12 préfill 2134,96 → 2588,89 (+21,26 % apparié), TTFT 240,46 → 198,44 ms, durée 352,39 → 309,70 ms. 4096/12 préfill 1940,57 → 2302,70 (+18,66 %), TTFT 2115,16 → 1783,47 ms, durée 2259 → 1923 ms. Décodage +0,60 et +3,00 % sur seulement 11 intervalles (chemin inchangé), pic 2434 Mio. Retenir la tuile 32. L1d64 et L1e128 poussent à 4 et 8 pas avec un seul produit. L1d16 garde le déroulage de 4 pas si le grand produit déçoit. L1ac ajoute la prélecture à L1c. L1ab a été préparé avant ce résultat, aucun lancement, priorité à la combinaison avec le meilleur K.

**l1d64 composant.** Oracle sur les 60 formes du témoin et 10 erreurs de capacité conforme, 1/1 Metal.

**l1d64 tuiles.** Extraction de la banque et de la progression (mêmes bornes L1b, 4 pas, descripteur K=64). CBMC a terminé sans échec, vérifier les nombres et témoins dans le journal.

**l1d64 modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l1d64 rollback.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l1d64 binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l1d64 AR.** [512/12](data/l1d64-ar-profile.jsonl) signé comme A, trois chemins, référence et deux sondes.

**l1d64 DFlash2.** [512/25](data/l1d64-df-profile.jsonl) signé comme A, même protocole que L1a.

## M5-Q4 — Experts K2 de Qwen4

**Question.** Le regroupement avantageux de deux tuiles MPP sur LFM3 peut-il accélérer le préfill des experts de Qwen4 normal ?

### Avant l’essai

- [Profils N03](../2026-12-26/nightshift/PROFILES.md), M5-00, M5-Q1, M5-Q3, M5-L1b/c. Après l’échec des opérandes coopératifs Q1, nouvelle preuve de mécanisme sur M5 avec L1c. Décodeur Mul1 et géométrie des groupes différents. Garder la prélecture, les chargements cycliques, les listes ordonnées et les quatre partitions de la référence. `engine/src/shared/grouped.blood`, `grouped_qmv_mul1_k2_mpp_opt` représente 34 à 39 % du temps d’entrée. Chaque SIMD lit une tuile 16×32 de poids et 16×16 activations par pas, puis se synchronise et lance un TensorOps. Le nombre de pas est un multiple de deux sur les dimensions validées (128..2048 alignées à 128, K réparti sur 4 SIMD).
- Q4a double banque de deux tuiles K16, assemblées en K32 à l’intérieur de chaque SIMD, sans changer l’ordre des sommes partielles. Les trois mots sont anticipés à chaque pas et les lignes absentes restent à zéro. Coût partagé 24576 octets par groupe contre 12288 octets. Q4b si besoin pour l’occupation, réduire à une banque de deux tuiles avec barrière SIMD explicite après usage. Q4c si nécessaire, conserver une moitié de banque indépendante par SIMD en transférant les activations directement au format coopératif ou mieux grouper la lecture des poids K2. Chaque adaptation et décision se fonde sur un diagnostic réel.
- Q3a comme témoin courant, A pour les contrôles de logits de préfill et la composition. Répéter les oracles Q1 sur la nouvelle géométrie (en particulier queues 1,15,16,17 et groupes répétés, sentinelles, `TB_QWEN4_GROUPED=1`, modèle réel normal 6 préfixes, continuation, états, comparaison à la version sans optimisation), petite dimension 128 en plus des dimensions réelles si absente. Adapter les vérifications source et CBMC pour les deux tuiles, tester une mutation. Même CLI 523 que A, profil 523/10 AR et MTP1 si pertinent. Pilote deux paires par cas Q3a/Q4 (523/32 et 1319/24 AR, contexte 2048), puis recomposition et validation MTP. Aucun calcul de la variante dérivée.

### Résultats — 2026-12-27

- Préenregistré avant prototype.

**L1d64 pilote.** 43/43 obligations, 3/3 témoins. [Deux paires AR](data/l1d64-pilot-ar.jsonl), 4/4 conformes. 512/12 préfill 2144,60 → 2699,38 (+25,87 % apparié), TTFT 239,37 → 190,32 ms, durée 351,26 → 302,62 ms. 4096/12 préfill 1941,79 → 2391,11 (+23,14 %), TTFT 2114,11 → 1717,52 ms, durée 2255 → 1859 ms. Décodage −0,36 et −0,71 % sur 11 intervalles (chemin inchangé), pic 2434 → 2432 Mio. Conserver L1d64 en priorité. Poursuivre L1e128 à deux banques de 8192 octets. L1d16, L1ab et L1ac préparés hors production, pas de mesure pour le moment. Pour viser la meilleure composition comparer la prélecture sur le K le plus favorable (L1ad64 ou L1ae128) directement à son équivalent sans prélecture.

**l1e128 composant.** Oracle sur les 60 formes du témoin et 10 erreurs de capacité conforme, 1/1 Metal.

**l1e128 tuiles.** Extraction de la banque et de la progression (mêmes bornes L1b, 8 pas, descripteur K=128). CBMC a terminé sans échec, vérifier les nombres et témoins dans le journal.

**l1e128 modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l1e128 rollback.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l1e128 binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l1e128 AR.** [512/12](data/l1e128-ar-profile.jsonl) signé comme A, trois chemins, référence et deux sondes.

**l1e128 DFlash2.** [512/25](data/l1e128-df-profile.jsonl) signé comme A, même protocole que L1a.

**L1e128 pilote.** 43/43 obligations, 3/3 témoins. [Deux paires AR](data/l1e128-pilot-ar.jsonl), 4/4 conformes. 512/12 préfill 2142,32 → 2765,78 (+29,10 % apparié), TTFT 239,64 → 185,73 ms, durée 351,88 → 297,86 ms. 4096/12 préfill 1941,40 → 2443,71 (+25,87 %), TTFT 2114,24 → 1680,59 ms, durée 2255 → 1821 ms. Décodage +0,10 et +0,61 % sur 11 intervalles (chemin inchangé), pic 2434 → 2432 Mio. Retenir en priorité le regroupement K=128, maximum commun de pas sur les formes alignées à 128, tester L1ae128 en face de L1e128.

**Q4a composant.** `TB_QWEN4_GROUPED=1 blood test lfm3/q4_grouped_tests.blood --release --timeout 900 --show-output` 1/1 sur les 24 cas physiques (128×128, 512×2048 et 2048×512, huit effectifs chacun). Sorties intermédiaires et finales contre le kernel témoin, gardes vérifiées. `GroupedMpp.new_qwen_opt` a compilé la nouvelle variante.

**l1ae128 composant.** Oracle sur les 60 formes du témoin et 10 erreurs de capacité conforme, 1/1 Metal.

**L1ae128 harnais.** Vérificateur de banque interrompu avant CBMC. L’ajout de la boucle initiale de prélecture change le nombre de boucles sur u (deux au lieu d’une). Vérifier maintenant les deux boucles en conservant une seule écriture par position, et vérifier aussi les pas d’anticipation de huit. Pas de modification du kernel.

**L1ae128 CBMC.** Vérificateurs de banque et préchargement adaptés sans contre-exemple. Consigner les décomptes à la lecture des traces.

**l1ae128 modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l1ae128 rollback.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l1ae128 binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l1ae128 AR.** [512/12](data/l1ae128-ar-profile.jsonl) signé comme A, trois chemins, référence et deux sondes.

**l1ae128 DFlash2.** [512/25](data/l1ae128-df-profile.jsonl) signé comme A, même protocole que L1a.

**L1ae128 pilote.** 43/43 obligations de banque et 44/44 d’anticipation, 3/3 témoins pour chaque. [Deux paires AR](data/l1ae128-pilot-ar.jsonl) face à L1e128, 4/4 conformes. 512/12 préfill 2770,45 → 2724,83 (−1,65 %), TTFT 185,42 → 188,55 ms, durée 297,39 → 300,54 ms. 4096/12 préfill 2443,20 → 2399,80 (−1,78 %), TTFT 1680,92 → 1711,32 ms, durée 1821 → 1852 ms. Mêmes 2432 Mio. Examiner l’IR pour évaluer la matérialisation des huit paires en attente et les instructions de prédication.

**Q4a adresses.** `/bin/sh .bench/source/q4a/tools/proofs/verify_qwen_grouped.sh` CBMC 127/127 obligations satisfaites et 6/6 témoins sur lignes/colonnes 128 à 2048 multiples de 128, quatre SIMD, jusqu’à 1024 paires, 256 experts, banque, prélecture et index de sortie, sous hypothèse d’un ID de paire valide. Égalité des résultats FP32 contrôlée séparément sur Metal, aucune preuve de synchronisation GPU. Muter le décalage d’entrée de la seconde tuile.

**Q4a mutation détectée.** 0/1 attendu, échec à la vérification des sorties brutes ligne 84. Source rétablie, relance du test dans le filtre élargi avec le modèle réel et contrôles d’intégration.

**q4a modèle.** Famille qwen_code_gap_tests exécutée puis contrôles physiques et réels sur la version normale, même protocole que Q1a. Vérifier les nombres de tests dans les résultats.

**q4a binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 523 que A. Lancer le profil AR 454/10 du protocole M5-00.

**q4a bridge.** [523/10, AR](data/q4a-ar-profile.jsonl). Signatures A vérifiées. Pilote apparié face à q3a.

**Q4a correction du contrôle modèle et interruption.** Le stage dérivé de Q3a n’avait pas intégré la fin de q4_verify_tests.blood ajoutée pour Q1. 4/4 contrats, mais 1/1 seulement pour le filtre groupé, qui n’a donc couvert que le composant. La note générée « modèle » ci-dessus est invalide pour cette première passe. La CLI réelle 523 et le [bridge AR](data/q4a-ar-profile.jsonl) ont bien été comparés à A. [Pilote interrompu](data/q4a-pilot-ar-interrupted.jsonl) pendant le témoin, chiffres non utilisés, aucun débit de cette première exécution n’est retenu. Copier le test manquant sans modifier le code des binaires. Vérifier 2/2 avec comparaison des 6 préfixes et états sur modèle, exiger explicitement le décompte, refaire le profil après l’oracle puis le pilote sous de nouveaux noms.

**L1ae128 audit et adaptation.** L’AIR K5 ajoute `alloca [8 x <2 x i32>]` indexé dynamiquement, deux écritures et une lecture dans cette structure ; 329 lignes pour le corps contre 278 pour L1e128, activation confirmée K5/K4/K6 dans le profil. Aucun coût de copie hôte ni de commande de plus. Le dernier compilateur matériel peut encore éliminer l’allocation, donc il s’agit d’une piste. L1f corrige cette adaptation en anticipant un seul pas de 16 éléments, y compris entre deux tuiles de 128, sans tableau. Comparer directement à L1e128 après mêmes oracles, audit et pilote, pas de cumul avec les chiffres de L1a. L1g évaluera la pression de la mémoire partagée si nécessaire. Pour l’instant la référence de travail reste L1e128.

**Q4a qualification complète.** 2/2 sélectionnés et exécutés, y compris le modèle normal. Les 2979840 scores contrôlés et les états de l’oracle Q1 sont identiques.

**q4a-ok bridge.** [523/10, AR](data/q4a-ok-ar-profile.jsonl). Signatures A vérifiées. Pilote apparié face à q3a.

**Q4a pilote.** [Deux paires AR](data/q4a-ok-pilot-ar.jsonl), 4/4 conformes. 523/32 préfill 312,83 → 291,78 (−6,73 % apparié), TTFT 1677 → 1797 ms, durée 2543 → 2671 ms. 1319/24 préfill 299,43 → 282,77 (−5,57 %), TTFT 4410 → 4669 ms, durée 5067 → 5325 ms. Décodage −0,82 et +0,27 % (chemin inchangé), pic 11173 Mio stable. La nouvelle géométrie fonctionne réellement sur le modèle, 798,5 ms attribuées au kernel dans la sonde, quatre partitions et 8832 dispatchs totaux avant premier delta comme prévu. Aucun fallback, copie hôte ou attente ajoutée, mais 24 Kio de mémoire partagée au lieu de 12 pour 128 threads, deux pas un peu plus complexes et le coût de rassemblement des lignes restent. Q4b cible le premier point avec une seule banque et une barrière après lecture. Tester la mutation et les mêmes contrôles en exigeant bien deux tests.

**l1f composant.** Oracle sur les 60 formes du témoin et 10 erreurs de capacité conforme, 1/1 Metal.

**l1f tuiles.** Extraction de la banque et de la progression (mêmes bornes L1e128) et du pas de préchargement. CBMC sans échec, vérifier les nombres et témoins dans les traces.

**l1f modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l1f rollback.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l1f binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l1f AR.** [512/12](data/l1f-ar-profile.jsonl) signé comme A, trois chemins, référence et deux sondes.

**l1f DFlash2.** [512/25](data/l1f-df-profile.jsonl) signé comme A, même protocole que L1a.

**L1f adaptation et pilote.** 43/43 et 42/42 propriétés, 3/3 témoins chaque. [Deux paires AR](data/l1f-pilot-ar.jsonl) face à L1e128, 4/4 conformes. 512/12 préfill 2767 → 2405 (−13,09 %), TTFT 185,69 → 213,58 ms, durée 297,74 → 326,09 ms. 4096/12 préfill 2441 → 2167 (−11,21 %), TTFT 1682,59 → 1895,02 ms, durée 1823 → 2037 ms. Même pic 2432 Mio. L’AIR confirme la suppression du tableau local, les mots en registre phi, mais introduit une dépendance séquentielle entre les huit pas qui peuvent être émis en parallèle dans L1e128. Pas de fallback, même profil de commandes, mêmes sorties entières. Préchargement explicite écarté pour cette tuile sur M5. La prélecture isolée L1a donnait moins de gain que le regroupement seul, qui reste plus simple. Garder L1e128, sans la prélecture, pour la suite.

**Q4b composant.** Oracle sur les 24 cas physiques conforme, 1/1 Metal. Refaire la vérification des banques après suppression de la seconde.

**Q4b adresses.** `/bin/sh .bench/source/q4b/tools/proofs/verify_qwen_grouped.sh` CBMC 125/125 propriétés et 6/6 témoins, banque propre à chaque SIMD. Mutation du décalage d’entrée du second pas sur cette variante.

**Q4b mutation.** Échec attendu de l’oracle à la ligne 84, 0/1. Source restaurée, relancer le composant et le modèle réel dans le filtre élargi avec décompte strict.

**q4b modèle.** Contrats qwen_code_gap_tests puis deux contrôles physiques sur la version normale, même protocole que Q1a, 2/2 sélectionnés et exécutés.

**q4b binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 523 que A. Lancer le profil AR 454/10 du protocole M5-00.

**q4b bridge.** [523/10, AR](data/q4b-ar-profile.jsonl). Signatures A vérifiées. Pilote apparié face à q3a.

**Q4c avant prototype.** [Contexte Q1 et Q4a/b](#m5-q4--experts-k2-de-qwen4). La sonde Q4b place le produit groupé à 664 ms, 700 ms en M5-00 et 799 en Q4a, même nombre de dispatchs. Examiner maintenant l’écriture des poids dans ces mêmes tuiles K32. Les deux kernels actuels (de référence et optimisé) rapprochent les résultats FP16 de colonnes voisines avec 8 simd_shuffle_xor par voie et par tuile K16, les réassemblent en mots de 32 bits puis seules les voies paires écrivent. Or chaque voie possède déjà sa colonne. Remplacer par des écritures directes des quatre demi-précisions aux positions exactes, toutes voies actives. Même entrée, même table, même somme, aucune autre modification. Si le demi-mot pénalise la mémoire partagée, examiner une représentation transposée pour écrire les demi-paires contiguës, sous condition d’exactitude. Référence Q4b, variante Q4c. Même protocole Q4a, CBMC adapté, mutation sur la dernière ligne, deux paires face à Q4b et composition globale si prometteur.

**L1e128 intégration locale.** Import exact de mpp.blood depuis le stage L1e128 et du contrôle des banques dans `verify_lfm_mcg.sh`. Renforcement du lien avec les expressions de l’opérateur, de la dernière borne d’entrée et de l’inversion de la voie. Relancer le vérificateur de source modifié, enregistrer les nouveaux comptes pour la CI. Faire une confirmation en composition avec le futur décodage.

**Q4b pilote et décision sur Q4a.** 4/4 contrats, 2/2 physiques (24 formes + modèle). [Deux paires AR](data/q4b-pilot-ar.jsonl), 4/4 conformes. 523/32 préfill 312,36 → 317,90 (+1,78 % apparié), TTFT 1680 → 1651 ms, durée 2550 → 2516 ms. 1319/24 préfill 298,73 → 306,30 (+2,54 %), TTFT 4420 → 4311 ms, durée 5080 → 4970 ms. Décodage +0,57 et +0,01 % (chemin inchangé), pic 11173 Mio stable. La réduction de la banque remédie à la régression de Q4a, nettement visible dans le produit des experts, sans coût en mémoire. Conserver Q4b et exclure la double banque Q4a sur ces dimensions.

**Q4c composant.** Oracle sur les 24 cas physiques conforme, 1/1 Metal. Refaire le contrôle des adresses des poids après l’écriture directe par voie.

**L1e128, adresses intégrées.** `/bin/sh tools/proofs/verify_lfm_mcg.sh` 53 obligations satisfaites, 3/3 témoins, tous les pas et toutes les voies pour les multiples de 128 jusqu’à 7680 lignes. Vérification des expressions extraites du shader, stockées avec leur inventaire. Même kernel que celui de la mesure. L1d16, L1ab et L1ac à des profondeurs inférieures sont classés interrompus sans mesures, la prélecture sur le meilleur K étant moins intéressante.

**Q4c adresses.** `/bin/sh .bench/source/q4c/tools/proofs/verify_qwen_grouped.sh` 122/122 propriétés et 6/6 témoins, dont l’adresse de la dernière colonne impaire. Muter la dernière sortie demi-précision.

**Q4c mutation.** Échec attendu de l’oracle à la ligne 84, 0/1 après duplication de w23.x, stage rétabli. Contrôles de composant, modèle et bridge avant comparaison à Q4b.

**q4c modèle.** Contrats qwen_code_gap_tests puis deux contrôles physiques sur la version normale, même protocole que Q1a, 2/2 sélectionnés et exécutés.

**q4c binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 523 que A. Lancer le profil AR 454/10 du protocole M5-00.

**q4c bridge.** [523/10, AR](data/q4c-ar-profile.jsonl). Signatures A vérifiées. Pilote apparié face à q4b.

## M5-M4 — Produits TensorOps de Muse à plusieurs tailles

**Question.** Réduire les barrières et données recopiées entre mémoire partagée et opérandes TensorOps peut-il élargir le gain de préfill Muse ?

### Avant l’essai

- [N82 et N88](../2026-12-26/nightshift/EXPERIMENTS.md), [MB-02](../2026-12-26/muse-blood.md), M5-00, M5-M1/M2/M3 et nouvelle observation de M5-L1e128. Dans `muse_prefill`, au-delà de 16 lignes, la matrice droite est déjà décodée dans la mémoire partagée. Chaque SIMD relit pourtant chaque coordonnée coopérative dans des registres avant un produit K16. Le modèle a des lignes d’entrée multiples de 128, ce qui permet la même organisation en banques que L1e128. Différences importantes, décodeur Mul1 y compris taux fractionnaires et groupes jusqu’à 8 SIMD.
- M4a, emprunter directement le tenseur droit en mémoire partagée, préparer huit tuiles K16 consécutives avant un seul produit K128, doubles banques de 8192 octets. Même opérande gauche et décodeur par paire M2, même sortie FP16, mêmes règles de dépassement MLP, aucun changement ≤16 lignes. M4b si besoin, comparer les lots principaux de 128 en 4 groupes de 32 plutôt que 2 groupes de 64 avec la même banque, les lots 256 et les plans de queue étant distincts. M4c vérifier les coûts de banque et de registres pour K64 si le profil indique un ralentissement ou une saturation. Les petits lots du décodage et la vérification DFlash2 font l’objet d’un essai séparé.
- M23 témoin avec M1a/M2/M3 et A pour la qualification globale. Protocole M23 et mêmes poids. Oracle individuel et gardes, 9 taux, y compris toutes les variantes du produit et les groupes inactifs, `TB_MUSE_QMM_METAL=1`, mutation sur une sous-tuile, CBMC des deux banques et index. Comparaison des 20 empreintes de scores et caches de modèle de M1a/M23, injection visuelle, CLI 523. Profil AR 340/8 par `bench_metal`, contrôle en DFlash2 au moins à largeur 15, puis pilote contre M23 (650/32, 1449/24, deux paires AR, puis DFlash2 sur la composition). Débit de génération ≤16 lignes attendu identique. Conditions communes de M5-00.

### Résultats — 2026-12-27

- Préenregistré avant prototype.

**Q4c pilote.** 4/4 contrats, 2/2 physiques (24 formes + modèle). [Deux paires AR](data/q4c-pilot-ar.jsonl) face à Q4b, 4/4 conformes. 523/32 préfill 319,88 → 344,46 (+7,68 % apparié), TTFT 1640 → 1523 ms, durée 2506 → 2395 ms. 1319/24 préfill 306,49 → 329,20 (+7,41 %), TTFT 4308 → 4011 ms, durée 4974 → 4667 ms. Décodage −0,68 et +1,49 % (chemin inchangé), pic 11173 Mio stable. La passe experte à 545,1 ms dans le profil explique le sens du gain (664 ms en Q4b). Conserver le kernel K32 à une banque et les écritures FP16 directes de Q4c pour la composition. Ne pas additionner ces résultats. Q4c ne demande plus d’adaptation transposée pour l’instant. Vérifier la combinaison avec le vérificateur de Q3a sur les mêmes préfixes à 2048 et 8192 avant de poursuivre sur les projections restantes.

**Q4c vérification courte.** 1/1 au contexte 2048. Vérifier les positions après 2050 actifs.

**Q4c vérification longue.** 1/1 au contexte 8192 dont 2050 actifs, somme des oracles courts et longs comme Q3a. Import de la zone GROUPED_MPP_MSL dans le moteur avec les optimisations Nano séparées, tests et inventaire CBMC. Mesure globale à faire avec les prochaines projections. Aucun changement de modèle ni de variante installée.

**M4a composants.** Suite TB_MUSE_QMM_METAL=1 TB_MUSE_DRAFT_METAL=1 TB_METAL_RECOVERY=1 exécutée, vérifier le décompte et compléter avec CBMC.

**M4a bornes.** 17/17 contrôles du composant, y compris taux fractionnaires et queues. `/bin/sh .bench/source/m4a/tools/proofs/verify_muse_qmm.sh`, 9 taux × 198 obligations satisfaites, 5/5 témoins, tous groupes 1,2,4,8 SIMD, limites d’entrée de 128 à 33280 multiples de 128, décalages et alternance des deux banques. Pas de preuve des calculs Metal. Tester le remplacement des huit tuiles par la répétition de la première.

**M4a mutation.** Test individuel en échec attendu (0/1, metal.Error après remplacement du numéro de tuile). Stage rétabli, vérifier à nouveau les 17 tests du composant puis les trajectoires intégrées.

**m4a restauré.** Contrôle Metal de composant relancé après restauration.

**m4a scores et états.** 1/1 test exécuté en AR et DFlash2, mêmes 20 marqueurs que m23 sur les 21619136 composantes et 106430464 octets de KV contrôlés, voir muse-parity.txt.

**m4a vision.** Deux signatures conformes à m23, injection d’image synthétique puis continuation sur 129 et 130 jetons.

**m4a binaire.** Compilation moteur et sonde effectuée, [empreintes](data/builds.txt), contrôle numérique CLI 523 IDs égal à m23 ([données](data/logits.txt)). Vérifier le bridge et les passes actives sur M5-00.

**m4a bridge.** [AR 340/8](data/m4a-profile.jsonl) signé comme m23. Vérifier le bridge avec assistant.

**m4a DFlash2.** [Contrôle DFlash2 x15](data/m4a-check-df.jsonl) strict conforme. Pilote apparié face à m23.

**M4b préparation.** M4a signature conforme dès les premiers contrôles sur texte. La passe détaillée attribue 1001 ms à 64×2, 486 ms à 32×1 et 337 ms à 32×2, avec le chemin direct effectivement activé, mêmes dispatchs et mêmes chargements. Calcul de 4 adresses par voie à 64×2 et 64 accumulateurs FP32. Tester le plan annoncé en 32×4 pour 128 exact avec M4a, pour diviser ces deux quantités par deux. Garder les autres longueurs ; le pipeline historique 64×2 reste temporairement compilé dans ce prototype. Témoin M23 pour juger la composition. Réutiliser la vérification des tuiles M4a inchangée et rejouer le test des 256 longueurs pour le plan hôte modifié, les oracles physiques et de modèle.

**M4d préenregistrement.** La lecture par demi-paire M2 regroupe r et r+8 mais laisse chaque autre voie relire les deux mêmes mots pour r+1 et r+9. Pour chaque bloc de 16×32 poids, charger les 128 fenêtres des quadruplets depuis leur dernier symbole (r+9), au lieu de 256 paires, et décoder les 4 états dans leur ordre initial. La deuxième paire de symboles pairs demande un décalage additionnel ceil(rate2/2). En 12 demi-bits/poids, conserver le décalage 64 bits pour le premier symbole si les 34 bits utiles débordent les 32 bits. Les groupes 8 n’ont besoin que de 128 voies de décodage, toutes franchissent les barrières. Contrôles additionnels des extrémités, des 9 taux à toutes les géométries, CBMC et mutation d’un symbole pair. Conserver la meilleure organisation de stockage selon les coûts de M4a/b, ou revenir au format M23 (K16) si les deux régressent. Même pilote face au meilleur des trois, après modèle, vision, CLI et bridge. Les petites projections ne changent pas.

**M4a pilote.** 17/17 après restauration, [deux paires AR](data/m4a-pilot-ar.jsonl) face à M23, 4/4 conformes. 650/32 préfill 183,62 → 194,17 (+5,76 % apparié), TTFT 3541 → 3348 ms, durée 7768 → 7540 ms. 1449/24, 169,15 → 179,21 (+5,95 %), TTFT 8567 → 8086 ms, durée 11744 → 11330 ms. Décodage +0,83 et −2,04 % (voie inchangée), pic 10286 Mio stable. Le [contrôle DFlash2 à 340](data/m4a-check-df.jsonl) indique une possible régression sur les fins à faible effectif, à mesurer séparément dans la composition (340 = deux blocs de 128, un de 64 et un de 20), la spécialisation 32×1 consomme ici à elle seule 486 ms pour ces 20 lignes. Conserver temporairement, comparer M4b selon le protocole annoncé puis la variante à quatre états.

**M4b premier essai interrompu.** La substitution dans la condition de l’oracle hôte a répété son motif autour des && dans le fichier de test, erreur de syntaxe ligne 14 avant sélection (0 exécuté). Repartir du test M4a en ne modifiant que l’opérateur de comparaison. Le code du plan est vérifié séparément. Relancer le même contrôle.

**m4b composant.** 17/17 sur M5, nouveaux plans et oracles individuels conformes.

**m4b scores et états.** 1/1 test exécuté en AR et DFlash2, mêmes 20 marqueurs que m23 sur les 21619136 composantes et 106430464 octets de KV contrôlés, voir muse-parity.txt.

**m4b vision.** Deux signatures conformes à m23, injection d’image synthétique puis continuation sur 129 et 130 jetons.

**m4b binaire.** Compilation moteur et sonde effectuée, [empreintes](data/builds.txt), contrôle numérique CLI 523 IDs égal à m23 ([données](data/logits.txt)). Vérifier le bridge et les passes actives sur M5-00.

## M5-L2 — Ordre des lectures et déroulage du vérificateur

**Question.** Peut-on accélérer la lecture des poids MCG en AR et avec DFlash2 sans toucher à l’ordre des réductions ?

### Avant l’essai

- [N02, N39, N77](../2026-12-26/nightshift/EXPERIMENTS.md), [criblage de la tête LFM3](../2026-11-17/decodage-lfm3-et-qwen.md) et M5-00. Les projections fusionnées et qmv_coal16 font ensemble environ 73 % du décodage AR, verify_projection et qmm4c environ 48 % après le premier delta en DFlash2 ×3. Les travaux précédents sur les permutations de mots par shuffle, la rotation de paires, le déroulage des quatre accumulateurs du vérificateur et la fusion de la dernière rotation n’ont pas donné de gain net. Ne pas les répéter. La tête rapide actuelle reste identique.
- M5-L2a, `engine/patches/exl3/kernels.blood`, fenêtre FastWindow et fast_weights. À K5 et K6, seize voies sur 32 demandent le troisième mot d’une fenêtre, donc la branche divergente est potentiellement coûteuse. Lire le troisième mot cyclique dans toutes les voies pour K>4. Pour K4 l’omettre entièrement. Les bits supplémentaires ne doivent jamais influencer une des huit valeurs. Vérifier l’IR, adresses et états avant décision. L2b, en fonction du profil, anticiper les mots de l’itération K suivante ou entrelacer deux lectures indépendantes dans les projections fusionnées et de vérification, en maintenant un unique accumulateur dans l’ordre antérieur. Distinguer cette dimension du nombre de jetons déroulés en N02/39. L2c si nécessaire, réexaminer l’alignement des lectures de l’activation partagée de la projection fusionnée (deux half2 à la place de quatre scalaires).
- Référence L1e128, 5 bpw, même head et DFlash2, tests aux cinq taux K4..8. Adapter `mcg_tests.blood` pour activer aussi la voie QMM coalescée à 1024 colonnes, comparaison par vecteurs unitaires à l’autre algorithme TensorOps, valeurs finies, compte, erreurs et gardes. Extraire les calculs des mots et formes du source avec CBMC. Mutation du dernier mot. Reprendre les 28 lignes de contrôle des logits et 304756736 octets actifs contrôlés de L1 plus l’oracle DFlash2 réel à 2..7 lignes avec rejet. CLI et profil text:454:12:0 et 454:25:0 ×3 face à L1e128. Pilote apparié sur texte 454/128 et code 453/128, contexte 2048, température 0, seed 42, deux paires par mode (AR et DFlash2 ×3). Retenir les cas convaincants, confirmer la composition sur cinq paires et échantillonnage à température non nulle. Aucune modification du paramétrage utilisateur.

### Résultats — 2026-12-27

- Préenregistré avant prototype.

**m4b bridge.** [AR 340/8](data/m4b-profile.jsonl) signé comme m23. Vérifier le bridge avec assistant.

**m4b DFlash2.** [Contrôle DFlash2 x15](data/m4b-check-df.jsonl) strict conforme. Pilote apparié face à m23.

**M4b pilote et audit.** 17/17 sur l’oracle rectifié. [Deux paires AR](data/m4b-pilot-ar.jsonl) face à M23, 4/4 conformes. 650/32 préfill 181,86 → 192,15 (+5,66 %), TTFT 3574 → 3383 ms, durée 7759 → 7592 ms. 1449/24, 168,68 → 177,95 (+5,50 %), TTFT 8591 → 8143 ms, durée 11768 → 11325 ms. Décodage −0,56 et −0,13 %, pic 10286 Mio stable. La [sonde](data/m4b-profile.jsonl) confirme 32×4, 995 ms pour ces mêmes blocs à 128, près des 1001 ms de M4a. Aucun gain net pour ce changement de plan. La queue 32×1 à 490 ms ne change pas. Pas de fallback ni de coût de copie de plus, régime de banque et degré d’occupation analogues. Non concluant, privilégier M4a pour garder les plans d’origine. M4d construit à partir de cette géométrie, préchargement manuel exclu pour le moment.

**m4d composant.** 17/17 sur M5, y compris les quatre tailles 17, 63, 97, 129 pour les neuf taux et l’oracle spécialisé.

**M4d CBMC.** `/bin/sh .bench/source/m4d/tools/proofs/verify_muse_qmm.sh`, 9 taux × 219 obligations, 5/5 témoins dont la dernière demi-précision, tailles d’entrée 128 à 33280 par pas de 128, décalages et écritures des quatre états. Tester une mutation sur la paire de symboles pairs.

**M4d mutation.** Lecture du dernier symbole sans remonter au symbole précédent, oracle Metal en échec attendu (0/1). Restauré, refaire les composants puis comparer au témoin M4a selon M4d.

**L2a référence étendue.** 1/1 sur le stage L1e128, 120 formes combinant 128/2048, 96/1024, K4..8 et six longueurs, dont la moitié active bien les fenêtres rapides à 1024 colonnes.

**L2a fenêtre.** 1/1 sur les mêmes 120 formes GPU. Adapter le vérificateur de la fenêtre complète et tester son témoin de lecture du troisième mot.

**L2a CBMC.** `/bin/sh .bench/source/l2a/tools/proofs/verify_lfm_window.sh` 18 obligations satisfaites, 6/6 témoins. Expressions Metal d’indexation et décodage extraites, trois mots symboliques pour chaque K=4..8, huit états par voie, comparaison à une tranche de 16 bits indépendante de ces mots avec cyclicité des adresses. L’arithmétique non signée de la phase reboucle volontairement avant son masque de 31. Tester l’omission de tous les troisièmes mots.

**L2a mutation.** Lecture supprimée pour toutes les voies, 0/1 attendu, mcg_wide_case:61. Fichier rétabli. Refaire le test sur les 120 formes et vérifier les corps AIR du kernel fusionné.

**L2a restauration.** 1/1 sur les 120 formes. Inspection AIR de la compilation `metal -std=metal4.0 -O3 -fno-fast-math -S -emit-llvm` des deux parties de la bibliothèque d’inférence.

**m4d restauré.** Contrôle Metal de composant relancé après restauration.

**m4d scores et états.** 1/1 test exécuté en AR et DFlash2, mêmes 20 marqueurs que m4a sur les 21619136 composantes et 106430464 octets de KV contrôlés, voir muse-parity.txt.

**m4d vision.** Deux signatures conformes à m4a, injection d’image synthétique puis continuation sur 129 et 130 jetons.

**m4d binaire.** Compilation moteur et sonde effectuée, [empreintes](data/builds.txt), contrôle numérique CLI 523 IDs égal à m4a ([données](data/logits.txt)). Vérifier le bridge et les passes actives sur M5-00.

**m4d bridge.** [AR 340/8](data/m4d-profile.jsonl) signé comme m4a. Vérifier le bridge avec assistant.

**m4d DFlash2.** [Contrôle DFlash2 x15](data/m4d-check-df.jsonl) strict conforme. Pilote apparié face à m4a.

**M4d pilote.** 4/4 paires identiques en AR face à M4a ([données](data/m4d-pilot-ar.jsonl)), préfill 650/32 de 199,09 à 178,70 t/s (−10,21 %), 1449/24 de 182,58 à 164,07 (−10,13 %), decode −0,17/−0,32 %. Confirmer le chemin Metal et le coût de la fenêtre élargie avant décision.

**L2a DFlash.** verify_dflash_projection.sh sur l2a, 12/12 obligations et 5/5 témoins CBMC. L’extraction AIR initiale ciblait les wrappers de quatre lignes, inspecter les spécialisations project_fused_body plutôt que ces wrappers.

**l2a modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l2a rollback.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l2a binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l2a AR.** [512/12](data/l2a-ar-profile.jsonl) signé comme A, trois chemins, référence et deux sondes.

**l2a DFlash2.** [512/25](data/l2a-df-profile.jsonl) signé comme A, même protocole que L1a.

**L2a AIR.** Les spécialisations K5/6 perdent chacune 1 branche conditionnelle et passent de 402 à 394 lignes, même nombre d’instructions de lecture globale (15) et partagée (8) dans le corps. K4/7/8 inchangés. Fichiers temporaires .bench/air/{l1e128,l2a}-body-k*.ll, pénalité des voies qui lisent un mot de plus à évaluer en AR et DFlash2 ×3.

**l2a ar pilote.** 4/4 paires strictes [données](data/l2a-pilot-ar.jsonl), référence l1e128.

**l2a df3 pilote.** 4/4 paires strictes [données](data/l2a-pilot-df3.jsonl), référence l1e128.

**M4d audit et adaptation M4c.** Dans les profils 340/8 M23/M4a/M4b/M4d, les dispatches sont ceux prévus, aucun fallback ni tampon supplémentaire en M4d. Durées instrumentées respectives en ms, 64×2 1149,7/1001,2/(32×4 994,8)/1131,8, 32×2 332,5/337,5/339,3/435,2, 32×1 250,2/486,2/490,3/518,2. Pour M4d la fenêtre élargie impose une sélection dynamique au taux 12 ; inspecter son AIR avec le code compilé avant de conclure. Pour M4c, le profil justifie de spécialiser la taille des banques pour les queues, K32 pour 32×1 et K64 pour 32×2, K128 pour BM64 ou GROUP≥4. Ordre des K16 inchangé. Comparer à M23 avec le protocole de M4a, ajouter la queue 340/24 dans le pilote pour vérifier que sa régression est résorbée. CBMC avec les tailles réelles de banque et témoins des dernières adresses. Préenregistré avant le prototype.

**L2a pilote et audit.** Préfill témoin (−0,26 à +0,49 %), décodage AR sur 512/128 et 516/128 de 98,67 à 97,84 (−0,84 %) et 98,70 à 98,70 t/s. DFlash2 ×3 respectivement 117,69 → 118,30 (+0,52 %) et 185,34 → 185,56 (+0,12 %). Aucun coût mémoire ou de dispatch nouveau, pas de fallback. La branche est effectivement retirée, mais davantage de mots lus par des voies qui n’en ont pas besoin. Non concluant seul, garder L2a comme base uniforme pour l’anticipation L2b avant sélection.

**M4d contrôle AIR.** Les 2 spécialisations illustratives 64×2 et 32×1 contiennent une branche pour rate==12 dans la boucle interne, deux chemins de décalage 64 bits, 13 branches contre 11. La lecture par quartet n’amortit pas cela en l’état. Le dernier symbole est toujours le point de départ des deux paires. Candidat rejeté dans cette configuration. La version sans sélection (toujours deux décalages larges de la même fenêtre ou table à deux décalages) reste à isoler comme adaptation si nécessaire.

**m4c composant.** 17/17 sur M5, y compris les quatre tailles 17, 63, 97, 129 pour les neuf taux et l’oracle spécialisé.

**M4c CBMC.** .bench/source/m4c/tools/proofs/verify_muse_qmm.sh, 9 taux × 200 obligations et 7/7 couvertures dont capacité exacte des deux queues. Tester la mutation u=0 uniquement sur GROUP=1.

**M4c mutation.** 0/1 attendu, la queue GROUP=1 seule est détectée. Fichier rétabli. Revalider composant et modèle.

**m4c restauré.** Contrôle Metal de composant relancé après restauration.

**m4c scores et états.** 1/1 test exécuté en AR et DFlash2, mêmes 20 marqueurs que m23 sur les 21619136 composantes et 106430464 octets de KV contrôlés, voir muse-parity.txt.

**m4c vision.** Deux signatures conformes à m23, injection d’image synthétique puis continuation sur 129 et 130 jetons.

**m4c binaire.** Compilation moteur et sonde effectuée, [empreintes](data/builds.txt), contrôle numérique CLI 523 IDs égal à m23 ([données](data/logits.txt)). Vérifier le bridge et les passes actives sur M5-00.

**m4c bridge.** [AR 340/8](data/m4c-profile.jsonl) signé comme m23. Vérifier le bridge avec assistant.

**m4c DFlash2.** [Contrôle DFlash2 x15](data/m4c-check-df.jsonl) strict conforme. Pilote apparié face à m23.

**L2b extension des contrôles avant code.** Le test MCG de L2a couvre le décodage des poids mais pas à lui seul les deux boucles de projection touchées. Ajouter un oracle pour les fonctions project_fused et project_batch_ordered, alimentées par des poids aléatoires déterministes K4..8, lignes 128, 2048 et 4096, 128 colonnes, comparaison de tous les éléments finis et garde en FP32 pour 2..7 jetons et refus des tailles invalides. Faire tourner sur L2a, puis sur L2b (déroulage par facteur deux dans les deux boucles K sur ces mêmes chemins, sans changer l’accumulation et sans dupliquer les corps) et perturber le second terme pour vérifier la sensibilité. Conserver les preuves d’adresses de L2a et de verify_dflash_projection.sh. Inspecter le balisage AIR du déroulage et les lectures partagées. L2c, selon le profil, reformer deux vecteurs half2 alignés. L2a est le témoin du pilote L2b pour isoler l’effet du déroulage.

**M4c pilote, audit et décision.** 17/17 après restauration, 6/6 paires conformes [AR face à M23](data/m4c-pilot-ar.jsonl). 340/24, 178,15 → 188,87 t/s au préfill (+6,03 %), TTFT 1909 → 1800 ms. 650/32, 187,09 → 198,38 (+6,05 %), TTFT 3475 → 3277 ms. 1449/24, 172,00 → 183,97 (+6,97 %), TTFT 8425 → 7876 ms. Durée totale −2,24/−2,59/−4,45 %. Décodage témoin +0,06/−0,04/−1,12 %, pic quasi stable (+0,1 Mio). Le profil 64×2/32×2/32×1 à 994/289/226 ms confirme que les deux queues profitent des banques adaptées avec des dispatches et des contraintes de modèle identiques. Conserver M4c en local dans la composition des essais Muse (intégration réelle à revalider ensemble).

**L2b référence.** Test MCG étendu sur le même source L2a.

**l2b MCG.** 1/1 sur 120 comparaisons de préfill et les 15 formes commandées (51840 sorties FP32 de vérification, 30 tailles invalides et gardes).

**L2b CBMC.** Vérification LFM par scripts de L2a sur la version déroulée, première invocation limitée à verify_lfm_window (18 obligations, 6/6 témoins). verify_dflash_projection.sh lancé séparément et compilation AIR.

**L2b oracle et AIR.** 12/12 obligations et 5/5 témoins du vérificateur. Directive llvm.loop.unroll.count = 2 dans l’IR, déroulage physique non démontré. Réutiliser la tuile paire pour toutes les impaires du vérificateur déclenche bien mcg_ordered_case:137 (0/1). Restauré, refaire ce test avant le modèle.

**l2b restauré.** Comparaisons FP32 et gardes, 1/1 sur le source restauré.

**l2b modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l2b rollback.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l2b binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l2b AR.** [512/12](data/l2b-ar-profile.jsonl) signé comme A, trois chemins, référence et deux sondes.

**l2b DFlash2.** [512/25](data/l2b-df-profile.jsonl) signé comme A, même protocole que L1a.

**l2b ar pilote.** 4/4 paires strictes [données](data/l2b-pilot-ar.jsonl), référence l2a.

**l2b df3 pilote.** 4/4 paires strictes [données](data/l2b-pilot-df3.jsonl), référence l2a.

**M4c correction sur la couverture.** Le texte commun de M4d sur les 4 tailles par taux ne s’appliquait pas à M4c, dérivé de M4a. Les 17 tests et leurs contrôles de formes sont bien passés, mais seulement 63 à tous les taux en voie large, plus 13 tailles à 7 et 33280×128 à 8. Vérifier M4c avec le test élargi 17/63/97/129 à tous les taux de M4d avant de l’utiliser comme référence du petit produit. Aucun autre fichier de M4d ne doit être repris.

## M5-M5 — Projection des petits lots de vérification Muse

**Question.** Réduire le temps de vérification et de proposition sur Muse-Glimmer 3 bpw en gardant l’ordre exact des huit sommes partielles et la fenêtre DFlash2 ×15.

### Avant l’essai

- Voir [MB-03, MUSE-QMM-SMALL-08/13](../2026-12-26/muse-blood.md), M5-00 (90,2 % des durées de passe après le premier delta sur 340/24 dans muse_qmm_split8), M5-M2 (deux états par fenêtre) et M4c. Aucun précédent n’a adapté le petit produit Blood aux banques directes de M4c avec les mêmes 8 sous-sommes. Les tuiles K16 d’un groupe SIMD sont espacées de 128, il ne faut pas lire les tuiles contiguës du préfill à leur place.
- M5a, expérimenter pour split8 uniquement dans muse_qmm_shader.blood un opérande droit direct en mémoire de groupe (512 FP16 par tuile, deux banques par SIMD dans les 16 Kio des sommes partielles avant emploi). Écrire les deux lignes distantes de huit, lire le tenseur droit par TensorOps sans hypothèse sur sa disposition coopérative, barrière locale de groupe SIMD puis réutilisation après la dernière lecture. M5b si utile, remplir K32 en une passe avec une seule banque et une transposition préalable des tranches de 16 valeurs par groupe SIMD au moment de la rotation, K multiple de 256. Préserver la voie générale et les petits produits séquentiels, les grilles, le stockage et le sens des FMA. M5c selon le profil, réduire les décalages larges de la version coopérative en utilisant les mots déjà chargés par une voie voisine ou simplifier directement les accès contigus.
- Témoin M4c. Preuve CBMC des emplacements, des adresses et sous-sommes, oracle Metal élémentaire y compris cas non divisibles par 256 sur les chemins valides, garde, mutation d’une tuile. Reprendre les 20 contrôles scores/états, vision, 523 IDs de CLI, contrôle du bridge par bench_metal texte 144/24, ×15. Pilote apparié M4c contre candidat sur text:144:64:0 et code:455:64:0 (prompt réellement compté à relever), seed 42, contexte 2048, 2 paires AB/BA sur secteur. Compléter les gains par des dialogues et codes variés sur la composition avant activation. Même condition et même instrumentation que M4c.

### Résultats — 2026-12-27

- Préenregistré avant prototype.

**L2b pilote et audit.** Face à L2a sur 512/128 et 516/128, AR décodage 101,34 → 97,78 (−3,51 %), 101,00 → 98,52 (−2,45 %), total +3,15/+2,19 %. DFlash2 ×3 121,02 → 122,78 (+1,45 %), 189,76 → 192,87 (+1,64 %), total −1,23/−1,31 %. Profil détaillé K5 fusionné 29,2 → 31,1 ms, verify_projection 42,1 → 40,1. Les grilles et opérations mémoire sont les mêmes. La boucle AR n’amortit pas le déroulage. L2c compare à L2a, conserve la directive du seul vérificateur de L2b, et remplace les quatre lectures FP16 unitaires de la projection fusionnée par deux half2 alignés. Même protocole, ajouter à CBMC la borne de l’indice et l’équivalence d’adressage avec les scalaires 2r, 2r+1, 2r+8, 2r+9. Muter l’indice supérieur.

**M4c contrôle étendu.** 17/17 sur M5, dont 17/63/97/129 à chacun des neuf taux. Référence M5a.

**L2c AIR.** metal4.0 -O3 -fno-fast-math confirme deux lectures de demi-vecteurs alignées sur quatre octets dans le corps. Tester ce même code et le harnais étendu.

**l2c MCG.** 1/1 sur 120 comparaisons de préfill et les 15 formes commandées (51840 sorties FP32 de vérification, 30 tailles invalides et gardes).

**L2c bornes.** CBMC verify_lfm_window.sh 21/21, 8/8 témoins, verify_dflash_projection.sh 12/12, 5/5, comparer le mutant b+3 à la bonne lecture b+4.

**L2c mutation.** Échec attendu, mcg_ordered_case:137 (0/1). Relancer le test sur le code restauré, puis le pilote apparié L2a/L2c.

**M5a référence.** [M4c 340/24](data/m4c-df-profile.jsonl) contrôle de signatures sur la sonde active et le binaire non instrumenté DFlash2 ×15.

**l2c restauré.** Comparaisons FP32 et gardes, 1/1 sur le source restauré.

**l2c modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l2c rollback.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l2c binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l2c AR.** [512/12](data/l2c-ar-profile.jsonl) signé comme A, trois chemins, référence et deux sondes.

**l2c DFlash2.** [512/25](data/l2c-df-profile.jsonl) signé comme A, même protocole que L1a.

**l2c ar pilote.** 4/4 paires strictes [données](data/l2c-pilot-ar.jsonl), référence l2a.

**l2c df3 pilote.** 4/4 paires strictes [données](data/l2c-pilot-df3.jsonl), référence l2a.

**m5a composant.** 17/17 sur M5, y compris les quatre tailles 17, 63, 97, 129 pour les neuf taux et l’oracle spécialisé.

**L2c pilote et audit.** Face à L2a sur 512/128 et 516/128 AR décodage 100,95 → 99,48 (−1,46 %), 100,09 → 100,62 (+0,54 %), total +1,30/−0,46 %. DFlash2 ×3 121,15 → 123,04 (+1,56 %), 189,49 → 192,83 (+1,76 %), total −1,28/−1,24 %. Dans la sonde, K5 fusionné 29,1 ms contre 29,2 et verify_projection 39,8 contre 42,1 ms. Les lectures vectorielles sont bien émises, sans changement de grille ni de copies, mais l’AR est non concluant et la mémoire partagée économisée est nulle. Conserver en prototype L2a/c.

**L2d préenregistré.** Extraire la seule directive du vérificateur de L2b/c sans la modification de FastWindow ni du fusionné. Approfondir uniquement DFlash2 après le test MCG étendu, le support verify_dflash_projection.sh et les deux oracles réels et CLI. Le fichier du noyau hors EXL3_VERIFY_MSL doit être identique à L1e128, vérifier byte-à-byte. Profil DFlash2 ×3 de M5-00, puis deux paires L1e128/L2d sur texte et code, conditions L2a pour séparer le coût de la branche.

**M5a CBMC.** .bench/source/m5a/tools/proofs/verify_muse_qmm.sh, 9 taux × 249 obligations et 9/9 témoins, couvre le dernier emplacement de la deuxième banque, la dernière tuile (2079) et la première. Pas de preuve des barrières ni de l’arithmétique GPU. Muter l’ordre des lignes.

**M5a mutation.** Échanger les lignes adjacentes fait échouer l’oracle (0/1). Restauré, refaire la suite ciblée et le pilote suivant M5a.

**m5a restauré.** Contrôle Metal de composant relancé après restauration.

**m5a scores et états.** 1/1 test exécuté en AR et DFlash2, mêmes 20 marqueurs que m4c sur les 21619136 composantes et 106430464 octets de KV contrôlés, voir muse-parity.txt.

**m5a vision.** Deux signatures conformes à m4c, injection d’image synthétique puis continuation sur 129 et 130 jetons.

**m5a binaire.** Compilation moteur et sonde effectuée, [empreintes](data/builds.txt), contrôle numérique CLI 523 IDs égal à m4c ([données](data/logits.txt)). Vérifier le bridge et les passes actives sur M5-00.

**m5a bridge.** [DFlash2 ×15 340/24](data/m5a-profile.jsonl), signature conforme au témoin m4c.

**M5b précision avant adaptation.** Sur les huit formes réelles, K=4096/6656/19968/33280 multiples de 256. Placer côte à côte dans xhat les deux K16 d’un même groupe sur chaque tranche de 256, pendant muse_qmm_in. Conserver le chemin de référence pour une forme artificielle non multiple de 256 ou sans split. Un seul K32 TensorOps et une seule banque par SIMD au lieu de deux K16. Recalculer l’oracle d’entrée en CPU sur des tranches consécutives en conservant toutes les comparaisons FP16 et les sentinelles, vérifier la bijection avec CBMC. Mesure face à M5a, mutation de 16 valeurs. Essai motivé par 331,2 ms sur muse_qmm_split8 sur 340/24 dans M5a contre 346,6 en M4c, toujours de loin le poste dominant.

**M5a pilote.** 17/17 après restauration, [4/4 paires conformes](data/m5a-pilot-df.jsonl) face à M4c. Décodage DFlash2 ×15 340/64 de 63,88 à 65,86 t/s (+3,12 %), 659/64 de 60,97 à 62,93 (+3,24 %). Préfill −0,34 et −0,69 %, total −0,85 et −0,20 %, pic stable autour de 11706 Mio. Mêmes sorties entre versions mais aussi entre prompts synthétiques (deux signatures d’entrée différentes, sortie deb64b64), débit absolu non généralisable. Garder comme référence M5b et valider sur de vrais dialogues au stade composition.

**L2d source.** Diff unique, la directive pragma unroll 2 dans verify_tiles, rien avant EXL3_VERIFY_MSL.

**l2d MCG.** 1/1 sur 120 comparaisons de préfill et les 15 formes commandées (51840 sorties FP32 de vérification, 30 tailles invalides et gardes). Contrôle des adresses avec verify_dflash_projection.sh.

**l2d modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l2d rollback.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l2d binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l2d DFlash2.** [512/25](data/l2d-df-profile.jsonl) signé comme l1e128, même protocole que L1a.

**L2d pilote.** 12/12 obligations et 5/5 témoins sur les adresses. [4/4 paires identiques](data/l2d-pilot-df3.jsonl) face à L1e128, 512/128 et 516/128. DFlash2 ×3 119,69 → 123,23 (+2,96 %), 188,18 → 193,11 (+2,63 %), total −2,45/−2,00 %. Préfill +0,25/+0,21 %, pic stable 2895 Mio. La directive seule est suffisante. Conserver L2d en local. L2a/b/c restent disponibles en prototypes avec leur contrôle des adresses.

**M5b préparation interrompue.** Erreur de syntaxe du script de génération temporaire (guillemets dans la substitution de preuve), aucun fichier généré en dehors de la copie de M5a et de l’extrait du kernel. Corriger la substitution et reprendre depuis cette copie inchangée.

**m5b composant.** 17/17 sur M5, y compris les quatre tailles 17, 63, 97, 129 pour les neuf taux et l’oracle spécialisé.

**M5b CBMC.** .bench/source/m5b/tools/proofs/verify_muse_qmm.sh, 9 taux × 266 obligations, 11/11 couvertures. Les 16 valeurs par groupe SIMD de chaque demi-bloc de 128 prennent la bonne position, inversible et bornée sur [256,33280] par pas de 256. Muter le bit 4 de la destination.

**M5b mutation.** Bit 4 forcé à 1 en sortie de rotation (0/1 attendu). Restauré, refaire les oracles avant l’essai sur les poids.

**m5b restauré.** Contrôle Metal de composant relancé après restauration.

**m5b scores et états.** 1/1 test exécuté en AR et DFlash2, mêmes 20 marqueurs que m5a sur les 21619136 composantes et 106430464 octets de KV contrôlés, voir muse-parity.txt.

**m5b vision.** Deux signatures conformes à m5a, injection d’image synthétique puis continuation sur 129 et 130 jetons.

**m5b binaire.** Compilation moteur et sonde effectuée, [empreintes](data/builds.txt), contrôle numérique CLI 523 IDs égal à m5a ([données](data/logits.txt)). Vérifier le bridge et les passes actives sur M5-00.

**m5b bridge.** [DFlash2 ×15 340/24](data/m5b-profile.jsonl), signature conforme au témoin m5a.

**M5b pilote.** 17/17 après restauration, [4/4 paires conformes](data/m5b-pilot-df.jsonl) face à M5a. 340/64 et 659/64, DFlash2 ×15 66,18 → 66,81 (+1,00 %) et 62,70 → 63,35 (+1,07 %), total +0,03/+0,65 %. Les charges témoins de préfill ont dérivé de −0,53/−1,12 %. Pic quasi inchangé, 11706 Mio. Le sens correspond aux 324,3 ms du split8 contre 331,2 ms en M5a. Transposition réalisée sans nouveau dispatch, contrôle d’entrée élargi, vérifier avec de vrais dialogues, gain incrémental modeste à mettre en regard de la complexité.

**M5-M6 préenregistré.** Comparer le prototype combiné M5b à A sur l’usage réel du bridge et l’annulation de M1, selon [MB-03 et N98](../2026-12-26/muse-blood.md). `python3.12 -B tools/inference/bench_muse.py --blood .bench/bin/<base|m5b> --blood-rev 5e4273ac9b8717257ea4550ffe69a818df7a9145 --model "$M" --draft "$MD" --arms blood-dflash --warmup --pairs 1 --tokens 128 --case hello-low --case code --case fr --case weather --case cancel --timeout 360 --output ...` dans cet ordre sur secteur, empreinte du binaire comme référence des changements locaux. Contexte 1048576 via la réservation progressive du moteur. Vérifier la sortie, le cache après l’échange en français, les outils et le rétablissement après interruption, les débits uniquement sur des réponses de même longueur, même suite et même arrêt. Un seul passage A/B diagnostique puis B/A si les conditions le permettent. Contrôler également l’annulation pendant le préfill de M1 sur la composition retenue.

## M5-N4 — Fusion et conservation du calcul récurrent GDP

**Question.** Réduire les allers-retours en mémoire de la récurrence GDP pendant le préfill de Nano et la vérification MTP sans aucun changement FP32 ni décalage d’état.

### Avant l’essai

- [65e/g](../2026-12-19/nano-decodage-ar-et-cible-30-tok-s.md), [N49](../2026-12-26/nightshift/EXPERIMENTS.md), M5-00, N1 et N3. 65e/g concernent le pas unitaire, qui reste l’oracle séparé. Conserver precise::exp, l’ordre des trois corrections et pragma clang fp contract(off). Le nouveau kernel de lots Blood N3a refait 8 parcours d’une colonne persistante de 128 FP32 à chaque jeton et chaque tête ; 105,4 ms dans [le profil N3a](data/n3a-profile.jsonl) pour 124 tokens + premier delta. 24 têtes, 256 threads chacune, 64 colonnes distinctes.
- N4a, fusionner la décroissance avec le produit scalaire de correction n°1, puis la mise à jour précédente avec le produit scalaire suivant (lecture finale de q comprise). Quatre parcours au lieu de huit, même écriture en mémoire par correction, ordre élémentaire et barrière interjetons inchangés. N4b, réutiliser une colonne FP32 locale de 128 éléments par voie active sur tout le lot, écrire état une fois à la fin ; conserver les marqueurs intermédiaires de N3a. Examiner pression de registres, occupation et allocations temporaires. N4c si nécessaire, dérouler des fragments contigus (p. ex. 4 lignes, même ordre d’addition) sur la variante qui fonctionne le mieux. Évaluer les changements séparément, privilégier la version la plus simple à gains proches.
- Témoin N3a, WynnD QAD 2,12 bpw, secteur et protocole M5-00. Oracle supplémentaire en entrée réelle via nano_mtp_tests, un seul modèle, poids couche 0 et activations déterministes, groupes 1/2/3/17/32 comparés bit à bit à nm_gdp (sorties, historique, état et sentinelles, vérifications N3a pour les checkpoints et le rollback). S’assurer qu’une mutation de l’ordre est détectée. Vérifier les bornes, la séquence de clés et l’écriture finale par CBMC sur les expressions du kernel, inspection AIR. 148 marqueurs N49 et validation MTP avant CLI 128. Profil bench_metal texte 64/8 en AR et/ou 64/12 MTP1 si pertinent, mesure des paires en AR text:64:16:0 et text:454:32:0 puis MTP1 en composition (204/64 et 324/64). Contrôle du débit AR, température 0, seed 42, 2 paires AB/BA sur secteur. Ne pas chevaucher les chargements de Nano.

### Résultats — 2026-12-27

- Préenregistré avant prototype.

**M6 témoin.** [A terminé](data/m6-base-r0.jsonl), vérifier les événements individuellement.

**M6 B.** [Prototype M5b terminé](data/m6-m5b-r0.jsonl). Les deux séries sont à comparer statut par statut avant tout bilan.

**N4a référence.** Ajouter à l’instance de l’oracle MTP des entrées déterministes avec poids réels de la première couche avant les cas de rejet. Les tailles 1/2/3/17/32 comprennent 84480 valeurs de sortie et 1236480 d’historiques et états (plus sentinelles). Vérifier sur N3a.

**N4a référence validée.** 1/1 Nano coupled Metal sur N3a avec la nouvelle vérification GDP exécutée juste après le chargement, journal local .bench/log/n3a-gdp.log.

**M6 paire 0.** Sept événements après chauffe de chaque côté, six réponses de même empreinte (dont le cas incomplet) et un acquittement d’annulation. Même nombre de blocs, de propositions acceptées, d’IDs, d’outils et d’entrées évaluées. Pour le code (184/85), préfill 148,04 → 195,19, décodage 53,61 → 55,59 t/s et TTFT 1243 → 943 ms. Appel météo correct (670/73) 139,59 → 189,90 et 55,90 → 59,47 t/s. Réponse de reprise correcte. Le deuxième tour français réutilise 182 jetons mais atteint le plafond de 128 jetons sans réponse visible dans les deux bras (chauffe haute également sans réponse à 64). Pic processus 11707,49 → 11736,76 Mio. Confirmer B/A puis refaire uniquement le parcours français à budget supérieur dans les deux bras pour compléter l’oracle sémantique. Aucun gain sur l’annulation déduit des temps sensibles à l’arrivée de la commande.

**M6 inverse B.** [Prototype terminé](data/m6-m5b-r1.jsonl).

**M6 paire 1.** [A terminé](data/m6-base-r1.jsonl). Mêmes sept événements, signatures, tailles et statuts que sur la paire 0. TTFT météo de 5005 à 3416 ms, code 1295 à 901, décodage code 50,37 à 58,21 t/s. Le témoin en code dérive de 53,61 à 50,37 t/s et M5b de 55,59 à 58,21. Gain de préfill cohérent, ne pas annoncer un pourcentage précis de décodage sur ces deux paires. Pics A 11707,43 contre M5b 11736,92 Mio. Les temps d’acquittement extrêmes (0,04 à 206 ms) alternent entre bras. Aucun raté. Pour l’oracle français, changer uniquement --tokens 512 et --case fr avec les deux versions chauffées, séquence A puis M5b, sans déduire un gain face au parcours à 128.

**N4a composant.** 1/1 contrôle physique GDP, MTP et retour arrière sur le modèle. Deux avertissements preexistants des constantes NP_RELU2 lors de la compilation AIR Metal hors ligne. Tester la lecture de la clé courante à la place de la suivante.

**N4a mutation et preuve.** nmt_gdp_compare:232 détecte la perturbation dès les données de la première couche (0/1). Restauré. verify_nano_gdp.sh, Clang ASan/UBSan et CBMC 101/101, 6/6 témoins. AIR de N3a → N4a sur np_gdp_batch, 989 → 967 lignes, 24 → 22 branches et 63 → 61 instructions statiques de lecture de mémoire device. Répéter l’oracle MTP après restauration, puis N49, CLI et pilote.

**n4a restauré.** 8/8 nano_mtp_tests dont le modèle et les projections GDP/états.

**n4a modèle.** Marqueurs Nano exacts sur 148/148, voir [nano-parity](data/nano-parity.txt).

**n4a binaire.** Compilation moteur et sonde effectuée, [empreintes](data/builds.txt), contrôle numérique CLI 128 IDs égal à A ([données](data/logits.txt)). Vérifier le bridge et les passes actives sur M5-00.

**n4a AR.** [124/8](data/n4a-profile.jsonl), sorties strictes sur la référence et les deux sondes.

**N4a pilote.** [4/4 paires identiques](data/n4a-pilot-ar.jsonl), 124/16 préfill 62,26 → 62,17 t/s (−0,15 %), 514/32 110,30 → 111,48 (+1,07 %), TTFT 4662 → 4612 ms sur le second. Décodage témoin +0,03/+0,01 %, pic stable à 12913 Mio. np_gdp_batch, sonde détaillée 89,5 ms au lieu de 105–107 sur les mêmes entrées. Même dispatch. Une amélioration sur le composant est plausible, sur le modèle non concluant. Tester la colonne locale N4b, un tableau de 128 FP32 avec directive unroll 128 dans les boucles sur la colonne.

**N4b contrôle initial.** 1/1 sur les 5 tailles et le MTP. CBMC 101/101, 6/6 témoins, Clang ASan/UBSan. AIR 999 lignes, 26 branches, 59 lectures device, 2 allocations locales dont le tableau, 2 avertissements de constantes inchangés. Le rangement physique en registres n’est pas garanti. Tester l’omission de la dernière écriture dans l’état.

**N4b mutation.** Ignorer l’élément 127 de chaque colonne est détecté (0/1 à nmt_gdp_compare:232). Reprise après restauration sur les mêmes données.

**n4b restauré.** 8/8 nano_mtp_tests dont le modèle et les projections GDP/états.

**n4b modèle.** Marqueurs Nano exacts sur 148/148, voir [nano-parity](data/nano-parity.txt).

**n4b binaire.** Compilation moteur et sonde effectuée, [empreintes](data/builds.txt), contrôle numérique CLI 128 IDs égal à A ([données](data/logits.txt)). Vérifier le bridge et les passes actives sur M5-00.

## M5-MS0 — Diagnostic de divergence avant le tirage Muse

**Question.** Peut-on étendre DFlash2 à la génération Muse échantillonnée et accélérer les réglages réellement utilisés en conversation ? Quel écart numérique a déjà le vérificateur par lots par rapport à une exécution séquentielle sur les mêmes préfixes ?

### Avant l’essai

- [MB-03](../2026-12-26/muse-blood.md), [N87, N98, réglages Muse](../2026-12-26/nightshift/EXPERIMENTS.md), M5-M6. Le bridge et le Desktop désactivent actuellement DFlash2 hors .Greedy. La projection MPP de chaque lot utilise un ordre différent du SIMT à une ligne. Les tests précédents établissent la parité avec le vérificateur courant, pas l’égalité avec le modèle en AR. La configuration du checkpoint mentionne T=1, top_k=64 et top_p=0,95.
- Mesure de qualité seule. Source de M5b et ses poids, un unique modèle chargé. Créer sous .bench des séquences publiques fixes de texte français, code, document et de tokens synthétiques. Tokenizer local (tokenizer.json). Pour des blocs de 16 imposés, vérifier les logits complets sur chaque position (202048, FP32 finis, après le même muse_cap). Deux parcours sur le même état initial, 64 pas AR par cas contre 4 vérifications successives des 16 mêmes IDs, en respectant les clés/valeurs et l’historique puis en testant une continuation AR. Les votes de muse_vote doivent correspondre à l’argmax des scores plafonnés. Vérifier la parité exacte du préfixe et les tailles avant de comparer. Rapporter KL(AR‖lot) et l’inverse sur le vocabulaire intégral, en FP64 avec centrage, moyenne et surtout **maximum** par position à T=1 et T=0,7, désaccords argmax et changements de support top-k. L’écart après troncature peut être infini même si le KL des logits bruts est faible. Mutation d’une ligne et fichier incomplet. Aucun gain/performance à ce stade. Si l’écart est trop important il faudra une nouvelle voie de vérification ou conserver le mode courant. Ne pas modifier les réglages ni activer d’approximation par défaut sur cette seule base.

### Résultats — 2026-12-27

- Préenregistré avant le prototype.

**n4b AR.** [124/8](data/n4b-profile.jsonl), sorties strictes sur la référence et les deux sondes.

**N4b pilote et audit.** [4/4 paires identiques](data/n4b-pilot-ar.jsonl) face à N3a. 124/16, préfill 61,43 → 62,14 (+1,15 %), TTFT 2020 → 1998 ms. 514/32, 110,05 → 114,24 (+3,81 %), TTFT 4672 → 4501 ms, total 5973 → 5801 ms. Decode témoin +0,42/+0,02 %, pic 12913 → 12931 Mio (+18). Profil GDP 61,5 ms, même grille, pression liée à l’unroll à isoler. Vérifier MTP1/MTP2 sur la composition ; garder N4b comme référence. En N4c tester les fragments de 4 sur la colonne locale sans déroulage 128, mêmes tests, pour réduire l’impact mémoire si le gain survit.

**MS0 cas.** Préfixes 121 fr, 75 code, 1916 document et 269 ID synthétiques (`.bench/air/ms0-ids.json`). Sonde `.bench/source/ms0/engine/src/models/muse/ms0_tests.blood`, MS0DIR neuf, `blood test lfm3/ms0_tests.blood -k 'teacher forced KL' --release --timeout 650 --show-output`. Une dernière position imposée ID 991 après les quatre blocs de 16.

**MS0 physique.** 1/1 sur les 4 cas, aucune différence sur les quatre préfixes, 256 votes conformes, 528 lignes écrites. Comparer les vecteurs finis via .bench/air/ms0.py.

**MS0 divergences.** [260 positions × 202048 scores](data/ms0-r0-kl.jsonl), quatre préfixes AR/DF identiques. KL(AR‖lot) à T=1 moyenne 0,000003041/max 0,000028773, T=0,7 moyenne 0,000006519/max 0,000048343. Inverse maxima respectifs 0,000028787 et 0,000048464. Le plafond de 0,01 est respecté sur ces distributions complètes. Les chemins AR et lot ne sont pas bit-identiques, 18647303 sur 52532480 valeurs identiques, 1 argmax différent (synthétique) et 87 ensembles de 64 IDs différents. Aucun bornage de KL des lois tronquées par ces valeurs. Sonde observatrice seulement. Calcul hors ligne par NumPy FP64 centrée, quatre rejets de formats, mutation de 18 sur une coordonnée, invariance à une translation commune contrôlés. Rechercher un chemin de vérification exactement aligné sur l’AR avant toute activation échantillonnée.

**N4c composant.** Réduction de la seule directive 128 à 4, arithmétique et écritures N4b inchangées. 1/1 Nano coupled Metal dont l’oracle de 5 tailles et reprise MTP. CBMC 101/101, 6/6 témoins, Clang ASan/UBSan. AIR mêmes comptages qu’en N4b, deux avertissements inchangés. Pilote direct face à N4b pour quantifier le coût de la directive.

**n4c modèle.** Marqueurs Nano exacts sur 148/148, voir [nano-parity](data/nano-parity.txt).

**n4c binaire.** Compilation moteur et sonde effectuée, [empreintes](data/builds.txt), contrôle numérique CLI 128 IDs égal à A ([données](data/logits.txt)). Vérifier le bridge et les passes actives sur M5-00.

**n4c AR.** [124/8](data/n4c-profile.jsonl), sorties strictes sur la référence et les deux sondes.

## M5-MS1 — Vérification parallèle avec les réductions du modèle cible

**Question.** Peut-on obtenir les mêmes logits bit à bit qu’en décodage unitaire Muse même avec un classifieur top-k et des blocs de vérification ?

### Avant l’essai

- MS0, M5a/b et voie de vérification exacte de Qwen4 en [N60](../2026-12-26/nightshift/EXPERIMENTS.md). Le modèle réel de Muse utilise des projections de taux doubles 5/6/7/8 pour les matrices descendantes 19968×6656 et un lm_head 6656×202112 à 12. L’AR utilise MoeProjection pour les taux pairs sur entrée ≤12288, exl3.qmv_coal16 pour les autres formes. Les produits TensorOps par lots n’ont pas partout les mêmes arrondis.
- Variante MS1a sous .bench, uniquement pendant la vérification d’un bloc. Employer MoeProjectionBatch pour la même famille que MoeProjection, y compris le lm_head (adapter la zone de travail à 4 octets). Utiliser qmm8c au même ordre d’addition que qmv_coal16 pour les taux 5/6/7/8 hors de cette famille, avec spécialisations 6 et 8 en plus. Les projections du préfill et de l’assistant doivent rester intactes. Rejouer MS0 avec les mêmes 4 entrées et les états, l’égalité binaire est requise. Tenter le chemin complet même s’il est plus coûteux que MPP, afin de mesurer ensuite le rendement d’une spéculation exacte avec échantillonnage et d’identifier le poste à optimiser. Aucun élargissement de la loi de tirage ou de l’API avant cet oracle. Les tests de bornes et la sélection des kernels seront approfondis sur les changements retenus.

**N4c pilote.** [4/4 paires identiques](data/n4c-pilot-ar.jsonl) face à N4b. 124/16 préfill 63,11 → 64,22 (+1,77 %), TTFT 1967 → 1933 ms. 514/32 préfill 114,21 → 117,79 (+3,14 %), TTFT 4502 → 4365 ms, total 5801 → 5657 ms, pic 12931 → 12927 Mio. Decode témoin +0,72/+0,58 %. Sur le profil M5-00, np_gdp_batch 61,5 → 37,1 ms. L’effet de la directive sur le code physique final n’est pas observable directement. Conserver N4c, vérifier l’effet sur le petit MTP avec la composition. Ne pas additionner ces résultats.

**MS1a prototype.** Même commande que MS0 avec stage-ms1a sur M5b. Changements temporaires dans muse_model, muse_verify, muse_draft, exl3 et kernels, plus indicateur pendant la vérification dans ms0_tests. Référence AR intégrée.

**ms1a-r0 physique.** Quatre cas de 65 positions et préfixes, calcul de divergences sur les tableaux complets.

**MS1a résultat.** [260/260 positions](data/ms1a-r0-kl.jsonl) de 202048 vecteurs scalaires chacune. 52 532 480 valeurs FP32 bit à bit identiques, KL = 0 dans les deux sens à T=1 et 0,7, 0 écart de support top64, 0 argmax différent. Vérification supplémentaire, toutes les empreintes des lignes AR et les quatre préfixes AR sont égaux à ceux de MS0. Composant prometteur, couverture bornée aux 4 suites et aux lots de 16 puis une continuation. Aucun débit établi. Poursuivre sur les tirages avec d’autres tailles de lots, des rejets et la voie réelle du bridge.

**M6 base FR long.** [Commande terminée](data/m6-base-r2.jsonl), vérifier statut et sémantique du deuxième tour.

**M6 m5b FR long.** [Commande terminée](data/m6-m5b-r2.jsonl), vérifier statut et sémantique du deuxième tour.

**M6 tour français complété.** Contrôle indépendant 512 par réponse, A et M5b ont produit les mêmes 66 puis 140 jetons, la bonne référence et le même arrêt. Sur le second tour, 182/211 ID repris des deux côtés, TTFT 374 → 259 ms, débit décodage 21,22 → 22,25 t/s. La chauffe xhigh reste volontairement limitée à 64. Aucun réglage de l’utilisateur modifié.

**N4c vérification du coût sur les petits lots de N3a.** N4a/b/c modifient aussi np_gdp_batch quand le modèle avance de 2 ou 3 lignes seulement. Après le test du modèle et des refus à chaque profondeur, vérifier d’abord le bridge 124/12 à largeur 1 (sondes) et 2 (trajet strict), puis les deux paires du protocole N3a sur texte 204/64 et code 324/64 comparées à N3a, profondeur 1 et 2. Contrôler si une spécialisation du petit lot est nécessaire. Le témoin utilise la même capture de rejet que N4c.

**N4c MTP1.** [Signatures des sondes](data/n4c-mtp-profile.jsonl) confirmées à largeur 1.

**N4c MTP2.** [Trajet 124/12](data/n4c-check-mtp2.jsonl) confirmé à largeur 2.

## M5-MS2 — Tirage spéculatif et état du générateur aléatoire

**Question.** Peut-on accélérer la génération Muse échantillonnée en validant les propositions par les tirages de la cible d’origine ?

### Avant l’essai

- MS0, MS1, N87, contrat de tirage de Q4Mtp.cycle et target_sampling. Aucun travail sur une variante de Qwen autre que la normale. État de départ M5b/MS1a. Vérifier des candidats **déterministes** de MuseDraft par le même tirage cible et la même graine qu’en AR à chaque position. À la première divergence, garder le tirage cible et abandonner les propositions suivantes sans consommer d’autre tirage. Ajouter le bonus seulement dans la limite de la réponse, et garder le chemin greedy historique intact. Ne pas confondre avec un test probabiliste sur des propositions elles-mêmes échantillonnées.
- MS2a dans le worktree temporaire .bench/source. Réemployer le chemin exact de MS1a avec limitation des nouvelles spécialisations à la vérification. Pour le classement Metal, compacter les scores de 202112 à 202048 en appliquant le même muse_cap dans le tampon de travail après usage. Utiliser TopK.encode_row, sample_ranked_token et TargetDraw. Pour les pénalités ou top_k=0, réutiliser target_pick avec l’historique généré courant après le prompt et avant chaque décision. Garde des requêtes avec image, biais sur logits et contrainte JSON. Vérifier la réutilisation et remettre à zéro les contextes d’assistant incompatibles. Les essais suivants pourront ajuster la largeur efficace dans la limite demandée selon le profil mesuré et optimiser les tuiles de vérification. En cas de coût rédhibitoire ne pas modifier le Desktop par défaut.
- Oracles. Reprendre MS1 et ajouter des lots incomplets (2/3/4/5/7/8/9/15/16), comparer chaque réponse à AR sur les mêmes préfixes, à travers corrections et bonus, avec état du RNG et deux continuations. Tester erreurs, budget, EOS et reconfiguration du cache. Mutation d’une coordonnée/avance et preuve de bornes sur les lignes et les fenêtres. Contrôles de signatures du bridge par `bench_trellis` ajusté pour Muse à T positive, contrôle CLI inchangé. Texte et code synthétiques 144/455 de source, contexte 2048, T=0,7 et T=1, top_k=40, 64 sorties maximum seed 42, variante sans DFlash2 du même binaire. Sonder la largeur 7 puis 15, examiner de vrais cas code/français et l’usage avec pénalités. N’interpréter un débit que si sortie et arrêt sont strictement conformes et le mode actif. Contrôler aussi les configurations gloutonnes existantes. Aucun changement du quant ou de la loi cible.

### Résultats — 2026-12-27

- Préenregistré avant implémentation du tirage.

**N4c MTP1 pilote.** [4/4 paires conformes](data/n4c-pilot-mtp1.jsonl).

**N4c petits lots, décision.** [MTP2](data/n4c-pilot-mtp2.jsonl) 4/4 conformes aussi. MTP1 face à N3a texte/code 204/64 et 324/64, préfill 71,69 → 74,95 (+4,55 %) et 94,74 → 100,74 (+6,34 %), décodage 17,23 → 17,66 et 20,22 → 20,78 t/s, total −3,29/−4,40 %. MTP2 préfill 71,66 → 74,58 (+4,08 %) et 94,95 → 100,08 (+5,40 %), décodage 15,38 → 15,74 et 22,42 → 22,29 t/s, total −2,95/−2,49 %. Pas de besoin observé d’un kernel de repli distinct pour les petites tailles. Aucun bénéfice annoncé pour MTP2 vs AR, ceci compare deux versions du même MTP. N4c intégré localement.

**MS2a formes.** Sonde MS1 étendue en lots de 2/3/4/5/7/8/9/10/16 en français, 15/14/13/12/10 en code, 6/11/15/16/16 sur document et quatre lots de 16 sur synthétique pour couvrir **toutes les tailles 2 à 16**. Comparer les lignes compactées de muse_scores après application du plafonnement par le nouveau kernel et les continuations par rapport aux mêmes 260 calculs séquentiels. `MS0DIR=.../ms2a-r0 blood test lfm3/ms0_tests.blood -k 'teacher forced KL' --release --timeout 650 --show-output`.

**ms2a-r0 physique.** Quatre cas de 65 positions et préfixes, calcul de divergences sur les tableaux complets.

**MS2a r0 non conforme, sonde à corriger.** [Échec conservé](data/ms2a-r0-kl.jsonl), 51 307 776/52 532 480 valeurs, 23 lignes divergentes avec valeurs hors de [−20,20]. L’audit montre exactement les 53 248 premiers floats de la première ligne de chacun des 23 lots altérés. La sonde lisait le scratch `tmp_out` **après** `draft.append`, qui y a encodé la projection FC puis les K/V en FP16. En production `muse_sample_rows` le lit avant cet append. Aucun pilote autorisé sur r0. Révision r1 préenregistrée, seule l’observation des lignes est avancée avant l’append pour correspondre à la durée de vie effective. Même test, mêmes tailles, même moteur, `MS0DIR=.../ms2a-r1`, comparer chaque distribution AR avec MS1a et le vérificateur courant. Écart attendu nul, y compris au rang 0.

**ms2a-r1 physique.** Quatre cas de 65 positions et préfixes, calcul de divergences sur les tableaux complets.

**MS2a r1, tailles 2 à 16 conformes.** [260/260 lignes](data/ms2a-r1-kl.jsonl), 52 532 480/52 532 480 f32 identiques bit à bit AR MS1a = AR MS2a = DF MS2a avant append (assertion SHA par cas, préfixe et position), mêmes top-1 et top-64, KL dans les deux sens nulle aux températures 0,7 et 1. Sonde r0 erronée confirmée. Pour le tirage, ajouter la garde des modes incohérents puis `TB_MUSE_SAMPLE_CHECKPOINT="$M" TB_MUSE_BATCH_DRAFT="$MD" blood test lfm3/muse_sample_tests.blood --release --timeout 650 --show-output`, 4 largeurs sur 24 jetons, 2 cas top-k libre ou pénalités, deux EOS, tailles 0..17, vérification après chaque bloc sur la graine, tous les KV cible actifs et deux continuations forcées.

**MS2a tirages physiques.** 1/1 test exécuté, six cas réels. Préfixe de 40 IDs de code, T=0,7, p=0,95 et k=40, graine 42, arrêts au douzième token (EOS inclus) sur les quatre largeurs. Propositions acceptées 5/6, 8/9, 9/14 et 9/28. Graine 372, k=0 min_p=0,04 puis k=64 rep=1,1 présence=0,5 fréquence=0,2, 24 décisions conformes, 19/31 et 22/22. Graine identique après chaque bloc. 8 785 920 valeurs de KV f16 comparées et deux continuations de 202 048 scores par cas. Les deux EOS cessent après un unique tirage, erreurs de budget ou mode sans tirage. Mutation temporaire sur la consommation aléatoire ensuite, puis rétablissement du test, contrôles greedy, CLI et du bridge.

**MS2a harnais.** Le test `test_muse_draft_launch_and_request` enrichi pour une température 0,6 échoue sur le refus explicite des tirages dans M5-01. Seules les restrictions de température du benchmark Blood sont à lever, en préservant la vérification des compteurs et du mode réellement utilisé.

**MS2a mutation.** Tirage supplémentaire après chaque bloc injecté dans la copie isolée détecté à la première comparaison de graine de muse_sample_oracle ligne 57. 0/1 au mutant. Restauration vérifiée avec cmp avant relance. [Trace du test correct avant mutation](data/ms2a-sample.txt).

**MS2a outil.** Harnais de mesures et tests passés après autorisation des tirages, `ruff check`, `ruff format --check`, `cd tools/inference && python3.12 -B -m unittest discover -p 'test_bench*.py'` (log .bench/log/ms2a-bench-tests.log).

**MS2a restauré.** Test de tirage repassé après suppression du mutant.

**ms2a composants.** Tests physiques ring, QMM, assistant et votes sur Metal terminés, voir .bench/log/ms2a-component.log.

**ms2a retour greedy.** Signatures des sondes comparées à m5b, détail dans [muse-parity](data/muse-parity.txt).

**ms2a production.** Contrôle CLI 523 conforme à m5b [logits](data/logits.txt), [artefacts](data/builds.txt).

**MS2a conformité.** 46/46 côté outils, 17/17 composants Metal, 1/1 sonde M5b vs MS2a (21 619 136 scores, 106 430 464 octets KV), 1/1 oracle de tirage rétabli. Étendre maintenant `verify_muse_votes.sh` sur les expressions réelles de fenêtre, deux EOS, limites d’accès et application des tailles de logits. CBMC sans hypothèse sur l’égalité d’une proposition et d’un tirage, jusqu’à 16 décisions, 1 048 576 positions. Le tirage lui-même est symbolique, pas une preuve du GPU.

**MS2a CBMC.** `CBMC=.../kani-0.68.0/bin/cbmc sh .bench/source/ms2a/tools/proofs/verify_muse_votes.sh` 89/89 obligations avec --unwind 17 et assertions de déroulage, 32/32 témoins y compris dernière colonne et remplissage, EOS, premier refus, bonus et plein budget. L’avertissement de déroulage ne concerne que l’invocation distincte de couverture. Précontrôle du bridge réel texte/code en mode échantillonné, 16 jetons, largeur 7 vs AR, un tour de validation par situation.

**MS2a bridge.** [2/2 conformes](data/ms2a-check.jsonl) pour les 16 premières sorties, y compris les IDs, arrêt, hash de texte et mode d’exécution réels. Préfixes 340 et 659. Même texte de démarrage des deux cas, donc contrôle limité. Pilote apparié AR/DFlash2 7/DFlash2 15 puis 15/7/AR, temps à chaud distincts du chargement. Profil supplémentaire des étapes `bench_metal` sur texte 340/24 largeur 7 T0,7 pour rechercher une réduction du coût de vérification.

## M5-MS3 — Conversations, outils et annulation de Muse

**Question.** Tirer un jeton cible à chaque rang du bloc reste-t-il identique et rentable sur des conversations normales et après annulation du préfill ?

### Avant l’essai

- M1, M5-01, M6, MS0..2, MB-03, N98. Ajouter au banc réel `bench_muse.py` le choix de largeur Blood, T et pénalité de présence, conserver le protocole et les bras historiques par défaut. Exiger les compteurs actifs et la largeur réelle pour Blood DFlash2. Ajouter la possibilité d’interrompre à la première notification de préfill partiel (prompt long doc127 pour ce premier tour), exiger la reprise, refuser de confondre annulation en décodage et préfill. Tests faux processus, erreurs/paramètres, vérification des événements, limites de temps et isolement existant.
- Le premier passage de correction utilise le même .bench/bin/ms2a en AR puis assistant largeur 7, `--arms blood --draft-width 7 --temperature 0.7 --pairs 1 --warmup --tokens 256 --case hello-low --case code --case fr --case weather --case cancel --cancel-prefill`, contexte 1 048 576, seed=42, k=40, p=1, réutilisation fr et reprise cancel, même matériel/alimentation que M6. Comparer les signatures des jetons, texte, flux et outil, arrêt et préfixe, état du draft et fraîcheur du second tour. Tester aussi les pénalités sur un sous-ensemble, puis une passe inverse pour les scénarios utiles et une ou plusieurs autres largeurs si corroboré par le profil. Ne jamais présenter les gains sur la répétition de texte synthétique seuls comme représentatifs.
- Test de première annulation pendant le préfill de M1 à reprendre aussi en mode historique si nécessaire pour comparer la latence. Toute nouvelle condition doit être identifiée avant l’essai.

### Résultats — 2026-12-27

- Préenregistré avant modification du banc.

**MS3 témoin initial.** `python3.12 -B -m unittest test_bench_muse.MuseTests.test_sampled_draft_and_prefill_recovery` échoue avant ajout des options (SystemExit 2, options inconnues).

**MS2a pilote synthétique, prometteur.** [ABCCBA, 8/8 comparaisons conformes](data/ms2a-pilot.jsonl). Décodage AR→DF7→DF15 en jetons/s. Texte 340/64 T0,7 7,59 → 18,92 → 22,09. Code 659/64 T1 7,44 → 18,83 → 21,86. Durée totale 10,074 → 5,161 → 4,697 s et 11,813 → 6,793 → 6,358 s. Contreparties préfill −3,1 à −4 %, TTFT texte 1770 → 1831 → 1845 ms et code 3341 → 3448 → 3476 ms, empreinte de pointe processus 10 286 → 11 712 MiB avec assistant chargé. La même empreinte deb64b64 sur les deux réponses indique un démarrage répétitif très favorable, ce n’est pas un gain généralisable sans les mesures MS3.

**MS3 banc.** 8/8 tests Python de `test_bench_muse` après ajout des options, dont quatre notifications fautives, refus des entrées invalides, faux processus et interruption. Ruff format et check propres. Premier essai réel de correction prévu ci-dessus.

## M5-MS4 — Formats de projection Mul1 pour le vérificateur

**Question.** Les couches acceptées par le chargeur Muse sont-elles toutes couvertes par le nouveau vérificateur de tirage ?

### Avant l’essai

- Audit MS2, N87, N98, `muse_linear`, `Kernels.qmv`, `qmm_rows`, `MoeProjection` et `mul1_parity_tests.blood`. Le checkpoint cible 3 bpw observé passe, mais le chargeur accepte rate2=10 pour une éventuelle projection descendante de 19 968 entrées. L’entrée MS2a `project_mul1_verify` refuse ce cas. Le produit AR utilise alors le QMV de base par paires de colonnes. La branche QMM classique expose la même partition, sans activer qmm8c sur cette forme. N’étendre que cette garde après reproduction. Pas de changement de quantification.
- Dans .bench/source/ms4a, tests de comparaison à la série de vraies projections indépendantes à un jeton, mots de poids, signes et activations pseudo-aléatoires, contrôle des sentinelles, finitude et bits pour 2/8/9/16 lignes. Matrices Mul1 à 19 968 entrées, 128 sorties rate2=5,6,7,8,10 et 6656 entrées rate2=5,6,7,8,10,12. Vérifier aussi un batch hors limites. `TB_MUL1_PARITY=1 blood test lfm3/mul1_parity_tests.blood -k 'Mul1' --release --timeout 420 --show-output`. Vérifier le contrat des offsets existant par `sh tools/proofs/verify_mul1.sh --cbmc` lors du contrôle de l’intégration. Aucun gain recherché sur la correction du cas absent des poids locaux. Le débit MS2a ne sera retenu que comme résultat de prototype. Vérifier la composition finale.

### Résultats — 2026-12-27

- Préenregistré avant reproduction.

**MS3a r0 physique.** [Six échanges utiles et deux annulations](data/ms3a-r0.jsonl). Identité de l’empreinte des IDs, texte, flux, outil, arrêt et préfixe pour les six, oracles de réponse ok. Chauffe xhigh limitée à 64 sans réponse des deux côtés. Annulation confirmée après notification de 128 jetons en 624/603 ms, puis reprise exacte 43 jetons sans réemploi. AR puis DF7 au décodage (jetons/s), Hello 7,30 → 14,62, code 7,53 → 14,62, français 7,45 → 10,64 puis 7,33 → 8,90 (182 en cache), outil 7,24 → 18,68, reprise 7,23 → 15,76. 83/126 propositions acceptées sur code et 122/350 au second tour français. Durée totale code 14,175 → 7,765 s et second tour français 23,442 → 19,358 s. Projection positive mais un seul ordre encore. Prévoir l’ordre inverse, une comparaison DF15, le test de pénalités et une largeur intermédiaire si justifiée par le coût du vérificateur.

**MS4a témoin initial.** 0/1 attendu mais le lanceur Blood masque le message de metal.Error dans la sortie (.bench/log/ms4a-before.log). Ajouter un diagnostic de forme et le message exact, même code moteur, même test ciblé `-k "Mul1 Muse"` avant le correctif pour localiser l’échec.

**MS4a diagnostic.** Échec localisé à rows=19968 rate=10 batch=2, `Invalid ordered Mul1 verification batch` dans .bench/log/ms4a-diag.log, conforme à l’hypothèse. Autoriser rate=10 en gardant la branche générique.

**MS4a rate2=10 corrigé.** 2/2 tests physiques Mul1 passés, dont le nouveau test 44 combinaisons forme/rate2/lot, 49 280 résultats f32 strictement égaux aux projections une ligne, finis et bornes de destination intactes. Cas batch de vérification 0/1/17 refusés. Résultat de composant, pas de checkpoint complet pour chaque combinaison. Variante à intégrer à MS2.

**MS2a profil.** [24 sorties à T0,7](data/ms2a-profile.jsonl). Identité de l’empreinte au bit près entre mesure légère, étapes Metal et binaire non instrumenté. 20/23 propositions en quatre blocs. Après premier delta, qmm8c 497,42 ms (47,8 % des étapes), moe_qmv_mul1_batch_k3 332,19 ms (31,9 %), Muse split8 65,89 ms (6,3 %), batch_k6 61,72 ms (5,9 %). Premier intervalle inclut du décodage. La prépondérance de qmm8c et K3 jusque-là absente motive deux nouvelles spécialisations.

**MS3a r1 préenregistré.** Même .bench/bin/ms2a sur secteur après retour à la pression normale, mêmes cas et arguments que r0 avec `--arms blood-dflash` puis `--arms blood-ar` séparément pour inverser l’ordre. Le bras AR n’utilise pas d’option de largeur. Contrôle de répétabilité et de stabilité des signatures. Prévoir ensuite 15 pour les cas sans annulation et présence=0,25 à largeur 7 sur code et fr.

## M5-MS5 — Vérification sur huit lignes complètes

**Question.** Peut-on réduire le coût de vérification des blocs échantillonnés de Muse sans changer les logits ?

### Avant l’essai

- MS1..4, M5-Q2, M2, N03, N49, [MB-03](../2026-12-26/muse-blood.md). MS2a 340/24 largeur 7 laisse 47,8 % de qmm8c Mul1, 31,9 % batch_k3 et 5,9 % batch_k6. Il applique à la fois un masque sur chaque itération des 8 lignes Mul1 complètes de qmm8c, et la version masquée à 16 jetons du code entier sur les lots de 8. Seuls les MCG ont déjà la variante sans masque et le chemin Qwen dédié, un cas similaire pour deux lignes. Ces charges spécifiques au nouveau tirage Blood n’étaient pas présentes lors des essais du draft glouton.
- MS5a sur source MS4a. Conserver ordre, affectation SIMD, FMA, poids et formats. Instancier les voies non masquées de qmm_coal_fast pour rate2 5..8 uniquement sur tuiles entières de huit. Pour les lots de huit de MoeProjectionBatch, BT=8 et PT=4 sans masque, un seul groupe de jetons, préserver l’entrée de vérification Qwen. Tests des deux modes. Variantes suivantes à décider à partir du profil, notamment lecture Mul1 groupée et mises en registre plus courtes.
- Validation `TB_MUL1_PARITY=1` étendue MS4, masque/champs, bords 2/8/9/16, protections en dehors des lignes, CBMC des index dans verify_mul1 et du cas BT=8. Sonde MS2 r1 complète sur 2..16 rangs et KL exigée nulle sans variation des états du RNG, six cas physiques MS2, parité avec le CLI à 523, benchmark instrumenté 340/24 T0,7 largeur 7 avec garde des IDs. Si prometteur, pilote AB/BA sur deux types de prompt à 64 sorties face à MS2a, 7 et/ou 15 selon étendue. Ne pas additionner des gains ni attribuer des variations de débit à une branche non prise. Compositions réelles MS3 ensuite. Applications inchangées.

### Résultats — 2026-12-27

- Préenregistré avant prototypes.

**ms3a r1 dflash.** Passage terminé [JSONL](data/ms3a-r1-dflash.jsonl) à contrôler par paires.

**ms3a r1 ar.** Passage terminé [JSONL](data/ms3a-r1-ar.jsonl) à contrôler par paires.

**MS3a r1, validation en ordre inverse.** Six signatures identiques, six réponses et l’appel d’outil corrects, 182 jetons réemployés au second tour français. Décodage AR→DF7 code 7,37 → 14,63, français 7,34 → 10,65 puis 7,39 → 8,91, outil 7,42 → 18,69, reprise 7,44 → 15,75 jetons/s. Préfill et TTFT mixtes/variables, pas de gain attribué. Durée totale du code 14,525 → 7,737 s, second tour 23,262 → 19,345. Annulation 609/616 ms après le jalon de préfill 128 puis reprise exacte dans les deux sens. La première commande déjà soumise après l’événement reçoit vraisemblablement le signal pendant son exécution. Le débit réel échantillonné DF7 est reproductible sur ces cas.

**MS5a contrat initial.** Extraction de verify_qwen_bt4 interrompue (aucune obligation). Le snapshot Muse issu de la référence isolée n’incluait pas la spécialisation Q2 à 2 lignes dont le contrat vérifie la présence. Recomposer avec les cinq lignes de Q2 à l’intérieur de LFM3_MOE_BATCH_VERIFY uniquement, branche non compilée par Muse. Réessayer les preuves sur la composition, puis contrôles prévus.

**MS5a BT.** ASan/UBSan, 102/102 obligations et 5/5 témoins pour Q2, 102/102 et 5/5 pour les autres lots de 1 à 16, largeur 8 incluse. Contrats des offsets et de la sélection, entrées alignées 128..12 288, sorties 128..248 320, K2..6, tous les index valides, aucune assertion inatteignable indiquée.

**MS5a Mul1.** `verify_mul1.sh --cbmc` passé sur .bench/source/ms5a, ASan/UBSan, 24 configurations à 114/114 obligations et 5/5 témoins. 4 rates × 6 largeurs, coordonnées de tuile, 0..155 itérations, sélecteur entier ou partiel pour 1..floor(UINT32_MAX/16) lignes. Absence d’hypothèse sur les résultats flottants.

**ms5a formes.** Deux tests Mul1 sur Metal, référence de projection indépendante à une ligne. Nouvel oracle 49 280 valeurs.

**ms5a-r0 physique.** Quatre cas de 65 positions et préfixes, calcul de divergences sur les tableaux complets.

**ms5a KL.** [260 lignes](data/ms5a-r0-kl.jsonl), 52 532 480 valeurs FP32 contrôlées bit à bit, KL nulle dans les deux sens à 0,7 et 1, classement identique y compris top64, continuité AR vérifiée vs ms1a-r0.

**ms5a séquences.** Test de tirage AR contre les blocs de vérification, budgets et EOS, six séries complètes. Référence et candidats en production ensuite.

**ms5a CLI.** Logits identiques aux 523 premières entrées, hashes [builds](data/builds.txt) et [logits](data/logits.txt).

**MS5a profil 340/24 largeur 7.** [Même ID, 20/23 en quatre blocs](data/ms5a-profile.jsonl). Après premier delta, sur neuf commandes GPU et 5 645 dispatchs inchangés on passe de 1 030,1 à 765,3 ms en mesure légère, qmm8c de 497,42 à 391,38 ms, K3 de 332,19 à 219,94 ms et K6 de 61,72 à 38,51 ms dans la passe détaillée. Le coût des chemins complets baisse effectivement. Déclenche les pilotes à largeur 7, puis 15 pour inclure les groupes de deux tuiles.

## M5-D0 — Parcours Desktop et Pi face au terminal

**Question.** Le rendu du Desktop 3.1.2 et Pi freinent-ils le même moteur lancé directement au terminal ?

### Avant l’essai

- Base Git 5e4273a. [N113 et N115](../2026-12-26/nightshift/EXPERIMENTS.md) chronométraient le transport seul ou la scène à horloge simulée. [Pi historique](../2026-12-23/blood-sampling.md) et [REL311](desktop-311-bridge.md) utilisent d’autres versions et chemins. Nouveau cas réel Blood 0.0.24, Desktop → serveur local privé Pi 1.8.0 → processus bridge. `desktop/app/engine/lifecycle.blood` choisit toujours le serveur quand le chemin Pi existe. Le test muse_live_tests n’active pas Pi et n’affiche pas la scène. Mesurer aussi la requête privée réellement produite, à l’identique, au moteur directement. Matériel, limites et versions M5-00. Dépendances d’interface des fichiers package.lock (ui 41b020de0), Pi de l’archive cache de l’app 3.1.2 locale contrôlée par install_pi.sh. Aucun fichier de profil utilisateur, réseau externe, projet réel ni remplacement d’app.
- Faire une copie instrumentée jetable du Desktop et du serveur dans le cache isolé. Démarrer en `--headless-daemon` du moteur de fenêtre Blood pour exercer chargement des polices, vrai rendu Metal hors écran, mise à jour et sauvegarde du chat. Déclencher `.Send` sur des demandes synthétiques déterministes depuis un espace jetable. Compter les rendus et relever temps, mémoire et usage de processus. Capturer côté serveur les seules lignes locales de génération et de fin de ces fixtures, sans en-tête d’accès, pour les rejouer sur le même moteur en terminal (mêmes IDs d’entrée, tokens de sortie, seed, cache, options, assistant, contexte). Ne conserver dans les traces partagées que compteurs et empreintes. Vérifier la parité, les erreurs, les délais bornés et l’arrêt de la chaîne. Le mécanisme de diagnostic ne fait pas partie du produit. Si les compteurs Metal n’augmentent pas ou si les sorties divergent, ne pas qualifier le gain du rendu. Le compositeur physique, la fréquence d’écran et les actions manuelles restent hors protocole.
- Démarrer sur LFM3 v2 5 bpw, le plus susceptible d’être freiné à haute cadence. Essayer aussi tirages Muse et les deux autres familles normales sur code court, selon mémoire et traces du premier diagnostic. Communiquer séparément chargement/temps utilisateur/TTFT, préfill/décodage interne, RSS/empreinte, présence du rendu. Première exécution pour valider la fixture. Au moins deux paires en ordre opposé pour les chemins retenus. Pour les chiffres de débit moteur, une seule inférence en cours, app et moteur comparés comme une seule charge lors du test du rendu. Distinguer coûts d’activité et capacité mémoire. Vérifier à part le mode agent à outils sur les tests isolés du dépôt.
- Rendu visé identique au produit, lisibilité et fréquence d’apparition du flux inchangées. Préserver les styles, le mode clair, le mode sombre, les libellés natifs, les tailles et contrôles déjà présents. Le seul changement de réglage envisagé relève du statut réel du brouillon Muse. Examiner les copies d’écran en 820/1440 points ou aux formats d’origine, les interactions et le comportement pendant un tour avant intégration.

### Résultats — 2026-12-27

- Préenregistré avant le banc de l’application.

**MS5a ×7 pilote.** [ABBA, 4/4 conformes](data/ms5a-w7.jsonl). Face à MS2a texte/code sur 340/64 et 659/64, décodage 18,89 → 27,48 (+45,44 %) et 18,77 → 26,97 (+43,67 %), durée totale −20,04/−14,38 %, TTFT +0,61/+1,44 %, préfill −0,60/−1,40 % sans branche modifiée, pic physique 11 713 MiB stable. Cette séquence répétitive est particulièrement favorable. Conservation locale pour qualification sur les cas réels. Lancer le contrôle de largeur 15 prévu.

**D0 protocole précisé.** Archive locale Pi tar.gz 1.8.0 d5e34f47eea56ec0aad6ef1a3bebb7256dc33392cae5b642f51a35a8443604c4 conforme au script. Polices recopiées du paquet build 149. L’exécutable de contrôle utilise la boucle normale `run_window` à travers des copies préparées de `desktop/app/main.blood` et du serveur `api.blood`. Seule la fixture remplace le démarrage du profil normal par un dossier vide, l’envoi automatique de deux messages de texte (+ un court amorçage), l’arrêt après mesure et deux points d’observation serveur côté bridge. Utiliser uniquement le support hors écran de `ui/mac/shell_mac.m` à l’empreinte 76cd50b4..., sans manuscrit ni outil externe. Côté modèle, même binaire production entre Terminal et Desktop, LFM3 d’abord, contexte demandé 8 192, 128 sorties maximum sur les deux messages, température 0, pénalités neutres, amorçage court, namespace, graine et options des messages capturés rejoués tels quels. Flux privé local, pas de requête de l’historique réel. Répartir les autres formes après vérification. Mesurer aussi la pile de tests/builds dans cette copie, en l’absence de tâche GPU.

**MS5a ×15 pilote.** [ABBA, 4/4 conformes](data/ms5a-w15.jsonl) rapportés à MS2a ×15. 22,09 → 26,48 jetons/s et 21,88 → 26,43 (+19,84/+20,82 %), total −9,47/−7,03 %, TTFT +1,68/+1,54 %. Le chemin 8 lignes entier de MoeProjectionBatch ne bénéficie qu’aux derniers blocs de cette largeur sauf refus à la fin, celui de qmm8c s’applique deux fois par bloc plein. Déclencher le contrôle de composition non synthétique MS3, `--arms blood-dflash --draft-width 7` puis 15, T=0,7, 256 tokens, à l’identique de MS3a pour 7, sans les annulations pour 15. Référence MS3a AR et DF7 déjà mesurée en AB/BA sur les mêmes séquences. Comparaison exploratoire tant que non appariée.

**ms5a-natural-w7 physique.** [Mesures](data/ms5a-natural-w7.jsonl) terminées. Comparaison des échanges avec les contrôles MS3a.

**MS5a ×7 sur cas réels.** Identité de 487 jetons générés sur six réponses (29+101+70+171+73+43), flux, outils, arrêts et cache, annulation au jalon 128 puis reprise. Face au r0 AR de MS3, décodage 7,30 → 21,73, 7,53 → 21,71 (code), 7,45 → 15,93 et 7,33 → 12,97 (français), 7,24 → 26,85 (outil), 7,23 → 22,86 (reprise). Totaux code 14,175 → 5,526 s, second tour 23,442 → 13,371 s. Le pic mémoire avec assistant et les TTFT parfois plus longs restent à prendre en compte, le gain réel ne s’applique pas au préfill. Les mêmes 83/126 et 122/350 propositions acceptées confirment l’amélioration du coût de vérification.

**ms5a-natural-w15 physique.** [Mesures](data/ms5a-natural-w15.jsonl) terminées. Comparaison des échanges avec les contrôles MS3a.

**MS5a ×15, décision.** [Même 444 jetons utiles, cinq réponses conformes](data/ms5a-natural-w15.jsonl). Au décodage 15,54/15,56/9,98/7,46/24,84 t/s dans le même ordre. En français 2, 124 acceptations sur 720 contre 122/350 pour ×7. L’audit montre deux tuiles qmm8c complètes par couche, une grande partie de la seconde est souvent ignorée après le premier écart. ×7 réduit les travaux inutiles en tirage. Garder la largeur 15 en glouton, respecter toute largeur demandée et proposer 7 pour le tirage normal. MS5a, MS4a, MS2a et M5b intégrés au moteur local avec les tests et contrats. Composition avec les autres familles à qualifier, aucune modification de l’app installée. Les tests de présence de MS3 restent prévus sur cette version.

**D0 assemblage.** `desktop/packaging/install_pi.sh` (sans téléchargement, archive vérifiée), `blood pkg fetch && blood load . && blood check --frozen && blood build {trellis,trellis_server}.main --frozen --release` dans les deux copies. Sources d’observation sous .bench/air/d0.py. Test de faisabilité, pas un chiffre de gain de compilation.

**D0 premier assemblage.** `desktop` temporaire p0 construit, 7,85 s de build après résolution, 13 dépendances, 1 478 576 192 octets de pic. Serveur refusé par `blood load` : fournir std.sys.Host dans une fonction auxiliaire est invalide. Déplacer la sortie de traces dans la boucle serveur disposant déjà du droit Fs et garder uniquement les deux lignes temporaires dans l’API du banc. Refaire résolution et build serveur seulement.

**D0 serveur.** 5 dépendances vérifiées, `blood load`, `check --frozen` et build 2,52 s passés. Desktop 63cd5f0ae3d955d7a828b8aad4fc8bd0ed5c61c2be7e00a16ae400231c0cf521, serveur 1554dbdab3f975cdaa32ad0728eb1a339c129bd8bfee615bc15cff7c0019e173. Référence .bench/bin/base moteur réel sur LFM3 v2, sans draft. Premier lancement isolé `env -i HOME=<vide> ... BLOOD_UI_METAL_TRACE=30 trellis-p0 --headless-daemon` via garde 170 s. Compter 3 paires de traces, préfill/décode de chaque tour et rendus avant comparaisons.

**D0 r0 — diagnostic et correction du protocole.** Échec de la condition « trois paires ». Le parcours est allé jusqu’au bout, 153,04 s, empreinte du Desktop 166 396 840 octets et 247 groupes de 30 rendus Metal hors écran. Cinq générations au lieu de trois. LFM3 demande 8192, exécute 30 puis 6551 jetons à effort max (97,90 puis 79,01 t/s). Pi a alors résumé le contexte en deux requêtes de 760 et 1207 jetons (96,68 et 95,56 t/s), puis produit 3524 jetons au 3e tour (80,94 t/s). Le débit du résumé 2 était enregistré comme celui du tour. Les trois tours ne sont pas un benchmark comparatif. Audit de pi_models et pi_tests « Chat uses the entire negotiated capacity independently of the stored reply cap » : la limite 128 est une ancienne préférence sans effet dans Chat, volontairement. LFM3 n’a que off ou max. On ne la réintroduira pas et on conserve la compaction. La référence r0 et son journal brut restent sous .bench/isolated/d0/d0-lfm-r0 et .bench/log/d0-lfm-r0.log (privés). Le second tour compte 28 905 ticks pour 104 s, nettement plus que les 40–62/s demandés. Examiner en particulier la file des réveils du Desktop.

**D0 r1.** Pour isoler le flux sans compaction, nouvel exécutable de banc p0a, serveur p0 et moteur inchangés. Conserver 8192 de contexte et les trois tours et demander explicitement off sur LFM3/Qwen4/Nano, low sur Muse, conformément à leurs capacités. Des réponses bornées par la demande permettent d’exercer le rendu du texte et du code sans forcer une troncature ou changer l’API privée. Relever les intervalles réels des Tick et le nombre de frames pour vérifier le diagnostic r0. Tests de rejeu sur erreurs et trois fins authentifiées par leur empreinte avant comparaison. Aucun réglage de cette fixture ne devient un défaut du produit.

**D0 r1.** Build p0a fcbbca527e82567e3294330bbae5098ae83ebeb92d0fe95f18f58ed2afee0119, 6,64 s. Parcours terminé 6,63 s, 1,04 s user + 0,34 sys, empreinte Desktop 156 992 424 octets, 262 rendus Metal (262 = 8×30 + 22). 812/855/1060 entrées, 0/813/1016 en cache, 2/162/235 sorties. Le dernier tour montre 127 ticks dont zéro à moins de 12 ms pour 2,76 s et 242 appels à draw. Lecture du runner : une animation ou un timer peuvent provoquer chacun leurs dessins. Hors forte charge r0, la cadence du pont reste normale. Les profils et les noms de tâche figurent dans le message système de Pi. Pour la paire inversée, figer le seul nom de tâche dans la copie de test, réutiliser le même chemin après avoir déplacé chaque profil jetable, et figer la graine serveur sur les trois requêtes. Le rejeu direct de r1 validera d’abord la stricte identité des requêtes/réponses et de l’historique de cache avant d’exploiter les temps.

**D0 p0b build initial.** Desktop compilé. Le serveur a signalé l’erreur « expected exactly one build entry » car la base Blood était déjà attribuée au Desktop et `blood check --frozen` ne l’a pas remise à jour. Séparer les bases du serveur et de l’app avant de reconstruire uniquement le serveur.

**D0 tests de rejet, première tentative.** Les 21 cas de corruption attendus ont été détectés. Le faux enfant silencieux a bien été arrêté par le lecteur mais le test ne capturait pas son exception OperationTimeout spécifique. Étendre uniquement les exceptions attendues par le banc, relancer les trois interruptions et contrôler l’absence d’enfant vivant.

**D0 r1 rejoué.** 24 rejets et fermeture de chaque enfant vérifiés, identité acceptée. [Trois requêtes envoyées à base, historique et 399 sorties identiques](data/d0-lfm-r1-t.json). Tours chauds 97,46 et 94,24 t/s avec rendu contre 97,28 et 92,51 au terminal. Latence murale 1923 et 2759 ms contre 1700 et 2575. Premier signal de surcoût au lancement de Pi à chaque tour, aucun gain revendiqué. App de test p0b 4b1cb9009f6ac1231028d4197b4360b9387cab7b6a37b8ee9d3a51e10d4a3e9c, serveur 00ace296aa175784d477c1ba2683259bc1b599519c660133d9d5a76ac15958c3 après nouvelle base, mêmes paramètres avec identifiant et graine fixes. Lancer les deux paires LFM3 v2 de D0 sur la même entrée. L’ordre est GUI, terminal, terminal, GUI, le 1er tour de chaque lancement sert de chauffe.

**D0 p0b LFM3.** [GUI puis terminal](data/d0-lfm-b1-t.json), [terminal puis GUI](data/d0-lfm-b2-t.json). 327 jetons identiques, cache et graine inclus sur les deux paires. Moyennes terminal puis GUI, texte 95,01 → 97,08 (+2,18 %) et code 97,66 → 95,64 (−2,07 %) t/s. Préfill 808 jetons 2053,5 → 2027,9 t/s puis 42 et 44 nouveaux jetons à 1097 → 1092 et 1138 → 1188 t/s. Surcoût mural des tours chauds avec RPC et interface +193 et +259 ms. Pas de chute forte sur ces tours courts, dispersion notable. La phase de chargement varie davantage. Desktop/CONTRACT.md impose un processus Pi neuf à chaque tour avec les autorisations du tour. Ne pas le garder chargé en fond. `activity_watch` programme un nouveau .Tick toutes les 10 s. Chaque .Tick arme à son tour une nouvelle boucle pendant un chat long. Cela peut expliquer les 28 905 réveils de r0. Vérifier la cause dans D2. D0 continue sur Qwen4 normal sans MTP avec exactement la même fixture p0b et le même moteur de référence.

## M5-D2 — Minuterie partagée et contrôle de pression

**Question.** Peut-on empêcher les boucles de lecture du moteur de se multiplier pendant un chat long, avec les mêmes fréquences de suivi et des fonctionnalités identiques ?

### Avant l’essai

- M5-D0 r0 suggère des réveils quadratiques. N113/N115 ne testaient pas cette superposition dans la durée. Audit du code 5e4273a. `activity_watch` de desktop/app/lab/acceleration.blood arme `.Tick` toutes les 10 s. `mac_sys_sync` utilise le même message à 50 ms pour les transferts. Chaque .Tick réarme ensuite le sondage du bridge tant qu’un tour est actif. Les messages ordinaires réarment aussi celui de Decision s’il est actif. Le runner 41b020de redessine après chaque `end_on_pump`. Le 2e tour de r0 long de 104 s a plus de 4 fois le maximum demandé de 62,5 lectures/s.
- Faire un test rouge via `activity_watch` réel qui vérifie que le contrôle mémoire n’émet plus de .Tick. Prévoir un réveil indépendant, distinct du sondage rapide partagé, et au plus un timer court en attente. Permettre le réarmement après livraison et le retour au repos. Vérifier les intersections démarrage, décision, événements réseau et assistant avec outils. Conserver les délais en usage isolé 10/16/25/50/80 ms, les contrôles mémoire, l’inactivité et la cadence visible. Tester les ordres d’armement et les limites, le traitement des réveils périmés et les simulations à horloge contrôlée. Inspecter l’invalidation réelle du runner. Blood check --frozen, tests ciblés puis suite Desktop et contrôle source dans les limites des outils du dépôt. Aucune nouvelle dépendance prévue.
- Banc D0 sur la base de p0b et la même archive Pi. En plus de la vérification fonctionnelle par rejeu exact, confronter deux versions instrumentées de la vraie fenêtre sur une réponse assez longue pour au moins deux alarmes de contrôle mémoire. Compter les appels, les réveils en moins de 12 ms, le nombre de dessins de scène et de présentations Metal, CPU et empreinte Desktop, débit et latence. Conserver tous les contrôles sur le flux, sans changer l’esthétique. Si une requête de test dépasse le délai, limiter uniquement la fixture du banc dans les deux bras et redéfinir la référence. Vérification visuelle sur scènes hors écran, aucun paquet installé. Alimentation et versions de M5-00.

**D0 Qwen4 normal b1, interrompu.** Le modèle glouton sans pénalités tourne en répétition sur la 2e génération de la fixture historique. Après plus de 10 900 octets produits pour les douze lignes demandées, interruption via SIGUSR1 de notre seul processus de test, erreur « generation was cancelled » confirmée, les quatre processus du banc sont bien arrêtés. 109,98 s, 15,13 s user, 4,05 sys, 260 588 600 octets d’empreinte Desktop. Aucune comparaison de débit. Le texte en boucle n’est pas assimilé à une sortie correcte.

**D0 c.** Banc modifié uniquement sur la limite envoyée au serveur de test, 128 par requête sur Qwen4, Nano et Muse (hors cas long D2). Le Desktop livré garde toute la capacité. Rejeu strict des mêmes plafonds avec le même moteur. Accepter une sortie finie par limite seulement si elle la déclare et produit exactement les 128 jetons, distinguer son statut de l’arrêt naturel. Les tours courts et la sortie coupée ne qualifient pas la pertinence. C’est un essai d’identité et de débit. Les tâches et semences restent figées, serveur p0b identique.

**D2 reproduction.** `cd desktop && blood pkg fetch && blood load . && blood test app/engine/lifecycle_tests.blood --frozen -k "memory watchdog" --guard --show-output` sur la version non modifiée avec le nouveau test, 0/1 à la ligne 208. Le rappel de pression émet bien un .Tick du moteur. Corriger l’armement puis relancer.

**D0 c Qwen4 normal — mesuré.** 26 rejets et deux fins par plafond vérifiés. Desktop p0c 2a7f8b85c84d7bf0f90958363fa974e53e66606451ac2c64d80994366895d2da. [GUI puis terminal](data/d0-q-c1-t.json), [terminal puis GUI](data/d0-q-c2-t.json). Identité des 258 sorties, dont 128 et 128 par plafond. Moyennes terminal puis GUI, préfill au chargement 962 jetons 249,2 → 239,8 t/s, tour 2 après 963 réutilisés 202,1 → 199,2 t/s, tour 3 1043 sans réemploi 295,6 → 287,3. Décodage des deux tours chauds 36,22 → 35,20 (−2,82 %) puis 37,94 → 36,22 (−4,52 %). Écart mural +327 et +499 ms. Réveil en moins de 12 ms au tour 3 pour 250/534 et 248/534 appels, contre 1/187 et 0/186 au tour 2, conforme à l’hypothèse D2. D2 comparera la correction à ces traces et en opposition d’ordre. 10 secondes à attendre se sont bien superposées à la lecture. Les résultats restent des pilotes sur ce rendu hors écran avec attente de présentation synchrone.

**D2 code local.** `arm_poll` partage l’armement des délais courts, y compris les transferts. Le 1er en attente est conservé jusqu’à livraison. À l’intersection de deux modes, un délai plus court peut donc attendre le rappel déjà programmé (au maximum l’ancien délai court de 80 ms). `.PressureWake` vérifie sa propre échéance et repasse par les contrôles d’inactivité, sans lecture du moteur. `blood check --frozen && blood test app/engine/lifecycle_tests.blood --frozen --guard --show-output` réussi, 8/8 dont le témoin précédemment rouge et les 25 couples de délais avec réception, approbation et retour au repos. Vérifier la parité des trois requêtes/réponses et de la cache de D0-c1 pour quatre passages GUI (p2c, p0c, p0c, p2c), Qwen4 normal moteur base. Les mesures de chaque passage ne sont retenues qu’après la comparaison avec le rejeu strict.

**D2 Qwen4, validé pour le nombre de réveils.** p2c c62fa3059a1fd55f878fa892a89065cd18d3a7c694c3ab39ba4890494e86dcfc. Ordre [B1](data/d2-q-c-b1-t.json), [A1](data/d2-q-c-a1-t.json), [A2](data/d2-q-c-a2-t.json), [B2](data/d2-q-c-b2-t.json). Mêmes 258 sorties, mêmes entrées et cache sur les 4 processus. Tour 3 A → B, 537 → 287,5 réveils (−46,46 %), 248 → 0,5 intervalles sous 12 ms, 554 → 305,5 appels à draw (−44,86 %), 22,73 → 16,86 ms de construction de scène. 285,87 → 286,92 t/s de préfill et 36,18 → 35,98 de décode, 7399 → 7394 ms de temps utilisateur. Tour 2 35,05 → 34,87 t/s. Séquence entière 18,80 → 19,08 s. Le runner regroupe déjà les présentations, 717 → 716. CPU user 1,295 → 1,325 s et sys 2,375 → 2,42 s. Empreinte 189,43 → 189,29 Mo. Réduction de travail de construction démontrée, pas de gain de débit ni de baisse du temps CPU global sur cet échantillon court. Conserver la correction pour la croissance des réveils. D0 continue sur Nano 2,12 bpw QAD 8192, AR, 128, mêmes trois demandes c, moteur de référence p0c.

## M5-D3 — Rattachement des mesures à la bonne réponse Pi

**Question.** Mesure-t-on la vitesse de la réponse réellement affichée dans le Chat quand le harness travaille aussi en arrière-plan ?

### Avant l’essai

- Nouveau défaut de mesure observé en D0 r0 sur 5e4273a. La réponse chatcmpl-2 à 79,01 t/s a hérité de 95,56 t/s pour le résumé chatcmpl-4. Le serveur privé transmet les stats de chaque fin sans identifiant. Le Desktop garde la dernière, quel que soit le type de réponse. Dans les sessions synthétiques Pi 1.8.0, les trois identifiants de réponse sont bien chatcmpl-1, chatcmpl-2, chatcmpl-5. Les durées natives en ns et les compteurs d’assistance sont perdus. Le champ moteur de TTFT est en outre rempli avec la latence côté interface alors que `lab_stamp` conserve déjà la latence jusqu’au texte séparément.
- Propager l’identifiant déjà généré par le serveur uniquement sur son canal privé. Conserver une petite file bornée pour supporter les deux ordres d’arrivée des canaux et deux résumés successifs. Utiliser uniquement le dernier identifiant assistant confirmé par Pi, garder les comptes cumulés et le temps total de tour fournis par le client. Si la correspondance manque, ne pas annoncer un débit provenant d’une autre réponse. Ne rien modifier au contenu d’inférence, aux outils, à l’ordre des appels ou à la fenêtre du modèle.
- Exercices rouges serveur et Desktop sur les fixtures existantes, puis contrôles d’identité, absence de données, expiration, croissance sous borne, ordre des événements, fin et déconnexion avec `blood test app/protocols/api_tests.blood`, `blood test app/engine/pi_tests.blood`, `blood test app/engine/pi_integration_tests.blood` (archive et serveur locaux hors installation). Contrôler les mêmes valeurs au travers des deux processus sur les tests D0 avec DFlash. Examiner les formats de durée et de rejet. Vérifier aussi les contrôles de rendu concernés et les suites complètes. Aucune hypothèse de gain de débit, objectif de fiabilité des compteurs. Trace privée de r0, résultats documentés sans texte ni identifiants utilisateur.

**D0 c Nano, interrompu.** Le premier tour sur secteur donne 929 entrées, 0 de cache, 2 sorties valides. 72 031 ms de préfill (12,90 t/s), 1803 ms de décode pour un seul intervalle (0,55 t/s non représentatif), 93 991 hits et 22 870 misses d’experts. 75,23 s au total, 10 187 réveils dont 7 769 en moins de 12 ms. Pression transitoire 2, swap 2830,62 → 3068,19 Mio, environ 15,75 Go alloués Metal, 10 Go câblés et compresseur proche de 7 Go. `sample <moteur> 1` pendant les deux longues attentes montre les attentes Metal et les préchargements concurrents `bm_preload_experts`. Le 2e tour n’avait encore aucune sortie à 70 s. Annulé manuellement avant la garde 180 s via SIGUSR1 de notre moteur, quatre processus fermés et erreur de génération annulée vérifiée. Aucune conclusion de débit de l’interface. Traces .bench/log/d0-n-c1{.log,.sample,b.sample}, .bench/isolated/d0/d0-n-c1. Le nombre de réveils irréguliers confirme aussi la pertinence de D2.

## M5-N5 — Nano dans Desktop et taille du pool de poids

**Question.** Pourquoi Nano QAD passe-t-il autant de temps sur le contexte naturel de Pi et peut-on réduire son empreinte en conservant toutes ses sorties ?

### Avant l’essai

- [Essais 43–46](../2026-12-18/nano-experts-et-memoire.md), [72](../2026-12-21/nano-experts-communs.md), [N49](../2026-12-26/nightshift/EXPERIMENTS.md) et N1b/N4c ici. Nouvelle situation D0-c avec préfixe naturel de 929 jetons sur 8192, matériel M5 24 Go. Les essais N1–4 utilisaient majoritairement de longues répétitions à 2048 et le mode dense. Aucun changement de modèle, précision, prompt ou effort. L’effet d’une charge plus diverse et de la capacité reste à isoler. Vérifier la mise en pression du pool de 224 experts par couche par rapport à la cache de fichiers et aux allocations longues.
- N5-0. Rejouer le seul tour terminé à la même graine dans le moteur base de D0-c hors GUI, contexte 8192. Comparer les signatures et enregistrer même les pressions transitoires sans interpréter une série dérivante. Observer les allocations et la pression. Comparer aussi cette requête à la capacité 2048 et au chemin N4c à 8192 à titre de diagnostic distinct. La limite du corps reste celle de la fixture 128, seuls les compteurs d’entrée masqués par le changement de capacité seront ignorés pour la comparaison *entre* capacités. Si le goulet est lié à une pointe de mémoire système, mesurer plusieurs charges stables.
- N5a. Examiner d’abord la configuration 160 au lieu de 224 emplacements sur 24 Go, qui garde les mêmes bornes de vagues de 16 lignes. Pour des budgets inférieurs, adapter les vagues pour qu’aucun expert vivant ne soit écrasé et explorer 128, 96, 64 si justifiés. Contrôler les formes, erreurs et compteurs de chargement, l’oracle numérique N49, les états récurrents et le retour CLI avant vitesse. Conserver l’ordre des opérations et les mêmes entrées. Le changement de seules adresses ne doit pas introduire de divergence. Utiliser une paire inversée pour confirmer les candidats viables avec un second prompt de cache contrôlé. Distinguer dégradation sur les cas courts, économie de RAM et évolution sous pression. Matériel, gardes, limites de swap et oracles habituels. Aucune activation automatique du mode expérimental.

**N5-0 base terminal à 8192.** [Même requête, même réponse, 93 991 hits / 22 870 misses](data/n5-base-8192.json), 16 157 ms de préfill (57,50 t/s), 42,72 ms pour l’unique intervalle de décode, pression 1, lecture 29 383,91 Mio, empreinte du moteur 13 075,43 Mio, RSS max 7694,52 Mio. Le rapport 4,46× sur le préfill entre ces seules observations est préoccupant mais pas encore attribué. Contrôler 2048, N4c puis séparer identité du processus parent et rendu. L’outil local .bench/air/n5.py rejette les cinq corruptions et une génération non correspondante avant la comparaison. L’absence de `context_limit` dans les stats Nano est normale, `ready` la vérifie à sa place.

**N5-0 rectification de lecture.** `context_limit` vaut bien 8192 dans les stats Nano de la trace privée complète, ainsi que dans `ready`. La phrase précédente à ce sujet venait d’un aperçu tronqué. Le contrôle `ready` de n5.py et le contrôle de fin dans d0replayc.py restent activés.

**N5-0, contextes.** [Base 2048](data/n5-base-2048.json) 14 971 ms (62,05 t/s), pression 1, 12 911 Mio, mêmes misses et sortie. [N4c 8192](data/n5-n4c-8192.json) 12 738 ms (72,93 t/s), moins de misses (20 884), lecture 29 340 Mio, 13 091 Mio de pic physique. Le contexte seul explique mal l’écart d’un facteur 4,46. Les allocations des 224 emplacements sont de 224 × 28 × 1 592 320 octets. Essayer N5a à 160 (épargne théorique 2 853 437 440 octets). Aucun changement à la géométrie des kernels, seulement le point de coupure des vagues. Réutiliser le contrat CBMC de N1 sur 1..224 et ajouter un oracle Blood pour les 65 valeurs de 160 à 224. Conserver N4c comme contrôle à 224.

**n5a modèle.** Marqueurs Nano exacts sur 148/148 contre N4c, [nano-parity](data/nano-parity.txt).

**n5a CLI.** Identité de l’empreinte sur 128 IDs ([résultats](data/logits.txt)). Passer à la requête privée isolée de D0-c1.

**N5a pilote terminal.** 15/15 tests dont 65 valeurs du budget, 148/148 empreintes sur le modèle, CLI 128 et [même première réponse réelle](data/n5-n5a-8192.json). 66,31 t/s contre N4c 72,93, pic physique 13 091 → 10 368 Mio, misses 20 884 → 30 884 et lectures 29 340 → 35 679 Mio. Candidat pour la mémoire, coût de rechargement réel. La réduction seule du budget ne justifie pas une activation partout.

**N5-1.** Réduire la durée du diagnostic GUI en rejouant uniquement le premier tour de D0-c1, intact. p2f = p2c qui s’arrête après ce premier tour. Contrôle de la requête privée, réponse et compteurs via .bench/air/n5gui.py. Tester le moteur base avec le correctif de réveils, puis N4c et N5a sur cette même GUI. Attention à la pression et au temps noyau. Comparaisons de diagnostic, ordre inversé si viable. Prévoir un témoin sans présentation GPU si la baisse persiste.

**N5-1 base, p2f.** [Même 929/2 avec rendu et moins de réveils](data/n5-g-base-b1.json), 52,42 t/s de préfill et 22,60 sur un intervalle. 602 réveils (1 dans les 12 ms), 628 rendus Metal en 19,59 s. Pression 1 cette fois. Le système est revenu à une mémoire plus disponible. On ne peut pas attribuer toute la différence de D0-c1 à D2. Faire N4c puis N5a sur le même p2f.

**N5-1.** [N4c, 224](data/n5-g-n4c-b1.json) 70,21 t/s puis [N5a, 160](data/n5-g-n5a-b1.json) 66,59 t/s. Pression 1 et même première réponse. Les deux correspondent à leur rejeu direct à quelques pour cent près. Inverser les deux valeurs sur p2f puis exécuter base sur p0f (référence identique à p0c arrêtée au 1er tour) pour isoler l’écart à D0-c1 dans de meilleures conditions. On conserve les 224 en référence de débit à ce stade.

## M5-N6 — Cache des préfixes courts en contexte long

**Question.** Peut-on diviser le préfill des relances Nano de moins de 2049 jetons, y compris les messages d’outils, sans toucher à la distribution ?

### Avant l’essai

- Sur le nouveau chemin Pi/M5-D0, les deux premiers prompts Nano ont le même début mais le 2e attend de nouveau le calcul complet. [62–63, autre moteur](../2026-12-19/nano-prefill-sc-et-agent.md) et les tests `nano_long_tests` couvraient le bloc de 128 au-delà de 2048. `nano_long_reuse_allowed` et `nano_long_snapshot_due` refusent un total plus petit même lorsque le contexte dispose déjà des deux tampons. Le rappel partiel LFM3 N105 utilisait un alignement différent. Ici 128 est toujours un multiple des 32 lignes du calcul, avec exactement la même arithmétique. Le premier prompt de l’app a 929 jetons sur 8192, les deux premières confirmations d’outils peuvent donc économiser 896 positions.
- N6a sur N4c 224 places. Réutiliser les deux tampons de l’instantané récent déjà présents en mode long pour toutes les tailles de prompt. Garder l’ancre indépendante, au moins une ligne de suffixe, le découpage de 128, la même conversation explicite, l’égalité exacte de tous les IDs et l’invalidation avant le premier blit. Aucune activation sur image, MTP, conversation absente ou désactivée. N6b sous condition de validation étendra le cas dense ≤2048 par allocation tardive en limitant la copie MQA aux lignes nécessaires. Ne changer ni contexte ni précision.
- Contrôles de `nano_long_tests`, `nano_dsa_tests`, tests nouveaux avec entrées trop courtes, mots divergents, propriétaire changé et séquence de reprise. Contrat CBMC sur les prédicats Blood extraits, couverture à 128, 136, 2048 et grand contexte. Oracle physique Blood sur un seul modèle, du froid au chaud et sur continuations non prédites, (a) logits complets finis FP32 et (b) tous les octets de l’état GDP, historique, MQA et plans DSA vivants identiques, cas de branche et parité au-delà de la frontière. Mutation d’une condition de réemploi. CLI + bridge en mode progressif, annulation et refus de réutilisation après annulation, parité avec un historique indépendant. Tester le chemin Pi dans Desktop après ces contrôles.
- M5 secteur, versions M5-00, même QAD, contexte 8192, P1 et P2 de D0-c1, 128 de plafond, mêmes graines, comparer N4c → N6a dans les deux ordres. Rapporter séparément premier préfill, tokens économisés, durée du suffixe, temps au premier jeton, décode, empreinte et bruit. Pas de « t/s » calculés sur la partie ignorée. Si les 224 emplacements posent problème, isoler la variante de mémoire et la requalifier. Vérifier également l’absence de confusion entre projets de l’app et les sauvegardes du Lab.

**N5-1, retour et décision.** [160](data/n5-g-n5a-b2.json) 65,18, [224](data/n5-g-n4c-b2.json) 67,62 t/s. Moyennes 65,89 contre 68,92. [Base p0f](data/n5-g-base-a1.json) 58,98 t/s, 721 réveils dont 191 précoces, pression 1. La pointe de 72 s n’est pas reproduite. Aucun élément ne permet d’attribuer cet écart extrême à l’interface seule. Audit N5a, réduction réelle et vérifiée des 28 × 64 emplacements. L’ordre de calcul est le même, les 10 000 défauts de plus et les 6,3 Gio supplémentaires par requête sont le coût principal du cache plus petit. Garder N4c 224 places par défaut et le candidat 160 dans .bench/source/n5a pour les cas où la mémoire est limitante. Ne pas aller sous 160 avant un changement du mécanisme de chargement ou une preuve de pression récurrente. N5a prometteur pour la RAM, pas pour le débit de ce parcours.

**N6a rouge.** `blood test lfm3/nano_long_tests.blood -k "Nano snapshots cover" --release` échoue bien sur le prédicat de reprise (1 sélectionné, 1 échec ligne 560). Activer le cas de total court avec contrôle supplémentaire du total par rapport à la capacité. Les anciennes affirmations de refus à 129 et 2048 deviennent acceptations. Le test vérifie toutes les longueurs de 1 à 2048, les 17 frontières de 128 et deux curseurs de départ. Borner la lecture MQA de l’oracle à ses 2048 lignes vivantes pour le passage en DSA.

**N6a CPU.** `blood test lfm3/{nano_long_tests,nano_dsa_tests}.blood --release` 27/27 avec le témoin précédemment rouge. L’oracle physique détruira volontairement les caches actifs MQA et DSA avant rappel et vérifiera aussi un token imposé après le rappel. Paires 136→129, 179→197 et 2048→2049 jetons, puis divergence au dernier ID du bloc de 128.

**N6a modèle.** `TB_NANO_PREFIX_CHECKPOINT=<QAD> blood test lfm3/nano_cache_tests.blood -k "Nano Metal prefix cache" --release` 1/1, pression 1, trois paires, 1 572 864 logits FP32 finis et identiques. Empreintes des 32 historiques et états, huit K/V et 24 plans DSA vivants identiques avant et après l’ID 137. Les buffers en service avaient été effacés avant la reprise. La branche divergente et le propriétaire changé sont bien repartis de zéro. Vérifier les prédicats et la réaction à une mutation.

**N6a CBMC.** `CBMC=…/cbmc sh tools/proofs/verify_nano_cache.sh` dans le candidat. 29/29 obligations et 8/8 témoins. 4 entrées u64 libres. Vérifie les prédicats extraits, l’alignement des blocs et du curseur, les bornes arithmétiques sans boucle. Le calcul du préfixe utilise une traduction contrôlée par concordance du corps Blood. Ce résultat ne prouve pas l’égalité des GPU. Inverser le sens du blit de reprise DSA dans la seule copie mise en scène, puis la remettre à l’identique.

**N6a mutation détectée.** 0/1 ligne 65, l’état actif diverge comme attendu alors que les logits de la couche dense ne suffisaient pas à voir les mauvaises pages DSA. Copie d’origine rétablie et contrôlée par cmp. Refaire l’oracle touché et le CLI avant les replays `.bench/air/n6pair.py` N4c puis N6a, le premier essai N6a incluant l’interruption réelle sur progression et la récupération sans cache. La même signature complète est obligatoire sauf les compteurs d’évaluation délibérément modifiés.

**N6a restauré.** 1/1 test physique, 17 témoins de corruption ou d’interruption refusés par le banc.

**N6a CLI.** Identité au CLI sur 128 IDs ([empreinte](data/logits.txt)), release dans [builds](data/builds.txt).

**N6a bridge, premier échec de comparaison.** [Contrôle N4c](data/n6a-control.json) 929 puis 965, 0 de cache aux deux tours, 128 IDs au second en 16,85 s. [Candidat refusé par le banc](data/n6a-resume.json) sur l’empreinte `completion`. L’examen de n5.shape montre que cette empreinte inclut `cached` et `evaluated`, exactement les deux valeurs que le test exige différentes. Le cas d’école 896 réutilisés donne une empreinte distincte à texte identique. Correction du banc avant la relance. Conserver l’empreinte brute, vérifier les deux alias réels de cache, les longueurs totales, évaluées et reprises à leur valeur exacte, puis normaliser les seuls compteurs à froid pour comparer le reste à N4c. Mutation du texte et des compteurs. Aucune parité revendiquée sur l’essai refusé.

## M5-D1 — Réglages de tirage et assistant Muse

**Question.** Muse doit-il toujours travailler avec l’assistant sélectionné sur le texte échantillonné, sans renoncer au réglage de l’utilisateur ni provoquer un rechargement du modèle ?

### Avant l’essai

- [Intégration Muse précédente](../2026-12-26/muse-blood.md) et contrôles MS0–MS5. `draft_enabled` du Desktop est resté au contrat glouton de 3.1.2. Le serveur Pi reçoit déjà le chemin avec `draft_configured`, mais l’interface et le pont direct déclarent le contraire. Le changement de température, top-k ou pénalités peut entraîner un déchargement. Le moteur intégré ici accepte la vérification des tirages avec la même loi sur les demandes texte. Il exclut les images, le biais et les sorties JSON contraintes.
- Rejouer d’abord le contrôle MS3 à présence 0,25 sur MS5a, réglages identiques entre AR et DFlash2 ×7. Comparer les signatures des tours code, français et sa suite. Garder la largeur sélectionnée, proposer la valeur 7 dans les indications d’échantillonnage et garder le préréglage glouton facultatif sans effacer un réglage utilisateur. Les changements de paramètres qui n’affectent pas le chargement réutilisent le moteur. Le modèle, la largeur de lancement, le draft et la capacité restent des changements de configuration.
- Vérification par matrice des réglages dans `app/engine/muse_tests.blood`, tests paramètres, interface et conservation du modèle résident. Rechargement lorsque le fichier ou la largeur change, respect de la désactivation, du mode serveur et des verrous. Vérification du chemin Pi, DFlash actif et largeurs mesurées, au moyen du banc D0-c avec le binaire intégré et comparaison au même prompt hors interface. Tests d’affichage compacts et larges, français/anglais, clair/sombre et inspecteur, captures temporaires du Desktop hors écran. Pas de changement volontaire de rendu hors indication et état du brouillon. Voir D3 pour la distinction des temps.

**N6a correctif du banc vérifié.** 20 contrôles négatifs. [Rejeu, annulation et reprise à froid](data/n6a-resume2.json). Second tour à 965 entrées, 896 reprises et 69 évaluées, 882 ms de préfill au lieu de 11 348 ms. 128 sorties fin de longueur de même empreinte complète, 23,25 contre 23,09 t/s. Temps complet 6,35 contre 16,85 s. Annulation après progression à 928, acquittement à 470 ms, puis 0 de cache et 965 évaluées en 11 480 ms, mêmes 128 sorties. Pression 1. Faire N6a puis N4c sans l’étape de contrôle d’annulation pour la paire inverse.

**D3 reproduction.** `blood test app/protocols/api_tests.blood -k "Private desktop stats" --guard --frozen` et `blood test app/engine/pi_tests.blood -k "Pi attributes engine" --guard --frozen` échouent 0/1 chacun, identifiant absent, 95,6 au lieu de 79,0 t/s avec la réponse puis deux résumés. Confirmation sans raccourci par les vraies files de transport et une pipe non bloquante.

**N6a validé sur le chemin long de l’app.** [Retour B](data/n6a-return.json) puis [retour A](data/n6a-return-control.json), mêmes requêtes du bureau. Premier tour 13 278 vs 12 824 ms, sans hit, second 892 vs 11 239 ms, décodage 22,915 vs 23,391 t/s, complet 6,44 vs 16,67 s. 896/965 réutilisés, 5 204 vs 24 810 Mio lus (read_mib), signature égale avec 128 sorties. Pression 1. Le bénéfice est la réduction de préfill au 2e tour. Intégrer le prédicat et les tests, sans allocation supplémentaire. Pas de généralisation à une petite capacité dense.

**D3 premier contrôle.** 62/62 serveur et 9/9 app, mêmes fichiers que la reproduction (sans filtre), incluant le lien au bon identifiant, les cumuls de tokens et la séparation TTFT du moteur / premier texte du client. Vérification du test réel Pi + serveur avec bridge de test puis interclassement inverse et éviction.

**D3 intégration Pi.** `blood build trellis_server.main --frozen --release` puis `TRELLIS_TEST_PI=…/Resources/pi/pi TRELLIS_TEST_SERVER=…/MacOS/trellis-server-d3 blood test app/engine/pi_integration_tests.blood --frozen --guard` 1/1 réussite avec moteur factice et vrai Pi, serveur et application. Contrôle du débit affiché. Essai offscreen live restant.

**D1 échantillonnage MS5a avec pénalité.** [Muse 3 bpw, assistant correspondant, présence 0,25, T 0,7, largeur 7, contexte 1 048 576](data/ms5a-penalty.jsonl). `bench_muse.py --cases code fr --tokens 256 --arms blood --draft-width 7 --temperature 0.7 --presence-penalty 0.25` avec chauffe hello-xhigh sans réponse dans le budget de 64. 84+75+151 = 310 sorties identiques (IDs, texte, flux, arrêt), 182 en cache au dernier tour. Acceptés 73/77, 59/119 et 110/287. Décode AR → DF7 en t/s 7,52 → 30,59, 7,49 → 17,51 et 7,51 → 14,49, wall 11,93 → 3,63, 10,77 → 5,15 et 20,22 → 10,62 s. TTFT augmente de 26, 40 et 12 ms respectivement. Un passage avec le même matériel et le même ordre de prompts, sans attribution du bruit ni garantie sur entrées différentes.

**D3 éviction et arrivée tardive.** 10/10 `pi_tests.blood` avec phases 0..5. Ligne 65 disponible après le lot de lecture, sept et huit résumés, appariement absent, valeur nulle et identifiant RPC vide, nettoyage de la file et rétention des totaux. Tests finis sur files réelles et pipe locale, sans preuve de toutes les intercalations.

**D1 rouge.** `blood test app/engine/muse_tests.blood --frozen --guard` 4/8, quatre échecs voulus dont la matrice de réglages, le lancement physique avec assistant, la conservation de la configuration et la remise à zéro du moteur. `app/shell/settings_tests.blood -k "Muse draft controls"` 0/1 sur le premier libellé. Supprimer la double décision, garder la détection du mode glouton pour le préréglage uniquement. Comparer les contrôles d’état serveur et les deux langues.

**D1 composants.** 8/8 `blood test app/engine/muse_tests.blood --frozen --guard` (dont 144 réglages × options des deux protocoles, contrôle de chargé/déchargé et conservation des préférences) et 22/22 `blood test app/shell/settings_tests.blood --frozen --guard`, dont clic sur le préréglage et statut de chargement. Construire la variante instrumentée p3c sur desktop + serveur de travail, vérifier les stats du moteur et le premier texte indépendamment, puis exercer le chemin hors écran et les scènes de réglages.

**D1/D3 instrumentation.** p3c release hors installation, `blood check --frozen`, puis `blood build --frozen --release` variant desktop à b3fe323707be7723bcdd091c02ac9b2968089c8887ebd759e00391271e158a3e (9,83 s) et server à 8504ca2eb2658ceb181604214ef242465496e7cc51ca1ea842d2bf3e15a3868a (1,76 s), mêmes observateurs p0c. Rejeu renforcé sur temps moteur natifs, compteurs, TTFT et premier texte distincts, essais de suppression et non-finitude. Lancer les tours en p3c D1 sur MS5a, T 0,7 top_k 40, neutre, Muse low, DF7, 8192, 128 par requête comme p0c, puis mêmes trames en terminal avant ordre inverse.

**D1/D3 première trace, contrôle terminal interrompu.** 39 contrôles négatifs du banc et identité OK. D1-m-c1 produit 15 (stop) + 128 et 128 (limite), 1 456 images hors écran. Les trois temps moteur, TTFT, compteurs et durées en ns attribués aux bonnes réponses passent le contrôle GUI. [Premier rejeu refusé](data/d1-m-c1-t.json) par le moniteur interne à 500 ms (pression >1 ou delta swap >1 Gio). Moniteur externe à 1,5 s toujours à 1, swap stable à 3029,12 Mio. Aucun gain retenu, pas de mesure comparable. Ajouter le détail des maximums et conserver le seuil. Refaire le seul bras direct en échec avant la paire inverse, aucune compilation entre bras.

**D1 confirmation pression.** [Direct ta](data/d1-m-c1-ta.json) refusé, pic niveau 2 au pas 0,5 s, swap stable 3029,12 Mio, pic non observé à 1,5 s. Arrêter la série et en conserver les échecs. Prévoir un observateur commun au pas 100 ms pour l’app et le terminal, sur les deux enregistrements à venir de D4. Conserver intégralement les compteurs d’identité même sur une trace qui ne peut établir la vitesse. Les mesures sous pression 2 resteront indicatives. Aucun changement de modèle, contexte, chauffe ou seuil, aucune compilation sous charge GPU.

## M5-B0 — Profil de compilation et des suites de tests

**Question.** Quels coûts de la construction Blood et des tests récurrents du Desktop peut-on éliminer sans manquer un changement ni sauter un test ?

### Avant l’essai

- Base 5e4273a avec les sources moteur M5 locales intégrant Q2/Q3/Q4c + M1/M23/M4c/M5b/MS5a + N1/N3/N4c/N6a + L1/L2d et le Desktop D1..3. M5 secteur, Blood 0.0.24 vintage e480e909, Python 3.12. [Python du 21](../2026-12-21/tests-python.md) traitait encore la compilation Rust. [N113 et suivants](../2026-12-26/nightshift/EXPERIMENTS.md) mesuraient la validation de suites et l’affichage. Les chemins phony de `Makefile` et `desktop/Makefile` reconstruisent les trois binaires. Pour le moteur, `tools/build/build_lfm3.py` impose une base isolée pour que des builds éphémères ne laissent rien dans le cache. Garder la propriété par défaut. Les tests sont des exécutions réelles sans verdict mis en cache. Autre piste concrète, le stage des dépendances en répertoire temporaire a déjà perdu des fichiers dont `copy2` importait l’ancien mtime en pleine nuit.
- B0 mesurer chaque branche sans changer les options, sortie isolée dans .bench, sans installation, base de compilation indépendante des builds manuels. Profiler à froid et à chaud, `BLOOD_TEST_PROFILE=1 BLOOD_NO_VERDICT_CACHE=1`, `--self-profile` si utile, `/usr/bin/time -lp`. Moteur production et diagnostic, tests `python3.12 -B tools/build/ci_suite.py engine`, application et serveur `make -C desktop build server`, `ci_suite.py desktop app/ --guard`, `ci_suite.py server --guard`. Mesurer l’empreinte sur disque et RSS, distinguer étapes couche et coût du chemin utilisateur. Exécution isolée séquentielle hors mesure Metal.
- Sur la base des profils, retenir uniquement les chemins pertinents. Répéter à vide est une mesure de build incrémental. Une accélération ne sera qualifiée qu’avec les mêmes sources, dépendances, compilation, tests non vides et vérification des binaires. Une éventuelle réutilisation devra invalider sur modification ou suppression de source, de patch, de ressource incluse, d’option, d’outil et après sortie altérée ou interrompue. Ne pas modifier le dossier installé ni utiliser de verdict réchauffé.

### Résultats — 2026-12-27

**B0 moteur intégré.** Premier `make lfm3 LFM3_BIN=…/combo0` 4,63 s wall / 18,49 s user / RSS max 1 243 856 896 o. `bench_metal.py build …/combo0-metal` 3,19 s / 8,58 s user / 1 085 227 008 o, binaire distinct, [empreintes](data/builds.txt). Tests réels sans cache de verdict 363/363 en 6,94 s, user 33,79 s, max RSS 1 288 536 064 o, 23 hits et 180 échecs de réutilisation, 144 compilations Clang, cc_ms=2265,99. Pas d’oracle modèle déduit de ces tests généraux.

**B0 répétition moteur et premières builds app.** Nouveau processus mêmes sources, pas de test sauté, moteur 3,13 s 1 094 647 808 o max RSS et tests 363/363 en 4,16 s, user 9,33 s, max RSS 1 129 201 664 o. Le cache d’émission partagé sert bien **203/203** fichiers compilés, même avec la base jetable, SHA différent du premier exécutable. `make -C desktop build` puis `server` en bases neuves 6,98 s et 1,50 s, CPU user 28,16 et 6,44 s, RSS 1 857 978 368 et 907 755 520 o. Isoler les reconstructions chaudes et la validation complète.

## M5-D4 — Réveil sur les sorties du serveur et de Pi

**Question.** Réduire les rendus et le travail CPU provoqués par les lectures silencieuses entre deux tokens, sans changer l’animation ni le rythme des mises à jour sur un flux rapide.

### Avant l’essai

- [N113 et N115](../2026-12-26/nightshift/EXPERIMENTS.md) ont établi l’intérêt de 16 ms entre lots visibles et 25 ms autrement. D2 corrige les chaînes cumulées. Nouveau mécanisme, p3c produit encore 1 456 images hors écran en 35 s sur le premier Muse (1 400 réveils Tick dont 404 avant la fin du premier message de 15 jetons). Le modèle ne livre que 10–30 t/s dans ce cas. Le compteur `s.tick` n’intervient pas dans le dessin. Les images répétées sont présentées sur le même GPU que le décode. Les horloges Home, du curseur, de l’animation et du contrôle mémoire sont autonomes. Vérifier les résultats par compteurs et à l’écran hors premier plan.
- D4a uniquement sur le chemin privé Pi avec les deux canaux actifs. Après un poll silencieux et sans tampons en attente, utiliser les deux `ui.app.Shell.fd` fournis par la dépendance verrouillée (sinks.blood, runner.blood et shell_mac.m, source de lecture sur fd dupliqué, notification unique et repli natif). Battement de sécurité déclaré avec les descripteurs pour les expirations. Préserver la minuterie habituelle 16/25 ms pendant les rafales, les écritures, l’approbation, la transition et les tâches secondaires. Ne pas traiter deux fois la même notification, ne pas réutiliser un observateur pour un autre processus. Lever au moins un tour la déclaration avant remplacement. Aucun nouveau thread, aucun changement de mise en page, timeout, mesure du moteur ou rythme d’animation.
- Tests sur de vraies paires de pipes localement : aucun événement, données partielles, progression, accumulation, flux, événement dupliqué ou obsolète, fin, erreur, arrêt, pas d’activation pendant un autre travail ou une attente de validation. Exercices existants cadence, coroutines, Pi + bridge synthétique (serveur réel, annulation et outils), tests complets et contrôle du rendu aux deux tailles. Blood 0.0.24 indique `unknown command 'prove'`. Contrôles d’état sur domaine fini et sous instrumentation, aucune preuve de l’ordonnancement de macOS.
- Même profil hors écran p3c que D1. D4a dans un autre clone local avec compteurs supplémentaires pour distinguer alarmes et notifications (sur A et B). Pilote Qwen4 normal sans MTP (A/B puis B/A, mêmes 3 messages, cap 128, mêmes 258 sorties qu’en D2) et Muse MS5a DF7, T=0,7, low. Nano N6a et LFM3 DFlash2 dans la qualification intégrée. Surveiller à 100 ms avec `bench_trellis.system_memory` sans processus externe. Isoler les cas à pression >1. Sur succès, relecture exacte en direct alternée, même budget et mêmes sorties, inclure coût CPU, pic, images, TTFT et débit. Une exécution abrégée, une alerte mémoire ou des réponses différentes ne confirmeront aucun gain. App non installée.

### Résultats — 2026-12-27

**B0 builds chaudes et tests.** `make -C desktop build` puis `server` identiques à répertoire de sortie neuf : 1,05 s / 745 439 232 o et 0,24 s / 187 990 016 o. Pas d’intérêt établi à contourner la validation des paquets ici. Desktop avec garde et compilation des cohortes, 687/687, 55,83 s, user 169,41 s, sys 30,34, 4 253 270 016 o RSS max. Serveur 107/107, 1,97 s user 4,97, RSS 788 004 864 o. Refaire la suite complète chaude avec `--slowest 20` pour isoler les groupes de tests coûteux, sous garde, sans cache de verdict, puis concentrer les essais sur les entrées coûteuses. Aucune modification du Desktop pendant cette exécution.

**B0 à chaud.** 687/687 `blood test app/ --guard --frozen --slowest 20 --timeout 180` 36,33 s, user 68,18 s, sys 17,63 s, 4 253 270 016 o max RSS. Liste agent triée 7 822 ms, deux tests de lecture seule des modèles locaux à 5 514 et 5 513 ms (lecture des métadonnées des répertoires, aucun chargement Cyber), recherche agent 4 431 ms. Les tests de terminaison de processus et de délais imposent des durées réelles à garder. Le coût wall est inférieur à la somme car les tests s’exécutent en cohortes. Artefact synthétique [profil](data/b0-host.txt). Bénéfice probable de simplifier les opérations réelles du catalogue et du harness, puis accélérer la construction à nouveau du moteur si elle constitue toujours le chemin critique à chaud.

**D4a rouge.** `blood test app/engine/pi_tests.blood -k "Quiet private Pi" --frozen --guard` 0/1 ligne 307. Deux pipes vides en mode non bloquant, transport actif et chargé, dialogue valide, réveil court armé à tort. Ajouter la déclaration de veille, une seule notification par période de repos, un réveil de contrôle à 250 ms, et le retour à 16/25 ms pendant les rafales puis un nouveau passage silencieux.

**D4a première correction.** 1/1 phase silencieuse. Étendre le même test à la déclaration de deux descripteurs et une séquence de données fragmentées, puis vérifier les 256 combinaisons de l’état observé d’un transport. Suite de cadence et de mouvement et interactions des réveils D2 incluses avant test live.

**D4a composants.** 30/30 `blood test app/engine/pi_tests.blood app/engine/lifecycle_tests.blood app/shell/motion_tests.blood --frozen --guard`, dont les 256 états et les deux pipes, retard, doublon, suppression en approbation ou sortie à transmettre, LF manquant puis séquence reçue, passage silencieux et fin. Aucun élargissement de la période d’actualisation en flux. Contrôler Pi réel, application p4a et compteurs de notifications. Le comparateur p3c utilise le même compteur total et zéro notification (type absent).

**D4a prêt pour le pilote.** 1/1 Pi intégré hors installation. p4a instrumenté b6f9e9923979c82a66629c7a9daa84bae54609b54aa7346baa4472fc0e58df07, même serveur p3c. Moniteur `guard4.py` au pas 100 ms et `d4replay.py`, 39 erreurs détectées, identité, seuils pression/swap. Comparer les signatures aux entrées et à la réponse terminal de D0-c1. Quatre parcours app en ABBA Qwen sans MTP sur binaire A pour isoler l’effet de D4. Ne pas prendre cette ancienne série directe pour une paire temporelle.

**D4a pilote Qwen, adaptation incomplète.** [A1](data/d4-q-c-a1-t.json), [B1](data/d4-q-c-b1-t.json), [B2](data/d4-q-c-b2-t.json), [A2](data/d4-q-c-a2-t.json). 4/4 mêmes 258 sorties, pression 1, secteur passé de 80 % en maintien à 82 % en charge. 721,5 → 709 images sur les trois tours. Au second, **186 → 260 polls**, 35,16 → 34,50 t/s et 4,07 → 4,13 s. Troisième 287 → 291, 36,08 → 35,42 t/s. CPU user 1,29 → 1,30 s, sys 2,385 → 2,39. Audit : la branche native est bien prise, 129 notifications sur 128 tokens au tour 2 et 143 à 145 au 3. Chaque arrivée est immédiatement suivie d’une minuterie à vide environ 16 ms plus tard. Deux réveils pour un écart de 28 ms entre tokens. Gagne des réveils sur le préfill mais en crée au décodage. Aucun gain global. Conserver les preuves, corriger la gestion du rythme.

**D4b avant essai.** Garder la déclaration native lorsque les données sont déjà espacées d’au moins la période visible. Si elles arrivent plus vite, revenir à la cadence de rafales jusqu’à lecture à vide. Pour deux descripteurs prêts ensemble, consolider les notifications d’une même génération avec le numéro de lecture existant. Les événements obsolètes et changements de conversation exigent toujours la transition par la minuterie de lancement. Oracles du seuil 16/25 ms sur les frontières et la monotonie, mutation sur les 2 fd, 30 tests D4 et Pi réel en premier. Même ABBA que D4a avec les témoins p3c frais, puis Muse seulement si le coût baisse. Assurer que les contrôles ne dépendent pas de la vitesse de la machine.

**D4b contrôle.** 31/31 sous garde, 1/1 avec vrai Pi, p4b en release 5eb2fbd1c41d6bec6beaa7e4c5bc482e12c055dc854563216a811362ff6eb62b. Génération des notifications indexée sur le nombre de lectures. Seuil mesuré sur l’écart entre événements et cas de temps égal/décroissant, sans soustraction négative. Contrôler qu’une omission de la déclaration du fd serveur est détectée dans une copie séparée, puis restaurer et valider avant pilote.

**D4b mutation détectée.** 0/1 après retrait du fd de progression dans .bench/source/d4bmut, assertion de la paire de veilles, puis fichier restauré par comparaison octet à octet, 1/1 passé. Pilote Qwen sur le protocole et les données de D4a.

**D4b pilote Qwen4 normal sans MTP.** [A1](data/d4-q-b-a1-t.json), [B1](data/d4-q-b-b1-t.json), [B2](data/d4-q-b-b2-t.json), [A2](data/d4-q-b-a2-t.json), 258 sorties identiques par essai, pression 1. Images présentées hors écran sur 3 tours 727,5 → 473,5 (−34,9 %). Tours 2 et 3 : lectures 188 → 150 et 290 → 171. Décode 34,81 → 35,16 et 36,08 → 36,32 t/s, temps 4095 → 4060 et 7386 → 7281 ms. Temps CPU de l’appel de dessin cumulé sur le 3e tour 17,25 → 7,98 ms, CPU processus tracé sur 3 tours 1,33+2,44 → 1,28+2,39 s. Gain de rendus clair, gain de débit indécis. Une partie des intervalles à moins de 12 ms correspond au réveil de sécurité. Retenir D4b pour Muse. AB, deux replays directs, BA sur les mêmes réglages que D1, moniteur commun. Vérifier D3 à chaque tour.

## M5-C1 — Lecture des index du catalogue

**Question.** Réduire les allocations à la découverte d’un gros modèle et le coût de la validation de ses métadonnées.

### Avant l’essai

- M5-B0 : plus de 5,5 s sous garde sur deux tests de lecture seule du catalogue. [N40, N86 et validation des exports N70](../2026-12-26/nightshift/EXPERIMENTS.md) ont établi les contraintes de classement, de conservation des choix utilisateur et de contrôles des poids. Sur la base 5e4273a avec D1..D4b, `catalog_target_kind_cached` évite déjà les relectures de la même cible durant une découverte. `catalog_sharded_weights_present` matérialise encore une Map de centaines de milliers d’entrées avant d’inspecter quelques noms distincts. L’index Qwen normal local fait 13 753 062 octets, celui de Muse 12 310 148. Les chemins de la variable d’environnement et de la sélection manuelle passent aussi par ce test.
- C1-0 dans une copie hors livraison, instrumenter en release `catalog_sharded_weights_present`, `catalog_target_kind` et la découverte sur les seuls Qwen4 normal, Nano et Muse. Fixture avec répertoires isolés, vrais index et configurations copiés, poids de substitution non vides et N-gram/tokenizer si requis. Aucun poids réel chargé, aucun registre personnel utilisé. Décomposer lecture + décodage + parcours + stat, mémoire et coût de bout en bout avec contrôle des résultats, puis sous garde. M5 secteur Blood 0.0.24. Ne pas chevaucher les inférences.
- C1a si le diagnostic le justifie, emprunter les chaînes avec `std.json.Pull` (déjà utilisé par `nano_text` et disponible dans la bibliothèque standard) et retenir seulement les noms distincts. Le décodeur doit encore exiger un objet complet strict, un seul champ weight_map avec au moins une chaîne, un nom validé et un fichier non vide par shard effectif. Les objets internes admettent les clés dupliquées et la dernière valeur l’emporte. Si toutes les affectations sont valides la dernière l’est aussi. Sinon utiliser le décodeur d’origine pour trancher les cas ambigus (nom refusé ou shard absent potentiellement masqué), sans ouvrir les poids. Garder les limites et le comportement UTF-8, les séquences échappées, les types, les clés dupliquées à la racine, les données finales et les noms interdits. Pas de cache permanent d’un état de disque.
- Vérifier le contrat avec un oracle utilisant le décodeur structuré précédent (injection de petites entrées formées aussi bien qu’invalides, clés répétées, champs imbriqués, valeurs invalides, limites, mutations d’octets, UTF-8 et cas fichiers). Contrôles rouges par mutation, suite complète de catalogue, instrumentation ASan/UBSan, build de production et intégration Desktop. Pas de preuve de la bibliothèque standard ni de la concurrence du disque. Comparaison ABBA à configuration constante, isoler les temps du catalogue des temps GPU.

### Résultats — 2026-12-27

## M5-H1 — Recherche du harnais et fichiers de test

**Question.** Quel est le coût du harness de lecture seule appelé par Pi et des tests de fichiers, indépendamment de la création des données de test ?

### Avant l’essai

- M5-B0 avec garde sur 5e4273a + D1..D4b, tests liste et recherche à 7,82 et 4,43 s, création de 625 fichiers et cas de lignes longues inclus. [Contrôles des lectures, des tours et des limites dans les tests de l’agent](../2026-12-26/nightshift/EXPERIMENTS.md), `desktop/app/agent/agent.blood`, `agent_tests.blood`, `pi.blood` et `desktop/CONTRACT.md`. La liste appelle lstat après Fs.list, le tri est celui de std. Ne jamais substituer une information de type de répertoire à une vérification imposée par la sécurité du chemin. La recherche et grep copient le texte, découpent toutes les lignes, puis les copient pour ôter le retour chariot, y compris les lignes jamais rendues.
- H1-0 isoler en release et avec garde la construction des données (500+ entrées), la liste et la recherche (plafond octets par fichier, dizaines de milliers de lignes sans correspondance, quelques positives, accents et CRLF) via le vrai `agent_execute_readonly` et ses contrôles. Vérifier valeurs et longueur des réponses. Si le coût est couvert par la préparation seule, améliorer la préparation à couverture inchangée. Si les clones et scans dominent H1a, rechercher dans les vues et déduire le retour chariot ou la coupure de fin par position ; ne matérialiser que les extraits effectivement retournés. Réutiliser le code pour les deux outils si leurs sémantiques concordent.
- Vérifier le comportement par rapport aux oracles de sortie existants et à un formatage indépendant. Limites de nombre, octets, profondeur, erreurs de fichiers, CRLF et UTF-8, entrées coupées et répétitions, dossiers de test jetables. Tester la voie Pi avec annulation et refus d’outils, tenter les contrôles sous garde, ASan/UBSan et mutation de limite. Même Blood 0.0.24 M5 secteur, ABBA, domaine de test borné, pas de généralisation du débit modèle au CPU. Aucune modification du répertoire de travail d’un utilisateur, des permissions des outils ni du contenu remonté.

### Résultats — 2026-12-27

**C1/H1 préparation interrompue.** La variable de boucle `path` sous zsh remplace le chemin de recherche des commandes. Après Q, `mkdir` introuvable. Aucune exécution, seul le premier répertoire factice construit. Renommer en filename et conserver la racine isolée, relire les noms présents puis achever les deux sondes.

**D4b Muse T 0,7 DF7.** [A1](data/d4-m-c-a1-t.json), [B1](data/d4-m-c-b1-t.json), [direct 2](data/d4-m-c-b2-ref.json), [B2](data/d4-m-c-b2-t.json), [A2](data/d4-m-c-a2-t.json). 4/4 interface, deux directs exacts 15+128+128, cache 0/1439/1475, D3 confirme les durées, TTFT et débits de chaque réponse. Au démarrage, 3 ou 4 échantillons de 100 ms au niveau 2 pour chacun des six bras. Swap stable pendant chaque bras. Les 3 tours montrent 1453 → 432,5 images hors écran. CPU user 1,325 → 1,160 s, sys 2,450 → 2,385 s. Tours 2 et 3, 10,06 → 10,33 et 16,50 → 16,96 t/s contre 10,43 et 17,25 en direct (écarts B/direct −0,88 % et −1,71 %). Totaux UI B 12,91 et 8,11 s contre direct 12,57 et 7,76 s incluant le passage par Pi et le rendu pour B. Aucune validation de gain de débit sous cette pression même transitoire, les compteurs d’images et la conformité confirment l’intérêt. Retenir D4b, rechercher la pointe de mémoire de chargement, confirmer sur la composition finale.

**C1/H1 profils.** [Bruts](data/b1-metrics.txt), essais release 1/1 ×3. Correction de la taille initiale (sortie ls triée) : Qwen4 13 753 062 octets/128 018 valeurs, Nano 12 310 148 / 121 680, Muse 343 874 / 3 596. Sur Qwen4, 2,27 ms lecture, 11,56 ms de matérialisation, 2,38 ms parcours et 0,022 ms de stat. Nano 2,14/12,37/2,86/0,023 ms. Muse 0,281/0,259/0,065/0,006 ms. Découverte des trois modèles à chaud avec vrais index 30,31–30,67 ms. C1a justifié. Le test H0 établit que 505 créations par `std.sys.write_text` coûtent 4072 ms à elles seules, contre ~1,4 ms pour lister les 505 fichiers. Le tri est déjà adapté. Sur 30 000 lignes courtes CRLF puis une fin longue et tronquée, search et grep ~1,1–1,4 ms en release. Éliminer les clones reste utile car ils se répètent sur de nombreux fichiers. Distinguer H1a de la préparation H1b. Exécuter les mêmes pilotes contrôlés en mode garde pour isoler l’effet mémoire.

**C1/H1 garde.** 1/1 chacun sans cache de verdict. Sur la base C0, 3,12 à 3,36 s pour la découverte à trois cibles, 4 252 647 424 o RSS max du processus le plus lourd de la commande de test. Sur H0, 4,39 s pour créer les 505 fichiers, 10,8–17,6 ms pour la liste après chauffe, 3,21–3,91 ms pour search et grep. `std.sys.write_text` passe par l’écriture atomique avec staging du système de fichiers. H1b utilisera seulement dans les fixtures en création fraîche le mode exclusif CreateNew + write_all + fermeture, conservera mêmes tailles, nombre et contenu des échantillons et tous les contrôles de validation. H1a portera sur le chemin du harness de production. C1a aura un chemin rapide borné à 32 noms distincts, lecture stricte de tous les champs et repli Map. Le cas d’un fichier manquant remplacé par une autre affectation est testé séparément.

**C1a contrôle refusé.** Zéro exécuté sur une sélection, affectation à une vue temporaire dans la mutation de test à la ligne 871. Utiliser `Bytes.set` puis relancer le test concerné.

**C1a contrôle refusé 2.** `std.bytes.of_str` donne un Vec dont le `set` demande le traitement de `NotFound`. Les bornes sont vérifiées par la boucle sur l’original, affecter le Vec au même indice puis relancer le contrôle.

**C1a oracle de base.** 1/1 sous garde sur les cas nommés, toutes les troncatures et les six valeurs de remplacement par octet. Contrôle de présence réelle après suppression d’un shard. Muter le refus de seconde clé de racine en rétention de la première liste, puis restaurer avant le catalogue au complet. Conserver les deux sondes dans l’arbre de banc temporaire seulement.

**C1a mutation.** Test 0/1 ligne 865, la double clé de racine en mutation est bien détectée. Source restaurée et cmp passé. Le wrapper a ensuite échoué à développer la commande (`bad substitution`, aucune exécution saine à cette étape). Lancer seulement le catalogue restauré puis les deux contrôles ASan et UBSan.

**C1a validation restaurée.** 16/16 suite complète du catalogue sous garde et 1/1 ASan, 1/1 UBSan sur le test différentiel. Même intégration au catalogue avec les contrôles de sélection et les vrais fichiers de métadonnées. Lancer l’ABBA sur les deux arbres .bench/source/h0 et c1a, quatre parcours par lancement dont un de chauffe, puis la mesure sous garde avec la même sonde que c0-guard.

**C1a retenu.** ABBA, [médianes de 6 passages chauds par bras](data/b1-metrics.txt), découverte de trois modèles 29,90 → 8,51 ms (−71,5 %). Validation complète Nano 14,00 → 3,90 ms, Qwen4 15,28 → 4,24 ms, Muse 0,391 → 0,143 ms. Sous garde C0/C1a, médiane de 3 passages 3241,83 → 37,00 ms, RSS max de la commande de tests 4,25 → 0,85 Go (compilation comprise). Pas de revendication sur la RAM résidente de l’app. Conserver localement. Les modes ancien et nouveau utilisent les mêmes métadonnées et le même disque. Les index atypiques ou incomplets conservent le repli plus coûteux.

**D1 contrôle visuel.** Utiliser une scène synthétique seule addition dans la copie pview sur D1..D4b + C1a. Vérifier FR sombre 820×600 et 1440×780, EN clair 1440×780, plus vues hautes de la liste complète et des paramètres avancés. Toutes hors écran, assistant déclaré chargé, vrai chemin de dessin et polices locales du bundle de contrôle.

**D1 inspection.** pview release ad6493f14625e1ab8501346fd78c37163f9c90c676defe8c7d471ddb0cc0eec9 sur une copie de travail avec fixture isolée. Cinq captures `--headless-render ... --frames 3` (doubles pixels dans `.bench/views/pview/`). À 820×600 le statut de chargement et le mode tiennent dans la largeur et le panneau défile pour la suite, les libellés anglais 1440×780 restent entiers. En mode déterministe la ligne d’action disparaît. Contrôle du réglage 15 conservé malgré le conseil largeur 7 en tirage, en FR clair et sombre. Le rendu est en lecture seule, bouton Appliquer grisé exprès. Les clics réels du View sont couverts par `settings_tests` sur scène modifiable. Aucun changement dans le paquet UI.

**H1a contrôle préalable.** Ajouter un oracle de lignes avec numérotation établie à la création, appels directs et harness, recherches UTF-8 répétées, CRLF, absence de saut final, tronquage d’un caractère multioctet et dernière ligne hors fenêtre. Le valider avant le changement sur les chemins actuels. Utiliser ensuite `std.text.find_from`, `std.bytes.count_byte` et `rfind_byte` pour passer les lignes sans correspondance, uniquement pour les motifs déjà validés sans caractères de contrôle.

**H1a oracle refusé.** Zéro exécuté, deux chaînes empruntées de la boucle sont placées dans une structure propriétaire du test. Cloner les deux chaînes de fixture au moment de construire l’appel et refaire cette seule sélection.

**H1a oracle avant changement.** 1/1 sous garde sur l’implémentation initiale. Conserver le même découpage au dernier LF en cas de lecture incomplète. Les deux variantes partagent la recherche de ligne avec plafonds respectifs 60/100, 200/500 et 16 384/51 200. La fonction de calcul de fin est aussi utilisée par `read`, inclure les cas de lecture courte, vide, en erreur et tronquée.

**H1a contrôle du code.** Compilation de l’appel direct refusée, zéro exécuté : Blood ne peut pas inférer que le résultat de `agent_clip` dans l’interpolation possède sa chaîne. Les deux sorties de cette fonction résultent déjà d’un clone, déclarer exactement `from {}` ainsi que pour `agent_format_read` dont le résultat est également construit localement. Réexécuter le test et la suite de lecture.

**H1a propriété des vues.** Deuxième refus à la même expression. Le paramètre de lecture d’une vue de chaîne doit lui-même accepter `view str` (référence des tests de std.text). Essayer la signature empruntée, sans modifier la taille de l’extrait.

**H1a signature de vue.** Refus du clone de `view str` avec retour `str`. Simplifier l’extrait pour les trois outils : donner la plage `[first,nl)` du texte complet, reculer le CR terminal et ne cloner que le texte visible. L’addition de la largeur n’est faite que si elle est strictement inférieure à la longueur restante. Aucun retour de vue temporaire.

**H1a vérifié en partie.** Même oracle 1/1 passé puis 26/26 sous garde `app/agent/agent_tests.blood app/agent/agent_read_failure_tests.blood`. Retenir le scan par correspondance, contrôler une mutation décalant la ligne, restaurer, exercer le vrai harness sur le parcours Pi et les sanitizers sur le parcours de lecture avant son pilote. L’ancienne logique de parcours des répertoires reste inchangée pour respecter la distinction grep/search.

**H1a vérifié.** `agent_tests` mutation +2 au lieu de +1 détectée à 1131 (0/1) puis 1/1 après copie conforme, 1/1 Pi réel, 4/4 ASan et 4/4 UBSan (lecture, 2 recherches, oracle direct). Lancer l’ABBA avec les mêmes créations de fichiers et comparer séparément H1b. Tests de création exclusive dans les boucles volumineuses, ne modifier ni la durabilité du produit ni les autres cas de tests demandant des remplacements.

**H1b contrôle.** 3/3 sous garde, création exclusive correcte, même compte et même taille visibles, contrôle de non-remplacement et de la fermeture. Pilotes `M5 agent CPU` H0/H1a/H1a/H0 sans changement des fixtures et garde H1a. Puis deux tests lourds communs H0/H1ab/H1ab/H0 sous garde sans filtrage des entrées (505 fichiers courts, 120 noms longs, 18 profondeurs et 40 fichiers de scan), chronométrages propres à chaque test puis wall externe. A/B combiné, ne pas déduire une attribution individuelle à H1a.

**H1a, H1b retenus en local.** [Temps CPU ABBA](data/b1-metrics.txt), 1 chauffe + 4 opérations par exécutable après création identique (4,076 / 4,068 s). Médianes release sur 8 mesures par bras, recherche 0,981 → 0,146 ms, grep 0,990 → 0,144 ms, témoin liste 1,200 → 1,243 ms. Sous garde recherche 3,357 → 0,435 ms, grep 3,437 → 0,433 ms. Pour les deux tests réels combinés sous garde 2/2 chaque fois, liste 6392/6216 → 584/477 ms, recherche 3313/3186 → 528/472 ms, wall externe 7,97/6,70 → 2,10/1,95 s. RSS commande supérieur de B (1,14 Go contre 0,33–0,79 Go sur A, compilation comprise), à recontrôler sur suite, aucune inférence de gain de mémoire ou d’accélération globale du Pi externe.

## M5-F0 — Qualification d’ensemble Blood/Metal

**Préenregistré à 07 h 08 locales.** 5e4273a local composé après M5-L1e128, L2d, Q2a, Q3a, Q4c, N1ab, N3a, N4c, N6a, M1a/M23/M4c/M5b et MS2/MS4/MS5a. La coexistence dans les mêmes shaders et le même bridge peut modifier les spécialisations dynamiques. Référence A M5-00, version du moteur à l’essai = combo0 de B0, empreintes [builds](data/builds.txt) et [sources](data/combo0-source.txt). Même Mac, secteur 97 %, pression 1, aucun autre benchmark. Tous les contrôles sont des validations de composition et non des nouveaux essais de ces idées. Reconstruire le staging de test sur la copie des sources, réutiliser seulement la référence A ou MS1a archivée et contrôler les nombres non nuls. Séquentiellement et sous garde, sonde L1 et CLI 512, Q4c et MTP Q2 2048/8192 sur Qwen4 normal et CLI 523, N49 sur Nano et CLI 128 puis N3/N6, Muse M1 et MS5 (ajouter uniquement la sonde extérieure MS0 au staging de validation pour calculer les 260 distributions, exiger KL=0 MS1a et égalité octet à octet), test de séquence MS2, CLI 523. Après qualité, profils M5-00 ou bridge d’échauffement avec validation de sortie et mesures appariées intercalées sur le même binaire. Les prochains essais partent de cette référence si possible. État initial en cours, local uniquement.

**F0 LFM.** 28/28 lignes et 304 756 736 octets actifs conformes au jeu L1, [empreinte](data/lfm-parity.txt), CLI 512 conforme à A. Poursuivre les autres familles.

**F0 Qwen normal.** 2/2 groupés, deux parcours réels 2048 et 8192 MTP et continuations chacun 1/1, CLI 523 conforme à A.

## M5-G1 — Listes ordonnées pour Qwen4 et Nano

**Préenregistré.** Version combo0, même M5, même paire de modèles. N49 C réduisait la grille QMV sur les petites vagues. Ici on conserve les grilles, le QMV et les capacités, on ne change que la construction des listes. Dans `grouped_build_expert_lists`, la méthode Metal envoie déjà 256 groupes de 32, le shader en utilise huit en série sur chaque expert. G1a confie à un groupe SIMD chacun des 256 experts et compte les routes dans l’ordre par préfixe exclusif et somme (référence MLX, `backend/metal/kernels/scan.h`, SIMD de 32 contrôlé). G1b éventuel masque et popcount si les additions restent coûteuses. Aucun changement de réduction FP. Test physique indépendant des deux API contre regroupement scalaire incluant limites de vecteur, 1024 routes identiques, sentinelles, identifiants invalides, tampons courts et reprises. Mutation d’indice. Modèle borné du pas et de la capacité en CBMC. Si passage, Q4 réel et Nano N49 vs combo0 et CLI, puis profils comparables AR de 523 et 124 et enregistrement des temps agrégés du seul kernel. Coût CPU et débit global jugés en composition. Prototype en copie séparée, aucune activation avant ces contrôles.

**F0 Nano, erreur de protocole.** Exécution physique 1/1. L’assertion du comparateur local s’attendait à un nouveau SHA du shader `GROUPED_MSL`, or Q4c modifie `GROUPED_MPP_MSL` à part, N1ab change l’appel à un noyau existant. Les deux en-têtes contiennent effectivement 7c9bda3e et 4cf44dd9. Vérifier cette égalité, la différence de SHA des quatre sources et toutes les 148 lignes sur les mêmes logs, sans nouvelle exécution.

**F0 Nano.** [148 instantanés](data/nano-parity.txt) égaux à A, CLI 128 contrôlé. Reste à qualifier la restauration et le spéculatif sur l’assemblage.

**combo0 Nano MTP.** 8/8 dont la comparaison physique MTP1/MTP2, reprise et tirage couplé.

**combo0 Nano long.** 1/1 sur les trois scénarios et les contrôles d’identité du propriétaire et du préfixe, avec comparaison des scores et des états N6a.

**combo0 Muse.** 1/1 M1, y compris assistant. Sonde supplémentaire à entrées forcées à suivre.

**combo0-r0 physique.** Quatre cas de 65 positions et préfixes, calcul de divergences sur les tableaux complets.

**combo0 Muse KL.** 260/260 lignes, 52 532 480 valeurs FP32, identiques à MS1a et au mode AR, KL nulle dans les deux sens à T=1 et T=0,7. [Données](data/combo0-r0-kl.jsonl).

**combo0 Muse séquences et CLI.** 1/1 MS2 et six séries réelles. CLI 523 conforme à la référence A. Contrôles de composition de cette famille terminés hors bridge.

**G1a test.** `TB_GROUPED_LISTS=1 blood test lfm3/grouped_lists_tests.blood --release` donne 1/1 sur 30 lancements et les refus. CBMC 35/36, seule l’entrée symbolique `nd` sans corps est refusée par 6.11.0. Employer le préfixe `nondet_` du dépôt sur le même domaine, puis mutation p xor 1 et restauration.

**G1a mécanisme.** 33/33 obligations CBMC, 6/6 témoins, pas de 32 routes pour toute entrée 1..1024 et tout préfixe valide. Ordre, capacité, non-débordement, partiel et sentinelles sous hypothèse du contrat de réduction SIMD. Mutation détectée à la ligne 62, puis restauration. Qualifier la variante et profiler sur le bridge.

**g1a Qwen4 normal.** 2/2 vérifications groupées, CLI fenêtre 523 conforme à combo0.

**g1a Nano.** 148/148 instantanés et CLI 128 conformes à combo0.

**g1a q bridge.** Profil M5-00 avec comparaison de signature à combo0 [données](data/g1a-q-profile.jsonl).

## M5-G2 — TensorOps Mul1 dans les couches denses Nano et Qwen

**Préenregistré.** Après M5-L1e, M4c et M5b, les mêmes observations justifient d’essayer un autre moteur de projection, `engine/patches/exl3/mpp_mul1.blood`. M5-00 et N03 montrent des coûts forts de `qmul1_mpp_m128_k5` pour Qwen, m16 (MTP) et m32 pour Nano. Dans ces blocs, K16 est alterné entre 8, 4 ou 2 partitions, contrairement à L1e. Base fixe combo0. G2a limite aux seules tuiles dont R=1 la barrière entre lecture et matmul au SIMD propriétaire des poids. Préserver la double banque et les deux barrières entre partitions à la fin. G2b sur base indépendante, pour le bucket M128 R4 S2 de Qwen, grouper quatre tuiles de K16 dans un K64, même ordre dans chaque partition et doubles banques dans les 16 Kio d’origine. Réordonner la sortie du FWHT à l’intérieur du même bloc de 128, sans copie, en indiquant le bucket réellement choisi. G2c éventuel pour M32 R1 S4 de Nano, grouper deux K16 en K32 après permutation sans copie. Deux banques de 16 Kio au total ou une de 8 Kio partagée avec les partiels existants selon la géométrie. Aucun changement de précision ni du nombre de partitions. Limiter les variantes au chemin réellement observé.

**Contrôles prévus.** M5 secteur, protocole M5-00. Oracle SIMD simple `Kernels.project_batch` à vecteurs de Walsh donnant une seule valeur transformée non nulle, opérandes synthétiques régulières et aléatoires avant/après, toutes les tailles de bord 1..128 pertinentes et K2..K6 ou K5 seulement pour Qwen. Gardes de sortie, mutation sur index. CBMC indices et partitions avec extraction Metal, modèle explicite de la synchronisation, pas de preuve du matériel. Avant toute vitesse réelle, CLI avec paramètres et comparateurs G1, N49 ou Q4/Q2 selon branche, comparaison stricte du bridge à combo0. Profils auxiliaires puis pilotes appariés sur les familles touchées. Séparer chaque bras, puis combiner les candidats compatibles.

**g1a n bridge.** Profil M5-00 avec comparaison de signature à combo0 [données](data/g1a-n-profile.jsonl).

**G1a retenu.** Le même kernel cumulé sur le début AR Qwen 523/10 passe de 9,0 à 1,6 ms [Q4c](data/q4c-ar-profile.jsonl) → [G1a](data/g1a-q-profile.jsonl), Nano 124/8 de 1,9 à 0,4 ms [N4c](data/n4c-profile.jsonl) → [G1a](data/g1a-n-profile.jsonl). Mesure unique instrumentée, références historiques spécifiques avec même shader du composant. Les témoins GPU légers du début 1486,5→1451,8 et 817,8→814,3 ms ne permettent pas d’attribuer un gain global. Une brève pression niveau 2 en N49 est séparée des mesures. Pas de G1b vu le coût résiduel. Reprise locale du shader, de l’oracle et du harnais, 1/1 après restauration.

**G2 référence.** [18 configurations](data/g2-reference.txt) en 1/1 sur le shader de combo0 et le nouveau test `TB_MUL1_TILES=1 blood test lfm3/mul1_tiles_tests.blood --release --timeout 150 --show-output`. K2 à K6, 128/384/2048 lignes, M16/32/64 et M128 K5 avec toutes les tailles de bord listées dans le test. 1 319 424 FP32, entrées de Walsh comparées à SIMD et denses archivées pour contrôle différentiel. [Empreintes](data/g2-parity.txt).

**G2a composant.** 1/1, 18/18 identités de la projection, 1 319 424 valeurs. Poursuivre les contrôles de correction sur les deux familles, différencier le SHA du patch exl3 de celui de la chaîne de projection groupée inchangée dans N49.

**g2a MTP.** 8/8 Nano dont contrôle de refus et de continuation. Les voies non MPP du mode couplé restent inchangées.

**g2a N49.** 148/148 instantanés exacts, identité des sources complétée par mpp_mul1.blood [données](data/nano-parity.txt).

**g2a Qwen4 normal.** 2/2 groupés et 1/1 MTP court, même configuration que F0. Version 8192 en vérification finale pour les candidats retenus.

**G2a CLI.** Logits identiques aux références de composition Qwen 523 et Nano 128. [Empreintes](data/logits.txt).

**G2b composant.** 1/1, 18/18 empreintes exactes. Mutation du placement du demi-bloc de 16 puis restauration.

**G2b mutation.** Détectée sur le test physique 0/1 puis 1/1 et 18 SHA identiques. Contrôler les poids réels.

**g2b Qwen4 normal.** 2/2 groupés et 1/1 MTP court, même configuration que F0. Version 8192 en vérification finale pour les candidats retenus.

**G2b CLI.** Identique à combo0, 523 jetons.

**G2c de G2a.** Pour R1 S4 M32 choisir d’abord la réutilisation d’une seule banque avec une barrière SIMD après `op.run`. L’allocation reste 12 Kio. Validation du nouveau placement sur les formes Nano. Toutes les lignes de vérification MTP sont M16, même calcul qu’en G2a. G2d éventuel double banque, 16 Kio.

**g2c composant.** 1/1, 18/18 exactes sur le composant (G2a + M32).

**g2c mutation.** Placement fautif détecté puis restauration validée. Contrôler Nano N49 et le CLI.

**g2c N49.** 148/148 instantanés exacts, identité des sources complétée par mpp_mul1.blood [données](data/nano-parity.txt).

**g2c CLI.** Identique à combo0, 128 IDs.

**combo0 q profil.** Deux sondes M5-00 et comparaison des signatures avec combo0 [données](data/combo0-q-profile.jsonl).

**g2b q profil.** Deux sondes M5-00 et comparaison des signatures avec combo0 [données](data/g2b-q-profile.jsonl).

**combo0 nm profil.** Deux sondes M5-00 et comparaison des signatures avec combo0 [données](data/combo0-nm-profile.jsonl).

**g2a nm profil.** Deux sondes M5-00 et comparaison des signatures avec combo0 [données](data/g2a-nm-profile.jsonl).

**G2b diagnostic.** Qwen, 523/10, `qmul1_mpp_m128_k5` 212,0 → 172,5 ms (−18,6 %) et `project_in_batch` 17,0 → 17,5. GPU léger sur le début 1456,3 → 1411,3 ms. Préparer l’assemblage G2bc des variantes b et c (c inclut a), contrôle d’indices CBMC sur les trois formes ensemble puis lancer les pilotes si les gains du kernel persistent.

**g2c nm profil.** Deux sondes M5-00 et comparaison des signatures avec combo0 [données](data/g2c-nm-profile.jsonl).

**G2a/c diagnostic.** Nano MTP1 124/12, combo0 → a → c. W K6 M32 avant premier delta 89,9 → 82,5 → 76,6 ms et K4 M32 27,3 → 24,4 → 23,5. En suite M16 K6 104,2 → 96,1 → 95,9 et K4 31,8 → 28,7 → 28,7. Effet attendu de c limité au début, `project_in` 5,6 → 5,6 → 5,9 ms. Reste à vérifier en wall. G2d sur c, départager le coût de la barrière post-op et les 4 Kio supplémentaires dans la même forme R1 S4. Même oracle, états N49 et profils.

**G2bc indices.** Assemblage du patch et FT dans un seul `mpp_mul1.blood`, 18 SHA identiques. `CBMC=... sh tools/proofs/verify_mul1_tiles.sh` (6.11.0) 74/74 + 75/75 + 76/76, 4/4 témoins par forme. Pas arbitraire, lignes >0 multiples de 128 sur 32 bits, emplacement FWHT et tuiles de K, empreinte du bloc de poids et des partiels dans la mémoire de groupe. Ne prouve ni lecture parallèle, ni calcul flottant, ni comportement des pilotes.

**g2d composant.** 1/1, 18/18 exactes sur le composant (G2a + M32).

**g2d N49.** 148/148 instantanés exacts, identité des sources complétée par mpp_mul1.blood [données](data/nano-parity.txt).

**g2d CLI.** Identique à combo0, 128 IDs.

**g2d nm profil.** Deux sondes M5-00 et comparaison des signatures avec combo0 [données](data/g2d-nm-profile.jsonl).

**G2d non retenu.** Pilotage jusqu’au kernel et pas de temps modèle attribué. Même spécialisation dans le profil que G2c, 16 contre 12 Kio par groupe, seconde barrière retirée, mêmes lancements et mêmes regroupements K32, sans copie ni repli. Temps M32 K6/K4 respectifs 76,8/23,9 contre 76,6/23,5 ms et GPU léger 826 contre 828 ms. Équivalence incertaine, préférer G2c moins coûteux en mémoire. Pour G2b sur Qwen et G2c sur Nano, pilotes inchangés M5-Q4c (523/32, 1319/24 AR), M5-N4c (124/16, 514/32 AR puis 204/64, 324/64 MTP1), deux paires par cas contre combo0, même 2048, température 0, graine 42, après chauffe. Secteur, charge 99 %, sans autre inférence.

**g2b q ×0 pilote.** Vérification stricte des paires et données de la comparaison avec combo0 [mesures](data/g2b-pilot-q-ar.jsonl).

## M5-N7 — Nano, projections FP16 denses du routeur et des paramètres GDP

**Préenregistré.** Référence combo0, M5 sur secteur. Dans le profil F0 de Nano, `np_dense_batch` coûte environ 80 ms au préremplissage 124 et 20 ms en vérification MTP. Le routeur 512×3072 et les projections 72×3072 et 24×3072 relisent la même ligne une fois par jeton et le même jeton une fois par ligne. N47 sur Qwen a montré comment réutiliser les deux axes en gardant les 256 voies et les deux arbres `simd_sum`. N7a, tuile de 4 lignes et 4 jetons, N7b de 8 et 4, N7c éventuel de 8 et 8 si la réutilisation continue d’aider. Conserver toutes les hauteurs 1..2³²−1 de l’API, les 32 jetons et les gardes à chaque bord. N7d si besoin spécialisation T2..3 selon occupation. Aucun changement de routage ou type.

**Qualification prévue.** Oracle sur Metal `NanoOps.dense` indépendant par jeton, tous les débits de sortie de production, formes réduites, bords 1/2/3/4/5/7/8/9/15/16/17/31/32, gardes et erreurs de tailles/buffers, mutation sur indice. CBMC domaine complet par voie avec arithmétique uint et ulong et grilles réelles. Puis 8 tests N3 sur le premier puis l’assemblage, N49 148 instantanés par forme retenue, CLI 128 et profils bridge MTP1 comme G2. En cas de coût local positif, même pilote que G2c contre combo0 et composition ultérieure.

**g2c n ×0 pilote.** Vérification stricte des paires et données de la comparaison avec combo0 [mesures](data/g2c-pilot-n-ar.jsonl).

**G2b retenu pour la composition.** 4/4 paires concordantes, texte préfill 351,16 → 362,82 t/s (+3,32 %), TTFT 1494 → 1446 ms, durée 2337 → 2295 ms. Code 335,53 → 345,87 (+3,08 %), TTFT 3936 → 3818, durée 4573 → 4454 ms. Témoin decode −0,69/+0,18 %, pic processus quasiment inchangé. Pas de conclusion sur le décodage à partir de ce pilote.

**G2c AR prometteur.** [4/4 paires identiques](data/g2c-pilot-n-ar.jsonl), préfill 124/16 64,06 → 64,85 (+1,24 %), TTFT 1937 → 1914 ms, 514/32 117,82 → 120,19 (+2,01 %), TTFT 4364 → 4278. Témoin decode +0,05/+0,48 %, pic du processus 12927 Mio dans les deux bras.

**g2c n ×1 pilote.** Vérification stricte des paires et données de la comparaison avec combo0 [mesures](data/g2c-pilot-n-mtp1.jsonl).

**G2c MTP non concluant.** [4/4 paires identiques](data/g2c-pilot-n-mtp1.jsonl). Texte 204/64, préfill +0,07 %, decode 17,96 → 18,02 (+0,33 %). Code 324/64, préfill −0,53 %, decode 21,00 → 21,22 (+1,06 %). Durée −0,22 % et −0,23 %. Le profil confirme le passage dans M16 et M32. Coûts dominants des experts et échanges GPU/hôte inchangés, pas de régression durable ni de gain MTP établi. Garder G2bc en composition pour les deux familles, même mémoire, effet principal préfill. Profils locaux, pas d’installation.

**N7a premier test refusé.** Zéro exécution. Le tableau des cas négatifs prend possession plusieurs fois du même tampon. Utiliser une fonction avec paramètres empruntés comme le ferait l’API de production. Relancer le test avant activation.

**N7a composant.** Oracle sur GPU 1/1, mutation et deuxième tuile à suivre.

**N7a mutation.** Voie XOR 1 détectée, restauration 1/1.

**N7b composant.** Test Metal 1/1 par référence à l’unitaire.

**n7a MTP.** 8/8 Nano dont contrôle de refus et de continuation.

**n7a N49.** 148/148 instantanés exacts [données](data/nano-parity.txt).

**n7a CLI.** Identique à combo0, 128 IDs.

**n7b N49.** 148/148 instantanés exacts [données](data/nano-parity.txt).

**n7b CLI.** Identique à combo0, 128 IDs.

**G2bc import local.** Reprise du patch et de l’oracle dans l’arbre. Documentation des tuiles dans MSL et mise en forme du choix des pas Blood mises à jour. Vu le changement du texte MSL, repasser le test des 18 cas, CBMC et les validations concernées dans la composition suivante.

## M5-Q5 — Hyperconnexions, mélange haut et portes par lot

**Préenregistré.** Base combo0, `q4_hc_up_mix_batch` à 169,3 ms sur les 523 jetons de F0. N47 s’occupait de la projection basse, M5-Q3 de la vérification à 2. Ici, ni la largeur 64 de Q4_UP_TILE ni la voie Verify ne bougent. Q5a vise les quatre groupes de portes. Réduire les barrières de deux par jeton à deux par bloc de huit en mémorisant les partiels dans des emplacements distincts, somme finale par SIMD, même ordre. Q5b variante indépendante de déroulage par deux du calcul de mixage des 4 flux dans le chemin de 8 jetons comme piste d’occupation, justifiée par L2d sur des boucles denses. Q5c éventuel pour les registres de poids compacts et produits vectorisés, sans contraction ni association supplémentaire. Sans autre lancement.

**Contrôles prévus.** `TB_QWEN4_HC=1` étendre le test Q3 aux tailles 1, 2, 3, 7, 8, 9, 15, 16, 17, 63, 64, 65, 72, 96, 127, 128 contre les voies scalaires de Verify, gardes, dernière lecture sans porte et mutation. Vérification des correspondances/indices et des extrémités de pas. Puis Q4 réel, CLI 523 et profil bridge Qwen normal AR 523/10, deux paires aux tailles de G2b si résultats encourageants, composition finale. Déroulage testé séparément des modifications de la porte pour isoler le coût.

**Q5 avant l’oracle.** La documentation de `mix_rows` signale des arrondis différents pour le mélange `Prefill` et la réduction scalaire `Verify`. Pour active et gate exiger égalité aux voies unitaires, pour y contrôler finitude, gardes, contrôle comparatif secondaire à 1e-5 absolu sur ces valeurs normalisées et surtout égalité bit à bit de l’empreinte du tableau entier à la vraie référence `Prefill` de combo0. Conserver la comparaison bit à bit de la voie `Verify` de Q3. Le critère de non-régression est bien l’égalité préfill avant/après, aucune approbation par tolérance seule.

**N7a CBMC, délai dépassé.** Comparaison directe `out < (U)rows*tokens` avec deux multiplications de largeurs symboliques, `n7a-cbmc.log` interrompu à 160,17 s (réduction SAT, pression 1). Aucun verdict. Relancer sur le même domaine sans produit de deux variables dans la comparaison de la borne. Exiger jeton < T, décomposition exacte en `begin + index`, pas de débordement avant ou après `begin`, et `out - begin < rows`. Ce découpage implique la borne du tampon Y. Tenter séparément sur R4 et R8, délai ciblé de 48 s par appel.

**N7a/b CBMC vérifié sous hypothèses.** Les deux 62/62, 6/6 témoins dont la hauteur u32 maximale pour la lecture de poids hors dernière ligne, 512×32, 24×2 et 72×3, sans réduire le domaine. Un pas arbitraire sur les 12 et la grille de tuiles. Ce résultat porte sur les adresses et la couverture, pas sur l’exécution concurrente Metal. Fixtures 143 formes, 173 400 valeurs, 8 erreurs par variante. Lancer les deux profils.

**n7a nm profil.** Deux sondes M5-00 et comparaison des signatures avec combo0 [données](data/n7a-nm-profile.jsonl).

**n7b nm profil.** Deux sondes M5-00 et comparaison des signatures avec combo0 [données](data/n7b-nm-profile.jsonl).

**N7a/b profils.** Référence 83,7 ms de `np_dense_batch` à 124/12 puis 26,2 et 18,3 ms. Après premier delta MTP1 16,5 → 9,9 → 10,1 ms. Témoin GDP 36,9 → 36,8 → 36,6. Différences entre sondes légères plus faibles (845,2 → 799,0 → 800,9 ms), poursuivre sur N7b et sonder N7c uniquement sur 8×8 si la même voie s’applique sans coût sur T2. Le doublement des lignes est le seul changement a→b. Référence [profil](data/combo0-nm-profile.jsonl).

**Q5 référence.** [2 846 720 valeurs](data/q5-reference.txt), sur 2/2 tests, avec les deux modes et les deux états de lecture et les variantes de lots prévues. SHA identique requis sur a et b.

**q5a test physique.** 2/2 et SHA complet identique, [données](data/q5-parity.txt).

**q5b test physique.** 2/2 et SHA complet identique, [données](data/q5-parity.txt).

**Q5a mutation.** Duplication d’un partiel détectée, restauration et contrôle bit à bit.

**q5a modèle.** Qwen4 2/2 vérifications réelles et synthétiques.

**q5a CLI.** Logits identiques aux 523 entrées de combo0.

**q5b modèle.** Qwen4 2/2 vérifications réelles et synthétiques.

**q5b CLI.** Logits identiques aux 523 entrées de combo0.

**N7b choix du pilote.** 8 lignes/4 jetons satisfont la couverture, débit composant meilleur en préfill, légèrement derrière R4 dans la partie MTP. Une autre largeur de jetons pénaliserait T2..3 à géométrie fixe, pas de N7c sans nouvelle indication. Pilote apparié face à combo0 sur la même grille AR et MTP1 de G2. Vérifier les transitoires de pression, comparer séparément les gains mesurés. Q5a et Q5b sondes après correction numérique, allocations et dispatch inchangés.

**q5a q profil.** Deux sondes M5-00 et comparaison des signatures avec combo0 [données](data/q5a-q-profile.jsonl).

**q5b q profil.** Deux sondes M5-00 et comparaison des signatures avec combo0 [données](data/q5b-q-profile.jsonl).

**Q5a/b diagnostics.** Qwen 523/10, GPU léger 1456,3 → 1452,4/1457,7 ms. Projection haute 169,3 → 166,5/169,6 ms, basse témoin 235,9 → 237,4/238,3. Signature inchangée. Différence trop petite pour conclure. Dans a la grille n’a pas bougé, on stocke 64 floats au lieu de huit dans les quatre groupes supplémentaires. Dans b c’est le seul calcul par jeton qui demande un déroulage. Avant décision contrôler l’IR Metal pour les temporaires et l’effet de la directive, puis Q5c poids FP16 conservés en registres, produits float4 explicites avec premier regroupement +16 puis +8, +4, +2, +1 sous le même contrat de contraction.

## M5-G3 — Mul1 sur les chemins exacts de décodage et vérification

**Préenregistré.** Comparer combo0 aux implémentations exactes de `MoeProjection` et du kernel groupé. Les essais N43, N49, MS4/5 et [65q](../2026-12-19/nano-decodage-ar-et-cible-30-tok-s.md) n’ont pas qualifié la construction half2 sur le chemin par lots Blood de la vérification à 2/8, ni sur les taux fractionnaires de `coal_weights`. G3a reprend l’expression de `moe_mul1_lookup2` du décodeur unitaire sur `MoeProjectionBatch`. G3b variante indépendante pour les deux fenêtres de poids Mul1 à taux fractionnaire dans `engine/patches/exl3/kernels.blood`, sans toucher le décodeur de référence `lookup` utilisé pour les contrôles ni les branches MCG de LFM. Conserver la somme SWAR de quatre octets et la FMA arrondie en FP16 avec les constantes en bits originales. G3c si utile, fusionner les deux. L’hypothèse est de remplacer les conversions entier → demi et d’exposer les FMA sur deux voies au compilateur. Les chemins de repli et les cas non multiples de huit doivent rester inchangés numériquement.

**Protocole prévu.** Exactitude des deux voies sur 65 536 états comparées à l’oracle d’octets, paire croisée, tests GPU Mul1 partiels et complets MS4/MS5 plus Qwen Q2 et mutation des constantes. Bornes des additions et composition des deux voies sur uint32 avec CBMC. Selon les branches, Qwen MTP1 court et long, Nano MTP couplé et N49, Muse AR et DFlash par MS0 piloté, MS2 séquences, CLI Q523, N128, M523, profil de l’exécutable comparé à combo0. Éviter les essais de performances en l’absence de parité du modèle. Qualifier les gains des bras par profils de kernels d’abord, puis pilotes Qwen normaux MTP et Muse AR/DF7 avec les mêmes paires en cas d’intérêt.

**n7b n ×0 pilote.** Vérification stricte des paires et données de la comparaison avec combo0 [mesures](data/n7b-pilot-n-ar.jsonl).

**N7b AR retenu.** 4/4 paires identiques. Texte court 63,74 → 65,72 t/s de préfill (+3,11 %), TTFT 1947 → 1888 ms. À 514/32 117,66 → 122,69 (+4,28 %), TTFT 4370 → 4191 ms, wall 5662 → 5483 ms, décodage témoin 24,00 → 24,00. Pic 12927 Mio. Intégrer après MTP.

**n7b n ×1 pilote.** Vérification stricte des paires et données de la comparaison avec combo0 [mesures](data/n7b-pilot-n-mtp1.jsonl).

**N7b MTP1 préfill retenu.** 4/4 paires identiques à combo0, 204/64 préfill 75,16 → 77,62 (+3,28 %), TTFT 2716 → 2630 ms, 324/64 101,31 → 105,54 (+4,18 %), TTFT 3200 → 3071. Décodage +0,18/+0,09 % dans le bruit, pic comparable. Choix de 8×4 pour le préfill des deux modes. Pas de spécialisation supplémentaire pour les petits lots. Intégrer code, test et harnais dans le worktree isolé.

**G3a sélection initiale.** Le testeur annonce 4/4 car `mul1_parity_tests.blood` contient aussi une sonde Muse qui quitte sans exécution physique sans ses variables. Le contrôle automatique en attendait 3 et s’est arrêté avant mutation. Fixer la sélection explicite `-k Mul1` et réexiger 3/3 ou 2/2 selon la variante. Aucune parité revendiquée sur le test supplémentaire.

**g3a contrôles unitaires.** Oracles physiques de la branche passés. Altérer un bit de la constante FMA de la voie basse, attendre un échec.

**g3a mutation.** Échec attendu, puis restauration des contrôles de la branche.

**g3b contrôles unitaires.** Oracles physiques de la branche passés. Altérer un bit de la constante FMA de la voie basse, attendre un échec.

**g3b mutation.** Échec attendu, puis restauration des contrôles de la branche.

**G3c composition prévue.** G3a mutation 2 échecs sur 3, G3b voir journal de mutation. Après restauration, même code exact de lookup dans les deux spécialisations. Grouper la validation en G3c sur une base commune avant pilote. Pour G3b vérifier aussi la paire 65 536 états avec le même oracle collé au staging exl3 seul. Pour G3c exécuter Q2 2048 et 8192, N49 + N3, MS0 et MS2, logits CLI, sondes bridge et profils. Si une spécialisation ralentit, l’isoler par branche.

**G3b états refusés.** G3b mutation 1 échec sur 2. Essai du paquet exl3 seul, 0/1, le manifeste ne donne pas accès à la variable d’environnement du filtre. La sonde spécifique est déjà sélectionnée par son chemin. Dans sa copie isolée retirer le filtre et `std.sys.Host`, garder uniquement le service Metal, sans modifier les capacités.

**G3b états.** 1/1 au niveau du package exl3 réel, toutes les valeurs finies et identiques.

**g3c contrôles unitaires.** Oracles physiques de la branche passés. Contrôle de composition.

**g3c vérificateur de projections Qwen.** Tests physiques 2/2.

**g3c Qwen short.** MTP réel 1/1 vs AR.

**N7b intégré localement.** Copie exacte depuis la source validée, oracle physique et harnais (62 obligations, six témoins) référencés dans l’inventaire. Pas de modification de la distribution ni de l’application installée.

**g3c Qwen long.** MTP réel 1/1 vs AR.

**G3c vérification bornée, interruption.** Premier appel CBMC à deux états u16 symboliques et produit explicite arrêté par la garde au bout de 39,28 s (seuil 38 s, sans verdict). Le produit n’a pas changé entre les versions. Nouvelle vérification sur un domaine plus large, deux mots 32 bits arbitraires en sortie du produit, incluant toutes les entrées atteignables. Garder le contrôle de l’expression de multiplication dans les deux sources et l’oracle physique exhaustif sur u16. Vérifier également l’IR des deux variantes Q5, puis poursuite de la qualification de G3c.

**g3c MTP.** 8/8 Nano dont contrôle de refus et de continuation. Les voies non MPP du mode couplé restent inchangées.

**g3c N49.** 148/148 instantanés exacts, identité des sources complétée par kernels.blood et nano_projection_batch.blood [données](data/nano-parity.txt).

**Q5a/b audit du compilateur avant décision.** `metal -std=metal4.0 -fno-fast-math -O3 -S -emit-llvm` sur la chaîne précise du shader, [AIR](data/q5-air.txt). Trois buffers privés de 32 FP32 chacun restent alloués dans la routine. La directive b laisse les mêmes 397 lignes d’IR, 20 branches et trois buffers. Le cas a change le contrôle mais garde ces trois tableaux. Le test b n’a pas réalisé le déroulage voulu. Q5c explicite les produits en quatre groupes de float4, poids half4 dans huit variables à indices fixes, puis arbre scalaire identique, pour retirer deux tableaux alloués. Q5d éventuel pour la porte restante, avec les huit réductions de Q5a et des poids chargés par quatre dans l’ordre d’origine. Vérifier IR puis oracle et mêmes contrôles Q5 avant pilote.

**G3c CBMC.** R1 valide 12/12 obligations et 4/4 témoins sur deux mots u32 arbitraires, comprenant les états de départ multipliés. Construction des bits, bornes de la somme et isolation des deux voies. Aucune hypothèse de fidélité de la FMA à partir de cette seule preuve. G3c 8/8 Nano inclut le chemin de tirage couplé utilisant bien `MoeProjectionBatch`, avec égalité à l’unitaire.

**g3c CLI et construction.** Combinaison, hachages conformes avec N128 et Q523.

**g3c Muse.** 1/1 M1, y compris assistant. Sonde supplémentaire à entrées forcées à suivre.

**Q5c et Q5d détails de composition, avant mesure.** Q5c part de combo0 et garde la porte intacte. Q5d y ajoute un regroupement par huit des portes de type Q5a, mais en lisant les poids dans la boucle et en réutilisant les fonctions `q4_down_add` et `q4_down_partial` de N47 pour conserver l’accumulation ponctuelle tout en retirant aussi le troisième tableau. Valider à nouveau les arbres et les sorties. Q5d ne touche pas aux flux de la vérification.

**D2, D4b, H1a vérification supplémentaire.** Pour les fonctions de pilotage d’UI et de bornes de ligne du harness à présent retenues ensemble, tenter CBMC sur les expressions de production (Blood 0.0.24 sans `prove`). Contrôler le réveil obsolète et la décision sur les buffers en attente, l’intervalle entre deux notifications et l’arithmétique des limites d’extrait sur toute la plage 0..262144. Abstraire explicitement les primitives de bibliothèque pour localisation de la dernière LF et le recul vers une frontière UTF-8. Les tests de parcours Pi et les oracles H1a restent les contrôles du comportement concret.

**g3c-r0 physique.** Quatre cas de 65 positions et préfixes, calcul de divergences sur les tableaux complets.

**g3c Muse KL.** 260/260 lignes, 52 532 480 valeurs FP32, identiques à MS1a et au mode AR, KL nulle dans les deux sens à T=1 et T=0,7. [Données](data/g3c-r0-kl.jsonl).

**g3c Muse séquences et CLI.** 1/1 MS2 et six séries réelles. CLI 523 conforme à la référence A. Contrôles de composition de cette famille terminés hors bridge.

**D2/D4b/H1a CBMC.** `CBMC=... sh tools/proofs/verify_desktop_runtime.sh` 26/26, 11/11 couvertures. Expression de réveil et de péremption, égalité des positions de buffers et décision de minuterie, 1 pas de ligne jusqu’à 262144 en recherche et 1048576 en lecture, largeur et horodatages u64. Les API recherche LF, frontière UTF8 et système événementiel sont abstraites, aucune preuve d’ordonnancement interprocessus ou de la bibliothèque.

**q5c contrôles physiques.** 2/2 Q5 et 2 846 720 valeurs, empreintes et gardes identiques.

**q5d contrôles physiques.** 2/2 Q5 et 2 846 720 valeurs, empreintes et gardes identiques.

**combo0 q bridge.** Comparaison de signature à combo0, détail des [mesures](data/combo0-qmtp-profile.jsonl).

**g3c q bridge.** Comparaison de signature à combo0, détail des [mesures](data/g3c-qmtp-profile.jsonl).

**combo0 m7 bridge.** Comparaison de signature à combo0, détail des [mesures](data/combo0-m7-profile.jsonl).

**g3c m7 bridge.** Comparaison de signature à combo0, détail des [mesures](data/g3c-m7-profile.jsonl).

**combo0 m bridge.** Comparaison de signature à combo0, détail des [mesures](data/combo0-m-profile.jsonl).

**g3c m bridge.** Comparaison de signature à combo0, détail des [mesures](data/g3c-m-profile.jsonl).

**g3c n bridge.** Comparaison de signature à combo0, détail des [mesures](data/g3c-n-profile.jsonl).

**Q5c/d composant.** Sur le même contrôle indépendant de Q5-ref, les deux variantes passent 2/2 dont 2 846 720 FP32 de la voie up bit à bit (ded9206e1ed7e67c7a7e97b2fbab764804ffd189fb0ca0605872dbee4505ab97). L’IR AIR extrait montre respectivement 1 et 0 tableaux privés au lieu de 3, 19 et 26 loads statiques dans ce corps. Ce sont des instructions, pas une mesure de trafic physique. Passage à Q4 et au CLI pour les deux.

**q5c modèle.** Qwen4 2/2 vérifications réelles et synthétiques.

**q5c CLI.** Logits identiques aux 523 entrées de combo0.

**q5c q profil.** Deux sondes M5-00 et comparaison des signatures avec combo0 [données](data/q5c-q-profile.jsonl).

**q5d modèle.** Qwen4 2/2 vérifications réelles et synthétiques.

**q5d CLI.** Logits identiques aux 523 entrées de combo0.

**q5d q profil.** Deux sondes M5-00 et comparaison des signatures avec combo0 [données](data/q5d-q-profile.jsonl).

**Q5c/d profils.** Sur 523/10, 4 trajets complets avec le contrôle de signature, même sélection de kernels et même nombre de lancements. up 169,3 → 171,7/168,8 ms, down 235,9 → 238,1/235,3 ms, GPU avant le premier delta 1456,3 → 1462,0/1456,3 ms. Pas de signal de vitesse malgré la disparition des tableaux. Examiner le trafic des poids, les formes et le nombre de lectures avant décision. Mutation de la première multiplication vectorielle de d, puis restauration.

**Q5d mutation.** Mauvaise composante de la première multiplication vectorielle, 1 échec sur 2 dans hc_check_tile. Restauration 2/2 avec la même empreinte du contrôle. La même transformation de la somme est utilisée par c.

**G3c profils.** Sur 523/16, Qwen MTP1 calcul du batch K5 103,8 → 105,6 ms, K6 29,0 → 29,6. Muse 340/24 DF7 K3 219,9 → 222,2 et qmm8c 391,2 → 394,6 ms. En AR 340/8 qmv_coal16 314,4 → 324,9 ms, contrôle K3 inchangé à 150,7 ms. Nano MTP1 124/12 K4 par lots 11,3 → 11,1 ms. Signatures identiques, sans gain clair. Complément d’audit avant décision, inspecter l’AIR Metal 4 strict des deux kernels et les chemins statiques, même extraction que Q5.

**G3 AIR, extraction incomplète.** Le point d’entrée seul ne contient aucun chargement depuis device. Dans les deux fichiers AIR déjà compilés, suivre les appels jusqu’aux spécialisations Mul1 de K5 T=2 et des chemins Muse (rate2=5), en ne comptant qu’une fois chaque corps.

**G3 AIR, largeur avant rate2.** L’instanciation qmm8c place la largeur avant le taux. Lire le symbole exact qmm_coal_fastILj8ELj5ELb1ELb1 dans les mêmes fichiers.

**G3c bilan.** [AIR](data/g3-air.txt) K5 ×2 fait passer huit conversions à zéro, huit FMA à quatre FMA vectorielles, nombre de chargements inchangé (5 dans les deux corps). Pour qmv_coal16 et qmm8c Mul1, quatre conversions disparaissent et les quatre FMA sont bien vectorielles, 6 loads. Les formes sont empruntées, paramètres et buffers inchangés, ni réagencement des matrices ni nouvelle barrière. Arithmétique qualifiée, coût global non concluant. Garder G3a/b/c dans les copies d’étude pour une éventuelle composition, sans les intégrer par défaut pour ce seul changement de représentation. Une approche complémentaire devra réduire les accès, la part des projections, ou la communication entre voies.

**Q5 audit.** Le groupe de 256 threads traite bien 64 jetons, 8 colonnes distinctes en parallèle, sans ajout de dispatch ni de mémoire. Les poids sont chargés une fois dans chacun de ces groupes, y compris dans d. Les activations restent relues par sortie et par flux, avec un arbre de 32 termes explicites par voie. La porte ne représente que 4 groupes sur 260. Retirer les tableaux et regrouper les portes ne supprime pas la majorité de ce travail. Non concluant, conserver les sources expérimentales isolées, aucun remplacement de ce chemin. Piste distincte à qualifier si utile, partage des valeurs actives entre sorties et/ou flux. Le test étendu, y compris tailles extrêmes et sentinelles, est conservé.

## M5-N8 — Fenêtres K2 des experts groupés Blood

**Préenregistré.** Comparer combo0 (N1ab et N4c déjà actifs) sur les chemins directs SIMT de `grouped_qmv_mul1_k2` et `grouped_qmv_batch_run<1..4>`. Le cas `grouped_qmv_mul1_k2_mpp_opt` utilisé en préfill Qwen est séparé. [K1b](../2026-12-12/mia-v2-decodage-et-prefill-exl3.md) et [65j](../2026-12-19/nano-decodage-ar-et-cible-30-tok-s.md) concernent MLX, notamment J1 deux demi-mots circulaires, J2 un demi-mot avec permutation, NT4, 10 routes. [N49](../2026-12-26/nightshift/EXPERIMENTS.md) a modifié la grille, la réduction ou la somme d’octets, hors des vagues fusionnées N1. Ici Blood Metal utilise une paire de tuiles dans le même thread, un préchargement du tour suivant, 4 groupes de routes possibles, 224 slots et des vagues jusqu’à 32 jetons sur Nano, tableau de slots sur Qwen. La fenêtre utile correspond exactement aux bits 2..31. N8a charge un **mot uint32** par tuile et par voie au lieu de deux. Une permutation fixe XOR 1 livre le mot suivant pour les voies paires et ses deux seuls bits employés en voie impaire sont alors inutilisés. N8b charge deux **ushort** par tuile à rotation constante, sans permutation, nouvelle adaptation de J1. N8c si opportun, combiner le meilleur lecteur à la réduction de N49A sur les nouvelles vagues. Ne modifier ni les modes MPP, ni le format stocké ou le nombre de slots, ni la réduction dans a/b.

**Protocole prévu.** Sonde Metal sur le véritable lecteur, contrôle CPU à l’échelle du bit sur toutes les voies, 8 états de 16 bits, les 512 bits isolés, motifs adverses et aléatoires, mutations. Tests Nano de groupe en Metal, contrôle des indices, du bouclage et de la composition par CBMC. Selon les chemins N49 contre combo0, N3, Q4 et Q2 court et long, CLI 128 et 523. Micro/profil du bridge M5-00 sur 124/8 et 523/10 et si utile MTP, mêmes garde, puissance et oracles. Pilotes deux paires text/code pour les bras prometteurs, qualification sur le reste de la composition avant intégration.

**n8a lecteur.** 1/1, 278 528 états corrects à partir de la chaîne de bits originale.

**n8b lecteur.** 1/1, 278 528 états corrects à partir de la chaîne de bits originale.

**n8a mutation.** Voie de provenance changée, 0/1, puis 1/1 après restauration.

**n8a Nano pool.** 1/1 Metal aux limites des vagues, W1 et W2.

**n8a MTP Nano.** 8/8 avec les deux modes, refus et continuation.

**n8a MTP Qwen4 normal short.** 1/1 avec vérification séquentielle.

**n8a MTP Qwen4 normal long.** 1/1 avec vérification séquentielle.

**n8b mutation.** Voie de provenance changée, 0/1, puis 1/1 après restauration.

**n8b Nano pool.** 1/1 Metal aux limites des vagues, W1 et W2.

**n8b MTP Nano.** 8/8 avec les deux modes, refus et continuation.

**n8b MTP Qwen4 normal short.** 1/1 avec vérification séquentielle.

**n8b MTP Qwen4 normal long.** 1/1 avec vérification séquentielle.

**N8a/b CBMC.** Vérification 11/11 et 14/14, 6/6 témoins atteints par variante pour tout état j 0..7, 32 voies et deux tuiles de 512 bits arbitraires. Indices et équivalence au parcours continu MSB bit par bit sous contrat de chargement petit boutiste et de SIMD. Aucun modèle de concurrence ou d’arrondi. [Empreintes et vérification](data/n8-reader.txt). Le diagnostic nano AR de combo0 manque pour ces formes et températures. Mesurer ce témoin immédiatement avant les variantes sur le même bridge.

**combo0 n profil.** Deux sondes M5-00 et comparaison des signatures avec combo0 [données](data/combo0-n-profile.jsonl).

**n8a Qwen4 normal.** 2/2 vérifications groupées, CLI fenêtre 523 conforme à combo0.

**n8a Nano.** 148/148 instantanés et CLI 128 conformes à combo0.

**n8a q bridge.** Profil M5-00 avec comparaison de signature à combo0 [données](data/n8a-q-profile.jsonl).

**n8a n bridge.** Profil M5-00 avec comparaison de signature à combo0 [données](data/n8a-n-profile.jsonl).

**n8b Qwen4 normal.** 2/2 vérifications groupées, CLI fenêtre 523 conforme à combo0.

**n8b Nano.** 148/148 instantanés et CLI 128 conformes à combo0.

**n8b q bridge.** Profil M5-00 avec comparaison de signature à combo0 [données](data/n8b-q-profile.jsonl).

**n8b n bridge.** Profil M5-00 avec comparaison de signature à combo0 [données](data/n8b-n-profile.jsonl).

**N8a/b résultats des profils.** Sur 124/8, préfill K2 558,9 → 550,4 → 546,4 ms, unitaire après premier delta 66,6 → 67,4 → 65,6 ms. Qwen 523/10 témoin MPP 532,6 → 532,5 → 532,8, unitaire 49,9 → 49,8 → 48,8 ms. N8b effectue quatre lectures alignées de 16 bits sans shuffle et avec décalages constants, préchargement du tour suivant et double tuile conservés. N8a a remplacé deux accès redondants par un échange uint2 mais aussi deux décalages variables dans la fenêtre. Aucune copie ni dispatch supplémentaire, 116 et 399 commandes Nano, 15 et 18 Qwen. Retenir b pour les pilotes AR. Conserver a comme prototype exact. Contrôle MTP sur la composition finale.

**n8b n ×0 pilote.** Vérification stricte des paires et données de la comparaison avec combo0 [mesures](data/n8b-pilot-n-ar.jsonl).

**n8b q ×0 pilote.** Vérification stricte des paires et données de la comparaison avec combo0 [mesures](data/n8b-pilot-q-ar.jsonl).

## M5-Q6 — Préparer le cache de la tête MTP sans relire le modèle pour chaque token

**Préenregistré.** Comparer combo0 Qwen4 normal K4 de la tête MTP, K5/K6 vérificateur, [M5-Q2/Q3](blood-m5.md), [N48, N60 et N78](../2026-12-26/nightshift/EXPERIMENTS.md), [06-12](../2026-12-06/qwen4-decodage-et-kernels-exl3.md) et contrôles de sélection. Les gains précédents concernent la vérification des propositions. Le profil de départ [523/16 MTP1](data/combo0-qmtp-profile.jsonl) par rapport à [523/10 AR](data/combo0-q-profile.jsonl) révèle des travaux spécifiques avant le premier delta, dont 130,5 ms de K4 unitaire, 10,6 ms de copies et 18,0 ms d’attention QSA. Le bridge découpe déjà le préfill à la limite du lot. `Q4Mtp.capture_prefill_hidden` consomme le dernier état précédent + premier token si disponible puis les paires (ligne i, token i+1), via une boucle par ligne. Aucune sortie d’attention de ces appels n’est consommée. Seuls K/V, l’index éventuel et le dernier état masqué le sont.

**Q6a.** Pour le préfill uniquement, garder la paire de frontière puis traiter les 1..127 paires restantes ensemble, 4 flux contigus par position pour fc_hidden, le K4 exact de MoeProjectionBatch dans l’objet de vérification déjà présent, HC en mode Verify, sans injection. Réemployer les buffers du tronc pendant leur période libre. Ne calculer ni Q ni la lecture d’attention pour remplir K/V, réutiliser les groupes K/V de préparation d’attention, appliquer les écritures d’index dans le même ordre de blocs. Préserver la voie `q4mtp_extend_many` unitaire comme référence et pour le décodage. Si l’empreinte des caches diffère, isoler la première divergence avant de chronométrer. Q6b éventuel si utile, étendre les seules opérations validées aux captures de décodage ou supprimer les copies d’une paire de frontière. Ne changer ni échantillonnage, ni modèle, ni largeur, ni déclarations de compatibilité.

**Contrôles prévus.** Comparaison directe des sorties brutes/activées de la projection K4 avec la version générale, tailles 1..5 dont le chemin à deux, limite 4 inchangée pour les autres taux. Sur un seul modèle, comparer capture en série et capture groupée à partir des mêmes états du tronc sur séquences irrégulières et 128, K/V actifs et sentinelles, index et queue longue, état masqué, proposition suivante et continuation. Capacités 2 048 et 8 192 dont franchissement du seuil 2 048, test négatif de forme invalide et mutation. Vérification CBMC des dimensions et transitions, contrôles Q2 avec vérification séquentielle du tronc, puis CLI 523 et profil du bridge MTP1, deux paires text:454:64:0 et code:1245:32:0 avec la tête compacte de référence. Si utile tester profondeur supplémentaire et long contexte. Vérifier les signatures de sortie, les propositions et l’acceptation, sans confondre temps GPU instrumenté et requête.

**N8b pilotes.** 8/8 paires de sortie strictement identiques. Nano 124/16 préfill 64,43 → 64,80 (+0,57 %), 514/32 117,65 → 118,90 (+1,06 %), TTFT 4370 → 4324 ms, décodage +0,03/+0,32 %. Qwen4 523/32 et 1319/24 AR préfill +0,02/−0,13 %, décodage 36,55 → 36,08 (−1,27 %) et 35,83 → 36,19 (+1,02 %). Pic identique à 1 Mio près. Conserver N8b pour la composition, gain de décodage non démontré. Garder la réduction actuelle tant qu'une combinaison N8c n'est pas mesurée. Fusionner seulement les blocs de lecture dans le fichier qui contient G1.

**Q6a avant activation.** Les deux contrôles du masque et de la capacité de projection K4 échouent sur la version antérieure, comme prévu. Valider aussi sur elle le nouvel oracle de cache de capacité 2048.

**Q6a contrôle de référence.** 1/1 sur le cache 2048 et 653 entrées, 2 703 360 octets de données vivantes et sentinelles, proposition 220, score de proposition égal en bits et 248 320 scores de la continuation. La chaîne de diagnostic n’interpolait pas les bits du score, corriger la ligne dans la sonde suivante. La comparaison elle-même les vérifie par une assertion. Contrôle avant K4 effectué avec les deux chemins unitaires.

**Q6a K4.** Sur Metal, 2/2 tests dans q4_verify_projection_tests.blood. Projection K4 avec 2048→2048, 2048→512, 2048→640 et K5/K6 vérifiés sur 1..5 lignes, même limite pour K5 et K6, zones hors sortie inchangées. Prochaine étape sur cache court et long, projection groupée K4, lecture HC à l’ordre unitaire et grille 4 groupes de préparation K/V.

**Q6a court r0, refus avant compilation.** Les deux méthodes privées de Q4Mix ne sont pas visibles depuis q4_mtp.blood. Leur donner la visibilité du paquet, sans les exporter. Reprendre le test inchangé.

**q6a r1 short.** Cache de brouillon, proposition, confiance et scores de continuation 1/1 conformes à la référence unitaire. [Volumes inspectés](data/q6-cache.txt).

**q6a r1 long.** Cache de brouillon, proposition, confiance et scores de continuation 1/1 conformes à la référence unitaire. [Volumes inspectés](data/q6-cache.txt).

**Q6a frontières.** 1/1 sous garde sur les longueurs 0..130, alignements et extrêmes u64. Contrôle du rejet de longueurs et d’ID sur le modèle ajouté à la sonde. Test négatif en décalant la séquence des successeurs d’un token dans le staging, puis restauration.

**Q6a mutation r0.** 0/1 après 653 entrées, mais le runner n’affiche que le type metal.Error, donc la vérification du diagnostic s’arrête. Le trap a restauré la source. Rendre explicite dans la sonde l’indice et l’octet fautifs avant de propager l’erreur, puis refaire le même mutant pour identifier la condition qui échoue.

**Q6a mutant.** Rejet sur les octets du cache, 0/1. Revenir aux bons successeurs et inclure les cas de forme invalide dans le contrôle de restauration.

**Q6a restauré.** 1/1 avec toutes les entrées invalides (aucune mutation du curseur), cache court exact.

**q6a MTP Qwen4 normal short.** 1/1 avec vérification séquentielle du tronc.

**q6a MTP Qwen4 normal long.** 1/1 avec vérification séquentielle du tronc.

**Q6a CBMC.** 68/68 obligations et 10/10 témoins atteints. Alignement et transitions de curseur sur u64 symboliques, 1..128 lignes, 4 flux et groupes K/V, adresses, capacité bornée au type u32 du GPU pour ces accès, limites de blocs et de queue, sans supposer un résultat GPU. Mutation r1 détectée à l’octet 1024 du premier cache de clés. Cache de 4 360 704 octets sur 2050 entrées à capacité 8192, continuation et proposition 67 avec score brut identique (3229333319), cache court 2 703 360 octets et proposition 220 (3229211865).

**q6a CLI.** Identité de la fenêtre complète de sortie avec combo0 sur 523 entrées.

**q6a q bridge.** Comparaison de signature à combo0, détail des [mesures](data/q6a-q-profile.jsonl).

**q6a MTP1 pilote.** Mesures appariées avec combo0 [bridge](data/q6a-pilot-mtp1.jsonl).

**Q6a profil.** Qwen4 normal 523/16, sonde M5-00 en MTP1 avec signature conservée, 5/9 acceptés, entrée du premier delta 29 → 24 commandes, 30 756 → 9 100 dispatchs, GPU 1649,7 → 1510,6 ms. K4 unitaire dans cette partie 130,5 → 1,2 ms, reste K4 par lots. La référence isolée n’a pas les coûts du banc instrumenté, ne pas agréger ses valeurs à celles-ci.

**Q6b préenregistré.** La même tête, après Q6a, conserve 9 copies par entrée en décodage (la ligne complète puis 4 allers/retours de tranches) et quatre appels de projection sur la même matrice de 2048×2048. Utiliser l’offset Metal en octets sur la ligne de hidden_buf, prévalider la plage avant de multiplier, grouper les quatre flux en un seul appel à la projection K4 de Q6a et retirer les trois tampons (49 152 octets demandés). Garder intégralement la frontière de normalisation et ne pas déplacer l’écriture de mt.streams. L’entrée du deuxième pas peut être mt.streams elle-même. Variante Q6c si le masque de 16 lignes du K4 gêne les groupes de quatre, spécialisation complète sans dépasser le domaine. Tailles des vérifications et profondeur de propositions inchangées.

**Protocole Q6b.** Même recette pour les trois appels q4mtp_encode_input, vérifier la lecture de la dernière ligne légale, une entrée à offset non nul et la projection des quatre flux contre quatre projections unitaires indépendantes, les refus et un mutant sur l’adresse. Désormais le chemin unitaire de la sonde de cache et la proposition suivante changent ensemble. Étendre cette sonde pour comparer l’empreinte des états complets et des logits à une exécution de Q6a sur les mêmes deux contextes et les mêmes entrées. CBMC sur l’offset u64 et la borne des accès, puis CLI, bridge Qwen MTP1 et MTP3 pour les propositions suivantes sur mt.streams, pilotes MTP1 Q6a/b et mesures composées. Aucun changement de comportement des modes AR ou MTP désactivé.

**Q6a résultats du pilote.** 4/4 paires identiques en MTP1 face à combo0. Préfill 523/64 308,00 → 337,42 jetons/s (+9,55 %), premier token 1703 → 1555 ms, requête 3224 → 3074 ms. Sur code 1319/32 294,01 → 323,60 (+10,06 %), premier token 4491 → 4081 ms, requête 5137 → 4727 ms. Décodage +0,15/+0,03 %, pic processus voisin de 11905 Mio. Retenir la capture par lots, requalifier le code composé.

**q6a digest short.** Cache de brouillon, proposition, confiance et scores de continuation 1/1 conformes à la référence unitaire. [Volumes inspectés](data/q6-cache.txt).

**q6a digest long.** Cache de brouillon, proposition, confiance et scores de continuation 1/1 conformes à la référence unitaire. [Volumes inspectés](data/q6-cache.txt).

**q6b short digest.** 1/1 sur le modèle, dernière ligne, quatre flux contre quatre projections unitaires et refus hors limites. Même empreinte K/V + état masqué + scores de continuation, même proposition et logprob que Q6a à la même capacité.

**q6b long digest.** 1/1 sur le modèle, dernière ligne, quatre flux contre quatre projections unitaires et refus hors limites. Même empreinte K/V + état masqué + scores de continuation, même proposition et logprob que Q6a à la même capacité.

**Q6b mutant.** Rejet sur les projections de la dernière ligne lorsque l’offset est toujours 0, 0/1. Revenir à l’offset et comparer de nouveau l’empreinte sur la même forme.

**Q6b restauré.** 1/1 sur le modèle, empreinte identique à Q6a.

**Q6b CBMC.** 81/81 obligations, 12/12 témoins incluant la dernière ligne de quatre flux et un dépassement u64. Vérification du prédicat sur l’offset et le nombre d’octets avant calcul de l’adresse, d’une coordonnée arbitraire dans une des quatre lignes et de son accès aux tampons. Le contrôle numérique reste celui du Mac. Tête compacte de Q6a à profondeur 1 ainsi qu’une comparaison dédiée à profondeur 3 sur 523/32, où les pas suivants utilisent l’état du brouillon.

**q6b CLI.** Identité de la fenêtre complète de sortie avec q6a sur 523 entrées.

**q6b q bridge.** Comparaison de signature à q6a, détail des [mesures](data/q6b-q-profile.jsonl).

**q6b MTP1 pilote.** Mesures appariées avec q6a [bridge](data/q6b-pilot-mtp1.jsonl).

**Q6b MTP3 pilote.** Vérification des paires et du trajet mt.streams sur 523/32 [données](data/q6b-pilot-mtp3.jsonl).

**Q6b bilan et décision.** 6/6 paires exactes incluant deux paires à profondeur 3, débit MTP1 face à Q6a 41,35 → 41,05 (−0,72 %) et 48,09 → 48,29 (+0,44 %), MTP3 31,41 → 31,69 (+0,88 %). TTFT en MTP1 1547 → 1551 et 4075 → 4074 ms. Dans le profil des 9 cycles, projection K4 unitaire 6,5 → 4,9 ms + 0,9 ms pour K4 par lots, copie 0,4 → moins de 0,05 ms et GPU total après le premier delta 348,2 → 347,5 ms. Les quatre flux passent effectivement en une fois par la grille de 16 lignes masquées. Pas de signal de saturation justifiant un kernel supplémentaire Q6c. Intégrer Q6a et Q6b ensemble pour le préfill et la simplification du chemin de copie. Réduction structurelle 48 Kio, pas de baisse détectable du pic processus ni d’accélération globale du décodage démontrée pour b.

## M5-N9 — Vocabulaire de la vérification Nano en une seule projection

**Préenregistré.** Comparer combo0 sur Nano WynnD QAD 2,12. [N25/N30](../2026-12-26/nightshift/EXPERIMENTS.md) ont mis en place les choix et la vérification couplée, [65a](../2026-12-19/nano-decodage-ar-et-cible-30-tok-s.md) optimise K3 en MLX sur une ligne. N3/N4 ont supprimé le rejeu de GDP. Le [profil 124/12](data/combo0-nm-profile.jsonl) impute encore 64,7 ms des passes après premier delta à `moe_qmv_mul1_k3`. La tête se compose de 3072 × 262144 poids K3. Dans nmt_cycle et le mode couplé, le même readout est exécuté une fois par ligne consommée avec une attente. Une tête de proposition distincte consomme aussi le même noyau. Aucun remplacement de la projection choisissant les propositions.

**N9a.** Après nmt_forward et avant de rétablir l’état, regrouper les 2 ou 3 lignes de la vérification dans la projection SIMT exacte existante, choisir le maximum vérifié par ligne sans lire de tirages au-delà du premier refus. N’utiliser que les scores nécessaires en mode couplé. Conserver la projection unitaire pour une ligne, le chemin glouton MPP des couches et le chemin SIMT couplé. Les buffers temporaires d’experts de la vague N1 sont libres à cet instant. Les réemployer pour les valeurs brutes et finales, allonger de 512 Kio le tampon d’entrée uniquement si un premier lot de trois le justifie. N9b si pertinent spécialiser K3 aux lots de 2/3 pour la tête seule. N9c éventuel pour les projections denses du vérificateur couplé. Aucun changement de quantification, de largeur ni de contexte.

**Protocole prévu.** Sur états réels comparer chaque ligne et chaque score à `nmt_choose_row` unitaire sur les mêmes buffers, gardes, tests de sortie 1..3 lignes dont égalités, NaN, infinis et bornes invalides. Faire détecter une permutation, examiner la validité des bornes et du cycle de vie (CBMC sur les formes et indices). Refaire les seuls scénarios N3 touchés, y compris les refus et bonus des deux modes. Sur CLI N128 et bridge N2 vérifier les séquences et compteurs. Profil avant/après MTP1 à 124/12 puis pilotes MTP1 et MTP2 text:144:64:0 et code:256:64:0 si utile, plus le mode échantillonné couplé. Si la projection n’est pas rentable quand peu de propositions sont acceptées, relever le coût par bloc selon le nombre de lignes utiles. AR et Qwen4 partagent le maximum vérifié, les enregistrer comme témoins lors de la qualification de la composition.

**N9a contrôle réel initial.** Les 8/8 scénarios N3 enrichis passent avec `TB_NANO_COUPLED_TEST_CHECKPOINT` et Blood release (log local `n9a-score`), y compris les comparaisons par ligne aux scores de la projection seule et aux maxima à chaque profondeur. Les usages à une ligne restent routés vers la projection initiale. Vérification dédiée des bornes et mutations en cours.

**N9a maximum Metal.** 1/1 `TB_NANO_HEAD=1` sur 6 vocabulaires, 3 types de valeurs non finies et des lots 1 à 3, avec égalités dans la même lane et entre lanes, 7 formes et 3 lectures invalides.

**n9a-mut-head.** Rediriger les scores du maximum GPU vers la première ligne déclenche le test Metal attendu, puis 1/1 après restauration (logs locaux n9a-mut-head et -restored).

**n9a-mut-read.** Rediriger le readout vers le premier flux déclenche le test Metal attendu, puis 8/8 après restauration (logs locaux n9a-mut-read et -restored).

**n9a Nano.** Les 148/148 instantanés N49 et la CLI 128 sont conformes à combo0, empreintes dans [nano-parity](data/nano-parity.txt) et [logits](data/logits.txt).

**n9a Qwen4 normal.** Contrôle CLI 523 conforme à combo0.

**n9a nm profil.** Deux sondes M5-00 et comparaison des signatures avec combo0 [données](data/n9a-nm-profile.jsonl).

**N9a audit.** Le profil de 124/12 à six cycles confirme la prise du chemin attendu et les mêmes choix. 261 → 257 soumissions GPU après le premier delta. K3 seule 64,7 → 26,7 ms, nouvelle batch K3 52,9 ms, donc le temps combiné augmente et le GPU passe de 379,6 à 393,1 ms. Il reste seulement 2 ou 3 lignes dans une tuile masquée de 16, avec quatre synchronisations de sous-lots et des accumulateurs inutilisés. N9b est justifié, tester la tuile 2 ou 3 sans masque, avant d’envisager un pilote modèle. Ne pas retenir a seul.

**N9a indices.** CBMC 6.11.0 `verify_nano_scores.sh` contrôle la garde de dispatch et les offsets extraits, l’incrément tout à la borne u32, une suffixe jusqu’à 32 lignes, le curseur d’acceptation et les tailles temporaires de 1 à 3 lignes. 51/51 propriétés et 8/8 témoins. Pas de preuve des flottants ou de Metal.

**N9b.** 8/8 tests N3 incluant les scores K3 sur chaque ligne des tuiles 2 et 3 conformes au mode unitaire. Le chemin partagé est inchangé lorsque la largeur de sortie diffère de 262144.

**N9b.** CLI 128 conforme à combo0, [empreinte](data/logits.txt).

**n9b nm profil.** Deux sondes M5-00 et comparaison des signatures avec combo0 [données](data/n9b-nm-profile.jsonl).

**N9b audit profil.** 124/12 à six cycles, même signature 43b9a69d8bc8042e, 257 soumissions, K3 par lots 52,9 → 24,5 ms. Total K3 64,7 → 51,2 ms face à combo0, GPU 379,6 → 366,3 ms après le premier delta. La tuile complète corrige la régression de N9a. Lancer les pilotes N2.

**n9b n ×1 pilote.** Vérification stricte des paires et données de la comparaison avec combo0 [mesures](data/n9b-pilot-n-mtp1.jsonl).

**n9b n ×2 pilote.** Vérification stricte des paires et données de la comparaison avec combo0 [mesures](data/n9b-pilot-n-mtp2.jsonl).

**N9b pilots.** AB BA, 8/8 paires identiques à combo0, 204/64 et 324/64. MTP1 décodage 17,74 → 18,17 (+2,38 %) et 20,77 → 21,69 (+4,42 %). MTP2 15,87 → 16,18 (+1,96 %) et 23,10 → 24,47 (+5,95 %). Durée totale −1,16 à −2,75 %, préfill entre −0,57 % et +0,33 %. Au pic processus, +0,45 à +0,58 Mio sur MTP2 cohérent avec le tampon agrandi. N30 à rejouer sur le même binaire avec `MLXL3_NEMO_MTP_COUPLED=1 tools/inference/check_acceleration.py --engine ...` pour imposer les refus, le bonus et les mêmes choix AR.

**N9b contrôle couplé et indices.** Les [15 générations N30](data/n9b-coupled.txt) comprennent 5 références AR et 10 essais de MTP glouton et couplé à T=0,55/0,6/0,85 conformes (hache, texte, arrêt et longueur). Le statut `mtp_sampling` a été contrôlé. CBMC étendu à l’indexation et aux dimensions K3 donne 81/81 avec 10/10 témoins.

**N9c et Q2b préenregistrés.** Le gain N9b sur les vérifications gloutonnes concerne seulement la tête K3. En mode couplé, le corps entier emprunte les mêmes tuiles de seize masquées. Établir ce coût en ajoutant exclusivement `MLXL3_NEMO_MTP_COUPLED=1` au lancement du processus isolé (enveloppe shell `exec` des deux artefacts, dont les empreintes sont dans [builds](data/builds.txt)). Ne pas l’hériter pour d’autres mesures. Vérifier 124/12 à T=0,6 en MTP1 avec bench_metal puis étendre l’entrée Mul1 aux largeurs 2 et 3 complètes pour K2…6, y compris Q2b (vérification Qwen4 à profondeur 2). Déplacer les gardes spécialisées de N9b vers l’entrée partagée de Q2a pour éviter les doublons. Contexte 2048, T=0,6 texte 204/64 et code 324/64, pilote AB BA N9b/N9c aux deux profondeurs si utile. N3 incluant les scores, N30, cas de projection MS4, Q2/Q4, vérificateur de tuiles commun, CPU et CBMC. Pour Q2b viser 523/64, 1319/32, MTP2 normal. Lors de la qualification de la composition revalider en particulier les queues de Muse et Qwen4 par MS0 et Q6, et les entrées MTP1 pour surveiller les registres et la compilation. Les embeddings vision ne changent pas, vérifier les formes de leurs projections partagées.

**N9c référence.** Sur [N9b, T=0,6](data/n9b-coupled-1.jsonl) 124/12 à profondeur 1, signature aaa52b985b1bf980, les tuiles K6 et K4 consomment 206,9 et 82,9 ms après le premier delta. 499,3 ms de GPU en sonde légère, ce qui justifie une projection compacte du corps entier.

**N9c tuiles.** MS4 élargi à K2 et aux lots de 3 et 4, 2/2. Vérification Q2 2/2.

**N9c scores Nano.** 8/8 tests N3 incluant les comparaisons des scores de la cible et de l’état selon le point de rejet.

**N9c CLI.** Logits identiques sur 128 jetons de Nano.

**N9c couplé.** [15/15 générations](data/n9c-coupled.txt), compteurs de propositions bit à bit identiques au relevé de N9b, avec les mêmes contrôles AR indépendants.

**N9c mutation.** En omettant la troisième ligne de la tuile 3×3, l’oracle unitaire MS4 élargi échoue puis repasse à 1/1 après restauration.

**N9c indices et profil.** CBMC 2×102/102 (5 puis 7 témoins atteints) sur les tuiles K2 à K6 des deux configurations, bornes étendues à 262144 en sortie dont les deux cas Nano. Vérification des scores 51/51, 8/8. Mutation K2 décelée au premier élément de la ligne manquante (256). [Profil 124/12 à T=0,6](data/n9c-coupled-1.jsonl) de même signature. GPU après le premier delta 499,3 → 355,2 ms, K6 206,9 → 106,7 ms, K4 82,9 → 38,8 ms. K3 témoin 28,6 → 28,5 ms.

**n9c couplé ×1.** Quatre paires conformes à n9b, [données](data/n9c-coupled-pilot-1.jsonl).

## M5-N10 — Amorçage par lots de la tête associée de Nano

**Préenregistré.** Comparer à N9c sur WynnD 2,12. [N25/N30](../2026-12-26/nightshift/EXPERIMENTS.md) vérifient la consommation du générateur et les rejets. N9c donne une nouvelle tuile 2/3 exacte et un readout en série de lignes contiguës, utilisables pour amorcer le cache de la tête. [N9b, profil](data/n9b-coupled-1.jsonl) de 124/12 montre encore une boucle sur chaque token du prompt qui décode l’embedding, trois normes, la projection FC K4, les projections QKV K6 et l’attention, puis écrit K et V. Les sorties de Q et de l’attention sont mortes pendant l’amorçage. Sur le [profil combo0](data/combo0-nm-profile.jsonl) les parties unitaires de K4, K6 fusionnée, readout, normalisation, embeddings et attention représentent environ 38 ms.

**N10a.** Pour les morceaux de préfill et de validation, utiliser les identifiants déjà écrits dans `pf.tokens`, les flux cibles vivants et les tampons libérés par les couches. Garder la réduction SIMT exacte, le décalage d’un token entre cible et entrée, la frontière précédente et le dernier état. Projeter en lots la couche FC puis K/V seuls et utiliser le stockage MQA par lots. Ne pas changer le calcul des propositions. N10b si nécessaire, regrouper aussi les normalisations de paires en conservant l’ordre de la réduction BF16/FP32. N10c éventuel pour écarter un travail dupliqué sur l’ancre si chaque chemin appelle la proposition initiale.

**Contrôles prévus.** Comparer les octets du cache K et V actif et de l’état précédent au calcul séquentiel par `nmt_append` et `read_last`. Cas initiaux et inter-morceaux, dernier morceau de taille 1, largeur de 1 à 32, frontière 2048, rejet des tailles et offsets invalides. Gardes et mutation de l’alignement. Comparer les propositions suivantes, N3, N30, CLI 128. CBMC pour le décalage de paire, les accès et les capacités, oracle Metal pour les valeurs. Profil N9c/N10 sur 124/12 et pilote aux mêmes largeur, contexte, quantification et longueurs (MTP1, MTP2, cas N2). Préserver le chemin de chargement AR et surveiller le pic mémoire.

**n9c couplé ×2.** Quatre paires conformes à n9b, [données](data/n9c-coupled-pilot-2.jsonl).

**N9c verdict Nano.** À T=0,6 MTP1 face à N9b, 16,32 → 20,56 et 17,12 → 21,12 jetons/s (+26,0 et +23,4 %). En MTP2, 15,76 → 19,24 et 19,50 → 23,36 (+22,12 et +19,79 %). 8/8 paires de même signature, préfill dans ±0,35 %, durée totale −8,42 à −12,19 %. Retenir N9c pour Nano. Ne pas en déduire une préférence générale face à AR.

**N9c/Q2b Qwen4 normal.** 2/2 vérifications synthétiques et réelles Q4.

**n9c MTP Qwen4 normal short.** 1/1 avec vérification séquentielle du tronc.

**n9c MTP Qwen4 normal long.** 1/1 avec vérification séquentielle du tronc.

**N9c/Q2b.** Identité de la CLI Qwen4 523 avec combo0, vérifications MTP à toutes les profondeurs avant le pilote MTP2.

**N9c/Q2b.** [Mesures](data/n9c-pilot-mtp2.jsonl) de Qwen4 à profondeur 2 conformes aux signatures de combo0.

**Q2b et N9c décision.** Qwen4 normal, 4/4 paires conformes à combo0, MTP2 +2,31 % (36,04 → 36,87 jetons/s) sur 523/64 et +2,39 % (49,75 → 50,94) sur 1319/32, préfill dans +0,14 %. Retenir le dispatch complet unique 2/3 avant les branches de compilation. Étendre l’indexation Q6 à cette largeur pour la composition finale.

**N10a contrôle physique.** 8/8 `n10a-score` incluant l’oracle séquentiel sur 96 cas, 1 171 456 valeurs FP32 contrôlées bit à bit dont les gardes, six bornes refusées. Aucun changement de la proposition suivante ou de l’état vivant détecté sur les scénarios N3. Le premier `git diff --check` avant l’essai signalait une ligne vide en fin de test Q6, corrigée.

**n10a mutation.** Échec attendu avec la position du cache décalée de 1, puis 8/8 après restauration.

**n10a MQA et CLI.** Les 148/148 instantanés N49 restent identiques à N9a et la CLI 128 à n9c.

**n10a N30.** [15/15 générations](data/n10a-coupled.txt) et compteurs conformes à n9c.

**N10a indices et profil.** 100/100 obligations CBMC, 12/12 témoins incluant la frontière en 2048 et le premier morceau sans paire, sur la garde extraite et un accès arbitraire. [Sonde couplée](data/n10a-coupled-1.jsonl) de même signature que N9c. Avant le premier delta, 7613 → 6438 dispatchs, GPU léger 844,0 → 822,2 ms, K4 unitaire 12,6 ms et QKV groupées unitaires 10,7 ms disparues, surcoût des lots K4 +2,5 ms et K6 +0,4 ms. Les normes restantes ne prennent que 1,0 ms et ne justifient pas un kernel de plus pour N10b. Après le premier delta 355,2 → 359,1 ms dont K4 et K6 par lots en hausse de 4 ms. Examiner la reprise de l’ancre N10c avant la décision.

**N10c audit préalable.** Les deux producteurs `nmt_cycle` et `nmt_coupled_next` sortent si la largeur est nulle. Sinon le premier `nmt_propose` appelle `nmt_append` avec le vrai `mtp.prev`, l’ancre et `m.pos−1`, même si la proposition est EOS. Les appels suivants écrivent à des positions supérieures avec une activation prédite et sont à refaire avec la cible. La vérification exécute `nmt_forward` avec `m.mt_prime=false` et ne touche pas `mtp.keys/values`. Sur N10a, tout rejet immédiat et toute ligne unique consomment une tuile 16 masquée. Tester l’omission de la première paire déjà écrite uniquement à la validation, y compris si le premier brouillon termine, et le dispatch unitaire de `MoeBank.project` quand il ne reste qu’une paire. Invalider artificiellement l’état précédent et précharger la seule première paire, comparer l’intégralité aux données de l’oracle N10a sur tous ses morceaux non initiaux, ajouter la proposition initiale obligatoire au harnais N3 direct. Tester une mutation reculant le curseur. Contrôler à nouveau N30 et les deux pilotes N2 face à N10a, aucun changement de la position ou du tirage.

**n10a n ×1 pilote.** Vérification stricte des paires et données de la comparaison avec n9c [mesures](data/n10a-pilot-n-mtp1.jsonl).

**n10a n ×2 pilote.** Vérification stricte des paires et données de la comparaison avec n9c [mesures](data/n10a-pilot-n-mtp2.jsonl).

**N10a pilotes.** MTP1 face à N9c, +1,42/2,27 % de préfill et +0,14/0,74 % de décodage. MTP2 +1,63/2,42 % et +0,09/0,64 %. 8/8 paires strictes. TTFT 2693 → 2655 et 3182 → 3112 ms à profondeur 1. Pic processus inchangé.

**N10c capture.** 8/8 tests dont 160 cas (1 974 272 valeurs) de vérification du cache et des gardes. Lors des cas avec ancre, l’entrée précédente est délibérément écrasée et seule la paire initiale de l’oracle est valide avant l’appel.

**n10c mutation.** Échec attendu avec l’ancre lue une seconde fois après empoisonnement du précédent état, puis 8/8 après restauration.

**N10c CLI.** Logits identiques aux 128 entrées sur N10a.

**N10c indices.** Vérificateur CBMC révisé 104/104, 14/14 témoins avec une ancre déjà présente ou non. L’hypothèse de production est qu’une ancre déjà écrite a une position de départ non nulle. L’oracle indépendant teste aussi les tailles supérieures à celles de la validation de propositions.

## M5-L3 — Dépaquetage des propositions DFlash2 sur LFM3

**Préenregistré.** F0 combo0 = L1e128 et L2d sur ce chemin. [N39 A et N77](../2026-12-26/nightshift/EXPERIMENTS.md) ont déjà testé la suppression d’un tampon partagé et des variantes de projections cible. [Profil L2d](data/l2d-df-profile.jsonl). Ici, garder le double tampon pour les lots de quatre et l’ordre FP32 original et optimiser le dépaquetage Q4 affine propre à l’assistant de 646 Mio. `compact_pack` construit cette représentation en mémoire au chargement, sans écriture sur le disque. Chaque vecteur de quatre poids utilise des décalages de 0, 4, 8 et 12, un masque et une conversion en FP32, répétés pour les symboles 4 à 7.

**Hypothèses.** L3a, changer seulement la disposition interne d’un mot de huit poids. Enregistrer les codes 0 à 3 dans le demi-octet bas de chaque octet, 4 à 7 dans le haut. Décoder par deux masques scalaires, un seul décalage et conversion de `uchar4` en `float4`. Pas de requantification supplémentaire. L3b, tester une lecture des paramètres d’échelle par une lane sur huit si l’analyse le justifie. L3c, garder le format le plus simple correct et exposer au compilateur un facteur deux de déroulage dans le chargement par blocs. L3d éventuel, réduire le coût des petits lots de maintien du cache par un dispatch mieux adapté à leurs formes. Ne modifier ni le format stocké, ni la largeur, ni le choix du modèle cible.

**Protocole.** Établir d’abord sur la référence un oracle scalaire de poids entiers exactement représentables en FP16 et BF16 par groupes de 64. Tester les queues, les trois largeurs de tuile, les lignes 1 à 8 et au-delà, les offsets, la finitude, les sentinelles et les erreurs. Mutation de permutation, CBMC des placements. Contrôler ensuite les 28 lignes réelles de F0 incluant les sorties, l’état actif de la cible et de l’assistant et la suite après restauration, la vérification séquentielle MCG et la CLI sur 512 entrées. Contrôler les propositions et compteurs sur le bridge. Profil de 512/25 à largeur 3 et pilotes AB BA comparés à combo0, LFM3 v2 EXL3 5 bpw DFlash2 de même version, contexte 2048, texte de 512 et code de 516, 128 sorties. Autres largeurs à la qualification si retenu. Vérifier les chemins réellement utilisés avant d’écarter un candidat.

**N10c bridge N30.** [15/15 générations](data/n10c-coupled.txt) et compteurs conformes à N10a.

**N10c profil.** [124/12 à T=0,6](data/n10c-coupled-1.jsonl) de même signature. Le nombre de dispatchs après le premier delta passe de 11184 à 11134, durée GPU légère 359,05 et 359,06 ms. K6 unitaire des paires restantes 0,1 ms. En attente des résultats gloutons.

**n10c n ×1 pilote.** Vérification stricte des paires et données de la comparaison avec n10a [mesures](data/n10c-pilot-n-mtp1.jsonl).

**n10c n ×2 pilote.** Vérification stricte des paires et données de la comparaison avec n10a [mesures](data/n10c-pilot-n-mtp2.jsonl).

**N10c décision.** 8/8 paires exactes face à N10a. Débit de décodage MTP1 +0,01/−0,12 %, MTP2 +0,40/0,32 %. Pas d’accélération globale établie sur c seul. Le gain structurel de travail est réel (aucun calcul de paire après un refus immédiat), sans allocation supplémentaire. La première paire est systématiquement écrite par les deux appelants de production, et cette précondition est testée pour les deux. Retenu en composition avec N10a.

**L3ref échec et audit.** Le test de la référence échoue ligne 56 sur la sentinelle suivant les sorties (`l3ref-compact.log`). Le premier cas incompatible est 8 sorties et 5 entrées. L’hôte accepte 8 sorties et demande 1 colonne par groupe SIMD. Pour les lots de 5 à 8 le shader impose 2 colonnes, allongeant les lectures et écritures au-delà de la matrice. Les dimensions réelles de `df_dense_load` sont toutes multiples de 16. Ce test n’établit aucun débordement sur le modèle installé. Aucun profil de vitesse lancé. Ne pas répéter le dispatch initial erroné.

**L3g préenregistré avant correction.** Utiliser le chemin masqué à 1 colonne déjà disponible pour les formes non multiples de 16 dans ce cas. Refuser les formes nulles, les décalages et tailles hors des adresses uint avant de multiplier. Renforcer le test hôte aux valeurs extrêmes, comparer les cas synthétiques aux mêmes sorties et sentinelles sur la référence corrigée, puis sur L3a. Ajouter aux contrôles CBMC un cas de groupes arbitraires pour les sorties par multiples de 8 et toutes les entrées de 1 à 16, avec un témoin du cas 5 × 8 et un cas sur plus de huit lignes. Vérifier la référence corrigée sur le modèle par l’oracle F0. Cette correction est indépendante du choix du dépaquetage.

**L3g correction.** 2/2 tests sur la référence corrigée, 66 configurations valides FP16/BF16, 331520 valeurs et sentinelles. Les tailles incorrectes sont refusées avant le dispatch.

**L3g modèle.** Les 28 lignes réelles et tous les octets actifs contrôlés par l’oracle F0 restent conformes à A.

**L3ag oracle.** L3a assemblé sur la correction L3g. 2/2 contrôles complets de la nouvelle disposition. La variante L3a préparée avant la détection du défaut n’a été ni compilée ni exécutée.

**l3ag mutation.** Échec attendu avec inversion des deux demi-octets de chaque octet et réussite 1/1 après restauration.

**l3ag modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l3ag restauration.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l3ag binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l3ag DFlash2.** [512/25](data/l3ag-df-profile.jsonl) de même signature que combo0, comparaison de la référence et des deux sondes.

**L3ag modèle et profil.** 1/1 test des logits et de l’état F0, 1/1 test de restauration et CLI inchangée. Le profil de 512/25 sur 8 blocs donne 25,7 ms de projections compactes contre 26,3 ms sur L2d, avec variation de la vérification cible de 39,7 à 39,4 ms. Les résultats d’un unique profil ne suffisent pas pour conclure à un gain.

**L3ag vérification bornée.** 60/60 obligations CBMC, 8/8 témoins, boucles de 4 déroulées avec borne 5. Dispatch extrait du MSL et des prédicats Blood pour les sorties 32 bits positives par 8, T=1…16, incluant la frontière 5×8. Reconstruction d’un mot de 8 codes arbitraires et adressage des 2 plans. Le décalage d’entrée et les opérations sur flottants restent couverts par tests.

**l3ag DFlash2 ×3.** [Comparaison](data/l3ag-pilot-df3.jsonl) de même signature sur texte et code face à combo0.

**L3ag bilan et L3c avant essai.** 4/4 paires conformes. 124,10 → 123,44 jetons/s sur texte (−0,53 %) et 194,18 → 194,63 sur code (+0,23 %). Le trafic reste identique et toutes les lanes d’un groupe de huit voisins lisent le même facteur. L3b ajouterait une diffusion à une lecture déjà contiguë sur quatre facteurs par SIMD, sans nouvelle localité. Pas d’essai L3b. Pour L3c privilégier le format d’origine avec L3g et la boucle doublement tamponnée. Ajouter une empreinte sur les flottants non entiers pour détecter les réassociations de l’accumulation et comparer L3g, L3ag et L3c. L3d sur les groupes de 16 entrées seulement, 8×2 complets au lieu de 8×1 partiels pour les sorties par 16. L’amorçage de `Draft.append` travaille par 16. Vérifier également l’assistant à largeur 15.

**l3g flottants.** 410880 résultats FP32 finis sur 66 configurations de 256×8 à 10240×512, empreintes conformes à L3g, [référence](data/compact-reference.txt).

**l3ag flottants.** 410880 résultats FP32 finis sur 66 configurations de 256×8 à 10240×512, empreintes conformes à L3g, [référence](data/compact-reference.txt).

**l3c flottants.** 410880 résultats FP32 finis sur 66 configurations de 256×8 à 10240×512, empreintes conformes à L3g, [référence](data/compact-reference.txt).

**l3c modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l3c restauration.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l3c binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l3c DFlash2.** [512/25](data/l3c-df-profile.jsonl) de même signature que combo0, comparaison de la référence et des deux sondes.

**L3c profil.** 2/2 tests de disposition, empreintes des flottants identiques et parité réelle F0 avant la mesure. Sur 512/25 les projections passent de 26,3 à 26,4 ms pour un GPU léger de 126,6 à 126,2 ms, soit une variation minime. Le déroulage ne change pas le nombre de barrières entre blocs. Contrôle apparié avant décision.

**l3c DFlash2 ×3.** [Comparaison](data/l3c-pilot-df3.jsonl) de même signature sur texte et code face à combo0.

**l3d flottants.** 410880 résultats FP32 finis sur 66 configurations de 256×8 à 10240×512, empreintes conformes à L3g, [référence](data/compact-reference.txt).

**l3d modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l3d restauration.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l3d binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l3d DFlash2.** [512/25](data/l3d-df-profile.jsonl) de même signature que combo0, comparaison de la référence et des deux sondes.

**L3c et L3d audit.** L3c 4/4 paires identiques, décodage −0,15/−1,00 %, préfill −0,01/−0,36 %. Pas d’indice d’une réduction des chargements ou des synchronisations. L3d, CBMC 26/26, 5/5 témoins du choix des tuiles dont T=16. GPU de début de requête à 512, 194,9 → 195,8 ms, projections du brouillon 9,3 → 10,1 ms. Les lots de 16 sont effectivement demandés par l’ajout au cache, avec deux groupes de huit. L’augmentation de la pression registres est plausible car le nombre d’accumulateurs est doublé à B=8. Vérifier également l’impact sur les propositions de largeur 15.

**l3d DFlash2 ×3.** [Comparaison](data/l3d-pilot-df3.jsonl) de même signature sur texte et code face à combo0.

**l3d DFlash2 ×15.** [Comparaison](data/l3d-pilot-df15.jsonl) de même signature sur texte et code face à combo0.

**L3d verdict.** 8/8 paires strictes. DFlash2 ×3 en décodage +0,65 % texte et −1,11 % code, indécis. ×15 passe de 69,98 à 73,44 (+4,95 %) et de 122,13 à 128,02 (+4,82 %), durée totale −4,30 % et −3,84 %. Préfill entre −0,09 % et +0,52 % selon largeur et entrée. Retenir la spécialisation de 16 et la correction L3g avec le format d’origine. 15 reste ici plus lent que 3. L3ag et L3c corrects sans bénéfice mesurable sur la voie usuelle, prototypes conservés à part.

## M5-L4 — Vérification coalescée de petits lots MCG

**Préenregistré.** Comparer à combo0, sans superposer L3d. [N39 B](../2026-12-26/nightshift/EXPERIMENTS.md) se limite à l’accumulateur du noyau `verify_projection`. L2d a amélioré le gros de cette projection en exposant deux étapes de K. Les matrices MCG de sortie inférieure à 6144 suivent `qmm_impl` avec réduction des 32 lanes, qui ne se prête pas au remplacement direct par `verify_projection`. À largeur 3 [environ 18 % du profil](data/l2d-df-profile.jsonl) dans qmm4c. À largeur 2, passage à qmm4p2 et à 4…6, qmm8 hors des cas traités par la voie coalescée. Les largeurs 7…15 traversent aussi des groupes de 7 ou leurs restes. La voie par défaut de l’application est ×3. Les évaluations de Muse MS4/MS5 donnent une raison nouvelle de vérifier les tuiles entières plutôt que le bourrage des lots au-delà des quatre premières lignes.

**L4-0** profiler combo0 en 512/25 aux largeurs 2 et 6, même signature en diagnostic et release. **L4a** pour MCG uniquement, router les lots de 3, 5, 6, 7 vers la voie coalescée existante en gardant la réduction simd_sum sur 32, initialement pour les dimensions de sortie au moins 1024. **L4b** spécialiser les lots 2, 3 et 7 sans gardes et les dimensions de 512. **L4c** tester le déroulage de 2 aussi dans `qmm_coal_fast` pour R=4, MCG, en surveillant l’empreinte sur le chemin partagé. **L4d** si bénéfice plausible, spécialiser `verify_rows` pour 2, 3 ou 7 lignes entières en maintenant la même réduction et le même ordre de K de L2d.

**Protocole.** Tester d’abord 1 à 7 lignes en lots de chaque taille sur K4…8, sorties 512 et 1024, contre les projections unitaires indépendantes, vérifier les sentinelles. Modèle réel v2 5 bpw, DFlash2, contrôles F0 et 33 lignes de restauration L2d, CLI 512/0. Contre-exemple artificiel et contrôle des accès ou de la sélection des tuiles sur les chemins retenus. Profil de 512/25 et séries strictes en contexte 2048 texte 512 + code 516/128 sorties (AB BA) sur les largeurs touchées. Surveiller les cas témoins, puis contrôler toutes les largeurs et T>0 sur la composition finale.

**combo0 ×2 L4.** [Profil 512/25](data/combo0-w2-profile.jsonl) de même signature sur les deux sondes et la référence combo0.

**combo0 ×6 L4.** [Profil 512/25](data/combo0-w6-profile.jsonl) de même signature sur les deux sondes et la référence combo0.

**L4-0 constats.** Largeur 2, 34,6 ms dans qmm4p2 et 58,1 dans verify_projection. Largeur 6, 45,0 ms dans qmm8 et 69,8 dans verify_projection, avec 3,1 ms dans qmm4c sur la fin du budget. Les deux tailles méritent un contrôle réel.

**l4ref MCG.** 1/1 test des deux réductions face aux chemins unitaires signés K4 à K8. 215040 sorties régulières supplémentaires pour les lots de 1 à 7 et les largeurs de sortie 512 et 1024.

**l4a MCG.** 1/1 test des deux réductions face aux chemins unitaires signés K4 à K8. 215040 sorties régulières supplémentaires pour les lots de 1 à 7 et les largeurs de sortie 512 et 1024.

**l4a modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l4a restauration.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l4a binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l4a ×2 L4.** [Profil 512/25](data/l4a-w2-profile.jsonl) de même signature sur les deux sondes et la référence combo0.

**l4a ×6 L4.** [Profil 512/25](data/l4a-w6-profile.jsonl) de même signature sur les deux sondes et la référence combo0.

**L4a profil.** 512/25, ×2 34,6 ms en qmm4p2 → 33,5 ms en qmm4c, GPU 163,4 → 162,4 ms. ×6 45,0 ms en qmm8 → 40,9 ms en qmm8c et 2,9 ms résiduelles en qmm8, GPU 190,5 → 189,1 ms. Les matrices de 512 colonnes et les gardes partielles restent à mesurer dans L4b.

**l4b MCG.** 1/1 test des deux réductions face aux chemins unitaires signés K4 à K8. 215040 sorties régulières supplémentaires pour les lots de 1 à 7 et les largeurs de sortie 512 et 1024.

**l4b modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l4b restauration.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l4b binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l4b ×2 L4.** [Profil 512/25](data/l4b-w2-profile.jsonl) de même signature sur les deux sondes et la référence combo0.

**l4b ×6 L4.** [Profil 512/25](data/l4b-w6-profile.jsonl) de même signature sur les deux sondes et la référence combo0.

**L4b profil.** 512/25 ×2, qmm4c à 32,1 ms contre 34,6 + 2,8 ms par qmm4p2 et qmm4. ×6, qmm8c 31,0 contre 45,0 ms en qmm8. Durée GPU légère 190,5 → 175,7 ms. La tuile complète réduit le travail, avec verify_projection stable à 69,7 ms. Pilotes ×2 ×6, contrôle de ×3 sur la composition.

**l4b DFlash2 ×2.** [Comparaison](data/l4b-pilot-df2.jsonl) de même signature sur texte et code face à combo0.

**l4b DFlash2 ×6.** [Comparaison](data/l4b-pilot-df6.jsonl) de même signature sur texte et code face à combo0.

**l4d MCG.** 1/1 test des deux réductions face aux chemins unitaires signés K4 à K8. 215040 sorties régulières supplémentaires pour les lots de 1 à 7 et les largeurs de sortie 512 et 1024.

**l4d modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l4d restauration.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l4d binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l4d ×2 L4.** [Profil 512/25](data/l4d-w2-profile.jsonl) de même signature sur les deux sondes et la référence combo0.

**l4d ×6 L4.** [Profil 512/25](data/l4d-w6-profile.jsonl) de même signature sur les deux sondes et la référence combo0.

**L4b et L4d.** L4b, 8/8 paires strictes. Décodage ×2 109,16 → 112,84 et 145,42 → 150,49 (+3,36 et +3,48 %). ×6 78,22 → 85,96 et 155,83 → 170,74 (+9,89 et +9,57 %). Durée totale −2,70 à −8,04 %. L4d seul, profils 512/25, verify_projection ×2 58,1 → 48,3 ms et ×6 69,8 → 52,7 ms, sans effet notable sur qmm4p2 et qmm8. Vérifier les adresses et la composition.

**L4b indices.** CBMC 80/80, 6/6 témoins, ordonnancement des tuiles de 2 à 7, K4…8, sorties 512/1024/2048, entrées alignées 128 à 8192. Les fonctions de sélection, adresses et partiels viennent du programme Blood/MSL.

**l4c MCG.** 1/1 test des deux réductions face aux chemins unitaires signés K4 à K8. 215040 sorties régulières supplémentaires pour les lots de 1 à 7 et les largeurs de sortie 512 et 1024.

**l4c modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l4c restauration.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l4c binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**L4c.** Comparaison de signature avec combo0 [profil](data/l4c-df-profile.jsonl).

**l4c DFlash2 ×3.** [Comparaison](data/l4c-pilot-df3.jsonl) de même signature sur texte et code face à combo0.

**L4c bilan et L4e préenregistré.** L4c sélectionne R=4 pour 4 entrées, 23,85 ms de qmm4c sur le profil et sur 4 paires conformes −0,80/+0,51 % en décodage. Aucun gain stable, la boucle parallèle parcourt déjà 8 résidus par matrice et la directive touche aussi les instanciations partagées. Ne pas importer. L4e, combiner L4b et L4d et appliquer le même passage sans masque aux 5 et 6 entrées restantes. La garde de `project_batch_impl` garantit 2…7, même sur une fin de budget. Retirer le pipeline qmm4p2 devenu inutilisé pour éviter son coût de compilation. Étendre l’oracle MCG de L4-0, contrôler les 6 spécialisations et les chemins ordinaires par CBMC avec mutation d’un lot, les logits de F0 et la restauration puis les largeurs 1/2/3/4/5/6 avec les mêmes paires. Pour la largeur 3 tenir compte des contrôles inchangés. Sur la composition revalider aussi Muse qui partage le point d’entrée qmm8c.

**l4d DFlash2 ×2.** [Comparaison](data/l4d-pilot-df2.jsonl) de même signature sur texte et code face à combo0.

**l4d DFlash2 ×6.** [Comparaison](data/l4d-pilot-df6.jsonl) de même signature sur texte et code face à combo0.

**L4d pilotes.** 8/8 paires strictes à largeur 2 puis 6, décodage +6,16/+5,76 % et +12,27/+12,11 %. En ×6 sur texte 78,28 → 87,89 et code 155,74 → 174,60 jetons/s. Préfill entre −0,19 et +0,09 %.

**l4e MCG.** 1/1 test des deux réductions face aux chemins unitaires signés K4 à K8. 215040 sorties régulières supplémentaires pour les lots de 1 à 7 et les largeurs de sortie 512 et 1024.

**L4e.** CBMC 80/80, 6/6 témoins du chemin régulier, 13/13 et 8/8 du chemin ordonné où le sélecteur extrait impose R=T pour chaque lot de 2 à 7. Le test doit détecter une ligne manquante indépendamment de la réutilisation récente des temporaires. Ajouter le remplissage NaN avant les mutations.

**L4e mutations.** Empoisonner le temporaire de sortie avant chaque bloc. Les mutations indépendantes de la sélection passant de 7 à 6 dans qmm et de 5 à 4 dans le vérificateur ont toutes deux été détectées, puis 1/1 après restauration.

**l4e modèle.** Les 28 lignes des logits et les 304756736 octets actifs contrôlés via les empreintes des éléments finis correspondent à A.

**l4e restauration.** 1/1 sur les 33 lignes de l’oracle DFlash2, mêmes conditions que L1a.

**l4e binaire.** Compilation release et sonde effectuées, empreintes dans builds.txt. Même CLI 512/0 que A, 128000 logits finis.

**l4e ×2 L4.** [Profil 512/25](data/l4e-w2-profile.jsonl) de même signature sur les deux sondes et la référence combo0.

**l4e ×6 L4.** [Profil 512/25](data/l4e-w6-profile.jsonl) de même signature sur les deux sondes et la référence combo0.

**l4e DFlash2 ×1.** [Comparaison](data/l4e-pilot-df1.jsonl) de même signature sur texte et code face à combo0.

**l4e DFlash2 ×2.** [Comparaison](data/l4e-pilot-df2.jsonl) de même signature sur texte et code face à combo0.

**l4e DFlash2 ×3.** [Comparaison](data/l4e-pilot-df3.jsonl) de même signature sur texte et code face à combo0.

**l4e DFlash2 ×4.** [Comparaison](data/l4e-pilot-df4.jsonl) de même signature sur texte et code face à combo0.

**l4e DFlash2 ×5.** [Comparaison](data/l4e-pilot-df5.jsonl) de même signature sur texte et code face à combo0.

**l4e DFlash2 ×6.** [Comparaison](data/l4e-pilot-df6.jsonl) de même signature sur texte et code face à combo0.

**M5-L4 décision.** L4e conservé localement sur la base de L4b + L4d avec prise en charge complète des deux familles pour tous les blocs 2–7. Sur 24 paires strictes contre combo0, débit de génération texte/code ×1 +3,16/+3,71 %, ×2 +9,68/+9,89 %, ×3 −0,23/+0,48 %, ×4 +29,28/+29,62 %, ×5 +27,75/+27,94 %, ×6 +25,95/+26,20 %. Ainsi ×4 code 166,32 → 215,59 t/s et 974 → 799 ms au total. Préfill et pic de mémoire stables. La largeur 3 exploitait déjà la tuile 4 complète, elle reste la plus rapide sur ce texte et ne change pas par défaut. L4c reste dans le prototype isolé. Après import, seules deux précisions de commentaires et l’inscription aux preuves diffèrent de L4e. Vérification finale en composition prévue. Aucun cumul arithmétique avec L3 ou L2.

## M5-MS6 — Scores Muse sur place, lecture avec pas entre lignes

**Préenregistré à 09 h 02 CET.** MS2, MS4 et MS5 ont obtenu la parité stricte mais portent le temporaire de projection de 16×202112×2 à 16×202112×4 octets pour repaquer des rangées de 202048 scores. Aucun essai de rangée avec pas explicite trouvé pour Muse dans les fiches. Le code confirme que le classifieur a déjà une origine de rangée et une longueur distinctes et que les logits bruts ne servent plus après le plafonnement. Hypothèse MS6a, le plafonnement sur place puis la lecture avec le pas physique de 202112 économiseraient 6,17 Mio réservés même en greedy, sans divergence. Les projections gardent le temporaire FP16 original. Pas de changement du top-k ni des pénalités.

- Référence pour Muse échantillonné : MS5a, poids et réglages MS2a, MS3 et MS5a. Pour TopK : API dense du commit initial et LFM3. Copie isolée de l’état local incluant L4e, sous .bench/source/ms6a. Résultats bruts dans data/, logs .bench/log. Même M5 sur secteur. Lire aussi les contrôles de la campagne M3.
- Tester d’abord TopK Metal, oracle CPU sur rangées espacées 1..16 avec remplissage non fini exclu, dernières valeurs et erreurs de bornes/longueur. Mutation de pas, test restauré, puis tests existants de sampling_metal. Adapter le contrôle CBMC de verify_muse_votes.sh pour la lecture et l’écriture identiques, les adresses et la dernière rangée utile, vérifier la borne générale du pas. Protocole MS2 complet, 260 rangées, KL et bits contre MS1a et AR, six séries incluant EOS et pénalités, CLI 523. Vérifier les signatures LFM3 dans la composition finale, car encode_row y reste dense. Si conforme, mesurer l’allocation selon M3 et une passe inversée bridge réelle DF7 MS5a / MS6a, texte 340 et code 659, T=0,7/1, 64 sorties. N’attribuer ni gain de débit ni baisse de RSS au seul calcul de taille. Le bloc mémoire sera retenu si la correction est acquise, le coût d’implémentation limité et aucune régression reproductible ne se dégage.

**MS6a interrompu après le composant.** 1/1 test direct de 16 lignes avec remplissage NaN exclu et six rejets de paramètres dans la copie isolée (`.bench/log/ms6a-unit.log`). Audit avant lancement de l’assistant : le vérificateur de MS1a invoque aussi MoeProjectionBatch.project_batch. Sa sortie intermédiaire de 16×202112 est déjà FP32 avant le plafonnement. Le contrôle de capacité réel de moe_batch_validate refuserait la réduction pour les lots de plus de huit lignes. Diminuer tmp_out pour le seul rangement serait donc incorrect. Alias FP32 de deux arguments du même kernel contraire à son contrat. Le pas supplémentaire n’apporte aucune économie dans ces conditions. Pas d’intégration de MS6a ou de changement dans TopK, pas de test modèle ni de vitesse, pas de revendication de preuve sur ce composant abandonné.

**M5-MS6b préenregistré après audit.** Nouvelle hypothèse sur le même budget : supprimer plutôt tmp_in, 128×33280×2 octets, en réemployant le tampon logits 16×202112×4 dans les projections du draft. Examen direct de MuseQmm.project_impl : projection entrante, produit puis transformation sortante sont trois dispatchs à barrières. La lecture de tmp_in est terminée avant toute écriture de y, y compris pour le lm_head. Les captures n’ont aucun lecteur de logits durant draft.append. Garder les sorties FP32 indépendantes de la projection exacte et le code TopK inchangé. Contrôle de non alias simultané, taille et synchronisations, tests du vrai QMM pour le même buffer entre phases incluant le cas fc et la tête, altération de la capacité, contrôle CBMC de la taille et de la sélection, puis mêmes oracles de modèle, d’allocation et de débit que MS6a contre MS5a, en mesurant la charge de l’assistant séparément de la cible.

**MS6b composants.** 17/17 sur puce (ms6b-components.log). Y compris 128 rangées de 33280 colonnes, comparaison explicite après réutilisation de l’entrée de projection lors des deux ordres de réduction sur 15×202112 sorties et gardes.

**MS6b accès.** Contrôle structurel de l’ordre des trois dispatchs et barrières du QMM puis CBMC 13/13 + 93/93, 9/9 + 4/4 témoins, mutant d’indice réfuté. Couvre le dernier octet de la plus grande entrée et toutes les positions dans 128×33280 demi-flottants. Pas de preuve de la sémantique concurrente Metal.

**MS6b mutation.** Résultat 0/1 attendu, message « assert failed » ligne 60 sous interpréteur, filtre initial cherchant « assertion_failed » interrompu après le constat. Lecture manuelle du diagnostic, reprise uniquement du rétablissement.

**MS6b capacité.** Réduction simulée du tampon de 4 à 2 octets par score, assertion attendue sur les grandes entrées fc, puis 1/1 avec toutes les tailles de 1 à 128, troncatures de chaque autre paramètre conservées.

**ms6b-r0 physique.** Quatre cas de 65 positions et préfixes, calcul de divergences sur les tableaux complets.

**MS6b KL.** [260 lignes](data/ms6b-r0-kl.jsonl), 52 532 480 valeurs FP32 vérifiées bit à bit contre AR et MS1a, KL nulle dans les deux sens à 0,7 et 1. Contrôle avant mise à jour des caches de l’assistant.

**MS6b tirages.** 1/1, six séries exactes contre AR, continuation et KV. Mesure d’allocation à l’attachement et binaire release ensuite.

## M5-N11 — Coût du MTP Nano échantillonné désormais optimisé

**Préenregistré à 09 h 07 CET.** [N25/N30](../2026-12-26/nightshift/EXPERIMENTS.md) avaient conservé l’échantillonnage sous double opt-in, sans mesure du débit. N2, N3, N9 et N10 ont changé les coûts respectifs de la restauration et de la vérification. Examiner la suppression du second opt-in technique pour du texte échantillonné quand l’utilisateur a demandé MTP, en conservant l’interrupteur général éteint par défaut et la possibilité de demander explicitement le comportement greedy seul avec MLXL3_NEMO_MTP_COUPLED=0. N11a, avant toute modification : même binaire local N10c dont les états, N30 et l’oracle N49 sont conformes. Comparer les signatures et débits de la série AR, MTP1, MTP2, /bin/sh d’activation de N9c, six lancements ABC CBA, chauffe, Mistral 5 Nano QAD, AC, contexte 2048, température 0,6, 64 sorties ou EOS, graine 42, budget inchangé. Exercices distincts avec bench_trellis count:0, story:0, python:0 et code:256, vue du débit dépendant du taux d’acceptation. Lire préfill, débit, durée et pression. Un débit moindre quand le taux d’acceptation baisse interdit une activation générale. Vérifier l’option en conditions réelles et le mode de contexte long avant tout changement proposé. Aucune modification du réglage par défaut de chargement MTP ou de profondeur. Si inutile ou incorrect, conserver le double opt-in.

**MS6b CLI.** 523 entrées, 202048 scores finis identiques, SHA dans [builds](data/builds.txt) et [logits](data/logits.txt).

**MS6b mesure.** [Octets Metal juste avant/après attach, largeur 15, plafond 1048576](data/ms6b-alloc.txt), même appareil et protocole dev.current_allocated_size, binaire du test distinct de la release. Vérification du débit et du pic processus sur DF7 en cours.

**MS6b allocation constatée.** 1 493 843 968 → 1 485 324 288 octets supplémentaires en attachant le draft. Charge cible identique avant l’appel à 10 646 126 592 octets. L’écart mesuré de 8 519 680 octets correspond exactement à 8,125 Mio. Ce chiffre est spécifique à l’allocateur Metal.

**M5-N11b, préenregistrement à 09 h 08.** Le Desktop démarre souvent à une capacité supérieure à 2048. Le vérificateur de N30 n’exerçait qu’une capacité de 2048. Contrôle numérique sur une copie de N10c, Mistral 5 Nano QAD avec 8192, DSA activée même sur le court préfixe. Réutiliser la vérification N3 après chaque refus et bonus, y compris les pénalités, sur le même état que l’AR, les logits de la continuation et les 24 plans DSA lus via l’oracle N6. Les contrôles MQA/GDP restent inclus. Mutation d’une ligne DSA, rétablissement. Comparer les 15 réponses du bridge de N30, capacité 8192 sans autre modification, puis décider de la suite de N11. Un protocole nouveau, aucune mesure de vitesse dans ce contrôle.

**MS6b contrôle du débit.** [Quatre paires conformes](data/ms6b-w7.jsonl), lecture des écarts et décision.

**MS6b décision.** Variante intégrée au code local. Le pic processus médian sur les deux charges de 64 sorties est passé de 11712,42 à 11704,38 Mio, compatible avec les −8,125 Mio d’allocations Metal déterminés indépendamment. Débit de génération texte 27,72 → 28,48 et code 27,46 → 28,05 t/s, préfill +0,52/−0,40 %. Pas d’attribution du débit sur deux répétitions. La capacité FP32 de tmp_out nécessaire au chemin exact est préservée et TopK est inchangé.

**N11a comparaison de modes.** [ABC CBA avec deux profondeurs](data/n11a-pilot.jsonl), sorties strictement identiques vérifiées par bench_pairs avant lecture des écarts. Transitions de refus et logits contrôlés selon N10c.

**N11a résultats.** 16/16 comparaisons strictes. AR, MTP1, MTP2 en t/s sur le comptage 23,81 → 25,15 → 29,91, la nouvelle en français 22,53 → 15,95 → 13,36, l’implémentation Python 22,33 → 18,95 → 17,15 et le code 22,36 → 21,16 → 23,62. Sur ces cas le temps par bloc estimé avec les 63 intervalles et les compteurs est de 80–87 ms en profondeur 1 et 98–110 ms en profondeur 2, l’AR demande 42–45 ms par jeton. L’assistant est utilisé réellement. Sur la nouvelle il n’apporte que 14 jetons pour 48 blocs à profondeur 2, contre 42 pour 21 sur le comptage. Pas de généralisation du MTP.

**N11b, capacité 8192.** 8/8, contrôle du tenseur DSA actif et empreintes des états vivants identiques pour chaque restauration.

**N11b témoin négatif.** 7/8 dont un échec attendu « Nano state mismatch, depth 1 reject 0 », le runner ne réimprime pas le champ interne de metal.Error attendu par le filtre. Vérification du marqueur réel, reprise du rétablissement.

**N11b, mutation.** Mise à zéro du premier plan KV DSA de la couche 3 détectée par la comparaison des états vivants, restauration du même candidat et 8/8.

**M5-N11c, préenregistrement à 09 h 11.** À partir de N11a et du contrôle étendu N11b, proposer une fenêtre d’observation limitée à quatre blocs avant de désactiver la spéculation pour le reste du tour si elle ne rend pas au moins trois quarts de ses places (0,75 jeton utile par bloc à profondeur 1, 1,50 à profondeur 2). Seuil unique approchant les coûts mesurés. Au-delà des quatre premiers blocs, réévaluer sur le cumul du tour à chaque fermeture de fenêtre. La condition ne dépend ni du temps ni du contenu du prompt. Elle ne s’applique qu’au tirage couplé exact, avec un préfixe commis et sans rejet en attente, en réemployant la voie step_into de fin de contexte. Les compteurs remis à zéro à reset restent stables tant qu’aucun nouveau bloc n’est proposé. L’option MTP reste désactivée initialement, et MLXL3_NEMO_MTP_COUPLED=0 ou une valeur invalide conservent le repli glouton seul. En l’absence de variable ou avec 1, le mode MTP demandé explicitement par l’application ou la ligne de commande inclut l’échantillonnage texte admissible.

- Variante isolée de N10c incluant les tests N11b. Vérifier la condition de seuil en Blood et CBMC, frontières du budget, égalité comprise, variables, remise à zéro, mutation et bascule réelle après une divergence. Reprendre N3 en 2048 et 8192, comparer les logits continus et l’état avec DSA, N30 sur le bridge avec variable absente puis opt-out. Refaire la même matrice que N11a à température 0,6 contre N10c fixe pour les profondeurs 1 et 2, en conservant la sortie AR de N11a et les mêmes charges. Mesurer l’activation réelle et la dégradation résiduelle en plus du gain face au mode forcé. Évaluer le comportement avant d’intégrer. Si retenu, conditionner le texte de réglage Desktop sur le champ ready existant et tester également un bridge ancien.

**N11b, bridge.** [15/15 générations conformes](data/n10c-n11b-long.txt), même graine et longueur qu’en N10c sauf capacité 8192. Vérification des identifiants, arrêt, compte et texte. L’activation de la DSA à elle seule n’invalide donc pas les chemins testés.

**N11c seuil.** L’exclusion de l’égalité à 75 % provoque bien un échec, restauration du candidat.

**N11c court.** 9/9 avec checkpoint 2048 dont la reprise par le premier pas séquentiel derrière chaque position, états et scores contre l’AR et cas de frontière de la condition.

**N11c long.** 9/9 à capacité 8192 dont les plans DSA et la reprise de chaque rejet/bonus.

**N11c CLI.** Logits du préfill 128 identiques à N10a et A. Voir builds.txt et logits.txt.

**N11c calcul du seuil.** CBMC 115/115, 18/18 témoins, dont 4 sur la décision extraite de nmt_keep_sampling. Domaine complet u64 pour les trois valeurs, vérification des rejets hors bornes et du seuil arrondi sans débordement, dépendance au chemin de réinitialisation vérifiée à la source. Ni temps ni probabilité de tirage modélisés.

**n11c n11c-auto.** [15/15 générations conformes](data/n11c-auto.txt) sans variable, MTP actif aux profondeurs demandées, même tirage et sorties comparées à l’AR.

**n11c n11c-off.** [15/15 générations conformes](data/n11c-off.txt) avec MLXL3_NEMO_MTP_COUPLED=0, aucun bloc en tirage, repli nano_greedy_only confirmé.

**M5-N11d, préenregistrement à 09 h 15.** MPP est toujours actif lors de la vérification greedy de N10c. Or N11c montre que la rampe de retour AR est exacte pour l’ordre SIMT du tirage couplé et que le débit en MTP2 échantillonné sur le comptage dépasse 29 t/s contre 23,8 sans MTP. Nouvelle hypothèse : rendre le vérificateur de N11c commun au mode greedy et au mode échantillonné en conservant la projection groupée des scores N9c. Ainsi, chaque bloc traité par le mode glouton est comparé aux pas séquentiels AR, ce qui doit aussi permettre l’arrêt de la spéculation après quatre blocs de faible acceptation. Conserver le chemin accéléré du préfill et la sélection greedy GPU.

- N11d à partir de N11c. Avant toute mesure, comparer les logits de toutes les lignes et continuation, l’état GDP/MQA/DSA et les vraies propositions suivantes au pas unitaire, y compris les flux cachés pour l’oracle du cache de la tête. Essayer de réfuter le contrôle avec l’ancien chemin MPP, sans présupposer de divergence numérique. Test explicite de la reprise à la frontière sur le modèle. N11b en 2048 et 8192, CBMC et comparaison CLI. 15 réponses du bridge par option active, exercice de l’expiration au seuil et vérification des ID. Si conforme, mesurer face à AR et au MTP initial N10c sur texte:144 et code:256 T0 de N9/N10, 64 sorties et comptage/texte français nouveaux. Mêmes conditions avec deux tours inversés. Évaluer toute régression sur les cas d’acceptation forte avec le chemin réellement exécuté. Si non probant, conserver N11c seulement pour le tirage. Aucune perte de qualité visée.

**n11c MTP2.** [Comparaison des modes](data/n11c-adaptive-2.jsonl), deux paires, quatre cas strictement identiques à N10c à cette profondeur.

**N11c premier constat, profondeur 2.** [Huit comparaisons](data/n11c-adaptive-2.jsonl), mêmes signatures. Le retour en décodage classique porte la nouvelle de 13,33 à 21,55 t/s (+61,71 %) et Python de 17,16 à 21,77 (+26,84 %), contre 22,53 et 22,33 sur l’AR du précédent N11a. Coût résiduel des quatre premiers blocs sur 64 tokens. Pas de baisse perçue sur les cas favorables : 29,81 → 29,90 sur comptage, 23,63 → 23,75 sur code.

## M5-B2 — Préparation des sources jetables du moteur

**Préenregistré à 09 h 17.** Après [N65](../2026-12-26/nightshift/EXPERIMENTS.md) et B0, le cache d’émission est déjà actif, le répertoire BLOOD_DB par travail est volontairement isolé. Le problème N1a a touché le nettoyage d’un emplacement temporaire et les dates héritées de ses fichiers. B2a : comparer _stage_package puis un build réel du même moteur sans cache supplémentaire, mêmes poids de source, tests et verrous. Remplacer la copie complète des métadonnées des seuls fichiers Blood par la copie du contenu déjà utilisée lors des overlays, éviter les mkdir pour les parents existants, filtrer les extensions avant de lire les métadonnées. Préserver les modes utiles du shim natif, les sources homonymes, refus de liens et les règles de flattening. Ne pas supprimer de tests ou de paquets.

- Mesurer d’abord le profil sur l’entrée build_lfm3.stage_workspace utilisée en production, sur la copie MS6b, Blood 0.0.24, mêmes dépôts épinglés. Hypothèse de coût des métadonnées, pas de réutilisation d’un ancien dossier. Tests de fichiers anciens et droits, collisions et fichiers spéciaux. Contrôler que les deux arbres de sortie ont les mêmes chemins et octets ainsi que les mêmes permissions des shims. Muter le comportement de date et vérifier l’oracle. Si confirmé et utile, mesures chronométrées 8 paires AB/BA sur dossiers neufs, puis deux paires du build avec chauffe. En cas d’écart dérivant ne pas tirer de conclusion globale. Vérification des scénarios de tests dans la suite finale. Aucun essai lourd parallèle aux mesures GPU.

**n11c MTP1.** [Comparaison des modes](data/n11c-adaptive-1.jsonl), deux paires, quatre cas strictement identiques à N10c à cette profondeur.

**N11c décision.** Sur les huit comparaisons restantes à profondeur 1, nouvelle 15,91 → 22,03 (+38,52 %), Python 18,84 → 21,66 (+14,95 %), code 21,13 → 21,24, temps total de la nouvelle 4,60 → 3,50 s. Les taux réduits ne se corrigent pas par une validation moins stricte. 16/16 comparaisons au MTP fixe identiques. Garder la bascule avec l’option MTP seulement sur demande, en indiquant que les requêtes courtes et les textes peu prévisibles peuvent rester moins rapides que sans assistant. Extension au glouton à décider après N11d.

**N11d vérification du contrôle.** Le contrôle porte maintenant sur les deux appels à nmt_keep_speculating, la sélection SIMT pour le bloc et les deux sorties de restauration de la configuration de préfill. Les propriétés CBMC du calcul du seuil et des autres indices sont celles de N11c.

**N11d court.** 9/9. Les préfixes recalculés ligne par ligne, les états, la proposition et la reprise avec step_argmax coïncident bit à bit au niveau des scores et des octets observés.

**B2 profil.** [cProfile](data/b2-profile.txt) 245 fichiers et 90 ms instrumentés, 83 ms dans _stage_package, 65 ms dans les 238 appels copy2, 46 ms dans la primitive _fcopyfile sur 252 copies et 6 ms dans copystat. La préparation est une petite part des 3–5 s de build. B2a évaluera donc pour .blood la copie bornée via shutil.copyfileobj sur fichiers réguliers, sans écrasement des permissions ou dates source, en gardant copy2 pour les fichiers du shim. Pas d’ajout de cache. Comparaison exacte des arbres et validation de la date, de la modification indépendante et de la capacité à réécrire les manifestes privés.

**N11d long.** 9/9 dont le chemin DSA à capacité 8192.

**N11d ancien vérificateur de blocs.** Rétablir MPP pour la seule passe de vérification échoue 8/9 avec propagation metal.Error au lieu d’un diagnostic spécifique. Répéter uniquement ce témoin avec impression du message d’erreur et parcours glouton placé en tête afin de distinguer erreur de forme, de cache ou de scores dans l’ancienne implémentation.

**N11d ancien vérificateur, diagnostic.** L’ancienne réduction MPP de la vérification greedy comparée au pas AR unitaire diffère sur 245 813/262 144 scores de la première rangée, écart absolu maximal 0,11328125, sur un lot de deux rangées dont une retenue (arguments n, keep et row du contrôle nommés « depth 2 reject 1 row 0 »). Le même argmax sur cette entrée ne garantit pas la parité. Il s’agit d’un écart de logits bruts, aucune KL de l’ancien chemin déduite. Nouvelle voie exacte sur les deux capacités. Le temporaire d’instrumentation est retiré.

**N11d rétabli.** 9/9 puis build et CLI 128 conforme à la référence A. Voir builds.txt et logits.txt.

## M5-D5 — Indiquer le mode MTP réellement pris en charge par Nano

**Préenregistré à 09 h 19.** N11c est conservé. N30 rendait déjà mtp_sampling_supported mais le bureau demandait dans tous les cas de désactiver température et pénalités. Dans le code local, distinguer la compatibilité déclarée par ready, y compris les versions antérieures et le repli explicite. Afficher l’aide correspondante sans changer la sélection de l’utilisateur. Vérifier les messages de démarrage, d’activation, d’arrêt et de changement de moteur, la remise à zéro, les contrôles de profondeur et les deux états de l’indication. Test négatif puis positif du lecteur d’événement. Rendu hors écran comme D1, en français et anglais. Documenter le coût et le périmètre. Aucun gain chiffré attendu de l’indication.

**Contrôle des outils.** Consolider les tests de l’entrée de diagnostic check_acceleration.py de N11c sur les réponses invalides/absentes, décisions d’activation et opt-out, et préciser le témoin de delta prématuré MS3 sans champ artificiel. Avant la qualification finale, mettre à jour le commentaire de la tuile 64 de Q5 (code déjà à 64), sans toucher au calcul. Rejouer les tests des chemins et des outils affectés.

**n11d n11d-auto.** [15/15 générations conformes](data/n11d-auto.txt) sans variable, MTP actif aux profondeurs demandées, même tirage et sorties comparées à l’AR.

**n11d n11d-off.** [15/15 générations conformes](data/n11d-off.txt) avec MLXL3_NEMO_MTP_COUPLED=0, aucun bloc en tirage, repli nano_greedy_only confirmé.

**B2a témoin.** La copie héritant des dates du 1er janvier 2000 échoue bien sur l’exigence d’une date fraîche. Autres contrôles sur le même fichier poids identiques, permission d’écriture du manifeste temporaire et mode du shim.

**D5 rouge.** 0/1 au chargement du champ explicite d’échantillonnage, ligne 248 de calib_driver_tests sur l’ancien lecteur.

**M5-MS7 préenregistré à 09 h 22.** Audit du protocole MS2a. nb_ready_event annonce encore dflash_sampling_supported=false alors que le chemin Muse TensorOps a exécuté MS2, MS3 et MS6. Le serveur transfère cette valeur dans les métadonnées publiques de compatibilité. Corriger l’annonce selon la capacité réelle de Muse, indépendamment de l’activation ponctuelle du draft. Conserver false pour les autres familles de ce bridge et la voie sans TensorOps. Éprouver le test sur le code actuel avant la correction puis tester le chemin réel en consignant le champ ready du bench_muse, sans imposer ce champ pour lire les anciennes versions. Version de référence .bench/source/ms6b et son test en stage. Aucune mesure de performance attribuée à ce correctif.

**n11d MTP2 greedy.** [ABC CBA avec témoin AR](data/n11d-greedy-2.jsonl), deux paires par cas, mêmes signatures pour les trois bras.

**N11d pilote glouton ×2.** [ABC CBA](data/n11d-greedy-2.jsonl), en t/s sur le texte MTP fixe 16,92 → adaptatif 22,80 (+34,72 %) contre AR 24,12, sur la nouvelle 12,79 → 21,08 contre 22,77. Comptage 29,29 → 29,82 (AR 24,04), code 24,69 → 24,87 (AR 22,04). Boost mesuré du mode adaptatif contre AR +24,03 % et +12,87 % sur ces deux cas favorables. Huit comparaisons par référence, mêmes identifiants. Les coûts résiduels à 64 sorties sont de −5,49 et −7,43 % sur les tâches peu prévisibles. Aucun forçage de cette tête pour tous les prompts.

**n11d MTP1 greedy.** [ABC CBA avec témoin AR](data/n11d-greedy-1.jsonl), deux paires par cas, mêmes signatures pour les trois bras.

**N11d pilote glouton ×1 et décision.** [ABC CBA](data/n11d-greedy-1.jsonl). MTP1 standard N10c → N11d, 14,30 → 21,87 sur la nouvelle (dérive de la référence 15,69 puis 12,92, +54,35 % à interpréter avec précaution), 19,02 → 23,25 sur texte et 21,85 → 22,54 sur code. Face à l’AR, comptage +6,57 %, code +2,77 %, nouvelle −3,34 %, texte −2,91 %. 16 comparaisons par référence aux signatures strictement identiques sur les deux profondeurs. Pas de signe de pression mémoire ou d’avertissement thermique observé durant la dérive. Utiliser N11d dans les deux modes de vérification, opt-in MTP inchangé, mesure finale contre la version de départ requise. Aucune hypothèse de gain pour tous les prompts.

**MS7 rouge.** L’ancien bridge ne passe pas le contrôle d’indication d’échantillonnage sur Muse sans draft chargé. L’instrumentation du test est isolée du binaire N11d.

**MS7 prêt.** 6/6 contrôles du protocole incluant les cinq états, échantillonnage et refus. Champ désormais égal à muse_tensor, que le draft soit chargé ou non. Réponse réelle à vérifier dans la composition.

**D5 compatibilité.** Vérification du package Desktop et tests du pilote de calibration, du réglage et de Muse avec activation et remise à zéro conformes. Observer ensuite les rendu et libellés D5.

**D5 rendus.** Cinq aperçus produits dans .bench/views/pviewn, pour inspection, en mode headless, aucune utilisation du profil du bureau.

**B2a tests.** Fixtures de build_lfm3 dans la copie isolée conformes, y compris les dates et le contenu du shim.

**B2a composant.** 9/9. [Même SHA sur les 245 chemins, contenus et modes des shims](data/b2-stage.txt), 8/8 dossiers frais plus rapides, médiane 37,73 → 26,09 ms, soit 11,64 ms économisées sur la préparation seule. Les mesures de compilation complète incluent chacune une nouvelle préparation.

**D5 lecture.** 38/38 sous guard, vérification statique réussie. Premier rendu des réglages en français, 1440 de large, texte lisible sans recouvrement. Les autres scènes ouvrent la bibliothèque, qui présente DFlash et pas la ligne MTP. Refaire en forçant la scène Réglages aux deux largeurs, dont l’ancien bridge et l’anglais, pour voir la ligne MTP à chaque fois. Affichage seul, sans modification de l’app livrée.

**B2a décision.** [AB de chauffe puis AB/BA](data/b2-build.txt) même source que MS6b, make lfm3. À chaud 3,23 → 3,20 puis 3,27 → 3,18 s. Durée 3,25 → 3,19 s en médiane, amplitude de quelques centièmes, pas de gain global revendiqué. SHA différents par build enregistrés, arbre de sources comparé séparément. Écart de préparation isolée confirmé et bénéfice de robustesse pour les copies datées, retenu. L’intégration n’a pas touché au cache d’émission.

**B2a format/lint initial.** Ruff format a touché quatre fichiers sur neuf, Ruff check s’est arrêté sur deux SIM117 préexistants dans les tests des dossiers jetables, avant le second rendu D5. Corriger les deux contextes et requalifier le nettoyage après exception.

**B2a et D5, contrôle après mise à jour.** Ruff format et check sur les neuf modules Python modifiés réussis. 17/17 diagnostics de spéculation et 9/9 tests de préparation avec fichiers temporaires et exceptions. Trois aperçus supplémentaires des réglages dans .bench/views/pviewn2 après les premiers rendus hors champ. Le recadrage des miniatures a échoué, inspection visuelle des rendus complets du second jeu réussie, à 820 et 1440 de large, thèmes sombre et clair, FR et EN, avec ancien et nouveau mode. L’aide MTP reste lisible et ne recouvre ni profondeur ni commutateur. Activation et réinitialisation vérifiées lors du test du pilote. Aucun changement de styles ou de réglage imposé.

## M5-F1 — Qualification de la composition locale

**Préenregistré à 09 h 27 CET.** Référence A de M5-00, Trellis Blood commit 5e4273ac9b8717257ea4550ffe69a818df7a9145, hash binaire 1b6845056ee3dfbfa040a73329ad7b59e99c76440ac9f5da7653ba3e5b23d84b. Candidat combo1 : ensemble local avec L1e/L2d/L3d+g/L4e, Q2/Q3/Q4c/Q6, G1/G2bc, M1a/M23/M4c/M5b/MS1 à MS7 hors MS6a, N1/N3/N4c/N6/N7b/N8b/N9c/N10c/N11d et B2a. Aucune variante rejetée de Q1, Q5 ou G3. App D1/D2/D3/D4b/C1/H1/D5. Hypothèse : les gains des noyaux et des chemins de bout en bout se maintiennent quand ils sont assemblés, sous la contrainte de parité stricte, identiques en précision, contexte et budget. L'assemblage est nouveau depuis F0, qui précède G1 et les optimisations suivantes. Aucun cumul arithmétique.

1. Refaire make lfm3 et bench_metal.py build depuis le worktree ; normal et instrumenté identifiés séparément. Figer les sources de test dans .bench/source/combo1, préparer comme F0 via stage_workspace. Journaliser les contresens éventuels, bloquer la vitesse de la famille en cause si les contrôles échouent. Toujours un seul job de calcul, M5 sur secteur, mêmes modèles que M5-00, mêmes plafonds pour chaque famille. Les répertoires .bench et Caches sont temporaires. Vérifier les logs individuels et les compteurs d’exécution non nuls.
2. Contrôles de composition sur la puce. Exercices directs des projections Mul1, classements et listes, groupes K2 et tuiles MPP, des deux familles de vérificateurs, fenêtres, extrémités, tailles de lots, restaurations, vision et choix du rang, avec les variables, cas et références des entrées concernées. CPU de contrôle et empoisonnements tels que documentés, pas de réexécution des mutants déjà vérifiés. Même CLI que dans F0 sur LFM3 512, Muse et Qwen normal 523 et Nano 128 entrées.
3. Reprendre le protocole F0 et les compléments des candidats. LFM3 sur les 28 lignes et 33 rangées de restauration. Qwen4 normal groupé 2/2 avec MTP et cache fraîchement recalculé aux deux capacités 2048 et 8192, attention QSA pour le trajet long. Nano 148 empreintes de contrôle N49 face à A, GDP, MQA et DSA, capture et rétention et modes de vérification à 2048 et 8192, reprise courte/longue et changement de propriétaire. Muse tailles 64/128, assistant, sonde MS0 sans toucher au binaire release, 260 rangées AR et vérifiées, comparaison intégrale des scores finis, max KL directe et inverse à 1 et 0,7, six séries de tirage et contrôle des états et de la continuation y compris EOS. Rejouer les parcours de production de check_acceleration.py et de bench_muse, en particulier le champ ready, le mode de repli, les outils et la reprise.
4. Rapport séparé des validations de build, lint, types, CBMC et CrossHair, instrumentation mémoire, tests des quatre modes via des requêtes réelles. Le protocole de débit sera spécifié avant sa campagne avec les hashes finaux.

**F1 build.** Binaire non instrumenté combo1 et diagnostic combo1-metal compilés, empreintes dans [builds](data/builds.txt).

**combo1 flottants.** 410880 résultats FP32 finis sur 66 configurations de 256×8 à 10240×512, empreintes conformes à L3g, [référence](data/compact-reference.txt).

**F1 LFM3 composant.** MCG 1/1 couvrant le préfill et les deux chemins de vérification, tête compacte 2/2.

**F1 partagés.** Liste 1/1, tuiles 1/1 dont les 18 empreintes des 1 319 424 valeurs du témoin G2 et Mul1 2/2.

**F1 Nano composants.** 1/1 projections denses, 1/1 tête, 2/2 pool et flux de bits.

**F1 Qwen4 composants.** 2/2 HC et même empreinte Q5, 2/2 vérificateur de largeur variable.

**F1 Muse composants.** 17/17 sur puce dont les deux ordres du lm_head du draft après réemploi des tampons et la validation de taille.

**F1 LFM.** 28/28 lignes et 304 756 736 octets actifs conformes au jeu L1, [empreinte](data/lfm-parity.txt), CLI 512 conforme à A. Poursuivre les autres familles.

**F1 Qwen normal.** 2/2 groupés, deux parcours réels 2048 et 8192 MTP et continuations chacun 1/1, CLI 523 conforme à A.

**F1 Nano.** [148 instantanés](data/nano-parity.txt) égaux à A, CLI 128 contrôlé. Reste à qualifier la restauration et le spéculatif sur l’assemblage.

**F1 restauration LFM3.** 1/1 sur les 33 rangées de comparaison de la vérification à la voie AR.

**combo1 short digest.** 1/1 sur le modèle, dernière ligne, quatre flux contre quatre projections unitaires et refus hors limites. Même empreinte K/V + état masqué + scores de continuation, même proposition et logprob que Q6a à la même capacité.

**combo1 long digest.** 1/1 sur le modèle, dernière ligne, quatre flux contre quatre projections unitaires et refus hors limites. Même empreinte K/V + état masqué + scores de continuation, même proposition et logprob que Q6a à la même capacité.

**combo1 Nano MTP.** 9/9 dont la comparaison physique MTP1/MTP2, reprise et tirage couplé.

**combo1 Nano long.** 1/1 sur les trois scénarios et les contrôles d’identité du propriétaire et du préfixe, avec comparaison des scores et des états N6a.

**F1 Nano MTP long.** 9/9 sur la capacité 8192, y compris trajectoires GDP, MQA et DSA.

**combo1 Muse.** 1/1 M1, y compris assistant. Sonde supplémentaire à entrées forcées à suivre.

**combo1-r0 physique.** Quatre cas de 65 positions et préfixes, calcul de divergences sur les tableaux complets.

**combo1 Muse KL.** 260/260 lignes, 52 532 480 valeurs FP32, identiques à MS1a et au mode AR, KL nulle dans les deux sens à T=1 et T=0,7. [Données](data/combo1-r0-kl.jsonl).

**combo1 Muse séquences et CLI.** 1/1 MS2 et six séries réelles. CLI 523 conforme à la référence A. Contrôles de composition de cette famille terminés hors bridge.

**F1 Muse vision.** 1/1, deux couples logits–états identiques à M3 pour les injections synthétiques et la continuation.

**F1 Muse, contrôle des projections interrompu à 09 h 40.** 1/1 test physique, 20 lignes, 21 619 136 valeurs de scores et 106 430 464 octets d’états comptés, mais la comparaison M1a / combo1 refuse la première empreinte de la ligne « muse-v1 15 16 target 16 2 ». M1a f13ae661… et combo1 cab9539bd… sur la sonde entière. Analyser les lignes concernées et la signification des tampons en présence de MS2 et MS6 avant d’attribuer l’écart au code. Pas de validation de cette comparaison ni de pilote de vitesse de cette famille à ce stade. Les contrôles de tirage et vision précédents sont distincts.

**F1a préenregistré avant correction.** Sur 20 lignes, 3 empreintes target des cycles gloutons diffèrent, les 17 autres et les positions 19, 131 et 271 correspondent à M1a. La sonde lit après le retour de cycle(), donc après append(). Ce dernier réutilise maintenant la zone logits comme entrée de projection en FP16 depuis MS6b. Le code consomme les votes avant append. Même problème de durée de vie qu’en MS2a-r0, sur l’autre tampon. Corriger la sonde de test seule. Relire le vérificateur de production avant la réutilisation, puis effectuer le cycle entier sur la même queue non engagée (préfixes courts, marge de 64), exiger les mêmes votes et la même continuation. Contrôle terminal identique à M1a, dont les logits restaient intacts. Comparer les 20 lignes et leur SHA, rejouer la sonde avec la branche sans TensorOps pour s’assurer de l’absence de lecture supplémentaire, conserver combo1-mfp.log comme témoin négatif. Pas de modification du chemin de production ou de tolérance. Ne pas réexécuter les contrôles de calcul hors sonde.

**F1a sonde restaurée.** 20/20 lignes identiques à M1a, dont les 3 cibles avant append, 21 619 136 valeurs FP32 et 106 430 464 octets d’états. Chaque cycle de production émet aussi exactement les votes lus avant réutilisation. [Empreintes des deux versions de la sonde et des résultats](data/muse-parity.txt).

**F1a sans TensorOps.** 8/8 lignes identiques à M1a sur le chemin alternatif. La sonde seule a changé et porte le suffixe r1.

**combo1 combo1-auto.** [15/15 générations conformes](data/combo1-auto.txt) sans variable, MTP actif aux profondeurs demandées, même tirage et sorties comparées à l’AR.

**combo1 combo1-off.** [15/15 générations conformes](data/combo1-off.txt) avec MLXL3_NEMO_MTP_COUPLED=0, aucun bloc en tirage, repli nano_greedy_only confirmé.

**combo1 combo1-lfm-accel.** [36/36 générations et cache](data/combo1-lfm-accel.txt) à 2048 par check_acceleration.py, mêmes identifiants, arrêt, contexte assistant et longueur. Assistant de LFM3 DFlash2, neuf largeurs de 0 à 15, y compris les 128 tokens du cas de code.

**combo1 combo1-q-accel.** [12/12 générations et cache](data/combo1-q-accel.txt) à 2048 par check_acceleration.py, mêmes identifiants, arrêt, contexte assistant et longueur. Tête intégrée, aucun dossier compact externe dans le HOME temporaire. Qwen4 normal exclusivement.

**F1b préenregistré à 09 h 46.** Le contrôle MS0/1/2 jusqu’à 1 981 positions et les tests directs d’adressage M1 n’exercent pas ensemble les 15 tailles et le passage réel de l’anneau en vérification exacte. Le test de tirage sur 6 scénarios ne compare les logits complets qu’aux frontières. Ajouter un oracle durable dans muse_sample_tests.blood, sur le même exemplaire des poids. Préfixe de 2 041 identifiants déterministes, injecter 2 + 3 + … + 16 = 135 identifiants imposés pour franchir la fenêtre de 2 048 puis l’anneau de 2 175 lignes, continuation forcée 991. En AR puis par le vérificateur de tirage réel (théorie, même calcul pour chaque rangée), exiger les 202 048 scores FP32 finis et leurs 137 empreintes de ligne bit à bit, dont le préfixe et la continuation. Lire avant append selon F1a. Vérifier la détection sur une mutation temporaire de l’index dans le stage seul, restaurer, lancer avec les mêmes variables que MS2, vérifier les décomptes. Contrôle de la limite et des indices par les harnais M1/MS2 et contrôle physique, pas de mesure de performance sur cette sonde. Garder le protocole F1 même si cet essai échoue. Toute divergence empêche la qualification du mode correspondant.

**F1 Muse bridge.** [AB/BA avec échauffement, assistant ×7 et AR à 0,7](data/f1-muse-real.jsonl), quatre ready cohérents, douze paires de sorties identiques (six par ordre), cache, outils et annulation avant le premier token vérifiés selon MS3. Pas de modification des paramètres utilisateur.

**F1 Muse, tirage réel.** Les deux ordres sur combo1, 0,7 et ×7 totalisent 2 × 487 tokens comparés sans écart (invocation d’outil et reprise identiques comprises). Sur le code, 101 tokens, l’ordre BA donne 7,53 → 21,82 t/s de décodage. Sur le français avec 182 entrées réutilisées au deuxième tour, 7,16 → 13,09 et 7,51 → 13,29. Pour l’appel météo 7,20 → 27,64 et 7,32 → 27,69. TTFT plutôt supérieur avec l’assistant, par exemple météo environ +43 et +94 ms, durée du tour 13,44 → 6,08 et 13,22 → 6,08 s. Après 128 entrées l’annulation de préfill est acquittée en 596 à 621 ms. Le préchauffage séparé de 64 tokens à effort maximal ne produit pas de réponse avant la limite et reste exclu selon MS3. [Données brutes](data/f1-muse-real.jsonl).

**F1b mutation détectée.** La lecture erronée de la rangée zéro pour chaque ligne est arrêtée par muse_sample_ring_oracle à l’égalité des scores, ligne 158. Résultat attendu 0/1, stage restauré.

**F1b test restauré.** 1/1 inclut les six trajectoires, la fenêtre et le rebouclage à 2 175. Comparaison exacte sur 137 × 202 048, soit 27 680 576 valeurs finies reliées aux mêmes préfixes et à la continuation. [Empreintes et résultat](data/muse-parity.txt).

## M5-F2 — Débit et coût en mémoire à révision fixe

**Avant les mesures.** Vérifier les gains composés F1 sur les quatre familles et les modes normaux et spéculatifs. A = moteur d’origine compilé depuis 5e4273ac, 1b6845056ee3dfbfa040a73329ad7b59e99c76440ac9f5da7653ba3e5b23d84b. B = moteur intégré combo1 52c76b32b76de4bccdcf2b6bfd400292ffdadc3e81661feb6771e0f6a581e3c1. [Révisions des poids et dépendances](data/reference.txt), [construction](data/builds.txt). Pas de chronométrage sur le binaire instrumenté. Les pilotes contre candidats intermédiaires ne remplacent pas cette comparaison.

`python3.12 -B tools/inference/bench_trellis.py --model "$model" --variant base $a .bench/bin/base --variant combo1 $b .bench/bin/combo1 --context-length $c --pairs $p --output "$out"` avec un --case par cellule de la matrice ci-dessous, graine 42, pas d’autre variable ni d’autre exécution lourde. Verrou, pression et alimentation secteur contrôlés. Un tour de chauffe par processus, A B puis B A, séquence répétée si 4 paires. Isoler HOME et cache de conversation. Le deuxième champ du cas exprime des mots ajoutés, seul le nombre tokenisé mesuré compte. `bench_pairs.py "$out" base combo1 --strict` sur les passages chauds, exiger toutes les paires et l’égalité des empreintes de requête et réponse, flux, arrêt et longueur. Conserver même les résultats manqués. Vérifier mode et propositions. Rapporter les médianes de chaque bras et des variations par paire, la dispersion, préfill, débit de sortie, TTFT et durée murale par tour et mémoire physique du processus. Identifier les dérives et pressions > 1, analyser au lieu de conclure sur leur seul signe.

L, Q, M, N indiquent respectivement LFM3 v2, Qwen4 normal, Muse et Mistral Nano, LD et MD leurs assistants et QH le cache compact de la clé 8160e75f. Deux comparaisons de capacité nouvelle, m-s7 et n-s2, opposent la base AR (cas échantillonnés sans activation spéciale) à la version B avec spéculation à la même température, pas une accélération du noyau à algorithme fixe. Pour m-s7 la comparaison naturelle F1 B/AR contre B/assistant sert de contrôle séparé. Pour le glouton Nano, si les calculs historiques MPP changent un token, isoler la séquence, la comparer à l’AR avant d’interpréter l’écart.

| Série | Modèle | Largeur A / B | Capacité | Paires | Cas | Options |
|---|---|---|---:|---:|---|---|
| f2-l-ar | L | 0 / 0 | 8192 | 4 | `text:454:128:0 code:453:128:0 text:4038:12:0` | — |
| f2-l-d3 | L | 3 / 3 | 2048 | 4 | `text:454:128:0 code:453:128:0` | `--draft "$LD"` |
| f2-l-d4 | L | 4 / 4 | 2048 | 4 | `text:454:128:0 code:453:128:0` | `--draft "$LD"` |
| f2-q-ar | Q | 0 / 0 | 2048 | 4 | `text:454:64:0 code:1245:32:0` | — |
| f2-q-m1 | Q | 1 / 1 | 2048 | 4 | `text:454:64:0 code:1245:32:0` | `--compact-head "$QH"` |
| f2-q-m2 | Q | 2 / 2 | 2048 | 2 | `text:454:64:0 code:1245:32:0` | `--compact-head "$QH"` |
| f2-m-ar | M | 0 / 0 | 2048 | 4 | `text:454:32:0 code:1245:24:0` | — |
| f2-m-d15 | M | 15 / 15 | 2048 | 4 | `text:454:32:0 code:1245:24:0` | `--draft "$MD"` |
| f2-m-s7 | M | 0 / 7 | 2048 | 4 | `text:216:64:0.7 code:454:64:0.7` | `--draft "$MD"` |
| f2-n-ar | N | 0 / 0 | 2048 | 4 | `text:64:16:0 text:454:32:0` | — |
| f2-n-m1 | N | 1 / 1 | 2048 | 2 | `text:144:64:0 code:256:64:0 count:0:64:0 story:0:64:0` | — |
| f2-n-m2 | N | 2 / 2 | 2048 | 4 | `text:144:64:0 code:256:64:0 count:0:64:0 story:0:64:0` | — |
| f2-n-s2 | N | 0 / 2 | 2048 | 2 | `text:144:64:0.6 code:256:64:0.6 count:0:64:0.6 story:0:64:0.6` | — |

**f2-l-ar.** [12/12 paires conformes](data/f2-l-ar.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 454, 128] préfill 2187.89 → 2835.87 (+29.62 %) · sortie 101.17 → 100.87 (-0.29 %) · TTFT 234.66 → 181.19 (-22.79 %) · total 1490.05 → 1440.20 (-3.35 %) · pic 2434.09 → 2431.90 (-0.09 %)
- ['code', 453, 128] préfill 2112.14 → 2701.63 (+27.91 %) · sortie 101.06 → 101.22 (+0.20 %) · TTFT 244.97 → 191.62 (-21.78 %) · total 1501.64 → 1447.12 (-3.73 %) · pic 2434.10 → 2431.90 (-0.09 %)
- ['text', 4038, 12] préfill 1983.81 → 2501.36 (+26.06 %) · sortie 80.63 → 80.64 (+0.01 %) · TTFT 2069.36 → 1642.25 (-20.62 %) · total 2205.94 → 1778.89 (-19.35 %) · pic 2434.11 → 2431.99 (-0.09 %)


**f2-l-d3.** [8/8 paires conformes](data/f2-l-d3.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 454, 128] préfill 2034.41 → 2589.26 (+27.19 %) · sortie 120.56 → 122.73 (+1.97 %) · TTFT 252.34 → 198.36 (-21.34 %) · total 1305.70 → 1233.20 (-5.70 %) · pic 2895.61 → 2895.64 (+0.00 %)
- ['code', 453, 128] préfill 1962.76 → 2466.51 (+25.69 %) · sortie 189.69 → 192.72 (+1.59 %) · TTFT 263.58 → 209.82 (-20.40 %) · total 933.20 → 868.92 (-6.88 %) · pic 2895.64 → 2895.64 (+0.00 %)


**f2-l-d4.** [8/8 paires conformes](data/f2-l-d4.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 454, 128] préfill 2034.57 → 2589.49 (+27.27 %) · sortie 90.30 → 116.00 (+28.48 %) · TTFT 252.31 → 198.37 (-21.38 %) · total 1658.90 → 1293.26 (-22.03 %) · pic 2895.62 → 2895.70 (+0.00 %)
- ['code', 453, 128] préfill 1940.67 → 2431.78 (+25.31 %) · sortie 167.04 → 215.30 (+28.89 %) · TTFT 266.57 → 212.81 (-20.16 %) · total 1027.62 → 803.09 (-21.81 %) · pic 2895.64 → 2895.70 (+0.00 %)


**F2 LFM3.** Préfill confirmé sur les 28 comparaisons, de +25 à +30 % médian selon le cas. Le décodage AR sur 512 et 516 diffère de −0,29 et +0,20 %, effet non établi. DFlash2 ×3 progresse modestement. Le lot ×4 de L4e accélère le code de 167,04 à 215,30 t/s, le texte de 90,30 à 116,00 t/s. Le texte en ×3 reste à 122,73 t/s. Pas de changement de largeur par défaut d’après ces deux seules charges. Variation de mémoire physique à largeur fixe au plus 3 Mio en valeur absolue.

**f2-q-ar.** [8/8 paires conformes](data/f2-q-ar.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 454, 64] préfill 317.44 → 362.36 (+14.13 %) · sortie 36.30 → 36.66 (+0.84 %) · TTFT 1653.19 → 1448.86 (-12.34 %) · total 3388.51 → 3168.03 (-6.45 %) · pic 11172.74 → 11172.81 (+0.00 %)
- ['code', 1245, 32] préfill 306.26 → 346.16 (+12.99 %) · sortie 35.71 → 35.84 (+0.27 %) · TTFT 4311.69 → 3815.39 (-11.49 %) · total 5179.83 → 4680.45 (-9.61 %) · pic 11172.90 → 11172.93 (+0.00 %)


**f2-q-m1.** [8/8 paires conformes](data/f2-q-m1.jsonl), pression max 2, hausse de swap maximale 0 Mio. Conditions dégradées, débit indicatif seulement.

- ['text', 454, 64] préfill 282.20 → 349.47 (+23.81 %) · sortie 38.61 → 41.67 (+7.96 %) · TTFT 1858.78 → 1501.04 (-19.20 %) · total 3491.05 → 3015.35 (-13.66 %) · pic 11906.35 → 11904.85 (-0.01 %)
- ['code', 1245, 32] préfill 271.77 → 333.96 (+23.02 %) · sortie 44.70 → 48.37 (+8.07 %) · TTFT 4858.66 → 3954.27 (-18.70 %) · total 5552.22 → 4595.21 (-17.30 %) · pic 11906.53 → 11905.08 (-0.01 %)


**f2-q-m2.** [4/4 paires conformes](data/f2-q-m2.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 454, 64] préfill 282.80 → 350.32 (+23.88 %) · sortie 35.62 → 37.55 (+5.42 %) · TTFT 1853.96 → 1497.49 (-19.23 %) · total 3622.69 → 3175.39 (-12.35 %) · pic 11906.43 → 11904.84 (-0.01 %)
- ['code', 1245, 32] préfill 271.69 → 333.45 (+22.73 %) · sortie 50.35 → 52.54 (+4.36 %) · TTFT 4859.72 → 3961.03 (-18.49 %) · total 5475.56 → 4551.18 (-16.88 %) · pic 11906.49 → 11904.99 (-0.01 %)


**F2-Q1r, complément annoncé avant exécution.** Sur F2 Qwen normal MTP1, le maximum cumulatif du processus atteint le niveau 2 pour les deux bras de la première paire dès la chauffe, sans hausse de swap. Les paires suivantes sont au niveau 1. Pas de suppression du premier groupe. Le préfill texte s’étend entre 281,95 et 282,42 pour A et 348,28 et 349,70 pour B. Vérifier ce constat avec deux paires AB et BA après MTP2, même commande et mêmes entrées sans redémarrage système, et confirmer au démarrage que les deux binaires annoncent bien la tête compacte. Seule instrumentation supplémentaire, lire le champ de ready et le consigner via Meter avant le préchauffage. Les temps de chargement ne seront donc pas comparés.

**f2-q-m1r.** [4/4 paires conformes](data/f2-q-m1r.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 454, 64] préfill 282.87 → 350.92 (+24.06 %) · sortie 38.51 → 41.66 (+8.18 %) · TTFT 1853.75 → 1494.77 (-19.36 %) · total 3489.73 → 3007.10 (-13.83 %) · pic 11906.36 → 11904.78 (-0.01 %)
- ['code', 1245, 32] préfill 271.63 → 335.24 (+23.42 %) · sortie 44.82 → 48.82 (+8.93 %) · TTFT 4860.66 → 3939.23 (-18.96 %) · total 5552.39 → 4574.27 (-17.62 %) · pic 11906.51 → 11905.04 (-0.01 %)


**F2 Qwen4 normal, décision.** [État de la tête](data/f2-q-m1r-ready.txt) à chacun des quatre démarrages, compacte et active à la profondeur 1. Le complément [F2-Q1r](data/f2-q-m1r.jsonl) ne dépasse pas le niveau 1 et confirme le sens et l’ordre de grandeur des gains, pour le préfill +24,06 et +23,42 %, le décodage +8,18 et +8,93 %, sur cette matrice seulement. Le témoin AR améliore nettement le préfill de 13 à 14 % mais le décodage varie de moins de 1 %. MTP2 améliore les deux phases aux deux longueurs, le débit texte reste inférieur à celui de MTP1. Conserver le choix de profondeur. Pas de hausse physique significative à mode fixe.

**H1c, vérification de présentation du code.** La revue des changements montre le séparateur LF de agent_search_file écrit comme une chaîne sur deux lignes, bien accepté par Blood et les tests H1, contrairement à la convention des autres outils. Le réécrire en « \n » sans changer l’octet émis. Même sémantique à contrôler sur toutes les lignes CRLF, recherche et grep, extraits UTF-8 et fixtures du harnais dans F4, y compris les contrôles d’adressage CBMC. Ne pas attribuer de gain à la graphie du séparateur. Préciser aussi dans le guide la condition TensorOps du draft Muse. Le temps H1a reste celui du pilote mesuré avec son propre binaire.

**f2-m-ar.** [8/8 paires conformes](data/f2-m-ar.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 454, 32] préfill 144.26 → 200.58 (+39.86 %) · sortie 7.55 → 7.55 (+0.05 %) · TTFT 4505.89 → 3241.80 (-28.50 %) · total 8610.63 → 7344.80 (-15.02 %) · pic 10275.40 → 10286.05 (+0.10 %)
- ['code', 1245, 24] préfill 136.35 → 186.80 (+38.12 %) · sortie 7.43 → 7.42 (+0.03 %) · TTFT 10627.66 → 7759.02 (-27.60 %) · total 13724.74 → 10858.78 (-21.33 %) · pic 10275.51 → 10286.05 (+0.10 %)


**f2-m-d15.** [8/8 paires conformes](data/f2-m-d15.jsonl), pression max 2, hausse de swap maximale 0 Mio. Conditions dégradées, débit indicatif seulement.

- ['text', 454, 32] préfill 144.20 → 203.03 (+40.64 %) · sortie 49.77 → 55.11 (+10.23 %) · TTFT 4508.20 → 3201.90 (-28.89 %) · total 5132.61 → 3763.25 (-26.57 %) · pic 11679.30 → 11704.35 (+0.21 %)
- ['code', 1245, 24] préfill 136.48 → 188.98 (+38.57 %) · sortie 51.95 → 56.68 (+9.01 %) · TTFT 10616.91 → 7667.92 (-27.83 %) · total 11060.20 → 8073.79 (-27.05 %) · pic 11679.32 → 11704.39 (+0.21 %)


**f2-m-s7.** [8/8 paires conformes](data/f2-m-s7.jsonl), pression max 2, hausse de swap maximale 0 Mio. Conditions dégradées, débit indicatif seulement.

- ['text', 216, 64] préfill 142.92 → 201.03 (+40.67 %) · sortie 7.59 → 28.60 (+276.95 %) · TTFT 2884.62 → 2049.79 (-28.91 %) · total 11187.06 → 4251.72 (-61.98 %) · pic 10275.39 → 11704.42 (+13.91 %)
- ['code', 454, 64] préfill 141.44 → 198.21 (+40.08 %) · sortie 7.55 → 28.33 (+275.54 %) · TTFT 4652.26 → 3320.02 (-28.61 %) · total 13001.47 → 5544.19 (-57.35 %) · pic 10275.40 → 11704.42 (+13.91 %)


## M5-F2a — Choix de la profondeur en tirage

**Avant essai.** Les débits gloutons F2 et la seule acceptation de F1 ne disent pas quelle profondeur est utile pour écrire du texte ou du code au-delà de quelques propositions. Hypothèse à vérifier sur la composition B seule (52c76b32…), avec même contexte 2 048, même tirage et poids. Les cas de N11 et de MS3 couvrent déjà Nano et Muse. Ajouter LFM3 largeurs 0/3/4/6 et Qwen4 normal profondeurs 0/1/2/3 dans un bras par largeur sur le même moteur. Deux groupes, ordre direct et inverse. Cas de bench_trellis `story:0:96:0.65`, `python:0:96:0.65`, `count:0:96:0.65`, `code:453:128:0.65`, graine 42, ordre interne identique. Un échauffement par bras, contrôle des compteurs et du niveau de pression, AC normal, empreintes comparées par `bench_pairs.py --strict` à l’AR sur les quatre cas. Pour Qwen, tête compacte 8160e75f dans chaque HOME comme F2, y compris le bras ordinaire qui ne doit pas l’activer. Inspecter le drapeau mtp_compact_head sur ready avant les essais pour ne pas assimiler mise à disposition du fichier et sélection du code. Pour LFM3, même assistant 2e542886 que F1. Classer au temps de réponse et au débit, indiquer les régressions et l’acceptation, sans modifier silencieusement les préférences. En cas de divergence de signature, arrêter le classement de la séquence concernée et comparer les décisions à positions identiques.

## M5-F3 — Conversation Desktop et Pi, même moteur en terminal

**Avant essai.** D0 relevait une baisse de débit de sortie et des réveils courts, D3 une attribution erronée des mesures d’une réponse après résumé, D4b moins de rendus. N6a réutilisait un préfixe Nano, avec une latence nettement réduite. Depuis, presque tous les chemins du moteur ont changé. Vérifier D4b + H1 + C1 + D5 avec la composition F1. Même Pi 1.8.0, pilote graphique Blood épinglé, moteur combo1 et serveur de test p3c sur chaque bras. A UI = p3c (D1/D2/D3 nécessaires pour relier chaque réponse aux statistiques du bon tour), B UI = copie pFinal du code local avec les seuls points d’observation D4. Même source du serveur hors instrumentation. Le code de mesure graphique ne doit pas modifier l’entrée du moteur. Référence terminal = exécution directe par `lfm3_blood bridge` du JSON effectivement émis, en environnement local vierge. Aucune conversation privée, accès aux outils extérieurs ou fenêtre visible. État de test séparé de l’application installée.

- Conditions et contrôles de D0/D4c. Construire pFinal --frozen --release. Même code de simulation d’envoi, vraie app lancée avec --headless-daemon, rendu Metal hors écran et compteurs BLOOD_UI_METAL_TRACE=30, interception des trois requêtes synthétiques de 128 tokens maximum pour ce protocole privé uniquement. Analyse des limites, source, contexte 8192, température, conversation_id, réponses, arrêts et décomptes de la même façon que D4c. Pas de cap ajouté à Chat. Comparaison des deux trajets pour les mêmes trois tours. A UI, B UI, terminal, terminal, B UI, A UI. Intervalle de surveillance 100 ms sur toutes les branches, pression > 1 identifiée même au chargement, interruption sur pression critique ou +3 Gio de swap selon D0.
- LFM3 DFlash2 ×3 glouton, Qwen4 normal sans MTP, Muse DFlash2 ×7 tirage 0,7 effort bas, Nano sans MTP pour vérifier les reprises N6. Archiver les rapports de comparaisons dans data/f3-*.json, pas le contenu des requêtes. Exiger les signatures de chaque tour et la bonne attribution à Pi. CPU user/sys, pic physique mesuré, dessins, temps par tour, TTFT et débit interne séparés. Distinguer une latence de démarrage Pi ou de l’UI du débit du moteur. Le rendu hors écran ne mesure pas la composition finale du moniteur ou les gestes de l’utilisateur. En cas de pression anormale sur Nano, s’en tenir au moins à un trajet B UI et à une référence avant de tenter les bras complémentaires dans de meilleures conditions.
- En complément pour Nano, reprendre n6pair.py sur les deux premières véritables entrées de D0-n-c1, version moteur seule A et B, ordres AB et BA, attendant respectivement 0 puis 896 en cache au second tour. Vérifier l’égalité normalisée sur l’ensemble, rejouer l’annulation de préfill et la reprise à froid une fois sur combo1, comme avec N6a. Comparer les temps d’évaluation du préfixe identique et le temps de bout en bout, sans assimiler réutilisation et préfill à froid.

**F3 pression et vérification.** Le maximum de F2-m-d15 a été atteint en 4 bras sur 8 dès la chauffe, celui de F2-m-s7 en 2 bras sur 8. Il est cumulatif depuis le lancement du processus. Les extrêmes de débit observés restent étroits (DF7 code 28,32 à 28,37 t/s). Pour trancher la question du chargement, ajouter au relevé de D4 le premier et le dernier avertissements du système à intervalles de 100 ms et, dans chaque processus terminal, séparer explicitement les échantillons avant et après ready et par tour. Aucun effacement de l’alerte dans le résultat global. Lecteur temporaire f3replay.py strict pour toutes les réponses, avec durée native et durée vue par le client, copie du lecteur de D4 sans le sélecteur d’anciennes versions. Séparer coût fixe et tours à chaud dans la synthèse. Vérifier les signatures de réponses indépendamment des écarts de débit avant analyse.

**f2-n-ar.** [8/8 paires conformes](data/f2-n-ar.jsonl), pression max 1, hausse de swap maximale 1 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 64, 16] préfill 57.02 → 66.69 (+17.40 %) · sortie 24.03 → 23.82 (-0.80 %) · TTFT 2176.33 → 1861.00 (-14.82 %) · total 2800.75 → 2490.90 (-11.52 %) · pic 12910.69 → 12927.20 (+0.13 %)
- ['text', 454, 32] préfill 99.02 → 127.26 (+28.19 %) · sortie 23.95 → 24.25 (+1.06 %) · TTFT 5192.44 → 4040.49 (-21.98 %) · total 6484.46 → 5317.77 (-17.85 %) · pic 12910.72 → 12927.23 (+0.13 %)


**f2-n-m1.** [8/8 paires conformes](data/f2-n-m1.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 144, 64] préfill 65.27 → 80.01 (+22.59 %) · sortie 13.49 → 23.02 (+70.67 %) · TTFT 3127.41 → 2551.54 (-18.41 %) · total 7799.21 → 5289.05 (-32.19 %) · pic 13018.70 → 13034.72 (+0.12 %)
- ['code', 256, 64] préfill 86.36 → 110.49 (+27.94 %) · sortie 20.32 → 22.70 (+11.72 %) · TTFT 3753.50 → 2934.12 (-21.83 %) · total 6853.87 → 5709.24 (-16.70 %) · pic 13019.24 → 13034.79 (+0.12 %)
- ['count', 0, 64] préfill 52.75 → 60.65 (+14.98 %) · sortie 24.55 → 27.84 (+13.42 %) · TTFT 664.89 → 578.49 (-12.99 %) · total 3231.67 → 2841.51 (-12.07 %) · pic 13019.26 → 13034.79 (+0.12 %)
- ['story', 0, 64] préfill 55.88 → 64.11 (+14.72 %) · sortie 11.01 → 22.50 (+104.39 %) · TTFT 699.37 → 610.13 (-12.76 %) · total 6422.20 → 3410.24 (-46.90 %) · pic 13019.26 → 13034.88 (+0.12 %)


**f2-n-m2.** [16/16 paires conformes](data/f2-n-m2.jsonl), pression max 1, hausse de swap maximale 1 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 144, 64] préfill 65.10 → 79.97 (+22.92 %) · sortie 11.13 → 22.75 (+104.01 %) · TTFT 3135.39 → 2552.53 (-18.64 %) · total 8799.78 → 5328.28 (-39.38 %) · pic 13018.69 → 13065.19 (+0.36 %)
- ['code', 256, 64] préfill 85.81 → 109.96 (+28.28 %) · sortie 21.73 → 25.26 (+16.49 %) · TTFT 3777.55 → 2948.10 (-22.04 %) · total 6681.80 → 5445.49 (-18.55 %) · pic 13019.21 → 13065.38 (+0.35 %)
- ['count', 0, 64] préfill 50.90 → 60.89 (+20.26 %) · sortie 28.23 → 32.98 (+16.85 %) · TTFT 689.12 → 576.23 (-16.82 %) · total 2920.85 → 2485.52 (-14.84 %) · pic 13019.21 → 13065.38 (+0.35 %)
- ['story', 0, 64] préfill 55.29 → 65.01 (+17.89 %) · sortie 9.14 → 21.82 (+138.57 %) · TTFT 707.00 → 601.25 (-15.13 %) · total 7598.62 → 3488.36 (-54.12 %) · pic 13019.22 → 13065.48 (+0.35 %)


## M5-P0 — Coût réel des pénalités du bureau

**Avant essai.** Les tests de parité du tirage incluent les pénalités mais F2 et F3, comme [MS3, MS5, D1](blood-m5.md) hors contrôle de présence, comparent des débits avec répétition neutre. À la lecture de desktop/app/{state,engine/pi}.blood, Prefs et pi_models exposent aussi 0,2 / top-k 80 / top-p 1 / répétition 1,05, hors modèles et profils réglés différemment. Le chemin partagé target_mode des familles LFM3, Qwen et Muse, couvert par N87 du [26](../2026-12-26/nightshift/EXPERIMENTS.md) pour le rang 1, bascule alors sur target_pick complet. Avant de modifier quoi que ce soit dans cette voie, vérifier si le temps de validation, de normalisation et de classement CPU est matériel. Nano utilise une autre pénalité, à traiter à part, sans changer l’ordre du tirage. Le contrôle doit détecter une sonde qui ne s’exécute pas.

- P0a. Copie instrumentée de F1 par événements monotones agrégés dans TargetDraw par tour. Séparer ajustement des logits, somme des exponentielles, poids et sélection top-k. Aucun changement de candidat, graine, mode ou calcul sur les scores. Pas d’instrumentation dans le binaire livré. Contrôle de non-perturbation, en premier sur LFM3 avec DFlash2 ×3 et Qwen4 normal MTP ×1 avec sa tête 8160e75f, puis Muse ×7 si le coût relatif le justifie. Bench_trellis, 1 paire témoin F1 / sonde, après chauffe. 2 048, prompts story et code:453, 96 sorties, T=0,2 k=80 p=1 rép=1,05, graine 42. Conditions M5-00. Comparer les signatures complètes avec --strict, pression, nombre de lignes traitées et cohérence des compteurs avant d’interpréter. La lecture instrumentée sert à l’attribution et ne démontre aucun gain de débit.
- Si une optimisation est justifiée, préenregistrer le candidat et les oracles avant de le lancer. Garder la loi exacte, les ordres d’opérations pertinents, y compris les sommes et le départage des ex æquo, les gardes NaN/Inf et tous les cas de pénalités. Le résultat ne doit modifier ni les modes choisis par les pilotes, ni les préférences persistées.

**f2-n-s2.** [8/8 paires conformes](data/f2-n-s2.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 144, 64] préfill 66.26 → 78.63 (+18.67 %) · sortie 23.46 → 22.32 (-4.85 %) · TTFT 3080.56 → 2596.52 (-15.71 %) · total 5766.20 → 5419.21 (-6.02 %) · pic 12910.82 → 13065.23 (+1.20 %)
- ['code', 256, 64] préfill 89.70 → 110.05 (+22.69 %) · sortie 22.05 → 23.73 (+7.61 %) · TTFT 3613.95 → 2946.28 (-18.48 %) · total 6470.63 → 5601.38 (-13.43 %) · pic 12910.83 → 13065.62 (+1.20 %)
- ['count', 0, 64] préfill 54.69 → 60.95 (+11.45 %) · sortie 24.76 → 32.87 (+32.77 %) · TTFT 641.57 → 575.80 (-10.25 %) · total 3186.37 → 2492.79 (-21.77 %) · pic 12910.83 → 13065.78 (+1.20 %)
- ['story', 0, 64] préfill 56.99 → 65.01 (+14.08 %) · sortie 23.34 → 21.97 (-5.88 %) · TTFT 685.96 → 601.43 (-12.32 %) · total 3385.06 → 3469.34 (+2.49 %) · pic 12910.85 → 13066.04 (+1.20 %)


**Bilan M5-F2, 10 h 20 CET.** Les 112 comparaisons principales et les quatre de F2-Q1r ont passé les contrôles stricts. La vérification des scores et états de F1 est distincte de ces contrôles de génération. A et B correspondent à la même famille de modèle et aux mêmes poids. Pas de modification silencieuse du contexte ou de la précision. En particulier, Nano en AR gagne de 17,40 à 28,19 % en préfill, débit AR de sortie stationnaire. En MTP2 glouton, le gain de 138,57 % sur le récit corrige le ralentissement du mode ancien. Sur le même récit en tirage 0,6 face à l’AR, le MTP2 reste inférieur de 5,88 % en débit et allonge le tour de 2,49 %, malgré le retour adaptatif à l’AR. Sur code et décompte au contraire il réduit la durée totale de 13,43 et 21,77 %. Maintenir le choix explicite. Pour Muse, le glouton ×15 comparé à lui-même donne des gains de décodage de 9,01 et 10,23 % et le passage AR → tirage assisté ×7 donne 7,55 → 28,33 t/s sur le code synthétique. Les bras sous pression restent signalés comme indicatifs et vont être examinés sur le trajet F3. Le surcoût de 1 429 Mio dans ce dernier comparatif inclut le chargement de l’assistant. En AR seul Muse ajoute environ 11 Mio. L’activation de l’assistant à texte constant ne réduit pas la RAM globale. Les 4 familles ont un préfill plus rapide sur les cas AR de la campagne. Les plages appariées, les cas moins favorables et les durées sont reportés dans le bilan.

**f2a-q.** [Ordres direct et inverse](data/f2a-q.jsonl), 24 comparaisons strictes, pression max 1, moteur B seul, largeurs [0, 1, 2, 3]. Chiffres sur deux passages par mode.

- story 48/96, sortie 36.13 / 38.18 / 33.80 / 32.77 t/s, temps 2792.34 / 2654.32 / 2977.88 / 3066.14 ms, acceptations 62/128 · 70/176 · 74/182 hors AR.
- python 39/96, sortie 36.53 / 45.93 / 42.59 / 43.06 t/s, temps 2751.48 / 2221.85 / 2384.52 / 2360.71 ms, acceptations 82/106 · 102/160 · 110/164 hors AR.
- count 43/96, sortie 36.51 / 51.72 / 54.13 / 57.19 t/s, temps 2762.47 / 2004.75 / 1919.95 / 1828.63 ms, acceptations 94/96 · 122/134 · 136/146 hors AR.
- code 527/128, sortie 36.12 / 50.34 / 54.25 / 56.88 t/s, temps 4986.99 / 4046.64 / 3871.77 / 3763.74 ms, acceptations 124/128 · 166/174 · 184/194 hors AR.

**f2a-l.** [Ordres direct et inverse](data/f2a-l.jsonl), 24 comparaisons strictes, pression max 1, moteur B seul, largeurs [0, 3, 4, 6]. Chiffres sur deux passages par mode.

- story 33/96, sortie 76.89 / 82.82 / 81.85 / 68.63 t/s, temps 1262.35 / 1175.41 / 1188.99 / 1412.65 ms, acceptations 66/360 · 70/460 · 72/666 hors AR.
- python 27/96, sortie 75.62 / 120.83 / 120.15 / 107.88 t/s, temps 1274.77 / 805.54 / 810.04 / 899.93 ms, acceptations 106/248 · 110/314 · 116/428 hors AR.
- count 29/96, sortie 76.27 / 210.33 / 253.80 / 281.93 t/s, temps 1264.23 / 471.05 / 394.13 / 356.44 ms, acceptations 142/142 · 152/152 · 162/164 hors AR.
- code 516/128, sortie 73.82 / 156.96 / 168.94 / 176.66 t/s, temps 1918.45 / 1028.34 / 973.81 / 941.77 ms, acceptations 170/246 · 180/286 · 196/330 hors AR.

**F3 montage.** Construction instrumentée pFinal terminée et même source serveur que p3c. [Empreintes des exécutables et des sondes](data/f3-input.txt). Lit les compteurs d’assistance et du premier token pour la bonne réponse, phase par phase. Aucun utilisateur réel impliqué.

**p0a-l.** [Deux paires strictes](data/p0a-l.jsonl), pression max 1, lecture instrumentée. Microsecondes par tirage, somme incluse dans l’ajustement.

- story 33/96 avec 96 tirages, ajustement 495.9 (dont somme 396.2), classement et poids 80.4, ordre de grandeur 4.93 % du temps de décodage. Le premier tirage est inclus au numérateur.
- code 516/96 avec 96 tirages, ajustement 452.0 (dont somme 360.1), classement et poids 71.2, ordre de grandeur 7.52 % du temps de décodage. Le premier tirage est inclus au numérateur.

**p0a-q.** [Deux paires strictes](data/p0a-q.jsonl), pression max 1, lecture instrumentée. Microsecondes par tirage, somme incluse dans l’ajustement.

- story 48/96 avec 96 tirages, ajustement 873.8 (dont somme 700.8), classement et poids 133.2, ordre de grandeur 3.56 % du temps de décodage. Le premier tirage est inclus au numérateur.
- code 527/96 avec 96 tirages, ajustement 870.9 (dont somme 698.9), classement et poids 126.9, ordre de grandeur 4.72 % du temps de décodage. Le premier tirage est inclus au numérateur.

**F3 LFM3.** [A1](data/f3-l-c-a1-t.json), [B1 et terminal 1](data/f3-l-c-b1-t.json), [terminal 2](data/f3-l-c-b2-ref.json), [B2](data/f3-l-c-b2-t.json), [A2](data/f3-l-c-a2-t.json). Six parcours, 3 tours et 258 tokens de sortie par parcours, mêmes requêtes, mêmes arrêts, mêmes empreintes et compteurs. Pression max 1, hausse de swap maximale 0.0 Mio. Conditions normales.

- UI A / B, rendus 195.00 / 132.00 (-32.3 %), CPU user 0.97 / 0.95 (-2.1 %) s et système 0.43 / 0.36 (-17.2 %) s, pic mesuré par time 150.10 / 150.49 Mio. Le temps CPU comprend les processus enfants attendus.
- UI A / B / terminal, moyennes sur deux passages par groupe. Le temps du premier tour UI inclut le chargement, séparé du temps de requête dans le terminal. Chargement terminal 399.69 / 390.88 ms.
- Tour 1, 808 dont 0 réutilisés, 2 produits. Préfill 2301.53 / 2298.65 / 2385.96, sortie 54.26 / 57.17 / 57.59 t/s (sortie courte), TTFT moteur 352.1 / 352.5 / 339.6 ms, mur 2228.4 / 959.0 / 357.1 ms.
- Tour 2, 851 dont 809 réutilisés, 128 produits. Préfill 1059.09 / 1112.76 / 1074.71, sortie 132.63 / 131.65 / 129.97 t/s (B vs direct +1.30 %), TTFT moteur 40.7 / 38.8 / 42.4 ms, mur 1227.3 / 1237.0 / 1023.0 ms.
- Tour 3, 888 dont 0 réutilisés, 128 produits. Préfill 2326.07 / 2470.57 / 2412.26, sortie 168.28 / 170.08 / 174.53 t/s (B vs direct -2.55 %), TTFT moteur 382.9 / 360.5 / 373.8 ms, mur 1370.5 / 1334.9 / 1102.2 ms.

**Décision P0a.** À 0,2 / 80 / 1,05, la somme des exponentielles représente environ 0,36–0,40 ms par ligne LFM3 et 0,70 ms Qwen4. La réduction des autres passes ne peut, seule, profondément changer ces résultats. Le calcul en f64, l’ordre de sommation, l’arrondi de log_sum et le tirage sont préservés. Pas de substitution d’une exponentielle approximative ni de parallélisation CPU qui imposerait de recopier chaque ligne. Piste de substitution CPU laissée en réserve. La sonde P0a reste hors moteur de production. Vérifier également l’ordre de grandeur sur Muse, comme prévu, pour fixer le budget de la voie avec pénalité.

## M5-P1 — Classement Metal en tirage sans pénalité

**Avant profil.** [N87 du 26](../2026-12-26/nightshift/EXPERIMENTS.md) traitait le top-k 1 glouton, MS2 et MS6 les scores Muse et leur stockage. F2a confirme un coût du tirage pour LFM3, mais le mode Ranked remplace aussi la projection gloutonne rapide. Dans engine/sampling_metal/topk.blood, la sélection trie les 2 048 entrées de chaque tuile en 66 étapes avec barrières, puis la fusion de listes emploie la seule voie 0 d’un groupe de 32, jusqu’à 128 sélections en série. Les tuiles dont la taille n’est pas puissance de deux sont complétées avec des sentinelles. LFM3 et Muse utilisent vraiment ce composant en mode Ranked, y compris pour chaque rang du bloc de vérification. Vérifier ce point avant tout prototype.

- Référence B = combo1 inchangé, sonde combo1-metal (mêmes sources F1). Comparer les signatures de bench_metal.py avec le binaire non instrumenté avant d’interpréter les traces. T=0,65, k=40, répétition 1,0, p=1, contexte 2 048, même cas code:453:32 que le préfixe F2a. Mesurer LFM3 AR et assistant ×3, Muse avec assistant ×7. Charge isolée sur secteur. Mesurer séparément head, topk_select, topk_merge, nombre de dispatches, temps GPU et attente après le premier delta. Une attribution du profileur n’est pas un gain applicatif. Les moteurs Muse et LFM3 ont des têtes différentes et ne sont pas directement comparables.
- Si une part utile de temps est visible, préenregistrer les variantes de sélection ou de fusion avant de les lancer. Conserver tous les ex æquo par ID croissant, les scores exacts, les erreurs sur valeurs non finies même écartées, les pénalités, les lignes multiples et tailles irrégulières. Ne pas optimiser le décodeur en supprimant la lecture des réponses intermédiaires nécessaires.

**F3 Qwen4.** [A1](data/f3-q-c-a1-t.json), [B1 et terminal 1](data/f3-q-c-b1-t.json), [terminal 2](data/f3-q-c-b2-ref.json), [B2](data/f3-q-c-b2-t.json), [A2](data/f3-q-c-a2-t.json). Six parcours, 3 tours et 258 tokens de sortie par parcours, mêmes requêtes, mêmes arrêts, mêmes empreintes et compteurs. Pression max 1, hausse de swap maximale 0.0 Mio. Conditions normales.

- UI A / B, rendus 687.00 / 460.00 (-33.0 %), CPU user 1.33 / 1.27 (-4.2 %) s et système 2.39 / 2.34 (-2.1 %) s, pic mesuré par time 180.52 / 158.93 Mio. Le temps CPU comprend les processus enfants attendus.
- UI A / B / terminal, moyennes sur deux passages par groupe. Le temps du premier tour UI inclut le chargement, séparé du temps de requête dans le terminal. Chargement terminal 2200.65 / 2221.11 ms.
- Tour 1, 962 dont 0 réutilisés, 2 produits. Préfill 271.55 / 277.22 / 284.42, sortie 32.44 / 31.38 / 31.05 t/s (sortie courte), TTFT moteur 3548.1 / 3474.4 / 3385.6 ms, mur 6108.3 / 5961.7 / 3418.0 ms.
- Tour 2, 1006 dont 963 réutilisés, 128 produits. Préfill 225.93 / 236.79 / 230.87, sortie 34.74 / 34.74 / 36.03 t/s (B vs direct -3.58 %), TTFT moteur 191.4 / 182.9 / 189.1 ms, mur 4087.6 / 4062.4 / 3714.5 ms.
- Tour 3, 1043 dont 0 réutilisés, 128 produits. Préfill 324.89 / 335.07 / 339.33, sortie 35.92 / 36.07 / 37.28 t/s (B vs direct -3.24 %), TTFT moteur 3213.7 / 3116.9 / 3085.3 ms, mur 6979.3 / 6876.4 / 6492.8 ms.

## M5-Q7 — Coût des propositions et restauration de la tête Qwen4

**Préenregistré à 10 h 28 CET.** Les [mesures F2a](data/f2a-q.jsonl) de B sur Qwen4 normal 12 GB excluent tout gain universel de la profondeur maximale. Le récit tombe de 38,18 à 32,77 t/s de ×1 à ×3 en n’acceptant que 74/182 propositions ×3. Les nombres et le code dépassent au contraire 90 % d’acceptation et atteignent 57 t/s. [EVICT du 6 décembre](../2026-12-06/qwen4-mia-et-mtp.md), [BOOSTS](../2026-12-04/qwen4-mtp-et-memoire.md), N87 du 26, M5-Q2/Q3/Q6 et N11 consultés. EVICT tronque la vérification d’après la confiance après avoir payé le coût du draft entier. Proposition distincte sur la révision Blood et les nouveaux temps d’inférence. Vérifier également l’exécution réelle en contexte long car Desktop négocie par défaut 8 192. Pas de changement de loi, pas d’inférence sur une autre variante de Qwen4.

- Q7a, avant prototype. Cycle de Q4Mtp, chemin sans lookup, contexte long et plusieurs propositions. Le code fait trois blits bloquants sur la queue de la tête d’index. La première sauvegarde est écrasée par la deuxième avant lecture. Après le premier token conserver la queue réelle de l’ancre, utiliser le tampon de sauvegarde existant pour les seuls tokens spéculatifs suivants. Une copie juste avant le deuxième pas dans son command buffer existant. Plus de restauration, même position finale. Tester les quatre résidus modulo 4, les largeurs 1/2/3, le remplissage et l’écrasement spéculatif, le cas court, les projections de capture et la suite après rejet. Contrôle de mutation sur le choix du tampon et contre l’état d’un replay sériel. Profil de référence B et candidat en contexte 8 192, branche ×3, comparer les comptes GPU, états d’index et débit. Même source d’essai, pas de déploiement.
- Q7b, avant prototype. Avec EVICT actif uniquement, limiter le calcul des prochains drafts à 1 après au moins quatre blocs si moins de 75 % des positions proposées ont été acceptées. Restaurer la profondeur demandée lorsque le ratio se rétablit. Uniquement pour le tirage sur les essais initiaux, le lookup gratuit garde la largeur d’origine, les refus et compteurs concernent le tour en cours. Les bornes de fin et la désactivation explicite d’EVICT restent prioritaires. Comparer à Q7a et au témoin F2a figé. Le pourcentage de N11 ne présume pas d’un gain sur Qwen. La profondeur reste une borne supérieure, comme pour le mécanisme de confiance existant.
- Vérification. Vérifier la parité sur les vrais états de tête, du tronc et les tirages de plusieurs cycles face à une exécution sérielle et les 248 320 scores de la continuation. Contrôles de Q6 sur les deux capacités, couverture des limites et erreurs, contre-exemple de mutation, CBMC pour les sélections et modèles de transitions entières. Conservation des sources isolées, empreintes et compteurs. Vérification du chemin CLI 523 et de la génération par check_acceleration.py et comparaison des signatures avec l’AR avant les débits. Les trois profondeurs et le repli sont distincts. Aucune conclusion sur un chemin désactivé.
- Mesures. Même pilote que F2a à T=0,65, 96 ou 128 tokens, mêmes quatre cas, tête compacte, ordres AB et BA, avec témoin AR et B ×3 sur le même moteur de référence. Ajouter ×2 pour la qualification. En contexte long, essais à 8 192 et profileur léger et détaillé sur la variante avec 3 propositions. Une divergence de compteur de propositions est attendue sur Q7b, les entrées, sorties, graine, arrêts et tailles doivent être strictement identiques. Ne pas confondre pression et bruit de mesure. Qualifier la composition des chemins réellement activés avant toute intégration.

**F3 Muse.** [A1](data/f3-m-c-a1-t.json), [B1 et terminal 1](data/f3-m-c-b1-t.json), [terminal 2](data/f3-m-c-b2-ref.json), [B2](data/f3-m-c-b2-t.json), [A2](data/f3-m-c-a2-t.json). Six parcours, 3 tours et 271 tokens de sortie par parcours, mêmes requêtes, mêmes arrêts, mêmes empreintes et compteurs. Pression max 2, hausse de swap maximale 0.0 Mio. Mesure indicative sous pression.

- UI A / B, rendus 1541.50 / 432.00 (-72.0 %), CPU user 1.40 / 1.19 (-15.1 %) s et système 2.44 / 2.40 (-1.6 %) s, pic mesuré par time 149.36 / 149.91 Mio. Le temps CPU comprend les processus enfants attendus.
- UI A / B / terminal, moyennes sur deux passages par groupe. Le temps du premier tour UI inclut le chargement, séparé du temps de requête dans le terminal. Chargement terminal 2314.55 / 2319.86 ms.
- Tour 1, 1424 dont 0 réutilisés, 15 produits. Préfill 164.81 / 168.20 / 171.73, sortie 15.13 / 16.10 / 16.56 t/s (B vs direct -2.78 %), TTFT moteur 8645.0 / 8471.0 / 8293.7 ms, mur 12914.4 / 11959.8 / 9139.4 ms.
- Tour 2, 1476 dont 1439 réutilisés, 128 produits. Préfill 90.11 / 95.72 / 95.88, sortie 9.68 / 10.14 / 10.30 t/s (B vs direct -1.50 %), TTFT moteur 412.5 / 387.5 / 389.5 ms, mur 13781.5 / 13134.7 / 12724.8 ms.
- Tour 3, 1512 dont 1475 réutilisés, 128 produits. Préfill 91.97 / 95.45 / 95.06, sortie 15.82 / 16.70 / 17.06 t/s (B vs direct -2.12 %), TTFT moteur 403.2 / 388.3 / 391.9 ms, mur 8685.0 / 8224.1 / 7836.1 ms.
- Alertes de niveau > 1 par bras (A1/B1/B2/A2/direct 1/direct 2), nombre et premier–dernier instant observé en secondes depuis lancement du processus, cadence 100 ms. 3 (4.3–4.5), 3 (2.8–3.0), 3 (2.8–3.0), 3 (2.7–3.0), 2 (2.5–2.6), 2 (2.5–2.6). Au sein du moteur terminal, décompte par chargement et tours 1 à 3 [0, 2, 0, 0] et [0, 2, 0, 0].

**F3 Muse, localisation.** Le maximum de niveau 2 est mesuré pendant la première requête, juste après le chargement. Aux deux passages directs le ready arrive à 2,315 et 2,320 s et les deux échantillons d’alerte par processus vers 2,49–2,61 s, soit dans le premier préfill. Les 21 points de chargement et toutes les mesures des deux tours chauds par passage restent à 1. Cette instrumentation affine la lecture de F2, sans attribuer rétroactivement ces instants aux lancements F2. Aucun avis de pression critique, pas de hausse du swap pendant ces bras. L’app rend 72 % d’images en moins et se situe à −1,50 % et −2,12 % du terminal sur les deux réponses de 128 tokens. Mesures globales indicatives.

**F3 Mistral Nano.** [A1](data/f3-n-c-a1-t.json), [B1 et terminal 1](data/f3-n-c-b1-t.json), [terminal 2](data/f3-n-c-b2-ref.json), [B2](data/f3-n-c-b2-t.json), [A2](data/f3-n-c-a2-t.json). Six parcours, 3 tours et 258 tokens de sortie par parcours, mêmes requêtes, mêmes arrêts, mêmes empreintes et compteurs. Pression max 1, hausse de swap maximale 1.1 Mio. Conditions normales.

- UI A / B, rendus 1137.50 / 478.50 (-57.9 %), CPU user 2.88 / 2.65 (-8.0 %) s et système 7.46 / 7.14 (-4.2 %) s, pic mesuré par time 174.53 / 161.59 Mio. Le temps CPU comprend les processus enfants attendus.
- UI A / B / terminal, moyennes sur deux passages par groupe. Le temps du premier tour UI inclut le chargement, séparé du temps de requête dans le terminal. Chargement terminal 771.07 / 781.33 ms.
- Tour 1, 929 dont 0 réutilisés, 2 produits. Préfill 72.73 / 74.84 / 76.67, sortie 22.98 / 23.44 / 22.24 t/s (sortie courte), TTFT moteur 12781.3 / 12414.6 / 12119.7 ms, mur 13926.3 / 13458.0 / 12164.8 ms.
- Tour 2, 965 dont 896 réutilisés, 128 produits. Préfill 76.75 / 77.74 / 76.36, sortie 22.56 / 22.98 / 23.67 t/s (B vs direct -2.91 %), TTFT moteur 901.8 / 890.1 / 911.2 ms, mur 6784.0 / 6657.4 / 6278.0 ms.
- Tour 3, 999 dont 896 réutilisés, 128 produits. Préfill 68.95 / 68.29 / 69.82, sortie 21.74 / 22.42 / 23.05 t/s (B vs direct -2.75 %), TTFT moteur 1496.0 / 1510.9 / 1480.5 ms, mur 7588.6 / 7415.8 / 6990.8 ms.

**F3 reprise Nano.** [control](data/f3-n-control.json), [resume](data/f3-n-resume.json), [resume2](data/f3-n-resume2.json), [control2](data/f3-n-control2.json). Deux passages dans chaque sens, pression max 1. Deuxième tour 965/128, 0 → 896 réutilisés, 965 → 69 évalués, mêmes tokens et arrêt. Préfill 12.569 → 0.846 s, TTFT 12.572 → 0.848 s, mur 18.068 → 6.301 s. Décodage 23.107 → 23.292 t/s. Annulation {'done': 928, 'latency_ms': 449.33}, puis mêmes tokens en recalculant tout le préfixe.

**p1ref-l-ar.** [Profil et signatures](data/p1ref-l-ar.jsonl), 516/32. Pression max 1. Après le premier delta 31 CB et 13082 dispatches, GPU 392.39 ms, attente hôte 400.16 ms. Sonde par étape 423.31 ms, temps en ms {'head_f16': 124.252, 'topk_select': 7.901, 'topk_merge': 1.457}, quatre premières étapes head_f16 29.35 %, qmv_coal16 23.00 %, project_fused_k5 19.84 %, project_fused_k6 8.31 %.

**p1ref-l-d3.** [Profil et signatures](data/p1ref-l-d3.jsonl), 516/32. Pression max 1. Après le premier delta 28 CB et 6719 dispatches, GPU 176.12 ms, attente hôte 181.63 ms. Sonde par étape 188.90 ms, temps en ms {'head_batch4_f16': 35.492, 'topk_select': 8.748, 'topk_merge': 1.58, 'head_f16': 3.941}, quatre premières étapes verify_projection 23.93 %, head_batch4_f16 18.79 %, qmm4c 16.14 %, compact_rows 15.64 %.

**p1ref-m-d7.** [Profil et signatures](data/p1ref-m-d7.jsonl), 657/32. Pression max 2. Après le premier delta 12 CB et 7532 dispatches, GPU 1005.26 ms, attente hôte 1008.21 ms. Sonde par étape 1026.90 ms, temps en ms {'topk_select': 5.94, 'topk_merge': 0.987}, quatre premières étapes qmm8c 52.74 %, moe_qmv_mul1_batch_k3 24.19 %, muse_qmm_split8 9.02 %, moe_qmv_mul1_batch_k6 4.24 %.

**p0a-m.** [Deux paires strictes](data/p0a-m.jsonl), pression max 2, lecture instrumentée. Microsecondes par tirage, somme incluse dans l’ajustement.

- story 175/96 avec 96 tirages, ajustement 708.2 (dont somme 568.3), classement et poids 106.2, ordre de grandeur 1.21 % du temps de décodage. Le premier tirage est inclus au numérateur.
- code 657/96 avec 96 tirages, ajustement 708.1 (dont somme 568.2), classement et poids 104.2, ordre de grandeur 2.14 % du temps de décodage. Le premier tirage est inclus au numérateur.

**Q7 oracle r0 et extension.** Le témoin long sans mutation [Q7ref](data/q7-cycles.txt) passe 1/1 sur les 12 cycles (24 lignes de scores, tous les restes modulo 4 et les trois profondeurs). Les premiers votes artificiels ont tous refusé dès la première proposition. Cela ne couvre pas le chemin de prolongement d’une proposition acceptée. Avant de modifier le code de production du candidat, ajouter dans Q7ref quatre préfixes répétitifs supplémentaires, largeur 3 sans lookup, au moins une proposition acceptée exigée. Critères inchangés pour les 12 premiers. Mutation du choix du tampon dès l’ancre, car une mutation limitée à l’écriture d’une ligne ultérieure, encore hors curseur, peut ne pas être observable. Ajustement de rédaction F3 Nano, il y a une paire AB et une BA, soit deux passages par bras.

**Q7ref r1.** 1/1 sur les 16 cycles à capacité 8192, branches de refus et d’acceptation toutes deux observées, empreintes et scores identiques à la séquence de référence. [Compteurs](data/q7-cycles.txt).

**Q7a r0 non exécuté.** Contrôle Blood refusé, 0 exécuté, 1 refusé sur le chemin long. Il manquait le cinquième argument de q4mtp_encode_qsa dans q4mtp_extend_many, ligne 1685. Les paires déjà retenues travaillent sur mt.itail et non sur sa copie. Corriger cet appel et vérifier les trois appelants. Les contrôles de Q7a restent à faire, mêmes oracles et protocole incluant les quatre acceptations.

**Q7a r1 long.** 1/1 sur les 16 cycles du candidat à capacité 8192, états, tirages et scores identiques à la séquence de référence. [Compteurs](data/q7-cycles.txt).

**Q7a mutation.** La sélection du tampon provisoire avant même de conserver l’ancre déclenche 0/1 au contrôle de cycle. Source de test restaurée à l’identique, relance du chemin long uniquement.

**P1 répartition.** Le classement représente 9,36/423,31 ms en LFM3 AR, 10,33/188,90 en ×3 et 6,93/1 026,90 ms en Muse ×7. Le principal coût du tirage LFM3 reste la lecture et la projection exactes de la tête FP16. On ne peut pas employer la sélection gloutonne de 16 scores comme une distribution complète. Sur Muse, le principal poste de vérification est qmm8c (52,74 %), déjà spécialisé en MS5a, puis les projections Mul1. La mesure P0a-m donne jusqu’à 2,14 % du temps de décodage pour l’ajustement CPU. Ne pas la présenter comme une accélération potentielle mesurée.

**P1a, avant prototype.** Viser le débit d’échantillonnage, surtout LFM3. Garder les 2 048 entrées par tuile, 256 threads, la même empreinte des listes en mémoire globale, les mêmes scores, départages, erreurs et résultats sur 1 à 16 lignes. Pour des SIMD de 32, trier deux groupes de 128 dans chaque SIMD (4 candidats par voie, échanges par registre et simd_shuffle_xor), retenir leurs 128 meilleurs et fusionner huit listes déjà ordonnées par trois échanges en mémoire de groupe. Comparer les têtes de listes inversées et finir chaque fusion bitonique dans les registres. Le passage entre deux listes adjacentes n’a besoin que d’une écriture de chaque groupe de droite. Chacun écrit une fois dans son segment dédié avant sa barrière. Conserver un chemin de repli si les groupes SIMD ne font pas 32 voies. Auditer le code généré et la mémoire. Pas de changement de la taille des sorties.

**P1b, avant prototype.** Évaluer sur la sélection retenue une fusion entre groupes répartie par rang de sortie. Chacune des 32 voies détermine directement la frontière de ses rangs par recherche binaire dans les deux listes triées, avec la même priorité à gauche pour les sentinelles égales. La liste orpheline est copiée. Vérifier la surcharge éventuelle à k=1 et aux faibles k. Ne combiner les variantes que si leur comportement le permet.

- Oracles. Référence B inchangée et ses huit tests physiques sampling_metal/topk_tests.blood, parité avec le tri CPU indépendant. Étendre aux frontières 31/32/33, 127/128/129, 255/256/257, 2047/2048/2049, tuiles non appariées, égalités et sentinelles, 16 lignes dont le vocabulaire Muse et contrôle strict des bits pour les paramètres neutres. Régression par mutation des comparateurs ou de la direction d’échange. Domaines entiers et preuves bornées des échanges, tailles et rangs, en précisant l’abstraction. Aucun calcul Metal réputé prouvé.
- Qualifier la sortie Ranked des usages réels LFM3 et Muse aux largeurs 3 et 7 avant les mesures. Réutiliser les contrôles du modèle face à la voie sérielle et les alertes F1, le code ne modifiant pas les logits ni les KV. Même protocole de profil P1 en ciblant les fonctions de classement, puis pilotes AB/BA sur les cas F2a de B avec et sans assistant. Ne pas attribuer automatiquement un gain de bout en bout à une réduction de temps de sélection. Préserver les mesures négatives et auditer la fidélité au chemin exécuté avant de décider.

**Q7a restauration.** 1/1 après retour au code du candidat, contrôle long témoin [44 lignes de scores, 12 refus et 12 propositions acceptées](data/q7-cycles.txt).

**Q7b long.** 1/1 sur les 20 cycles, dont quatre activations du plafond adaptatif et reprise des 16 cas précédents. [Compteurs](data/q7-cycles.txt).

**Q7b court.** 1/1 sur les 20 cycles à capacité 2 048. [Compteurs](data/q7-cycles.txt).

**Q7b sélection.** 1/1 test des largeurs 0 à 3, 32 propositions ou moins, bornes u64 et réouverture. Le harnais CBMC sur les compteurs et transitions de queue passe, détail et limites à suivre.

**q7b short post.** 1/1 sur le modèle, dernière ligne, quatre flux contre quatre projections unitaires et refus hors limites. Même empreinte K/V + état masqué + scores de continuation, même proposition et logprob que Q6a à la même capacité.

**q7b long post.** 1/1 sur le modèle, dernière ligne, quatre flux contre quatre projections unitaires et refus hors limites. Même empreinte K/V + état masqué + scores de continuation, même proposition et logprob que Q6a à la même capacité.

**q7b q7b-bridge.** [12/12 générations et cache](data/q7b-bridge.txt) à 2048 par check_acceleration.py, mêmes identifiants, arrêt, contexte assistant et longueur. Tête intégrée, aucun dossier compact externe dans le HOME temporaire. Qwen4 normal exclusivement.

**P1 témoin.** Neuf tests physiques sur neuf, huit existants et l’oracle élargi de 16 lignes et 16 tailles limites. Les sorties et bits attendus proviennent du tri CPU de référence. Aucun changement de production dans p1ref.

**P1a SIMD.** Neuf tests physiques sur neuf, tri de référence et 16 rangées avec 202 048 entrées chacune. Empreinte globale des tampons inchangée. À compléter par les mutations, le contrôle du repli et les oracles des modèles.

**q7a q7a-bridge.** [12/12 générations et cache](data/q7a-bridge.txt) à 2048 par check_acceleration.py, mêmes identifiants, arrêt, contexte assistant et longueur. Tête intégrée, aucun dossier compact externe dans le HOME temporaire. Qwen4 normal exclusivement.

**Q7a/b ×3 à 2 048.** [24 tours](data/q7-three.jsonl), 8 paires strictes par candidat, pression 1, tous comparés également à la [référence F2a AR](data/f2a-q.jsonl) pour graine, entrée, cache, sortie, nombre, arrêt et les trois signatures. Une première lecture des compteurs annexes a demandé « accepted » même en AR où cette clé est absente, sans impact sur les fichiers. Q7a est un témoin inchangé en contexte court, −0,54 à +0,06 % de décodage. Q7b sur récit 32,24 → 38,44 t/s (+19,20 %, temps complet −15,26 %), Python 42,08 → 45,02 (+6,97 %, temps −6,17 %), nombres 55,72 → 55,65 et code 55,56 → 55,49 (−0,12 % chacun). Propositions par tour 91 → 67 et 82 → 59 sur les deux premiers cas, inchangées 73 et 97 ailleurs. Le modèle a davantage de blocs courts sur les faibles acceptations. Le plafond de Q7b est réversible. [Empreintes des builds](data/builds.txt) et de la [CLI 523](data/logits.txt). Au prochain passage reprendre le seuil exact 3/4 dans la copie d’essai, mutation de < en ≤ dans le test dédié, sans refaire les cycles physiques.

**Q7b ×2 à 2 048.** [16 tours](data/q7-two.jsonl), 8 paires strictes, pression 1, également identiques à la trajectoire AR F2a. Une lecture des résultats a échoué sur un séparateur shell accolé à un délimiteur Python, corrigée sans reprendre les essais. Sur récit 33,34 → 37,43 t/s (+12,27 %, temps complet −10,31 %), Python 41,75 → 44,77 (+7,24 %, temps −6,32 %), nombres 50,33 → 51,62 et code 51,89 → 52,64. Les deux derniers cas conservent exactement le même chemin et les mêmes compteurs, les écarts +2,56 et +1,44 % sont des témoins du bruit. Le profil de Q7a reprendra la tête compacte de F2a en fournissant la clé déjà vérifiée à la fonction bt.launch partagée, sans changer l’inférence.

**Q7 long, observation et contrôle complémentaire avant mesure.** Le récit à capacité 8192 a une signature 0363d480 dans le témoin et dans Q7a, distincte de b6770a08 en capacité 2048. Ne pas traiter des capacités différentes comme un oracle. Prévoir un contrôle AR de B et Q7b ×3 tous deux en 8192 sur les deux mêmes cas (même ordre, tête compacte, deux paires, 42, T=0,65). Recouper également avec le témoin B ×3 et Q7a en 8192, vérifier tous les hashes et l’absence de cache. Si l’AR diverge de l’un des ×3, isoler la séquence réelle et la première différence avant de conclure.

**Q7a 8192.** [Huit tours](data/q7-long.jsonl), quatre paires strictes. À profondeur 3 le code passe de 56,48 à 56,93 t/s (+0,80 %), le récit de 28,98 à 29,35 t/s (+1,27 %). Temps complet −0,35 et −1,18 %. Gains faibles, à confronter aux décomptes de commandes. Pas d’attribution à la politique Q7b sur ces deux cas.

**P1 composant, choix des k avant mesure.** Le contrôle TopK a confirmé les pénalités, fréquences et positions limites. Pour isoler le coût de la fusion sans réseau, inclure P1ref, P1a et P1b (après mutations et contrôles). Ajouter seulement au fichier d’essais des trois copies temporaires un microbenchmark Metal par encodeur, scores déterministes (i×341 + i/256) modulo 4093 avec égalités, longueurs 2 048, 128 000 et 202 048, k=1,2,8,40,80,128, paramètres neutres. Même charge de 16 appels à encode dans le même tampon de commandes, premier échauffement, sept observations du temps GPU avec attente et contrôle CPU indépendant des sorties après chaque passage. Deux passages P1ref/a/b puis b/a/ref, vérification des 18 formes et 14 échantillons par bras et par forme, médiane en µs par appel. La longueur 2048 n’exécute pas la fusion globale. Aucun poids chargé. Les sondes temps réel P1 restent distinctes, appliquer F1b et check_acceleration sur la composition retenue pour le pilote.

**P1a repli.** 9/9 avec la branche SIMD condamnée dans la seule copie de test, y compris les pénalités et les sentinelles. Restauré.

**p1a mutation.** Résultat 0/1 attendu en remplaçant `topk_sort128(b, lane, false)` par `topk_sort128(b, lane, true)`. Revenir au fichier du candidat par copie contrôlée et vérifier le test affecté.

**p1a retour au candidat.** 1/1 après restauration du source d’origine.

**P1b sélection et fusion par rang.** 9/9, mêmes ordres et scores, même signalement des entrées invalides et même sortie des listes impaires sur la puce.

**p1b mutation.** Résultat 0/1 attendu en remplaçant `uint lo = 0u, hi = o` par `uint lo = 0u, hi = 0u`. Revenir au fichier du candidat par copie contrôlée et vérifier le test affecté.

**p1b retour au candidat.** 1/1 après restauration du source d’origine.

**q7b mutation.** Résultat 0/1 attendu en remplaçant `accepted < proposed - proposed` par `accepted <= proposed - proposed`. Revenir au fichier du candidat par copie contrôlée et vérifier le test affecté.

**q7b retour au candidat.** 1/1 après restauration du source d’origine.

**Q7b long.** [AR et Q7b ×3](data/q7-long-s.jsonl) et les deux bras de Q7a sur le même contexte, 16/16 sorties identiques à l’AR sur les entrées, la graine, les comptes, l’arrêt, les trois signatures et le cache nul, pression 1. AR → Q7b ×3 en code 36,61 → 56,77 t/s (+55,07 %, temps complet −23,93 %), récit 36,64 → 35,16 (−4,02 %, temps complet +4,08 %). Le récit Q7b retrouve une partie du débit perdu à ×3 mais reste moins intéressant que l’AR en contexte long. La différence de texte entre 2048 et 8192 est déjà présente en AR. Ne pas comparer ces configurations.

**P1b CBMC r0 interrompu.** 63/65 satisfaites, 2 échecs « no body for callee any » au point d’entrée et dans le comparateur binaire, avant le contrôle des témoins. Le nom any n’est pas reconnu comme source symbolique dans CBMC 6.11.0. Employer le nom nondet_u32 du contrat partagé, sans changer l’extrait, les intervalles ni la profondeur 8, et reprendre ce contrôle avant le microbenchmark.

**P1b CBMC r1 et micro r0.** 63/63 propriétés et 10/10 témoins, aucune assertion inatteignable. Extraits des indices d’échanges et de la recherche de rang en C sur un seuil symbolique arbitraire, k=1..128, 2..8192 listes, pas 1, 2 et 4, 8 déroulements. Cela suppose un ordre correct et des listes triées, et ne vérifie pas les comparaisons FP ni les barrières GPU. Le microbenchmark dans P1ref a été refusé avant exécution (0 exécuté, 1 refusé). Stdio absent du manifeste. Dans les seules copies instrumentées, déclarer .Stdio en test, fournir SystemStdio pour le relevé. Aucune modification du manifeste de production. Relancer les formes prévues.

**P1 composant r1.** 6/6 lancements et 864/864 tris vérifiés (échauffements inclus) [données ns pour 16 appels](data/p1-micro.txt). Pour k=40, médianes de 14 échantillons, en µs par appel P1ref → P1a → P1b. Sur 128 000, 181,12 → 121,38 → 105,05 (−42,0 %). Sur 202 048, 244,36 → 164,76 → 145,78 (−40,3 %). À k=128, 230,84 → 112,69 pour LFM et 302,43 → 154,83 pour Muse. À k=1 et 2, fusion sans gain visible sur 202 048, +0,3 et +0,2 % par rapport à P1a, ensemble −36 % face à P1ref. À 2048 entrées, la fréquence de départ biaise même le témoin sans fusion, les mêmes instructions divergent entre P1a et P1b, ne pas conclure sur les petites tailles. Suppression de l’instrumentation dans les seules copies d’essai avant la qualification du moteur. P1b retenu pour les contrôles du modèle.

**q7ref-long.** [Profil et signatures](data/q7ref-long.jsonl), 527/32. Pression max 1. Après le premier delta 141 CB et 20884 dispatches, GPU 505.80 ms, attente hôte 544.74 ms. Sonde par étape 587.71 ms, temps en ms {}, quatre premières étapes grouped_qmv_mul1_k2 27.84 %, moe_qmv_mul1_batch_k5 18.55 %, q4_hc_down 9.42 %, q4_hc_up_mix 9.39 %.

**q7a-long.** [Profil et signatures](data/q7a-long.jsonl), 527/32. Pression max 1. Après le premier delta 114 CB et 20884 dispatches, GPU 510.17 ms, attente hôte 544.66 ms. Sonde par étape 588.60 ms, temps en ms {}, quatre premières étapes grouped_qmv_mul1_k2 27.81 %, moe_qmv_mul1_batch_k5 18.47 %, q4_hc_down 9.44 %, q4_hc_up_mix 9.38 %.

**Décision Q7.** Qualité validée sur les domaines des oracles, performances positives sur les cas peu prévisibles en mode échantillonné à profondeur 2 ou 3, chemins de contrôle inchangés. Le profil de Q7a sur le code confirme 27 soumissions en moins sur 9 blocs après le premier delta, mêmes 20 884 dispatches, temps GPU et attente quasi constants. Le gain de Q7a isolé reste incertain, on conserve la suppression des attentes inutiles et l’écriture directe de l’ancre. Q7b contient Q7a. L’état temporaire n’est lu que par les pas 2 à 3 du draft et n’est pas un état à conserver. Réinitialisation à chaque tour même après réutilisation, court-circuit sur lookup, glouton et EVICT coupé. Vérification CBMC 40/40 et 9/9 sur la règle extraite et un modèle de l’index (u64, profondeurs 1 à 3, quatre résidus, déroulement 6), tests négatifs sur la queue et le seuil du taux d’acceptation. Intégré aux sources locales avec le contrôle des compteurs en CI, sans changement du réglage par défaut. Requalifier le binaire composé dans F6.

**p1b p1b-bridge.** [36/36 générations et cache](data/p1b-bridge.txt) à 2048 par check_acceleration.py, mêmes identifiants, arrêt, contexte assistant et longueur. Assistant de LFM3 DFlash2, neuf largeurs de 0 à 15, y compris les 128 tokens du cas de code.

**p1b trajectoires.** 1/1 sur le test F1b de Muse avec l’assistant réel. Six trajectoires dont tirage Ranked, logits et pénalités, test étendu jusqu’à 2 175 positions de cache, 137 lignes du contrôle de l’anneau. Empreintes des CLI 523 Muse et 512 LFM3 identiques à B. Les tests de classement ne changent ni la loi du tirage ni la précision.

**p1b-l-ar.** [Profil et signatures](data/p1b-l-ar.jsonl), 516/32. Pression max 1. Après le premier delta 31 CB et 13082 dispatches, GPU 385.16 ms, attente hôte 392.99 ms. Sonde par étape 411.58 ms, temps en ms {'head_f16': 122.054, 'topk_select': 4.532, 'topk_merge': 0.703}, quatre premières étapes head_f16 29.66 %, qmv_coal16 23.26 %, project_fused_k5 19.89 %, project_fused_k6 8.37 %.

**p1b-l-d3.** [Profil et signatures](data/p1b-l-d3.jsonl), 516/32. Pression max 1. Après le premier delta 28 CB et 6719 dispatches, GPU 172.40 ms, attente hôte 177.97 ms. Sonde par étape 183.16 ms, temps en ms {'head_batch4_f16': 35.479, 'topk_select': 5.084, 'topk_merge': 0.801, 'head_f16': 3.937}, quatre premières étapes verify_projection 24.35 %, head_batch4_f16 19.37 %, qmm4c 16.55 %, compact_rows 16.04 %.

**p1b-m-d7.** [Profil et signatures](data/p1b-m-d7.jsonl), 657/32. Pression max 2. Après le premier delta 12 CB et 7532 dispatches, GPU 948.17 ms, attente hôte 951.27 ms. Sonde par étape 968.84 ms, temps en ms {'topk_select': 3.532, 'topk_merge': 0.445}, quatre premières étapes qmm8c 53.00 %, moe_qmv_mul1_batch_k3 24.13 %, muse_qmm_split8 9.07 %, moe_qmv_mul1_batch_k6 4.24 %.

## M5-S0 — Modèles auxiliaires installés

**Avant profil.** En plus des quatre familles de chat, le Mac contient Unlimited-SVG EXL3 8 bpw et Qwen-Image 2.1 Turbo 4 bits dans ImageModels, les auxiliaires Qwen-Image au snapshot 746a58556820933a2df5c75887a2570f1ad200c0 et LFM2.5-Embedding-350M au snapshot f35ae2c91d687658dbf1f2b449382f0b019b9808. Un répertoire d’assistant isolé n’est pas un modèle de conversation installé. Pas de téléchargement. Relu [N15, N71, N75, N76, N100 et N102](../2026-12-26/nightshift/EXPERIMENTS.md) et [résultats](../2026-12-26/nightshift/RESULTS.md), l’[historique SVG](../2026-12-02/unlimited-svg-et-desktop.md) et les points d’entrée de production concernés. Révision fixe B (F1, Blood 0.0.24), M5 sur secteur, ne pas cumuler les chronos avec ceux du 26. Les projections EXL3 partagées ont évolué depuis. Les vérifications supplémentaires porteront sur les usages actuels de ces projections et les noyaux spécialisés.

- S0-SVG. Le code SvgLmGpu.run_chunk compte une attente après l’embedding, après chaque routeur, après chaque groupe d’experts et avant chaque argmax. Identifier la charge avec l’icône déterministe 512 px de bench_media_generation.py, seed 42, T=0, p=1, limite 12 288 jusqu’à EOS, même capacité de cache et texte complet dans le témoin et la sonde légère bench_metal. Comparer les signatures du texte et du SVG et vérifier le rendu avant d’analyser les phases. Agréger les compteurs par segments, temps natifs et durée de tout le processus. Un profil de passes peut être limité aux premières étapes séparément pour limiter le coût de la trace.
- S0-image. Le résultat N102 empêche de reconduire la tuile 8 sans autre changement. Vérifier le pipeline en 512, seed 42, 8 étapes sur le même prompt du banc, avec les poids auxiliaires présents. Comparer à l’entrée release 3.1.2 native. Contrôle du SHA-256, du PNG et du rendu brut. Pour un profil éventuel, vérifier l’identité de la sortie avant de lire les compteurs. Ne pas appliquer de spéculation à une suite de débruitage.
- S0-embeddings. BF16 d’origine, comparer les versions natives sur les documents synthétiques de bench_media.py. Vérifier dimensions, valeurs finies et vecteurs, strictement à poids et masques identiques. Un encodeur produisant un vecteur sans autoregression n’a pas de débit de décodage. Si l’analyse justifie un nouveau candidat, consigner le protocole et les contrôles avant son prototype. Toute qualification GPU reste séquentielle. Ce suivi est distinct du pilote P1.


**P1 pilote de production.** Même clé des cas F2a LFM3 à T=0,65, 2048, 96/128 tokens selon le cas, ×3 et AR séparément. Muse à T=0,7 DF7, 64 sur code:453 et 48 sur story, sans réutilisation, deux paires par cas et deux ordres, k=40, p=1, seed 42. Aucune modification du paramétrage du tirage.

**P1b LFM3.** [AR](data/p1b-ar.jsonl) et [DFlash2 ×3](data/p1b-d3.jsonl) 16/16 paires strictes à pression 1. AR variable en sortie, récit +1,33 %, Python −1,10 %, nombres +1,69 %, code +0,76 %. Le profil confirme la baisse du coût du classement sur le chemin réellement pris, aucun déplacement des logits ni du cache. À ×3, quatre cas positifs, récit 83,83 → 86,31 (+2,96 %), Python 123,02 → 126,86 (+3,12 %), nombres 214,34 → 220,96 (+3,09 %), code 159,86 → 164,67 t/s (+3,01 %). Durée de tour −2,34 à −3,00 %. Aucun gain AR uniforme. Bénéfice attendu lorsque plusieurs rangées sont triées par bloc.

**P1b Muse, décision.** [4/4 paires strictes](data/p1b-d7.jsonl). Sur code ×7 27,81 → 27,62 t/s, récit 19,73 → 19,62 (−0,69 et −0,55 %). Pression 2 sur trois chargements sur quatre, débit du même témoin B 28,27 puis 27,36 et 20,03 puis 19,42, baisse aussi en préfill qui n’emploie qu’une lecture de rang. Deuxième paire positive dans les deux cas. [Sonde réelle](data/p1b-m-d7.jsonl), 3,98 ms de sélection + fusion contre 6,93 ms sur environ une seconde de noyaux, moins de 0,3 % de potentiel sur cette requête. Pas de nouveau tampon, mêmes dispatches, aucun repli sur la simulation portable sur le M5. Résultat Muse non concluant, débit LFM3 ×3 et mécanisme de P1b validés aux limites décrites. Retenu pour la composition F6 avec le repli pour une taille SIMD différente de 32, sans adapter les réglages de l’utilisateur. Le microbenchmark reste hors production. Les cas de test 16 lignes et le script CBMC sont intégrés.

**s0-svg SVG.** [Deux appels](data/s0-svg.jsonl), même texte et fichier, même rendu, 210 tokens, eos. Secondes natives image/préfill/décodage [4.777032084, 0.837819625, 4.6418965] avant sonde, total 11.171. Sonde légère, 5961 attentes sur 5961 CB et 302350 envois. Les durées de sonde ne sont pas un gain.

**S0-emb.** Deux paires d’appels [courts et longs](data/s0-emb.jsonl) de 1, 4 et 8 textes, options N76 --pad 20 --repeat 1 --context-length 512, sur le banc bench_media.py. Les métriques comparées seront relues avant décision.

**S0, premiers témoins et découpage par noyau.** [Qwen-Image](data/s0-image.jsonl) dans A et B, 25,61 et 24,80 s sur des lancements isolés, pression 1. SHA-256 PNG 395d6d…0176 identique et aucune différence des canaux rendus. [Embeddings](data/s0-emb.jsonl) 52 réponses dont 24 à chaud, 1024 dimensions, une seule empreinte par cas, cosinus minimal 1 et pression 1. Médianes des appels longs 1/4/8 A 35,25/141,44/245,50 et B 34,73/141,88/246,79 ms, chiffres similaires, aucun gain revendiqué. La voie CLS lit le checkpoint BF16 et travaille en FP16 sur les projections depuis N76, pas de modification de format.

Le profil léger de SVG indique 2 409 soumissions au routeur, autant pour les experts, 607 ms dans le CLIP. Avant choix des modifications, reprendre seulement la sonde à compteurs par étape sur le même cas S0-SVG, S0-image et sur les documents longs par huit de S0-emb, car la sonde légère ne distingue pas les noyaux. Binaire combo1-metal, TB_PROFILE_STAGES=1. Exiger les mêmes SHA et contrôles que la référence B. Les durées décomposées n’incluent pas le coût intégral du processus.

**s0-dsvg.** [Profil détaillé](data/s0-dsvg.jsonl), même signature que S0. Temps instrumentés des étapes 8995.7 ms. svg_sam_rel_attn_d64_global128 1595.38 ms (17.73 %), svg_gemm_bf16 1454.44 ms (16.17 %), svg_lm_router 1329.30 ms (14.78 %), qmv_coal16 903.60 ms (10.04 %), svg_lm_attn_d128 829.21 ms (9.22 %), svg_clip_attend 610.60 ms (6.79 %), svg_lm_head 527.87 ms (5.87 %), qmm 318.40 ms (3.54 %), svg_sam_rel_attn_d64 206.35 ms (2.29 %).

**S0-demb r0.** Diagnostic interrompu après le retour du processus 0, l’analyseur attendait deux événements. Le vrai bridge fournit loading, ready, embeddings. Relire les trois événements et le fichier de compteurs déjà produits, sans relancer la puce. Le profil de diffusion n’a pas encore commencé.

**s0-demb.** [Profil détaillé](data/s0-demb.jsonl), même signature que S0. Temps instrumentés des étapes 257.0 ms. emb_gemm_mpp 162.86 ms (63.38 %), emb_attn 57.16 ms (22.24 %), emb_matrix_to_half 14.61 ms (5.69 %), emb_silu_mul 11.63 ms (4.52 %), emb_rmsnorm_f32 4.77 ms (1.86 %), emb_rmsnorm 2.67 ms (1.04 %), emb_shortconv 2.50 ms (0.97 %), emb_rope 0.65 ms (0.25 %), emb_gather 0.10 ms (0.04 %).

**s0-dimage.** [Profil détaillé](data/s0-dimage.jsonl), même signature que S0. Temps instrumentés des étapes 24127.6 ms. qd_exl3_qmm_w4 9801.92 ms (40.63 %), qd_img_attn 6493.34 ms (26.91 %), qv_conv2d 3760.21 ms (15.58 %), qd_qknorm_rope 937.81 ms (3.89 %), qd_had_out 815.50 ms (3.38 %), qd_had_in 721.73 ms (2.99 %), qte_q4_gemm 626.70 ms (2.60 %), qd_silu_mul 284.16 ms (1.18 %), qd_gated_res 216.12 ms (0.90 %).

## M5-S1 — Routeur et vision d’Unlimited-SVG

**Avant prototype, 11 h 01 CET.** [S0 détaillé](data/s0-dsvg.jsonl) impute 1 329 ms au routeur, principalement séquentiel sur 64 experts. L’attente des 2 409 groupes suivants (1 675 ms) dépasse leur durée GPU (1 288 ms). Le CLIP prend 610 ms pour la même taille en 24 couches. Conserver l’ordre SIMD et l’addition FP32 exacte. Contrairement à N15, on compare aussi les vecteurs et les caches. Les chemins génériques restent disponibles pour les formes non couvertes.

- S1a. Projeter les 64 experts sur huit groupes SIMD, huit accumulateurs, puis dans le premier groupe sélectionner les six experts avec la somme de softmax dans l’ordre des indices. À probabilité égale, toujours le plus petit index. À une seule ligne et une seule affectation à l’expert, utiliser directement le vecteur normalisé, l’unique index étant 0. Témoin de forme, oracles au même poids dans l’ancien shader (scores, indices, sorties sentinelles, égalités, grande dynamique, longueurs de 1 à 128, variations k). Uniquement les largeurs supportées. Affiner ensuite le regroupement des soumissions si les mesures le justifient.
- S1b. Sur le CLIP commun du prototype et de la production, par groupe de 32 traiter quatre requêtes de la même tête en parallèle avec des accumulateurs séparés, comme [N71 pour la diffusion](../2026-12-26/nightshift/EXPERIMENTS.md). Réutiliser K et V sans modifier l’ordre des réductions, traiter la dernière ligne isolée de 1025 et les comptes de 2 à 1025. Contrôle du point d’entrée de production, réponses complètes du CLIP sur 5 et 1025 positions, DeepEncoder réel 2048 et caractéristiques 1057 × 1280 entières comparées sur les mêmes pixels, tests synthétiques sur les résidus.
- Référence S1ref = B, oracles supplémentaires sans changement de production. Vérifier également l’entrée native A pour l’absence de régression transversale. Relevés par SHA-256 des scores FP32 complets et des caches K/V FP16 actifs des douze couches, à tailles de préfixe 1, 3, 127, 128, 129 et image 1060, suites forcées et gloutonnes. Aucune valeur non finie, aucun changement de scores admis. Tests de mutation du noyau et de l’index. Mode dégradé explicite si une étape doit être isolée. Vérification des indices et tuiles par CBMC.
- Avant les benchmarks, appeler les CLI sur l’image S0 et vérifier le rendu, l’arrêt, le texte et les pixels. Puis comparer le groupe exact à A, même moteur en release, `tools/inference/bench_media_generation.py svg --pairs 3 --cancel`, deux ordres, sans vider les caches et avec première paire séparée, limite 12 288 jusqu’à EOS, T=0, p=1, seed 42. Suivre les temps de préfill et de génération de l’événement done et la durée totale séparément. Éventuelle sonde par étapes uniquement en diagnostic. Garder la qualité antérieure. Il n’existe pas d’assistant de décodage compatible dans le cache local pour ce modèle.

**S1ref vision.** 3/3 tests physiques CLIP et DeepEncoder. [Empreintes](data/svg-checks.txt) dont 5 411 840 octets de l’image témoin. Pour les contrôles du décodeur, lire ces mêmes caractéristiques dans les deux références et les candidats.

**S1ref scores.** 1/1 sur les 18 lignes et 12 couches du témoin B. Les 18 empreintes concernent le préfixe, un token glouton puis le token 467 imposé.

**S1base.** 1/1 sur le moteur de départ avec le seul ajout de l’oracle S1. Égalité A/B sur 2 327 040 FP32 et 268 001 280 octets de clés/valeurs actives. Les sources de test sont identiques, les sources moteur différentes. [Empreintes de référence](data/svg-checks.txt).

## M5-I1 — Projection EXL3 dans Qwen-Image 2.1 Turbo

**Avant prototype.** [S0-dimage](data/s0-dimage.jsonl) impute 9,80 s sur 24,13 s, soit 40,63 %, à qd_exl3_qmm_w4, devant l’attention et le décodeur VAE. Partir du témoin B sans reproduire la tuile 8 de N102. Reprendre le principe de M4c/L1, huit tuiles K16 consécutives du flux 4 bits dans une banque K128 en mémoire de groupe (deux banques, 16 Kio en tout), un seul appel de matmul2d MPP par 128 composantes, conserver 4 SIMD et la géométrie des sorties et le format du codebook. N’utiliser cette variante que pour les lignes d’image « wide » 256 et plus, colonnes et dimensions K validées, le texte garde sa forme. Pas de changement du bruit initial, des étapes ou de précision.

- Éprouver le noyau réel de production en comparant avec le témoin séquentiel sans le retraiter comme une preuve arithmétique. Entrées one-hot pour tester l’ordre, répartition pseudo-aléatoire déterministe et valeurs signées, deux codebooks. Vérifier des produits 128/4096/12288 sur des lignes pleines et partielles par rapport au groupe 256, masques et garde, parité bit à bit sans NaN ni infini. Mutation du décalage d’une tuile. Contrat CBMC sur les positions et le chargement à partir des formules du shader. Confronter à la signature de toutes les étapes de diffusion si possible et au rendu réel de S0 avant vitesse.
- Pilote de production `bench_media_generation.py image --model "$IMG" --aux "$AUX" --pairs 2` avec témoin B, ordre alterné, mêmes paramètres de S0, 512×512, huit étapes et graine 42, PNG et rendu exacts. Distinguer débruitage, encodeur de texte, VAE, pic mémoire, total. Une mesure de vitesse n’implique aucune modification du moteur de conversation. Affiner l’adaptation en cas de régression ou d’absence de gain.

**S1a composant.** 1/1 sur 24 formes, scores et identifiants identiques à l’ancien shader. Égalités et sentinelles vérifiées.

**S1a réel.** 1/1, les 18 scores complets et les 268 001 280 octets de cache actif sont identiques à A et B. Le test de mutation portera sur le départage des ex æquo du nouveau routeur.

**s1a-route mutation.** Test négatif 0/1 après `s/uint best = simd_min/uint best = simd_max/` dans la copie instrumentée. Retour à la source vérifiée puis contrôle affecté.

**s1a-route restauration.** 1/1 sur le candidat restauré.

**S1b CLIP.** 1/1 sur 11 longueurs de 2 à 1025, comparaison de tous les bits contre l’ancienne opération par requête et contrôle des limites du tampon.

**s1b-clip mutation.** Test négatif 0/1 après `s/if (base+j<n) out/if (base+j+1u<n) out/` dans la copie instrumentée. Retour à la source vérifiée puis contrôle affecté.

**s1b-clip restauration.** 1/1 sur le candidat restauré.

**S1b vision.** 4/4 dont l’oracle synthétique et le vrai CLIP, trois fichiers de TL et DeepEncoder identiques à B. Utilisation des sorties du nouveau chemin pour l’essai sur les scores.

**S1a+b.** 18/18 lignes du décodeur avec les nouvelles caractéristiques. Contrôles de l’oracle sur le vrai modèle, cache et scores inchangés.

**S1b CLI.** Les deux commandes, release et profil par étape donnent la même signature de texte, de SVG, de rendu, le même nombre de tokens et l’arrêt EOS que S0. [Compte rendu](data/s1b-svg.jsonl).

**s1b-pairs SVG.** [Événements et sorties](data/s1b-pairs.jsonl), 8 documents terminés à 210 tokens, 2 annulations contrôlées. Fichiers et BGRA identiques, pression max 1. base → s1b.
- cold, 1 paire(s) · encode_ms 4541.58 → 4023.70 (-11.40 %) · prefill_ms 837.35 → 790.29 (-5.62 %) · decode_ms 4615.82 → 3343.48 (-27.56 %), 210 tokens rapportés à la durée 45.50 → 62.81 t/s · wall_ms 10576.13 → 8508.34 (-19.55 %) · process_peak_mib 4229.18 → 4229.24 (+0.00 %)
- relaunch, 2 paire(s) · encode_ms 4529.39 → 4059.64 (-10.37 %) · prefill_ms 839.08 → 789.66 (-5.89 %) · decode_ms 4619.40 → 3336.72 (-27.77 %), 210 tokens rapportés à la durée 45.46 → 62.94 t/s · wall_ms 10435.74 → 8515.52 (-18.40 %) · process_peak_mib 4229.70 → 4229.26 (-0.01 %)
- recovery, 1 paire(s) · encode_ms 4492.13 → 4040.13 (-10.06 %) · prefill_ms 837.43 → 790.65 (-5.59 %) · decode_ms 4621.53 → 3330.78 (-27.93 %), 210 tokens rapportés à la durée 45.44 → 63.05 t/s · wall_ms 10261.10 → 8471.49 (-17.44 %) · process_peak_mib 4229.05 → 4229.05 (+0.00 %)

**S1 analyse.** Le profil de [S1b](data/s1b-svg.jsonl) recense 5 961 commandes comme S0. Temps instrumentés, ancien routeur 1 329,3 → 21,9 ms, CLIP 610,6 → 154,6 ms et gather 81,7 → 49,7 ms. Ces réductions ne s’ajoutent pas aux chronos de production. Qualité et gain global validés sur le cas de N15, intégrer sous réserve des vérifications de limites. Deuxième axe possible pour la durée globale, les synchronisations séquentielles.

**I1a composant.** 2/2 dont 26 combinaisons de formes et de codebook (vecteurs one-hot et denses), sorties et gardes inchangées. Mutation proposée uniquement pour le calcul des adresses K128 de word1.

**i1a-qmm mutation.** Test négatif 0/1 après `s/word1\[n\] = (k_tile \*/word1[n] = ((OP_K == 128u ? (k_tile ^ 1u) : k_tile) */` dans la copie instrumentée. Retour à la source vérifiée puis contrôle affecté.

**i1a-qmm restauration.** 1/1 sur le candidat restauré.

**I1 contrôle avant pilote.** Deux builds de sonde de B et I1a. Les seuls ajouts après l’attente du pas d’Euler sont la lecture finie des 65 536 valeurs du bruit et des 65 536 valeurs du latent et la sortie de leur empreinte pour les huit pas. 512, seed 42, prompt S0. Comparer les 16 vecteurs et les pixels du VAE aux références S0. Recompiler le binaire sans sonde avant le pilote.

**I1 sonde r0 bloquée.** Blood signale use_after_move sur la construction [b_noise,b_lat] dans la seule sonde, pas de binaire et aucun calcul lancé. Reprendre par une fonction prenant chacun des deux tampons en emprunt, même test et même ordre des 16 vecteurs.

**i1ref-probe.** [16 vecteurs finis et empreintes des fichiers](data/i1-latents.txt), rendu conforme à S0.

## M5-E1 — Entrées partagées de l’attention LFM2.5 Embedding

**Avant prototype.** [N12, N16 et N76](../2026-12-26/nightshift/EXPERIMENTS.md) ont mis en évidence une dépendance aux arrondis FP32 et une pénalité sur les longs documents. [S0-demb](data/s0-demb.jsonl) impute 57,16 ms à l’attention pour huit documents longs. Sur le 350M, 16 têtes de requêtes se partagent 8 paires de têtes K/V, 64 colonnes. Calculer les deux têtes voisines d’une même ligne au sein du même groupe SIMD de 32, sans modifier la géométrie des masques, la somme, les arrondis volatiles de N16 ni le format de stockage. Autres formes et largeurs SIMD inchangées.

- Tests. Reprendre N16 contre sa branche historique (1, 31 et 295 tokens dans une même requête, longueurs disjointes). Couvrir les compteurs d’envoi, tous les restes, les bornes de forme et le repli 64 threads, la sélection correcte du second groupe de 32, BF16 et FP16. Mutation du décalage d’une tête. CBMC sur les adresses. Aucun autre changement dans la projection et la normalisation. Avant le pilote, validation au travers du bridge réel de B et de E1 sur le cas long et le court, en exigeant mêmes SHA de vecteurs, nombres de tokens et classements.
- Banc `bench_media.py embed --context-length 512 --pad 20 --pairs 4 --repeat 2` et deux ordres, même secteur. Vérifier les 6 lots de S0, cosinus, verdicts et empreintes exactes, vérifier aussi les rangs réels sur le banc bilingue de N75. Examiner régressions et sonde réelle par étape. Évaluer les coûts de lancement, le temps par document et la mémoire séparément.

## M5-S2 — Soumissions de la boucle du décodeur SVG

**Avant prototype.** [S1b](data/s1b-pairs.jsonl) garde les 5 961 commandes de S0, alors que le coût du routeur est passé à 21,9 ms. Le CPU doit toujours consommer la décision des experts avant de les encoder. Les autres attentes sont-elles nécessaires ? Conserver le même ordre de dispatch et les vérifications d’erreur de chaque commande. Encoder les calculs des experts et l’attention de la couche suivante jusqu’au prochain routeur au sein d’une même soumission. Le début et la fin englobent respectivement l’embedding et la tête finale. Aucun changement de pointeur actif, d’ordre des accumulations, d’allocation de cache ni de décision d’argmax. Le CPU ne touche aux listes d’affectation qu’après l’attente de la commande précédente. Respecter les modèles à couches denses, la dernière couche et les chunks sans logits. Variante S2a combinée avec S1b.
- Rejouer uniquement les 18 lignes et états S1, plus les 48 votes réels de svg_lm_metal_tests.blood et les limites logiques de la boucle. Contrôler le nombre d’attentes par sonde légère, comparer le SVG, le texte et le rendu complet à S0, puis pilote contre S1b et A si la composition apporte un gain. Banc N15 avec limite complète, 2 paires de relances, pas de sortie raccourcie, exercices d’annulation. Contrôle du chemin et des couches par mutation et CBMC borné, sans confondre l’ordre des appels et les garanties du pilote Metal.

**i1a-probe.** [16 vecteurs finis et empreintes des fichiers](data/i1-latents.txt), rendu conforme à S0. Empreintes du bruit et du latent identiques à B à chaque pas.

**I1a pilote.** [2 paires AB/BA](data/i1a-pairs.jsonl), quatre PNG identiques octet par octet au rendu de S0, pression max 1. B → I1a. · wall_ms 24387.77 → 23580.14 (paires -2.57 et -4.05 %) · text_and_step1_ms 3701.10 → 3600.59 (paires -1.99 et -3.44 %) · denoise_ms 16563.78 → 15726.86 (paires -4.93 et -5.17 %) · vae_and_png_ms 4085.66 → 4092.01 (paires +0.43 et -0.11 %) · process_peak_mib 4002.16 → 4003.06 (paires +0.04 et +0.00 %). denoise_ms couvre les étapes 2 à 8 uniquement.

**E1a composant.** 8/8 tests avec Metal, deux précisions, contrôle des géométries et égalité avec la voie à 64 threads.

**e1a-attn mutation.** Test négatif 0/1 après `s/ulong first = (ulong(row) \* hq + 2u\*h)/ulong first = (ulong(row) * hq + h)/` dans la copie instrumentée. Retour à la source vérifiée puis contrôle affecté.

**e1a-attn restauration.** 1/1 sur le candidat restauré.

**S2a cache.** 1/1 sur les 18 lignes et 12 couches, mêmes états, 2 327 040 scores et résultats identiques à A, B et S1b.

**S2a séquences.** 1/1 aux deux sources S1b et S2a, 16 et 32 tokens gloutons témoins identiques. Mutation de la couche des experts après la première décision.

**s2a-loop mutation.** Test négatif 0/1 après `s/m.layers\[next-1\], rows/m.layers[0], rows/` dans la copie instrumentée. Retour à la source vérifiée puis contrôle affecté.

**s2a-loop restauration.** 1/1 sur le candidat restauré.

**S2a CLI.** Texte, sortie réelle de 210 tokens, fichier, arrêt et rendu identiques à S0, sonde légère seulement, [traces](data/s2a-svg.jsonl). Mesurer 2 paires dans les deux sens face à S1b et A, cas de N15, reprises déjà contrôlées dans S1, réexercer l’annulation par la validation finale si le candidat est retenu.

**s2a-pairs SVG.** [Événements et sorties](data/s2a-pairs.jsonl), 6 documents terminés à 210 tokens, 0 annulations contrôlées. Fichiers et BGRA identiques, pression max 1. base → s2a.
- cold, 1 paire(s) · encode_ms 4513.53 → 4070.85 (-9.81 %) · prefill_ms 840.85 → 768.96 (-8.55 %) · decode_ms 4634.53 → 2947.36 (-36.40 %), 210 tokens rapportés à la durée 45.31 → 71.25 t/s · wall_ms 10564.10 → 8095.07 (-23.37 %) · process_peak_mib 4228.99 → 4229.14 (+0.00 %)
- relaunch, 1 paire(s) · encode_ms 4508.39 → 4083.86 (-9.42 %) · prefill_ms 843.01 → 775.78 (-7.97 %) · decode_ms 4630.50 → 2979.20 (-35.66 %), 210 tokens rapportés à la durée 45.35 → 70.49 t/s · wall_ms 10290.15 → 8144.77 (-20.85 %) · process_peak_mib 4229.22 → 4229.18 (-0.00 %)

**S2a décision.** S1b 5 961 commandes et autant d’attentes, S2a 3 122 commandes et attentes, mêmes 288 490 dispatches. Seules les commandes avant décision CPU et à la fin de chaque chunk restent. Deux paires dans les deux sens, décodage S1b 3 349 et 3 352 ms contre S2a 2 947 et 2 979 ms, chaque gain dépasse 11 %. Rendu et cache inchangés. Conserver la composition S1a+b et S2a, reprise après annulation à vérifier sur l’artefact final.

**E1 bilingue, adaptation du protocole avant le test.** La CLI bilingual.py exige que le témoin porte le nom de l’ancien moteur et lance son protocole si on l’utilise. Conserver les deux lancements Blood natifs. Utiliser une copie jetable du script de N75 dans laquelle seule la désignation du témoin devient arm.label == "combo1", y compris dans la validation des arguments et les clés de référence du rapport. Ne changer ni données ni critère. Exiger en outre l’identité des vecteurs de la paire, 256 décisions vérifiées. Pour la sonde de huit textes longs, vérifier l’empreinte au regard de S0 avant les chronos.

**E1 bilingue r0 interrompu.** La copie du script n’a pas résolu le corpus relatif fixtures/embedding_topics.tsv dans son répertoire temporaire. Pas d’inférence exécutée ni de résultat. Reprendre en fournissant la fixture originale à la copie, empreinte vérifiée, paramètres et critères conservés.

**E1a bilingue.** [Vecteurs et 256 décisions](data/e1a-bilingual-r1.jsonl) de l’application native identiques aux deux bras, SHA des 192 vecteurs identique.

**E1a sonde interrompue au dépouillement.** La copie du lanceur réutilisait le parseur r0 de S0-demb, exécution achevée avec trois événements, analyse refusée. Appliquer le lecteur corrigé de S0-demb aux données locales sans relancer le test. Comparer les vecteurs au témoin avant d’interpréter les traces.

**e1a-demb.** [Profil détaillé](data/e1a-demb.jsonl), même signature que S0. Temps instrumentés des étapes 234.3 ms. emb_gemm_mpp 162.32 ms (69.28 %), emb_attn 35.09 ms (14.98 %), emb_matrix_to_half 14.50 ms (6.19 %), emb_silu_mul 11.60 ms (4.95 %), emb_rmsnorm_f32 4.76 ms (2.03 %), emb_rmsnorm 2.78 ms (1.19 %), emb_shortconv 2.45 ms (1.05 %), emb_rope 0.67 ms (0.29 %), emb_gather 0.11 ms (0.05 %).

**E1a pilote.** [4 paires AB/BA](data/e1a-pairs.jsonl), 76/76 comparaisons de vecteurs, rangs et nombres de tokens identiques, cosinus minimal 1, pression 1. Médianes en ms à chaud sur 8 mesures par forme, variation médiane entre mesures appariées. short-1 7.97 → 7.79 (+0.16 % apparié) · short-4 10.34 → 10.27 (-0.84 % apparié) · short-8 13.65 → 13.50 (-1.21 % apparié) · long-1 34.67 → 31.90 (-8.03 % apparié) · long-4 141.33 → 127.35 (-9.89 % apparié) · long-8 245.44 → 223.21 (-9.07 % apparié). Pic processus maximum (phys_footprint) 978.05 → 978.11 Mio.

**E1a, I1a, S2a et antécédents S1a/b, qualification et décision.** CBMC 6.11.0, contrôles et objectifs atteints respectivement 77/77 et 5/5, 91/91 et 6/6, 67/67 et 9/9. Aucun résultat inatteignable signalé. Modèles C rattachés aux expressions contrôlées dans [l’attention](../../../tools/proofs/verify_embed_attention.sh), [le QMM](../../../tools/proofs/verify_qimg_qmm.sh) et [le décodeur SVG](../../../tools/proofs/verify_svg.sh). Ils bornent les index de têtes, de banques et de routeurs et la partition des commandes sur 12 couches. Ils ne traitent ni l’ordre réel des opérations GPU ni l’arithmétique flottante. Qualité validée dans les cas exécutés, gains sur les longues entrées E1, la diffusion I1 et le dessin S2. Courts E1 indécis. Variantes intégrées dans le worktree et le registre CI, primitives de référence conservées pour les tests. Les répétitions limitées I1/S2 motivent un contrôle dans l’app empaquetée.

## M5-F4 — Suite hôte et vérification de l’assemblage

**Avant essai.** Nouvelle composition F1 et variantes hôte C1/H1, D4b, D5 et B2a depuis B0. Hypothèse de B0, les gros tests de catalogue et de fixtures du harnais expliquent une partie sensible du temps et du pic RSS de la suite Desktop, et la réduction ne doit pas masquer un test manquant. Qualifier la version exacte du worktree, sans publication. Priorité à la correction et à la complétude, temps de build, RAM et tests documentés séparément. Étalon B0 à chaud dans [b0-host.txt](data/b0-host.txt) et logs temporaires b0warm. Même hôte, secteur, aucune mesure d’inférence ou autre compilation simultanée.

- Procédure de .github/workflows/ci.yml, Blood 0.0.24, dépendances du manifeste inchangées. actionlint et shellcheck, py_compile des sources, Ruff sur les 9 fichiers Python de la campagne et mypy 2.5.0, contrôles --frozen dans les deux packages. Inventaire des versions et des diagnostics en cas de différence avec le runner. Aucun lancement des modèles Cyber.
- ci_suite.py python sur les huit répertoires dont tools/proofs, ci_suite.py engine et server --guard et desktop app/ --guard. BLOOD_NO_VERDICT_CACHE=1, cache du compilateur autorisé. Vérifier les compteurs d’exécution. Mesure à chaud après la première suite, /usr/bin/time -lp, BLOOD_TEST_PROFILE=1 et rapport des tests lents, mêmes options que B0. Aucun seuil de gain a priori. Tests ASan et UBSan de CI complétés des fonctions directement modifiées, shim Metal sous Clang, vérification de propriété de Qwen.
- tools/proofs/check_results.py symbolic (CrossHair et Z3 avec l’environnement de la campagne précédente et bibliothèques épinglées à vérifier), puis bounded (CBMC 6.11.0). Nouveaux contrôles et extractions intégrés, y compris Q6 et N11. Exiger les assertions et témoins du registre. Vérifier les erreurs et les modifications de forme au lieu d’abaisser le seuil. Bornes et abstractions des scripts, aucune assimilation à une preuve du GPU ou de Blood. Si un correctif est nécessaire, reprise du seul périmètre affecté et conservation des échecs. Version installée, CI distante et éventuel paquet traités séparément.

**Périmètre F4.** Inclure dans l’assemblage les candidats Q7b, P1b, S2a, I1a et E1a postérieurs à F1, et leurs nouveaux tests et harnais. La suite engine est celle du script de CI et les contrôles avec checkpoints sont comptés séparément.

**F4 sources.** Versions et dépendances des preuves épinglées, actionlint, shellcheck, py_compile, Ruff format et check sur 9 modules, git diff --check, Blood check --frozen et verrous réussis (log local f4-quality).

**F4 mypy.** mypy 2.5.0 CPython 3.12, imports suivis en mode silent, neuf modules réussis.

**F4 Python.** Huit suites terminées sans saut ni échec (f4-pys.txt), y compris tests des erreurs de rapport des preuves et des protocoles d’inférence.

**F4 engine r0 interrompu.** Les 374 tests ont été exécutés, 371 réussis et 3 échecs (grouped.blood ligne 2259, mpp_m128_tests.blood ligne 398 et nano_long_tests.blood ligne 432). Le rapport est dans .bench/log/f4-engine.log. Inspecter ces trois assertions sur les listes d’experts et le routage DSA après G1 et N6 avant toute adaptation. Poursuivre les contrôles hôte indépendants en premier.

**F4 server.** Suite complète ci_suite.py, verdicts non mis en cache et compteurs stricts.

**F4 desktop.** Suite complète ci_suite.py, verdicts non mis en cache et compteurs stricts.

**F4-r1 avant correctif.** Les trois échecs viennent de contrôles littéraux devenus obsolètes. Les deux tests de pas imposent l’ancienne boucle scalaire, remplacée en G1 par un préfixe exclusif en groupes de 32, validé par grouped_lists_tests. Le test DSA cherche une addition avant borne déplacée en N10 dans NanoBatch.mqa_store, appelé aussi bien depuis mqa_batch que la tête MTP. Le garde utilise désormais base_pos > NANO_DENSE_CONTEXT - n après nano_pf_t, avec 1 ≤ n ≤ 32. Adapter les trois contrats de source pour contrôler le même pas, le rang stable, la fin partielle et le partage du garde sans débordement. Compléter l’oracle GPU avec les deux caches MQA, limites exactes et refus au-delà de 2 048, même si les tampons sont trop grands. Pas de changement du code de production. Vérifier la détection d’une mutation du garde dans une copie, relire les listes Metal au pas 1 024, exécuter les contrôles ciblés et la suite moteur corrigée.

**F4 hôte à chaud.** Rapport --slowest 20 généré sur tout app/ avec la même garde que B0. Détail et comparaison à suivre.

**F4-r1 test MQA interrompu.** 0/1, erreur Metal avant lecture des résultats, sans exécution des contrôles suivants. L’API write_f32/read_f32 prend des décalages en éléments. L’oracle passait des octets, soit quatre fois l’adresse visée. Corriger l’oracle pour utiliser 256 éléments par ligne, puis reprendre les contrôles r1 restants sans modifier le kernel. Bilan provisoire de l’hôte hors engine, 182 tests Python, 107 serveur et 693 Desktop réussis, deux passages sur Desktop. À chaud 36,33 → 23,02 s avec 6 tests de plus, RSS maximal 4 253 270 016 → 2 218 967 040 octets.

**F4-r2 MQA.** 1/1 sur les lignes finales, les deux tampons, sentinelles et refus de débordement.

**f4r2-bound mutation.** Test négatif 0/1 après `s/if base_pos > NANO_DENSE_CONTEXT - n {/if base_pos > NANO_DENSE_CONTEXT - n + 1 {/ ` dans la copie instrumentée. Retour à la source vérifiée puis contrôle affecté.

**f4r2-bound restauration.** 1/1 sur le candidat restauré.

**F4-r2 listes.** 1/1 oracle Metal des listes pour les deux appelants en 15 tailles jusqu’à 1 024, extrémités inutilisées intactes.

**F4 engine r1 interrompu.** 374/375, les trois cas d’origine passent. Le quatrième contrôle merge_v11_tests.blood:190 ne lisait en réalité que le littéral du test grouped.blood qui existait encore en r0. Vérifier directement les constantes MSL de production, y compris les deux accès en lecture et l’absence du petit pas. Reprendre uniquement la suite moteur suivie des contrôles F4 indépendants.

**F4 engine.** Suite complète ci_suite.py, verdicts non mis en cache et compteurs stricts.

**F4 symbolique.** Contrats CrossHair enregistrés confirmés, Z3 sur les 136 paires taille/index de classement. Domaines et assertions du registre de tools/proofs.

**F4 borné.** Inventaire complet exigé et terminé par check_results.py bounded, aucune propriété ou couverture enregistrée en défaut. Domaines des scripts pour le code extrait et les modèles C, aucune preuve du comportement GPU.

**F4 propriété.** Défaillances simulées du constructeur Qwen4 MTP et contrôle du shim de durée de vie Metal sous ASan et UBSan réussis.

**Bilan partiel F4.** Suite engine sans sélection 375/375 en 4,36 s au r2. Les tests dont les variables Metal ne sont pas présentes passent sans charger les poids, comptés à part. CBMC 37 harnais, 7 812 propriétés enregistrées et 592 objectifs de couverture atteints. 30 contrats CrossHair sur 10 cibles, 136 cas Z3, simulation des échecs du constructeur Qwen et shim ASan/UBSan réussis, avec 5 avertissements d’API Metal obsolètes dans le shim historique. ASan Desktop r0 205/206, échec dans transport_tests.blood:607 sur le statut 3, aucun diagnostic de violation mémoire. Les autres sélections ASan/UBSan n’ont pas encore démarré.

## M5-D6 — Statut final du sous-processus du moteur

**Avant essai.** Le contrôle F4 sous ASan a révélé une course possible sur le transport des tests avec un véritable enfant. Les deux fichiers concernés n’ont pas changé par rapport à A. À EOF, la première attente non bloquante peut renvoyer « toujours vivant ». Le poll suivant récolte le statut mais le jette. Le test suppose au contraire que la fermeture de stdout garantit le succès immédiat de waitpid. Contrairement à la fixture de signal N05, ne pas introduire de temporisation dans le traitement du moteur ou de boucle active. Reproduire sur la révision actuelle en séparant fermeture et sortie via un signal de fichier jetable, avec attente bornée et vérification de l’état intermédiaire, du code de sortie et de la fin de vie de l’enfant. Si confirmé, mettre à jour le diagnostic provisoire lors du poll qui récolte le statut, préserver les autres erreurs et le contrat de close. Conserver les assertions des codes 3 et 7, faire attendre le test jusqu’à ce que le fils soit récolté. Tester d’abord sous garde, puis reprendre la sélection ASan et UBSan de F4 et la suite Desktop affectée. Aucun changement de chemin Metal, pas de mesure de débit prévue.

**D6 reproduction.** Cas de contrôle sur l’implémentation initiale avec EOF et enfant toujours vivant. Une fois le fichier témoin de sortie créé, le fils est bien récolté, son code 11 n’est pas propagé. Échec attendu 0/1 à transport_tests.blood:623 dans d6-red.log. Corriger le résultat du second poll sans attente supplémentaire, le test doit aussi préserver un diagnostic déjà remplacé.

**D6 après correction.** 1/1 fils à sortie différée, code final 11 et préservation de l’erreur spécifique, plus 1/1 sur les codes 3 et 7. Aucune attente ajoutée dans le transport. Le code est précisé lorsque le poll récolte le statut.

**F4 asan.** Suite des chemins de CI élargie aux modules touchés, sans omission dans la sélection Desktop et API serveur. Les décomptes sont consignés dans le bilan.

**D6 preuve avant contrôle.** Ajouter à verify_desktop_runtime.sh l’extraction du garde qui remplace l’erreur provisoire sur le chemin après EOF. Hypothèses explicites, une valeur de retour de waitpid déjà décodée et un test d’égalité des messages correct. Sur tous les masques d’état et pid de 32 bits, vérifier que le raffinement du diagnostic concerne uniquement le cas provisoire récolté et laisse toutes les erreurs plus spécifiques intactes, avec témoins. Refaire le contrôle lié dans le registre, les vérifications statiques et tests Python de ce registre. Ni l’OS ni le planificateur ne sont modélisés.

**F4 ubsan.** Suite des chemins de CI élargie aux modules touchés, sans omission dans la sélection Desktop et API serveur. Les décomptes sont consignés dans le bilan.

**F4 desktop.** Suite complète ci_suite.py, verdicts non mis en cache et compteurs stricts.

**F4 hôte à chaud.** Rapport --slowest 20 généré sur tout app/ avec la même garde que B0. Détail et comparaison à suivre.

**D6 contrôle.** L’extraction du garde et le modèle d’un seul poll passent CBMC avec 29/29 et 14/14, trois nouvelles propriétés et trois nouvelles couvertures par rapport au contrôle F4. Registre mis à jour, nouveau résultat vérifié directement par bounded_counts, Ruff, shellcheck, 6/6 tests du registre et Blood check --frozen. Cumul des contrôles inchangés de F4 et de D6, 37 harnais, 7 815 propriétés, 595 couvertures.

## M5-F6 — Composition finale et vérification sur le paquet

**Avant essai.** B = combo1 qualifié en F1/F2. C = sources actuelles, Q7b sur les cycles Qwen, P1b sur le classement partagé, S2a avec S1a et S1b sur SVG, I1a sur la diffusion et E1a sur les embeddings en plus de B. Seuls des tests et documents ont évolué depuis ces intégrations. Hypothèse à vérifier, le classement top-k exact et le plafond adaptatif peuvent coexister sans dégrader les résultats et le gain reste observable dans le binaire distribué dans le dossier local. Aucun changement de poids, de contexte, de graine ou de longueur dans une paire. Une seule inférence ou autre charge importante à la fois, secteur et garde de M5-00.

1. Produire un moteur de contrôle C, `make lfm3 LFM3_BIN=.bench/bin/combo2`, conserver la liste et les empreintes des fichiers, comparer la production aux sources des essais élémentaires. Tester sur C le classement P1b, Q7b à 8 192, l’oracle de tirage et le tour complet de l’anneau Muse de F1b. Les autres contrôles visent l’artefact exact de F5. Si les SHA diffèrent, examiner les UUID et signatures des deux Mach-O, et contrôler le paquet en propre. Pour chaque famille, contrôler la sortie CLI et l’oracle du bridge avant les vitesses. `check_acceleration.py` sur LFM3, Qwen4 normal et Nano. Réponses, cache, arrêt, nombres de tokens et emploi réel de l’assistant. Pour Muse, contrôle conversation AR/×7 par `bench_muse.py` sur code et français à 0,7, avec réutilisation, sans approximation.
2. Sur l’exécutable de F5, vérifier SVG terminé, annulation à 16 et reprise, Qwen-Image Turbo 512×512 8 étapes, embeddings et 256 décisions FR/EN, par rapport aux références S0 et E1 de même empreinte. Les cas limités à une vérification d’intégration n’estiment pas la vitesse.
3. Confirmation de bout en bout, A de M5-00 face à l’artefact de F5. Utiliser `bench_trellis.py` puis `bench_pairs.py --strict`, mêmes règles que F2. Deux paires AB et BA, préchauffage séparé, contexte 2 048 (8 192 pour LFM3 AR), top-k 40, température explicitée ci-dessous. Le bras A en mode AR sert de référence pour l’activation du tirage avec assistant. Les modes identiques mesurent l’optimisation à réglage constant. Variantes et coûts de mémoire à distinguer. En cas de dérive, conserver ces chiffres comme indications et les comparer aux répétitions longues de F2. Vérifier les résultats au fil de l’eau.

| ID | A → paquet | Cas de bench_trellis |
|---|---|---|
| l-ar | 0 → 0 | text:454:128:0 et text:4038:12:0 |
| l-d4 | DFlash2 ×4 → ×4 | text:454:128:0 et code:453:128:0 |
| l-s3 | AR → DFlash2 ×3 | story:0:96:0.65 et code:453:128:0.65 |
| q-m1 | MTP ×1 → ×1 | text:454:64:0 et code:1245:32:0 |
| q-s3 | AR → MTP ×3 | story:0:96:0.65, python:0:96:0.65 et code:453:128:0.65 |
| n-m2 | MTP ×2 → ×2 | text:144:64:0, code:256:64:0 et story:0:64:0 |
| m-ar | 0 → 0 | text:454:32:0 |
| m-s7 | AR → DFlash2 ×7 | text:216:64:0.7 et code:454:64:0.7 |

La tête compacte Qwen (clé 8160e75f…) reste explicitement fournie aux bras MTP, comme dans F2. L’activation de l’assistant est une option, avec ses coûts et ses limites. Les résultats F2/F3 restent attachés à leur propre binaire. Les chiffres ci-dessous décrivent le binaire empaqueté seulement lorsque son empreinte est vérifiée.

**F6 moteur.** Empreinte du [moteur de contrôle](data/builds.txt), état du [code](data/combo2-source.txt) et [fichiers sources](data/f6-sources.txt).

## M5-F5 — Application locale et contrôles de livraison

**Avant essai.** Après F1, F3 et F4, vérifier que l’artefact construit avec les dépendances épinglées embarque aussi le moteur Blood qualifié. Aucun remplacement d’application, publication, upload, ouverture du vrai profil ou changement de préférences. Différencier le banc hors écran instrumenté et cette construction standard. Environnement de polices isolé, Python 3.13, versions et SHA de tools/ci/fonts-macos.txt, priorité au cache local. Archive Pi 1.8.0 du cache vérifiée par install_pi.sh. Build `make -C desktop bundle audit PYTHON=… BLOOD=…`, vérifier par `codesign --verify --deep --strict`. Comparer les sources et les binaires par SHA-256, isoler la signature ad hoc si besoin. Reprise des contrôles CLI et smoke des modèles sur l’artefact installé dans desktop/dist seulement si le binaire diffère. Pas de mesure de performance sur un artefact non qualifié.

Intégration de Pi embarqué et du serveur avec les fixtures, registres, quantification et service HTTP selon CI, test des requêtes HTTP locales et du cache sur le serveur de test (36 requêtes, suivi des échecs et des ressources). Exercer une charge physique avec LFM3 DFlash2 sur boucle locale et vérifier l’annulation ou la reprise si le script le couvre. Contrôles natifs hors écran sur fixtures et capture simulée. Utiliser des limites d’attente et des répertoires jetables. Le DMG, la migration d’une version historique et les actions GitHub de publication ne font pas partie de cette recette locale.

**F5 construction.** Application locale produite dans desktop/dist, audit des Mach-O et vérification stricte de signature réussis. [Empreintes du paquet](data/f5-build.txt). Aucun déploiement.

**F4, bilan D6 inclus.** 694/694 Desktop sous garde puis 694/694 à chaud, 25,93 s et RSS max 3 389 620 224 octets (−28,6 % de temps, −20,3 % de RSS par rapport à B0). Les niveaux de mémoire varient entre F4 initial et D6, l’effet individuel sur la RAM reste incertain. 207/207 Desktop et 62/62 serveur avec chacun des sanitizers ASan et UBSan. [Décisions, compteurs, outils et traces des échecs](data/f4-host.txt). Le chiffre 23,02 s et 2,22 Go concerne le premier passage à chaud avant D6. Les deux tests de catalogue qui lisent les métadonnées des modèles disponibles restent inchangés, sans inférence Cyber. Aucun saut annoncé par le runner. Les tests à option de checkpoint ne prouvent rien sur le matériel tant qu’ils ne sont pas explicitement activés.

**F5 Pi.** 1/1 test d’intégration de l’application, avec Pi et le serveur du paquet et le modèle de test.

**F5 CLI.** Registres des deux points d’entrée, quantification, serve et contrôle local de l’API sans modèle réussis.

**F5 HTTP simulé.** Série de 36 requêtes et cache terminée (log local f5-stress.jsonl).

**F5 HTTP physique.** Contrôle Metal de l’API locale avec LFM3 et DFlash2 sur les binaires du paquet réussi.

**F5 capture.** Fixtures de capture et audio sous Clang ASan/UBSan, inspection nm et essai de téléchargement local terminés.

**F5 natif.** Tests AppKit, WebKit et PDF hors écran terminés.

**F6 classement.** 9/9 tests de P1b, y compris les groupes SIMD et la fusion de listes.

**F6 cycle.** 1/1 test des cycles Qwen à 8 192 sur la composition avec P1b, tête et modèle normaux. [Compteurs par rejet et acceptation](data/q7-cycles.txt).

**Bilan F5 et origine de F6.** [Recette](data/f5-host.txt), CPython 3.13.18, fonttools 4.69.1, skia-pathops 0.9.2, Pi 1.8.0. Construction locale ad hoc 18,72 s, 125 Mio disque, audit des cinq binaires Mach-O et 40 dépendances. Les SHA des exécutables diffèrent, notamment l’UUID du build indépendant et la signature du paquet. [Les 30 sections ont la même taille, adresse virtuelle et contenu](data/f5-sections.txt), sections sans stockage sur disque comparées sur métadonnées. Le diff du moteur B → C ne touche en production que les fichiers attendus, comparés octet à octet aux essais Q7b, P1b, S2a, I1a et E1a. La modification dans grouped.blood concerne le test du pas. Les essais suivants visent directement le moteur signé f79a463f2efa0c3c0008f687611a7cf4412bc0266d516bff83e6777449235fe4 via .bench/bin/packaged. Charge HTTP simulée 36/36, 18 paires et contrôle de cache, zéro échec. Contrôles réels Metal et AppKit réussis. L’app locale sous desktop/dist ne remplace aucune installation.

**F6 Muse.** 1/1 oracle de la composition, six trajectoires et scores des 137 lignes jusqu’au rebouclage puis à la continuation. Égalité stricte avec le tirage AR. Log f6-ms.

**F6 CLI LFM3.** Même SHA que A sur 128 000 scores après 512 entrées, [contrôle réel](data/logits.txt).

**packaged pack-lfm-accel.** [36/36 générations et cache](data/pack-lfm-accel.txt) à 2048 par check_acceleration.py, mêmes identifiants, arrêt, contexte assistant et longueur. Assistant de LFM3 DFlash2, neuf largeurs de 0 à 15, y compris les 128 tokens du cas de code.

**F6 CLI Qwen4 normal.** 248 320 scores finis identiques à A sur l’entrée 523.

**packaged pack-q-accel.** [12/12 générations et cache](data/pack-q-accel.txt) à 2048 par check_acceleration.py, mêmes identifiants, arrêt, contexte assistant et longueur. Tête intégrée, aucun dossier compact externe dans le HOME temporaire. Qwen4 normal exclusivement.

**F6 CLI Nano.** Même SHA que A sur 262 144 scores après 128 entrées.

## M5-F7 — Vérification app et terminal sur l’exécutable du paquet

**Avant essai.** Reprendre F3 sur le moteur signé de F5 pour vérifier les chemins P1b (tirage LFM3 et Muse), Q7b (Qwen normal, MTP demandé à profondeur 3) et le témoin Nano sans spéculation après la correction du transport. Aucun changement de production. L’écart app–terminal doit être mesuré dans le nouveau mode, et les chiffres de F3 ne qualifient pas à eux seuls cette version. D4b, D5, D6, H1 et C1 présents. Recréer la sonde d4a de F3 dans une copie à partir des sources retenues avec leur serveur privé, Pi 1.8.0 du même SHA. La sonde change uniquement les entrées synthétiques, la limite de génération du test, la graine et les relevés. Rendu Metal hors écran sous HOME jetable, GPU séquentiel avec verrou et contrôle de pression. L’outillage capture des entrées fabriquées uniquement, aucun accès aux conversations de l’utilisateur.

- Trois tours à 8 192, 128 tokens maximum par tour. LFM3 DFlash2 ×3, Qwen4 MTP ×3 (copie de la tête compacte de F6 dans le HOME de test), Muse DFlash2 ×7 et raisonnement low, tous trois en tirage 0,7, top-k 40, top-p 1 et pénalités neutres. Nano AR glouton sur le même trajet Pi que F3, les tools restent hors du domaine MTP Nano. Vérifier les activations effectives. Aucune hypothèse de rentabilité de la spéculation sur un tour court.
- Aller GUI puis terminal, retour terminal puis GUI. Rejouer les trois requêtes exactes du premier passage sans le serveur ni le rendu. Conserver la vérification stricte de f3replay sur les prompts, fins, tokens, nombres, cache, propositions, statistiques Pi propres au bon tour et origine du moteur. Le script change de SHA attendu et de version de sonde. Vérifier sur les contrôles historiques que l’ancien moteur est refusé avec les nouvelles exigences et l’absence de données ne donne pas une validation. Rapporter l’écart du débit moteur et le délai complet sur chaque tour, pression et traces de rendu. Distinguer une convention de mesure hors écran, le temps de démarrage de Pi et le coût de la génération. Si un mode n’est pas actif, ne pas l’attribuer à la spéculation.
- Référence de stabilité, notes F3 et D4b, sources ci-dessus. Délais de la garde 190 à 285 secondes par exécution. Le binaire graphique et le serveur reçoivent les sondes d’observation. Le moteur livré reste strictement le même pour la GUI et le terminal.

**packaged packaged-auto.** [15/15 générations conformes](data/packaged-auto.txt) sans variable, MTP actif aux profondeurs demandées, même tirage et sorties comparées à l’AR.

**F6 CLI Muse.** 202 048 scores finis identiques à A sur l’entrée 523.

**F7 préparation.** Les deux contrôles négatifs sont rejetés, ancien SHA et entrée absente. La copie de Pi dans le dossier privé de F3 présentait un SHA distinct de Pi re-signé dans F5. Pour F7, les ressources et Pi viennent directement du paquet via un lien privé. Sources Desktop et serveur copiées du worktree D6. Les relevés F7 utilisent les mêmes limites et vérifications que F3.

**F6 Muse.** [Conversation code et français](data/f6-real-muse.jsonl), mêmes trois réponses en AR et avec assistant, arrêts, cache et sorties également identiques à F1. Température 0,7.

**F6 SVG.** [Paquet](data/f6-svg.jsonl), 210 tokens, annulation à 16, reprise complète à 210. Fichier et pixels identiques à S0.

**F6 image.** [Paquet](data/f6-image.jsonl), mêmes 8 étapes, même fichier et pixels que S0, 512×512.

**F6 embeddings.** [Paquet](data/f6-bilingual.jsonl), identiques sur les 192 vecteurs et les 256 décisions du corpus bilingue au témoin B.

**f6-l-ar.** [4/4 paires conformes](data/f6-l-ar.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 454, 128] préfill 2184.53 → 2828.57 (+29.48 %) · sortie 100.25 → 100.49 (+0.25 %) · TTFT 235.02 → 181.70 (-22.69 %) · total 1502.01 → 1445.59 (-3.75 %) · pic 2433.95 → 2402.22 (-1.30 %)
- ['text', 4038, 12] préfill 1978.34 → 2483.97 (+25.56 %) · sortie 77.83 → 80.33 (+3.32 %) · TTFT 2074.97 → 1653.62 (-20.31 %) · total 2216.61 → 1790.72 (-19.21 %) · pic 2433.95 → 2402.22 (-1.30 %)


**f6-l-d4.** [4/4 paires conformes](data/f6-l-d4.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 454, 128] préfill 2031.32 → 2582.22 (+27.12 %) · sortie 90.34 → 115.62 (+27.99 %) · TTFT 252.71 → 198.94 (-21.28 %) · total 1658.68 → 1297.45 (-21.78 %) · pic 2895.77 → 2866.08 (-1.02 %)
- ['code', 453, 128] préfill 1953.63 → 2442.28 (+25.01 %) · sortie 166.99 → 215.45 (+29.02 %) · TTFT 264.78 → 211.93 (-19.96 %) · total 1025.39 → 801.48 (-21.84 %) · pic 2895.80 → 2866.09 (-1.03 %)


**f6-l-s3.** [4/4 paires conformes](data/f6-l-s3.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['story', 0, 96] préfill 1247.18 → 1185.83 (-4.92 %) · sortie 77.62 → 86.12 (+10.95 %) · TTFT 26.58 → 27.94 (+5.10 %) · total 1250.56 → 1131.18 (-9.54 %) · pic 2288.11 → 2866.10 (+25.26 %)
- ['code', 453, 128] préfill 2080.00 → 2429.53 (+16.81 %) · sortie 76.64 → 163.90 (+113.86 %) · TTFT 248.71 → 213.04 (-14.34 %) · total 1905.93 → 988.01 (-48.16 %) · pic 2290.22 → 2866.27 (+25.15 %)


**f6-q-m1.** [4/4 paires conformes](data/f6-q-m1.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 454, 64] préfill 282.57 → 348.87 (+23.46 %) · sortie 38.48 → 41.56 (+8.01 %) · TTFT 1855.82 → 1504.00 (-18.96 %) · total 3493.20 → 3019.94 (-13.55 %) · pic 11906.38 → 11872.32 (-0.29 %)
- ['code', 1245, 32] préfill 271.80 → 334.26 (+22.98 %) · sortie 44.86 → 48.56 (+8.23 %) · TTFT 4857.71 → 3950.89 (-18.67 %) · total 5548.81 → 4589.46 (-17.29 %) · pic 11906.48 → 11873.12 (-0.28 %)


## M5-B3 — Ordonnancement du build local complet

**Avant essai.** Après les observations B0/B2 et F5, vérifier si l’ordonnancement interne d’un seul `make` accélère la construction de l’application entière. Les cibles build, engine et server du Makefile se servent de répertoires distincts, et bundle attend la fin de ces prérequis. Les sources comme le moteur F5 sont inchangés. Aucun raccourci de validation, aucune exclusion de test ou de fichier, aucun cache de build supplémentaire. Aucun changement de réglage global ou de la CI.

- Un travail de construction à la fois, sans autre benchmark, compilation, preuve ou inférence externe. M5 24 Go sur secteur, isoler la sortie du produit F5 via `DIST_DIR`, Blood 0.0.24, mêmes dépendances sous Python 3.13.18, Pi local, `make -C desktop -j1 bundle` puis `-j2` pour activer deux tâches internes au maximum. Les builds de Blood lui-même utilisent leur parallélisme interne habituel. Garder l’audit de chaque bundle puis l’exécuter explicitement à part, après make, pour éviter de tenter de lire un fichier non généré. Conserver les bornes du garde de pression. Le RSS maximal d’un enfant n’est pas le pic cumulé d’un build.
- Avant les mesures, chauffer les deux chemins, vérifier la signature et l’audit, les mêmes sections des trois exécutables et les mêmes ressources que dans F5. Conserver les écarts éventuels de métadonnées et les examiner avant toute comparaison. Deux paires AB et BA à chaud, mêmes contrôles à chaque fois. Relever les durées, CPU utilisateur et système, pression et empreintes. En cas d’écart reproductible et utile, indiquer la commande adaptée au développement, sans imposer de parallélisme aux machines peu dotées. Les builds à froid et les performances d’inférence restent distincts.

**f6-q-s3.** [6/6 paires conformes](data/f6-q-s3.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['story', 0, 96] préfill 261.55 → 296.72 (+13.45 %) · sortie 36.39 → 38.27 (+5.18 %) · TTFT 188.09 → 166.29 (-11.59 %) · total 2798.99 → 2648.61 (-5.37 %) · pic 11173.98 → 11872.07 (+6.25 %)
- ['python', 0, 96] préfill 229.21 → 262.49 (+14.52 %) · sortie 36.58 → 44.94 (+22.86 %) · TTFT 174.96 → 153.06 (-12.52 %) · total 2771.99 → 2266.87 (-18.22 %) · pic 11174.12 → 11872.09 (+6.25 %)
- ['code', 453, 128] préfill 316.49 → 348.84 (+10.22 %) · sortie 36.13 → 56.90 (+57.50 %) · TTFT 1669.90 → 1515.28 (-9.26 %) · total 5185.41 → 3747.36 (-27.73 %) · pic 11174.28 → 11872.71 (+6.25 %)


## M5-F8 — Relecture et recette finale

**Avant vérifications.** Contrôle supplémentaire de l’assemblage après D6 et des sources utilisées par F6/F7. Le lint Blood n’est pas dans la sélection CI et des avertissements existaient dans la campagne N40 précédente. Identifier les diagnostics en cause avec Blood 0.0.24 sur les deux workspaces et la préparation moteur, sur A et C. Consulter les options de formatage de l’outil et le niveau strict disponible, tester les diagnostics dans le véritable contexte de compilation. Distinguer les alertes historiques des alertes des nouvelles lignes. Compléter le contrôle mypy du premier passage par `--check-untyped-defs` pour identifier les limites des tests non annotés. Contrôler les sources de l’artefact, les références Markdown, les données et le diff en incluant les nouveaux fichiers. Les modifications éventuelles de production seront requalifiées avant diffusion locale. Aucune mise en ligne. Vérifier également qu’un patch portable s’applique sur la seule révision Blood de départ à l’aide d’index temporaires, sans modifier l’index de travail.

**f6-n-m2.** [6/6 paires conformes](data/f6-n-m2.jsonl), pression max 1, hausse de swap maximale 1 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 144, 64] préfill 65.43 → 79.23 (+21.09 %) · sortie 11.16 → 22.76 (+103.82 %) · TTFT 3119.56 → 2576.59 (-17.41 %) · total 8762.41 → 5345.29 (-39.00 %) · pic 13018.77 → 13034.43 (+0.12 %)
- ['code', 256, 64] préfill 86.00 → 110.11 (+28.04 %) · sortie 21.86 → 25.60 (+17.08 %) · TTFT 3768.99 → 2943.94 (-21.89 %) · total 6650.74 → 5405.41 (-18.72 %) · pic 13019.10 → 13034.50 (+0.12 %)
- ['story', 0, 64] préfill 54.46 → 63.53 (+16.66 %) · sortie 9.19 → 21.94 (+138.88 %) · TTFT 717.57 → 615.32 (-14.25 %) · total 7576.90 → 3486.87 (-53.98 %) · pic 13019.10 → 13034.55 (+0.12 %)


**F8 contrôle du patch r0.** L’index auxiliaire signale des blancs de fin de ligne dans le journal et une ligne blanche finale dans un relevé de profil et deux scripts de preuve. Les retirer sans retoucher les données. Les empreintes F6 sont celles d’avant ce nettoyage, dont les scripts verify_grouped_windows et verify_qwen_capture. Aucun code de production modifié. Refaire shellcheck et les deux contrôles bornés sur les scripts livrés, vérifier les empreintes des fichiers restants et l’intégrité du patch en fin de parcours.

**f6-m-ar.** [2/2 paires conformes](data/f6-m-ar.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 454, 32] préfill 138.42 → 193.30 (+39.65 %) · sortie 7.34 → 7.37 (+0.31 %) · TTFT 4696.20 → 3362.95 (-28.39 %) · total 8917.77 → 7571.39 (-15.09 %) · pic 10275.39 → 10257.03 (-0.18 %)


**f6-m-s7.** [4/4 paires conformes](data/f6-m-s7.jsonl), pression max 1, hausse de swap maximale 0 Mio. Modes et compteurs contrôlés. Écarts médians appariés, préfill et sortie en t/s, temps en ms, processus en Mio.

- ['text', 216, 64] préfill 140.15 → 197.48 (+40.93 %) · sortie 7.54 → 28.53 (+278.57 %) · TTFT 2941.39 → 2086.72 (-29.05 %) · total 11301.23 → 4295.21 (-61.99 %) · pic 10275.44 → 11675.43 (+13.62 %)
- ['code', 454, 64] préfill 138.44 → 194.83 (+40.76 %) · sortie 7.50 → 28.28 (+276.94 %) · TTFT 4754.43 → 3377.67 (-28.94 %) · total 13152.39 → 5605.70 (-57.38 %) · pic 10275.49 → 11675.43 (+13.62 %)


**Bilan F6 et fin de campagne.** 34/34 paires A → C valides dont 4/4 Muse ×7, 4/4 Qwen ×1 et 6/6 ×3, pression maximale 1, hausse de swap maximale 0,63 Mio. Sur une conversation de 342 tokens de réponse avec le moteur du paquet, code 7,35 → 21,24 t/s et français 7,28 → 15,41 puis 7,20 → 13,01, même entrée et même sortie, pression 1. Contrôles sur chaque famille de texte, embeddings, image et SVG réussis. L’application locale est prête. F7 reste interrompu après préparation du banc et vérification des rejets, B3 préenregistré et non lancé. La campagne de mesure s’est terminée avec les dernières paires F6. La comparaison app/terminal des quatre modèles est celle de F3. Aucune mesure F7 en MTP ×3 dans l’interface et aucune conclusion sur un build complet à deux tâches. Poursuivre les contrôles de livraison de F8 uniquement.

**F8 blancs.** Shellcheck et vérification répétée des seules preuves touchées réussis, grouped_windows 14/14 et 6/6, qwen_capture 81/81 et 12/12. Aucun changement de propriété ni de précondition.

**F8 typage r0.** mypy avec --check-untyped-defs détecte quatre erreurs dans les tests de bench_trellis (trois appels SimpleNamespace pour une Namespace et une inférence object pour un jeu de dictionnaires hétérogènes). Aucun diagnostic du moteur. Correction ciblée dans les données de test, puis reprise Ruff, mypy mêmes neuf fichiers, suite Python inference et relecture du paquet sans reconstruction de production.

**F8 typage r1 et artefacts.** Ruff format --check et check du fichier corrigé, mypy 2.5.0 --python-version 3.12 --check-untyped-defs sur les neuf modules, 92/92 tests de tools/inference en 20,352 s. Relecture des 571 empreintes de F6, seuls les deux scripts de preuve (blancs) et le test bench_trellis (typage) diffèrent. Aucune source de production modifiée. Les six empreintes binaires de F5 et codesign --verify --deep --strict du paquet correspondent.

**F8 lint r0.** Aucun contrôle lancé. Le répertoire courant des six invocations empêchait la prise du verrou relatif de guard.py. Nouvelle exécution depuis la racine, cd du seul processus enfant vers chaque workspace, mêmes sélections.

**F8 lint r1.** Blood --json lint sur les sélections app/ et lfm3/. C, erreur 0, avertissements 1 570 bureau, 0 serveur, 239 moteur contre 230 moteur A. L’outil indique explicitement que les bases de travail choisies pour le bureau et le serveur A renvoient à C. Résultats A invalides pour ces deux sélections. Répéter ces deux contrôles à partir des sources A sous d0/base avec deux bases vierges via blood load ., vérifier les différences par règle.

**F8 contrôle final.** Vérification des instantanés A, 205/205 fichiers Blood du bureau et 12/12 du serveur identiques au commit. Blood 0.0.24 --json lint app/ (deux projets), lfm3/ (moteur préparé). Erreurs 0. Avertissements et conseils A → C, bureau 1 570/1 783 → 1 570/1 782, serveur 0/90 → 0/90, moteur 230/165 → 239/168. Code de sortie 1 pour le bureau et le moteur, 0 serveur. Le delta net vient de neuf tests conditionnés au matériel ou aux poids. Deux avertissements unwired_export disparaissent et deux apparaissent pour Grouped.project et MuseModel.cycle utilisés par les tests. Les traces des tests sélectionnés avec leurs modèles sont distinctes des résultats génériques. Pas de sous-commande fmt dédiée. Traces locales .bench/log/f8-lint1-{engine-A,engine-C,desktop-C,server-C}.log et f8-lint2-{desktop-A,server-A}.log. Conserver les oracles de test et les limites visibles dans le bilan.

**Clôture F8 et livraison locale.** [Bilan final](resultats-m5.md), 406 fichiers de données non vides, JSON et JSONL lisibles, liens locaux du bilan et du journal résolus. Index temporaire de revue, git diff --cached --check propre après correction des blancs. Nettoyage de 127 bases temporaires du compilateur (17 Gio de taille comptabilisée), conservation des mesures, binaires et sources, signature et empreintes revérifiées. Application locale dans desktop/dist/Trellis Desktop.app, sources et tests dans le worktree perf/m5-20261227, patch local .bench/trellis-m5.patch à appliquer sur 5e4273ac9b8717257ea4550ffe69a818df7a9145. Les validations de correction et les limites de mesure sont distinctes dans le bilan. Pas d’essai en cours. F7 interrompu avant mesure et B3 non lancé. Pas de publication ni de changement de l’installation.
