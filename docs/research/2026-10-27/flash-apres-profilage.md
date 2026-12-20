# Flash · après profilage — 2026-10-27

[Journal du mois](../2026-10.md) · [Recherches](../README.md)

### POSTPROFILE-01 — préflight interrompu, aucun GPU lancé

Essai prévu : ops20/40/80 avec40MB constant, distinct des anciens1000ops/1024MB rejetésQwen3.6. La préparation s’est arrêtée sur une assertion de préflight avant création de l’ancre/plan ; la tentative suivante de superviseur a refusé l’absence d’ancre. Aucun modèle n’a démarré et aucune vitesse n’est mesurée. Diagnostic exact dans docs/measurements/post-profile-20261027/preflight-failed.json. Réparer uniquement la préparation ; aucune nouvelle ancre tant que conditions de lancement non réunies. Le défaut de séquencement des appels préparateur/lanceur est corrigé en inspectant désormais l’exit avant lancement.

**POSTPROFILE-01 protocole avant GPU.** CibleFlashNext/M5/MLX0.32.2/cache3Gio/53slots/alloc64Mio/overlapHot/lookahead0 inchangés ; prototype=seulement MLX_MAX_OPS_PER_BUFFER20/40/80, MLX_MAX_MB_PER_BUFFER40 constant. Le seuilpréparateur10Go libres+filebacked était une heuristique, pas la gardeSwap ; pour les tests légers sansInstruments/événements volumineux, employer8,5Go de disponibilitéestimée (dernierpicnatifmesuré7,55Go). Gardes effectives secteur/quiet/zéroSwapout/RSS10Gio/footprintCLI<12Go inchangées. Si la pression réelle déclencheSwap, interrompre et ne pas annoncer un résultat.

Qualité : oraclecompletindépendant≥5steps,248320logits complets byteexacts etétatsGDNcouplés byteexacts/routes ; reset/erreurs ; composantsQSA/PLE/GDN auxentréesidentiques ; Arrayraw39GPU/3Float64/134reads/source-onlywait pour20/80. A40 oraclecontrôle puisC20/C80. TestsPhysiques explicites/exclusifs, mêmebinairelibtestd4 ; aucune compilation/proveur ni autre modèle pendantGPU. Ancienne expérience1000ops/1024MB Qwen3.6rejetée conservée ; raisonsnouveautest : modèle/M5/périmètre borné20/80 etprofilageencodage, pasmêmeconfig.

Après qualité uniquement : piloteCLIproductiona60 ARMAIN128,1chauffe+2mesures/processus, ordreA40,C20,C80,A40 ; décodage/préfill/mémoire distincts, hashes/textesgolden nonvides. Gagnant candidat à confirmer ordreinverse etMAIN/HOLD128/3répétitions, puisMTP/DF si intégrationdéfautFlash. Ne pas étendreunparamètreglobalauxautresarchitecturessansvalidation. Aucun code/app/pushmodifié à cette étape. Varianceuserautorisée ne dispense ni parité ni zéroSwap. Protocole/identités/preuves dansdocs/measurements/post-profile-20261027/.

- 45-Q/R processus quality-ops40-flash_matches_independent_reference_states_and_logits : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/quality-plan-result.json.

- 45-Q/R processus quality-ops20-readback_profiling_preserves_layouts_errors_and_overlap : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/quality-plan-result.json.

- 45-Q/R processus quality-ops20-flash_matches_independent_reference_states_and_logits : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/quality-plan-result.json.

- 45-Q/R processus quality-ops20-flash_components_match_reference_on_identical_inputs : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/quality-plan-result.json.

- 45-Q/R processus quality-ops80-readback_profiling_preserves_layouts_errors_and_overlap : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/quality-plan-result.json.

- 45-Q/R processus quality-ops80-flash_matches_independent_reference_states_and_logits : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/quality-plan-result.json.

- 45-Q/R processus quality-ops80-flash_components_match_reference_on_identical_inputs : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/quality-plan-result.json.

