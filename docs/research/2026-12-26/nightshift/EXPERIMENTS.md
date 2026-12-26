# Journal expérimental du 26 décembre 2026

Chaque chapitre indique le point de départ, le critère mesuré et la décision. Les révisions indiquées sont celles qui ont fourni les exécutables. Pour un candidat testé avant son commit, son empreinte et la révision retenue permettent de le retrouver. Sauf mention contraire, les essais utilisent [l’environnement de référence](PLAN.md).

File initiale par priorité

1. Mesurer les temps côté processus, client et GPU, séparer génération ordinaire, spéculation, modèle chaud et cache.
2. Examiner les principaux coûts des projections, de la tête de sortie, du préremplissage et des experts qui apparaissent dans ces profils.
3. Vérifier la réutilisation et l’exactitude après rejet, puis la résistance de l’API et du bureau aux entrées incomplètes, à la concurrence et aux interruptions.

### N00 — Reconstituer la référence sur un répertoire neuf

**Référence retenue** · `41377d7` · 02 h 17–02 h 23 CET. Le dernier build de parité était-il reproductible avec les révisions épinglées et les poids présents ? Archive Git propre, dépendances vérifiées, `make -C desktop bundle` en 16,00 s puis contrôle de la signature ad hoc et des trois exécutables. Sans cache de verdict, Blood a compté 245 tests moteur release, 410 tests bureau avec gardes mémoire et 77 tests serveur en mode figé. Au moins 14 de ces 732 fonctions ont une sortie anticipée conditionnée par des variables de test matériel absentes (10 moteur et 4 bureau). Ce total ne représente donc pas 732 validations de matériel. Les 48 tests Python des outils et les 6 tests de packaging passent, ainsi que les contrats interprocessus du registre, de la fermeture du serveur et de la conversion sur fixture BF16.

Le [rejeu sur GPU](data/reference/reference-acceleration.jsonl) de `tools/inference/check_acceleration.py` a comparé 64 réponses, soit 14 témoins et 50 décodages accélérés, contexte 2 048, graine 42. Même texte dans 30/30 comparaisons LFM3 (5 et 8 bpw), 12/12 Qwen4 et Cyber-Frost, 8/8 Nano. Ces essais vérifient le texte, pas toutes les trajectoires numériques. Les quatre séries de cache ont donné 0, 13, 0, 0, 0 jetons. Pression maximale de niveau 2, swap observé de 2 423 à 3 069 Mio. Aucune durée retenue pour le débit.

**Correction de procédure.** Lancer une vérification figée après le seul `pkg fetch` échoue car Blood ne dispose pas encore d’une version acceptée. Sur deux archives neuves, l’échec est reproduit. `make -C desktop check` initialise les deux magasins, après quoi la vérification figée du serveur passe. Le guide de compilation donne désormais cet ordre.

### N01 — Référence du pont texte et détection des écarts longs

**Instrumentation retenue, deux anomalies ouvertes** · moteur `41377d7` · 02 h 24–02 h 34 CET. Le test court prédit-il le comportement d'un tour de 128 jetons ? [66 observations](data/reference/baseline.jsonl) sur quatre checkpoints, dont 12 échauffements, 12 premiers tours et 42 mesures chaudes sans cache. [Commandes et définitions](REPRODUCE.md). Séries de reconnaissance, deux paires AB/BA sur LFM3 et un passage AB sur chaque MoE. Pics d'empreinte processus, tous modes confondus, 3 033 Mio sur LFM3 5 bpw, 3 557 sur 8 bpw, 11 999 sur Qwen4 et 13 166 sur Nano. Pression au plus 2, plus forte hausse de swap par processus 244 Mio.

- Sur 512 jetons de texte puis 128 générés en glouton, LFM3 5 bpw affiche en médiane 94,18 jetons/s en AR et 116,06 avec DFlash2 de largeur 3. À 8 bpw, 62,78 et 97,07. Les empreintes sont identiques dans chaque paire.
- Sur le code de 516 jetons, les deux paires à 5 bpw divergent. Le contrôle strict rejette la série. Un troisième essai ciblé sur le script final reproduit le même écart. À 8 bpw les cas testés concordent. Les entrées de 4 096 jetons et le comptage à température 0,6 concordent aux deux précisions.
- Sur Qwen4 35B-A3B, MTP1 diverge sur le texte de 523 jetons à froid comme à chaud. Sur Nano turboderp les deux cas concordent. Le MTP est plus lent que le décodage ordinaire sur chacun des cinq cas MoE de cette sonde.

Quatre tests Python dont un processus de test réel sans poids, contrôle des compteurs, de l'ordre et des paires incomplètes. Ruff et mypy passent. CrossHair confirme les bornes et la définition du rang p95 pour n entier positif. Le calcul du rang est aussi vérifié jusqu'à 10 000. Ces propriétés ne couvrent ni les mesures système ni les calculs GPU.

Prochaines vérifications prioritaires — ordre de réduction du vérificateur LFM3, état des couches de Qwen4 après rejet, coût par projection et par synchronisation.

### N02 — Corriger le vérificateur de LFM3 sans changer la cible

**Correctif retenu pour l’exactitude** · départ `41377d7`, banc `b9ae2c4` · 02 h 31–02 h 54 CET. Cas `code:453:128:0` à 5 bpw. Une instrumentation temporaire qui retourne chaque ID retrouve 122 jetons identiques. Au 123e, l'AR émet 5176, le vérificateur 2373. Écart aux largeurs 1, 2, 3, 4, 6, 9 et 15.

| Essai sur le même prompt | Observation | Décision |
|---|---|---|
| Tête FP16 complète en vérification, puis en AR | Toujours 2373 et 5176 respectivement. Une première sonde AR omettait la sélection, rejetée par le contrôle de finitude puis remplacée. | Écarter cette explication pour ce cas |
| Attention ligne par ligne | Même désaccord | Écarter |
| Désactiver la projection fusionnée AR des matrices larges | Les deux modes émettent 2373. Le calcul parallèle additionnait les tuiles dans un ordre différent. | Rejeter le changement de cible |
| Une grille de projections AR indépendantes | 128/128 IDs conformes pour les six largeurs testées, mais seulement 126,6 jetons/s à largeur 3 sur cette sonde | Rejeter le surcoût des relectures |
| Réutiliser les poids en conservant la réduction AR dans chaque ligne du lot | 128/128 IDs aux six largeurs. Puis 32/32 comparaisons à 5 bpw sur huit entrées de 27 à 2 040 jetons, sorties de 128 à 256 ou EOS, largeurs 1, 3, 6 et 15, en mode glouton ou échantillonné | Retenir |
| Désactiver le déroulage de la boucle, puis fusionner la dernière rotation | Sur deux sondes, environ 118 et 185 jetons/s en texte et code, dans le bruit du candidat exact. | Rejeter la complexité supplémentaire |

Le changement est limité aux projections qui utilisent déjà la réduction fusionnée en décodage unitaire. Le préremplissage, ses derniers petits lots et le chemin AR gardent leur calcul. La compilation du nouveau noyau est réservée au modèle cible chargé avec un draft. La tête rapide à présélection Q4 sur 16 candidats reste une limite séparée. Ces résultats ne prouvent pas qu’elle retient toujours le meilleur mot.

**Test de régression.** En début de bloc à la position 255, 127 998 des 128 000 logits de la première ligne différaient avant correction, écart absolu maximal 0,012154579. [Le test Metal](../../../../engine/src/models/lfm3/verify_parity_tests.blood) compare les 27 lignes de six lots de tailles 2 à 7 et les six continuations après rejet forcé. Égalité stricte de 4 224 000 scores par checkpoint après correction. Le [contrôle du pont](../../../../tools/inference/check_acceleration.py) échouait sur le cas 3 à largeur 1. Il passe désormais 64 comparaisons sur 72 générations incluant 8 témoins, avec empreinte des ID, longueur, arrêt et texte. Cache 0, 13, 0, 0, 0.

**Contrôle des accès.** [CBMC 6.11.0](../../../../tools/proofs/verify_dflash_projection.sh) sur les expressions d’adressage extraites du Metal, formes 2 048 × {6 144, 7 680}, K de 4 à 8, 2 à 7 lignes, indices de tuile, SIMD et voie symboliques. Après correction du nom de la source non déterministe dans le harnais, 12 propriétés vérifiées et cinq cibles de couverture atteintes. Cela couvre les adresses et la séparation des écritures, pas l’arithmétique flottante ni l'ordonnancement Metal. Vérifications Blood release, gardes, ASan et UBSan sur les tests ciblés. Le test des poids a également tourné en mode gardé à 5 bpw et en release aux deux précisions. La vérification statique passe. Le linter signale encore des avertissements préexistants.

**Biais de mesure éliminé.** Dans les premières séries, un moteur isolé comparé au moteur d'une application signée semblait coûter 32 Mio et 40 à 50 ms de plus. Le témoin déplacé hors de son paquet reproduit l'écart, le candidat replacé dans le même type de paquet le résorbe. Garder les deux exécutables dans des paquets signés ad hoc identiques pour les comparaisons produit. Les sondes isolées restent locales dans `logs/verify2-*`, `logs/verifyfinal-*` et `logs/layout.*`.

**Mesures dans deux paquets signés.** Candidat `47c5a58d` avant signature, `4e26c430` après signature du moteur ad hoc. Trois paires AB/BA/AB, exactement les trois premiers cas de N01. [En AR](data/lfm3/ordered-0.jsonl), 18/18 paires identiques, deltas médians de débit entre −0,34 et +0,73 %. [Avec DFlash2 à largeur 3](data/lfm3/ordered-3.jsonl), la correction du code à 5 bpw change les trois réponses de ce cas, exclues des ratios. Les 15 autres paires concordent. La réduction conforme coûte de 1,13 à 3,38 % de débit selon le cas. Le pic d’empreinte physique médian varie de moins de 1 Mio par cas. Gains de vitesse non revendiqués. Chercher à récupérer le coût dans les soumissions et la vérification, tout en conservant l'ordre exact.

Prochaines vérifications prioritaires — divergence des scores dès la première couche de Qwen4, coûts par étape sur M5, fermeture sûre d'un encodeur Metal en erreur.

## N03 — Temps GPU et commandes par famille, 03 h 07

**Retenu comme diagnostic hors produit.** Sur `66f2f5d`, [dix charges](PROFILES.md) sans réutilisation de cache, chacune avec trois processus distincts. Les deux modes de la [sonde](../../../../tools/inference/bench_metal.py) donnent chacun les mêmes ID, longueur, fin et texte que le témoin sans instrumentation. Les [20 relevés](data/metal/profiles.jsonl) ne sont pas un benchmark de vitesse. Le découpage par pipeline modifie l’ordonnancement. La sonde légère rapporte le temps GPU par commande et les attentes CPU qui peuvent se chevaucher.

- LFM3 5 bpw, hors premier texte, 11 commandes, 4 631 dispatchs. Les projections groupées ou fusionnées absorbent 74,7 % des passes détaillées. DFlash2 à largeur 3 déplace le coût vers `verify_projection` (29,8 %), `compact_rows` (18,6 %) et `qmm4c` (17,9 %).
- Qwen4 MTP1, [huit cycles](data/qwen4/mtp-trace.txt), quatre propositions retenues. Vérification de deux lignes en 57 à 60 ms contre 2,2 à 3,1 ms de proposition. Sur les quatre rejets, le rétablissement prend 2,15 à 2,34 ms. Les réductions de taille préfill sont à comparer à des chemins de petite taille exacts.
- Nano turboderp, 60,5 % des passes initiales sur les experts groupés à 2 bits. En génération, 399 commandes en sept jetons, certaines en vol pendant les lectures. Tester d’abord les regroupements et le coût mémoire effectif des experts actifs.
- Muse, 89,3 % des passes initiales sur `qmm` et 74,2 % des suivantes sur `qmv`. Examiner en priorité le décodage des poids fractionnaires en conservant l'ordre d'addition.

**Essais écartés.** Un premier prototype ne relayait pas toutes les déclarations de ressources. Une commande de 5 334 dispatchs débordait la limite de 2 048 passes et Metal a refusé la page double. La sonde finale pagine les compteurs. Un test hôte a détecté une régression dans la restitution des liaisons, corrigée avant de reprendre les dix charges. Huit tests Python du banc, Ruff et mypy passent. CrossHair ne confirme pas la conversion de chaîne décimale en entier en six secondes. CBMC 6.11.0 sur les expressions d’index de page extraites de la sonde, 19 propriétés, deux extrémités atteintes pour 1 à 32 768 passes. Les prédicats de couverture ont été séparés de la passe de preuve après un premier échec du harnais. Aucune preuve du comportement des pilotes.

Suite immédiate — corriger la fermeture après erreur Metal, retrouver la même arithmétique AR et MTP sur Qwen4, accélérer les projections les plus coûteuses.

## N04 — Fermeture Metal après erreur, 03 h 10

**Corrigé.** Sur `11fcbc1`, une erreur de liaison renvoyée par `?` libérait un encodeur encore actif. Deux [reproducteurs GPU](../../../../engine/src/shared/metal_recovery_tests.blood), index de tampon 31 et remplissage dépassant d’un octet, ont tous deux provoqué un SIGABRT dans le pilote. Le propriétaire du handle termine désormais l’encodage une seule fois à la sortie explicite ou à la libération. Il ne soumet pas la commande abandonnée. La sonde de N03 conserve le même contrat. Une liaison de zéro octet pouvait aussi appeler Metal avec un pointeur nul sur le [témoin hôte](../../../../tools/build/check_metal_scope.m). Les envois vides et pointeurs de texture nuls sont rejetés en amont.

**Vérifications.** Deux tests M5 sur les deux types d’encodeur, 16 erreurs et reprises par test, contrôle du contenu, double fin et liaisons tardives. Les deux passent en release, gardes, ASan et UBSan. 248 entrées de la suite release, dont les tests nécessitant des poids ou variables absents peuvent retourner tôt. Sur hôte sans GPU, quatre scénarios avec comptage des appels et ASan/UBSan. Trois alertes de nullité de l’analyseur Clang avant durcissement, aucune après. Cinq avertissements de dépréciation Metal préexistants dans la bibliothèque. CBMC sur les gardes C extraites de `bm_encoder_set_bytes`, handle vivant ou nul, pointeur présent ou nul, longueur et index 64 bits, trois propriétés et deux cibles de couverture. Cela ne modélise ni ARC ni le pilote. Diagnostic Metal recompilé et rejoué en DFlash2 avec le témoin. Huit tests hôtes du banc et actionlint valides.

**Coût.** [Mesures](data/metal/encoder.jsonl) de la gestion de durée de vie avant le durcissement des envois vides, LFM3 5 bpw, moteur signé `e51078d6` contre `4e26c430`, texte et code, 128 sorties. Trois paires par cas et par mode, 12/12 identiques. Deltas médians appariés de débit −1,28 % et +0,02 % en AR, −0,17 % et −0,13 % en DFlash2. Pic physique à moins de 1 Mio. Le chargement DFlash2 est passé de 363 à 376 ms en médiane sur cet échantillon. Aucune accélération revendiquée.

Priorités suivantes — projections et états MTP de Qwen4, petites tuiles de vérification, Muse.

## N05 — Conservation des clés de l’index Qwen4, 03 h 18

**Corrigé à partir de `7c5db44`.** Lorsqu'un ajout ne suffit pas à terminer le bloc QSA de quatre jetons, les clés précédentes appartiennent déjà au cache. La formule de calcul de la ligne source tentait aussi de les recopier depuis les seules nouvelles lignes. Le [reproducteur scalaire extrait du Metal](../../../../tools/proofs/verify_qwen_tail.sh) a échoué dès l’ajout d’un jeton à une clé en attente. L’encodage conserve maintenant les emplacements précédents. Le même noyau sert à l’AR, au préremplissage et à la reprise après rejet MTP.

**Validation isolée.** 65 536 combinaisons CPU avec UBSan, CBMC 6.11.0 sur les expressions d’adressage, quatre valeurs initiales, 1 à 128 lignes, quatre emplacements, 32 voies. 71 propriétés vérifiées, trois cibles de couverture atteintes. Cela ne couvre ni les données flottantes ni le pilote. Sur M5, [512 appels du chemin Metal](../../../../engine/src/models/qwen4/qwen_long_tests.blood) vérifient les 128 dimensions de chacun des quatre emplacements après chaque ajout, y compris les emplacements à conserver. Réussite en release, gardes, ASan et UBSan. Vérification Blood, ShellCheck, actionlint et suite de 249 entrées en release sur une copie de la révision avec ce seul correctif. Aucune mesure de vitesse revendiquée.

**Interruption.** Le dernier résultat sur secteur date du 26 décembre à 03 h 18 min 20 s CET. Reprise à 11 h 20 sur batterie. Aucune exécution de benchmark enregistrée dans l’intervalle. Les minutes d’interruption sont exclues du temps de travail observé. Ne pas mélanger les mesures de performance avec des régimes d’alimentation différents.

Suite — validation et publication de l’arithmétique MTP, projections de Muse, tests d’intégration de l’API.

## N06 — Calculs du vérificateur Qwen4 et Cyber-Frost, 11 h 27

**Corrigé à partir de `53115cd`.** Le cas de N01 à 523 jetons d’entrée divergeait en MTP1 à 128 jetons de sortie. Au niveau des scores le [test de régression](../../../../engine/src/models/qwen4/q4_verify_tests.blood) échoue avant correction sur le premier logit après 17 jetons. Un diagnostic de couche sur 19 jetons a également identifié 296 écarts dans les 2 048 valeurs du mélange puis 47 écarts dans les 8 192 valeurs de la projection QKV. La même opération exécutée par ligne rétablit le mélange. Elle laisse les 47 écarts de projection.

**Essais.** La première tentative de désactiver les tuiles MPP à la vérification n’avait pas chargé les pipelines SIMT de secours. La première erreur a reproduit N04. Après N04, une tentative avec un pipeline d’experts non chargé a bien retourné une erreur ordinaire. Une variante SIMT seule laissait 654 écarts dans les flux en sortie de la première couche, au maximum 2,98 × 10⁻⁸. Le rétablissement du produit-addition fusionné de l’accumulation séquentielle des experts routés a supprimé ces écarts. La version retenue réemploie les pipelines SIMT de la tête MTP et le noyau unitaire par affectation pour 16 à 32 paires. Les réductions de mélange gardent l'ordre du décodage. Le préremplissage conserve ses tuiles et son arithmétique. Aucun changement de poids, de quantification ni de tirage.

**Validations matérielles.** Égalité stricte des 248 320 scores à chaque prédiction conservée et au jeton suivant pour les neuf couples (lignes 2 à 4, retenu 1 à lignes). 28 vecteurs par modèle. Comparaison octet par octet des flux, des historiques PLE, des 30 états GDN et de leurs convolutions, des nouvelles lignes KV et, en contexte étendu, des index engagés. Qwen4 à capacité 8 192, Cyber-Frost à 2 048. Sur Qwen4 un cas de plus traverse le seuil QSA à partir de la position 2 050 avec reprise après deux des quatre lignes. [Le moteur signé 968e90bd](data/qwen4/qwen-acceleration.txt) passe 18 comparaisons de générations sur 24 tours, six témoins AR, trois profondeurs, températures 0 et 0,6, empreintes, longueur, texte et fin concordants. Cache 0, 13, 0, 0, 0 sur chaque modèle. Mesures de conformité sur batterie après reprise. Aucun gain de vitesse déduit de ces tests.

**Autres contrôles.** Blood check et 251 entrées en release, certaines nécessitant leurs variables matérielles. Bornes du contexte vérifiées en mode gardé, ASan et UBSan. Le linter conserve des avertissements existants. Un mode explicite remplace un second drapeau booléen signalé par le linter. CBMC sur les expressions d’adressage extraites des deux mélanges et de la sortie des experts, 1 à 4 lignes, 8 routages, 512 ou 2 048 sorties. 53 propriétés et deux cibles atteintes après correction du nom de la source symbolique dans le harnais. Ni le calcul numérique ni Metal ne sont prouvés. Ruff et mypy passent pour le test du pont.

Prochaines vérifications — coût des modes Qwen4 à alimentation comparable, optimisation des projections de Muse, stabilité de l’annulation du bureau après un échec intermittent de la CI de N05.

## N07 — Équité et budget de lecture du serveur, 11 h 28

**Deux corrections à partir de `a788215`.** Un lot continu de 66 événements privait le réacteur de la main au-delà des 64 prévus. La limite d'une ligne de quatre octets acceptait cinq octets quand la fin de ligne arrivait dans la même lecture. [Les tests de débit et annulation](../../../../server/app/protocols/api_tests.blood) et [de découpage](../../../../server/app/engine/core_tests.blood) ont reproduit ces deux échecs. Le compteur progresse désormais à chaque événement. La limite inclut le saut de ligne indépendamment du découpage de la lecture.

Avec `cd server`, `blood check --all-errors` et les 79 tests de `BLOOD_NO_VERDICT_CACHE=1 blood test --frozen` réussissent. Les 12 tests ciblés `blood test app/ -k 'bridge '` passent aussi séparément sous `--guard`, `--asan` et `--ubsan`. Le serveur release temporaire passe le test HTTP local sur fixture. Aucun gain de latence déduit de ces contrôles.

## N08 — Confirmation d’annulation dans le test du bureau, 11 h 28

