# Flash SSD · LES et prélecture — 2026-10-19

[Journal du mois](../2026-10.md) · [Recherches](../README.md)

### FLASHSSD-2026-10-19-30 — LES exact inter-couches, budget RAM inchangé — préenregistré

Demande utilisateur : tester les idéesLES, OFF avantMTP, viser15tok/s sans RAM/swap excessifs et pousser tout gain validé. Relusopti,13/14/17/21/27 et28B ; aucune relance inchangée. Source retenueHC20/23292112, HEADfb782d98, H7a9a2120 immuable. Source primaire OpenBMB/llama.cpp-omni a64932ec615e1463158129feaf2f0752d0c07a2e (docs/les, qwen35moe.cpp etllama-moe-slot.cpp). Contrairement27 (partagé dans la même couche), prédire les experts deL+1 avec son routeur résident et l’entréeMoE couranteL ; ne modifier ni route réelle ni ordre de réduction.

Portée : SsdMoe, Layer/FlashNext forward etverify_pair, ExpertCache pour admission spéculative sans fausse fréquence de demande. Construire prédictions et routes réelles dans une soumission commune ; après construction de la sortieMoE courante, la soumettre puis remplir les slots deL+1 de façon synchrone, pendant son calculGPU. Réutiliser lecteurs4/preadv et banques existantes ; aucun worker/payload/cache supplémentaire. Drainer le dernier graphe deL+1 avant écriture, protéger la cohorte, invalider les réservations après échecI/O ; une prélecture échouée ne doit pas produire un fauxhit. Seuil expérimental MLXL3_SSD_LOOKAHEAD_DEPTH=0..10 (défaut0), union bornée de1/2lignes, aucune prélecture dans la têteMTP résidente. Les prédictions manquées suivent le chemin exact normal. Les erreursGPU ne sont pas masquées. Les compteurs de lecture doivent inclure les octets spéculatifs.

Qualité avant vitesse : testsCPU admission/doublons/bornes/erreurs/aging sans inflation LFU ; Kani sur le vrai cache et tentative cheminMLX, limitesconcurrence/GPU explicites. OraclesMoE90paires et préchargements corrects/faux/répétés/échecs/reprises/petitscaches ; oracle modèle16positions/touslogits/états etheld, commitsMTP etbridge budgets1/2/3/17/refus/annulations. Mutation d’invalidation ou de sélection détectée puis restauration. Fmt/Clippy strict/buildMLXchat, suitesCPU/release, CI PR+push inspectée. Pas de vitesse avant parité numérique, cardinalités/finitude etabsence de testsvides.

Crible OFF seulement : profondeurs2/4/8, H0 témoin, MAIN/HOLD, une chauffe64+une mesure64/processus ; ordreH-C2-C4-C8-H parprompt, aucun gain définitif sur ce crible. Modèle65c89531/EXL3 2,05bpw, M5/24Gio, MLX0.32.2 à revérifier ; cache5Gio89slots, allocator512Mio/readers4/overlap1/ctx4096. Fig er alimentation observée (batterie actuellement64%) pour toute campagne, réserve5%, aucunbuild/proveur/autremodèle. Hash/texte64 historiques exacts, ratio/complétude/fin desprocessus contrôlés, picC≤H+256Mio etswapouts≤256Mio/bras. Choisir profondeur ayant meilleure moyennegéométrique OFF surlesdeuxprompts, seulement si≥1% danschaqueprompt contre moyenne des2témoins et témoins dérive≤5% ; sinon rejeter ce prototype sans relance pourbruit. Le crible retenu passe ensuite les contrôlesMTP avantmesureMTP.

Confirmation séparée du candidat retenu : nouveaux témoins, OFFpuisMTP, MAIN/HOLD×H-C puisC-H (16bras), chauffe128+3mesures128 (127decode), chaquepaire≥1%, étendue≤3points/cellule, intra-brasmax/min≤1,25, surpluspic/swapouts≤256Mio. Textes/hash128/préfixes64 etcompteursMTP exacts. Arrêtaprès8siéchec, immédiatsurqualité/power/mémoire/dérive,360s/bras, enfantsdrainés/joints. Aucun mélange des résultats13/20/27/28, ni addition des gains. Sources/binaire/env figés avant chaquephase, journal àjour après chaqueessai. Prototypelocal30 seulement, gainnonmesuré.

- 30 fmt : **passed**, opt-30-les/checks.json/log ; avant vitesse.

- 30 clippy : **passed**, opt-30-les/checks.json/log ; avant vitesse.

- 30 cpu : **passed**, opt-30-les/checks.json/log ; avant vitesse.

- 30 release-suite : **passed**, opt-30-les/checks.json/log ; avant vitesse.

- 30 build : **passed**, opt-30-les/checks.json/log ; avant vitesse.

- 30 checkpoint absent : recherche dansmodels/cachesHF/desktop etSpotlight ne trouve queoQ3/27B. Utilisateur autorise explicitement retéléchargement ;371Gio libres. RestaurationHFCLI révision65c89531 verscheminhistorique,2workers, XET4ranges/worker pour bornerRAM. AucunGPU/benchmark pendant téléchargement ouhashes ; download.json/log.

- 30 kani-cache : **unverified**, opt-30-les/checks.json/log ; avant vitesse.

- 30 kani-mlx : **unverified**, opt-30-les/checks.json/log ; avant vitesse.

- 30 mutation LFU : [{'stage': 'mutant', 'command': ['cargo', 'test', '--locked', '--no-default-features', '--features', 'chat', '--lib', 'flash_support::tests::prefetch_reserves_exact_slots_without_counting_predictions_as_demands', '--', '--exact', '--nocapture'], 'exit_code': 101, 'expected_outcome_observed': True, 'seconds': 2.1875473330001114, 'reaped': True}, {'stage': 'restored', 'command': ['cargo', 'test', '--locked', '--no-default-features', '--features', 'chat', '--lib', 'flash_support::tests::prefetch_reserves_exact_slots_without_counting_predictions_as_demands', '--', '--exact', '--nocapture'], 'exit_code': 0, 'expected_outcome_observed': True, 'seconds': 1.6158193340015714, 'reaped': True}] ; source restaurée dansfinally, preuve du contrôle des fausses fréquences, aucun débit.

- 30 contrôlefinal fmt : **passed**, final-checks.json/log. Parser strict inclutUnicodeinvalide ; CPUcacheinchangé depuis88tests etmutationdétectée.

- 30 contrôlefinal clippy : **passed**, final-checks.json/log. Parser strict inclutUnicodeinvalide ; CPUcacheinchangé depuis88tests etmutationdétectée.

- 30 contrôlefinal release-suite : **passed**, final-checks.json/log. Parser strict inclutUnicodeinvalide ; CPUcacheinchangé depuis88tests etmutationdétectée.

- 30 contrôlefinal build : **passed**, final-checks.json/log. Parser strict inclutUnicodeinvalide ; CPUcacheinchangé depuis88tests etmutationdétectée.

- 30 contrôlefinal crosshair : **unverified**, final-checks.json/log. Parser strict inclutUnicodeinvalide ; CPUcacheinchangé depuis88tests etmutationdétectée.

- 30 harnais :100tests des pilotes/bridge/mémoire/processus passent en17,49s ;16frontières/erreurs et200casdéterministes de sélection du crible passent, RuffF/E9 etASTdeformatage identiques. CrossHairabsent confirmé (final-crosshair.log), pasdepreuvePython. AucunGPU avantcheckpointrestauré.

- 30 revue avant toute inférence : éviter une soumissionGPU etun drain deL+1 quand toutes les prédictions sont déjàenRAM. Vérifier les hits par lecture seule du cache avant async_eval/prefetch ; conserver soumission avant réservation dans les casfroids pour éviter la faille27. Aucun résultatGPU/vitesse du premiercode à conserver ; source-v1.patch/initial-identity.json archivés. Requalifier le candidatfinal, aucun changement de critères.

- 30 contrôle candidatfinal fmt : **passed**, retained-checks.json/log.

- 30 contrôle candidatfinal clippy : **failed**, retained-checks.json/log.

- 30 lint du candidatfinal : collapsible_if sur la garde all-hot ; diagnostic conservé dansinitial-retained-clippy.log, fusion des conditions sans changer le comportement. Reprise des contrôles affectés.

- 30 contrôle candidatfinal fmt : **passed**, retained-checks.json/log.

- 30 contrôle candidatfinal clippy : **passed**, retained-checks.json/log.

- 30 contrôle candidatfinal cpu : **passed**, retained-checks.json/log.

- 30 contrôle candidatfinal release-suite : **passed**, retained-checks.json/log.

- Révision30 **avant toute mesureGPU** pour respecter l’ordre utilisateur et pousser dès validation : confirmations regroupées par mode, huitbrasOFF (H-C puisC-H surMAIN/HOLD), puis huitbrasMTP. Chaque mode exige toutes ses paires≥1%, étendue≤3points/prompt, limitesmémoire/swap etparité128inchangées. Le gain d’un mode est publiable dès sa confirmation complète, comme option expérimentale défaut0 ; il ne valide pas l’autre mode ni un gain par défaut. Pas de somme des gains. Nouveauxtémoins etalimentation figée au démarrage (Mac passé sursecteur pendant téléchargement, déjà autorisé par l’utilisateur), arrêt immédiat si elle change. BaselineH20 etbinairesfinals immuables ; benchmarks seulement après téléchargement/hash/qualité et arrêt des compilations/proveurs.

### FLASHSSD-2026-10-19-30M — LES sur vérification MTP si cribleOFF non favorable — préenregistré conditionnel

Si aucune profondeur ne passe le cribleOFF30,30OFF reste rejeté/nonconcluant sans relancecandidateOFF. Tester tout de même profondeur4 enMTP pour répondre à la demande : le calcul de deuxlignes donne une fenêtre de recouvrement différente et une union de routes plus large, hypothèse distincte du cribleOFF. Réutiliser la qualité numérique déjàacquise sur0/2/4/8/10 etles mêmesbinaires ; aucun résultatMTP encore connu. Créer auparavant deux oraclesH20OFF128 MAIN/HOLD (une chauffe+une génération parprompt), pourparitécomplète seulement, sans candidat ni gainOFF.

Puis huitbrasMTP, H-C/C-H, MAIN/HOLD ; chauffe128+3mesures128/127decode parbras, même5Gio/512Mio/readers4/overlap1/ctx4096, nouvellesbaselines etalimentationidentique avant/après. ToutespairesMTP≥1%,étendue≤3points/prompt,ratio≤1,25,surpluspic/swapouts≤256Mio, textes/hash128 etcompteursMTPidentiques. Qualité/power/mémoire/dérive : arrêtimmédiat,360s/enfantsjoints. Si validé, publier explicitement le gainMTP optionnel seulement ; aucun gainOFF ou15tok/s implicite. Sinon archivage/retrait. Ce protocole n’abaisse aucun seuil30 etn’efface pas unéchecOFF.

- 30 restauration checkpoint : **verified**, download.json/log etcheckpoint-restored-hashes.json ; durée976.8320739269257s.

- 30 contrôle candidatfinal build : **passed**, retained-checks.json/log.

- 30 contrôle candidatfinal kani-mlx : **unverified**, retained-checks.json/log.

- 28 qualité les-full-state : **passed**, swapouts+0octets ; quality.json/log.

- 28 qualité ssd : **passed**, swapouts+0octets ; quality.json/log.

- 28 qualité flash_attention_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 28 qualité flash_components_match_reference_on_identical_inputs : **passed**, swapouts+0octets ; quality.json/log.

- 28 qualité flash_hc_write_matches_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 28 qualité flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; quality.json/log.

- 28 qualité flash_mtp_head_matches_reference_and_cache_only : **passed**, swapouts+0octets ; quality.json/log.

- 28 qualité flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; quality.json/log.

- 28 qualité flash_norms_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 28 qualité flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; quality.json/log.

- 28 qualité flash_ple_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 28 qualité flash_projections_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 28 qualité flash_qsa_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 28 qualité held : **passed**, swapouts+0octets ; quality.json/log.

- 30 qualité : contrôleLES complet0/2/4/8/10 etcommits1/2 passe20,19s ;4testsSSD (dont90paireshistoriques et30casLES) et11Qwen+held passent. Swapouts+0octet surces14processus. Bridgeencours, aucunevitesse encore. Identitéfinale C282dd788/testsa52982dd ; DLibrestaurée/hash10fichiers exacts en976,83s.

- 28 qualité bridge : **passed**, swapouts+0octets ; quality.json/log.

- 30 vérification approfondie avantvitesse : ajouter un oracle explicite pour8prédictions toutesfausses, choisies horsdes10routesréelles, puis exécutionexacte. Modification limitée au modtests ; préfixeproductionbyte-identique. Recompiler seulement les tests puis répéter le moduleSSD affecté après fermeture du bridge ; autres contrôlesnumériques inchangés. Identitéqualitéinitiale conservée.

- 30 oracle renforcé :4testsSSD repassent avec8prédictions explicitement horsroutes, préfixeproductionSHA88e85ef07598cb9e1f0af315705faac9cc04d09d7f4a1ea1616d15e990c537ea inchangé. Nouveau binairetests 0332ce2c0520d363bb1e13b65c5839db4971a0dd00659d860b9289d9d7d93e92 ; moteur282dd788 conservé. Cinq configurationsCLIinvalides (11/négatif/NaN/vide/nonUnicode) refuséesavantready, enfantsjoints. strengthened-checks.json etinvalid-depth.json ; pasde nouvelle vitesse.

- **30 correction validée avantvitesse** :15processus/17testsRustphysiques+bridge247,11s passent avec0octet de swapouts ;4testsSSD répétésaprès renforcement passent. Sourcesproduction inchangées/testseuls précisésdansidentity.json ; C282dd788 immuable. Tousenfantsjoints, téléchargements/proveurs/compilations finis. Lancement du cribleOFF secteur, profondeur2/4/8, cache5Gio89slots etallocator512Mio ; pre-speed.json.