**POSTPROFILE-01 qualité passée avant vitesse.**7tests physiques sélectionnés explicitement passent/0ignoré, tousprocessusjoints/zéroSwapout : A40 oracle5steps ; C20/C80 Array134reads+39GPU+3F64/source-onlywait, oracle5steps/logits248320/GDNcouplébitexact/routes, etcomposantsGDN/QSA/PLE/HCentréeidentique. Mêmebinaired4/optionsmodèle, pasdesortiesvides. Ceci ne constitue pasune preuveuniverselle128états. Pilotepréenregistré préparéordreA40,C20,C80,A40, CLIa60/MAIN128/1chauffe+2mesures/parprocessus, même3Gio53slots/40MB, aucuneInstrumentationInstruments. Vérificationgoldenexterne encoursdebranchement avantlancement.

- 45-Q/R processus A40-before : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/pilot-plan-result.json.

- 45-Q/R processus C20 : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/pilot-plan-result.json.

- 45-Q/R processus C80 : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/pilot-plan-result.json.

- 45-Q/R processus A40-after : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/pilot-plan-result.json.

**POSTPROFILE-01 pilote terminé — non concluant, variantes non retenues.** 4processus/4chauffes+8mesures MAIN128, tousjoints/zéroSwapout/goldenexterne validé/comptes128/127 ; qualité7tests déjàpassée. A40avant 11,1302/11,1180tok/s (moy11,1241), C20 10,9420/11,0176 (10,9798), C80 10,5648/10,3722 (10,4685), A40après 10,7017/10,4654 (10,5836). Dérivecontrôle−4,86% : pasdegaincausalétabli, pasd’intégration ni publication. TTFTparréponse/mémoire/provenance danspilot-inspection.json etrapportsbruts. Pasdeconfirmationinverse/HOLD/MTP/DF : aucungagnantpilote.

### POSTPROFILE-02 — seuil de ressources Metal, préenregistré avant essai

Hypothèse distincte : compter seulement les opérations ne suffit pas ; MLXv0.32.2 suit aussi les ressources uniques enregistrées dansCommandEncoder::set_input_array et sonseuilMLX_MAX_MB_PER_BUFFER. Comparer20/40/80 pourceseuil enfixantMLX_MAX_OPS_PER_BUFFER=40 ; lesindicationsMBsontlenomduparamètreMLX, pasunplafondRAMphysique. Modifierlebudgetdecommandes peutchangerlatencederemiseGPU etcoûtencodage ; aucunebarrièredehazarddésactivée. Nouvelle raison vs1000ops/1024MBrejeté : FlashNext/M5/profilprécis, changementisolé/borné. Sourcev0.32.2 device.cpp etutils.h déjàinspectée, aucuneéditionMLXglobale.

BaselineCLIa60/libtestd4/HEAD7978arbrelocalfigé/optionsmodèleinchangés, cache3Gio53slots, sansInstruments. Qualité avantvitesse : pourMB20et80 oracleindépendant5steps/248320logits+GDNbitexacts, composantsidentiquesetArray134reads ; mêmesgardesstrictesancrew6, pasdecompilation/proveurs/inférenceconcurrente. PuispiloteMAIN128,1chauffe+1mesureparprocessus, ordre A40,C20,A40,C80,A40,C80,A40,C20,A40 : 2candidatsrépétésensensinverse/chacunencadrécontrôles. Préfill/décode/mémoire/golden séparés ; baselinevarianceconsignée ; gainéventuelàconfirmer3répétitionsMAIN/HOLDetMTP/DFavantintégration. Conserverlesnégatifs ; nepasconvertir12msobservésavecInstruments engainreleasepromis. Protocolesresource-*-plan.json ; aucuneappinstalléemodifiée.

- 45-Q/R processus quality-mb20-readback_profiling_preserves_layouts_errors_and_overlap : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/resource-quality-plan-result.json.

- 45-Q/R processus quality-mb20-flash_matches_independent_reference_states_and_logits : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/resource-quality-plan-result.json.

- 45-Q/R processus quality-mb20-flash_components_match_reference_on_identical_inputs : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/resource-quality-plan-result.json.

- 45-Q/R processus quality-mb80-readback_profiling_preserves_layouts_errors_and_overlap : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/resource-quality-plan-result.json.