**Fixture corrigée.** La [CI de N05](https://github.com/0xZKnw/trellis-blood/actions/runs/51934003020) avait échoué au test SIGUSR1, 409 tests du bureau passés sur 410. En écrivant deux fragments dans le même envoi, le faux moteur reproduit l'échec de façon déterministe. Une ligne déjà dans le tube peut précéder la confirmation d’arrêt. Le [test](../../../../desktop/app/engine/transport_tests.blood) vérifie chaque numéro de fragment en attente, l’accusé de réception avec son compte exact, puis deux échanges avec le même processus, dans la borne initiale de 1 000 tentatives pour l’arrêt. Aucun changement de production. `cd desktop && blood check app && BLOOD_NO_VERDICT_CACHE=1 blood test app/transport_tests.blood --guard` passe les 25 tests. Le résultat distant sera vérifié séparément.

## N09 — Séparation des propriétaires de préfixe HTTP

Sur `f80e2fc`, deux tests rouges sur deux. Un client sans identifiant et un client OpenAI nommé littéralement `anon` pouvaient partager un propriétaire avec la même clé. Pour Anthropic, le serveur ignorait `metadata.user_id`. La valeur absente est désormais représentée par une chaîne vide, refusée comme identifiant fourni. L’adaptateur Anthropic applique au champ le même contrat que le serveur Chat Completions. Le moteur reçoit seulement l’identifiant dérivé. La portée du cache ne remplace pas l’authentification.

Après correction, `blood check --all-errors`, 81/81 tests serveur `--frozen` sans cache de verdicts, deux tests ciblés avec ASan, compilation release et aller-retour HTTP de `tools/inference/api/check_local_api.py` réussis. Vérifications de stabilité de l’ID, séparation des clients, absence de l’identifiant brut et rejet des champs mal formés avant l’appel du pont. Lint avec 92 avis. Aucun gain de débit revendiqué.

## N10 — Comparaisons sous la même alimentation et coût de N06

Après la reprise sur batterie, le banc exige la source demandée (secteur par défaut), sans économie d’énergie, au lancement et après chaque tour. Les mesures de la source et de la charge sont hors chronomètre. L’agrégation refuse de mélanger des sources, même entre paires, y compris anciennes lignes sans source et nouvelles avec source. Cinq tests ciblés, Ruff et mypy réussis.

[Qwen4, trois triplets](data/qwen4/qwen-order-cost.jsonl) de moteurs empaquetés, batterie à 100 %, contexte 2 048, seed 42, température 0, 64 sorties. Sur comptage et code, respectivement, MTP1 de `41377d7` atteint 29,64 et 30,02 jetons/s. MTP1 de `a788215` atteint 35,37 et 34,83 jetons/s. Les variations médianes par paire sont +19,34 % et +15,84 % en décodage, −14,57 % et −11,67 % en temps total. Même séquence que l’AR sur les six cas et 31 propositions acceptées sur 32 à chaque fois. L’AR reste devant à 35,75 et 35,70 jetons/s avec environ 745 Mio de moins. Garder la correction de scores. Pas d’activation automatique du MTP.

[Série de confirmation à 128 jetons](data/qwen4/qwen-order-aborted.jsonl) interrompue au premier triplet par le seuil mémoire critique (niveau 4, swap 3 818 Mio). Les deux moteurs MTP avaient produit les mêmes ID sur les deux charges. Aucune conclusion de performance sur cette tentative. Pression revenue à 1 après arrêt du processus.

## N11 — Reprise HTTP des téléchargements macOS

Avant correction sur `ce1a895`, le délégué ajoutait le corps « no » d’une erreur 403 au préfixe « abc » puis remplaçait le fichier final par « abcno ». Le délégué accepte désormais un 206 uniquement si la tranche reçue termine bien l’objet à partir de la position demandée. Il traite le 200 complet, retente une fois sans plage sur 416 et vérifie le fichier temporaire avant de le publier. Un refus préserve la destination.

`sh desktop/packaging/check_download.sh` fait jouer au vrai délégué et au système de fichiers les réponses locales de `NSURLProtocol`, avec ASan et UBSan. Cinq répétitions et deux relances réussies. Cas couverts dont 200 ignorant la plage, 206 incomplet, 403, 416 répété, pause, abandon, reprise, concurrence, liens, substitution, échec de renommage et empreinte attendue. Intégré en CI. ShellCheck, analyse Clang et actionlint réussis. L’option `--cbmc` vérifie les bornes de l’addition et le refus de débordement sur les trois entrées 64 bits du prédicat C, six propriétés et trois cibles atteintes sous CBMC 6.11.0. Ce contrôle ne couvre ni les callbacks Objective-C ni les interleavings du système de fichiers.

## N12 — LFM2.5 Embedding, lots, classement et interruption

[Banc réel](data/embeddings/embeddings.jsonl) de 82 observations, trois paires alternées `41377d7` / `a788215` sur M5, batterie, modèle local révision `f35ae2c9`, limites 512 et 1 024 dimensions. Identité des empreintes des vecteurs pour chaque entrée. Reprise correcte après annulation d’un lot de 32, signal à événement en 5,125 et 3,213 ms. Médianes chaudes du second moteur sur 1/4/8 textes courts de 15/65/116 jetons au total, 8,63/18,71/24,31 ms. Sur 295/1 265/2 236 jetons, 82,70/366,16/623,16 ms. Aucun changement de code d’inférence entre ces deux mesures sur le chemin d’embedding.

[Comparaison au Rust installé](data/embeddings/embeddings-rust.jsonl) en diagnostic après premier échec. Comptages égaux, toutes les recherches prévues au rang 1. Le cosinus minimum de 0,999987717 sur les lots courts de 4 et 8 est inférieur au seuil fixé de 0,99999. Le banc sort en erreur, y compris avec `--diagnose`, qui recueille les six cas sans annoncer de gain. À 295 jetons, écart à examiner de 85,73 contre 20,19 ms (un seul passage). Sur ce corpus, la fidélité inter-moteurs est donc encore ouverte. Les cinq tests CPU (processus locaux, erreurs, diagnostic, énergie), Ruff, mypy et les contrats CrossHair de comptage réussissent.

## N13 — Charge et reprise du serveur local

Serveur release de `c1591e9` (sources inchangées à `0230bf7`), deux clients. [Pont déterministe](data/transport/http-fixture.jsonl) de test en processus séparé. 100/100 requêtes, 48 paires flux/complet comparables, toutes identiques. File de 16 puis 429, déconnexion pendant le prefill puis nouvelle admission en 11,06 ms. Arrêt du seul pont de test avec requêtes active et en attente, réponses 502 et 503 puis reprise en 49,49 ms. Déconnexion après le premier fragment, signal reçu, reprise en 17,59 ms. Quatre propriétaires de cache, schéma, ordre des images, appel et réponse d’outil testés sur la fixture.

[Vrai moteur Metal](data/transport/http-metal.jsonl) de `a788215`, LFM3 v2 5 bpw sans brouillon, limite de 32 jetons, batterie. 60/60 réussites réparties à égalité entre OpenAI, Anthropic et Ollama, 30/30 réponses appariées correspondant entre flux et réponse complète. Médiane 424,60 ms et p95 885,54 ms incluant la file. Déconnexion après un delta suivie d’une réponse en 118,86 ms. À chaque relevé, dix descripteurs serveur et huit pour le moteur, empreinte du pont entre 2 328 201 400 et 2 330 970 296 octets. Aucun enfant après arrêt. Série courte de 22,36 s. Le test d’endurance reste distinct.

Quatre tests unitaires, mypy, Ruff et actionlint réussis. Quatre contrats de planification soumis à CrossHair. Ajout du banc sans poids à la CI sur le paquet signé.

## N14 — Reprise locale d’une mise à jour et relance différée

Sur le code de `ea5b36a`, deux cas reproduits. Une archive .part déjà complète repartait en téléchargement et l’autorisation de quitter pouvait être donnée pendant une génération d’image. Le bureau compare taille, type de fichier, nombre de liens et empreinte avant de publier une archive locale complète. Il garde le partiel si le renommage échoue et diffère la relance pour sept autres travaux actifs.

`blood check app` et deux exécutions de `blood test app/updater_tests.blood --guard` dans le bureau, 10/10 à chaque passage. Deux tests ciblés réussis sous ASan et UBSan. Contrôle du worker avec paquet jetable signé et ouverture simulée, réussite, retour arrière, fichier corrompu et taille incorrecte. Aucun paquet installé chez l’utilisateur.

## N15 — Banc de génération et corpus synthétique Unlimited-SVG

[Douze appels SVG](data/media/svg-paired.jsonl) de `41377d7` et `a788215`, quatre paires de processus neufs, entrée carrée synthétique de 512 px, seed 42, température 0. Dix sorties jusqu’à EOS, 210 jetons chacune, SVG de 521 octets identique, écart maximal des pixels rendus nul. L’icône conserve le carré bleu arrondi et le disque jaune central. Un arrêt SIGUSR1 par moteur, répondu en 94,24 / 89,49 ms sans résultat final, suivis d’une génération correcte. Les trois relances donnent des médianes de 10,73 et 10,55 s. Les deux moteurs utilisent le même code de génération, ces temps servent de contrôle.

Six tests CPU sur processus temporaires, PNG, rendu SVG, annulation et reprise réussis. Vérification des bornes de progression jusqu’à 12 290, trois propriétés CrossHair, Ruff et mypy. Le banc compare les empreintes des fichiers et les pixels BGRA rendus. Il ne voit pas les latents internes. Le chemin Qwen-Image reçoit explicitement le checkpoint auxiliaire, sans accès réseau.

## N16 — Attention bidirectionnelle LFM2.5, 27 à 33 % de temps gagné sur les lots longs

Le [profil initial](data/embeddings/embedding-before.jsonl) de 295 jetons et de quatre textes (1 265 jetons) attribue 35,5 % et 42,3 % des durées cumulées aux barrières et au calcul de `emb_attn`. Le noyau traite désormais deux colonnes par lane pour des têtes de largeur 64 et une largeur SIMD de 32. Le calcul historique reste en place pour les autres géométries. Le [second profil](data/embeddings/embedding-after.jsonl) donne 11,8 % et 15,0 % à l’attention, à 176 dispatchs inchangés. Le GEMM domine désormais.

Deux essais rejetés. Une dimension de grille mal déclarée empêchait la compilation du shader sur l’appareil. Après correction, additionner directement les deux produits changeait un mot BF16 de 15830 à 15829. L’affectation des deux produits FP32 à des variables volatiles avant la somme rétablit le même arrondi et le même ordre de réduction. Sur 83 712 éléments BF16, le test matériel donne l’égalité bit à bit avec la branche historique. Quatre tests ciblés avec Metal en release, ASan et UBSan, 253/253 dans la suite générale release (tests opt-in inactifs dans cette passe). CBMC couvre 46 propriétés d’indexation et trois cibles pour 1 à 2 048 lignes, 16 têtes de requête, 1/2/4/8/16 têtes KV et les 32 lanes. Le modèle scalaire ne prouve pas l’équivalence flottante sur toutes les entrées.

[Cinq paires sur batterie](data/embeddings/embedding-simd.jsonl), révision de base du candidat `18fe8ad`, contrôle `a788215` au code d’embedding identique. 134 observations valides, une seule empreinte des vecteurs par cas pour les deux moteurs, récupération après annulation. Médianes des temps avant et après sur 295, 1 265 et 2 236 jetons, respectivement 85,19 → 61,65 ms, 371,68 → 248,33 ms et 635,74 → 441,18 ms. Médianes des variations appariées −27,16 %, −32,98 % et −30,75 %, favorable dans les quinze paires. Pics physiques maximaux 946,95 et 949,33 Mio, chargements médians 131,31 et 134,01 ms. Les résultats courts varient et ne suffisent pas à établir un gain. Candidat retenu. Seul un commentaire explicatif a changé entre le chronométrage et la dernière passe de validation. La différence numérique avec Rust relevée en N12 demeure.

## N17 — Propriété du dossier de téléchargement du Hub

Sur `23e4189`, trois cas en échec avant correction. Double reprise, fichier voisin inattendu et suppression via un alias. Un verrou non bloquant sur le dossier couvre les intervalles entre transferts, y compris entre le bureau et la CLI. Pause et annulation libèrent le descripteur. Le manifeste, l’identité du dossier et les tailles sont contrôlés avant publication. Le nettoyage tient compte des fichiers non gérés. La CLI met en pause le travail si son consommateur de progression se ferme.

Deux exécutions de `blood test app/hub_tests.blood app/storage_tests.blood --guard` dans le bureau, 15/15. `blood check app`, cinq tests « Hub staging » sous ASan et cinq sous UBSan réussis. Fichiers jetables et concurrence par deux descripteurs sur les mêmes données. Pas d’accès réseau ou de modification d’un modèle existant.

## N18 — Arrêt du flux et reprise d’un tour du bureau

Deux scénarios en échec avant correction sur `1cf0c81`. Des fragments arrivés en retard repoussaient l’échéance d’arrêt de 15 secondes et une panne de moteur laissait une réponse partielle présentée comme terminée. Le délai part désormais de la demande d’arrêt. Un tour soumis interrompu reste reprenable et une erreur persistante de stockage reste visible.

`blood check app`, 30/30 tests de pont, protocole et cycle de vie sous garde, dix tests ciblés « Desktop » réussis sous ASan et UBSan. Les fixtures injectent notamment 128 fragments retardés, un acquittement d’annulation sans déchargement, une rupture et une fin normale. Le rendu de l’application reste à revalider dans son ensemble.

## N19 — Masse nulle en fin de distribution

Sur `e4e13df`, avec logits `[0, -0.3, -1000]`, température 1 et seed 9517730387980008806, un uniforme arrondi à 1 sélectionnait le troisième jeton malgré son poids numériquement nul. La liste de choix écarte désormais les zéros même quand min-p est désactivé. Les autres tirages conservent leur ordre. Le comportement erroné était également possible dans la référence Rust.

LFM3 et Qwen4 vérifient des propositions déterministes avec un tirage de la cible par position consommée. L’égalité avec la proposition donne l’acceptation, la différence fournit déjà un tirage dans la distribution conditionnelle de rejet. Les tests exercent les 135 positions de rejet et bonus des largeurs 1 à 15 sur 32 graines, l’arrêt EOS et les pénalités. Sur la loi 4/7, 2/7, 1/7, les 16 384 graines donnent 9 410, 4 595 et 2 379 tirages. Distance en variation totale 0,00526, et 0,00180 après rejet de la proposition centrale.

Huit tests CPU ciblés réussis en release, garde, ASan et UBSan. Contrôle de typage réussi, aucun avis de lint supplémentaire. L’expérience mesure la décision de tirage et ne prouve pas l’équivalence de tous les logits sur GPU.

## N20 — Sortie de commande et fermeture du bureau

Avant correction sur `61d1e90`, une fixture UTF-8 de 3 Mio produisait 3 146 880 octets à l’écran pour 3 145 728 émis. Le flux continuait de grossir au-delà du plafond de la transcription et un caractère multioctet pouvait être coupé. Le lecteur garde le suffixe incomplet entre deux lectures, limite chaque flux à 2 Mio avec indication de troncature et continue de vider le tube. La fermeture du bureau récolte également le processus de commande encore actif.

`blood check app`, neuf tests sous garde et cinq tests de commande sous ASan puis UBSan, tous réussis. Fichier temporaire, toutes les coupures UTF-8 du jeu d’essai, processus local d’attente récolté, double fermeture idempotente et reprise vérifiée. Aucune commande externe du modèle ni projet utilisateur exécutés.

## N21 — Qwen-Image Turbo sur le vrai pipeline natif

[Quatre paires](data/media/image-paired.jsonl) de processus neufs entre `41377d7` et `a788215`, batterie, même modèle EXL3 4 bits, même encodeur de texte et VAE de la révision `746a5855`. Huit étapes, 512 × 512 pixels, seed 42. Sur douze essais, dix PNG terminés et deux annulations propres sans résultat publié. Une seule empreinte PNG et zéro écart entre les pixels rendus. Vérification visuelle de la reprise du candidat, théière en céramique bleue, anse et bec complets, sur une table de bois clair. Délai du signal à la sortie de 38,25 et 38,90 ms.

Première génération 41,44 et 40,87 s. Médiane des trois relances 42,19 et 41,68 s. Plus haut pic physique du processus 3 970,74 Mio. Chargement, premier pas avec texte, étapes 2 à 8 et décodage VAE avec écriture PNG restent séparés dans les lignes. Le code de ce pipeline est commun aux deux moteurs Blood. Contrôle de non-régression uniquement, sans conclusion sur les latents ni comparaison au worker externe de Rust.

## N22 — Causalité de la fenêtre glissante de Muse

Sur le code de `1cf0c81`, le noyau écrivait jusqu’à 64 lignes dans les 2 048 cases avant que la première requête du lot lise sa fenêtre de 2 048 jetons. Reproduction matérielle sans poids à la position 2 047 sur deux lignes, requêtes et clés nulles, préfixe nul et valeurs nouvelles à un. Le premier résultat vaut 2/4 096 au lieu de 1/4 096. Il a donc déjà lu la ligne suivante.

Le tampon circulaire réserve désormais au plus 2 047 lignes de préfixe et 64 nouvelles lignes, sans changer les 2 048 positions d’attention. Au plus 2 515 968 octets supplémentaires en FP16 sur les 39 couches glissantes, aucun changement de capacité sur les 13 couches globales. Sur M5, égalité exacte pour les 20 combinaisons de positions de départ 2 047, 2 048, 2 111, 4 095 et 32 704 avec des lots de 1, 2, 31 et 64 lignes, sur les 4 096 composantes par ligne. Release, ASan et UBSan réussis.

La fonction Blood de capacité est contrôlée pour les 32 768 limites. Le contrôle hôte `sh tools/proofs/verify_muse_ring.sh` en CI reprend les adresses du shader. CBMC 6.11.0 avec `--cbmc` vérifie 19 propriétés, trois cibles atteintes, tout contexte de 1 à 32 768, tout lot valide de 1 à 64 et les deux types de couches. La vérification porte sur l’absence de collision entre écritures et préfixe encore visible et sur les bornes, sans modéliser le calcul des scores. Un premier essai du harnais avait un générateur symbolique non reconnu, corrigé avant validation. Compilation release et 260/260 tests généraux sur l’arbre isolé de `e5487de` avec cette correction.

## N23 — Bornes des tuiles MPP d’embedding

Dans `23e4189`, une matrice de 15 × 1 024 par 1 024 colonnes modifiait la première sentinelle située après la sortie. Les vues Metal à extents statiques exposaient les lignes absentes de la dernière tuile. Le même défaut apparaît dans un premier prototype gardant l’accumulateur coopératif local. Le contrôle direct a interrompu ces essais avant toute mesure sur les poids.

Deuxième prototype avec vues dynamiques et accumulateur coopératif. Les entiers passent, mais une entrée BF16 fractionnaire donne 1067778334 au lieu de 1067778336 pour les bits du premier résultat FP32. Sur [le checkpoint local](data/embeddings/embedding-rejected.jsonl), le cosinus tombe à 0,999989245 sur huit textes courts. Rejet du prototype. Aucun gain comptabilisé.

Correction retenue, vues dynamiques avec le mode d’accumulation original, mêmes tuiles de 32 × 64 × 32 et précisions. [Cinq paires sur batterie](data/embeddings/embedding-bounds.jsonl), 134 observations valides et empreintes toutes identiques sur les six cas. Variations médianes de temps de −10,63 %, −15,06 %, −1,01 % sur les trois lots courts et −3,70 %, +4,32 %, +2,72 % sur les longs. Le coût sur lots longs reste à surveiller. Ce changement est justifié par l’écriture au-delà de la dernière ligne.

Six tests avec GPU sous release, ASan et UBSan. Contrôle de sentinelles, tailles impaires M/N/K, écritures avec et sans résidu, et comparaison BF16 fractionnaire à des entrées rembourrées correctement dimensionnées en K=1 024 et 4 608. Le script `sh tools/proofs/verify_embed_gemm.sh` vérifie 31 propriétés et trois cibles avec CBMC. Bornes M≤2 048, N et K≤4 608, déroulage de 145. Il vérifie la couverture de chaque tuile et l’ordre des appels. La sémantique interne de MPP est vérifiée par les essais sur appareil.

## N24 — Lots d’outils approuvés et reprise MCP

Avant correction, un lot accepté pouvait échouer en isolant un appel MCP du texte approuvé, ou poursuivre une deuxième commande après passage en lecture seule. La reprise repart du texte exact, de la tâche, de la requête et du projet initiaux, avec le nombre attendu de résultats. L’approbation est consommée avant exécution. Le retour d’une commande impose une nouvelle vérification des permissions et des outils du lot.

`blood check app`, 51/51 tests du bureau sous garde, deux tests ciblés « approved » sous ASan et UBSan. Contrôles avec fichiers jetables et processus locaux de lecture, MCP et commande, dont MCP → commande → MCP. Rejet de la réponse modifiée, du changement de tâche ou de projet, du retrait d’autorisation, du rejeu et de la double validation. Le contrôle porte sur l’exécution des lots, sans modification de l’interface.

## N25 — Nano, filtrage de la loi et désactivation du MTP par tour

Sur `ab315d0`, une fixture avec logits [0, −0,7, −1,6, −1,6], température 1, min-p 0,25 et top-p 0,6 sélectionnait 1 au lieu de 0. La masse exclue par min-p comptait encore dans le seuil top-p. Une autre fixture de répétition rendait 1 au lieu de 2. Le code suit maintenant l’historique Nano de Rust, prompt inclus, jetons masqués compris. Répétition par occurrence dans les vingt dernières positions, puis présence et fréquence sur tout l’historique. Le filtre min-p précède le top-p. Le générateur SplitMix64 et l’ordre par score sont conservés pour Nano Blood. LFM et Qwen gardent leur ordre par ID.

Une requête `mtp:false` désactive le MTP pour ce tour. Les outils et le raisonnement actif repassent par le chemin standard de Nano. Le mode glouton reste le seul mode MTP Nano qualifié ici. La proposition couplée échantillonnée et l’identité des tirages entre RNG différents restent hors des résultats de cette expérience.

31 tests ciblés en développement, release, garde, ASan et UBSan. Contrôle de typage et 267/267 tests release, lint avec 269 avis antérieurs, trois de moins qu’avant. [Sur appareil](data/nano/nano-sampler-acceleration.txt), 90 comparaisons accélérées contre 18 références AR en utilisant `tools/inference/check_acceleration.py`, 90 identiques pour les ID, le texte et l’arrêt. LFM3 DFlash2 64 comparaisons, Qwen4 et Cyber-Frost 18, les deux Nano gloutons 8. Quatre parcours de cache avec [0, 13, 0, 0, 0] jetons réutilisés. Les contrôles gloutons ne suffisent pas à caractériser la qualité du sampling Nano.

## N26 — MCP du bureau, requêtes du serveur et récupération

Sur `ba87a90`, attendre une réponse à une requête avec identifiant texte en stdio expirait. En SSE, aucune réponse ne repartait et la configuration de transport perdait les accents. Les deux transports répondent désormais avec le code −32601 et conservent les identifiants texte ou nombres signés. Les notifications ne déclenchent aucune réponse. La réponse SSE reprend la session et le délai d’origine. La configuration conserve les caractères UTF-8 et échappe les guillemets et antislashs.

`cd desktop && blood check app`, puis `BLOOD_NO_VERDICT_CACHE=1 blood test app/mcp_client_tests.blood app/mcp_tests.blood --guard`, 17/17. Les cinq nouveaux tests passent aussi sous ASan et UBSan. Processus locaux jetables, transport HTTP remplacé par un script sans socket. Contrôles de l’annulation, des délais, de la récupération après réponse invalide ou incomplète, des enfants récoltés, de la suppression des configurations et du budget résiduel de 0 à 7 octets. L’interopérabilité SSE avec un service distant reste hors de cet essai.

## N27 — MCP du moteur, exécution réelle du test en CI

Même défaut côté moteur sur `bbd87c6`. La réponse à « peer-01 » expirait, « 07 » devenait le nombre 7 et les identifiants négatifs étaient ignorés. La fixture était cherchée à une adresse absolue puis passée sous silence hors du poste d’origine. Elle est copiée à côté des paquets de test et son absence provoque un échec. La notification précédant les quatre requêtes ne doit recevoir aucune réponse. La connexion devient inutilisable si l’écriture de l’erreur échoue.

Échec de l’assertion du rappel avant changement, puis réussite sous garde, release, ASan et UBSan. Vérification du démarrage, de la pagination, des deux outils, des identifiants texte et signés, du délai et de la fermeture. `blood check lfm3`, Ruff et mypy réussis, avis de lint Blood existants. Suite release 270/270 dans le répertoire de travail avec les trois nouveaux tests Nano en préparation, dont un inactif en l’absence de checkpoint. La fixture tourne dans un processus Python indépendant du moteur livré.

## N28 — Installation et réparation Image et SVG

Avant le correctif, trois tests échouaient sur l’installation concurrente, les fichiers cachés et les alias. Les parcours source locale, téléchargement et tâche du bureau partagent désormais un verrou pour le répertoire de reprise, contrôlent son identité et refusent de publier un contenu inattendu. La réparation garde les anciens fichiers en réserve et annule les échanges et ajouts déjà effectués si le dernier échoue. Le nettoyage ne supprime que des noms connus. Le téléchargement du bureau vérifie la place disponible avant chaque transfert et réutilise le contrôle SHA par morceaux sur les fichiers existants.

`cd desktop && blood check app` puis 30/30 sous garde dans `app/image_store_tests.blood app/svg_tests.blood app/hub_tests.blood`. Huit tests « Image staging » sous ASan et UBSan. Paquets locaux de 256 Kio au plus, échec réseau simulé, dernier fichier manquant pour déclencher le retour arrière, annulation et changement de dossier. Aucun transfert distant. La coupure de courant en cours de réparation et un volume effectivement saturé ne sont pas simulés. Le gain de mémoire sur de gros fichiers n’est pas chiffré.

## N29 — Identité et format des appels d’outils sur les trois API

Le bridge repart de `call_0` à chaque tour. Dans le serveur de `1a606c8`, deux tours pouvaient donc partager un identifiant, et un résultat incohérent obtenait une réponse 200. Échecs reproduits avant correction. Chaque appel sortant est identifié par la requête du serveur et sa position. Le préfixe Anthropic est `toolu_`. La fonction, l’objet d’arguments et le motif d’arrêt sont vérifiés avant conversion. Une sortie moteur incohérente est signalée comme erreur de passerelle.

83/83 tests serveur sous verrou de dépendances, `blood check`, `make verify-vendor`, build release et quatre tests ciblés en release. Cinq tests Python, Ruff et mypy. Sur loopback, 60 requêtes du serveur réel avec moteur synthétique, 30 paires streaming et JSON identiques, aucune erreur inattendue. Le contrôle distinct des outils parcourt six échanges appel → résultat → réponse (trois protocoles dans les deux modes), dont un caractère UTF-8 partagé entre écritures et les compteurs d’usage. La charge chronométrée et le parcours Metal restent inchangés.

## N30 — Nano, MTP échantillonné sur demande

Extension de N25. La tête propose un ou deux identifiants. Le modèle cible reste seul responsable du tirage et ne lit la ligne suivante que si le jeton émis correspond. En cas de divergence ou d’arrêt, restauration GDP et relecture du seul préfixe retenu. La vérification utilise le même ordre de réduction que le décodage unitaire. Le préremplissage initial ne change pas. Le mode glouton garde son chemin habituel. Aucun changement de défaut. L’activation de MTP et `MLXL3_NEMO_MTP_COUPLED=1` sont toutes deux nécessaires. Blood utilise ses profondeurs 1 et 2 sans imposer le paramètre de fenêtre interne de Rust.

Sur la base de `ba87a90`, 33 tests CPU en développement, release, garde, ASan et UBSan. 3 456 trajectoires bornées, puis 64 graines par frontière de rejet et bonus. Échec attendu d’une mutation qui continue après arrêt. Sur les deux checkpoints, le test Metal compare les 262 144 scores FP32, 32 états et historiques GDP et huit paires de caches MQA sur leur partie vivante, à chaque rejet forcé, au bonus et à la continuation. Égalité bit à bit. Le test exige une variable de checkpoint pour réellement exécuter Metal.

[Bridge de production](data/nano/nano-coupled.txt), 10 références AR et 20 tours MTP. Identifiants, arrêt, compte et texte identiques, dont 12 tours échantillonnés à 0,55, 0,6 et 0,85, graine 42. Aucune affirmation sur le débit ou l’identité avec le générateur aléatoire Rust. Commandes sur chaque modèle séparément dans le répertoire de test préparé par `tools/build/build_lfm3.py` pour la première et depuis le dépôt pour la seconde.

```sh
TB_NANO_COUPLED_TEST_CHECKPOINT="$NANO" BLOOD_NO_VERDICT_CACHE=1 \
  blood test lfm3 -k 'Nano coupled Metal' --release --timeout 360 --show-output
MLXL3_NEMO_MTP_COUPLED=1 python3 -B tools/inference/check_acceleration.py --engine "$ENGINE" "$NANO"
```

## N31 — Démarrage reproductible de la fixture MCP

[CI sur 1a606c8](https://github.com/0xZKnw/trellis-blood/actions/runs/51939050875) en échec sur l’initialisation de la fixture activée par N27. 266/267 côté moteur, serveur et bureau réussis. L’erreur d’origine n’était pas affichée. L’interpréteur Python est maintenant choisi dans le PATH du runner, en mode isolé sans packages externes. Le démarrage à froid a un budget séparé de dix secondes. L’appel volontairement bloqué conserve son délai d’une seconde et doit fermer la connexion. Les erreurs d’initialisation sont affichées. Test réussi en local sous garde et en release après `blood check`. À vérifier au prochain passage hébergé.

## N32 — Transport du bureau, lignes JSONL fragmentées

Sur `bbd87c6`, le transport parcourait à nouveau le début d’une ligne à chaque fragment. Le curseur de recherche reprend au premier octet inconnu et revient au début de la ligne suivante après consommation ou compactage. Le contrôle de taille et le décodage UTF-8 portent toujours sur la ligne complète. Tests des 91 paires de coupures d’une séquence UTF-8 et CRLF, de la ligne suivante, du Markdown hors écran et de l’historique à la reprise puis à la clôture.

`cd desktop && TRELLIS_STREAM_TIMING=1 BLOOD_NO_VERDICT_CACHE=1 blood test app/streaming_tests.blood -k multi-read --release --show-output`. [Mesures](data/transport/desktop-transport.jsonl) de `transport_poll` sur fichier jetable lu par fragments. Une chauffe puis cinq répétitions par version, en séries successives. Médianes en ms pour 576 Kio, 1 152 Kio, 2 304 Kio et 4 608 Kio respectivement 0,430 → 0,204, 1,200 → 0,396, 3,326 → 0,941 et 8,295 → 1,645. Au plus grand format, plages 7,818–8,680 et 1,102–1,925. Mesure CPU isolée sans inférence. Aucun gain de première réponse affichée déduit de ces durées. Typage du bureau, 38/38 tests sous garde et 3/3 ciblés sous ASan et UBSan.

## N33 — Rappel et cache sur des documents calibrés par le moteur

`tools/inference/bench_context.py` utilise le processus de production, le protocole et les garde-fous du banc. Le document place trois codes synthétiques vers 5 %, 50 % et 95 % des phrases. Mesure des positions réelles en caractères et du nombre de jetons d’entrée. L’option `--single-probes` interroge ensuite chaque clé séparément sur le même document. On distingue présence des codes, ordre et conformité textuelle stricte. La suite couvre aussi la modification du milieu, l’extension du dialogue, le changement de propriétaire, l’annulation après le premier fragment et la reprise. Une divergence avec le tour sans cache est un échec du banc.

Sur `a788215`, LFM3 v2 5 bpw glouton, contexte 4 096 et 24 sorties maximum, graines 42 et 2512. [Premier essai](data/lfm3/context-lfm5-initial.jsonl), puis [mêmes documents et sondes unitaires](data/lfm3/context-lfm5-4096.jsonl) de 3 804 et 3 715 jetons pour les deux questions groupées. Les réponses incluent deux des trois codes dans chaque cas, zéro réponse complète et ordonnée. Séparément, 1/2 au début, 1/2 au milieu et 2/2 à la fin. Les dix comparaisons par passage concordent. Un seul des deux prolongements profite du cache, 3 738 jetons réutilisés et TTFT réduit de 2 101 puis 2 158 ms sur ce cas. Les réponses après changement de propriétaire et annulation repartent de zéro. Ne pas généraliser ce taux de rappel ou de succès du cache à d’autres données.

Sept tests Python dont simulation du bridge, Ruff et mypy. CrossHair confirme les trois postconditions de `window` pour 4 096 ≤ capacité ≤ 65 536, dont la réserve minimale de 160 positions. La propriété porte sur l’intervalle de calibration, pas sur la qualité des sorties. Reproduction sur batterie sans économie d’énergie, ou avec `--power-source AC` sur secteur.

```sh
python3 -B tools/inference/bench_context.py --binary "$ENGINE" --model "$LFM" \
  --power-source Battery --context-length 4096 --seed 42 --seed 2512 \
  --single-probes --output "$OUT/context-4096.jsonl"
```

## N34 — Rejeu des outils, nom de la fonction et arguments

À la suite de N29, quatre cas ont reproduit une mauvaise correspondance dans l’historique. Un identifiant dupliqué était accepté, le nom fourni pouvait masquer la fonction désignée par l’identifiant, un résultat Ollama sans identifiant n’était pas relié à son appel pour Nano et les arguments Ollama omis étaient refusés. Le serveur vérifie les identifiants de tout l’historique transmis, utilise le nom correspondant à l’identifiant et, pour les réponses Ollama sans identifiant, consomme le premier appel en attente du même nom dans le tour. Un objet vide représente les arguments omis.

86/86 tests du serveur avec dépendances gelées et cache de verdict désactivé. Trois cas ciblés en release, garde, ASan et UBSan. Typage, lint sans nouvel avis, `make verify-vendor`, build release et cinq tests Python. Serveur réel, moteur de test local, 60 requêtes, 30 paires, 0 échec inattendu, médiane 12,413 ms et p95 19,333 ms. Les six allers-retours d’outils contrôlent maintenant le nom et l’identifiant reçus par le processus enfant. Pas de temps d’inférence dans cette mesure.

## N35 — Dernière ligne visible après un arrêt ou l’ajout de sources

Le suivi de la conversation observait seulement le nombre de messages et d’octets. Une annulation sans nouveau texte laissait 21,77 points de contenu masqués dans la scène de 1 180 × 780. Le suivi réévalue maintenant la hauteur à la fin de génération et au changement d’état interrompu. Il conserve la position du lecteur qui est remonté.

Quatre scénarios de défilement, automatique ou manuel, arrêt ou ajout de sources, à 960 × 660, 1 180 × 780 et 1 440 × 900. Simulation hors écran via `ui.Scene` et `FakeShell`, sans fenêtre utilisateur. Typage du bureau, 40/40 tests des modules concernés sous garde à la taille initiale, puis quatre tests « Desktop streaming » dont les douze combinaisons de taille et comportement sous garde, ASan et UBSan.

## N36 — Noms MCP et objets imbriqués dans le moteur

Sur `663ef60`, le nom `mcp.server:list-all_2` était rejeté alors qu’il est accepté par la référence. Un objet imbriqué à 26 niveaux devenait une chaîne. Les quatre lectures d’arguments appliquent désormais le même budget de profondeur que leur réinsertion dans le pont. Six conteneurs de l’enveloppe sur 96 laissent 90 niveaux à l’objet. Les règles d’accès et le filtrage par la liste autorisée ne changent pas.

Deux échecs reproduits avant correction. Trois tests supplémentaires vérifient les syntaxes XML, Nano et Muse, la préservation des arguments et le décodage de l’enveloppe complète à la limite 90 puis le rejet à 91. `blood check lfm3`, 12/12 sous `blood test lfm3 --release -k tool`, puis 3/3 ciblés sous garde, ASan et UBSan. Deux avertissements et un conseil de lint antérieurs dans le fichier. Cas CPU sans poids.

## N37 — Sauvegarde d’un brouillon pendant une conversion

Sur `129b807`, à l’expiration de la minuterie de sauvegarde pendant une conversion, le contenu était écrit mais le compteur restait à 1. La modification suivante ne programmait aucune sauvegarde. Les deux chemins de l’événement utilisent désormais la même routine qui réarme le mécanisme même si le contenu a déjà été sauvegardé.

Échec reproduit sur l’assertion du compteur. Un test rejoue deux éditions et deux rechargements depuis un profil temporaire. Conversion simulée dans l’état d’application, sans démarrage de worker. `blood check app` et `BLOOD_NO_VERDICT_CACHE=1 blood test app/profile_journey_tests.blood` en garde, release, ASan et UBSan réussis.

## N38 — Rejouer une conversation après relance du serveur

L’identifiant lié au compteur de N29 pouvait réapparaître après relance complète du serveur. L’échec a été reproduit avec le premier appel d’une ancienne conversation réinjecté dans un nouveau processus logique. Le préfixe associe maintenant l’heure de démarrage et le compteur monotone de haute résolution, puis la séquence de requête et l’index de l’appel. Un remplacement du moteur dans le même serveur conserve cette séquence. Il s’agit d’identification des appels, sans propriété d’authentification.

87/87 tests du serveur avec dépendances gelées, 11/11 outils en release. Typage, lint sans nouvel avis, `make verify-vendor`, build release et 60 requêtes du serveur sur loopback avec moteur simulé, 30 paires concordantes, aucune erreur inattendue. La régression cible deux instances de l’API démarrées dans la même seconde.

## N39 — Trois expériences DFlash2 à parité vérifiée, toutes écartées

Départ `ba87a90`, applications signées, préfixes froids à chaque requête, 3 paires par charge et 128 jetons, M5. [Première passe de A](data/lfm3/dflash-compact-15.jsonl) à largeur 15 en 5 bpw sur batterie. Médiane des variations appariées du décodage −5,70 %, −5,47 % et −4,33 % pour texte, code et comptage. Le préremplissage a lui aussi baissé. À cette largeur, A n’affecte directement que les petits lots de validation. [Démarrage interrompu](data/lfm3/dflash-aborted.jsonl) lors des compilations CPU, mesures exclues de l’analyse. [Reprise isolée](data/lfm3/dflash-candidates.jsonl) à largeur 3 sur secteur, y compris les quatre lignes de projection visées par B. Aucun mélange des alimentations. Les 45 comparaisons des trois variantes aux références de largeur 3 donnent les mêmes signatures de jetons, texte, flux et arrêt. Les pourcentages sont les médianes des ratios appariés.

| Variante | 5 bpw texte | 5 bpw code | 5 bpw comptage à 0,6 | 8 bpw texte | 8 bpw code |
|---|---:|---:|---:|---:|---:|
| A, lecture directe des petits lots du brouillon | +0,33 % | +1,21 % | −1,69 % | +0,13 % | +2,88 % |
| B, quatre accumulateurs explicites du vérificateur | +0,51 % | −0,43 % | −0,43 % | +1,24 % | +2,61 % |
| C, proposition et première vérification gloutonne dans la même commande | +0,63 % | +1,08 % | −3,63 % | +2,34 % | +1,95 % |

- A retire le double tampon partagé de `compact_rows`. 35 cas synthétiques sur Metal contre l’ancien shader puis un oracle scalaire avec sentinelles. Les 64 générations accélérées de `check_acceleration.py` reproduisent les références. Indexation des sept formes, 1–4 lignes et décalage 0 ou 1 contrôlés sous CBMC, 57 propriétés et cinq cas atteints pour le contrôle autonome.
- B supprime une allocation locale visible dans le code intermédiaire Metal sans réordonner les produits. Sur les deux exports, comparaison des scores complets puis d’une continuation après restauration. 13 propriétés d’adressage CBMC, cinq cas atteints.
- C enchaîne la première vérification sur le tampon GPU de propositions. Sur chaque export, contrôle des propositions, des scores et de la continuation à la position 255, largeurs 1, 3, 6, 7 et 15. 4 096 000 composantes par export. Contrôle du masque, de l’ancre et des accès aux propositions, 47 propriétés CBMC et cinq cas atteints.

Les différences en largeur 3 sont faibles et non uniformes. Le temps total du code 8 bpw avec C varie de −0,54 % seulement. Les trois variantes restent hors production. Copies de travail isolées conservées localement dans `.bench/nightshift-20261226/rejected/` (`tree.patch`, `projection-b.patch`, `fused.patch`). Pour rejouer, appliquer une seule variante à la révision indiquée et utiliser les cas `text:454:128:0`, `code:453:128:0` et, en 5 bpw, `count:0:128:0.6` de `tools/inference/bench_trellis.py` avec contexte 8 192 et le brouillon de référence.

## N40 — Réglages par modèle après changement du catalogue

Sur le bureau de `1d7d48c`, quand un modèle disparaissait, son contexte de 16 384 restait actif sur le modèle de repli configuré pour 4 096. Échec reproduit au redémarrage. L’import, le choix dans la bibliothèque, le projet et la redécouverte suivent la même logique de sauvegarde et de restauration des réglages. Un nouveau scan du même modèle préserve les modifications en cours.

Cas d’absence, de retour et d’ajout manuel sous un HOME jetable, avec contexte et top-k différents. Typage du bureau, 19/19 tests ciblés du catalogue, des profils, projets et branches sous garde, 3/3 ciblés sous ASan, 4/4 sous UBSan. Le lot inclut le parcours CPU décrit ensuite. Aucun poids réel déplacé.

## N41 — Reprise d’un profil du bureau après arrêt et retrait d’un modèle

Le nouveau parcours `cd desktop && BLOOD_NO_VERDICT_CACHE=1 blood test app/profile_journey_tests.blood -k 'Desktop profile:' --guard` utilise un profil et deux modèles factices temporaires, deux processus enfants réels et des messages de synchronisation après `ready` et le premier fragment. Il suit une conversation, un projet et ses pièces jointes, le signal d’interruption, la sauvegarde, une relance après retrait du premier modèle puis une nouvelle tentative sur le second. La branche, le document et le brouillon sont relus du disque.

Contrôles communs de N40 et test spécifique sous garde, ASan et UBSan. `blood check app` réussi. `blood lint app` remonte 1 639 avis antérieurs hors lignes modifiées. L’image factice sert à vérifier la conservation du brouillon uniquement, sans test de décodage. Aucun GPU, modèle réel, accès aux conversations de l’utilisateur ou affichage AppKit dans ce scénario.

## N42 — Validation des outils avant ouverture du flux

Sur `9a3470f`, sept cas échouaient, dont la perte d’un schéma, un objet valide à profondeur 90 transformé en 502, des entrées invalides déjà en réponse 200 et le refus de combiner `tool_choice: none` avec une sortie structurée. Les outils du client sont vérifiés avant admission, avec les limites HTTP de Rust de 128 fonctions et 64 caractères ASCII par nom. Le choix nominatif non implémenté reçoit une réponse 400 qui propose de n’offrir que cette fonction et d’exiger un appel. Les choix `any` d’Anthropic et `required` d’OpenAI sont conservés. Les outils distants d’Anthropic sans schéma d’entrée ne sont pas offerts au moteur.

94/94 tests du serveur avec dépendances gelées, 18/18 outils en release, typage, `make verify-vendor`, build release et lint sans nouvel avis. Six tests Python, Ruff, mypy et contrôle CrossHair du constructeur de fixture pour les deux valeurs booléennes. Serveur réel et moteur simulé sur loopback, 60 requêtes, 30 paires, 0 échec inattendu, médiane 12,138 ms, p95 19,358 ms. Les trois parcours en streaming hors mesure atteignent 90 niveaux, avec vérification du schéma et des arguments. Pour N38, trois processus serveur successifs et six requêtes avec rejeu de l’historique donnent trois identifiants distincts.

## N43 — Muse-Glimmer 3 bpw, lectures contiguës du poids Mul1

Le profil N03 attribuait 89,3 % du préremplissage Metal à `qmm` et 74,2 % de la suite à `qmv`. Sur la base `bab47d3` avec fenêtre déjà corrigée, les voies Mul1 regroupent les lectures d’une tuile de poids et placent les produits partiels dans l’ordre des anciennes voies avant la réduction SIMD. Même table, mêmes poids et même précision. Spécialisation limitée aux lignes multiples de 128, débits de 2,5 à 4 bits pour la projection unitaire et de 2,5 ou 3,5 bits pour les lots de huit. L’ancien chemin traite les autres formes.

[Essai initial](data/muse/muse-pilot.jsonl) de trois paires, 184 entrées et 24 sorties sur batterie. 3,86 → 6,86 jetons/s en décodage. [Variantes](data/muse/muse-variants.jsonl) sur la même charge. B, extraction des symboles sur 32 bits, perd 3,1 % au décodage. C, 16 lignes au lieu de huit, gagne 3,8 % en décodage mais perd 25,6 % au préremplissage. Choix de A. La [première série longue](data/muse/muse-power-change.jsonl) a été arrêtée au changement d’alimentation, sans combiner ses mesures avec le secteur.

[Confirmation sur secteur](data/muse/muse-paired.jsonl), cinq paires alternées en processus séparés, contexte 2 048, 508 entrées, 128 sorties gloutonnes, graine 42, aucun préfixe réutilisé. Cinq signatures identiques pour les jetons, le texte, le flux et l’arrêt. Médianes des valeurs absolues et variation médiane des paires.

| Mesure | Avant | Après | Variation |
|---|---:|---:|---:|
| Préremplissage en jetons/s | 31,00 | 43,25 | +39,6 % |
| Décodage utile en jetons/s | 3,86 | 6,93 | +79,4 % |
| Premier jeton en secondes | 16,388 | 11,745 | −28,4 % |
| Requête chaude en secondes | 49,258 | 30,055 | −39,0 % |
| Chargement du processus en ms | 1 895 | 1 903 | +0,5 % |
| Pic physique du processus en Mio | 10 227 | 10 224 | −0,01 % |

Plages de décodage 3,834–3,906 et 6,769–7,017. Plages de temps mur 48,855–50,113 s et 29,771–30,507 s. Le [nouveau profil](data/muse/muse-profile.jsonl) de 184 entrées et huit sorties donne 84,6 % de la phase initiale à `qmm8c` et 56,3 % de la suite à `qmv_coal16`. La projection reste la première cible. Ces pourcentages de la sonde instrumentée ne déterminent pas le gain applicatif.

54 comparaisons synthétiques sur l’appareil avec la projection générique, toutes les valeurs FP16 identiques, lots de 1 à 65 dont les queues, lignes de 16 à 19 968. Vérifié en release, ASan et UBSan. [Empreintes du modèle](data/muse/muse-control.txt) identiques pour les 202 048 scores FP32 et le cache KV actif de chacune des 52 couches à sept étapes successives. 275/275 tests en release avec les entrées Metal sur demande, typage et aucun nouvel avis sur le test. Le script hôte extrait les expressions du shader. CBMC 6.11.0 vérifie 106 propriétés pour chacune des 24 combinaisons de taille de ligne et de débit, 256 threads, indices de lot 0..7 et 156 itérations au maximum. Trois cibles atteintes. Une permutation erronée des voies est rejetée. Le contrôle initial utilisait une fonction non reconnue par CBMC pour les variables symboliques. Il a été corrigé et découpé par forme. Cette vérification porte sur les adresses et la permutation, les résultats flottants ont été comparés sur Metal.

[Contrôles des autres modèles](data/muse/muse-other-models.jsonl), 12/12 paires concordantes. En décodage, −0,23 % sur LFM3 5 bpw et −0,47 % sur Nano turboderp. La première série signale −8,80 % sur LFM3 8 et −8,30 % sur Qwen4. La vitesse se rétablit à la troisième répétition sur LFM3 8. [Cinq paires supplémentaires dans l’ordre inverse](data/muse/muse-other-models-recheck.jsonl) pour ces deux modèles, dix signatures concordantes. Écarts respectifs −0,58 % et −0,26 % en décodage, +0,08 % et −0,14 % en préremplissage. La régression initiale n’est pas reproduite, sa cause reste indéterminée. Les variations des autres modèles ne constituent pas des gains. Décision de garder A sur les formes vérifiées.

## N44 — Comptage du cache API et contrôle sur Metal

Sur `efc3a01`, trois cas en défaut. Absence de détails du cache, cumul de quatre choix à zéro au lieu de douze et réponse 200 sur des compteurs impossibles. Le compteur de préfixe est borné au prompt de chaque choix, les cumuls sont saturants. En JSON et en flux, OpenAI expose `prompt_tokens_details.cached_tokens`, Anthropic sépare l’entrée nouvelle, la lecture et la création de cache. Le patch de la bibliothèque embarquée conserve le champ et sa sérialisation typée. Le contrôle `make -C server verify-vendor` vérifie la correspondance avec l’amont épinglé.

97/97 tests serveur dans les cinq configurations de vérification, dont garde, ASan et UBSan. Contrat local CPU, sept tests Python, Ruff, mypy et actionlint. CrossHair confirme le calcul du contrôleur Python pour 1..8 192 jetons d’entrée, 0..prompt en cache et 1..512 en sortie sur trois formats. Le serveur Blood est couvert par tests. La CI ajoute six sondes de cache à la charge de 36 requêtes sur moteur de test, rejouée localement avec 18 paires identiques.

[Serveur et moteur Metal réels](data/transport/http-cache-metal.jsonl), LFM3 v2 5 bpw sur secteur avec contexte 2 048. 36 requêtes, 18 paires concordantes, aucune erreur inattendue, médiane 349,658 ms et p95 840,884 ms. Compteurs de cache de 0 → 19 → 0 pour les deux routes OpenAI et Anthropic sur des entrées de 18, 38 et 58 jetons. Prolongement en mode flux puis changement de propriétaire. Arrêt propre sans processus enfant. Reproduction en ajoutant `--cache-check --requests 36` à la commande Metal de `tools/inference/stress_api.py`.

## N45 — Maxima stables pour les propositions Qwen4

Sur `7a16b73`, les huit groupes SIMD du calcul de confiance relisaient les maxima dans le même tableau partagé que les sommes des exponentielles. Une publication précoce pouvait donc changer le jeton élu. Dans la transcription C des expressions Metal, traiter le groupe 1 avant le groupe 0 sur 256 scores (2 à l’indice 0, 4 à l’indice 32, −128 ailleurs) élit 0 avec −0,693147 au lieu de 32 avec −0,126928. Le défaut d’ordre a été reproduit à l’hôte. Sa fréquence sur la puce est inconnue.

Deux zones distinctes, 32 octets de plus par groupe de threads, même nombre de barrières. `sh tools/proofs/verify_qwen_argmax.sh --cbmc` vérifie les 40 320 ordres par groupes entiers sous ASan et UBSan et 10 propriétés d’adressage pour les 8 × 8 × 32 positions, trois cibles atteintes, deux échecs avec la version antérieure. Le test ne modélise ni l’ensemble des entrelacements ni le calcul flottant GPU. CI hôte ajoutée. Sur Metal, `TB_QWEN4_CHECKPOINT=1` avec le filtre `Qwen MTP argmax preserves` passe en release, ASan et UBSan sur 33, 256, 257 et 248 320 scores, égalités, décalage d’écriture et mode sans confiance inclus. Typage et vérification des scores et états sur Cyber-Frost en mode court réussis. Correctif de justesse, sans revendication de vitesse.

## N46 — Refuser les scores non finis du décodage Qwen4 MTP

Sur `3237011`, un NaN ou un −∞ isolé disparaissait de la comparaison, un +∞ pouvait gagner. La voie gloutonne ordinaire rejette une ligne de scores non finis. Le réducteur MTP transmet maintenant une sentinelle à l’hôte en cas d’anomalie, avec ou sans confiance. Les indices du GPU sont validés avant accès à une tête compacte et avant restitution d’un jeton. L’avancement de la position attend la vérification des lectures.

`sh tools/proofs/verify_qwen_bounds.sh` avec CBMC 6.11.0, 98 propriétés et 5 cibles atteintes pour deux motifs FP32 arbitraires, les deux modes, tout indice 32 bits et 0..248 320 lignes. La mutation qui restaure la lecture initiale est rejetée. Le modèle scalaire ne vérifie pas les intrinsics de groupe. Les 10 propriétés et trois cibles de N45 passent encore. Sur M5, quatre tailles de vocabulaire avec NaN, +∞ ou −∞ en dernière position, indices sentinelles, égalités et décalage, tests release, ASan et UBSan. Index hôte en mode garde, scores et états Qwen4 réels à 2 048, 277/277 tests release avec les tests sur matériel soumis à leur variable d’activation. Les chronos du contrôle avec N45 sont séparés des changements d’optimisation.

## N47 — Projection basse des hyperconnexions Qwen4 et Cyber-Frost

L’IR Metal conservait trois tableaux locaux indexés dans `q4_hc_down_batch`, deuxième coût de début de requête dans N03. Deux vecteurs de quatre jetons par ligne avec des indices fixes éliminent ces allocations et conservent les additions dans l’ordre du noyau unitaire. Les voies de fin lisent la dernière entrée valide et seules les sorties utiles sont écrites. Aucun changement de poids, de routage, d’activation ou de capacité. Vérification MTP et décodage unitaire inchangés.

[Étude des tuiles](data/qwen4/qwen-hc-tiles.txt) sur M5, 18 longueurs exactes par variante. Médiane hors première répétition, temps hôte en µs par projection incluant la soumission et l’attente amorties sur 8 appels pour 64/128 entrées ou 64 appels pour 2/8 entrées. La tuile initiale de 8 × 8 réécrite est retenue pour les lots de 64 (625 → 189) et 128 (1 211 → 778). 8 × 4 améliore les petits lots mais donne 210 et 825. 4 × 8, 4 × 4, 2 × 8 et 8 × 12 donnent 1 314, 1 619, 2 464 et 976 à 128, écartées.

[Comparaisons applicatives](data/qwen4/qwen-hc.jsonl) isolées sur `96398d5` avant intégration à `60949ec`, secteur, contexte 2 048, température zéro, graine 42, sans cache après chauffe. 19/19 paires concordent, dont deux sondes initiales de trois paires sur Cyber-Frost. Valeurs absolues médianes par bras et variation médiane par paire.

| Modèle et entrées/sorties | Paires | Préremplissage en jetons/s | Premier jeton en ms | Requête en ms | Décodage en jetons/s |
|---|---:|---|---|---|---|
| Qwen4 AR 523/128 | 5 | 282,55 → 311,90 (+10,30 %) | 1 858 → 1 683 | 5 408 → 5 226 (−3,24 %) | 35,79 → 35,85 |
| Cyber-Frost AR 1 319/64 | 5 | 269,98 → 298,23 (+10,60 %) | 4 892 → 4 430 | 6 703 → 6 261 (−7,12 %) | 34,80 → 34,65 |
| Qwen4 MTP3 523/64 | 3 | 253,12 → 277,62 (+9,93 %) | 2 073 → 1 889 | 4 453 → 4 288 (−4,50 %) | 26,43 → 26,26 |

Plages du préremplissage AR, 282,43–283,48 contre 311,52–314,34 pour Qwen4 et 265,01–272,16 contre 295,55–300,00 pour Cyber-Frost. Pic physique inchangé à 0,04 % près. [Trois paires MTP1 pour N45 et N46](data/qwen4/qwen-argmax.jsonl) sur la base de N44, 523/64, signatures identiques, 4 299 → 4 297 ms. Aucun gain attribué au contrôle des indices.

`TB_QWEN4_HC=1` et filtre `Qwen down projection reference` sur Metal, release, ASan et UBSan. Comparaison bit à bit de 2 113 536 sorties FP32 des 128 tailles de lots avec le noyau unitaire, plus sentinelles. `sh tools/proofs/verify_qwen_hc.sh` avec CBMC 6.11.0, 48 propriétés d’adressage pour les lots de 1 à 128, toute tuile, 256 threads, 32 tours et huit positions par axe. Trois cibles atteintes, quatre échecs en omettant le −1 dans le calcul de la dernière voie. Les réductions flottantes sont contrôlées sur la puce. Contrôle complet des états et scores après vérification jusqu’à la branche sparse de Qwen4 et en mode court sur Cyber-Frost. 278/278 tests release avec les tests opt-in désactivés par défaut. Sur le binaire intégré, [18/18 comparaisons MTP1..3 contre AR](data/qwen4/qwen-hc-acceleration.txt), trois requêtes par modèle dont une échantillonnée et une de 523/128, puis isolation du cache.

[Nouveau profil](data/qwen4/qwen-hc-profile.jsonl) à 133/8, même signature que N03. La part de la projection dans la première phase passe de 21,6 % à 12,6 %. Le traitement groupé des experts K2 occupe ensuite 43,1 %. Reproduction avec `tools/inference/bench_trellis.py` et `--case text:454:128:0`, `--case code:1245:64:0` ou `--case text:454:64:0` selon la ligne et la profondeur.

## N48 — Lecture de la projection compacte Qwen4

La référence Rust refuse les tailles de tenseur incohérentes et les listes de vocabulaire qui ne sont pas strictement croissantes. Sur `7a8c3e8`, le lecteur manuel acceptait une plage d’un octet pour une ligne U32 de 256 éléments, reproduit avec le chargeur extrait et des tampons CPU. Le lecteur Safetensors du projet contrôle désormais la couverture des données. Les trois formes et types attendus sont vérifiés avant allocation du moindre tampon de la tête compacte. Toutes les lectures se font par morceaux sur le même fichier. Un fichier incomplet laisse la tête intégrale disponible.

Deux tests de régression CPU, métadonnées et fichiers temporaires, sous garde mémoire, ASan, UBSan et release. Plage tronquée, tailles, types, ordre et bornes des ID, classe du fichier, en-tête de 1 Mio et troncature après ouverture inclus. Contrôle borné externe de 1 092 longueurs, seules les tailles prévues de 1 024 et 64 octets passent. Six scénarios de l’extrait hôte avec erreurs d’entrée/sortie et de calcul, 18 tampons factices alloués et 18 fermés. Typage et 280 tests du moteur plus une sonde locale dans la copie de vérification. La sonde charge effectivement les projections locales de Qwen4 et de Cyber-Frost sur Metal, et confirme le repli si `TB_QWEN4_MTP_COMPACT=0`. Vérification des états et scores Qwen4 à 2 048. La préparation au premier démarrage est un chantier distinct.

## N49 — Nano K2, contrôle intégral conservé, trois variantes écartées

Base `96398d5`. Les experts K2 dominaient le temps de calcul sur Nano. A remplace la mémoire partagée de 16 Kio par une réduction directe dans le même ordre. B change le calcul du code Mul1 par octets. C réduit aussi la grille des emplacements sous-utilisés. [Mesures du noyau en ms](data/nano/nano-k2-kernel.txt), 24 puis 44 configurations sur M5, 65 536 états dans les deux voies, jusqu’à 1 024 couples de routes, sorties exactes. Sur une vague de 16 jetons avec 224 emplacements, A réduit W1 de 4,93 % et W2 de 1,47 %. B ralentit de 18 à 34 %. C aide sur un seul jeton mais perd par rapport à A sur les lots de 8, 15 et 16. Les modèles d’indices de A et C passent respectivement 23 et 14 propriétés CBMC et 4/4 et 5/5 cibles de couverture. Une mutation d’index de A est rejetée.

[Contrôle sur poids réels](data/nano/nano-k2-checks.txt) avant comparaison des latences. Pour chacune des deux quantifications et chaque version, 128 étapes unitaires avec entrées imposées, puis préremplissages à 1, 16, 17, 64 et 128 suivis chacun de trois pas gloutons. Même empreinte par étape pour les 262 144 scores FP32 et les états vivants (32 couches GDP et 8 MQA). 38 797 312 valeurs et 4 835 344 384 octets d’état comparés par modèle sur des chemins de calcul correspondants. Aucune hypothèse d’égalité imposée entre le préremplissage et l’unitaire.

[Essais du moteur](data/nano/nano-k2.jsonl), contexte 2 048 sur secteur, AR, trois paires par cas, 12/12 signatures identiques. Les temps de requête à 514/32 changent de +2,77 % sur turboderp et −0,21 % sur QAD. À 151/16, +3,01 % et −3,11 %. Essais courts et exploratoires, la baisse observée au niveau du noyau ne se traduit pas par un gain reproductible sur les deux profils. Aucune variante activée.

Réutiliser le test sur deux copies en changeant uniquement la projection groupée. Dans les deux espaces préparés, lancer `TB_NANO_K2_CHECKPOINT="$MODEL" BLOOD_NO_VERDICT_CACHE=1 blood test lfm3/nano_k2_probe_tests.blood -k 'Nano K2 checkpoint' --release --timeout 900 --show-output >log 2>&1` puis `python3 -B tools/inference/models/compare_nano.py avant/log apres/log`. L’empreinte du chemin doit correspondre, celle du shader doit changer. Typage, garde, ASan et UBSan sur la fixture CPU, lint Blood sans diagnostic après ajout des bornes du prompt. Trois tests Python du comparateur dont 56 mutations, Ruff, mypy strict, actionlint, CI. CrossHair vérifie les tailles et incréments d’état pour 1..131 et les ID d’entrée pour 0..127. Cette vérification exclut les calculs GPU et les hachages.

## N50 — Regroupement du moteur et de la référence CPU

Sur `96c2730`, déplacement des 169 fichiers du moteur, de la référence miniature, de l’échantillonnage et des correctifs locaux sous `engine/`. Les sources des sept familles sont regroupées dans `engine/src/models/`. Le pilote prépare un paquet Blood de même nom et refuse les collisions entre noms, les manifestes imbriqués et les fichiers sources liés. Les binaires autonomes vont dans `build/bin/`. Le chemin du binaire intégré dans l’application est conservé.

Comparaison avant/après des 200 fichiers de l’espace de compilation, chemins et octets identiques. Six tests Python du rangement et 27 tests des outils de mesure, Ruff, mypy strict du pilote et actionlint. `make lfm3`, `make test-lfm3` 282/282 avec activation séparée des cas matériels, `make test` 16 parcours de référence sous Python 3.9.6. Écart de calcul dans la référence Python 3.12.16 reproduit également dans l’archive initiale, suivi à part. La vérification du décodeur sur les logits de référence passe avec une erreur absolue maximale de 2,51 × 10⁻⁷.

## N51 — Bureau par domaine et tests associés

Sur `3e8b525`, les 154 fichiers du bureau rejoignent quatorze dossiers sous `desktop/app/`. Le manifeste reste à la racine du paquet. Le pilote du moteur résout le registre embarqué dans `app/models/`. Les scripts de vérification des adaptateurs macOS, les notes et les dépendances du Makefile suivent les nouveaux chemins.

Liste des tests du bureau inchangée avant et après le déplacement. `blood check app/`, 444/444 tests par défaut et avec `--guard`, 6/6 tests de packaging, syntaxe de l’adaptateur natif et de la prévisualisation, essais audio, capture et téléchargement avec ASan et UBSan, contrôle borné du téléchargement 6/6 propriétés et trois cibles atteintes. Nouveau staging du moteur avec le registre, vérification des types et 282/282 tests release. Les essais conditionnés à du matériel ou des modèles restent distincts des comptes par défaut.

## N52 — Serveur HTTP et copie du parseur

Sur `98879aa`, séparation de `server/app/protocols/` et `server/app/engine/`. Le parseur, sa licence, le correctif et les empreintes sont réunis sous `server/vendor/`. Les cibles de vérification, le manifeste de l’espace Blood, la licence du bundle et les exemples suivent ces chemins. Aucun octet du parseur ne change.

Essai en copie isolée puis sur le dépôt. Après changement du manifeste, un premier `blood check --frozen` avec l’ancien store refuse la nouvelle arborescence. `blood check` actualise le store sans changement du verrou. `make check verify-vendor test-frozen build-release` puis `blood test --guard` avec cache des verdicts désactivé réussissent, 97/97 deux fois, les trois fichiers amont correspondent aux empreintes et le contenu local au correctif. Lint du serveur et syntaxe du script de packaging vérifiés.

## N53 — Outils de compilation et de qualification

Sur `4495d2c`, déplacement de 69 fichiers sous `tools/{build,cli,desktop_smoke,inference,proofs,reference}/` avec [index des commandes](../../../../tools/README.md). La CI lance les quatre suites de compilation et d’inférence. Les modèles, l’API et le protocole du moteur ont des répertoires dédiés. Les chemins de la génération du paquet et le verrou de la machine sont conservés.

Le pilote retrouve les douze révisions épinglées existantes. Les 200 fichiers préparés ont le même contenu qu’en N51, sauf un chemin en commentaire mis à jour en N52. Tests Python 6 + 53 + 1 + 31, 16 parcours de `make test`, Ruff F/E9, mypy strict du pilote et de ses tests, ShellCheck et actionlint réussis. Les dix scripts de vérification retrouvent les sources déplacées et passent leurs contrôles bornés CBMC, y compris les 24 configurations Mul1. Test de cycle de vie des encodeurs sous ASan et UBSan, cinq avertissements SDK de dépréciation existants. `make -C desktop bundle audit` avec sortie jetable, signature ad hoc vérifiée, licence du parseur identique, 30 dépendances système sur 3 exécutables. Aucun essai de performance déduit de ces contrôles.

## N54 — Documentation et données par sujet

Sur `27c235a`, [bilan de parité](../../../PARITY_STATUS.md) déplacé sous `docs/`. Les [données de la campagne](README.md) sont regroupées par famille et par sujet. Les liens depuis le projet, les notes de compilation et le journal ont été redirigés vers les emplacements actuels. Les noms de chemins temporaires internes au paquet Blood restent valides.

Comparaison des 46 traces avec les blobs Git précédents, toutes identiques et toutes reliées au journal. Décodage des 1 567 enregistrements JSONL, contrôle des cibles de 152 liens locaux sans erreur avant cet ajout. Les liens externes et les ancres HTML ne font pas partie de cette vérification.

## N55 — Référence du décodeur indépendante de la version Python

Sur `0ba125d`, `sum` en Python 3.12 modifiait 128 des 160 logits de la petite référence en comparaison exacte, avec un écart maximal de 6,66 × 10⁻¹⁶. Les additions de RMSNorm et du dénominateur de softmax suivent maintenant explicitement l’ordre d’origine. Aucune valeur de la référence gelée ni du décodeur Blood ne change. L’empreinte du fichier de constantes dans le guide tient compte du chemin corrigé dans son en-tête en N53.

Sous Python 3.9.6 et 3.12.16, deux tests de régression, trois fichiers régénérés à l’identique en dossiers jetables, les 160 logits et huit ID de référence exacts. Les 16 parcours de `tools/reference/crosscheck.py` sur le décodeur produisent des rapports identiques. Z3 ne trouve aucune somme différente de l’addition binaire64 séquentielle sur les 511 réductions enregistrées dans chaque version. Cette vérification est limitée à la fixture. Ruff F/E9 et actionlint passent, tests ajoutés à la CI.

## N56 — Isolation du cache MTP dans les comparaisons

Sur `e47fd1a`, les deux outils d’accélération donnaient accès au répertoire de brouillons du profil courant. Le moteur Rust ou un moteur Blood capable de préparer sa projection pouvait ainsi le modifier. Chaque processus a désormais un répertoire vierge et des chemins isolés pour les modèles gérés. Les poids indiqués explicitement restent accessibles. Le [guide](REPRODUCE.md) explique l’entrée optionnelle `--compact-head`. Le comparateur distingue les profils initiaux, y compris les anciens journaux sans cette information.

63 tests d’inférence sous Python 3.9.6 et 3.12.16, dont dix sur les profils et les commandes lancées avec de faux moteurs. Liens, fichiers spéciaux, contenu modifié, troncature et empreinte incorrecte couverts. Parmi 1 296 journaux synthétiques, 1 260 mélanges dans un bras sont refusés, 30 comparaisons entre états différents ne produisent aucun delta et six comparaisons homogènes sont admissibles. Z3 vérifie deux invariants de progression et de taille de la copie, trois cas atteints. Ruff, mypy strict du module et actionlint réussis. Essai réel MTP1 Qwen4, deux processus isolés avec projection préparée par Rust, les 16 jetons et le texte sont identiques et la source est inchangée. Cet essai unique valide le parcours, sans conclusion de vitesse.

## N57 — Signal de préremplissage dans les flux HTTP

Sur `ea365b2`, deux tests rouges sur la progression du bridge. Blood renouvelait le délai interne sans émettre les signaux SSE de la référence Rust. Sur réception de `generation_status` de la requête active, le flux OpenAI émet un commentaire et le flux Anthropic un événement `ping`. Ollama et les réponses non streamées sont inchangés. Le détail de progression reste interne. Le lecteur du banc accepte les commentaires SSE et conserve les contrôles de contenu, de terminaison et de secret.

Tests serveur 98/98 avec `--guard` et cache des verdicts désactivé après actualisation du store, cas ciblés ASan, sept tests Python, Ruff et contrat HTTP en boucle locale sur serveur release et enfant synthétique. Un commentaire ou ping et une seule fin de flux, sans remontée du champ sentinelle. 36 requêtes, 18 paires identiques, aucune erreur inattendue. Contrôle borné CrossHair du lecteur sur les 16 combinaisons prévues. Ce signal dépend des événements du moteur et ne garantit aucun intervalle fixe.

## N58 — Réponses visibles sans prise en charge du raisonnement

Sur `69d9be4`, le serveur pouvait prendre une réponse entière pour un raisonnement implicite alors que le moteur annonçait `reasoning_effort_supported=false`. Avec la demande Anthropic d’omettre le raisonnement, le texte visible disparaissait. L’inférence d’un bloc ouvert tient désormais compte de la capacité déclarée. Les phases et balises explicites restent reconnues, ainsi que l’ancien protocole qui n’annonce pas ce champ. Le parcours de test HTTP Metal utilise un profil temporaire.

Cas rouge corrigé, huit parcours JSON et stream sur quatre routes et deux témoins. 99/99 tests serveur avec garde, cas ciblés ASan et UBSan, sept tests Python et Ruff. En boucle locale, le serveur release reçoit 36 requêtes sur pont synthétique avec 18 paires identiques et zéro incident. Sur LFM3 5 bpw réel, la réponse à la question sur la capitale du Portugal contient « Lisbonne » et reste visible avec OpenAI `high` et Anthropic `adaptive` + `omitted`. Vérification du flux standard et de la fermeture du serveur.

## N59 — Compter le code natif en conservant le périmètre

Sur `5478527`, ajout d’un [inventaire reproductible](REPRODUCE.md#inventaire-des-sources) de deux instantanés Git. Le compteur sépare notamment les tests et les corps de shaders embarqués. Il reconnaît les deux implantations du moteur. Les dossiers de tests sous `tools/build` et `tools/inference/models` sont parcourus, contrairement aux dossiers de compilation et de checkpoints.

Entre `96c2730` et `0ba125d`, les 355 fichiers natifs retenus et les nombres de lignes de toutes les catégories restent identiques. 110 069 lignes physiques maintenues dans les deux cas. À `5478527`, 110 081 lignes dont 93 099 Blood, 15 207 Metal et 1 775 Objective-C. Le dépôt Rust complet `bc0dff5b` donne 264 358 lignes maintenues selon les catégories décrites, avec des périmètres applicatifs différents. Ces nombres ne prouvent pas la parité fonctionnelle.

Sept tests dont partition exhaustive des 1 365 entrées de zéro à cinq octets sur un alphabet de quatre symboles. CrossHair confirme la partition des littéraux sur douze combinaisons et le classement des chemins sur douze autres. Un second comptage vérifie octets et lignes sur les deux révisions et un export partiel. Le premier lancement de ce contrôle manquait le rapport de l’export, généré avant reprise. Ruff, formatage, mypy strict, actionlint, tests ajoutés à la CI.

## N60 — Vérification spéculative Qwen4 en lots de quatre

**Retenu.** Le vérificateur consomme le jeton d’ancrage et jusqu’à trois propositions. Il réservait seize accumulateurs par voie sur les projections de ce lot. Le nouveau chemin en réserve quatre, vérifie la largeur avant encodage et conserve l’ordre de chaque produit, somme et réduction SIMD. Il charge quatre pipelines utiles, avec les projections denses K5 et la sortie K6. Le routage K2 garde ses noyaux dédiés. Les autres modèles, le préremplissage et le chemin autorégressif conservent leurs tailles de lot.

**Sélection des variantes.** Sur `7a8c3e8`, Qwen4 MTP3 en trois paires, 64 sorties. [Limiter le changement à la sortie](data/qwen4/qbt-head-47.jsonl) apporte 5,51 % sur le texte. [Inclure les projections denses](data/qwen4/qbt-full-47.jsonl) donne 23,08 %. [Limiter l’indexeur du brouillon à la fin utile du cache](data/qwen4/qtail-47.jsonl) à capacité 4 096 change le débit de −0,39 % à +0,25 %, variante écartée. La version large à neuf pipelines apporte [31,20 % en MTP1 Qwen4](data/qwen4/qbt-confirm-q4.jsonl) et [25,92 % en MTP3 Cyber-Frost](data/qwen4/qbt-confirm-cyb.jsonl) sur le texte à 128 sorties. Le chargement sur Qwen4 s’allongeait de 13,06 %, puis de [6,88 % en inversant l’ordre](data/qwen4/qbt-reversed-ctrl-1.jsonl). Un [contrôle AR interrompu](data/qwen4/qbt-ar-ctrl.jsonl) car la machine était occupée reste exclu. [Reprise AR](data/qwen4/qbt-reversed-ctrl-0.jsonl), +0,13 % au chargement. Ces séries comprennent des fluctuations de pression mémoire. Elles ont motivé la réduction du nombre de pipelines. [Contrôle de copie de la projection](data/qwen4/qbt-seeded-smoke.jsonl) en profils jetables avant confirmation.

**Confirmation à quatre pipelines.** Base `ea365b2`, deux moteurs release dans des bundles signés identiques hors moteur, secteur, contexte 2 048, glouton, graine 42, pas de réutilisation du prompt. Projection initiale reconstruite par Rust pour chaque checkpoint puis copiée dans un profil vierge par processus. Cinq paires alternées par cas, 20/20 signatures de jetons, texte, flux et arrêt identiques. Les valeurs sont des médianes par bras. Le pourcentage indique la médiane des variations par paire, qui peut différer du rapport des médianes.

| Modèle | Entrée / sortie | Décodage utile avant → après, jetons/s | Variation | Durée de requête avant → après, s |
|---|---:|---:|---:|---:|
| [Qwen4 MTP1](data/qwen4/qbt-slim-56-q4.jsonl) | 523 / 128 | 28,02 → 37,21 | +32,13 % | 6,462 → 5,326 |
| Qwen4 MTP1 | 43 / 128 | 34,87 → 45,32 | +28,19 % | 3,866 → 3,017 |
| [Cyber-Frost MTP3](data/qwen4/qbt-slim-56-cyb.jsonl) | 523 / 128 | 26,42 → 32,75 | +27,44 % | 6,696 → 5,770 |
| Cyber-Frost MTP3 | 43 / 128 | 42,33 → 50,53 | +16,33 % | 3,214 → 2,726 |

Sur le texte, le chargement varie de +0,49 % et +1,66 %, le premier texte de +1,11 % et +0,08 %. Le pic physique par processus reste voisin de 11 890 Mio. Pression maximale de niveau 2, hausse maximale de swap sur une passe de 563 Mio. Aucune conclusion de gain sur le chargement, le premier texte ou le préremplissage. Comparaison entre versions Blood à même profondeur.

**Contrôles.** `blood check`, 284/284 en release et avec garde. Le lint global signale les mêmes 288 avertissements qu’avant, aucun nouveau diagnostic. Test Metal spécifique en release, ASan et UBSan sur les sorties K5 et K6 avant et après rotation, un à quatre jetons, refus du cinquième et contrôle des limites de zone. CBMC sur l’indexation et les masques de voies, 96/96 propriétés, 4/4 cibles, 2 621 440 cas ASan et UBSan. Les équivalences flottantes ont été testées sur M5. Les 248 320 scores et l’état validé après rejet, acceptation puis continuation correspondent au calcul séquentiel, y compris au-delà du seuil de l’indexeur sur Qwen4. [Six références AR et 18 essais MTP](data/qwen4/qbt-acceleration.txt) gloutons ou échantillonnés à 0,6 avec le profil vierge, jetons et texte identiques, réutilisation 0, 13, 0, 0, 0 sur les deux modèles.

## N61 — Libération des ressources de la tête Qwen4

**Reproduction sur fa51ad5.** `python3 -B tools/proofs/qwen_mtp/verify_ownership.py` substitue l’interface Metal et la découverte du cache dans une copie jetable. Les chemins de construction, d’échec, de nouvelle tentative et de fermeture restent ceux du moteur. Les trois tests échouaient. Sur la banque rapide, une panne à l’opération 5 laissait un tampon actif. Après une ouverture réussie puis une fermeture de la tête, 14 ressources restaient vivantes pour 8 appartenant à la banque. Une lecture interrompue en cours de chargement d’un expert laissait également des allocations.

**Décision.** Fermer les six pipelines de la tête et libérer le marqueur, les poids, les tampons d’activation, les instantanés et les experts partiellement créés si leur construction échoue. La tête compacte est facultative. Une panne de sa seule découverte laisse le chemin complet disponible. À paramètres constants, 635 injections avec tête compacte simulée et 629 sans, dont les 18 opérations du premier expert, aucun double abandon, aucune utilisation périmée détectée, retour au nombre attendu après chaque panne. Trois tests réussis dans les deux configurations avec Blood 0.0.22 en release, ASan, UBSan et garde, puis en release avec 0.0.23. CI sans GPU. Clang analyse le substitut C sans alerte. Le premier essai CBMC à 262 144 entrées a été interrompu pendant la conversion pour limiter la mémoire. Avec quatre cases, deux créations et au plus une panne, 33/33 propriétés sur le comptage et la détection d’une double fermeture. Cette vérification bornée concerne le substitut.

**Intégration.** 284/284 en développement et en release avec 0.0.22, 284/284 en release avec 0.0.23. Lint 0.0.22 inchangé à 288 avertissements, aucun nouveau. Sur Qwen4 réel, les logits et l’état validé après spéculation restent identiques au chemin séquentiel avec le cache compact dans un profil temporaire. Pas d’estimation de mémoire physique à partir d’un nombre de handles.

## N62 — Migration du moteur, de Desktop, du serveur et de la CI vers Blood 0.0.23

**Départ.** 6a7086d. Installation locale avec `blood toolchain install 0.0.23`, version `#d1b78d0b`, archive Apple Silicon vérifiée en CI par SHA-256 `f211878a859e2c230a952092a10b07979783afc18d68ab321f4ea927c3e34355`. Les quatre workspaces, y compris le moteur généré et le décodeur de référence, choisissent cette version. Les autres projets gardent leur réglage. [Notes de version](https://github.com/anomalyco/blood/releases/tag/v0.0.23). Les dépendances Blood verrouillées par Desktop et le serveur pointaient sur le tag 0.0.22, refusé par `pkg fetch`. Après `pkg update`, 10 et 5 dépendances vérifiées avec `pkg fetch --frozen` dont les composants Blood sur f3fc22cb0bea. Le paquet Markdown reste inchangé.

**Régressions reproduites.** Desktop passait 443/444 avec garde. Après ⌘K, quinze flèches bas laissaient la sélection à zéro au lieu de neuf, aussi en release. Le champ macOS reçoit désormais les flèches en priorité. La palette et la barre latérale enregistrent les raccourcis sur leur champ actif. Le test vérifie un seul déplacement, Maj + ↓, les deux limites, Entrée, le défilement et la conservation du brouillon. Le test de mise à jour copiait un dossier `.blood/pkgs` absent sur un checkout neuf. Deux applications jetables compilées sans ce dossier avec les dépendances en cache ont réussi installation, changement du moteur et restauration via LaunchServices. L’écran « Ce Mac » et le diagnostic distinguent la version produit 0.1.0 du compilateur.

**Vérifications.** `blood check`, `blood test --frozen` en développement, avec garde et en release, 445/445 Desktop et 99/99 serveur. Après ajout de la scène de contrôle, le premier essai figé a correctement refusé un état non enregistré. `blood load .`, contrôle figé, test de capture ciblé et 445/445 en release. Lint Desktop inchangé face à la version initiale sur 0.0.23, 1 639 avertissements. Serveur sans avertissement. `make test test-lfm3` réussit les 16 comparaisons du décodeur à 10⁻⁴ et 284/284 tests moteur. Les trois tests N61 passent avec projection facultative activée et désactivée. Actionlint, Ruff E9/F, mypy et 116 tests Python. Construction, signature locale et audit des trois exécutables. Registre, arrêt du serveur, conversion depuis les deux points d’entrée, 36 requêtes HTTP locales et 18 paires concordantes sans erreur. Rendu Metal de `quick-find` en 820 et 980 points et de `lab-hardware` en 820 et 1440. Parcours Agent de l’application avec LFM3 5 bpw réel, un test exécuté et réussi en profil jetable. Les mesures de performance précédentes restent attribuées à 0.0.22.

## N63 — Amorçage Blood sans cache existant

**Reproduction.** Les deux tâches du [premier passage de CI 0.0.23](https://github.com/0xZKnw/trellis-blood/actions/runs/51951764223) échouent à la récupération de `html`. Le moteur avait déjà passé 284/284. Avec un répertoire `BLOOD_CACHE_DIR` neuf et les sources d9185fd, le chargement figé refuse bien le reçu de provenance absent. Le cache local préparé par `pkg update` lors de N62 avait masqué cette erreur.

**Choix et contrôle.** Lancer `blood pkg fetch` à partir des verrous suivis, puis exiger `git diff --exit-code` sur ces verrous. Le serveur et Desktop dans une extraction neuve valident 5 et 10 dépendances respectivement, sans altérer un seul octet de leurs verrous. `blood pkg fetch --offline --frozen` puis `blood check` réussissent dans les deux copies. Actionlint réussi.

**Vérification réelle de N62.** Exécutable signé de d9185fd sur M5. [18 générations séquentielles et 90 essais accélérés](data/reference/acceleration-0.0.23.txt) via `tools/inference/check_acceleration.py`. Les 64 essais DFlash2 LFM3 5 et 8 bpw, 18 MTP Qwen4 et Cyber-Frost et 8 MTP Nano turboderp et WynnD QAD correspondent à leur référence en jetons, texte et arrêt. Cache LFM3 et Qwen4 sur les cinq sondes, 0, 13, 0, 0, 0. Contrôle fonctionnel avec le nouveau compilateur, sans conclusion de vitesse.

## N64 — Remettre les contrôles Metal de Muse en phase avec le moteur

**Reproduction.** `python3 -B tools/inference/models/check_moe_kernels.py` sur M5, 4/6 réussis, deux erreurs de compilation de la bibliothèque Muse. Reproduit avec Blood 0.0.22 sur fa51ad5 et 0.0.23 sur d9185fd. Les tests autonomes compilaient le texte du shader sans la constante de taille de l’anneau et utilisaient encore un tampon KV FP32. Le moteur appelle déjà `muse_library` et stocke les clés et valeurs en FP16.

**Correction.** Utiliser le constructeur réel et des données FP16, avec un marqueur futur fini à 65 504. Conserver les seuils de 10⁻⁵ sur les requêtes et la sortie FP32. Comparer les bits des clés après arrondissement FP16 et les 256 valeurs recopiées. 6/6 tests Metal réussis sous 0.0.23, notamment sur deux rangées voisines de la limite 2 048, en mode global et glissant, avec et sans RoPE. Aucune modification du calcul de production.

## N65 — Éviter les bases Blood orphelines des builds jetables

**Constat.** Depuis la migration, chaque dossier temporaire unique crée par défaut un magasin séparé sous `~/.cache/blood/v1/ws`. Le dossier local avait atteint 3 Gio pour 16 entrées, dont des workspaces persistants légitimes. Aucun cache utilisateur existant n’a été vidé. Un premier essai de `BLOOD_DB` interne au dépôt a été refusé par le compilateur. Un magasin externe a consommé 78 Mio pour le seul contrôle du décodeur.

**Décision.** Le build, le profileur, la vérification de propriété et les deux tests matériels externes partagent une fonction de préparation temporaire. La variable `BLOOD_DB` du processus enfant pointe vers une base sœur des sources, supprimée avec elles. Les paquets et objets réutilisables restent dans le cache partagé. Les tests de cycle de vie couvrent succès, exception, interruption, échec du staging et préservation de l’environnement appelant. 8/8 tests de build, 4/4 du profileur, Ruff et mypy sur les utilitaires concernés.

**Contrôle.** Cache de compilation initialement vide. `build_lfm3.py --test` (284/284), build release, build instrumenté et les deux variantes de propriété N61 ont laissé 42 Mio d’objets et de métadonnées réutilisables, aucune base `f36` et aucun workspace temporaire restant. Le test LFM3 réel `check_position.py` passe 285/285, dont 32 scores gloutons, dernière position légale avec historique KV synthétique à zéro et refus de la suivante. Vérification des six tests matériels de N64 réussie. Le premier contrôle de nettoyage incluait le répertoire vide de publication du compilateur et comparait un compteur avec espaces à une chaîne, corrigé pour inspecter les bases et les workspaces eux-mêmes.

## N66 — Raccourcis macOS et fermeture des panneaux

**Écart antérieur.** En vérifiant d9185fd sous 0.0.23, les évènements d’AppKit pour ⌘⇧J, O, I et G ne déclenchaient pas l’action. Les versions 0.0.22 et 0.0.23 de la coque native fournissent le caractère minuscule et le modificateur Maj séparément. Deux régressions reproduites sur le chemin `Scene.input_with`. Une fois les touches reconnues, un panneau modal pouvait encore bloquer son propre raccourci de fermeture et Échap.

**Correction.** Raccourcis des pièces jointes, des données, de l’activité et des images corrigés. Le lanceur, la recherche, les pièces jointes et l’activité gèrent localement Échap et une deuxième frappe du même raccourci. Affichage reçoit aussi Échap. Les raccourcis de la fenêtre derrière le panneau restent neutralisés.

**Vérification.** Deux tests rouges avant le correctif. 22/22 tests de raccourcis, recherche et conversation avec garde, 7/7 raccourcis et recherche en release. Évènements macOS synthétiques sur l’arbre de vues, largeurs de 820 et 1 140 points, champ sélectionné et brouillon conservé. Typage figé et aucun nouveau diagnostic du lint. Ce contrôle ne simule pas un clavier physique.

## N67 — Terminer l’état du Studio lors de l’arrêt d’une conversion

**Reproduction.** Sur 2b969bb, demander l’arrêt ou fermer la fenêtre laissait le fichier de suivi à `running`. Même erreur reproduite séparément quand le processus quitte sans résultat. La tâche d’export n’était plus active et une conversion ultérieure utilisait un nouveau dossier.

**Correction.** Le Studio récupère une annonce de tâche déjà en attente, ferme le processus et attend sa sortie avant de marquer `interrupted` son seul enregistrement encore actif. Contrôles sur le dossier canonique, la destination et le statut. Aucune inscription des fichiers partiels, aucune modification des exports terminés, en erreur ou d’une autre tâche. L’écriture atomique reste de meilleur effort si le stockage est indisponible.

**Vérification.** Typage figé 0.0.23 puis `blood test app/quantize/quantize_tests.blood --frozen` en ASan, UBSan, guard et release. Sept tests au compteur dont six actifs ici, le septième requiert un export BF16 explicite. Processus enfant réel de test et vérification `waitpid` après arrêt et fermeture. Évènement en attente, fin sans résultat, erreur explicite, état déjà final, chemin divergent, liens, sonde et publication simulée couverts sur dossier jetable.

## N68 — Qualifier les vingt bibliothèques sur Blood 0.0.23

**Écart.** Une commande lancée dans un dépôt voisin sans workspace choisissait encore la toolchain par défaut (ici 0.0.22). L’exemple HTTP de `blood-llm-api` à 42c35aa conserve un verrou 0.0.19. Les tests de la copie vendue par le serveur ne couvrent pas ces deux différences.

**Correction.** `make verify-libs` emploie la version définie par le build moteur sauf surcharge explicite de l’environnement. Un workspace jetable et une base externe distincte par bibliothèque, récupération des dépendances verrouillées et verdicts non mis en cache. Seulement pour l’empreinte exacte de l’ancien verrou de l’exemple, la copie temporaire utilise le verrou du serveur, identique à la mise à jour vérifiée hors ligne. Les autres versions restent telles quelles. Contrôle du résultat JSON, des compteurs positifs d’exécution, des refus et du mode release.

**Résultat.** `env -u BLOOD -u BLOOD_TOOLCHAIN -u BLOOD_NO_VERDICT_CACHE make verify-libs` sur M5, 20/20 paquets, 366 tests réussis, zéro échec. Les neuf verrous d’origine ont gardé leur SHA-256. Les trois nouveaux tests Python couvrent l’isolation, l’échec du fetch et les variantes de rapports invalides. 11/11 outils de build, Ruff et mypy sur le vérificateur et ses tests. Les quatre CI suivant la correction de récupération N63 sont vertes, dont [2b969bb](https://github.com/0xZKnw/trellis-blood/actions/runs/51952965367).

## N69 — Champs de rapport et réouverture d’un export EXL3

**Écart.** Un export Blood sur a383b27 ne fournissait pas les clés `schema`, `exclude` et `plain_tensors` de `convert_model.rs` à bc0dff5b. Le décompte est celui des tenseurs sources conservés en clair, y compris les matrices explicitement exclues. Les modules comprimés restent comptés une fois, quel que soit le nombre de tenseurs de stockage du format.

**Vérification.** La fixture initialement rouge écrit et rouvre une projection et deux tenseurs FP16. Elle relit le format, la taille et la liste des modules, recharge le tokenizer BPE et la configuration à tête liée, conserve le gabarit et vérifie l’absence d’un fichier local non requis et de chemins privés. `blood check lfm3` puis 10/10 tests convertisseur et plan en ASan, UBSan et release sous 0.0.23. Fixture de format et d’intégration, sans nouvelle mesure de qualité sur un modèle complet.

## N70 — Inspection native et exclusions du Studio

**Écart avec bc0dff5b.** Le contrat Source typé demande aussi `inference_supported` et `reason` après un succès. L’inventaire attend les 154 matrices de la source LFM3 dense dont 11 petites portes et la table de plongement, et les 142 matrices compressibles à part. Les préfixes sans correspondance étaient ignorés. L’inspection du fichier direct, de sources déjà quantifiées, avec experts, ou à plusieurs fichiers de poids était incohérente.

**Correction.** Le worker vérifie la source et son empreinte avant de chercher les exclusions sur les modules réels. Correspondance exacte ou au point, tous les préfixes doivent correspondre et au moins une projection doit rester. La saisie accepte les virgules et les séparateurs de lignes. La sonde locale accepte le chemin absolu du fichier ou du dossier. Les métadonnées locales et Hub distinguent disponibilité du moteur et possibilité de conversion. Périmètre conservé, LFM3-1.7B dense BF16 à tête liée et fichier unique.

**Résultat sur 6efe96c + correctif.** 10/10 tests moteur ciblés ASan et UBSan, 12/12 Studio et Hub ASan et release dont le cas BF16 complet sous condition. Matrice 24 × 24 couches, 128 préfixes avec doublons et refus à 129. Ruff et mypy. `python3 -B tools/cli/test_quantize_cli.py "$bin/lfm3_blood" "$bin/trellis"` réussit sur les deux binaires signés 0.0.23 après audit du bundle. Fixture creuse de forme réelle, 1 728 801 536 paramètres, refus des entrées invalides avant allocation GPU. Aucun poids téléchargé ni envoi au Hub.

## N71 — Partager les lectures de l’attention image entre quatre requêtes

**Profil.** Le premier profil N21 sous 0.0.22 attribuait 62,76 % du cumul des compteurs DiT à l’attention. Deux relevés initiaux ont refusé un nombre incomplet de compteurs au démarrage texte. Le nouveau [profileur](../../../../tools/inference/profile_qimg.py) isole exactement 32 commandes de 29 dispatchs, avec attente et toutes les passes attendues. Il écarte explicitement les 1 549 autres dispatchs. Trois tests sur processus jetable dont commandes incomplètes, Python 3.9 et 3.12, Ruff et mypy.

**Changement.** Qwen-Image 2.1 Turbo 4 bits. Chaque groupe SIMD traite quatre requêtes adjacentes, avec un état softmax distinct. Il relit les mêmes clés et valeurs du texte FP16 puis de l’image FP32 dans l’ordre d’origine. Aucun changement de précision, de VAE, de scheduler ou de nombre d’étapes. Les lectures terminales sont bornées et seule une ligne présente déclenche l’écriture.

**Exactitude.** `TB_QIMG_METAL=1 blood test lfm3 -k 'qimg: image attention'` sur M5, release, ASan et UBSan. Comparaison bit à bit avec le shader antérieur, dix formes, de une à 1 024 requêtes, jusqu’à 32 têtes × 128 composantes et 257 jetons texte, sentinelles intactes. 15 formes CPU sous sanitizers. `sh tools/proofs/verify_qimg_attention.sh` avec CBMC 6.11.0, 98 propriétés sans échec, cinq témoins, mutation d’une garde détectée. Adresses et unicité d’écriture pour 1 à 16 384 lignes image et 32 têtes. Cette preuve bornée ne modélise pas les flottants Metal. Suite release 286/286 au compteur, les vérifications matérielles sont activées séparément.

**Mesure réelle.** M5 sur secteur, deux applications signées, Blood 0.0.23, référence d9185fd et calcul 2f054c2 avec cette seule modification du moteur. `bench_media_generation.py image` avec le même modèle, auxiliaire, prompt, seed 42, 512 × 512 et huit étapes. [Pilote, annulation et reprise](data/media/img-attn-pilot.jsonl) puis [cinq paires AB/BA](data/media/img-attn-five.jsonl). Les 18 PNG terminés sont identiques octet pour octet. Annulation par sortie du processus en 38 et 73 ms, aucune sortie partielle. Médiane totale 42,075 → 27,724 s (−34,11 %, médiane des écarts appariés −34,71 %). p95 empirique sur cinq lancements 43,622 → 29,156 s. Premier lancement 42,075 → 29,156 s, quatre relances à 42,196 → 27,676 s. Étapes 2 à 8, médiane des médianes par processus 4,394 → 2,527 s. Pic physique médian 3 978,61 → 3 978,58 Mio. Pression nominale. Le segment VAE et PNG augmente de 4,658 à 5,017 s et les lectures physiques médianes de 6 325 à 7 070 Mio sur ces cinq paires, sans attribution causale.

**Contrôle après changement.** `bench_metal.py build` puis `profile_qimg.py --model … --aux … --variant diag … --output …`, [avant](data/media/img-attn-before.jsonl) et [après](data/media/img-attn-after.jsonl). Sur la première étape, temps GPU des blocs 4 532 → 2 530 ms et compteurs d’attention 2 958 → 762 ms. Les projections EXL3 deviennent le premier poste à 1 296 ms. Le cumul de compteurs détaillés peut dépasser le temps GPU. Gain retenu pour le chemin natif Blood. Aucune comparaison de débit au runtime image Rust dans cet essai.

## N72 — Refuser un export Studio tronqué lors de son inscription

**Reproduction.** Sur le bundle signé de N70, `register` a accepté un fichier réduit à trois octets alors que le rapport en annonçait sept. Le catalogue et le registre vérifiaient seulement la présence d’un fichier non vide. Les deux convertisseurs indiquent la taille complète du fichier, en-tête inclus.

**Correction et limites.** Le contrôle commun à la CLI et au bureau vérifie la taille déclarée des exports LFM3 EXL3 monofichiers identifiés, Trellis Blood actuel et antérieur au champ de schéma, ou `mlxl3 convert-model` schéma 1. Les autres producteurs et l’index Hugging Face peuvent compter uniquement les données des tenseurs et ne servent pas à cette comparaison. Ce contrôle ne détecte pas une altération de même longueur.

**Essais.** Test de processus rouge avant correctif. Après assemblage 0.0.23 signé et audité, `tools/cli/test_parity_cli.py` et `tools/cli/test_quantize_cli.py` passent pour les deux exécutables. Données de test temporaires, registre inchangé après refus, inscription réussie après restauration. 16/16 au compteur Studio, Hub et registre en ASan puis UBSan, dont l’export BF16 complet conditionnel. Six tailles ou types × trois producteurs, cas antérieur sans schéma, troncature et index de taille différente. Ruff et mypy sur le test CLI.

## N73 — Échap dans Données pendant une génération

**Défaut reproduit sur 2b969bb, origine non datée.** Échap agissait sur l’inspecteur, la recherche ou la génération de la conversation alors que Données était au premier plan. Deux échecs de parcours avant correction. Le raccourci ferme maintenant Données et retrouve la discussion sans modifier les autres états.

**Vérification après intégration.** `blood check --frozen` et 38/38 tests de raccourcis, stockage, branches et cycle de vie en guard puis release, avec profil et base temporaires, 0.0.23. Évènements de fenêtre synthétiques et transport vers un vrai sous-processus de test. L’identifiant du processus reste le même et le tour partiel continue. Le lint ciblé est inchangé par rapport à la base, qui présente déjà des avertissements.

## N74 — Restaurer les médias du bon brouillon

**Défaut reproduit sur 2b969bb, origine non datée.** Lorsqu’une conversation interrompue devenait active au démarrage, le texte provenait de cette conversation mais les images et le mode Plan avaient été lus avant la sélection. Le test recevait l’image de l’accueil. Le chargement des médias a été déplacé après la récupération de la tâche active.

**Vérification.** Régression rouge sur le code précédent, 38/38 tests du même ensemble que N73 sous 0.0.23 en guard et release. Sonde complémentaire sur 48 combinaisons de sélection, interruption, reprise, images et Plan dans une copie jetable. Le format du stockage reste inchangé.

## N75 — Qualifier les embeddings français et anglais face à Trellis

**Motif.** Sur les lots courts de N12, le minimum de similarité à Rust était inférieur à 0,99999. Le [banc bilingue](../../../../tools/inference/bilingual.py) utilise 16 sujets synthétiques, 96 textes distincts intégrés selon deux organisations de lots, requêtes et documents dans les deux langues, longueurs courtes et longues, et 256 classements. Critères inchangés, mêmes comptes de jetons, cosinus ≥ 0,99999 pour chaque vecteur, aucune modification du premier résultat et du rang de la cible. Les ex æquo pénalisent le rang. Les mesures de ce banc concernent la qualité.

**Résultat.** [Deux variantes FP16 sous 0.0.22](data/embeddings/bilingual-1.jsonl) et [ancien moteur et candidat recompilés en 0.0.23](data/embeddings/bilingual-23.jsonl). Exécuter `python3 tools/inference/bilingual.py --model "$EMBED" --variant rust "$RUST" --variant fullk "$CANDIDATE" --variant prior "$BASE" --lock "$LOCK" --output "$OUT"`. Cette dernière invocation retourne intentionnellement une erreur pour le moteur de départ d9185fd, minimum 0,999989255. Le candidat CLS FP16 à dimension K dynamique atteint 0,999993827 au minimum contre 0,999996251 pour FP16 K32. Les 256 premiers résultats et rangs de la cible coïncident, 252 réponses correctes pour tous les moteurs. Les quatre erreurs communes subsistent.

**Vérification.** Deux incompatibilités du prototype corrigées dans la fixture de processus et la boucle de lots pour Python 3.9 (encodage de la table et argument de `zip`). Neuf tests sur 3.9 et 3.12, y compris inversion à cosinus élevé, nombre de jetons divergent et réponse mal associée. Ruff et mypy. CrossHair confirme les trois contrats de la fonction de décision. Les deux contrats du rang restent non confirmés. Contrôle exhaustif des scores dans {−1, 0, 1} jusqu’à six documents et des effectifs relatifs pour chaque position jusqu’à seize.

## N76 — Projections FP16 et dimension K dynamique pour les embeddings CLS

**Base numérique.** Le checkpoint LFM2.5 350M f35ae2c9 reste BF16 sur disque. Le chemin CLS de `Lfm2BidirectionalModel` prépare les projections privées en FP16 au chargement comme la référence de calcul Rust. Accumulation MPP FP32, arrondis distincts pour la projection puis l’addition résiduelle. Les chemins mean et détection par `auto_map` seul restent BF16. Un tampon de commandes de conversion à l’ouverture. Aucun commutateur de qualité ajouté.

**Essais sous 0.0.22.** Sur la base ea365b2, [FP16 sans MPP](data/embeddings/emb-f16-diagnose.jsonl) dépasse le seuil (minimum 0,999998304) mais coûte 781 ms pour huit textes longs, confirmé sur [trois paires](data/embeddings/e16-confirm-v1.jsonl). [MPP par tranches de 32](data/embeddings/emb-f16-mpp-diagnose.jsonl) atteint 436 ms et 0,999998195. Le [profil K32](data/embeddings/emb-f16m-profile.jsonl) attribue 235 ms sur 309 ms GPU aux produits matriciels du lot long de quatre. [K dynamique](data/embeddings/emb-f16-k-diagnose.jsonl) ramène le lot de huit à 283 ms avec un cosinus minimum de 0,999997922. **La sonde d’identité stricte à K32 échoue** sur 508 des 309 472 valeurs, maximum absolu 0,03125 à K=4 608. Les arrondis internes diffèrent. Aucune revendication d’identité flottante à K32 ou à Rust.

**Qualification face à Rust.** 0.0.23, base moteur 4fe10e7, applications signées, M5 sur secteur, `tools/inference/bench_media.py embed --context-length 512 --pad 20 --pairs 5 --repeat 1`. [Cinq paires Rust puis Blood en ordre alterné](data/embeddings/e23-rust-5.jsonl), 130 mesures valides, minimum 0,999997922, comptes de jetons et classements identiques, même empreinte sur les répétitions d’une même forme. [Bilingue contre Rust](data/embeddings/bilingual-full23.jsonl) 192/192 vecteurs au-dessus de 0,99999 et 256/256 décisions identiques. Les temps chauds médians Rust → Blood sont de 6,90 → 8,08 ms, 28,62 → 11,04 ms et 54,29 → 13,99 ms en court (1/4/8). En long, Rust conserve l’avantage à 18,84 → 36,83 ms, 81,82 → 150,35 ms et 145,93 → 260,04 ms. Pic du processus 2 243 → 1 069 Mio dans cette série.

**Changement par rapport au BF16 d’origine.** Une première série interrompue à la détection d’un compilateur (121 lignes) a été écartée. [Cinq paires complètes de diagnostic](data/embeddings/e23-blood-stable.jsonl) contre d9185fd, mêmes options avec `--cancel --diagnose`. La comparaison directe avec l’ancien BF16 retourne une divergence attendue de 0,999988853 sur les lots courts de quatre et huit. L’ancien BF16 échoue lui-même contre Rust dans N12 et N75. Nous conservons le seuil contre la référence Rust. Temps chaud sur les mêmes entrées et effectifs 1/4/8, court 10,00 → 9,67 ms, 15,84 → 11,87 ms, 24,81 → 15,35 ms. Long 62,61 → 38,19 ms, 266,71 → 151,32 ms et 471,67 → 264,04 ms. Chargement médian 145 → 172 ms, coût de démarrage à surveiller. Pic 950 → 949 Mio. Annulation 4,17 → 5,24 ms puis reprise valide. [Profil détaillé](data/embeddings/emb-fullk-profile.jsonl) à sorties vérifiées, 96,56 ms de GEMM et 39,03 ms d’attention pour quatre textes longs, 148,8 ms GPU.

**Décision et contrôles.** Retenu pour la qualité mesurée contre Trellis et la latence des lots. `TB_EMBED_METAL=1` 8/8 en release, ASan et UBSan, dont les tests de l’ancien chemin BF16 et des arrondis aux bords des tuiles FP16. 288/288 au compteur release global avec tests matériels conditionnels. ShellCheck et CBMC 6.11.0 sur `tools/proofs/verify_embed_gemm.sh`, 63 propriétés, sept témoins et mutation détectée. M de 1 à 2 048, N et K de 1 à 4 608, conversion jusque 750 millions de poids. Bornes d’accès et correspondance des indices, arithmétique MPP vérifiée par essais sur matériel.

## N77 — Quatre variantes LFM3 exactes sans gain reproductible

**Point de départ.** Les profils N03 attribuent aux projections fusionnées 46 à 54 % du temps détaillé du décodage et à la projection MPP r4s1 environ 72 à 73 % du préremplissage. M5 sur secteur, deux applications signées, chauffe séparée, même poids, même corpus et séquences identiques à chaque paire. Variations médianes des rapports appariés. Aucune des variantes ci-dessous ne fait partie du moteur livré.

**Préremplissage MPP.** Sur ea365b2, Blood 0.0.22, trois paires en 5 bpw à 512, 4 096 et 8 192 jetons, sortie de 12 pour isoler l’ingestion. [Pas de ligne de 32 à 40](data/lfm3/lprep-pitch-5.jsonl) pour réduire les conflits de banque supposés, 2 048 → 2 560 octets partagés. Débit +2,90 %, +6,67 %, +0,31 %. [Confirmation 0.0.23 en cinq paires](data/lfm3/lprep-confirm23-5.jsonl), base d9185fd et même calcul sur 4fe10e7. À 4 096 et 8 192 le gain tombe à +0,08 % et +0,40 %. [Décomposition des décalages 64 bits en mots 32 bits](data/lfm3/lprep-words-5.jsonl) sous 0.0.22, cinq opérations 64 bits supprimées dans AIR mais +0,71 %, +0,85 %, +0,70 %. La première paire des mots a aussi subi environ neuf secondes de concurrence CPU avant arrêt du contrôle CBMC. Chaque variante passe le différentiel Metal sur les 80 formes, gardes incluses. Contrôles CPU ASan et UBSan de 960 000 fenêtres et 291 840 adresses, Z3 sur les mots de poids, six mutations détectées. Variantes écartées.

**Lecture SIMD en décodage.** `bench_pairs.py`, base d9185fd, variante sur 2f054c2, 0.0.23. Échange d’un mot de poids redondant par shuffle au sein du groupe. Seules quatre fonctions sur 133 changent dans AIR. Z3 sur les 32 voies de cinq largeurs et quatre mutations, ASan/UBSan sur 248 320 fenêtres et 1 986 560 états. Metal 75 cas, 213 120 sorties FP32 et sentinelles identiques. Trois paires texte 512 → 128, code 516 → 128 et échantillonnage 29 → 128. [5 bpw](data/lfm3/lshar-5-23.jsonl) −0,54 %, +1,34 %, −1,60 % et [8 bpw](data/lfm3/lshar-8-23.jsonl) −1,62 %, +0,16 %, +0,89 % de débit utile. Aucun effet net.

**Rotations W1 et W3.** Même protocole, variante sur 4fe10e7. Réutiliser 8 Kio du tampon d’entrée pour ne pas refaire 45 312 transformations de blocs par jeton, à nombre de lancements inchangé. CBMC sur les adresses et la séparation des lignes, 24 propriétés et neuf témoins. 266 240 emplacements FP16 et leurs lectures sous ASan/UBSan. Différentiel Metal contre le shader initial, 75 paires de projections, 1 152 000 valeurs FP32 et gardes identiques. [5 bpw](data/lfm3/lf-pair-5.jsonl) −3,13 %, −1,10 %, +4,62 %. [8 bpw](data/lfm3/lf-pair-8.jsonl) +6,85 %, +0,18 %, −5,52 %. Variabilité et régressions sur d’autres charges, rejet.

## N78 — Construire et relire le cache de projection Qwen4 en Blood

**Hypothèse.** La lecture seule de la tête courte dans `99c3560` imposait de disposer d'un cache préexistant produit par Rust. Le chemin MTP peut produire directement les mêmes propositions à partir des 79 591 identifiants de Trellis. Conserver les 248 320 lignes de vérification. Source et ordre des lignes issus de `native/data/qwen36_mtp_vocab.txt` de Trellis `bc0dff5b`. Modèles et machine du [plan](PLAN.md), Blood 0.0.23.

**Changement.** Projection native EXL3 K6 vers Q4 affine, 79 616 lignes après alignement. La clé inclut la source, la vérification porte sur les métadonnées, le SHA-256 et la similarité. Publication après relecture, coordination des écrivains, annulation et repli sur la tête complète. Un premier essai ne détectait pas une échelle non finie hors de la sélection. Le contrôle porte désormais sur toute la matrice. Tests de corruption, interruption et collision de producteurs sur profils temporaires.

**Vérifications.** `blood test lfm3 --release` donne 298/298 incluant des tests matériels conditionnels. Sept tests ciblés sous garde. Les deux tests de projection sur chaque checkpoint réel passent, ainsi que le test des logits MTP complets sur chacun. `python3 -B tools/proofs/qwen_mtp/verify_ownership.py` donne 3/3 par mode release, ASan et UBSan. `sh tools/proofs/verify_qwen_projection.sh` sous CBMC 6.11.0 vérifie les bornes d'indexation et couvre 265/265 témoins, dont 256 états d'extraction. Il ne prouve ni les calculs flottants Metal ni les appels système. Le premier comptage de couverture attendait 264 témoins après ajout du dernier contrôle. Attente corrigée à 265.

**Parcours.** Deux processus indépendants par modèle, chacun dans un profil neuf. Pont Rust installé puis Blood `bridge MODEL --context-length 2048`, `set_mtp` de profondeur 1 activé, coupé, activé, coupé. Les deux fichiers de 91 717 896 octets sont identiques à leur référence Rust et la réactivation préserve inode et date de modification. SHA-256 Qwen4 `1c5d37365026b324a286fb20bcc8b91b645a66d6a2b87af7e6508ec9f7fa4c69`, Cyber-Frost `771e48853d4781e8946d75185c8cc411b846fe08626c64e79f0980f64ff3f8a9`. Une préparation froide puis une lecture avec transfert et sonde ont pris 375/187 ms et 345/180 ms respectivement. Ces étapes différentes et uniques ne mesurent aucun gain de génération. Journaux locaux `cache-23{q,c}.log`, `{r,b}cache-{qwen,cyber}-01.log`, `q4p-cbmc.log`. Retenu pour la compatibilité sans installation Rust.

## N79 — Transmettre les réglages au bon moteur

Le cache natif de `9c70c7b` prend le dossier de modèles et deux réglages de tête compacte dans l’environnement. Deux tests de processus échouaient lorsque le filtre des lanceurs les retirait. Correction limitée au pont de texte et au serveur, avec le HOME du profil actif. Vérification des noms proches, jetons privés, clé HTTP et lanceur SVG avec de faux enfants dans deux profils jetables. Blood 0.0.23, `blood check --frozen` puis `blood test app/engine/transport_tests.blood --guard` côté bureau 26/26 et `blood test app/engine/core_tests.blood --guard` côté serveur 24/24. Aucun gain de performance revendiqué.

## N80 — Capacité native de Muse et extension du KV à la demande

**MB-01.** [Plan et référence Rust](../muse-blood.md). Blood `8dd37f7` plafonnait la fenêtre à 32 768. Les 13 couches globales commencent maintenant à 4 096 lignes au plus, soit 52 Mio, puis conservent leurs données par copie Metal avant remplacement couche par couche. Les couches locales gardent les 2 047 dernières lignes et la place du lot en vol. La réserve est contrôlée par rapport au budget Metal, y compris le pic transitoire. Réservation avant tout lot de texte ou de vision. Le chargement accepte 1 048 576 positions. Une entrée qui demanderait trop de mémoire est refusée explicitement.

**Vérifications.** `blood test lfm3 -k Muse --guard`, essais avec `TB_METAL_RECOVERY=1` en release, croissance pour tous les préfixes de 1 à 1 048 576, vérifications de données sentinelles sur le GPU de 4 096 à 65 536, échec de préfixe tronqué et nouvelle tentative. Avec `sh tools/proofs/verify_muse_ring.sh --cbmc`, Clang ASan/UBSan parcourt les écritures à chaque origine, CBMC 6.11.0 vérifie 20 propriétés d’indexation sous les hypothèses du lot et 5/5 témoins, dont la dernière position globale et locale. Ces contrôles ne prouvent pas la disponibilité mémoire.

**Parcours.** Le binaire de test signé ad hoc `6048a47c` chargé avec `--context-length 1048576` a extrait exactement `CEDRE-724` au milieu de 127 fiches de travaux en français. Préremplissage réel 4 561 jetons, 112,37 s, 5 jetons générés, 112,94 s au total, hash `fbf4343d82f7b616` dans `mb-ctx-doc1.log`. Un seul passage de correction avec le format de prompt initial. Il couvre la première extension, sans justifier un gain de vitesse ni une capacité physique d’un million de jetons sur 24 Gio. Le cas sera repris après le changement de format et l’ajout de TensorOps.

## N81 — Préserver les canaux et les outils d’une requête Muse

**Échec reproduit.** Le test du tokenizer réel de Muse rejetait le comportement de la version précédente. Le moteur acceptait une image sans marqueur dans un prompt déjà rendu et ignorait les demandes d’outils incompatibles avec ce format. Au bureau, un delta `thinking` pouvait finir dans la réponse affichée ou dans un résumé. Deux tests de protocole ont reproduit ces cas.

**Correction et vérification.** Validation du prompt fourni, maintien des marqueurs de vision et des outils déjà rendus localement. Pas de seconde boucle MCP sur ce parcours. Les phases `thinking` et `reasoning` alimentent uniquement le champ prévu pour elles. Avec Blood 0.0.23, `TB_MUSE_CHECKPOINT=… blood test lfm3 -k 'muse checkpoint text tokenizer' --release` donne 1/1 sur le modèle de 3 bpw et 12/12 pour le filtre Muse sous garde, protocoles de bureau 17/17 sous garde et ASan. Pas de mesure de performance.

## N82 — Préremplissage TensorOps de Muse Glimmer

**Point de départ et hypothèse.** Voir [MB-02](../muse-blood.md). Cible EXL3 Mul1 3,0 bpw réelle à partir de `6bbe46c`. Adapter les projections par tuiles de [Trellis #329](https://github.com/0xZKnw/trellis/pull/329) avec les changements de `ed21c13e`, en gardant la voie scalaire pour le décodage unitaire et le repli sans MPP. Comparer les ordres d’addition de la réduction sur huit groupes et de la réduction séquentielle. `TB_MUSE_QMM=0` désactive le nouveau chemin, `MLXL3_QMM_SMALL_SPLITK=0` force le second ordre.

**Contrôles avant mesure.** Les trois tests des projections passent sur Metal, y compris les sorties élément par élément selon leur ordre de réduction et les gardes mémoire. Sur la cible chargée une fois, les 202 048 logits et toutes les clés et valeurs actives des 52 couches aux longueurs 1, 4, 7, 16, 17, 64 restent sous la borne de 1 % en L2 relatif. Maxima des logits et des KV respectivement 0,001800 et 0,001391 avec huit groupes, 0,003411 et 0,001436 en ordre séquentiel. Les douze comparaisons conservent le même argmax. Les flottants ne sont pas bit à bit identiques entre les méthodes. `tools/proofs/verify_muse_qmm.sh`, CBMC 6.11.0, vérifie les calculs d’adresses et la répartition des éléments sur neuf taux bornés, 132 propriétés par taux et quatre témoins atteints. Cela ne prouve ni le compilateur Metal ni le réseau.

**Décision.** [Cinq paires sur secteur](data/muse/mbqmm3-pairs.jsonl), M5 24 Go, Blood 0.0.23, contexte annoncé de 1 048 576, température 0, prompt de 642 jetons, 128 générés, cache désactivé et formes échauffées, ancien rendu identique pour les deux variantes. Les médianes de préremplissage passent de 44,287 à 136,122 jetons/s. Le premier delta passe de 14,497 à 4,717 s et la requête de 32,134 à 22,572 s. Le décodage unitaire reste comparable, 7,185 à 7,116 jetons/s. Pic du processus 10 273 à 10 271 Mio. Identité des jetons, de la réponse, du flux et de l’arrêt sur 5/5. Sur un essai exploratoire distinct de 4 561 jetons, les deux moteurs retrouvent `CEDRE-724` parmi 127 fiches. Préremplissage 40,59 puis 111,85 jetons/s. Retenir TensorOps pour les blocs. La vérification DFlash2 est évaluée séparément.

## N83 — Chargement et projection de l’assistant Muse

**Portée.** Suite de [MB-03](../muse-blood.md) sur `fd4aca0`, assistant [Honkware](https://huggingface.co/Honkware/Muse-Glimmer-1.5-30B-assistant-exl3-3.0bpw/tree/0bf84e090e902fe40e99c3c269f50bad18e38456). Chargement du modèle Mul1 à cinq couches, convolution, attention non causale et sélection top-16, avec un anneau des positions déjà validées distinct des seize emplacements de proposition. Les poids restent locaux. Le débit de l’assistant seul ne mesure pas celui d’une réponse.

**Vérification.** Stage isolé avec les seuls fichiers de l’assistant et le parent. `blood check lfm3`, quatre contrôles CPU sous garde, puis quatre en release avec `TB_MUSE_DRAFT_LAYOUT` et les 189 tenseurs de l’assistant. Trois contrôles Metal en release avec `TB_MUSE_DRAFT_METAL=1` couvrent convolution, coefficients F16, égalités et padding du sélecteur, enroulement de la fenêtre et disponibilité des seize positions. `tools/proofs/verify_muse_draft.sh` extrait six fonctions des sources Metal. CBMC 6.11.0 vérifie 12 propriétés d’indexation jusqu’à 1 048 576 positions, 93 sur l’insertion à taille 16 dans une table triée fixée à scores répétés, et atteint 8 + 4 témoins. Changer la base des propositions de 2 048 à 2 047 donne bien un contre-exemple. Ces contrôles ne prouvent pas le calcul flottant complet. Conserver pour intégration avec la cible.

## N84 — Format de discussion et fin de réponse de Muse

**Écart initial.** Le rendu forçait le destinataire dès la fin du prompt et omettait la date UTC. Pour le même tour court, 145 jetons entraient dans la cible Blood contre 153 sur Rust. Au premier pilote du rendu corrigé, sur sept tours terminés naturellement, le texte du flux et la réponse étaient identiques. Ajouter le jeton de fin 200008 aux sept séquences de référence reproduisait précisément les sept empreintes Blood. La cause était le comptage du délimiteur terminal dans la séquence publique.

**Correction.** À partir de `5f567dc`, le modèle choisit le destinataire des prompts chat. Lire séparément les phases de réflexion et la réponse, protéger les scalaires UTF-8 répartis entre jetons et conserver les choix explicites de canal ou de JSON. Le budget interne consomme les deux fins reconnues. Les ID publiés, leur empreinte et les compteurs Muse les excluent. Les conventions historiques de motifs d’arrêt Blood `stop` et `length` restent celles des clients.

**Contrôles MB-05.** Dans le stage isolé de ce changement, 30 tests Muse sous garde. Avec le vrai tokenizer, 5 tests de format et 2 de flux en release, dont les 153 ID de « Hello » à date fixe, les trois efforts, l’UTF-8 et les marqueurs. Le corpus Jinja de contrôle a vérifié 240 textes supplémentaires dont 40 avec comparaison complète des jetons. Les appels d’outil, les arguments JSON chaîne ou objet et les messages français sont couverts. Le banc d’intégration de MB-04 distingue les phases, les arrêts et la réponse utile.

## N85 — Reprise explicite des conversations du bureau Rust

Sur `a1062ca`, la première ouverture native peut importer une copie privée d’un historique compatible uniquement si `TRELLIS_IMPORT_RUST_HISTORY=1` et que la destination est vide. Une reprise partielle exige un journal correspondant à l’empreinte de la source. Les chemins de projets ne donnent aucune autorisation. Pas de modification de l’installation ou des conversations réelles. `blood load .`, `blood check --frozen`, 50/50 tests du stockage avec garde et 7/7 tests Adoption sous ASan, sur des profils jetables. Doublons, liens, conflit d’écriture, journal périmé, sauvegardes et migration déjà effectuée sont couverts.

## N86 — Dossier géré de modèles

La découverte au démarrage ignorait `MLXL3_MODELS_DIR`, bien que la page de stockage respecte déjà ce chemin. Sur `a69ed7e`, les 17 tests de catalogue passent avec garde. Le test ajouté couvre un chemin absolu contenant un espace, l’expansion de `~/`, la valeur vide, la conservation de la source et le dossier des assistants indépendant. Toutes les données d’essai sont temporaires.

## N87 — Éligibilité gloutonne avec top-k égal à un

Un top-k de 1 à température positive était classé comme tirage dans Blood, contrairement à `ed21c13e`. Sur `96ddf13`, le classer comme déterministe si la répétition vaut 1 et les pénalités de présence et de fréquence sont nulles. Les réglages de l’utilisateur restent inchangés. Le test échoue avant correction, puis 216 combinaisons CPU et deux pénalités de fréquence signées confirment la sélection du chemin, le choix du jeton et l’absence de tirage dans le cas déterministe. Sept contrôles Target law sous ASan et 324 contrôles du moteur avec garde dans le stage d’intégration en cours. Les contrôles Metal nécessitant une variable d’environnement sont séparés.

## N88 — Débordement FP16 sur un document long avec DFlash2

[Diagnostic et préinscription MB-06](../muse-blood.md). En ajoutant le vérificateur de blocs à l’assistant de `5f567dc`, le document de 127 fiches déclenche une erreur de proposition aux alentours de la position 4 580 aussi bien sur Rust `ed21c13e` que sur Blood. La cause isolée dans Blood est un débordement lors de la transformée inverse de la projection descendante de l’assistant. Étendre uniquement les exposants débordants à significande identique, sans changer l’encodage des poids ou les projections de la cible. Une échelle commune à toute la ligne risquerait de perdre des nombres de faible amplitude.

Sur M5, quatre essais Metal de l’assistant passent dont une reproduction déterministe ligne 8, colonne 4 385. Les valeurs finies du témoin sont comparées bit à bit. Les trois contrôles TensorOps et la comparaison de la cible avec `TB_MUSE_QMM_CHECKPOINT` passent aux six longueurs. 34 tests Muse du stage d’intégration sous ASan. Sur les 4 569 jetons de la requête réelle, la génération spéculative termine désormais la requête sans repli et retrouve les 72 jetons de la cible Rust standard.

## N89 — Contrôles bornés de Muse en intégration continue

Sur `3126ddb`, le nouveau contrôle extrait `muse_down_round` du shader de production. CBMC 6.11.0 vérifie cinq propriétés d’une voie sur les entrées finies de module au plus 2³⁶, avec huit témoins atteints. Clang ASan et UBSan vérifient 2 048 vecteurs de 128 coefficients après la transformée de Walsh. Les 140 155 arrondis finis n’ont pas changé et les 121 989 autres donnent des valeurs finies dans ce domaine. Les 65 536 motifs demi-précision sont aussi contrôlés, par classe pour les NaN.

Relance locale de la même étape que sur le runner macOS, depuis les deux archives publiques contrôlées par SHA-256. Anneau KV 20 propriétés et 5 témoins, adresses QMM 132 propriétés pour chacun des neuf taux et 4 témoins, bornes du draft et insertion dans une table triée 105 propriétés et 12 témoins. La mutation hors limites est bien rejetée. Ces contrôles s’appliquent aux expressions extraites et aux modèles scalaires bornés. Ils ne prouvent ni le calcul GPU complet ni l’équivalence d’un modèle de langage.

## N90 — Vérification spéculative native de Muse dans le bridge

Intégration de MB-03 sur `a21daec`. Le bridge charge l’assistant vérifié, expose son état et permet l’activation ou l’arrêt explicite avec une largeur de 1 à 15. Il capte les résidus des couches 1, 13, 25, 37 et 49. La cible prend la décision pour chaque proposition. Les lignes non validées ne vont ni dans la fenêtre glissante ni dans le contexte global ni dans l’historique de l’assistant. Les demandes hors du domaine glouton conservent le chemin de référence. Le CLI expose aussi l’inspection de l’assistant depuis la cible.

Contrôles de l’arbre candidat `c83838c1` avec le même code de production. Sur la machine M5, 3/3 tests Metal des projections, 4/4 du draft. Sur les 202 048 logits et KV des lots 1, 4, 7, 16, 17 et 64, le maximum d’erreur relative L2 observé est 0,001800 sur les logits et 0,001391 sur les KV en arrondissant vers le haut. Même argmax sur chaque lot. Pilotes gloutons en français, fonction Python, appel météo, interruption puis reprise, et dossier de 127 fiches avec la correction de N88. Les deux tentatives de matrice abandonnées pour activité concurrente et la troisième refusée avant chargement ne sont pas incluses dans les performances. Aucun chiffre issu de ces tentatives ne sert de gain.

Sur l’intégration courante, `blood check lfm3` puis 325/325 tests sous garde, 34/34 tests Muse sous ASan et 34/34 sous UBSan. Les tests de lois explorent les conditions de sélection et les positions de première divergence. Les tests optionnels sans leurs variables n’ouvrent pas les checkpoints. Il reste à qualifier séparément la conservation du cache à budget exact et les appels MCP successifs.

## N91 — Sélection de la famille et de la largeur dans trellis-server

Après `d3b6719`, le serveur lit le type du modèle depuis un config.json ordinaire borné à 1 Mio. Il accepte jusqu’à 1 048 576 positions pour Muse, préserve la borne antérieure hors Muse, et transmet une largeur explicite ou la valeur de famille avec un assistant. MTP et DFlash restent exclusifs. Le moteur valide les poids et choisit le mode effectif par requête. Validation sous Blood 0.0.23 dans un profil temporaire, `blood check --frozen` et 84/84 tests serveur avec garde, dont les cas de contexte au plafond, dépassement et configuration absente. La matrice sur les modèles teste le bridge directement. Les tests du serveur avec trafic HTTP sont distincts.

## N92 — Muse dans l’application et dans la commande de gestion des assistants

Parent `796b3e7`. Le catalogue, la configuration, le stockage et le transport distinguent les assistants Muse et LFM3. Le Hub utilise la révision `0bf84e090e902fe40e99c3c269f50bad18e38456` de l’assistant Muse. La sélection gloutonne est proposée à l’utilisateur, sans changer ses pénalités ni sa température en arrière-plan. Largeur maximale de 15. Le modèle chargé, les paramètres d’échantillonnage et les statistiques de réponse restent distincts. Lancement du serveur avec les paramètres de sa propre requête.

Contrôles dans un profil vierge, Blood 0.0.23. Vérification statique, dix tests Muse sous ASan, 69 contrôles du moteur du bureau et 77 du shell sous garde. Deux requêtes réelles dans une discussion par le transport du bureau avec la cible et l’assistant locaux, température 0, pénalité de répétition 1, contexte de 4 096 et budget de 256. Les deux réponses visibles non vides et les compteurs d’activité spéculative sont vérifiés. Le budget originel de 20 était consommé avant la réponse visible. Aucun téléchargement de cible ni changement du profil courant.

## N93 — Atelier, onglets et matériaux macOS

Parent `ebfc0fa`. [Rendus et navigation](../../../desktop/workbench/home.png). Une nouvelle session commence avec une barre de 56 points, un accueil sans liste et une saisie sur deux niveaux. Le bouton de gauche développe la barre à la place du rail. Les conversations ouvertes conservent leurs brouillons et utilisent leur identifiant stable. Le menu de modèle affiche son nom sans voyant. Les anciens profils gardent le style enregistré. Sur macOS, la barre suit la largeur réelle du matériau système. Les menus et l’inspecteur compact utilisent le flou Metal du contenu sous-jacent. Les surfaces sont opaques si la réduction de transparence est active.

Correction après examen des captures. Une couche héritée supprimait le flou du panneau de recherche, laissant le texte derrière lisible. Le panneau déclare désormais sa propre couche et laisse le fond gérer les clics extérieurs. Le test du tampon de présentation confirme le bit de couche attendu avec la transparence activée et désactivée.

Blood 0.0.23, profil jetable, vérification statique, 486/486 tests du bureau sous garde. 34/34 tests ciblés sous ASan, UBSan et garde. Clics, raccourcis, restauration de brouillon, fermeture sans suppression, pièces jointes, sélecteur, panneau flottant ou ancré, données interrompues exclues, cinq dimensions de 640×480 à 1 440×780 et 8 200 combinaisons de largeur et sélection des onglets. Rendus Metal réels sur données de démonstration. Un essai Cocoa hors écran sous ASan/UBSan, avec soumission Metal simulée, confirme la hiérarchie NSVisualEffectView, 0/56/280 points et deux notifications isolées de changement d’accessibilité. Aucun réglage système modifié. Le lint global signale encore des avertissements existants.

## N94 — Conservation du préfixe Muse à la limite du budget

Sur `03c5232`, si les n dernières propositions sont correctes et qu’il reste exactement n tokens à générer, la file conservait aussi un bonus impossible à émettre. La divergence entre file et budget invalidait le cache après un tour réussi. Conserver au plus le nombre de décisions à rendre et n’évaluer le dernier token qu’au tour suivant. La même analyse de `dflash_draft_path` sert maintenant à la configuration et à la génération. Un objet ou un nombre ne peut plus passer pour un chemin absent.

Blood 0.0.23, vérification statique et 36/36 tests Muse sous ASan. Le test couvre 270 couples budget/première divergence aux largeurs 1 à 15, le dernier emplacement du contexte de 1 048 576 positions, chaque budget trop court et les types d’entrée de la configuration. Les jetons publics étaient déjà bornés. Aucun gain de vitesse déduit de ces contrôles.

## N95 — Rejeu unique des appels MCP

Parent `c12a15a`. Le bridge renvoyait le texte brut de l’assistant pour le tour suivant alors qu’il fournissait aussi la liste structurée des appels. L’assistant émettait alors deux représentations et pouvait réintroduire un appel écarté par la politique. Le contexte de cache garde ses octets d’origine. La conversation reçoit le commentaire extrait et les seuls appels admis.

Vérification statique, 5/5 tests MCP avec garde et 5/5 contrôles de rejeu sous ASan. Les gabarits Qwen4, Nano et Muse préservent la partie textuelle et l’identifiant d’appel. Deux cas Muse avec et sans commentaire contrôlent le rendu ATEM final, la conservation de l’argument accentué, l’absence de l’appel refusé et une seule enveloppe par échange.

## N96 — Boucle MCP, obligation satisfaite et interruption

Sur `9e32111`, une obligation d’outil déjà satisfaite persistait dans les tours internes, jusqu’à une requête finale sans outils où elle devenait invalide. La première demande garde son obligation et les tours suivant un appel exécuté peuvent produire une réponse. Une annulation reçue entre deux appels arrête la boucle, vide le propriétaire du cache et évite un deuxième envoi. Un RPC synchrone déjà parti reste soumis à sa propre échéance. Le correctif ne l’interrompt pas en cours de route.

`blood check`, 6/6 tests MCP avec garde et 6/6 sous ASan, politique initiale et finale, conservation de la configuration de génération, surveillance des signaux, compteur de requêtes du processus de test et reprise sur la même connexion.

## N97 — Désactivation de la réutilisation en économie de mémoire

Parent `194d210`. La sélection du propriétaire de cache ignorait `memory_saver` si la requête activait aussi la réutilisation. La priorité va à la désactivation, même pour le mode privé historique de LFM3. Les valeurs non booléennes sont rejetées. Cette règle concerne le droit de réutiliser un préfixe. Elle ne revendique pas la libération de tous les buffers GPU ni de nouvelles capacités mémoire pour les modèles.

Vérification statique, deux tests dédiés sous ASan, treize contrôles de cache sous garde et trois contrôles de propriétaire sous UBSan. Présence ou absence d’un identifiant, réutilisation explicite, mode privé, préfixe Qwen4 et drapeaux mal formés.

## N98 — Comparateur des parcours d’inférence Muse

Sur `38c655f`, ajout du [banc MB-04](REPRODUCE.md#matrice-muse-en-usage-réel). Un seul processus à la fois sur le GPU. Entrées synthétiques, sortie JSONL sans contenu des réponses ni chemins personnels. Les phases de chauffe et les deux délais du premier événement et de la première réponse visible sont séparés. Les erreurs d’isolation n’exposent que le type de défaillance. La fenêtre de stabilisation de ce banc passe de 2 à 12 secondes après deux interruptions pour activité concurrente et compteurs GPU encore élevés. Les seuils de refus, la source d’énergie et la vérification de la mémoire GPU restent identiques. Le refus avant chargement à GPU occupé a été confirmé.

31/31 tests Python 3.12 du comparateur et des deux outils sous-jacents, 7/7 ciblés sous Python 3.9, Ruff et mypy. CrossHair confirme trois contrats sur l’évaluation des réponses inobservables, les outils manquants et le nombre de variantes. Les simulations de processus testent aussi l’annulation par signal et la reprise, la suppression des contenus et le verrou en cas d’erreur. Elles ne mesurent pas la vitesse GPU.

## N99 — Paires HTTP et ressources pendant la charge

Sur `f866f69`, l’essai court précédent avec `--requests 1 --seconds 0.75` laissait quatre des 80 réponses sans comparaison. La boucle en durée termine désormais le bloc de 12 requêtes, compare flux et réponse complète et mesure les descripteurs, la RSS et l’empreinte pendant les requêtes. Les fenêtres du p95 HTTP écartent la chauffe et conservent le même mélange de clients, longueurs et protocoles. Le suivi couvre les enfants et les groupes de processus du pont.

[Serveur release et pont synthétique](data/api/n99-live.jsonl), SHA-256 serveur `6d3f77b1c477183bde362cadb9db7eae7c45f6ed7b115c54aa9432a35f91be04`, secteur, `--cache-check --requests 144 --tokens 32 --seconds 1.75`. 192 requêtes, 96 paires comparées, 96 relevés actifs, zéro échec imprévu. Un redémarrage provoqué. Après 48 requêtes, variation de RSS serveur 0 octet, pont +32 768 octets et variation des descripteurs 0. Arrêt propre sans groupe survivant. Les deux premiers essais de lancement du script local n’ont pas démarré le serveur, la fonction de préparation du profil temporaire manquait dans le shell.

12/12 tests sous Python 3.9 et 3.12, Ruff et mypy ciblés, sept contrats CrossHair sur la planification et les fenêtres. La vérification symbolique ne porte ni sur les sockets ni sur les processus. Garder le contrôle. Cet essai qualifie le banc, la tenue sous charge prolongée avec Metal reste à mesurer.

## N100 — Retrouver les caches image et SVG déplacés

Révision `6ede8c2`. Deux défaillances reproduites avant le correctif. Au démarrage, le bureau forçait le cache Hugging Face du dossier personnel. Même une fois l’image découverte, le processus Qwen Image ne recevait plus le chemin des poids auxiliaires. Réutilisation de la résolution du stockage et transmission des seuls chemins nécessaires à la commande image. SVG reçoit le chemin explicite de son modèle.

`blood check`, 47/47 tests ciblés sous ASan et UBSan, 489/489 tests du bureau sous garde. 16 combinaisons de priorités, tilde et espaces, détection de deux instantanés synthétiques et contrôle de l’environnement du processus avec des valeurs factices. Aucun nouveau diagnostic de lint. Ces contrôles CPU vérifient le chargement des chemins et le lancement du processus, sans mesurer la génération sur GPU.

## N101 — Vérification d’un serveur fraîchement cloné

Sur `43ba161`, après `blood pkg fetch`, `make -C server check` échouait sans magasin de travail ou sans tête acceptée. Blood 0.0.23 exige une première synchronisation avant `check --frozen`. La cible charge maintenant le paquet courant par `blood load .` avant la vérification figée. La CI appelle cette cible sur un nouveau checkout et vérifie ensuite le verrou.

Reproduction à froid dans une archive Git et un magasin temporaire. Deux passages de la cible après correction, verrou octet par octet identique et 101/101 tests du workspace serveur avec verdicts non mis en cache et magasin figé. Une erreur de syntaxe ajoutée à la copie temporaire de `app/main.blood` a été refusée lors du chargement. Aucune modification du binaire de production.

## N102 — Projection image sur huit groupes SIMD, écartée

Suite du profil N71 sur `70e70fe`, Blood 0.0.23. Les 224 projections EXL3 4 bits totalisaient 1,296 s de compteurs sur la première étape. L’essai local de SHA-256 `1f4ed48f6af6a5dc5ae6168b0017043e99c5d41595cb936e71e9c445cb0dd8b9` pour le diff testait huit groupes SIMD au lieu de quatre, 256 threads et 512 lignes par tuile. Le même descripteur MPP et le même ordre de réduction sont conservés. Le désassemblage intermédiaire plus court ne prédit pas le coût du groupe plus large.

Sur CPU, 196 608 valeurs identiques sous ASan et UBSan. CBMC 6.11.0, 147 propriétés d’adressage sur les lots de 64 à 16 384 lignes par multiples de 64 et K, N dans {128, 4096, 12288}. Six témoins atteints, deux mutations détectées. Deux tests Metal sur M5, comparaison de 24 formes dont 1024 × 4096 × 12288 et deux tables de décodage. Ces contrôles ne prouvent pas le calcul flottant sur toutes les entrées.

[Trois paires alternées](data/media/img-qmm-r8.jsonl) de Qwen-Image 2.1 Turbo 4 bits, secteur, 512 px, 8 étapes, graine 42, `bench_media_generation.py image --pairs 3`. Six PNG identiques octet pour octet, écart BGRA maximal nul. Durée totale médiane 27,017 → 27,821 s, soit +2,98 %. Étapes 2 à 8 cumulées 17,577 → 18,096 s. Les six relevés avant exécution indiquent une activité GPU de 95 à 97 %. La série ne permet pas d’attribuer l’écart au seul kernel. Aucun bénéfice démontré, garder quatre groupes dans la production. Les mesures d’attention précédentes sont indépendantes de ce candidat.

## N103 — Historique Rust, conservation des pièces jointes

Sur `c2550f1`, trois échecs reproduits avec des profils jetables. Une image de 6 Mio disparaissait, les 100 Kio d’un document étaient limités à 64 Kio et une pièce invalide n’empêchait pas la publication partielle. L’historique Rust d’origine restait intact. Le lecteur confondait les limites d’ajout manuel du compositeur et les pièces déjà stockées.

La restauration échappe les noms et le texte du document en entier. Elle compte les octets décodés des photos avec un plafond cumulé de 8 Mio par tour ou brouillon, en accord avec le format Rune. Une pièce incompatible bloque l’import initial avant l’écriture. L’aperçu d’une sauvegarde reste tolérant et en lecture seule. La saisie de nouveaux documents et la capture d’écran gardent leurs propres limites.

Vérifications avant et après publication, nouvelle ouverture, tours, brouillons d’accueil et de tâche, base64 synthétique de 6 Mio, exactement 8 Mio, un octet de trop et deux images dont le cumul excède la limite. Le cas texte inclut 256 Kio d’esperluettes et la fin d’une balise. 11/11 tests d’adoption ASan et UBSan, 9/9 tests de pièces jointes ASan, 54/54 tests de stockage en release, bureau 493/493 sous garde, `blood check`. Le lint conserve ses 1 637 avertissements. Le transport des grandes images est contrôlé séparément.

## N104 — Envoi des photos restaurées à un moteur multimodal

Sur `cfb90b8`, le test de transmission de 6 Mio échouait à la soumission. Le base64 seul représente 8 388 608 octets, plus que le plafond commun de 8 000 000. Le bureau réserve désormais une ligne locale de 16 Mio pour les demandes avec images. Le moteur ne l’ouvre que sur un modèle vision et contrôle sur ces grandes lignes le type de requête, le nombre de données PNG/JPEG/WebP et la taille hors images. Le décodeur du modèle continue de contrôler les octets. Les commandes, la synthèse, le texte seul et l’API HTTP gardent leurs limites.

Le test de tuyau bloque la lecture, présente une commande pendant que la photo attend, puis vérifie la reprise et tous les octets auprès du processus témoin. Il utilise un base64 synthétique et ne valide pas le décodeur. Les tests de frontières portent sur les limites du texte, du nombre d’images et des types. Blood 0.0.23, `blood check`, 494/494 bureau sous garde, 27/27 transport sous ASan puis UBSan, 333/333 moteur en release, test moteur ciblé sous garde, ASan et UBSan. Mêmes avertissements que le parent sur les mêmes sources préparées, 1 637 au bureau, 290 au moteur.

CBMC 6.11.0 sur le modèle arithmétique local `verify/vision_bounds.c`, entiers 64 bits, 0 à 8 images, déroulage 9 avec assertions et dépassements non signés. La première commande traitait les témoins comme une fonction sans corps. Après séparation des deux modes, 16 propriétés passent et les 3 témoins sont atteints séparément, dont un envoi bloqué au-dessus de la limite texte. Cette vérification exclut parseur, pixels, E/S et compilation Blood.

## N105 — Reprise partielle du dernier bloc LFM3, prototype différé

Suite de N33 sur secteur avec Blood 0.0.23. La graine 42 enregistre 3 821 jetons résidents mais le rendu de la réponse ne laisse que 3 812 jetons communs au prochain tour. Le prototype garde un point de reprise de 5 988 352 octets pour 13 convolutions et 5 fenêtres d’attention au dernier multiple de 128. Limité au même propriétaire, sans DFlash2, annulation ni erreur. Validation séparée sur CPU et Metal, notamment les logits et l’état de poursuite sur 5 et 8 bpw. Le coût en mémoire est permanent chez les utilisateurs de ce chemin.

[Référence d9185fd](data/lfm3/lctx-b23start-4096.jsonl) et [prototype sur 4fe10e7](data/lfm3/lctx-prefix23-4096.jsonl), LFM3 v2 5 bpw, `bench_context.py --context-length 4096 --seed 42 --seed 2512 --single-probes`, température 0, maximum 24. Les 24 paires de sorties concordent, arrêt, flux et empreintes compris. Sur 3 852 entrées, 3 712 jetons réutilisés contre 0, premier jeton 2 089,221 puis 97,131 ms. Sur 3 779 entrées, réutilisation inchangée à 3 738, premier jeton 37,286 puis 38,217 ms. Le rappel strict des trois codes ensemble reste à 0/2. Les sondes isolées donnent 1/2, 1/2 et 2/2.

Un seul exemple bénéficie du retour arrière. Les révisions diffèrent et précèdent le changement de propriétaire N97. Ces résultats isolés ne qualifient ni un gain de bout en bout ni l’intégration. Refaire sur deux binaires jumeaux récents, cinq paires alternées et plusieurs divergences avant de retenir cette dépense mémoire. Aucun cache de retour arrière ajouté à la production.

## N106 — Contrôle du chemin des photos après intégration

Validation prévue de N104 sur le moteur signé `de534b11` de Trellis `12d65353`. Comparer la requête du bureau hors projet (texte et données dans `images`) à une déclaration de contenu multimodal (marqueur d’image puis texte, mêmes octets en tête de requête). PNG synthétique rouge, encodage court puis étendu à 8 Mio à pixels constants, Qwen4 en Metal, seuil de texte conservé, 8 192 positions, 24 sorties maximum, température 0, sans spéculation. Vérifier la réponse visible, la récupération après rejet d’un texte trop grand et les octets transmis, sans publier un débit. Si l’écart se confirme, couvrir les trois familles vision et l’absence de double injection pour les projets.

### N106, résultat et correction

Échec reproduit hors projet avec le PNG court sur Qwen4 35B A3B EXL3 v3 12GB. Le moteur trouvait zéro emplacement pour une image. Avec les positions dans le contenu et les données dans `images`, les deux PNG (403 et 8 388 608 octets, requêtes de 917 et 11 185 188 octets) ont donné « red », 104 entrées, 2 sorties, même empreinte `7ba63ca6e46eea3e`. Une demande texte de 8 000 233 octets a été rejetée puis « READY » reçu, sans redémarrage. Arrêt 0, pression maximale 2, swap système +2 249,25 Mio au pic, aucune mesure de vitesse retenue. Trace locale `logs/vision106a.log`.

Le chat et `run --image` placent un marqueur par image, puis le texte. Les suivis de chat et les relances transmettent les images antérieures dans leur ordre, sans doubler celles d’un projet déjà rendu. Vérification du total de 8 images et 8 Mio avant de remplacer une réponse ou de vider un brouillon comme dans Rune. L’option de réemploi du cache tient également compte des images des tours précédents.

Sur `b960043` les deux régressions bureau ont été reproduites après correction d’un déplacement de valeur dans le test. Après correction, 497/497 tests bureau sous garde. Sous ASan puis UBSan, 19/19 protocole et 28/28 transport, dont le programme témoin de la CLI à deux chemins et le contrôle de tous les octets et marqueurs du cas 6 Mio. 1 637 avertissements inchangés. Le test de transport couvre les trois familles côté émetteur. Seul Qwen4 a exécuté ce premier contrôle des pixels.

## N107 — Endurance HTTP du paquet de migration, protocole prévu

Prolonger N13 et N99 sur le serveur signé `67631970` et le moteur `de534b11` de Trellis `12d65353`. Aucun changement du serveur, du moteur ni du banc entre cette révision et `6a5aeca0`. LFM3 v2 5 bpw local, pas de brouillon, Metal réel, secteur, limite 32 sorties. `tools/inference/stress_api.py --metal "$LFM" --server "$SERVER" --engine "$ENGINE" --cache-check --requests 144 --tokens 32 --seconds 1800 --power-source AC --output "$OUT/http-soak-30min.jsonl"`. Deux clients, alternance des protocoles et des réponses en flux, nombre entier de cycles au-delà de 30 minutes. Contrôler réponses, récupération, p95, erreurs, RAM, descripteurs, stabilité du processus, santé et arrêt sans survivant. Exclusivité des charges de calcul, arrêt forcé du groupe de test si pression critique, hausse de swap de 3 Gio ou 2 200 secondes. Session graphique active, test fonctionnel de durée uniquement, aucune déduction sur la vitesse des moteurs.

### N107, lancement sur un clone isolé

La première commande s’est arrêtée avant chargement faute de dossier frère `mix-stq1_0/build/lfm3-dflash2` pour le verrou. Fichier de sortie vide, aucune requête ni mesure. Le même banc et ses trois modules de mesure ont été comparés octet par octet. Relance depuis le dépôt qui possède déjà le verrou, sur les mêmes exécutables isolés et sans créer de clone Rust. Correction prévue pour tous les lanceurs natifs, avec test de contention entre deux clones jetables et préservation de l’ancien chemin s’il existe.

## N108 — Verrou commun sur un clone isolé

Sur `70410f7` le premier départ de N107 avait révélé une dépendance involontaire à un dossier du dépôt Rust. Le banc, les validations Metal, le serveur, le bureau et Make utilisent désormais [le même sélecteur](../../../../tools/build/gpu_lock.py). Un verrou voisin préexistant reste prioritaire sur le repli temporaire. Deux arbres indépendants peuvent aussi imposer un chemin absolu commun via `GPU_LOCK`.

Dans deux clones jetables sans voisin, un processus détient le verrou de test. Chaque clone est refusé avec un délai nul. Le second acquiert le même fichier après libération. Aucune création dans le répertoire voisin. Les deux variables de surcharge, leur priorité et le chemin historique sont couverts. Les huit suites Python locales de la CI passent (6, 17, 2, 7, 87, 1, 31 et 5 cas dans l'ordre des répertoires). Ruff passe sur les scripts modifiés et mypy strict sur le sélecteur et ses tests. Ce contrôle de contention repose sur le vrai `flock`, sans lancer une deuxième charge GPU pendant N107. Aucun changement de modèle, noyau ou débit.

## N109 — Préfixe de Muse DFlash2 à la limite du tour, protocole prévu

Après N94, sur `ffb4545`, vérifier les expressions de production du nombre de propositions, du premier désaccord et de la troncature. Faire varier les largeurs et budgets sur 64 bits, les deux tableaux de décisions sur 32 bits et la position dans le contexte de 1 048 576. Exiger que la longueur rendue et celle engagée coïncident et respectent le budget, y compris si toutes les propositions passent au dernier jeton. Chercher dans un arbre jetable un contre-exemple pour un bonus inconditionnel. Ce contrôle porte sur l’arithmétique et les bornes du préfixe et ne remplace ni la comparaison de logits ni les essais Metal.

### N108, contrôle du chargement des bancs en CI

L’analyse symbolique sur les clones GitHub de `ffb4545` et de la branche d’intégration a rejeté une écriture à l’import de `stress_api`. L’absence du verrou historique conduisait `tempfile.gettempdir()` à sonder le système de fichiers dès l’import de `check_moe`. Les lanceurs de mesure et de test HTTP sélectionnent le verrou uniquement au moment de l’utiliser. Aucune modification du contrôle CrossHair.

Un nouveau test interdit le sondage dès le démarrage de Python dans un arbre sans voisin. Échec reproduit avant le correctif, puis 18/18 tests de construction et les 27 contrats CrossHair et 136 combinaisons Z3 passent dans un arbre isolé. Le premier export de test n’incluait pas le fichier Objective-C utilisé par la fixture Metal. Après restauration de ce fichier dans la copie, les deux suites d’inférence passent aussi, 87/87 et 31/31. Ruff sur les six scripts et mypy strict sur le test passent.

### N106, vérification prévue de la CLI du candidat

Construire depuis une copie indépendante de Trellis `25591c7c`. Dans un profil jetable, transmettre deux fois le même prompt avec `run --image`, en gardant le même chemin et en remplaçant seulement les pixels du PNG 128 × 128 rouge par du bleu. Exiger deux sorties de processus propres et les deux noms de couleur corrects. Cible Qwen4 35B-A3B EXL3 v3 12GB, contexte 2 048, limite 24, température nulle. Conserver le seuil de pression et de croissance du swap. Cette série contrôle la chaîne CLI, sans comparaison de débit.

### N109, vérification bornée du budget Muse et contrôle des rapports

Le [nouveau harnais](../../../../tools/proofs/verify_muse_votes.sh) traduit les expressions de `muse_proposal_count`, `muse_matches` et `muse_finish_votes`, puis contrôle les points d’utilisation des longueurs dans le cycle. Propositions et décisions 32 bits arbitraires, réserve et largeur 64 bits, positions de 0 à 1 048 576 dans la limite annoncée. Au plus 15 propositions et une ligne d’ancrage, déroulage 17 avec vérification de fin de boucle. Les hypothèses portent sur un appel réussi et une décision de la cible par ligne. Le compilateur, les valeurs des logits, le contenu réel des tampons et la boucle de génération complète ne sont pas prouvés.

CBMC 6.11.0, 38 propriétés vérifiées et 25 témoins atteints dans la passe distincte, dont un accord complet pour chaque budget exact de 1 à 15. Remplacer `accepted < remaining` par `accepted <= remaining` dans une copie jetable reproduit deux violations de longueur. Sur les 18 harnais enregistrés, 4 879 propriétés et 381 objectifs de couverture dans les sorties locales. Six faux rapports synthétiques ont d’abord été acceptés, puis tous refusés après contrôle du fichier, des numéros de ligne des contrats et du verdict Z3 complet. Cinq tests de supervision passent. Les 27 contrats CrossHair et les 136 combinaisons de taille et de rang restent confirmés dans le domaine indiqué par le [guide](../../../../tools/proofs/README.md).

### N107, résultat de l’endurance sur le moteur signé

[Échantillons et bilan](data/api/http-soak-30min-summary.jsonl). M5 sur secteur, modèle LFM3 v2 5 bpw, moteur Metal sans assistant, contexte 2 048, limite 32. Le serveur a traité **5 604 requêtes en 1 802,071 s**, sans échec, redémarrage ni changement de pont. Chaque route (`/v1/chat/completions`, `/v1/messages`, `/api/chat`) a obtenu 934 réponses complètes et 934 en flux. Les 2 802 paires concordent pour les signatures de prompt et de réponse, les nombres de jetons et l’arrêt. Les six sondes de cache vérifient séparément les deux protocoles qui exposent ces compteurs. Chacun réutilise 19 jetons lors du suivi et zéro lors du changement de propriétaire. Après déconnexion en cours de flux, reprise en 112,927 ms.

Médiane 372,028 ms et p95 848,407 ms sur les requêtes des deux clients. Sur deux fenêtres de 480 requêtes après chauffe, p95 de 846,730 puis 848,577 ms. Les 7 969 prélèvements en cours de requête complètent les mesures entre lots. Entre la fin de chauffe et l’arrêt, empreinte du serveur +32 Kio et du pont +48 Kio. Les nombres de descripteurs reviennent à 10 et 8. Pression échantillonnée maximale 1, swap de 2 791,06 à 2 687,06 Mio. Fermeture en 127,717 ms, sortie 0, aucun enfant ni groupe orphelin. Ces constats sur une demi-heure ne garantissent pas une absence de fuite sur une durée arbitraire.

Une seconde lecture du fichier brut revalide les paires et l’équilibre par route. L’extrait conserve les deux cycles extrêmes, un prélèvement par minute, les sondes et les agrégats. Trace complète locale `.bench/nightshift-20261226/logs/http-soak-30min.jsonl`, 16 387 lignes, 4 705 984 octets, SHA-256 `b9c5257c99486a392bbdefddf8558875bf47e9b78e03c5c0edacb53a95e229de`. [Commande de reproduction](REPRODUCE.md#endurance-http-avec-le-moteur-metal).

## N110 — desktop feedback and LFM3 reasoning (pre-registration)

Starting from e07d652 plus the caret and panel commits 4feec90 and b086b0e, exercise the actual model and desktop bridge in a disposable profile. The installed build 4 emitted a second answer after an orphan closing think token with reasoning disabled. Compare the bridge before and after the token-channel change on the French greeting, a realistic multi-turn request, a project read, and a literal marker request. Check off/none/max, streamed text against completion, hidden-channel separation, cancellation, and recovery. No throughput inference during interactive use. Use the AC M5 with the normal lock and memory guard. For the UI, measure redraw demand at the actual Scene and inspect captures at compact and wide widths. The hypothesis is that the default composer never schedules a caret wake and the panels have no entry transitions. Verify event blocking during fades, idle after settlement, and the accessibility override.

### N110 pilot — release df783d2d

The first test client incorrectly rejected the normal context_usage event. After handling it, the 5 bpw v2 checkpoint reproduced the 164-character duplicate in the installed b4 engine at temperature 0.2 (AR) and 0 (DFlash2). With the same settings, the new engine stopped after 78 characters with matching stream and completion in both cases. At 0.8 the baseline already emitted a clean 84-character greeting and the answer hash is unchanged. With reasoning requested the 384-token probe ran out of budget before the answer. Retry both arms at the desktop's 2,048 output cap as a separate test, with otherwise identical settings. No model timing claims.

### N106, résultat de la CLI vision

Candidat signé 25591c7c, Qwen4 35B A3B v3, contexte 2 048, génération limitée à 24 jetons, température nulle. Le contrôle réécrit le même fichier PNG synthétique entre deux appels avec la même consigne. Les deux couleurs attendues et les deux codes de sortie sont exacts. [Contrôle CLI](data/qwen4/vision-cli-3.jsonl). Sur cette machine de 24 Go, la pression culmine à 2 et le swap augmente de 2 901,26 Mio au plus, proche de la limite de 3 072 Mio. Les temps des deux lancements ne forment pas une comparaison de débit.

### N110, moteur réel et interactions

Le client du premier essai à 2 048 a reconnu la fin de réponse mais pas encore l’événement distinct d’annulation. Le dernier essai traite explicitement les deux. [Pilote à 384 jetons](data/lfm3/lf-native-2.jsonl) et [rejeu à 2 048 jetons](data/lfm3/lf-native-4.jsonl). Le moteur de 57de96f, identique au binaire testé df783d2d, annonce la capacité de raisonnement sur les poids LFM3 v2 5 bpw avec l’assistant DFlash2, contexte 262 144, largeur 8, top-k 80, top-p 1, pénalité 1,05, graine 42. Réponse au calcul correcte (17), canal de réflexion distinct, réponse finale sans balise de contrôle, balise préservée lorsque demandée littéralement, SIGUSR1 suivi d’une reprise et restitution exacte du code de référence au second tour. Les événements finaux correspondent à chaque flux de texte. Cela vérifie la séparation et quelques tâches, sans garantir que le modèle termine toujours dans son budget.

Le curseur ne réveillait pas le rendu entre frappes. La nouvelle horloge donne exactement un rendu par échéance dans 32 cycles simulés de 530 ms et aucun rendu demandé juste avant. Les essais de panneau à 820 et 1 440 points vérifient l’arrêt après animation, le mode instantané, le blocage des clics pendant l’ouverture et la stabilité de la saisie. Ce sont des contrôles de la scène réelle avec horloge de test, pas une mesure de fréquence d’affichage de macOS.

### N111, profils et contrôle du raisonnement en conditions réelles

Sur la base 1df7f88, tester la demande de raisonnement de l’interface et la transmission du canal séparé de bout en bout sur les familles installées. En profil jetable, charger une famille à la fois avec le moteur de 57de96f. Utiliser une question de calcul à température zéro, un dossier temporaire avec une référence absente de la consigne et les outils réels sans confirmation. Vérifier le texte final, l’existence du flux de réflexion, le résultat de lecture dans le transcript, l’absence de marqueur dans la réponse affichée et les jetons réellement générés. Conserver le contexte négocié et la limite de 2 048 jetons pour LFM3. Pour les gros modèles, tests fonctionnels à contexte 4 096 et même limite de sortie, sans inférence de débit à partir de ces exécutions. Faire les tests l’un après l’autre sous verrou et surveillance de pression.

### N111, premiers essais

Le premier client de test a été refusé au typage (sortie de diagnostic non prise en charge). Après correction, moteur df783d2d et paramètres du bureau, LFM3 v2 5 bpw, draft 3, contexte 262 144, calcul 503 jetons, 178 blocs, puis lecture réelle de README.md et réponse exacte ORME-729. Le dernier tour utilise 34 jetons et 10 blocs. La première tentative Qwen4 35B v3 a été interrompue par le garde de pression (niveau 4, 9,1 s). Aucun résultat retenu sur ce modèle. Poursuivre les contrôles avec le même verrou, attendre le retour à 1 et vérifier l’absence de tout compilateur concurrent. Pour Qwen4, comparer la configuration de résidence courante et les mesures antérieures avant un nouvel essai.

### N111, diagnostic de marqueurs

Nano turboderp 2,12 bpw a bien annoncé le raisonnement. La question de calcul a généré 179 jetons, mais un contrôle est resté dans les 652 caractères de réponse et le canal de réflexion est resté vide. Examiner uniquement les positions des marqueurs de structure dans les événements à la même température, en gardant la longueur et le contexte identiques. Les tokenizers déclarent les IDs 34 et 35 pour Nano, 248068 et 248069 pour Qwen4 et Cyber-Frost. Comparer les contrôles effectivement émis à ceux du gabarit.

### N111, diagnostic Nano et plan Qwen

Le client de diagnostic initial s’arrêtait au premier événement de démarrage. Après lecture jusqu’à ready, Nano high fournit un [marqueur d’ouverture au premier delta et une fermeture au delta 161](data/nano/diag-nano2.jsonl), puis une réponse contenant le résultat. Le pont non corrigé mélangeait bien les deux canaux. Pour le diagnostic Qwen4 à contexte 4 096 et limite 2 048, réduire seulement la résidence des experts en mémoire via TB_QWEN_RAM_BUDGET_MIB=10240 dans le processus de test. Le chemin long au-delà de 2 048 et son plan de chargement partiel permettent un test fonctionnel à pression plus basse. Aucun changement de poids ou de valeur par défaut installée, aucune comparaison de vitesse entre ces configurations.

### N111, diagnostic Qwen4

Avec un budget de 10 240 Mio pour la résidence des experts, les mesures du garde restent à 1. Le [rejeu du calcul](data/qwen4/diag-qwen1.jsonl) donne une seule fermeture au delta 31, à la position 103 dans la réponse affichée, et aucun contrôle ouvrant généré car il est dans la consigne. Le nombre 17 figure bien dans la réponse. Le bureau et le serveur ne transmettaient pas au moteur la variable de budget pourtant documentée. Le contrôle vérifie la transmission de cette seule clé, les 28 tests du transport et les 84 tests du serveur avec garde passent. Conserver cette limite explicite pour les prochains essais Qwen, sans modifier la quantification ni les choix de l’utilisateur. Vérifier également Muse, même corpus, force 256 et DFlash2.

### N111, parcours Muse et revalidation des trois ponts

À 4 096 et avec le profil de test initial, Muse high a donné le bon calcul avec 540 jetons, 2 230 octets de réflexion et 21 de réponse. Dans le projet, 99 jetons et 206 octets de réponse, mais aucune lecture du fichier. Aucun bloc de brouillon, car le réglage de répétition 1,05 exclut le mode glouton de Muse. Pour la suite, isoler le gabarit agent, puis tester Muse avec le profil glouton documenté, température 0, répétition 1 et présence 0. Exiger explicitement des blocs DFlash2 dans cette configuration. Ne pas interpréter ce changement de configuration comme un gain de vitesse.

Le moteur de test 2e258dd9 sépare les marqueurs par ID. Rejouer le même calcul et la même lecture depuis le bureau avec db7951d et la collecte chronologique des outils, sans changer les réglages sur Nano, Qwen4, Cyber-Frost et LFM3. Exiger une réponse lisible, une vraie lecture et son événement dans la conversation, sans balise de contrôle. Tester les coupures et les lots en plus du parcours réel.

### N111, résultats depuis le bureau avec collecte des outils

Sur le moteur a8c0db0 et la collecte 153e0fa (même contenu que les copies d’essai), 4 096 de contexte, limite 2 048, température 0, effort élevé. En projet, le fichier README.md existe seulement dans le dossier temporaire. Chaque succès ci-dessous demande une lecture terminée, la référence ORME-729 dans le transcript outil, la référence dans le texte final et un fichier inchangé. Le calcul demande 17 dans le canal de réponse et une réflexion distincte. Longueurs en octets UTF-8. Les tests de parcours ne mesurent pas la vitesse.

| Modèle | Jetons du calcul | Réflexion / réponse | Réflexion / réponse en projet | Résultat |
|---|---:|---:|---:|---|
| Nano 2,12 bpw | 179 | 601 / 36 | 225 / 8 | Deux succès |
| Qwen4 35B v3 | 61 | 103 / 100 | 84 / 8 | Deux succès |
| Cyber-Frost | 65 | 102 / 92 | 0 / 8 | Deux succès, appel direct sans texte de réflexion en projet |
| Muse Glimmer 3,0 bpw | 547 | 2 268 / 21 | 487 / 8 | Deux succès avec le correctif ATEM, 128 puis 10 blocs DFlash2 |

Budget explicite de 10 240 Mio pour Qwen4 et Cyber-Frost. Pour Muse, la variante gloutonne et le correctif du gabarit ont été testés ensemble. Ce résultat valide le chemin complet, il ne permet pas d’attribuer séparément l’écart au gabarit ou à l’échantillonnage. Contrôle complémentaire prévu sans brouillon, avec le profil de répétition 1,05, même référence et même contexte. Rejouer aussi LFM3 DFlash2 sur le chemin qui exige maintenant l’événement outil.

### N111, témoin sans brouillon et distribution des appels

LFM3 v2, 5 bpw, 262 144, largeur 3 a réussi le calcul en 503 jetons, 178 blocs, puis la lecture avec 10 blocs sur la réponse finale. Sur Muse, le retour à la répétition 1,05, sans brouillon, confirme que le correctif du gabarit suffit au parcours. 540 jetons sur le calcul et 79 sur la dernière réponse de projet, 0 bloc, fichier lu, réponse de huit octets et événement présent. Le modèle avait échoué à lire le fichier sur la même configuration avant le correctif.

Une réponse Muse adressée à l’utilisateur peut contenir un exemple ATEM brut. Le test négatif à la frontière de réception reproduit la création d’un appel en attente sans destinataire confirmé. Utiliser uniquement les contrôles du tokenizer pour attester les destinations, une invocation par segment, vérifier le nom et refuser les exemples pour user ou commentary. Les 18 contrôles ciblés du moteur et les 48 du bureau passent avec le correctif. Revalider sur le même scénario avec le moteur 6388ff45 et l’assistant. Ce test n’est pas un benchmark.

### N111, profil par défaut de Muse et contexte maximal

Les contrôles de destinataire passent sur ebd85bc et 685f545. Même calcul, même référence, mêmes longueurs et mêmes compteurs que l’essai glouton à 4 096. En revanche un modèle neuf ouvrait encore par défaut 8 192 positions et ne rendait pas le brouillon éligible. Échec reproduit au premier contrôle de limite. Pour les nouvelles sélections Muse, essayer la capacité du checkpoint, 1 048 576, température 0, répétition 1, présence 0 et largeur 15, conserver les réglages personnalisés et le choix d’activer ou non DFlash. Rejouer le parcours depuis la sélection dans un profil vierge, vérifier la capacité négociée, les propositions et blocs DFlash2, le calcul et la lecture. La longueur traitée est mesurée séparément de la capacité déclarée.

### N111, profil validé sur le moteur de test

Avec le réglage d2b9fdb depuis un profil vierge et le moteur release 6388ff45, la négociation a donné 1 048 576 positions. Calcul, 184 jetons d’entrée, 547 de sortie, 2 268 octets de réflexion, 21 de réponse et 128 blocs DFlash2. Dernière requête du projet après lecture, 1 313 jetons d’entrée, 79 de sortie, 487 octets de réflexion, 8 en réponse, 10 blocs, référence correcte. Le test exige aussi des propositions réelles et un événement read terminé. Le pic de pression mémoire observé reste sous le seuil d’arrêt. La capacité complète n’a pas été remplie. Les essais à 4 096 et à capacité maximale donnent les mêmes longueurs, sans affirmation de parité bit à bit ou de gain de débit à partir de ces seules données.

## N112 — Données des essais Muse, jusqu’au build 5

Le [premier passage](data/muse/mbspec1-live2.jsonl) et le [décodeur Blood avec brouillon](data/muse/mbspec3-bd.jsonl) fournissent les empreintes des réponses de référence, avec les limites détaillées dans la [fiche Muse](../muse-blood.md). Le [cas long corrigé](data/muse/mpbdoc4.txt) reproduit l’empreinte de Rust sans brouillon sur 4 569 jetons de contexte. Les deux matrices [1](data/muse/mbspec4-matrix1.jsonl) et [2](data/muse/mbspec4-matrix2.jsonl) ont été interrompues à cause d’activité concurrente. Le premier [essai sur les paquets](data/muse/trmp1.jsonl) est aussi rejeté pour la vitesse. Les contrôles [2](data/muse/gpu-check-trmp2.jsonl) et [3](data/muse/gpu-check-trmp3.jsonl) ne sont jamais arrivés aux vingt relevés admissibles d’affilée. Aucun modèle lancé pour ces deux contrôles. Les essais servent à contrôler les réponses et décrire la charge observée, sans gain comparatif validé entre paquets.

## N113 — Mouvement du bureau après le build 5

Point de départ `b0edae3`, bureau et bibliothèques d’interface Blood 0.0.23. Hypothèse à vérifier sur la scène réelle du bureau avec horloge simulée et texte de test, sans prendre la main sur la fenêtre ouverte. Le fondu du panneau laisse le déplacement du composeur instantané et le déroulé de la réflexion change aussi de hauteur en un saut. Comparer les coordonnées des éléments, les hauteurs et le retour au repos avant et après correction. Vérifier les clics pendant les transitions, une inversion avant la fin, les deux formats de fenêtre et la préférence de réduction des animations. Le nombre de positions simulées ne mesure pas la fréquence de l’écran.

### N113, résultat des essais de mouvement

Avant correction, un seul changement de position de plus d’un demi-point pour chaque panneau à quai et une seule variation de hauteur de la bulle. La première sonde hybride préconstruisait un dessin statique après le clic, perdant les ressorts. Elle a été remplacée par une invalidation suivie du dessin mutable du bureau. Après `2a18951`, à 60 instants par seconde simulés sur une fenêtre de 1 440 points, l’ouverture et la fermeture du panneau de gauche comptent 19 et 16 pas de plus d’un demi-point, celles du panneau de droite 20 et 17. À 820 points la zone de lecture reste fixe. La bulle de 106 à 186 points a 6 et 9 pas. Cliquer derrière une surimpression à sa première image la refermait. Le fond de garde intercepte de nouveau ce clic. L’assertion de position visait le conteneur pleine largeur et la première sonde de retour visait le mauvais parent du bouton de recherche. Corrigé pour viser la carte de saisie et le bouton dans le rail. 23/23 tests en mode gardé, 23/23 avec ASan, 23/23 avec UBSan dans des exécutions séparées, une invocation combinée ayant été refusée par le compilateur. Inspection hors écran de six rendus Metal dont trois positions intermédiaires échantillonnées explicitement. Les aperçus ne mesurent pas la cadence réelle d’affichage.

## N114 — Réparation d’un nom d’outil invalide

Sur `2a18951` et les modifications locales de reprise, comparer le cas de deux lectures valides suivies d’un nom de fonction contenant des espaces, une répétition et une réponse rétablie. Le test JSONL contrôle le protocole de manière déterministe. Contrôle fonctionnel prévu en plus sur un projet temporaire avec LFM3 v2 5 bpw, moteur du build 5, température 0, contexte 262 144, effort élevé. Demander une exploration du dossier et une réponse reprenant la référence stockée dans un fichier. Aucune commande exécutée, pas de mesure de performance sur un poste interactif.

### N114, résultats

Le premier montage jetable utilisait un mauvais espace de noms pour écrire les fichiers, rejeté par `blood check` avant tout chargement. Après correction, le moteur livré avec le build 5 a répondu au calcul en 503 jetons, puis traité « Y’a quoi ici ? Inspecte d’abord le dossier puis vérifie la référence et le jour de livraison dans la documentation. Réponds en deux phrases en français. » dans un répertoire temporaire contenant README.md, package.blood et main.blood. Un appel de liste et trois lectures terminés, aucune commande shell, référence ORME-729 et jeudi présents, aucune balise de protocole dans la réponse. Dernière requête de 732 jetons et 197 générés, 2 151 octets de réflexion au total, 265 de texte final, sans brouillon. Le modèle a bien formé ses appels durant cet essai. La réparation de l’appel invalide a été reproduite séparément avec un moteur JSONL déterministe et vérifiée en cas de répétition, d’arrêt et de réouverture. 79/79 contrôles gardés sur ce groupe, y compris le cas de la capture qui échouait avant le correctif de vue.

## N115 — Cadence de réception du chat et commandes du bureau

Base `d761a83` avec entrées de pages et survols en cours de validation, puis même scène après réglage. Dans le bureau, le délai de 25 ms est supérieur au temps entre deux images à 60 Hz. Simuler 60 échéances espacées de 16 666 667 ns sur une seconde de génération, dénombrer les sollicitations réelles de la pompe du modèle puis comparer les coûts de rendu CPU avec le même historique et les mêmes 24 ajouts Markdown. Vérifier que les activités de fond ne s’accélèrent pas et que le bureau redevient inactif. Aucune conclusion de débit modèle ni de fluidité sur l’écran physique à partir de cette simulation.

### N115, mesure et décision

Au départ, 30 lectures possibles en 60 passages d’horloge sur le flux actif, 30 en chargement ou en arrière-plan, 0 au repos. Avec 16 ms au lieu de 25 ms uniquement pendant la réponse visible, la même simulation donne 60 lectures pour le flux actif, 30 en chargement, en préremplissage, sur une autre page ou avec un menu ouvert et 0 au repos. Le coût CPU par rendu sur le test Markdown de 12 tours (24 rendus, mode release, texte de test) passe de 0,319 à 0,336 ms en médiane et de 0,693 à 0,721 ms au p95. Sur six sauvegardes, respectivement 0,516 et 0,754 ms avant, 0,542 et 0,778 ms après. Ces faibles différences ne démontrent pas un gain par image. Le flux actif peut demander davantage de travail CPU par seconde. Conserver pour la granularité du flux. La scène ne mesure ni les délais système réels, ni la présentation Metal, ni les jetons par seconde. Commande depuis desktop avec `TRELLIS_STREAM_TIMING=1 BLOOD_NO_VERDICT_CACHE=1 blood test app/shell/motion_tests.blood app/engine/streaming_tests.blood -k "display cadence" -k "Markdown history" --frozen --release --timeout 120 --show-output`. Les 550 tests du bureau passent sous garde sans nouveau diagnostic de lint.

## N116 — Continuité du rail sous les commandes macOS

Base `3127aee0` (build 6). La capture à l’échelle 2 montre une découpe horizontale à 36 pt car le bouton vert se termine vers 69 pt et le rail à 56 pt. Hypothèse de rendu, sans objectif de performance : loger les trois boutons sur le même matériau, garder le trait continu en ouverture, préserver le flou, les onglets, les zones cliquables et la place pour écrire. Tester un rail de 80 pt, centre des icônes près du bouton jaune à 39 pt, géométrie réelle dans les deux thèmes, fenêtre de 640 à 1440 pt, panneau replié, ouvert et en mouvement. Refaire le contrôle N113 avec ce bord déplacé, vérifier le rendu hors écran et le paquet installé.

### N116, mesure et décision

Deux échecs reproduits sur le build 6 (56 au lieu de 80 pt et début du trait à 36 au lieu de 0). Le rendu intermédiaire à 83 ms sur fenêtre de 820 pt a aussi révélé la conversation visible à travers l’historique. Reporter le fondu sur le seul voile a d'abord rendu la zone de fermeture cliquable à l’instant zéro (1 échec sur 33). Le fondu utilise maintenant l’opacité du voile et conserve la protection d’entrée. À 820 et 1 440 pt, le trait est continu à chaque échantillon de la simulation (46 par direction, pas de 16 666 667 ns). Le test des cinq tailles 640 à 1 440 pt couvre aussi le composeur. AppKit hors écran, fenêtre standard sans barre d’outils, bornes réelles de ses trois boutons 9–23, 32–46, 55–69 pt sur x et 9–23 pt sur y, trait à x = 79, écart de 10 pt. Captures bureau clair et sombre, 33/33 tests avec chacun de `--guard`, `--asan`, `--ubsan` et 550/550 sur le bureau Blood avec gardes. `blood lint` garde son statut non nul avec les mêmes 1 629 avertissements et 1 963 conseils que le build 6, comparaison sans numéros de ligne. Validé pour le rendu et les interactions échantillonnées. Le fond réel dépend du bureau et du réglage d’accessibilité. Aucun gain de fréquence d’affichage revendiqué.

## N117 — Synchronisation de la largeur envoyée à AppKit

Base `33324185` (code du build 7 `acc44107`), Blood 0.0.23. N116 vérifie le trait et les positions de mise en page. Le rapprochement de la fenêtre a cependant lieu avant l’échantillon de l’animation, dans la boucle `run_window`. Vérifier une hypothèse distincte : le champ du paquet natif `sidebar_w_milli` pourrait conserver la largeur antérieure alors que le trait avance. Rejouer les décisions de la boucle standard avec fenêtre Blood hors écran, contrôler les arguments réels de présentation, le trait et la largeur d’historique à 820 et 1 440 pt pour ouverture et fermeture. Couvrir les modes de réduction de transparence et d’animation et le retour aux pages pleines. En cas d’écart, aligner la largeur dans le chemin de dessin et rejouer les contrôles du bureau. Mesure géométrique en points, sans inférence ni estimation du débit vidéo.

## N118 — Continuer un tour après une erreur locale d’outil

Base `33324185` (build 7). Le dernier appel de la capture tente de lire un exécutable Mach-O arm64 de 1 138 594 octets comme du texte. Le lot appelle `finish_turn` sans conserver les résultats précédents. La voie d’un appel unique perd également l’erreur détaillée. Reproduire sur des fichiers synthétiques jetables, sans exécuter le fichier en échec. La [boucle Pi](https://github.com/earendil-works/pi/blob/main/packages/agent/src/agent-loop.ts) et son [outil de lecture](https://github.com/earendil-works/pi/blob/main/packages/coding-agent/src/core/tools/read.ts) servent de références pour le retour par outil, la reprise et les limites de lecture. Conserver les protections locales, l’ordre des appels et le statut des opérations. Tester lecture seule et lots mixtes, interruption, réouverture, permission et chemin refusés, saturation de contexte, réponse vide ou tronquée et répétition. Vérifier les retours du pont et le rendu de la bulle, puis essayer sur un moteur réel si disponible. Le test vise la correction du parcours, sans promesse de débit.

### N117, mesure et décision

Le témoin injecte les poses dans le vrai chemin de dessin et lit `ui.engine.ShellCore.present_args` avant tout envoi à AppKit. À 60 Hz simulés, en ouverture et fermeture, à 820 × 720 et 1 440 × 720, le bord natif du build 7 s’écarte de plus de 0,51 pt sur 35 des 53 images pour chaque taille. Maximum 32,9871 pt. Après actualisation de `sidebar_w` dans le même dessin que l’échantillon du ressort, 0 des 53 images au-delà de 0,51 pt. Maximum 0,003754 pt, inférieur au pas d’encodage 1/256 pt. Le retrait de cette affectation fait échouer le contrôle. 34/34 tests du périmètre bureau et panneaux avec `--guard`, y compris réduction des animations, transparence coupée et thème Graphite. Résultat retenu. L’horloge et la fenêtre de test ne mesurent ni la fréquence du moniteur ni les délais du compositeur macOS.

### N118, résultats du pilote et des outils

Trois tests rouges sur la base de départ. Le pont interrompait le tour à la première lecture binaire, perdait les résultats du lot après une commande et laissait démarrer une écriture malgré un transcript invalide. Après la classification des erreurs de lecture (`8bf35c8`) et la mise en commun de la validation, de l’exécution et de la reprise, 203/203 tests du périmètre agent, moteur, affichage, capture et bureau sous garde. Sous-ensemble de 63/63 sous ASan et de 63/63 sous UBSan. Le premier essai de compilation a révélé un tableau de taille fixe et une vue locale sans durée de vie suffisante. Les résultats sont dorénavant possédés. Aucun diagnostic supplémentaire dans le lint global, dont le code retour reste 1 avec 1 621 avertissements et 1 934 conseils.

Le faux pont local vérifie les sorties conservées autour d’un binaire, une seconde erreur isolée, un événement obsolète, une réponse finale en trois requêtes et la réouverture. Le vrai processus de test écrit un seul octet dans le dossier temporaire, y compris après un nouvel appel au pilote et le rechargement. Un code de sortie 7, une modification sans empreinte, une lecture hors projet et une réponse MCP en échec sans texte gardent chacun un état distinct. Les limites de 4 096 messages, 1 Mio sérialisé et huit appels sont testées séparément. La limite de stockage retire uniquement des échanges entiers. Ce contrôle ne couvre pas une panne de machine au milieu d’une écriture.

### N118, contexte et essai réel de reprise

Après `44258d9`, le test de la bulle compacte et dépliée passe sur 25 cas ciblés. Vérification visuelle sur des scènes synthétiques en 820 × 600 et en fenêtre large, dont le thème clair. Les diagnostics affichés proviennent d’une liste locale. Le pilote de contexte conserve le dernier appel avec un résultat par outil. Le premier passage des 210 tests avec garde réussit et le contrôle de 72 cas, huit longueurs de lot par neuf budgets, réussit aussi dans la VM. Le message d’élagage des anciennes sorties ne suggère plus de rejouer une commande.

Essai réel prévu sur cette base + le nouveau test `TB_AGENT_RECOVERY=1` avec le moteur du build 7 inchangé, LFM3 v2 5 bpw, réflexion élevée, température 0, contexte demandé 262 144, plafond 2 048, sans assistant. Utiliser uniquement le fichier binaire synthétique et deux textes dans un projet temporaire. Vérifier les trois lectures dans l’ordre, la raison du deuxième échec, la référence et le jour extraits, l’absence d’octets du binaire, de balisage ou d’abandon. Ne pas mesurer le débit.

### N118, résultat sur LFM3

Essai réel réussi avec le rendu du prompt de `f5b94a4`. Une question en français sans projet précède le tour agent. LFM3 émet exactement trois lectures. `build/results.txt` réussit, `build/probe` reçoit le diagnostic binaire, puis `README.md` réussit. La réponse contient AZUR-316, ORME-729, « jeudi » et « binaire ». Le transcript reçoit le diagnostic, le marqueur synthétique reste absent du texte et du transcript, le moteur reste prêt sans redémarrage. Le dernier passage compte 787 jetons en entrée et 328 générés. Un seul essai, aucune conclusion statistique. 46/46 tests ciblés sous ASan, dont la correction `567f80e` d’une attente d’aperçu bloquée si la sauvegarde échoue, vérifiée sans démarrer WebKit.

### N118, cas de bord à poursuivre sur `567f80e`

Vérifier le chemin des éditions autorisées de plus de 1 Mio face au plafond du transcript et le comportement de la garde de répétition lorsque deux sorties identiques comportent des chemins de journal temporaires distincts. Reproduire sur des données jetables. Tester aussi le cas où le moteur répond sans texte après un outil, ou quand sa limite coupe un appel. Ne pas relancer un effet de bord par défaut.

### N118, vérification des grandes propositions et des répétitions

Deux régressions reproduites sur `d12da42`. Une écriture autorisée de 1 200 000 octets était refusée par le plafond JSON de 1 Mio et la garde comptait 1 au lieu de 3 sur une commande identique placée avant une lecture en erreur, chaque journal portant un nouveau nom. La proposition reste complète jusqu’à l’écriture sur le disque et seule sa trace est réduite. Les résultats des commandes sont comparés avant l’ajout du nom de fichier temporaire. 10/10 sous garde après correction. La couverture supplémentaire des trois dialectes et d’un lot mixte refusé porte le sous-ensemble à 30/30 sous ASan, puis à 30/30 sous UBSan après le dernier ajustement de signature. Lint global à 1 616 avertissements et 1 922 conseils sans diagnostic supplémentaire sur le build 7. À compter de la demande de réserver le GPU, tests locaux CPU uniquement à faible priorité.

### N118, interruptions et limite explicite

Sur `ad0c2fd`, trois cas échouent. Un pont jetable qui marque une commande syntaxiquement complète comme coupée à la limite du modèle crée le fichier témoin. Une réponse vide après l’utilisation d’un outil ne produit pas de relance. Une limite atteinte ne laisse pas non plus de relance si la réponse finale est vide. Objectif de la correction, une seule requête corrective par étape, partagée entre les causes, avec outils toujours coupés quand la limite est atteinte. Pour un mauvais nom contenant une commande, conserver en outre le plafond d’une correction par tour complet. Une première version réinitialisait aussi ce dernier budget après un appel valide, défaut reproduit et corrigé. Les 31 contrôles ASan et 39 UBSan passent ensuite. La première suite complète sous garde signale 2 erreurs sur 585. Une requête supplémentaire partait après une nouvelle proposition d’outil au-delà de la limite explicite d’un tour. Cette variante est rejetée. Un test de fermeture du transport reçoit également `term` au lieu de `finished`.

## N119 — Fermeture du transport pendant une sortie volumineuse

Source du transport inchangée depuis le build 7 dans `73140db`. Rejouer le test existant sous garde, priorité CPU 19, sans modèle ni GPU. Le processus enfant reçoit EOF et écrit 20 000 lignes avant de terminer. L’attente fixe de 5 ms entre deux vidages non bloquants pourrait épuiser le délai de 2 s sous contention. Mesurer la fermeture et vérifier le marqueur de fin. Ne pas augmenter le délai de grâce ou supprimer le test. Comparer un intervalle plus court uniquement après réception de données et conserver une pause quand la sortie est vide. Vérifier également l’escalade pour un processus qui ne se termine jamais.

### N118, vérification bornée de la boucle

Le script `tools/proofs/verify_agent_batch.sh` introduit en `73140db` extrait les prédicats du pilote Blood et refuse les changements de forme non reconnus. Sous CBMC 6.11.0, les 25 propriétés passent, les 32 témoins sont atteints et la mutation qui reprend i au lieu de i + 1 donne le contre-exemple attendu. La boucle est bornée à huit appels et le déroulage à neuf. Les vérifications de droits et d’identité sont des prédicats. Le progrès suppose une autorisation stable et la fin des processus enfants. La preuve ne porte ni sur les effets réels, ni sur plusieurs réponses du modèle. La passe locale de `check_results.py bounded` valide les 19 scripts, 4 904 propriétés et 413 objectifs de couverture. Les six régressions du lecteur de rapports passent sous Python 3.9 et 3.12. ShellCheck, Ruff et mypy passent pour les nouveaux fichiers et modifications concernés.

### N118, validation des paramètres avant exécution

Ajouter aux cas de reprise un nom d’outil absent du registre et une commande mal formée. S’assurer que le modèle ne reçoit qu’une possibilité de correction, qu’un lot invalide ne déclenche aucun effet, que le mode Plan et les refus explicites restent prioritaires et qu’un nom inconnu ne se transforme jamais en commande.

### N119, résultat et décision

Les [16 fermetures chronométrées](data/transport/graceful-eof.jsonl) alternent A B B A quatre fois dans le même exécutable de test. Chaque enfant écrit 2 120 000 octets après EOF. Avec A, pause fixe de 5 ms, 0/8 terminaisons propres. Les huit marqueurs indiquent `term`, médiane 2 174 ms, étendue 2 059 à 2 203 ms. Avec B, pause de 1 ms après une lecture positive et 5 ms au repos, 8/8 marqueurs `finished`, médiane 856 ms, étendue 808 à 904 ms. Ces durées incluent les étapes postérieures au délai de grâce, dans les conditions de priorité réduite de cet essai. Les 29 tests de transport sous garde passent, notamment la fermeture répétée, la sortie sous pression et un tube non bloquant testé à vide, après écriture, après vidage puis après EOF. Option B retenue sans changement du délai de 2 s ni de l’escalade des signaux. La mesure porte sur le processus de test, pas sur un modèle en cours de génération.

### N118, validation finale des reprises sur `d030c3c` et correctifs du pilote

Les appels tronqués à la limite du modèle sont rejetés en entier. Un mauvais nom, une opération absente du registre ou des paramètres bash mal formés peuvent entraîner une correction par tour complet. Une seule nouvelle demande au modèle par étape couvre aussi une réponse vide après un outil ou un lot tronqué. Un appel refusé par la politique du projet reste refusé. Les verrous de répétition et de nombre de tours restent actifs pour le dernier message. Les tests de non-régression couvrent les trois syntaxes et quatre familles, les retours tardifs, l’arrêt utilisateur, les exemples cités, un marqueur de commande qui ne doit jamais être créé et la conservation des résultats précédents.

Sur CPU en priorité basse, Blood 0.0.23, `blood check --frozen` réussit. Les neuf fichiers ciblés passent 89/89 sous garde, 89/89 avec ASan et 89/89 avec UBSan. `blood test app/ --frozen --guard --timeout 240` donne 587/587, zéro test ignoré par le lanceur. Cela comprend N119 et la correction du tour de trop. Les parcours optatifs d’inférence restent désactivés pour cette suite. Aucune nouvelle inférence ou capture. Le lint reste en échec sur les diagnostics existants, 1 613 avertissements et 1 918 conseils contre 1 629 et 1 963 sur le build 7, sans nouveau diagnostic après normalisation des positions. L’extraction du pilote passe également les 25 propriétés et 32 témoins de N118, avec rejet de la mutation. CrossHair confirme 27 contrats sur 9 cibles et Z3 valide les comparaisons et rangs sur 136 couples taille et indice.

Dernier contrôle de frontière prévu avec la suite d’intégration. Reproduire sur des fichiers temporaires les sept premières lectures réussies puis la lecture binaire à la huitième étape, exactement à la limite par défaut. Vérifier le contenu de la demande finale et la réponse enregistrée.

### N118, huitième lecture et réponse finale

Sur `8ec3530`, le pont de test créé dans un répertoire temporaire demande une lecture par étape. Il vérifie la présence des sept marqueurs de texte dans l’ordre, puis du diagnostic binaire de `build/probe`, avec retrait des outils et sans émission du contenu du binaire. La neuvième requête est celle de la réponse finale. L’enregistrement et la réouverture préservent les huit lignes et le message sans autre exécution. Le premier test passe sous garde. Lors de la mise en commun de deux scénarios, le vérificateur de types a signalé un cas `std.sys.Nonzero` manquant pour le processus de préparation. Après propagation explicite, `blood check --frozen` puis 12/12 dans `app/engine/agent_recovery_tests.blood` sous chacune des trois options `--guard`, `--asan` et `--ubsan` réussissent. Décompte de lint inchangé.

Pour la qualification du build 8, compiler un clone isolé de l’intégration et contrôler le bureau, le serveur, les données de référence, la signature et l’image disque sans exécuter l’application. Reprendre l’icône du build 7 dont la source reste inchangée. Les tests de moteur et de rendu physiques sont exclus de ce passage.

### N117 à N119, qualification du build 8

Le candidat `f0a44b82` de Blood est intégré à Trellis `fdce143f`. Le clone isolé a compilé le bureau, le serveur et le moteur avec Blood 0.0.23 et les dépendances épinglées. Validation locale sur CPU en priorité basse, sans lancement de l’application.

- 589/589 tests du bureau sous garde, 101/101 du serveur, 11/11 de la mise à jour sous ASan, 11 tests du paquet et 4 tests couvrant les 91 fichiers de référence. Les tests optatifs avec matériel et poids réels restent désactivés dans ces suites. Les 12 scénarios de reprise, dont la réouverture, passent sous garde, ASan et UBSan.
- Les trois exécutables de l’application signée localement ne lient que des bibliothèques système, 30 dépendances au total. Comparaison exacte des exécutables après montage en lecture seule et après installation à 20 h 14 UTC. Le code du moteur et du serveur est identique au build 7, les différences de fichiers se limitent à l’identifiant Mach-O et à la signature. L’icône du build 7 est réutilisée. Les cinq polices générées diffèrent uniquement par l’horodatage et la somme de contrôle.
- Image disque locale `Trellis-Blood-v0.1.0-b8-Apple-Silicon.dmg`, 11 969 656 octets, SHA-256 `d7bd9c1c3813e2fe874b801736b4a712e7179f6efdadfbf12f6588d477ce7ee5`. Exécutable `trellis`, 6 395 440 octets, SHA-256 `2d3b2455b380dc5aa17c866d0f43ea9f053854438dfbd937ebdb31d04019cd72`. L’image est destinée aux essais locaux. Aucune version n’a été publiée.

Commandes sur le clone d’intégration après vérification des verrous et chargement des paquets, dans le contexte des répertoires correspondants. `make -C desktop bundle audit`, `make -C server check test verify-vendor`, `blood test app/ --guard --timeout 240`, `blood test app/updater --asan --timeout 120`, puis `python3 -B -m unittest discover` avec `-s desktop/packaging` et `-s tools/reference`. `codesign --verify --deep --strict` et `bash tools/ci/check_dmg.sh` réussissent. Les commandes de création, montage et démontage de `hdiutil` signalent une dépréciation sur le système de validation. L’image se démonte correctement. Le build 7 est conservé comme sauvegarde. Ces vérifications n’évaluent ni le débit ni le rendu du build 8.

Extension du contrôle CI dans `a54f37b` pour faire passer sous ASan et UBSan les lectures en erreur, le contexte, la correction d’appel, la reprise et la continuation. `actionlint` 1.7.12 et les quatre tests de `tools/build/test_ci_suite.py` réussissent. Les neuf cibles de la commande existent.