### FLASHSSD-2026-10-19-31 — répartition LES du cache entre couches, somme fixe — préparation statique seulement

Autre pisteLES, distincte de30 : répartir les4272slots (48×89,5Gio) selon la localité des différentes couches, sans prédictionsGPU supplémentaires. SourcesOpenBMB a64932ec, qwen35moe.cpp lignes66–82 etmoe-slot fenêtresparcouche. Relus13 : les répartitions18/25 de l’ancien projet oQ3 restent négatives ; raison nouvelle : checkpointEXL3 2,05bpw,512experts/top10,cacheLFUvieilli etmatricesréférence actuels, profils indépendants plutôt qu’un budget accru. Risque de suradapter la répartition à une conversation ; garder MAIN/HOLD pour l’évaluation, calibration surun troisièmeprompt fixéavantcapture.

Pendant30 : seulement lecture etpréparation horscheckout ; aucunGPU, compilation ouproveur31, etaucun source/runtime30 modifié. Aprèsclôture30, baseline = code retenu identifié ; isoler31 de la prélecture30 si nonvalidée, aucun cumul de gains.

Capturecalibration prévue : promptunique « Explain the difference between CPU caches and virtual memory. Give a numerical example. », templatechat/thinkingOFF,128tokensgreedy aprèsprefill, cacheuniforme89 etlookahead0. Enregistrer chaque10IDs×48couches surprefill+décodage, tokens/logitsfinaux/étatsfinis etnonvides, shapeIDs0..511 distincts ; vérifier texte/hash128 contre le vrai bridge du moteurH20 surle mêmeprompt. Diagnostic seulement, pasgain dedébit. Réutiliser ExpertCache réel enmodeCPU pour simuler les courbesmisses par couche/capacité, sansMLX ; allouer parquanta4 au plus4272slots, min20/max512. Préenregistrer l’algorithme exact et figer leprofil avant toute vitesse ; aucune sélection deprofil àpartir desrésultatsMAIN/HOLD. Si courbe ne suggère aucune baisse de lectures, arrêter sansmacro.

Portée minimale envisagée : parseur48capacités etcontrat somme≤48×budgetuniforme dansFlashNext::from_checkpoint ; mêmeSsdMoe/lecteurs/kernels etaucunpoidssupplémentaire. TestsCPU bornes/overflow/parse/48couches etKani réel sanshypothèses indues ; oracles15/16positions+MTP/SSD/bridge avantvitesse. Profil immuable, sommebytes contrôlée, erreurrefuséeavantallocation. FullOFF puisMTP avec nouveauxH/C etcritères30 inchangés (128tokens, chauffe+3répétitions,8bras/mode, chaquegain≥1%,étendue≤3points, picsurplus/swapouts≤256Mio). Alimentationfigée, pasdebuild/proveur/autreinférence pendantmesures, enfantsbornés/joints ; pousser uniquementgain confirmé. Aucun31 capturé/prototypé/mesuré àcetteétape.

- 30 crible MAIN-0-depth0 : **validated**, 8.366342760829367tok/s, swapouts+0octets ; screen/execution.json.

- 30 crible MAIN-1-depth2 : **validated**, 7.885277802180106tok/s, swapouts+0octets ; screen/execution.json.

- 30 crible MAIN-2-depth4 : **validated**, 6.723986696538955tok/s, swapouts+0octets ; screen/execution.json.

- 30 crible MAIN-3-depth8 : **validated**, 7.281775552809914tok/s, swapouts+0octets ; screen/execution.json.

- 30 crible MAIN-4-depth0 : **validated**, 8.304659373446171tok/s, swapouts+0octets ; screen/execution.json.

- 30 crible HOLD-0-depth0 : **validated**, 8.249245632216724tok/s, swapouts+0octets ; screen/execution.json.

- 30 crible HOLD-1-depth2 : **validated**, 7.354523726972006tok/s, swapouts+0octets ; screen/execution.json.

- 30 crible HOLD-2-depth4 : **validated**, 8.281863043282806tok/s, swapouts+0octets ; screen/execution.json.

- 30 crible HOLD-3-depth8 : **validated**, 7.7439437942101tok/s, swapouts+0octets ; screen/execution.json.

- 30 crible HOLD-4-depth0 : **validated**, 9.151961844219434tok/s, swapouts+0octets ; screen/execution.json.

- **30 crible terminé : screen_complete**, profondeurretenue=None ; screen/result.json. Aucun gain définitif avant confirmation.

- Révision avant mesuresMTP le2026-10-19 après demande utilisateur de corriger l’approche : relecture primaire OpenBMB épinglée confirme que take() ne doit pas attendre les prélectures ; notre30 appelle fill_many() synchrone avant la couche suivante. Il calcule aussi softmax/normalisation inutiles pour les prédictions, contrairement aux logits bruts amont.30M non exécuté, différé au profit du correctif32 ; aucun résultatMTP30 annoncé.31 reste préparation statique seulement, différé également. Finir le crible30 déjà lancé, conserver tous ses résultats et retirer son runtime avant32 si aucun gain. Le superviseuroracle30M nonexécuté sera retiré ; pas de relance du candidat synchrone.

### FLASHSSD-2026-10-19-32 — LES sans attente de prélecture, staging borné — préenregistré

Motivation nouvelle après30 et retour utilisateur : corriger le blocage de notre portage, pas répéter30. OpenBMB a64932ec615e1463158129feaf2f0752d0c07a2e llama-moe-slot.cpp lignes282–315/832–858 ne bloque pas pour des prédictions inachevées ; qwen35moe.cpp lignes414–421 classe directement les logits du routeur. Notre30 attend toutes ses lectures et fait une softmax inutile. Hypothèse32 : un pool global de quatre lecteurs persistants permet de recouvrir les prélectures avec toute la couche courante puis la préparation de la suivante, sans attendre une mauvaise prédiction. Garder route/poids/réductions réels et HC20 inchangés.

Portée minimale : remplacer le remplissage spéculatif synchrone de30 par quatre buffersCPU de taille EXPERT_BYTES (environ4,8Mio total, borne exacte à relever), au plus un travail par lecteur, aucune file croissante ; fichiers inspectés conservés parArc/TensorInfo. Récupération try_recv seulement ; seules les lectures achevées ET réellement demandées sont copiées dans les slots froids réservés après drainageGPU. Les lectures tardives/erronées/mauvaises ne publient aucunhit et retombent sur le preadv normal. Workers sansMLX et sans pointeursGPU ; copies bornées validées avant écriture, banques/cohortes inchangées. Drop ferme/rejoint touslesworkers ; compter touslesoctets spéculatifs même nonutilisés. Prédictions depuis logitsbruts, topkprofondeur2/4, auplus4lectures en vol pour toutlemodèle. Défautlookahead0 sanspool ; aucuneappinstallée.

Vérification prévue avant vitesse : testsCPU fichiersjetables, saturation/erreurs/late-polls/doublons/recyclage/drop sans fuite ; mutation attente ou fauxhit détectée. TentativeKani sur vrai cheminCPU et cheminmodèle ; CBMC sur copieFFI réelle si outil disponible, sinon diagnostic explicite. Vérifier copies entières/nonvides/finitude et frontières/overflow/overlap avec testsFFI. OraclesSSD indépendants, prédictions justes/toutesfausses/échecs/reprises/petitscaches, logits248320/états complets0/2/4 et commits1/2, oraclesmodèle16positions+held et bridge réel budgets1/2/3/17/refus/annulations. Profil diagnostic séparé du débit : lectures achevées/utilisées/tardives/octets jetés, tempsCPUprélecture et route ; aucune compilation/preuve pendantGPU. Fmt/Clippy/buildmlx,chat/suitesCPU/release, CI PR+push.

Débit : H20SHA7a9a2120 immuable contre32exactqualifié, checkpoint65c89531EXL3 2,05bpw, M5/24Gio, cache5Gio89slots+allocator512Mio/readers4/overlap1/ctx4096, alimentationAC figée avant/après/apps ouvertes. CribleOFF MAIN/HOLD H-C2-C4-H, chauffe64+1mesure64, dérivetémoins≤5%, surpluspic/swapouts≤256Mio/bras et texte/hash64exacts. Choix seulement si≥1% danslesdeuxprompts contre moyenne2H ; puis confirmationOFF128 huitbras H-C/C-H, chauffe+3répétitions, toutespaires≥1%, étendue≤3points/prompt, intra-brasratio≤1,25, mêmeslimitesRAM/swap/parité128. Push dèsgainmodevalidé, optiondéfaut0, sansvaliderimplicitement l’autre mode.

AprèsOFF, mesurerMTP. SiOFF retenu utiliser saprofondeur ; sinon profondeur4fixe (fenêtre2lignes distincte), avec nouveaux oraclesH20OFF128 seulementpourparité, aucun nouveau candidatOFF. CribleMTP H-C sur MAIN/HOLD, chauffe64+1mesure, mêmeslimites ; si une paire sous1% arrêter négatif sans compléter une confirmation impossible. Si favorable, confirmationMTP128 huitbras et critèresOFF inchangés, compteursMTPexactementégaux. Tout changementqualité/power/mémoire/dérive arrête leprotocole,360s/bras,enfantsjoints. Aucun pooling de30, aucun cumul de gains, aucune relancepourbruit. Sources/binaries/env/profilfigés avantcampagne.32 préparation seulement àcetteentrée, aucune implantation/mesure encore.

- **30 crible clos sans gain** :20réponses64exactes,10bras joints, swapouts+0octet. MAIN témoins8,3663/8,3047tok/s, C2−5,40%,C4−19,33%,C8−12,64% ; HOLD témoins8,2492/9,1520 dérivent10,94% donc nonconcluant. Aucun candidat retenu, aucune confirmation ni MTP30 lancé ; runtime synchrone archivé final-synchronous.patch puis remplacé par32. screen/assessment.json.

- 32 première implantation locale : poolglobal4×1248012=4992048octets (4,761Mio), try_recv/try_send, rawlogits, importuniquementrecordsachevés demandés. Route/cohortes/réductionexactes. PremierClippy avec --no-default-features mlx,chat échoue surdépendancemetalabsente (configurationinadaptée, diagnostic conservé) ; commande effective mlx,chat avec défautdirect-metal passe. Contrôlescomplets etoraclesencoreàexécuter, pasdevitesse.

- 32 fmt : **passed**, checks.json/log ; avant qualité/vitesse.

- 32 clippy : **passed**, checks.json/log ; avant qualité/vitesse.

- 32 cpu-clippy : **passed**, checks.json/log ; avant qualité/vitesse.

- 32 cpu : **passed**, checks.json/log ; avant qualité/vitesse.

- 32 release-suite : **passed**, checks.json/log ; avant qualité/vitesse.

- 32 précision avant mesures : borne4 concerne les lectures spéculatives, en plus des4lecteurs de demande existants (auplus8lecturesCPU simultanées), sansnouvellefile ; staging4,761Mio horscache5Gio. Les copies terminées remplacent deslectures de demande et les prédictions inachevées ne sont jamais attendues. Aucun gain encoremesuré.

- 32 build : **passed**, checks.json/log ; avant qualité/vitesse.

- 32 cpp-asan-build : **passed**, checks.json/log ; avant qualité/vitesse.

- 32 cpp-asan : **passed**, checks.json/log ; avant qualité/vitesse.

- 32 cpp-tsan-build : **passed**, checks.json/log ; avant qualité/vitesse.

- 32 cpp-tsan : **passed**, checks.json/log ; avant qualité/vitesse.

- 32 cpp-proof-syntax : **passed**, checks.json/log ; avant qualité/vitesse.

- 32 final-fmt : **passed**, final-checks.json/log ; avant qualité/vitesse.

- 32 final-clippy : **passed**, final-checks.json/log ; avant qualité/vitesse.

- 32 cpu-full : **passed**, final-checks.json/log ; avant qualité/vitesse.

- 32 release-full : **passed**, final-checks.json/log ; avant qualité/vitesse.

- 32 final-build : **passed**, final-checks.json/log ; avant qualité/vitesse.

- 32 kani-worker : **unverified**, final-checks.json/log ; avant qualité/vitesse.

- 32 kani-mlx : **unverified**, final-checks.json/log ; avant qualité/vitesse.

- 32 cbmc-copy : **unverified**, final-checks.json/log ; avant qualité/vitesse.

- 32 mutation attente : try_recv→recv bloque le test surpollvide etest détecté par limite12s ; enfantgroupejoint, source restaurée dansfinally, testrestauré passe. MutationC++suppressionrejetoverlap détectéeparassertion, sourceproductionnonmodifiée. KaniCPUetMLX : ICEintrinsics.rs243 avantobligations ; CBMCabsent, aucunepreuveformelleacquise. worker-mutation.json/copy-mutation.json/final-checks.json.

- 32 qualité staged-ffi : **passed**, swapouts+0octets ; quality.json/log.

- 32 qualité les-full-state : **passed**, swapouts+0octets ; quality.json/log.

- 32 qualité ssd : **passed**, swapouts+0octets ; quality.json/log.

- 32 qualité flash_attention_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 32 qualité flash_components_match_reference_on_identical_inputs : **passed**, swapouts+0octets ; quality.json/log.

- 32 qualité flash_hc_write_matches_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 32 qualité flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; quality.json/log.

- 32 qualité flash_mtp_head_matches_reference_and_cache_only : **passed**, swapouts+0octets ; quality.json/log.

- 32 qualité flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; quality.json/log.