- 45-Q/R processus quality-mb80-flash_matches_independent_reference_states_and_logits : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/resource-quality-plan-result.json.

- 45-Q/R processus quality-mb80-flash_components_match_reference_on_identical_inputs : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/resource-quality-plan-result.json.

**POSTPROFILE-02 qualité passée avant pilote.**6testsphysiques/0ignoré, oracleindépendant/composants/Array pourMB20et80, processusjoints/zéroSwapout. AucunéchauffementniInstrumentationcachée. Lancementpilote9casespréenregistrées, mêmesa60/MAIN128/1chauffe+1mesure, goldenexterne validéàchaqueréponse etgardesRAM/quiet/secteur/zéroSwap effectives. LesflagsMLX sontconservésdansplanJSON (lerapportbridgepréexistantnesérialisequelesflagsMLXL3). Aucunmoteur/appmodifié.

- 45-Q/R processus R1-mb40 : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/resource-pilot-plan-result.json.

- 45-Q/R processus R2-mb20 : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/resource-pilot-plan-result.json.

- 45-Q/R processus R3-mb40 : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/resource-pilot-plan-result.json.

- 45-Q/R processus R4-mb80 : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/resource-pilot-plan-result.json.

- 45-Q/R processus R5-mb40 : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/resource-pilot-plan-result.json.

- 45-Q/R processus R6-mb80 : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/resource-pilot-plan-result.json.

### POSTPROFILE-03 — une soumission du graphe GPU Hot, préenregistrement

Préparation pendant POSTPROFILE02 ; aucun build/proveur ni modification exécutable avant fin de ses GPU. Fonction SsdMoe::prepare_resident_hot appelée par forward_rows_prepared/forward_unique_rows, puis bridge FlashNext AR/MTP/DF. Les indices résidents sont une dépendance des gathers de scales et kernels experts calculate_slots ; output.async_eval soumet déjà ces ancêtres. Prototype minimal prévu : retirer uniquement slots.indices().async_eval anticipé, conserver output.async_eval avant readback CPU/routes et toutes les fences last/ownership/cache. Aucun changement de poids/kernel/math/budget3Gio ni nouveau flag. API batch async_eval_all existe déjà ; inutile d’ajouter une API/FFI.

Hypothèse : réduire 96→48 appels async hôte/token et l’amorçage répété eval_impl ; risque opposé : attendre la construction Hot retarde le premier départ GPU et peut ralentir. Le plafond ne se déduit pas des12ms profilées : encodage réel nécessaire conservé, seconde soumission seulement0,245ms/tokenCPUexposé danstrace20pas, éventuels autres coûts partagés nonmesurés. Aucun gain présumé. Pas d’essai identique trouvé dans journal/code ; recherches de callsites et anciens async group conservées.

Protocole : sauvegarder sources préexistantes, ajouter régression physique à l’entrée MoE (0/5/10résidents : sortie byteexacte, hits/misses/read_bytes, trace une soumission par préparation nonvide), vérifier qu’elle échoue sur l’ancienne double soumission, puis supprimer la ligne. Rejouer régression, overlap pending routes/I/O, erreurs/reprise, unique/wide ownership et oracleindépendant logits/états/composants. Binaire baselinea60 figé ; nouveau binaire/empreintes/source exacts distincts. Skill formal-proof-skill+réfRust chargés ; tenter Kani --tests sur la vraie régression/implémentation MLX, limites FFI/GPU explicitement nonprouvées ; fmt/clippy/build/suite native mlx,chat et CPU nécessaires, CI existante inspectée. Après qualité seulement : comparatif release ARMAIN/HOLD128 alterné ABBA (1chauffe+3mesures), même golden/cache/conditions/gardes ; confirmer MTP/DF si candidat retenu. Si pas de gain ou régression, retirer le prototype sans effacer résultats. Aucun déploiement/push/appinstallée.

- 45-Q/R processus R7-mb40 : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/resource-pilot-plan-result.json.

- 45-Q/R processus R8-mb20 : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/resource-pilot-plan-result.json.

- 45-Q/R processus R9-mb40 : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/resource-pilot-plan-result.json.