- 32 qualité flash_norms_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 32 qualité intermédiaire : copieFFI, logits248320/états/commits1/2 et4testsSSD passent, swapouts+0octet. Diagnostic cachesfroids6tokens : profondeur2,506/562prélectures utilisées ; profondeur4, deltas971/1160 (83,7%). Aucunelectureutile tardive dans ce test avec évaluationslogits/états ; ce n’est ni unbenchmark de débit ni une précisiongénérale. cold-quality-diagnostics.json ; bridge/oraclesrestantsencours.
- Précision32 **avant toute mesure de débit** : les cribles64 OFF/MTP utilisent les oracles complets64 H20 déjàvalidés. Les nouveaux oraclesOFF128 ne sont nécessaires qu’avant une confirmation128 (créés par confirmationOFF si cribleOFFfavorable, sinon deuxoraclesH20OFF128 si le cribleMTPfavorable). Aucun candidat128 sans oracle128, aucunseuil modifié ; éviterde générer128 si le crible64MTPrejette déjà le candidat.

- 32 qualité flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; quality.json/log.

- 32 qualité flash_ple_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 32 qualité flash_projections_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 32 qualité flash_qsa_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 32 qualité held : **passed**, swapouts+0octets ; quality.json/log.

- 32 qualité bridge : **passed**, swapouts+0octets ; quality.json/log.

- 32 contrôles :88CPU/2ignorés,108release/101ignorés, Clippystrictdes2variantes/fmt/build passent ;100testsPython passent15,81s.235casC++lectures/copies ASan/UBSan+TSan passent (TSanC++, pasune preuve du poolRust). Gardescrible16+200casdéterministes et11casMTP, fonctionsconfirmationASTidentiques30 ; YAML PR/pushvalidé, nouveaujoblintsuperviseurs. verification-summary.json. Erratum30 : les entrées «28 qualité» aprèsrestaurationcheckpoint30 concernent le candidat30, quality.json/identity.json30 fontfoi.

- 32 avantvitesse : répéterlecontratCPUhistorique disk_destinations_cannot_wrap_or_exceed_owned_storage (20/CIciblée), pour vérifier que le nouveaumoduleCPU ne cassepas la compilationKani normale --lib sans --tests ; aucune nouvelle revendication de preuve desworkers. Qualitéphysique16processus/18testsRust+bridge246,30s touspassés/joints, swapouts+0octet.

- 32 contrôlecompilationKaniCI : **passed**, kani-ci-contract.json/log ; ne prouvepas le pool niMLX.

- **32 candidat1821488c/ tests99234da1 prêtpourvitesse** :16processusqualité18testsRust+bridge246,30s tousjoints, swapouts+0octet. KaniCIcontratbornes64bits passe3couvertures, ne prouvepas lesworkers (leurs tentativesICE). Hashessources/binairesinchangés, aucunautremodèleGPU/compileur/proveur. CribleOFF sursecteur cache5Gio89slots+staging4,761Mio ; pre-speed.json.

- 32 crible MAIN-0-depth0 : **validated**, 7.740859294676692tok/s, swapouts+0octets ; screen/execution.json.

- 32 crible MAIN-1-depth2 : **validated**, 9.019651188779248tok/s, swapouts+0octets ; screen/execution.json.

- 32 crible MAIN-2-depth4 : **validated**, 8.71434205124241tok/s, swapouts+0octets ; screen/execution.json.

- 32 crible MAIN-3-depth0 : **validated**, 8.185830168808874tok/s, swapouts+0octets ; screen/execution.json.

- 32 crible HOLD-0-depth0 : **validated**, 8.198933499154327tok/s, swapouts+0octets ; screen/execution.json.

- 32 crible HOLD-1-depth2 : **validated**, 8.461884630316266tok/s, swapouts+0octets ; screen/execution.json.

- 32 crible HOLD-2-depth4 : **validated**, 7.737933549206973tok/s, swapouts+0octets ; screen/execution.json.

- 32 crible HOLD-3-depth0 : **validated**, 7.915222190966167tok/s, swapouts+0octets ; screen/execution.json.

- **32 crible terminé : screen_complete**, profondeurretenue=None ; screen/result.json. Aucun gain définitif avant confirmation.

- **32OFF crible clos nonconcluant** :8brasjoints/16réponses64exactes, swapouts+0octet, picmax8,634Gio. MAIN H7,7409/8,1858 (dérive5,748%>5),C2 9,0197/C4 8,7143 ; HOLD H8,1989/7,9152,C2 8,4619/C4 7,7379tok/s. Profondeur nonretenue, pasdeconfirmationOFF ni gainétabli ; screen/assessment.json. MTP32profondeur4fixe selonprereg àexécuter, auditstatiqueenparallèle sansmodifiercode.

- 32 crible MAIN-0-depth0 : **validated**, 8.063617461987604tok/s, swapouts+0octets ; screen/execution.json.

- 32 crible MAIN-1-depth4 : **validated**, 8.610317381493573tok/s, swapouts+0octets ; screen/execution.json.

- Revue32 demandée par l’utilisateur, après relectureopti/13/21/27/30/32 : trois constats statiques sur la source1821488c, sans modifier la campagneMTP en cours. Résultats achevés encorepending jusqu’au prochain fill_many ; profondeur2/4 coupée avant filtrage deshits ; deuxprojections/topk génériquequadratique pour les prédictionsMTP. Casconcrets etpetitscorrectifs décrits dans docs/flash-les-review-2026-10-19.md. Reproductions1/2 nonencoreexécutées, aucun gaincorrespondant affirmé. Le protocole32resteinchangé ; la variante suivante sera préenregistrée avant prototype, pas de répétition32 pour bruit.

- 32 crible HOLD-0-depth0 : **validated**, 8.435382634228404tok/s, swapouts+0octets ; screen/execution.json.

### FLASHSSD-2026-10-19-33 — corriger l’admission LES et alléger la prédiction — préenregistré

Suite à la revue explicitement demandée par l’utilisateur, vérifier puis corriger les trois écarts décrits dans docs/flash-les-review-2026-10-19.md. Nouvelleimplémentation, pasune relance32 inchangée. Baseline retenueHC20/23292112, H7a9a2120 ; prototype32 moteur1821488c/tests99234da1 immuables, nonpublié. Finir seulement son cribleMTP64 en cours, puis clore32 : ne pas confirmer128 unprototype qui doit être remplacé après revue, même si le cribleMTPfavorable. Les résultats32 restent conservés et provisoires, aucun gain32 établi/poussé.29/31 restent différés sans exécution.

Reproductionsavantcorrectif : (1) quatre résultats de coucheL terminés après le premierpoll, appelréel SsdMoe.prefetch(L+1), vérifier que la nouvelle cohorte peut être admise ; ce test doit échouer sur32. (2) les quatre meilleures prédictions sont déjàenRAM, mais les rangs5..10 réellementroutés manquent : vérifier via vraigate/EXL3 etcompteurs que des lectures utiles sontlancées ; doit échouer sur32. Testsphysiquesisolés, vraisfichiers etoraclesnonvides. Archivertestpatch/logs etrestaurer32 avant toute mesure32 restante ; aucunbenchmark pendantcompilation/preuve.

Correctif minimal33 : récupérer une seulefois parcohorte les résultats périmés déjàachevés avant d’admettre la suivante, toujours try_recv. Aucunpop entrechaqueexpert de lamêmecohorte. Prédiction seulement : utiliser Projection.forward sur1/2lignes puis argsortMLX existant et retenir16rangs (paramètre fixé avantmesure), au lieu de deux topkquadratiques produisant des scores inutiles. Filtrer les hits puis limiter à2/4nouveauxexperts uniques parcohorte, auplus4lectures spéculatives en vol globales et4buffers de1248012octets ; pasdeRAMsupplémentaire. Route/softmax/poids/réduction réels restent inchangés. Prédictions et rangsapproximatifs affectent seulement les prélectures, aucuneapproximation des sorties. Testerduplications1/2lignes, toutchaud/toutfroid, budget0/2/4 etfauxexperts/erreurs/retards/reprises. Le gain sera celui du candidatcomplet33 ; ne pas attribuer unpourcentage àchaque correction sansmesureindividuelle.

Vérification avantvitesse : mutation/reproductions1/2, CPUpool/budgets etKani cheminréel (ICEexistante àrelever si répète), model/SSD logits248320/états/commits1/2 etoraclesindépendants+held, bridgebudgets1/2/3/17/refus/annulations. FFI/staging inchangés : réutiliser235casASan/UBSan/TSan32 etpreuvebornesCPU64bits seulement sishashheaders/fonctionsidentiques ; aucunepreuveworkers/GPUimplicite. Fmt/Clippy2variantes/build/suitesCPU/release, scriptsformat/lint/gardes, CI PR+push inspectée. Diagnosticcachechaud séparé : releverprélecturesproposées/chaudes/admissibles/achevées/utilisées/tardives/octetstotaux pour séquences naturelles, sansinterpréter untauxcoldcommeperformanceconversation.

Crible33 adapté avant toute mesure du nouveaucandidat : OFFpuisMTP ; MAIN/HOLD H-C2-C4-H, chauffe128+2mesures128/127decode parbras, médiane2 ; oracles completsOFF128 créés uniquement par H avantC, préfixes64historiques etcompteursMTPexacts. Pour éviter qu’une moyenne entre deux témoins masque leurdérive, un candidat est éligible seulement si son débit est≥1% AU-DESSUS DU PLUS RAPIDE des2H surlesdeuxprompts, picsurplus≤256Mio etswapouts≤256Mio/bras. Témoinsmax/min≤1,10 etintra-bras≤1,25, sinon nonconcluant sansrelancepourbruit. Nouveauprotocolepluslong etcomparaisonconservatrice auplusrapideH, motivés avant résultats33 par la dérive5,75% d’un64unique32. La confirmation finale n’est pas assouplie.

Confirmation séparée parmode : huitbras128 MAIN/HOLD H-C puisC-H, chauffe+3mesures, toutespaires≥1%, étendue≤3points/prompt, intra-bras≤1,25, surpluspic/swapouts≤256Mio, toushash/textes128 etcompteursMTPexactementégaux. MesuresACavant/après, M5/24Gio MLX0.32.2 modèle65c89531 EXL32,05 cache5Gio89slots/allocator512Mio/readers4/overlap1/ctx4096, appsouvertes ;360s/bras,enfantsjoints, unseulmodèleGPU, aucuncompileur/proveur/autreinférence. Siunmodevalide, pushimmédiat dansPR34 commeoptiondéfaut0 pourcemode uniquement ; aucun15tok/s ougainautremode implicite. Si cribleOFFéchoue, MTP crible2/4quandmême (coût vérification2lignes distinct), sans nouveau candidatOFF ; garderoraclesOFF128. Aucun choix de16rangs oubudget d’aprèslesrésultats33. Prototype33 nonencoreimplémenté/compilé/mesuré à cetteentrée.

- 32 crible HOLD-1-depth4 : **validated**, 8.966424688610768tok/s, swapouts+0octets ; screen/execution.json.

- **32 crible terminé : screen_complete**, profondeurretenue=4 ; mtp-screen/result.json. Aucun gain définitif avant confirmation.

- **32MTP crible clos favorable mais nonconfirmé** :4brasjoints/8réponses64exactes etcompteursMTPégaux, swapouts+0octet. MAIN H8,0636→C8,6103 (+6,780%), HOLD H8,4354→C8,9664 (+6,295%). Aucun128confirmé, aucun gainpublié ; candidat32archivéfinal-runtime.patch/ssd_prefetch.rs.txt puis remplacé après revueutilisateur, conformémentprereg33.33 doitrevalider son proprecode. mtp-screen/assessment.json.

- Raffinement33 avant prototype/vitesse : le recyclage doit libérer les réponses terminées des couches précédentes, mais garder une réponse terminée pour la couchecible encoreprédite (éviter de relire un doublon). Faire ce recyclage une seulefois avantcohorte. EnMTP, intercaler les16rangs des deuxlignes, le premier token d’abord àchaquerang, pour nepas consommer le budget4 sur les16candidats de la seulesecondeligne. Filtrer hits/doublons avantcompter seulement les admissions effectives. Extraire seulement cette transformationbornée dans une fonctionCPU réelle, testsfrontières/indices ettentativeKani symbolique0/1/2/usizeMAX, auplus32IDs ; aucunepreuveGPUimplicite. Ces détails sontfixés avant toute donnée33.

- 33 reproduction completed_previous_layer_reads_do_not_block_next_prefetch_cohort : **reproduced**, code32productionbyte-identique, vrai cheminSSD/GPU etfixtures ; reproductions.json/log, enfantjoint.

- 33 reproduction cached_top_four_predictions_do_not_starve_useful_cold_prefetches : **reproduced**, code32productionbyte-identique, vrai cheminSSD/GPU etfixtures ; reproductions.json/log, enfantjoint.

- 33 fmt : **passed**, checks.json/log ; avantqualité/vitesse.

- 33 clippy : **passed**, checks.json/log ; avantqualité/vitesse.

- 33 cpu-clippy : **passed**, checks.json/log ; avantqualité/vitesse.

- 33 cpu-full : **passed**, checks.json/log ; avantqualité/vitesse.

- 33 release-full : **passed**, checks.json/log ; avantqualité/vitesse.

- 33 build : **passed**, checks.json/log ; avantqualité/vitesse.

- 33 kani-ranks : **unverified**, checks.json/log ; avantqualité/vitesse.

- 33 kani-worker : **unverified**, checks.json/log ; avantqualité/vitesse.

- 33 kani-mlx : **unverified**, checks.json/log ; avantqualité/vitesse.

- 33 premierscontrôles fmt/Clippy2variantes/CPU/release/build passent. Kani rangs surVec dépasse120s (diagnosticconservé, aucuneobligation concluante), workers/MLX ICE. AvantqualitéGPU etvitesse, supprimer l’allocationVec supplémentaire du reclassement àchaquecouche : réutiliser le buffer32IDs reçu du GPU avec un temporaire fixe32u32 surpile. Mêmeordre/prédictions, contrat inchangé, aucunehypothèse nouvelle ; étendre le harnais à touteslongueurs0..32 au lieude16/32seulement, IDsplein32bits etrowspleinusize, invalidesinchangés. Refairecontrôles affectés etfigerlenouveaubinaire ; initial-*.json/patch/txt préserventlepremiercode33 nonmesuré.

- 33 final-fmt : **passed**, final-checks.json/log ; avantqualité/vitesse.

- 33 final-clippy : **passed**, final-checks.json/log ; avantqualité/vitesse.

- 33 final-cpu-clippy : **passed**, final-checks.json/log ; avantqualité/vitesse.

- 33 final-cpu-full : **passed**, final-checks.json/log ; avantqualité/vitesse.

- 33 final-release-full : **passed**, final-checks.json/log ; avantqualité/vitesse.

- 33 final-build : **passed**, final-checks.json/log ; avantqualité/vitesse.

- 33 kani-order : **unverified**, final-checks.json/log ; avantqualité/vitesse.

- 33 candidatfinal CPU89/2ignorés etrelease109/104ignorés, fmt/Clippy2variantes/build passent. Reclassement enplace32u32 conservebudgets etévite uneallocationparcouche ; Kani0..32IDs/u32/usize/unwind33 dépasse120s sansconclusion (Kani-order.log), nepas le déclarerprouvé. Tentativesfinales workers/MLX exactes conservées final-actual-kani.json ; aucunGPUenparallèle. C45930d02 / tests14166c04, identitéfinale figée.

- 33 qualité staged-ffi : **passed**, swapouts+0octets ; quality.json/log.

- 33 qualité les-full-state : **passed**, swapouts+0octets ; quality.json/log.

- 33 qualité ssd : **passed**, swapouts+0octets ; quality.json/log.

- 33 qualité flash_attention_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 33 qualité flash_components_match_reference_on_identical_inputs : **passed**, swapouts+0octets ; quality.json/log.

- 33 qualité flash_hc_write_matches_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 33 qualité flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; quality.json/log.

- 33 qualité flash_mtp_head_matches_reference_and_cache_only : **passed**, swapouts+0octets ; quality.json/log.

- 33 qualité flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; quality.json/log.

- 33 qualité flash_norms_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 33 qualité flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; quality.json/log.

- 33 qualité flash_ple_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 33 qualité flash_projections_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 33 qualité flash_qsa_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 33 qualité held : **passed**, swapouts+0octets ; quality.json/log.

- 33 vérificationapprofondie : deuxreproductionséchouentcommeprévu sur32productionidentique ; septtestsSSD du correctif33 passent (dont cesdeuxrégressions etoracleCPUtop16 F16/F32×1/2lignes), ainsi que logits/états/commitsMTP. Swapouts+0octet surlesprocessusterminés. FFI/sourceinchangées32réutilisées/empreintesidentiques. Harnaissuperviseurs format/lint+16/200gardescrible+8frontièresadditionnelles et12casoraclesréels passent ; un candidatnepeutpascréerlaréférenceOFF128. Profils/bridgeencours, aucunevitesse33encore.

- 33 qualité decode-profile-0 : **failed**, swapouts+297156608octets ; quality.json/log.

- **33 campagnequalitéarrêtée parlimiteRAM/swapduprofilbaseline** : decode-profile-0 (optionLES0, têteMTPetinstantanésduprofilintrusifrésidents) finit sescontrôlesnumériques32logits/états etMTP, mais swapoutssystème+297156608octets (283,39Mio)>256Mio. Processusjoint, statutfailedconservé ;18prévu,16exécutés dont15processus/21testsnatifspassés, profil4etbridgenonlancés. RAMprocessusduprofilnonmesurée ; nepasattribuer ce swapexclusivementaumoteur. Aucun benchmark33. quality-stop.json/quality.json/decode-profile-0.log. Corrigerleprotocoleprofiltropchargé avantdenouvellesmesures, sansaugmenterleslimites.

### FLASHSSD-2026-10-19-34 — calculer les experts préchargés avec les hits et profiler sans instantanés massifs — préenregistré

Revue utilisateur poursuivie sur33 : unquatrième écart concret au mécanismeLES. Cache.reserve classe toute réservationnouvelle commefalse ; fill_many importe lesprélectures achevées seulement APRÈS la construction du hot_output, puis attend les vraisreads restants. Cas4prélecturesprêtes+6expertsmanquants/cacherésidentvide : aucun calculrouté ne part pendant les6reads, bienque4poidssoientprêts. OpenBMB calcule les expertsréellementroutés déjàchargés pendant ceslectures. Ce n’est pas27 (expertsPARTAGÉS déplacés, négatif), mais les vraisexpertsROUTÉS préchargéspar32/33. Prototyper34 seulementaprès cetpréenregistrement ; sources33 C45930d02 conservées final-runtime.patch/identity.json, vitesse33jamaislancée.33resteinterrompuparlimite mémoireduprofilbaseline, core21testsphysiquespassés maisprofilactif/bridge nonlancés ; aucun gain33 publié.29/31 différés sans exécution.

Reproduire avantcorrectif sur33productioninchangée : quatre vraiexpertsroutés préchargés dans lesbuffersCPU etachevés, sixautresfroids, aucunhit résident ; l’oracleMoE sortexact maiscompteurtest de soumissions hot_output reste0. Le test doit échouer avecattente4routesprêtesdéjàcalculéespendantfill. Instrumentationtestscalaireseulement, aucune mesuredevitesse. Puis drainer le dernier consommateurGPU commeavant, réserver la cohorteatomique, importer les seulsrecordsachevés/réellementdemandés vers leurs slotsfroids AVANT partition ; traiter hitORrecordimporté comme prêt pour calcul. Compteurhit/missLFU inchangé seloncacheinitial. Démarrer ce hot_output exact, chargeruniquementlesautresrecords enparallèle, puis restaurer l’ordrerouté avantpondération/réduction commeH20. Uneimportéchouée invalide lesréservations ; unelectureéchouée draine lehotGPU etinvalidecommel’original. Aucunworker/buffer/poids/capacitéenplus :4,761Mio stagingglobal et5Gio89slots, codeC++/FFI inchangé. Gainévaluéducandidatcomplet, pasunpourcentageparétape.

Corrigerleprotocoleprofiltropchargé33, sans relever leslimites : remplacer leprofildanscettecampagne par desprocessus légers séparés, MAIN/HOLD×OFF/MTP×lookahead0/4 (huitprocessus). Chaquefait unechauffe64 puis unpassage64 naturel ; têteMTP chargéeuniquementdanslesprocessusMTP, aucun tableau32logits ni copieglobale desétats, aucunephaseintrusive. Relever lescompteurs/candidats/hits/admissions/imports/retards/bytes etduréesfrontière/fill/import, l’empreinteprocessus etpicréels. Vérifier toutesles64IDs viahash/textesH20historiques, cardinalités/finitude deslogitsfinaux, compteursMTPcohérents ; leslogits/étatscomplets restent contrôlés par lesoraclesphysiques séparés avantcesdiagnostics. Ce profil estinstrumenté, aucun tok/sdeproduction revendiqué. Swapouts≤256Mio/processus, picscomparés0/4mêmephase/prompt≤256Mio ; arrêtimmédiatsurqualité/mémoire/power. Silesdiagnosticsdépassentencore, arrêteretconsigner, nepasfaireexploserlaRAMpourprofiler. Leprofilintrusifhistorique resteexplicitementnonexécuté danscettecampagne ; conserver sonéchec33 etsesdonnées.

Qualité34 avantvitesse : reproduire puispasser lecas4+6, septtestsSSD33 etoracleindépendant90paires/hot/cold/fail/recovery/1/2lignes, modèlecomplet0/2/4/8/10 logit248320/états/commits1/2, oraclesindépendants16positions+held, bridgebudgets1/2/3/17/refus/annulations. Fmt/Clippy2variantes/build/suitesCPU/release. Kani surlecheminréel modifié (ICEoutimeout explicites), sourceCPUordreinchangée33tentée domaine0..32u32/usize/unwind33 etlimite120s réutiliséecommeNONvérifiée ; FFI/diskheaders/hash exacts32réutilisent235casASan/UBSan/TSan etcontratbornes64bits, pasdepreuveGPU/concurrenceimplicite. Scriptsgarde/erreurs/timeout/enfantsjoints, CI PR+pushlint.

Débit34 hériteduprotocole33 préenregistréavant toute vitesse : secteurconstant, modèle65c89531EXL3 2,05 M5/24Gio MLX0.32.2, cache5Gio/allocator512Mio/readers4/overlap1/ctx4096, appsouvertes. OFFpuisMTP, MAIN/HOLD H-C2-C4-H, chauffe128+2mesures128, médiane2, candidat≥1%au-dessusduPLUSRAPIDEdes2H surchaqueprompt ; dériveHmax/min≤1,10 etintra-bras≤1,25, surpluspic/swapouts≤256Mio/bras. OraclesOFF128 H20avantC, préfixes64historiques etcompteursMTPexacts, pasd’oracle crééparC. Confirmationmodeéligible huitbras128 H-C/C-H, chauffe+3mesures, toutespaires≥1%, étendue≤3points/prompt etlimitesinchangées.360s/enfantsjoints/aucunbuild-proveur-autremodèle pendantvitesse. Pushdèsgainmodeconfirmé dansPR34, optiondéfaut0 ; aucun gainautremode/15tok/s implicite. Aucun benchmark34 avantqualificationducodefinal, aucuneaddition desgains32/33, aucunerepriseinchangéepourbruit.

- 34 reproduction4prêts+6froids : **reproduced**, sortieMoEoracleexacte/prefetched4/readbytes6records avantassertionoverlap0au lieu4 ; test33instrumentéscalaire, enfantjoint, swapouts+0octets ; opt-34-les-ready/reproduction.json/before-fix.log.

- 34 final-fmt : **passed**, checks.json/log ; avantqualité/vitesse.

- 34 final-clippy : **passed**, checks.json/log ; avantqualité/vitesse.

- 34 final-cpu-clippy : **passed**, checks.json/log ; avantqualité/vitesse.

- 34 final-cpu-full : **passed**, checks.json/log ; avantqualité/vitesse.

- 34 final-release-full : **passed**, checks.json/log ; avantqualité/vitesse.

- 34 final-build : **passed**, checks.json/log ; avantqualité/vitesse.

- 34 kani-ready : **unverified**, checks.json/log ; avantqualité/vitesse.

- 34 kani-light-profile : **unverified**, checks.json/log ; avantqualité/vitesse.

- 34 candidatfigé : CPU{'passed': 89, 'ignored': 2} ; release{'passed': 109, 'ignored': 106} ; fmt/Clippystrict2variantes/build passent. DeuxharnaisKani cheminréelMLX ICEavantobligations, nonvérifiés. FFI/C++identiques32, preuvesréutiliséeslimitées ; vérification-summary/identity.json. Qualité24processusprévus : core15processus/22testsRust,8diagnosticslégersséparés,bridge ; aucunbenchmarkavantqualification.

- 34 qualité staged-ffi : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité les-full-state : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité ssd : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité flash_attention_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité flash_components_match_reference_on_identical_inputs : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité flash_hc_write_matches_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité flash_mtp_head_matches_reference_and_cache_only : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité flash_norms_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité flash_ple_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité flash_projections_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité flash_qsa_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité held : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité light-baseline-MAIN-0 : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité light-baseline-MAIN-4 : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité light-baseline-HOLD-0 : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité light-baseline-HOLD-4 : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité light-mtp-MAIN-0 : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité light-mtp-MAIN-4 : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité light-mtp-HOLD-0 : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité light-mtp-HOLD-4 : **passed**, swapouts+0octets ; quality.json/log.

- 34 qualité bridge : **passed**, swapouts+0octets ; quality.json/log.

- **34 qualité complète avantdébit** :24processusjoints/30testsphysiquesRust+bridgebudgets1/2/3/17/refus/annulations, sorties64H20/compteursMTPexacts sur8diagnostics, swapouts+0octet. Picsdiagnostic8,66GioOFF/9,46GioMTP, staging4,761Mio constant. DiagnosticMAINOFF remplissage1,5983→0,7713s/63tokens, import0,0771s, prélecturesutilisées3456/10533 ; ce n’estpasundébitrelease.144mutationsduvraivalidateurparentpassent. Identitésrecontrôlées, aucuncompileur/proveur/modèleconcurrent, secteur100% ; pre-speed.json/light-profile-summary.json/diagnostic-guards.json. CribleOFF128preregister34lancé ; aucun gainavantconfirmation.

- 34 crible MAIN-0-depth0 : **validated**, 10.268044395473384tok/s, swapouts+0octets ; screen/execution.json.

- 34 crible MAIN-1-depth2 : **validated**, 10.425723941863403tok/s, swapouts+0octets ; screen/execution.json.

- 34 crible MAIN-2-depth4 : **validated**, 10.609325436020828tok/s, swapouts+0octets ; screen/execution.json.

- 34 crible MAIN-3-depth0 : **validated**, 10.183415002969852tok/s, swapouts+0octets ; screen/execution.json.

- 34 crible HOLD-0-depth0 : **validated**, 9.831899334383134tok/s, swapouts+0octets ; screen/execution.json.

- 34 crible HOLD-1-depth2 : **validated**, 10.289159034559567tok/s, swapouts+0octets ; screen/execution.json.

- 34 crible HOLD-2-depth4 : **validated**, 10.513317580025731tok/s, swapouts+0octets ; screen/execution.json.

- 34 crible HOLD-3-depth0 : **validated**, 9.886710339146383tok/s, swapouts+0octets ; screen/execution.json.

- **33 crible terminé : screen_complete**, profondeurretenue=4 ; screen/result.json. Aucun gain définitif avant confirmation.