**POSTPROFILE-02 clos — rejeté, aucun réglage intégré.**9processus/9chauffes+9mesuresMAIN128, tousjoints/zéroSwapout/goldenexterne validé ; sixoracles physiquespassés avantvitesse. Comparaisonschaquecandidatàlamoyennedescontrôlesimmédiats : [{'candidate': 'R2-mb20', 'bracket_reference_tps': 10.700576031262766, 'candidate_tps': 10.574316379359308, 'decode_delta_pct': -1.1799332254130879, 'ttft_delta_pct': 1.7322907465121107}, {'candidate': 'R4-mb80', 'bracket_reference_tps': 10.54156027177438, 'candidate_tps': 10.13274346077371, 'decode_delta_pct': -3.8781432772840962, 'ttft_delta_pct': 2.4188067752723974}, {'candidate': 'R6-mb80', 'bracket_reference_tps': 10.56936919361246, 'candidate_tps': 10.602642660278255, 'decode_delta_pct': 0.31481033594609187, 'ttft_delta_pct': 2.416459832724671}, {'candidate': 'R8-mb20', 'bracket_reference_tps': 10.531876444061744, 'candidate_tps': 10.514708722347033, 'decode_delta_pct': -0.16300724572582137, 'ttft_delta_pct': -0.011097694807937764}]. Seulement1mesure/processus,2passages/candidat ; aucunboostreproductible, préfill surveillé. PasdeconfirmationHOLD/MTP/DF, aucunjustificatifpourchangerlesdéfauts. Preuves resource-pilot-inspection.json/plans/logs ; échecs01conservés.

**POSTPROFILE-03 périmètre affiné avant édition/build.** Conserver la soumission anticipée des indices pour x.shape()[0]!=1 ; retirer ce double amorçage seulementM1. Les calculs multi-tokens, plus longs à construire et employés aupréfill/vérification, gardentleurchemin antérieur. Mêmecontrat/error/ownership/cache ; régressionM1 0/5/10résidents ettestsWide/unique existants obligatoires. ParamètresMLX remis40/40 pourtousbras. Aucuneautreoptimisationjointeauprototype.

- 45-Q/R processus single-hot-old-regression : **failed_or_interrupted**, joint=True ; docs/measurements/post-profile-20261027/single-hot-old-plan-result.json.

**POSTPROFILE-03 régression reproduite avant correctif.** Nouvelle régression physique sur production nonmodifiée : all-cold valide puis mixed échoue exactement «expected one Hot submission, got 2», exit101, 0passé/1échec/340filtrés, processusjoint/aucunSwapout. Le superviseur générique exige malgré expected_exit101 une ligne «test result: ok» et marque failed_or_interrupted : conserver ce diagnostic de supervision, ne pas relancer pour le masquer. Inspection directe du log prouve l’échec attendu de la nouvelle invariant, pas une divergence numérique. Plan/log/source old-test-identity.json conservés. Correctif M1 à appliquer maintenant, puis vérification physique à réexécuter après builds/proveur séparés du GPU.

**POSTPROFILE-03 correction du diagnostic superviseur et tentative Kani.** L’inspection du superviseur montre que le premier échec de supervision venait du champ native_test resté au nom de l’oracle copié dans le plan, et non d’une exigence universelle «ok». Le log natif établit bien l’échec attendu 2soumissions/exit101 ; ne pas modifier ce plan déjà exécuté ni le relancer. Deux tentatives Kani --tests (filtre court puis pleinement qualifié) ne sélectionnent aucun harnais, car la régression est #[ignore] : aucune propriété vérifiée. Adapter uniquement son attribut en cfg_attr(not(kani), ignore=...), pour garder son exclusion physique normale tout en permettant la vraie tentative Kani sur le même corps. Aucune abstraction/stub ajouté ; preuves de sélection manquée conservées dans kani*.log. Prochain Kani borné120s, sans GPU concurrent, puis fmt/lint/build/tests.