- **34 cribleOFF terminé, candidat4éligible seulementàconfirmation** :8brasjoints/16réponses128exactes, swapouts+0octet. MAIN H10,2680/10,1834 ; C2 10,4257/C4 10,6093 (+3,3236%faceplusrapideH). HOLD H9,8319/9,8867 ; C2 10,2892/C4 10,5133 (+6,338%faceplusrapideH). DérivesH0,831%/0,557% sous10%, picsurplus<256Mio. screen/assessment.jsonfaitfoi pourvaleursexactes. Aucun gainétabli/pushavant8brasconfirmatoiresmodeOFF ; MTPnonencoremesuréenrelease.

- 34 confirmationOFFprévol : lancementstdin sansargumentmode échoueIndexErroravanttoutprocessusGPU/mesure. Diagnosticconservé confirmation-preflight-failure.json ; corrigeruniquementinvocationpar python - baseline, mêmesource/protocole. Aucunrésultatrejouépourbruit.

- 34 confirmation 1-MAIN-baseline-H : **validated**, débit10.178040032858027tok/s, pic9292848520octets, swapouts+0octets ; opt-34-les-ready/confirmation/baseline/speed/execution.json et rapport du bras.

- 34 confirmation 1-MAIN-baseline-C : **validated**, débit10.186663252050089tok/s, pic9299238328octets, swapouts+0octets ; opt-34-les-ready/confirmation/baseline/speed/execution.json et rapport du bras.

- 34 audit demandé après10,51tok/s : contrôle desdonnéesdéjàmesurées screen/HOLD-2-depth4, pasdenouveaupassageGPU. Propriétévérifiée :127decode/128générés, duréehorspréfill cohérenteavec elapsed−ttft, modeOFF/aucunMTP, checkpoint/binaire/cache/paramètresprévus etsortie128H20. Comparer aussi lechronomètreInstant natif indépendant dudiagnosticléger, instrumenté/nonTPSrelease ; conserverlesdeux sanslesadditionner. Campagneconfirmationinchangée.

- 34 audit10,51 : premièreassertionaudit échoue surégalitéexacteentrechronomètresinterne/externe ; finalisationbridgeajoute10,667/10,417µs, source main.rs2665–2726inspectée. Échecconservé throughput-audit-strict-failure.json ; remplaceruniquementcettecomparaisonpar0≤surcoûtexterne<1ms, pasdecritèreperformance changé. **Comptage/modevérifiés** :127/12,060660=10,530104 et127/12,099235=10,496532tok/s ; préfill8,0374/7,9190s exclu, checkpoint/cache5Gio/OFFconformes. ChronomètreInstant testindépendant63tokens=6.331687083s, instrumentéetnonproduction. throughput-audit.json. Aucun nouveaupassageGPU, confirmation34inchangée.

- 34 confirmation 1-HOLD-baseline-H : **validated**, débit10.00565483606734tok/s, pic9299238304octets, swapouts+0octets ; opt-34-les-ready/confirmation/baseline/speed/execution.json et rapport du bras.

- **34 confirmationOFF rejetée dèslapremièrepaireobligatoire** :H10,178040→C10,186663tok/s, gain0.08472376964743233%<1%préenregistré. Lesautrespairesnepeuventplusrendrevrailecritère «toutes≥1%» ; arrêtconservateuranticipé desbrasrestants, sanschangerseuils ni rejouerpourbruit. Conserverlebrasencoursinterrompuetlesnonexécutés ; early-rejection.json. Aucun gainOFFpublié. Codefixesnumériquementexacts, bénéficeprofilnonconvertiengainreleaseconfirmé. CribleMTPprévu34resteàexécuter, OFFscreen128déjàcomplet fournitlesoracles.

- 34 confirmation 1-HOLD-baseline-C : **interrupted**, débitnon mesurétok/s, picnon mesuréoctets, swapouts+non mesuréoctets ; opt-34-les-ready/confirmation/baseline/speed/execution.json et rapport du bras.

- **33 confirmation128 terminée : interrupted**, 3/8bras ; KeyboardInterrupt(). Résultat opt-34-les-ready/confirmation/baseline/speed/result.json, tous échecs et bras non lancés conservés. Décision d’intégration après inspection.

- 34 arrêtconfirmationOFFeffectif :3brascomplets/1interrompu/4nonlancés, 1paireMAIN mesurée+0,084724% ; superviseurstatutinterrupted/parity_completefalse, enfantsdrainés/joints. early-rejection.jsonconserveladécisionrejetée ; aucunpushruntime34àcestade. LancermaintenantcribleMTP2/4inchangé, OFFréférences128déjàcrééesparH20.

- 34 crible MAIN-0-depth0 : **validated**, 10.485647520930186tok/s, swapouts+0octets ; screen/execution.json.

### FLASHSSD-2026-10-19-35 — exécuter enfin NT2 sur les slots SSD (suite29) — préparation avant prototype

Demande utilisateur renforcée après10,51tok/s : rechercher une erreur ou un coût encore omis. Relectureopti29/26/10/15/15B et expert_mapped_layout : le chemin slot_major forceNT1 même surM5, formesFlash2560→640×2 et640→2560×1 ;10 étaitNT2dense,15MB2résidentNT1.29 reste jamaisprototypé/mesuré. Cette variante est distincte et n’est pas une relance d’un rejet. Hypothèse29 inchangée : NT2réduit les groupes et les relecturesd’activations ; risque d’occupation/registres, aucun gain présumé. Lire la suite de la campagne34 avant de figer baseline/options ; aucun prototype, compilation, preuve ou autreGPU35 pendant son cribleMTP. Le candidat34 reste immuable.

Portée35 prévue : shader existant inchangé, uniquement sélectionNT2 surslotsM5/K2/MUL1 et lesdeuxformes précisesFlash ; SG4, splits/réduction/poids/routage/cache/SSD inchangés. Extraire la décision CPU minimale pour tester/prover ses conditions et ses frontières ; Kani sur fonctionréelle fullbool/usize et dimensions symboliques, couverturescas2/fallback, tentativeréelleMLX etlimitesexplicites. TestsGPU avantvitesse : vraisexpertsslots contreoracle NT1 surformesréelles F16/F32,1/2/10/20routes doublons/limites, oraclesindépendants/logits248320/états16positions/MTP/commits, erreursSSD/bridge ; mutationpertinente détectée puis restaurée. Aucunpoidsniworker supplémentaires. Récupérer le protocole29, préciser source/binaire/commandes/matrice finale après34 et AVANTprototype35. Ne pas présenter la réduction statique du nombre de groupes comme un gain réel.

- 34 crible MAIN-1-depth2 : **validated**, 9.784814525903089tok/s, swapouts+0octets ; screen/execution.json.

- 34 crible MAIN-2-depth4 : **validated**, 9.84572124105987tok/s, swapouts+0octets ; screen/execution.json.

- **34 cribleMTP rejetéanticipativement** :MAIN H10,485648 ; C2 9,784815/C4 9,845721tok/s, tous128hash/textes/compteurségaux etswapouts0. Lesdeuxbudgets sontdéjà sous1,01×premierH ; leplusrapidedesdeuxHnepeutpasêtrepluslentquelepremier, doncaucuncandidatnepeutsatisfairelecritèreANDsurles2prompts. Arrêtconservateur, aucuneconditionassouplie/réexécution. Archiverbrasinterrompu/nonlancés ; HOLDMTPdébitnonmesuré (qualiténumériquepassée). Aucun gain34validé/poussé ; retirerLESduruntimelivréavant35, conserversources/logs etéchecs30/32/33/34. early-rejection.json.

- 34 crible MAIN-3-depth0 : **interrupted**, non mesurétok/s, swapouts+non mesuréoctets ; screen/execution.json.

- **33 crible terminé : interrupted**, profondeurretenue=None ; mtp-screen/result.json. Aucun gain définitif avant confirmation.

- **34 clôture/retraitruntime** : sourceexacteCbdc77f58 archivée final-runtime.patch+ssd_prefetch.rs.txt+ssd_moe.rs.txt+qwen4.rs.txt, tousbinairesconservésROOTbuild/flash-opt-34 etidentités/logs. CribleOFFfavorablemaisconfirmationobligatoireéchouée(+0,0847%) ; cribleMTPMAINcandidats−6,68/−6,10%facepremierH, contrôlefinalinterrompu/4HOLDnonlancés, aucunegainourégressionMTPconfirméeau-delàcecrible. AucunpushruntimeLES. Restaurerles9fichiersruntimeàHEADfb/H20etsupprimerlemodulespéculatiflocalaprèsarchivage ; docs/journal/CIdegardeshistoriquesconservés. SourceH20deviendra baseline35 ; aucuneappinstalléemodifiée.

### FLASHSSD-2026-10-19-36 — contrôles causaux LES après nouvelle demande utilisateur — préenregistré

L’utilisateur demande explicitement de mieux testerLES et pense qu’il reste des erreurs. Suspendre35/NT2 avant toutprototype/compilation/mesure ;35restepréparationseulement. 34n’aaucungainconfirmé : nepasrejouer sa confirmation pourbruit. Nouvellequestiondistincte : les comparaisonsreleaseH20→C34profondeur4 peuvent confondre surcoût d’intégration (C34désactivé) et effet LES. Lesdiagnostics34avaientbien0/4danslemêmetestbinaire, maisaucun débitreleaseC34option0n’aétémesuré. Ajoutercecontrôlemanquant, puis isoler prédiction et I/O avec les mêmesprédictions enregistrées/rejouées ; nepas inventeruneaméliorationàpartirdecetteanalyse.

ÉtapeA, sansnouveaubinaire ni prototype : restaurerlocalement lasourceC34archivée et vérifier ses13hashes/binairebdc77f58, garderH20/7a9a2120. MAINseulement, modesOFFpuisMTP, ordrefixe H20–C34option0–C34option4–H20 (8bras), chauffe128+2mesures128/127decode. Secteuravant/après, M5/24Gio MLX0.32.2, checkpoint65c89531EXL32,05/cache5Gio89slots/allocator512Mio/readers4/overlap1/ctx4096/appsouvertes. Texte/hash128H20etpréfixe64, touscompteursMTPexacts, ratiointra≤1,25, dériveHmax/min≤1,10, surpluspic/swapouts≤256Mio,360s/enfantsjoints/aucunbuild-proveur-autremodèle. ChaquecomparaisonestDIAGNOSTIQUE : unephaseC0/C4parmode nevalidepasungain. QuantifierintégrationC0vsH20 etC4vsC0 ; conserveréchec/dérive etnepasrejouer. Aucunecondition34assouplie.

ÉtapeB, aprèsA et avantnouveauprototype : instrumenteruniquementlestests pourquatreparcours naturels, unseulmodèleparprocessus : OFFsansprédiction, prédiction+planificationsanslectures spéculatives, lecturesavecprédictionsrejouéesdepuisleparcoursprécédent (aucun calculdugateprédictif), puisLEScomplet. Enregistrer pourchaquecouche/appellesIDsréellementroutés etprédits ; rejoueruniquementsi lesIDsréels/callers/formes concordent. LimiterlestracesCPU (<8Mio/fichier,≤512appels/couche), aucune réserveGPUouworker enplus ; aucunflagpublicnécessaire. MAIN/HOLD×OFF/MTP×4parcours=16processus, chacunchauffe64+passage64, têtechargéeseulementMTP. Vraies64IDs/hash/textesH20, logits248320finis/SHA etétatsfinaux/SHA comparés auparcourssansLES, tracesparcoursprédiction/completidentiques, hits/missesLFUidentiques ; contrôleserreurs(tracemanquante/tronquée/mauvaisIDs/ouforme), bornes/cleanup, fmt/Clippy/suites/tentativeKani réelle. Un seul instantané final transitoire (pas32copiescomme33),picssurplus/swapouts≤256Mio, arrêtimmédiatsurfranchissement. Chronomètresinstrumentés/countersséparés ; pasdeTPSproduction/gainconfirmé issu deB. Préciserlepremiercode etsescommandesavantlancementB. Cettefactorisationdoitdistinguerlecoûtprédiction/readback/soumissionGPU desbénéficesetgaspillagesI/O ; utiliserlesrésultatspourunfuturcorrectif, paspublier34inchangé.

- 36 contrôlecausalrelease baseline-0-H-depth0 : **validated**, 10.040937925186242tok/s, swapouts+0octets ; release-controls/execution.json ; diagnosticseulement.

- 36 contrôlecausalrelease baseline-1-C-depth0 : **validated**, 10.179417919150374tok/s, swapouts+0octets ; release-controls/execution.json ; diagnosticseulement.

- 36 contrôlecausalrelease baseline-2-C-depth4 : **validated**, 10.323615748811998tok/s, swapouts+0octets ; release-controls/execution.json ; diagnosticseulement.

- 36 relectureprimaire pendantA (aucunprototype) : OpenBMBa64932, qwen35moe.cpp414–421 limite la prédiction àubatch.n_tokens==1, àpartir deattn_post_norm ; notre34 l’étend auxdeuxlignesMTP. Le gateprédictifFlash reçoit le mélangeMLPHC delacouchecourante, alorsquelesHyperConnectionsapprises sontpropresàchaquecouche. Cesdeuxécarts sontdeshypothèsesdecoût/précision, pasdesbugsnumériquesdémontrés ni desgains. AjouterauxdiagnosticsB lescompteursparcouche, la couverturedesvraismisses etlestracesd’IDs (dernièrecouchecomprise même sansprédiction) ; ilspermettrontde tester ensuitela prédictionMTPpremièreligne etuneentréeHCadaptée, sanschangerleprotocoleA ni transformerunrejet34engain. L’amontprévoit aussi fenêtresparcoucheetstagingdistinctduLFU ; cachesuniformes89etstagingCPUglobal4locaux restentexplicitementdifférents.31répartitioncache toujoursnonprototypé ; aucuneprojectionexacte/proportion d’amontsupposéetransférableauM5local.

- 36 contrôlecausalrelease baseline-3-H-depth0 : **validated**, 9.694001494962952tok/s, swapouts+0octets ; release-controls/execution.json ; diagnosticseulement.