**POSTPROFILE-03 Kani sélection non résolue par cfg_attr.** Le troisième essai ne trouve toujours pas l’entrée ; l’explication par #[ignore] était une hypothèse insuffisante, aucune propriété ni corps GPU exploré. Restaurer l’attribut physique standard et ajouter un vrai #[kani::proof] appelant directement la même régression, comme les harnais réels SsdMoe déjà présents. Une dernière tentative ciblée avec ce point d’entrée explicite ; conserver tous diagnostics, ne pas remplacer l’implémentation par un modèle CPU/stub pour obtenir un succès. Demandeuser renforcée : si prototype négatif, chercher à éviter la reconstruction/réencodage pour réduire le coût exposé, pas seulement déplacer les synchronisations ; 12msinstrumentées ne valent pas12msrécupérables release.

**POSTPROFILE-03 Kani réel tenté, non vérifié.** Le nouveau point d’entrée #[kani::proof] appelle directement la régression et SsdMoe réel ; cette fois compilation libtest MLX échoue avec ICE Kani0.68.0 intrinsics.rs243, exit101. Pas de CBMC exécuté ni obligation prouvée ; kani-proof-entry.log conservé. Les trois sélections manquées restent visibles. Source protoM1=3lignes, test cold/mixed/hot+ordrepréreadback ; lancement des contrôlesCPUfmt/clippystrict/buildrelease/suiteMLXchat/suiteCPUchat bornés300s chacun, aucun benchmark GPU concurrent.

- 45-Q/R processus single-hot-fmt : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/single-hot-cpu-plan-result.json.

- 45-Q/R processus single-hot-clippy : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/single-hot-cpu-plan-result.json.

- 45-Q/R processus single-hot-build : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/single-hot-cpu-plan-result.json.

- 45-Q/R processus single-hot-mlx-suite : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/single-hot-cpu-plan-result.json.

- 45-Q/R processus single-hot-cpu-suite : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/single-hot-cpu-plan-result.json.

**POSTPROFILE-03 contrôlesCPU passés avant GPU.** fmt/clippystrict/buildrelease/MLXchat278passés168ignorés etCPUchat248passés6ignorés ; tousprocessusjoints/zéroSwapout. Lesignorés physiques ne sontpascomptéscommeexécutés. Nouveau CLI/libtest figés sousbuild/post-profile/single-hot, empreintes etsource danssingle-hot/identity.json ; CI existantePR/pushmaincompileFFIMLXetlint, pasdeCIremote pourarbrelocalnonpoussé. Lancementqualité12testsphysiques explicites/déterministes/oracles indépendants/GDNcouplé/Wideownership/erreurs-reprise/MTP-vérificationavantvitesse, mêmeancre/secteur/3Gio/options40/40.

- 45-Q/R processus sh-quality-regression : **completed_expected_outcome**, joint=True ; docs/measurements/post-profile-20261027/single-hot-quality-plan-result.json.

- 45-Q/R processus sh-quality-pending : **failed_or_interrupted**, joint=True ; docs/measurements/post-profile-20261027/single-hot-quality-plan-result.json.

**POSTPROFILE-03 rejeté au contrôle d’overlap, prototype retiré.** Régressioncount/numérique cold/mixed/allHot passe3cas ; test demanded_reads_start_while_gpu_resident_experts_are_pending échoue exactement «routes waited for resident compute» : routes_cpu137,655ms, hot_ready_at_routes=true ethot_ready_at_demand=true avecGPUartificiellementretardé. Sourcevaleurs identiques, maiscontratdechevauchementviolé. Une seule soumission regroupe l’événement de disponibilité des ancêtres avec la queueHot ; ilfautpréserverunesoumission/sourcecompletionplusprécoce pourlirelesroutespendantHot. Ce sontdesdonnéesdedétectionfonctionnelle/latencesynthétique, pasundécodeproductionde137ms. Aucunbenchmarkdevitesse lancé ; les10autresoracles prévusnonexécutés, CLI/MTP/DFperformance nonmesurés. Tousprocessusjoints, zéroSwapout (trigger_vm_bytes etancre). Restaurerexactementlesdeuxsourcespréexistantes parleursbackups/hashes ; lesversionsrejetées/test/harnessKani etbinaires restentarchivés, aucuneappinstallée touchée. CPUchecks278/248passaient, maiscelanenvalidaitpasl’overlapGPU. La suppressiondesappelsn’estpasunesolutionaux12ms ; prochainerecherche : réduirelesopérations/ressourcesréencodées enconservantl’événementrouteprécoce.