- 36 contrôlecausalrelease mtp-0-H-depth0 : **validated**, 10.120352546554237tok/s, swapouts+0octets ; release-controls/execution.json ; diagnosticseulement.

- 36 contrôlecausalrelease mtp-1-C-depth0 : **validated**, 10.180284282374792tok/s, swapouts+0octets ; release-controls/execution.json ; diagnosticseulement.

- 36 contrôlecausalrelease mtp-2-C-depth4 : **validated**, 9.765081220093476tok/s, swapouts+0octets ; release-controls/execution.json ; diagnosticseulement.

- 36 contrôlecausalrelease mtp-3-H-depth0 : **validated**, 10.271199012157652tok/s, swapouts+0octets ; release-controls/execution.json ; diagnosticseulement.

- **36 contrôlecausalrelease diagnostic_complete** ; result.json, aucunevalidationdegain.

- **36A terminé** :8bras/24réponses128incluantchauffes, hash/textes/compteursMTPexacts, swapouts0. HOFF10,0409/9,6940 ; C0 10,1794/C4 10,3236 (+1,4166%C4/C0). HMTP10,1204/10,2712 ; C0 10,1803/C4 9,7651 (−4,0785%C4/C0). DériveH3,58%OFF/1,49%MTP sous10%. Contrôlemanquant ajouté : pasdegrosmalusC0d’intégrationobservé, surcoûtMTPvientbien deLESactifdanscecontrôle. Diagnosticunecellule/mode, aucun gainconfirmé. release-controls/result.json.

- **36B périmètrefinalavantprototype** : garderla productionC34sanschanger sesnumériques ; ajouterdeschamps/helperscfg(test) pourcapturer/rejouer48listes bornées de points(actualIDs,coldIDs,predictedIDs), ycomprisdernièrecouchepredNone. Validationavantécriturecache : actual10/20dans0..512,coldunique/sous-ensembleactual,pred16/32ouNoneconformeaucaller, mêmesIDsréels/coldsaupointrejoué ;≤512points/couche et8Mio/fichier, métadonnéescheckpoint/mode/prompt/phase. Capturerprédictionseuleetcomplet, rejouerlesprédictionsseulesenI/Oseule ; aucuneinformationfuture ni routedifférente. TestdeproductionMoEavant/aprèsmutationsdetraçe, rejetbornes/erreurs etréussiteaprèsrestauration ; méthodevalidatriceCPU etKani réel. Garder64warm+64mesuré parprocessus, enregistrer aussitemps/I/Odupréfilldistincts etcompteursparcouche. HashSHA256deslogitsfinauxetd’unseulinstantanéfinalétats(sérialisationexistante), viaoutil/usr/bin/shasumdéjàemployéparledépôt, enfantdugroupebornéparsuperviseur360s ; pasdenouvelledépendance, nettoyagekill/waitsurécritureoucommandefaillie. Snapshottransitoire≈100–150Mioattendu, mêmeslimites256Mio/swap, arrêteretconserveréchecsiellesfranchissent. RéférenceOFFsameprompt, égalitésétats/logits/MTP ettracesprédiction/complet, nombres/finitudevalidés. OrdreOFF/predict/io/fullpourMAIN/HOLDsansMTP,puisavecMTP ;16processus. Leshorlogessontinstrumentéesetnoncausalementadditives, aucunevalidationdedébitreleaseparB. Preuvesfichiers/binaireetcommandesavantlancement ; outilsCPU/proveursfinis avantGPU.

- **36B suspendu pour la recherche demandée par l’utilisateur** : instrumentation de test partiellement écrite, non compilée, non exécutée et non vérifiée. Aucun processus GPU, benchmark, preuve ou build36B lancé. Le binaire releaseC34 des contrôles36A reste inchangé ; les ajouts36B ne valident aucun gain.35/NT2 reste différé avant prototype.

### FLASHSSD-2026-10-19-37 — audit complet du LES OpenBMB et de ses écarts locaux — recherche terminée

Demande explicite : « fais une bonne recherche pour voir tout ce que tu as oublié vs le les de base ». Rechercher avant tout nouvel essai, sans compiler ni lancer de modèle. Comparer le code amont OpenBMB/llama.cpp-omni (pin a64932ec615e1463158129feaf2f0752d0c07a2e, vérifier aussi l’état actuel) aux sources figéesC34/bdc77f58, à la baselineH20 et aux essais30/32/33/34/36A déjà documentés. Lire documentation, graphes modèle, gestionnaire de slots, experts/I/O, GPU/backend, préfill, options/outils de calibrage et spéculationDSpark ; tracer les appels et les comportements réellement exécutés, sans déduire une implémentation de son README seul. Conserver les identités et les liens source précis dans docs/performance/flash-dflash/flash-les-upstream-audit-2026-10-19.md et docs/measurements/flash-next-ssd-impl/opt-37-les-upstream-audit/.

Distinguer : mécanisme déjà présent avantLES, erreur déjà corrigée30→34, écart encore présent, fonctionnalité dépendant d’un autre modèle/format et hypothèse à mesurer. Évaluer aussi le coût mémoire d’un transfert (M5/24Gio, cache5Gio/89slots/couche, stagingCPU4records global, EXL3 2,05bpw65c89531). Les différences ne sont pas des gains prouvés ; aucun débit, nouvelle parité ni validation15tok/s attendu de cet audit documentaire. Relever les omissions dans les protocoles antérieurs et ordonner les contrôles suivants selon les preuves. Aucun nouveau push de gain sans validation.

- Erratum de journal : certaines lignes terminales générées des campagnes34 disent «33 crible/confirmation» ; leurs chemins opt-34-les-ready et identités C34 font foi. Aucune mesure33 de débit n’a eu lieu. Conserver ces lignes historiques et cette correction explicite.

- 37 périmètre documentaire précisé avant inspection : lire uniquement les en-têtes safetensors du checkpoint restauré pour vérifier la disposition physique des records et les types du gate prédictif ; ne lire aucun payload ni charger MLX. Recalculer depuis les diagnostics34 existants les rapports d’octets/prélectures utiles et les budgets mémoire, sans nouveau passage GPU. Vérifier les SHA des sources figées contre identity.json et conserver les calculs/commandes/manifeste ; une contiguïté par expert n’implique pas un ordre physique par ID entre experts. Les commentaires amont sur partitions, ordre des lectures et métriques doivent être confrontés au code exécutable courant.

- 37 extension de recherche : la documentation primaire renvoie aussi à OpenBMB/MiniCPM-V-Apps. Inspecter ses profils/configurations réellement fournis et son pin moteur pour distinguer les options disponibles de celles effectivement activées par l’app amont. Lecture seule, aucun lancement/build ni téléchargement de poids.

- **37 recherche terminée, aucun gain validé** : [rapport complet](../../../docs/performance/flash-dflash/flash-les-upstream-audit-2026-10-19.md), [identités](../../../docs/measurements/flash-next-ssd-impl/opt-37-les-upstream-audit/sources.json), [contrôles statiques](../../../docs/measurements/flash-next-ssd-impl/opt-37-les-upstream-audit/verification.json). OpenBMB main=a64932ec ; Apps main=fa9d837e, sous-module96bbf617 récupéré depuis tc-mb après lookup absent sur OpenBMB.22fichiers moteur pertinents identiques en SHA entre ces pins ;23fichiers source/doc moteur+schéma et10fichiers app inspectés/empreintés. Comparaison aux trois sources34 archivées, hashes exacts, pas aux ajouts36B non compilés.
- **37 omissions réelles / port partiel** : prélectures encoreCPU avec copie à la demande ; absence d’admission spéculativeGPU persistante et d’évictions utilisant les prédictions ; capacités uniformes89, piste31 jamais exécutée ; extension2lignesMTP étrangère à la garde1ligne amont ; entréeHC du prédicteur non calibrée ; préfill sériel et calendrier d’armement à isoler. Le LFU, les records contigus/preadv direct de demande,4lecteursGCD, les vrais hits en parallèle et le cache conservé en2lignes étaient déjà présents. Les quatre erreurs30→34 restent corrigées, pas encore manquantes. Budgetprédictif local16rangs mais≤4lectures globales, même option8/10 ; pas d’essai release8/10 implicite. Quantification par couche/DSpark entraîné sont d’autres formats/têtes, pas des réglages exacts sur le checkpoint local.
- **37 réanalyse sans GPU** : diagnostics34 MAIN/HOLD OFF octetsfichiers×2,1345/2,0851, prélectures immédiatementutilisées32,81/34,25% ; MTP×1,5212/1,5272 et44,98/46,03%. Retardsutiles9/2/0/0 seulement ; imports≈1,0–1,3ms/token instrumenté, pas une limite de vitesse ni un gain démontré en les supprimant. Les mêmeshits/missesLFU résultent de l’admission àlademande ; le compteurmissesMTP n’est pas un nombre de recordsuniques. Source et calculs JSON conservés ; aucune nouvelle mesure. Les24576records du checkpoint sont chacun contigus en12segments/1248012octets ;413/511pairesIDsvoisines sont physiquementadjacentes par couche, ordrephysique lexicographique partiel. Les48gates sontF16[512,2560]. Lecture des seuls en-têtes, aucun payload.
- **37 contrôles des faux raccourcis** : amontLRUunifié par défaut, partition optionnelle ; argsort_top_k=tri+vue, pas preuve de kernelpartiel ; accumulate_runs statistique sans fusionmultiexpert ; parkMetal conserve lespageshôte. Appprofondeureffective8 malgrécommentaires4 ; préchauffagecalibré/table96tronquée, DSparkoff etp_min0 dansconfigconsultée. Scripts de calibration privés cités non trouvés danslesarbres publics ; aucun réglageglobal15tok/s déduit. Ajouter4slots/couche coûterait228,52Mio,8→457,04Mio,préfill256→304,69Mio : tout essai doitcomptercesoctets ouutiliserles89slots existants. Le rejet34 ne jugepasunLEScomplet.
- **37 clôture** : assertions d’identités/22sources égales/24576records/48gates/4comparaisonscompteurs/lienslocaux passent ; gitdiff--check passe. WorkflowRust PR+push relu, aucunemodificationCI37 nécessaire pourcet audit documentaire ; pasdenouveau runGitHub. Aucunbuild,testmoteur,GPU,solveuroubenchmark37, doncaucunepreuvenumérique/formellenouvelle.36B resteexplicitementsuspendu/noncompilé/nonexécuté,35 différé avantprototype ; sourceslocalespréexistantes préservées. Aucunpush,releaseouappinstallée ;15tok/s toujoursnonatteint.

### FLASHSSD-2026-10-19-38 — prélectures GPU persistantes et évictions prédictives, budget fixe — préenregistré

Demande utilisateur : implémenter ces deux mécanismes LES manquants, mesurer sans puis avec MTP, viser15tok/s et pousser tout gain confirmé sans accroître RAM/swap. Relus37,30–34/36A,14/12 ; ce n’est pas une répétition du stagingCPU34 rejeté. Formal-proof-skill et références Rust/C++/Python chargés, Ponytail full. Source de départC34 archivée, HEADfb782d98/H20release7a9a2120 immuable. Archiver séparément les trois sources36B inachevées et leur diff contre34 avant de remettre ces seuls fichiers àC34 ;36B reste noncompilé/nonexécuté et n’entre pas dans la validation38. Les autres modifications préexistantes restent préservées/signalées.35/31 ne sont pas lancés par38.

Hypothèse : supprimer les copies critiques et conserver les prélectures dans les slotsGPU permet la réutilisation intertokens ; protéger les IDs prédits lors des évictions peut réduire les relectures. Risque : pollution LFU et trafic spéculatif, signalHC/MTP inchangé de34 à isoler ; aucun gain présumé. Conserver les4272slots existants (48×89=5331507264octets), ne pas ajouter de banque de préfill ni de poids ; supprimer les4buffersCPU4,76Mio. Au plus4lectures spéculatives globales, profondeur2/4 et16rangs/ligne comme34, zéropar défaut. Prélecturesdirectes dans les banques persistantes avec étatpending ; publication sur le thread d’inférence après achèvement et seulement si pas déjà installé par la demande. Aucun wait de cohorte sur le chemin d’inférence ; les expertsencorepending suivent une vraie lecture de demande dans un autre slot. Réserver une marge permettant toujours la cohorte10/20dans les petitscaches ; pending exclu des hits/allocations/évictions, invalidation préserve les écritures en cours. Réutilisation/lecture suivante et Drop doivent drainer les consommateurs/propriétaires réels ; aucun pointeur GPU non possédé ni MLX appelé depuis lesworkers.

Portée : ExpertCache CPU (claim/publish/pending/protection prédictive, aucune fréquence de demande fictive), poolRust borné et FFI de lecture possédée (clones des tableaux conservés sur le thread principal jusqu’à réception/join, buffersstables/segmentsvalidés, compteur des octets effectivement lus y compris partiels), SsdMoe et appelantsFlash/verify_pair, testsréels etCI. Le routage réel, les10experts calculés et l’ordre de réduction restent exacts. LFU vieilli conservé ; priorité aux victimes non prédites, fallback borné si toutes protégées. Un résultatpréchargé nonutilisé peut rester en cache ; ne plus exiger les mêmeshits/misses queH20. Éviction et cache persistant à qualifier séparément en testsCPU/physiques avant mesure de leur combinaison ; pas de nouveau réglagepublic pour une variante non demandée.