### POSTPROFILE-04-UPSTREAM — Sushi, Strata, TensorFold après attribution, recherche préenregistrée

Nouvelle demande explicite user : rechercher dans Sushi/Strata/TensorFold une réponse aux12msCPUexposées de soumissionMLX. Avant toute nouvelle implémentation, relire revues13/56S/59/70/71 et Sushi/TensorFold/Mia ; identifier les HEAD/SHA actuels et ne réexaminer que les différences pertinentes ou sous le nouveau profil. Périmètre : gestion des command encoders/buffers/graphes réutilisables, fusiongather/scale/Hadamard, routageGPU/specRoute/specMatches, séparation événementroutes/Hot, préparationsCPU/tables/cache/leases. Distinguer Niko1221/Strata natifMetal, yibie/strata-mlx, ashhart/TensorFold ZigMetal et recetteMiaCUDA. Capturer source/commit/blob/lignes et comparer au codeMLXL3 réellement retenu, contraintesexactFP16/EXL3/3Gio. Aucun chiffreupstreamrepriscommegainlocal ; aucuncode tiers exécuté, aucunnouveauGPU/build/proveur, aucunport avant préenregistrement distinct/qualité. Le prototype de fusion proposé reste nonimplémenté pendant cette revue.

Le retrait03 a été reconstruit : target/release/mlxl3-rs SHA256a60eb4ada3a948110fc057d9551032b6d03598ab404201145f5a5410f26f8e75 identique à baselinefigée, deuxsources restauréesexactement. 01/02/03clos ; aucuneexpérienceGPUencours. Résultat04 attendu : pistes nouvelles/déjàprésentes/incompatibles, nombre d’opérations potentiellement supprimables et plafonds avec limites, puis proposition concrète testable. Priorité user à cette recherche avant prototypefusion.

**POSTPROFILE-04-UPSTREAM terminé — recherche seule, aucun gain validé.** HEADs27UTC épinglés Sushi3fc47d8a/Strata5e8a4cca/TensorFolda1e6d342/strata-mlx94817fd0 ;20fichiers archivés, blobsGit+SHA256 vérifiés, lecture ciblée avec limites explicites. Mia recetteHEAD relevé seulement. Sushi rapporte aussi l’échec des seuilsbuffer et privilégie moins de dispatchs ; fusionsEXL3 indexées concrètes, mais ses arrondisFP32/Hadamard et sonpreparedMidMiMo ne sontpasnotrecontratexact. Nos gatesGDN et plusieursqueuesélémentairesHC/SwiGLU sontdéjàfusionnées/compilées. Strata réutilisebienwcache_ parforme etscratchs, avecMTLSharedEvent auxcoupures ; ilréencodeencorelesdispatchs dansrun_graph_seg, aucunerelectureICBmodèleentier démontrée. LesappelsICB retrouvésStrata/TensorFold sonttests/microbenchmarks. TensorFoldnativeMetalneserttoujourspasEXL3 ; poolCLOCK/leases2blobsinchangés àl’ancienne revue, pasnouveaugain.

Priorité concrète : viserCold+producteursamont du premierasync(11,897msCPUexposé danscapture) plutôtqueHotseul(second0,245ms). Fusiongather+produitdeséchelles enconservantHadamardstock pourraitretirer4primitivesparcalculate_slots etdiffèreduK1rejeté, dontlesgathersétaientconservés/Coldstock ; coûtCPUexclusifetgainrelease nonmesurés. K1quatrecomparaisonsDFlashdéfavorables etsourcearchivéerelus, aucunrerun/prototypefusionlancé. Puisgraphepréparé àmutableinputsexplicites, puisplanMetalplusprofond ; ICB/poolglobal àfiltrerséparément. Rapportdocs/measurements/post-profile-20261027/upstream/README.md,manifestesources.json. Tousessais01/02/03/04clos ; aucunmodèleGPU/build/proveuractif. Sourcesv1hashesinchangées etbinairea60reconstruitidentique ; aucuneapp/push/release.