Correctionavantvitesse : régressionsCPU transitions/fauxhit/doublon/pending/échec/invalidation/marge10/20/horloge et étatfini/séquences déterministes, mutants pertinents détectés. HarnaisKani sur les véritables fonctions, entrées symboliques et couvertures pending/publish/refus/protection/fallback, limite120s/harness au premiertriage ; timeout/ICE explicitementnonvérifiés. C++ lecteur possédé et intervalles, sourceCBMC aveccontextecompilation réel, ASan/UBSan/TSan ; pasdepreuveGPU implicite. OraclesSSD indépendants caches10/20/24/89,1/2lignes/hotcold/prélecturescorrectes/fausses/tardives/erreurs/reprise et duréesdevie/drop. Tronc16positions+held, logits248320etétats complets, têteMTP, verify_pair commits1/2, sessionsetbridgebudgets1/2/3/17/refus/annulations. Sélectionphysiqueexplicite, unmodèle/processus ; pasdeprofilà32snapshots. Fmt/ClippystrictCPU+MLXchat/build livré/suitespertinentes, workflowsPR+push misàjour si nécessaire. Scripts bornés/paritéfausse en échec/enfantsjoints, erreursetpreuves conservées.

Débit seulement après qualification de la source finale figée : M5/24Gio, checkpoint65c89531EXL32,05/MLX0.32.2, secteurconstant, applicationsouvertes, cache5Gio89/allocator512Mio/readers4/overlap1/ctx4096. OFF d’abord puisMTP : MAIN/HOLD H-C2-C4-H, chaqueprocessuschauffe128+2mesures128 (127decode), hashes/textes128H20etpréfixes64historiques, compteursMTP exacts. Candidat≥1%plusrapideque le meilleurdes2H surchaqueprompt, dériveH≤10%, intra≤1,25, surpluspicprocessus/swapouts≤256Mio/bras ; un résultat favorable reste un crible. Confirmationmodeéligible8bras H-C/C-H surMAIN/HOLD, chauffe128+3mesures128, toutespaires≥1% et étendue≤3points/prompt, mêmeslimites ; arrêtconservateur siéchec, sansrelancepourbruit.360s/bras, enfantsjoints, aucuncompileur/proveur/autremodèleGPU pendantmesure. ComparaisonC0 du mêmebinaire en diagnostic si unmalusd’intégration estsuspecté, pasunevalidationdegain. Pousser dansPR34dèsmodedegainconfirmé ; préciser optionexpérimentale etmode réellementvalidé, aucuneinstallation/merge/release. Identités, commandes etmatrice conservées dansopt-38-les-gpu avantGPU. Siuneerreurnumérique/mémoire estdétectée, arrêter, corriger etreprendreuniquementlescontrôlesaffectés.

- **38 premier prototype local, qualification en cours** : suppression du stagingCPU, leasesC++ possédées sur le thread principal, lecturesOS workers4 et publication globale des slotsGPU ; cachepending/protection prédictive/LFU/marge10–20. Aucun passageGPU ni débit38. Première compilationCPU échoue : modulepoolMLX compilé dans la configurationCPU (4importsarray manquants). Échec conservé dans checks/initial-cpu-compile.txt ; séparer le pool GPU des fonctions ordreprédictionsCPU, puis relancer les mêmes contrôles.

- **38 contratsCPU/C++ première qualification** :15tests cache ciblés, suiteCPU92passés/2ignorés, releaseMLX112passés/107ignorés, ClippystrictCPU/MLX etbuildrelease passent. C++235cas ASan+UBSan et235TSan passent, syntaxeharnaisC++ passe. Kani0.68 publication24slots :703obligations0échec/7inatteignables,4/4covers ; admission24slots/pending0..4 :1112obligations0échec/17inatteignables,2/2covers, unwind25 assertions conservées. Réserve réelle2routes/10slots timeout120s, poolréelMLX ICEavantobligations, CrossHair absent ; nonvérifiés. Ajout avantGPU du harnaisvictimes10slots symboliques et du remplissageréel de la demande concurrente dansletestpossédé, puis contrôlesaffectés. CBMC absentduPATH mais binairebundléKani trouvé : tentercefront-endC++réel sansstub avant deconclure indisponible. Surveillanceswap ajoutéeauxsuperviseurs38 chaque2s (H etCidentiques), seuil256Mio inchangé ; scripts enpréparation, aucunpassageGPU.

- **38 preuvevictimes : contre-exemple détecté**,1/961obligations échoue,3/3covers ; la classification automatiqueunverified dansaffected-checks.json est insuffisante, il s’agit de VERIFIED-FAILED pour lapropriété assertion. Récupérer le playbackconcret etrejouer surCPU natif avantGPU ; nepasrestreindre ledomainepourduvert. CBMC6.11bundlé tenté réellement : parsinglibc++duSDKmacOSnonpris encharge, nonvérifié ; log conservé.

- **38 contre-exemple victime rejoué** : payloadKani conservé (4vecteurs dont1assertion/3covers), casassertion natif passe et1024masquesdeprotection aveccompteurs/âgesextrêmes passent. Problème présumé de modélisation du comparateur booléen detuple, pas de bug moteur natif démontré. Remplacer danslecodeeffectifla prioritéboolpar u8(0/1), ordreidentique sanshypothèse/stubsupplémentaire, puis relancerlemêmeharnais/domaine120s avantGPU. ErreurCLIplayback exigeant-Zconcrete-playback conservée, secondecommande effective18s. Aucun débit38 mesuré.

- 38 prioritéentière : mêmeharnaisvictimes10slots,955obligations0échec/13inatteignables,3/3covers, unwind12 ; casnatif et1024masques passent. Trois mutations fauxhit/protectionignorée/doublon détectéesparassertion. La mutation suppressiontotalemarge provoque bien uneerreurNoSlot/testFAILED maislegarde attendait uneassertion ; échecdusuperviseur conservé, source restaurée SHA18864a8e. Compléter parunevraiemutationoff-by-one demarge pourqualifier safontière, sanschangercritèresnumériquesouperformance.

- **38 source finale figée avantGPU** : identité/final-runtime.patch+4sourcesarchivées, binaires ROOTbuild/flash-opt-38/les-gpu, checks source93CPU/2ignorés et113release/107ignorés,100Pythonpassés ; format/lints/build passent. Kani publication24/admission24/victimes10 validés dansleursdomaines/covers ; réserve2routes10 timeout120s répétéjustifiéparprioritéentière, FFIpoolICE, CBMCSDKparse etCrossHairabsent restentnonvérifiés.17processusqualité prévus dansquality-matrix.json, comprenant31testsRust physiques etbridgebudgets1/2/3/17 ; pasdeprofil32snapshots. Binaires etmodèleunique, compilations/proveurs terminés avantGPU ; secteur100%, swapallouépréexistant≈1,8Gio distinctdudelta. Aucun débit38 encore mesuré.

- 38 qualité owned-persistent-ffi : **passed**, swapouts+0octets ; quality.json/log.

- 38 qualité staged-ffi : **passed**, swapouts+0octets ; quality.json/log.

- 38 qualité les-full-state : **passed**, swapouts+0octets ; quality.json/log.

- 38 qualité ssd : **passed**, swapouts+0octets ; quality.json/log.

- 38 qualité flash_attention_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 38 qualité flash_components_match_reference_on_identical_inputs : **passed**, swapouts+0octets ; quality.json/log.

- 38 qualité flash_hc_write_matches_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 38 qualité flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; quality.json/log.

- 38 qualité flash_mtp_head_matches_reference_and_cache_only : **passed**, swapouts+0octets ; quality.json/log.

- 38 qualité flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; quality.json/log.

- 38 qualité flash_norms_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 38 qualité flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; quality.json/log.

- 38 qualité flash_ple_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 38 qualité flash_projections_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 38 qualité flash_qsa_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 38 qualité held : **passed**, swapouts+0octets ; quality.json/log.

- Erratum38comptagetestsqualité : matrice17processus=23testsRust physiques+1parcoursbridge, pas31 (l’ancien34incluait8diagnosticsnatural64 retirésici). Lescomptagesattendusdelamatrice/superviseurfontfoi ; aucune sélectionviden’avalidéuncontrôle.

- 38 qualité bridge : **passed**, swapouts+0octets ; quality.json/log.

- **38 qualitéGPU terminée** :17processus/23testsRust physiques+bridge deproduction, touspassent etswapouts+0octet chacun. Bits desMoE, logits/étatsdutronc16+held, têteMTP, commits1/2 etsession, budgets1/2/3/17/refus/annulations/reprise vérifiés ; lecturesdirectes/possesseursdétruits/partiels7octets/cachepersistant/marges10/20/24/89 couverts. Comparaisonauxoraclesindépendants etparitécomplèteavantdébit ; aucune preuveformelleGPU revendiquée. DémarrerlecribleOFF H-C2-C4-H MAIN/HOLDinchangé, puisMTP, binairesfigése94c5d11/52f81eca.

- 38 crible MAIN-0-depth0 : **validated**, 9.709417778720859tok/s, swapouts+0octets ; screen/execution.json.

- 38 crible MAIN-1-depth2 : **validated**, 9.757603070176277tok/s, swapouts+0octets ; screen/execution.json.

- 38 crible MAIN-2-depth4 : **validated**, 9.985579680670114tok/s, swapouts+0octets ; screen/execution.json.

- 38 crible MAIN-3-depth0 : **validated**, 9.523402041303296tok/s, swapouts+0octets ; screen/execution.json.

- 38 crible HOLD-0-depth0 : **validated**, 9.312097133550685tok/s, swapouts+0octets ; screen/execution.json.

- 38 crible HOLD-1-depth2 : **validated**, 9.498018696881033tok/s, swapouts+0octets ; screen/execution.json.

### FLASHSSD-2026-10-19-39 — revuecomparative38 contreLES après douteutilisateur — recherche préenregistrée

Nouvelle demande «cherche mieux dansLES» pendantcrible38OFF. Reprendre37sansrefairesonauditgénéral : comparer maintenantleprototypeGPU38figée94c5d11 aucheminwindowLES effectivementexécuté, qui n’existaitpasdansC34audité37. Cherchererreursd’ordonnancement/éviction/admission/pending/publication/prefill etsignald’entréeduprédicteur ; tracerlescallersetcontratsdanslesdeuxcodes, documentationconfrontéeaucoderéel. RechercheprimaireGitHub/pin37etétatactuel ; aucunprototype, build, solveur ou secondGPU39 pendant38. Lesmesures38restentpropresaucandidatfigé ; stopimmédiatsinécessairepourcorrection/sécurité, sinonconserverlesrésultatsdiagnostiques sanslesrendrecausauxpourunfuturcorrectif. Préenregistrerchangements/protocoleavanttoutprototype39. Preuves/constatsdansopt-39-les-gpu-review ; avantclôturequalifierchaqueécartenbugavéré, hypothèseperformanceoucomportementconforme.

- 38 crible HOLD-2-depth4 : **validated**, 9.737096436132823tok/s, swapouts+0octets ; screen/execution.json.

- 38 crible HOLD-3-depth0 : **validated**, 9.529228935135572tok/s, swapouts+0octets ; screen/execution.json.

- **38 crible terminé : screen_complete**, profondeurretenue=4 ; screen/result.json. Aucun gain définitif avant confirmation.

- **38 cribleOFF complet** :8bras/24réponses128exactes, swapouts0 ; profondeur4éligibleMAIN9,98558vsmeilleurH9,70942(+2,844%),HOLD9,73710vs9,52923(+2,181%). Profondeur2échouecritèreMAIN. Confirmationnonlancée/pasdegainconfirmé ; utilisateurdemandeunenouvelleinspectionLES.

- **39 contrôleCPU ciblé avantprototype**, protocole précisé :38OFFterminéetGPUàl’arrêt, laisserconfirmation/MTPenattentedelarevue (pasdechangementdescritèresni derejeuOFF). LierunpetitharnaisRustauxvéritablesExpertCachepublicsdelabibliothèqueCPUdéjàcompiléeetidentifiée, cache24/89rempliuniquementparcohortes10, puisprédictions511→510 etpublication ; enregistrerquelslot estvictimeetlarétention511. Répéteraveceffetdevraiedemande511pourisolerfréquence0/1. Contrôleborné60s/enfantsjoints, commande/empreintes/sourceC38inchangés ; c’estunerégressiondiagnostique, pasune nouvellepreuveKani niungain. Cettequestionestnouvellecar34n’admettaitpasd’expertsnonutilisésdanslecache,37nepouvaitdoncqualifiercetteinteraction. AucunemutationducandidatGPU38.

- **39 écartadmission reproduit surimplémentationréelleCPU** : caches24et89pleinsparcohortes10, prélecture511jamaisdemandée évincéeparlaprélecture510suivante (mêmeslot), maisresteaprèsunevraiedemande511. Quatrecasexécutés, assertiondecontratLRUéchouesurC38(exit101 attendu), tracesetSHA rlib/source conservés. Aucune divergence deslogitsdéduitedececonstat. Deuxièmecontrôle préenregistré avantlancement : fuzzCPUdéterministe viamêmesAPIs, seed39,≤10000transitions/capacité24/89, observateurindépendantdesétatsReady/Pending/Libre ; chercheruneévictionReady alorsqu’unLibreexiste, avecpublicationséchouées/doublons/routage10/pending≤4. Source/binaireGPU38inchangés, modèleGPUarrêté ; unecontre-exemple estunecorrectiondepolitiqueàtester,pasun15tok/s.

- **39 recherche etdeuxreproductions terminées** : pinGitHubrestea64932ec(main19oct06:48Z) ; sources/empreintesconservées. (1) AdmissionLFU0évinceimmédiatementuneprélectureReadyneuveàlaprédictionsuivante, repro24/89×non-demandée/demandée :4cas, assertionsLRU échouentattendues. (2) Fuzz viaAPIsréelles/observateurindépendant(seed39,pending≤4/cohortes10) :pasdecontre-exempleen10000transitions24, maisslotReady56évincéaupas1471encache89alorsqueslot78libre ; logs64dernièrestransitions, échecassertionattendu. Aucuneerreurlogitsprouvéeparcescontrôles, ce sontdeuxproblèmesdepolitiquedecache. Écartsconfirmésaussi : publicationnefaitpasavancerlarécence commeLRUamont ; plafond4jobsdirectshéritéduCPU, alorsqueLESprofondeur8fait2vaguesavec4lecteurs. MTP2lignesetentréeHCrestentdeshypothèsesdéjàlistées37, pasdenouveauxbugsavérés. Piste «evaldesbanquessynchronisetoutGPU»écartéeparlectureMLX0.32.2array.cpp132–161/transforms364–378 : uneentréeavailable retourneimmédiatement, pasdebarrièreglobale implicite. Lesworkersnerecopientpaslespoids ; pending/lifetimes etnon-waitcorrespondentbienaucontratamont. Aucun débit39.

- **38 clôture du prototype au profit39A** : source/binaire/qualité23physiques+bridge etcribleOFF8bras/24réponses conservés. +2,844%MAIN/+2,181%HOLD neconstituentpasungainconfirmé. ConfirmationOFF etcribleMTP **nonlancés**, reportésexplicitementauprochaincandidataprèslescontre-exemples39 demandés ; aucunpushdegain38, pasdecritèreassoupli ni derejeu38pourbruit. Mémoirecache5Gio/processuspic≈9,3Go etswapouts0 sur38 ; modèle/appinstalléeinchangés.

### FLASHSSD-2026-10-19-39A — correction admission LRU LES et priorité des slots libres — préenregistré

Suiteauxdeuxcontre-exemples39, implémenter seulementlapolitique cache : choisirunLibreavanttoutReady ; conserverLFUpourlookahead0 etutiliserLRUquandlesprédictionsLESsontactivées ; faireprogresserlarécencelorsd’uneprélecturepubliée sansinventerunefréquencededemande. Pendingexclu,protectionprédictive/fallback etcohortes10/20inchangés. HorlogeMAX : refuserlapublicationenlibérantlaréservation,aucunfauxhit. Nechanger ni prédicteurHC,ni MTP,ni4workers/plafond4jobs,ni banques4272/5Gio,ni kernels. L’extensionlot8 serauneétape distincte aprèsqualificationA ; pasdegainprésuméenlesmélangeant.

Avantvitesse : transférerlescontre-exemplesversrégressionsCPUetconfirmerqu’ilsdétectentC38 (preuvesexternesdéjàconservées) puispassent39A ; boundaries/free/pending/LRUvsLFU/clock/duplicatestestés, propriétéseed39≤10000transition24/89 surimplémentationréelle. Kani effectifbornes10/24, couverturesLFU/LRU/libre/pending/protection/fallback/publicationMAX,120s/harness ; réserveglobale2routes10resteàtenteraprèschangementvictimes ettimeouts conservés. SourceRustskilldéjàchargé, pasdedépendances ; C++directowned/leaseinchangé, réutiliserASan/UBSan/TSan38seulementsihashesidentiques. Fmt,ClippystrictCPU/MLX, suiteCPU etreleasecomplètes, buildmlx,chatdefault/direct-metal,100testsPython/superviseursaffectés ; CIcibleKanimiseàjour. Numeriquesavantdébit : même17processus/23testsphysiques+bridge1/2/3/17/refus/annulation/états/logits16+held/MTP, sourceetbinaire39Afigésdansopt-39a-les-lru, sélectionseuleunmodèleGPU, aucunprover/compilependantGPU.

Débit39A sourcefinale : nouvellecampagnejustifiéeparchangementdepolitique,pasrelance38. M5/24Gio/secteur/appsouvertes,checkpoint65c89531EXL32,05/MLX0.32.2,cache5Gio89/allocator512Mio/readers4/overlap1/ctxmax4096prompts courts. OFFpuisMTP H20-C2-C4-H20 MAIN/HOLD, chauffe128+2mesures128(127decode), hashes/textes128H20/préfixes64 etcompteursMTPexacts. Candidats≥1%faceplusrapidedes2Hsurles2prompts, dériveH≤10%,intra≤1,25,surpluspic/swapouts≤256Mio, observateurvm_stat2sidentique H/C,360s/enfantsjoints. Confirmationmodeéligible8bras H-C/C-H MAIN/HOLD×2, chauffe128+3mesures128,toutespaires≥1%/étendue≤3points/prompt/mêmeslimites, arrêtconservateurpossible ; pasdererunpourbruit. PousserdansPR34dèsgaineffectivementconfirmé, pasdemerge/release/install, préciserlesmodes. Rapports/commandes/preuvesdansopt-39a-les-lru ;15tok/stoujoursobjectifnonatteint. Avantfin,qualifiertoutessainonlancé/échoué/interrompu/achevé.

- **39A vérificationphase1** :19testsCPUcache passent ; les4casd’admission etlesdeuxfuzz10000transitionsrejoués contrelarlib39A passent désormais (lesmêmesharnaisavaientéchouéC38). RevueappelantsavantGPU : activerLRUuniquementdansprotect_predictions oubliaitlacouche0, quine reçoitjamais de prédictiond’unecoucheprécédente. Corrigerl’activationdanslecheminSsdMoedèsqu’unpoolLESestattaché, couche0comprise ; LRUresteabsentpourunmodèlesanspool. Ajouterune régressionGPU deproduction : cache89rempliavecde vraisrecords, expertfréquentmaisancienetnonrouté, puisforwardavecpreloadpool/nextNone : doitêtreévincéLRUetgarderbitsexactsoracle. Cecontrôleajoute1testSSD (9au lieude8), mêmes17processus/24testsphysiques+bridge, source/binairesnonencorefigés. Réexécuterlescontrôlesaffectés ; aucun débit39A lancé.

- 39A phase1 inspectée :96testsCPU/2ignorés,116releaseMLX/107ignorés,100Python passent ; format/lints/build passent. Kani publication24 :736obligations/7inatteignables/5covers ; admission24 :1125/17/2 ; victimes10 :974/13/5 ; libres10 :945/13/3 ; LRU10 :935/14/4. Zéroéchecet19/19covers, assertionsunwindconservées ; réserve2routes10timeout120s doncnonvérifiée. Avantcorrectionactivationcouche0, lancerlanouvellerégressionphysiquesur39Av1 :doitéchoueruniquementsurmarqueurLFUaprèsoracleexact ; rebuildtestseulementpuisGPUisolé90s/swap256Mio/join. Conserverl’échec, activerLRUdansforwardetrelanceravecqualitéfinale. Preuvesdansopt-39a-les-lru.

- 39A qualité layer0-before : **failed**, swapouts+non mesuréoctets ; quality.json/log.

- **39A couche0 reproduite avantcorrection** : nouvelleentréephysique réelleremplit89records, oracleMoEindépendant bitàbit passe puisassertionLRUéchouecommeattendu(exit101/1test). Processusjoint, swapouts+0octets ; layer0-before/identity.json,quality.json,layer0-before.log. Correctionactivationdansforwardavecpoolattaché, sanspoolresteLFU. Publication/victim/claim inchangésdephase1, réutiliserleurs5preuvesKani avecdomaines/19coversinchangés ; réservereste timeout. Relancerformat/lints/suitesCPU+MLX/build etqualitéphysique finale9SSDavantvitesse.

- **39A sourcefinalefigéeavantGPU** :6contrôlesaffectés passent(fmt/ClippyCPU+MLXchat/suites96CPU2ignorés,116release108ignorés/buildlivré),6superviseursformat/lintpassent. Les5harnessesKani et3fonctionsréelles vérifiées restenttextuellementidentiquesàphase1(SHAparfonction dansreused-kani-properties.json) ; ASan/UBSan/TSanréutilisésavechashesC++identiques38. Réserve2routes10timeout, FFIpoolICE/CBMCSDKparse/CrossHairabsent toujoursnonvérifiés. Binairesfigés {'/Users/justin/Documents/mix-stq1_0/build/flash-opt-39a/les-lru/mlxl3_native-28585053ede733ec': 'a64456ea571d4cc60b1338ca2490ad4a522b23c4115bea3e6461773ff2052ef3', '/Users/justin/Documents/mix-stq1_0/build/flash-opt-39a/les-lru/mlxl3-rs': '52b7b6bb77981ef8f7a76749b0077e422b692ccfdbbcad6d7da7e0312c771aea'} ; identité+patch+sourcesarchivés. Qualité17processus/24testsphysiques+bridge prévue ; compilateurs/proveursarrêtés avantGPU. Aucun débit39A.

- 39A qualité owned-persistent-ffi : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité staged-ffi : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité les-full-state : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité ssd : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité flash_attention_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité flash_components_match_reference_on_identical_inputs : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité flash_hc_write_matches_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité flash_mtp_head_matches_reference_and_cache_only : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité flash_norms_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité flash_ple_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité flash_projections_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité flash_qsa_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité held : **passed**, swapouts+0octets ; quality.json/log.

- 39A qualité bridge : **passed**, swapouts+0octets ; quality.json/log.

- **39A qualité complète validée avant débit** : 17 processus joints, 24 tests Rust physiques et bridge de production budgets1/2/3/17, refus/annulation/reprise passent ; swapouts +0octet pour chaque processus. La nouvelle régression couche0 échouée avant correction passe ; logits248320, états16+held, têteMTP et commits1/2 contrôlés. Ce sont des tests numériques et de parcours, pas une preuve GPU/concurrence. Lancer le crible OFF H20-C2-C4-H20 MAIN/HOLD inchangé, binaire52b7b6bb figé et sans compilateur/proveur concurrent ; MTP après OFF.

- 39A crible MAIN-0-depth0 : **validated**, 10.268493788630735tok/s, swapouts+0octets ; screen/execution.json.

- 39A crible MAIN-1-depth2 : **validated**, 10.157249751765452tok/s, swapouts+0octets ; screen/execution.json.

- 39A crible MAIN-2-depth4 : **validated**, 10.058250524113053tok/s, swapouts+0octets ; screen/execution.json.

- 39A crible MAIN-3-depth0 : **validated**, 9.881346291500385tok/s, swapouts+0octets ; screen/execution.json.

- 39A crible HOLD-0-depth0 : **validated**, 9.832466996019214tok/s, swapouts+0octets ; screen/execution.json.

- **39A diagnostic naturel préenregistré avant tout nouveau passage** : après les cribles OFF puis MTP du binaire figé, réutiliser le test existant `flash_light_profile_preserves_natural_decode` avec le même binaire test a64456ea. La campagne34 avait une admission CPU différente ; ses compteurs ne décrivent pas le cache GPU/LRU39A. Nouvelle question : les prélectures persistantes réduisent-elles les vraies demandes et quels octets/temps supplémentaires compensent le bénéfice ? MAIN/HOLD × OFF/MTP × profondeurs0/4 =8processus, un modèle GPU à la fois, 64warm+64mesuré, cache5Gio89/allocator512Mio/readers4/overlap1/secteur/apps ouvertes,360s/processus, vm_stat2s et plafondswap256Mio, surpluspic≤256Mio face au contrôle0 du même prompt/mode. Oracles64 H20 historiques : hash et texte exacts,248320logits finis, compteursMTP identiques ; aucun snapshot complet supplémentaire. Enregistrer hits/misses (lignes routées, pas records uniques en T2), octets totaux/demande/prélecture, admissions/réutilisations/retards/échecs, horlogesroute/fill/publication et tête/verify/repair. Horloges de test imbriquées/chevauchantes, non additives et sans statut de gain de débit release. Reprendre le validateur34 et le superviseur mémoire39A, exercer leurs cas d’erreur avant lancement ; ne pas changer les critères des cribles ni modifier le runtime figé. Réserver le lot8 à un essai distinct après ces diagnostics ; pas de prototype8 à ce stade.

- 39A crible HOLD-1-depth2 : **validated**, 9.624291417408742tok/s, swapouts+0octets ; screen/execution.json.

- 39A crible HOLD-2-depth4 : **interrupted**, non mesurétok/s, swapouts+non mesuréoctets ; screen/execution.json.

- **39A crible terminé : interrupted**, profondeurretenue=None ; screen/result.json. Aucun gain définitif avant confirmation.

- **39A arrêté à la demande explicite de l’utilisateur, publication de l’état actuel autorisée** : SIGINT du superviseur puis nettoyage du groupe enfant, tous les enfants lancés sont joints. Crible OFF :6bras terminés/18réponses128exactes,1bras HOLD4 interrompu,1témoin HOLD non lancé. MAIN H10,26849/C2 10,15725/C4 10,05825/H9,88135tok/s ; HOLD H9,83247/C2 9,62429, autres débits non mesurés. Les6bras complets ont swapouts+0octet ; aucun gain39A validé, résultatparity_completefalse/selected_depthnull. Les17processus de qualité déjà terminés restent validés (24tests physiques+bridge), distincts de la campagne de débit interrompue. CribleMTP et confirmationsOFF/MTP non lancés ; diagnostics naturels64 préparés mais NON EXÉCUTÉS/NON VÉRIFIÉS ; lot8 non implémenté. Arrêter tout essai et ne pas en lancer d’autre. Conserver les scripts de diagnostic en préparation, aucun statut de validation implicite. `stopped-by-user.json` et `screen/result.json`. Pousser maintenant source/tests/rapports/preuves dansPR34 selon la nouvelle autorisation, même sans gainLES confirmé ; optionLES expérimentale désactivée par défaut, aucune installation/merge/release. Les rapports et essais27–38 préexistants de cette même tâche sont inclus comme historique, pas présentés comme nouvelles validations39A ; binaires/dSYM locaux exclus du commit et checkoutROOT préservé.

- **39A publié pour inspection** : commit moteur/tests/rapports `a112e96959b7081216a83159f3eb06fa39860a11` poussé sur `codex/flash-next-ssd-205`, [PR34](https://github.com/0xZKnw/mlxl3/pull/34). Source exécutable identique au binaire52b7b6bb déjà qualifié ; aucun nouveau test après la demande d’arrêt. Campagne OFF interrompue, MTP débit/confirmations/diagnostics supplémentaires non lancés, aucun gainLES confirmé. Binaires/dSYM exclus ; checkoutROOT préservé. `publication.json`. CI du nouveau commit à consulter séparément, aucune affirmation de CI verte.
