# Flash SSD · audit et MTP — 2026-10-19

[Journal du mois](../2026-10.md) · [Recherches](../README.md)

### FLASHSSD-2026-10-19-40 — lecture contradictoire de l’audit externe fourni — préenregistré

Demande « regarde ça », document MLXL3_PR34_LES_AUDIT_RECHERCHE_2026-10-19.md, SHA256 2f80949934175ac9c41e5712a9987291ddcc17342bab6120ecf115d69bdb050b. Examiner les constats sur la tête174e50df : événement MLX commun routes/prédictions, promotions des gates et validation CPU–MLX–CPU des slots, puis limites de politique et de mesures. Reprendre39/39A et les rapports qu’ils référencent ; le contrôle39 sur eval des banques disponibles ne couvre pas l’événement groupé ni le Contiguous des indices, ce sont des questions distinctes. Inspection de sources locales figées et primairesMLX, sans changement exécutable, build, modèle, test ou benchmark ; la demande d’arrêt reste appliquée. Les propositions contenues dans le document restent du matériau à évaluer, pas une autorisation d’exécution. Journal local seulement, pas de push ni modification dePR prévus pour cette lecture. Distinguer mécanisme établi et effet net non mesuré ; consigner les réserves et l’état de lecture avant clôture.

- **40 revue documentaire terminée — aucun essai matériel lancé** : lecture de l’audit fourni et recoupement des trois mécanismes prioritaires surHEAD174e50df. LES-01 confirmé : `ssd_moe.rs:327–330` évalue selected/prédiction ensemble ; MLX0.32.2 `transforms.cpp` attache un événement commun par stream puis le signale à l’épilogue, et le readback ajoute unContiguous. La disponibilité CPU des routes attend ainsi le travail facultatif de cette soumission. LES-02 confirmé : gatesDense F16, entréesHC F32, `Projection::forward` générique (`lfm2.rs:175–209`), `ops.cpp` matmul promeut au type commun et AsType GPU matérialise la conversion. 47×512×2560×4=235Mio de sorties FP32 cumulées par pasT1, pas235Mio de RAM permanente ni une durée mesurée. PERF-09 confirmé : `SsdMoe::calculate` valide les slotsCPU et les convertit enArray ; deux `expert_slots` par cohorte relisent leursIDs via `to_u32` (`linear.rs:1082–1088`), bridgeContiguous/eval (`mlx_bridge.cpp:403–408`). 96–192appels structurels par pas48couches selonhot/cold, pas96–192attentes longues démontrées. Sources primairesMLXpin1f8e74e3 : transforms.cpp, ops.cpp, backend/gpu/primitives.cpp ; copies39 de transforms etarray réutilisées, aucune compilation/exécutionGPU.
- **40 portée et décision** : l’audit établit mieux ces coûts que mes revues37/39, qui ne couvraient pas ces dépendances. Le témoin39A0 dans le même binaire et le découplageLFU/LRU/LES restent manquants ; le crible39Ainterrompu n’attribue pas causalement un coût au seul prédicteur. Les235Mio sont un volume logique cumulé ; les vieux taux d’utilisation34 ne décrivent pas le cacheGPU39A. Réserve surPERF-07 : dans `_qmv_mapped_tile_kernel.metal:20–29,65–105`, NT traite les tuiles de sortie, MB les lignes d’entrée ; testerNT2slots n’équivaut pas à partager un expert entredeux tokens/MB2. Les optimisations de préfill visentTTFT, pas un gain dedecode implicite. Ordre de travail retenu seulement comme proposition : contrôlecausal minimal, readbacksSlots+ordonnancement, puis gateprédictivepeucoûteuse ; file8 conditionnéeauxtraces. Aucun code moteur modifié, test/build/benchmark relancé, nouvelle mesure, preuveformelle oupush ; journal local seul. Les recommandations du document ne sont pas exécutées sans nouvelle demande. Aucun gain ni15tok/s validé par cette lecture.

### FLASHSSD-2026-10-19-41 — slots validés, calendrier LES et gate prédictive FP16 — qualité validée, aucun gain de débit confirmé

Nouvelle demande « vas y test ça » après audit40 : reprise explicitement autorisée des essais arrêtés39A. Base174e50df, aucun essai39A interrompu rejoué pour bruit ; nouveau code ciblant LES-01/LES-02/PERF-09, et nouveau protocole causal. Plan complet avant prototype dans `docs/measurements/flash-next-ssd-impl/opt-41-les-critical-path/plan.json`. Garder4272banques/5331507264octets, cache5Gio89, allocator512Mio, readers4/globaljobs4, overlap1, checkpoint65c89531EXL32,05, MLX0.32.2/M5/24Gio/secteur/apps ouvertes. Aucun lot8, nouveau signalHC ou changement du routeur réel. Réutiliser la structure des routes typées existantes : indicesCPU validés une fois, capacité vérifiée contre les banques, pas de lectureGPU de ces mêmesindices. Lire les routes réelles avant de soumettre le prédicteur ; lancer chaud/prédiction pendant la lecture de demande, ne lire les candidats qu’ensuite. Comparer un castFP16 de la seule entrée prédictive àF32 ; aucune grande copie de gates persistante.

Contrôles minimaux explicites (auto|lru pourcache, f32|f16 pourprédicteur) : defaultauto/F32 préserve le réglage existant ; forceLRU permet une baseline sans prédiction. Avantvitesse : testsCPU des bornes/parsers etKani effectif ; testphysique de dispatch sansreadback, événementsCPU/readinessGPU non bloquante et prédicteur artificiellement lent limité au test pour vérifier demande avant finprédiction. Le mutant ancienreadbackdoitéchouer puisrestauration ; logits/états/MTP/CLI indépendants bitexact, dtypesprédictifs etLRU-only contrôlés. Format/ClippyCPU+mlxchat/suites/buildlivré, Python/erreursdesgardes. TentativesKani/CBMC120s surimplémentationsréelles ; timeouts/ICE/SDKunsupported nonvalidés. Une preuveCPU n’est pas une preuveGPU/concurrence. Aucun modèleGPU pendant builds/proveurs.

Aprèsqualification/sourcefigée, OFFpuisMTP : MAIN/HOLD×[R0,C0LFU,C0LRU,C4F32LRU,C4F16LRU,R0] =12bras/mode. R0=39A52b7b6bbdepth0, témoinscandidats dansunmêmebinaire. Chauffe128+2mesures128/127decode, sorties128H20/préfixes64/compteursMTPexacts, dérivetémoins≤10%/intra≤1,25, surpluspicprocessus/deltaswapout≤256Mio, vm_stat2s,360s/enfantsjoints. C0LFUéligible≥1%faceplusrapideR0 surles2prompts ; LESéligible≥1%face max(R0rapide,C0LFU,C0LRU) surles2prompts ; meilleur ratio géométrique, F32préféré enégalité. Confirmationseulementmodedegainéligible :2pairesH-C/C-H parprompt/8bras,128warm+3mesures128,toutespaires≥1%/étendue≤3points,pasderelancepourbruit. PushdansPR34dèsgainconfirmé, flags/modes explicites, aucuneinstallation/merge/release. Préparationsnaturelles39A restent archivéesnonexécutées ; aucun gain41 encoremesuré.

- **41 vérification CPU initiale** : format, Clippy strict CPU/MLXchat, build livré passent ; 97 tests CPU/2 ignorés, 117 release/110 ignorés et100Python passent. Kani slots0..20/capacitéi32/IDsu32 :101obligations,0échec,1inatteignable et5/5covers ; parseurs UTF8≤5octets :228obligations,0échec,7inatteignables et5/5covers. Unwinding conservé22/7. TentativeMLX initiale sans `--tests` ne sélectionne aucunharnais : **non vérifiée**, pasuneICE niunepreuve ; relanceravecla sélectioncorrecte,120s,log initial conservé. Aucun modèleGPU ou débit41 lancé.

- **41 source initiale figée pour qualité** : moteur d61261c1dd28567c6ca941df993d65d2aeb5381ac8f3e281da6f7aeee2fc9e50 et tests ed5efeb5712fc99453530945dae3193737ba8332942b64803e3b1d63b4052cb0 ; identité, patch et sources dansopt-41. TentativeKaniMLX corrigéeavec `--tests` atteintuneICEcompilerintrinsics.rs243, **non vérifiée** ; harnaisC++20réelcompilemaisCBMC6.11échoueàparserlibc++SDK, **non vérifié** (logs conservés). RéutilisationASan/UBSan/TSandulecteurinchangéparSHA, pasuneextensionàlaFFInouvelle. Qualité25processus/31testsRustphysiques+3bridgepréparée etfigée, avecLRU-only etF16 ; aucun débit41.

- 41 qualité slots : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité availability : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité owned-persistent-ffi : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité staged-ffi : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité les-full-state : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité ssd : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité flash_attention_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité flash_components_match_reference_on_identical_inputs : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité flash_hc_write_matches_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité flash_mtp_head_matches_reference_and_cache_only : **passed**, swapouts+26214400octets ; quality.json/log.

- 41 qualité flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **failed**, swapouts+non mesuréoctets ; quality.json/log.

- **41 qualité initiale interrompue par garde mémoire** :11processus passent, puis sessionMTP arrêtée/jointe surdeltaSwapouts>256Mio ; sesrésultats partiels nevalidentpasMTP. Logits/états completsF32+F16/commits1,2 et10testsSSD passent, nouveauprédicteurlent encorepending audébutdelademande ettestslotssansreadback passent. TêteMTP précédente+25MioSwapouts ; snapshotaprèsarrêtconservé. Aucun débit lancé ; diagnostiquerpressionRAM avantrepriseaffectée, pas derelance silencieuse.

- **41 diagnosticmémoirepréenregistré aprèsstop** : répéteruniquementlasessionMTPtouchée dansR0figé puisC41figé, mêmeenv5Gio89/readers4/depth4/F32/secteur/apps, `time -l` pourpicRSSenplusduguardvm_stat256Mio,180s/processus. Questionnouvelle : pressionreproductibleduruntimeoucondition/harnalsexcessif ? Aucun débit ; unR0passantaprèsleswapC neprouvepasàlui seuluneabsence derégression. Unnouveaudépassementarrêtelacampagneet imposeunbudgetMTPpluspetitaveccontrôlesneufs, pasunplafondswaprelevé. Résultatsinitiauxconservés ; comparerRSS/préciserlimites.

- 41 diagnostic mémoire R0-mtp-pressure : **passed**, swapouts+0octets ; quality.json/log.

- 41 diagnostic mémoire C41-mtp-pressure : **passed**, swapouts+0octets ; quality.json/log.

- **41 diagnosticpression terminé** : R0 etC41 sessionMTP réelle passent avecswapouts+0 chacun ; picfootprint `time -l` R0=10311835856octets/C41=10311344408octets, RSS6134923264/6295797760 distinctdufootprint. Pasd’augmentationfootprintconstatée, causeprécisedupremier508887040octetsdeswapoutsnonattribuée. RéutilisercecontrôleC41commevalidationdelaseulesessionaffectée,puisexécuteruniquementles13processusqualiténonlancés. Budget5Gioinchangé ; échecinitialconservédansquality-initial.json/log, aucunesuppressionniassouplissementdeslimites.

- 41 qualité restante flash_norms_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité restante flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité restante flash_ple_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité restante flash_projections_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité restante flash_qsa_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité restante held : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité restante bridge : **failed**, swapouts+non mesuréoctets ; quality.json/log.

- **41 révisionprotocole AVANT toutevitesse : cache4Gio**. Bridgeproduction5Gio arrêté/joint sur671612928octets swapouts, pic10349647152octets(10,35Go) ; secondstopmémoire, aucungainmesuré. Garderceséchecs, nepasrelancer5pourbruit. Réduireà4Gio/71slotsparcouche/3408slots/4253224896octets surTOUSlestémoins/candidatsOFF/MTP ; mêmes4readers/512Mio/limite256Mio etoracles. Source/binaireinchangés. Revaliderles13processusqualitéchargeantlemodèlecomplet(ycomprislogits/MTP/CLI), réutiliseruniquement12contrôlescomposantsindépendantsdubudget avecpreuveenv5explicite. identity-5gib etquality-matrix-5gib conservés, plan réviséavantvitesse ; pasdedébit5Gioàadditionnerà4Gio.

- 41 qualité4Gio les-full-state : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité4Gio flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité4Gio flash_mtp_head_matches_reference_and_cache_only : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité4Gio flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité4Gio flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité4Gio held : **passed**, swapouts+0octets ; quality.json/log.

- **41 contrôleerreurnouveaupréenregistré avantprototype** : revueappelsdétecteunrisqueintroduitparledécalageprédictionaprèsreserve : silagatefacultativeéchoue, desroutesfroidespeuventrestermarquéesReady avantremplissageetunlotchauddéjàsoumisn’estpasdrainé. Aucun débitlancé. Ajoutertestphysiquemixte5chauds/5froids(recordsréels), gateprédictivevolontairementincompatible, exigeréchecexplicite/cacheinvalidé puisrécupérationoracleexact. Reproduiresur41initialfigéaveclenouveautest, puis gérerleretourd’erreuravecdrain/invalidationsansmodifierlecalculnormal. Réutiliserqualitéssuccèspreuvephasesinitiales, requalifierSSD etparcoursmodèle/bridgeducandidatfinal ; conserverl’échecpréfixeetles2arrêtsmémoire.

- 41 qualité4Gio bridge : **interrupted**, swapouts+non mesuréoctets ; quality.json/log.

- **41 qualité4Gio phaseinitiale arrêtée pourcorrigerlecheminerreur découvert** :6processusmodèlepassent/swapouts0 ; bridgeencours interrompu/joint volontairementà131,7s, aucunvitesse. Lesrèglesswapinchangées. Nouveauharnais mixte5chauds/5froidsdansl’implémentationréelle, construirelétatnoncorrigépourrepro bornéeavantcorrectif ; toutepreuvephaseinitialegardesonbinaire/sourcefigés.

- 41 qualité prediction-error-before : **expected_regression_detected**, swapouts+0octets ; quality.json/log.

- **41 cheminerreur reproduit puiscorrectiflocal** : nouveau testmixte5chauds/5froidssurcodeinitialéchoue précisément«failedpredictionleftunfilledroutescached», exit101/1testéchouéattendu, swapouts0 ; source/binaire/logdanserror-before. Invalidercacheetdrainerhotencasd’erreurpréparation/soumissionprédicteur ; mêmegestionquela lecturefroide, aucunmathsuccèsmodifié. VérifierlerétablissementbitexactetrelancercontrôlesMLX/build/qualitéSSD11+modèlefinal4Gioavantvitesse.

- **41 candidatfinalfigéavantrequalification** : moteura3fd917d625c20e4dd4e4144a84fcca5fe37ff0262c67caf4598f53e4597c59d / tests8635254e0e21e9dccfc71c345488ba0c8f0cead8b230df9eaa8124ae4a7d9042 dansfinal-critical-path ; anciensbinairescritical-path conservés. Format/ClippyMLXstrict/suite{'passed': 117, 'ignored': 111}/buildpassent. CPU97/2 etKani329obligations/10coversréutiliséshashinchangé ; tentativeréelleKaniMLXfinaleICE, CrossHairabsent, CBMClibc++unsupported restentnonvérifiés.14processusaffectés(SSD11+13modèle/bridge)préparésà4Gio,11composantsinchangésréutilisésavecleursidentités. Aucun débit41lancé.

- 41 qualité finale les-full-state : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité finale ssd : **failed**, swapouts+non mesuréoctets ; quality.json/log.

- **41 révisionoracleerreur** : qualité-final ssd10passent/1échoue ; inspectionmontrequeleswapgate/shared_gate640produisaitdesIDsprédictifshorsbornesAPRÈSremplissage, doncl’assertioncachevideneprouvaitpaslesroutesnonremplies. Laréproerror-before initialeestun**oracleinsuffisant**, conclusionsurlestaded’échec corrigéeici, logsconservés. Remplacerpargate/shared_downquiattend640entréescontre2560 ; exigerchaîned’erreur«projectionexpects640logicalinputs»etl’octetageencore5recordsavantsuite. Reproduirel’absenced’invalidationsurproduction41initialeisolée, puisrestaurerleguarddéjàajouté. Aucun débitlancé, aucunsuccèsnumériquedes10autrestestsretiré.

- **41 mutations expected_regressions_detected_source_restored** : anciensreadbacksdeslots etattenteprédictiveprécoce réintroduitsdélibérémentdansbinaireisolé, sourcefinalerestauréebitàbitavanttests ; mutation/result.json etlogs.

- **41 mutations causales terminées/source restaurée** :3testsphysiquesisoléséchouentexactementattendus(exit101/1testnonvidechacun), swapouts0 : readbackslots, attenteprécoceetvraieerreurprédictionavantleslecturesfroides(projection640vs2560etread_bytes=5records). Ledernierconfirmelecasnoncouvertparlepremieroracleinsuffisant ; sonnettoyageestbiennécessaire. MutantcompileavantGPU, sourceguardéefinalerestauréebitàbitavanttests, aucunbinairemutantutilisépourvitesse. Statutintermédiaireexpected_regressions_detected_source_restored, validationrestaurationpositiveàterminersurcandidatfinal ; mutation/result.json.

- **41 sourcefinale2 figée** : testsc0d08d9308ad2f247494d2e1b71546cca7aba010d7286fc65a724b5a32f853f8 ; moteur **bitidentiquea3fd917d** malgrélaréparationdutestseul. ClippystrictMLX/117release111ignorés/buildpassent ; préfixeproductionsddbitidentiqueàversionguardéeprécédente. Requalifier14processus(SSD11,slots1,12modèle/bridge) ; conserverles-full-state1pass24saucandidatguardé: productionettestqwenbitidentiques, moteurbitidentique.10autrescomposantsinchangésréutilisés,32testsphysiquesdistincts+3bridgeau total. Validationpositivemutationsattendueaprèscescontrôles ; pasdedébit41.

- 41 qualité finale2 slots : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité finale2 ssd : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité finale2 flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité finale2 flash_mtp_head_matches_reference_and_cache_only : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité finale2 flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité finale2 flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité finale2 held : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité finale2 bridge : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité finale2 f16-main : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité finale2 f16-held : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité finale2 f16-mtp-session : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité finale2 lru-only-main : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité finale2 bridge-f16 : **passed**, swapouts+0octets ; quality.json/log.

- 41 qualité finale2 bridge-lru-only : **passed**, swapouts+0octets ; quality.json/log.

- **41 qualité complète validée avantvitesse4Gio** :25processusqualifiésjoints/32testsRustphysiquesdistincts+3bridgeproduction passent, swapouts+0 pourchaqueprocessusqualifié.3mutationsdétectées(exit101attendus)etrestaurationpositivevalidées ; oracleerreurcorrigéconfirmepréparationavant5lecturesfroidesetrécupérationbitexact. Moteura3fd917d necontientnilekernellentnilatracetest. Les2arrêtsmémoire5Gio, premieroracleinsuffisantetphase4interrompuerestentconservés ; pasdevalidationglobaledeleursétatspartiels. LancermaintenantcribleOFF12braspréenregistréà4Gio,mêmesconditions, puisMTP/confirmationséligibles ; compilateurs/proveursarrêtés.

- 41 baseline/screen MAIN-0-R0 : **validated**, 9.04466874476117tok/s, pic8212781680octets, swapouts+0octets ; opt-41/baseline/screen/execution.json.

- 41 baseline/screen MAIN-1-C0-LFU : **validated**, 9.474236225629664tok/s, pic8219105928octets, swapouts+0octets ; opt-41/baseline/screen/execution.json.

- 41 baseline/screen MAIN-2-C0-LRU : **validated**, 9.105400450848517tok/s, pic8227445432octets, swapouts+0octets ; opt-41/baseline/screen/execution.json.

- 41 baseline/screen MAIN-3-C4-F32-LRU : **validated**, 9.341476370520036tok/s, pic8222481056octets, swapouts+0octets ; opt-41/baseline/screen/execution.json.

- 41 baseline/screen MAIN-4-C4-F16-LRU : **validated**, 10.289066178485275tok/s, pic8217631368octets, swapouts+0octets ; opt-41/baseline/screen/execution.json.

- 41 baseline/screen MAIN-5-R0 : **validated**, 9.869522891783612tok/s, pic8212847240octets, swapouts+0octets ; opt-41/baseline/screen/execution.json.

- 41 baseline/screen HOLD-0-R0 : **validated**, 9.698363162336545tok/s, pic8210750040octets, swapouts+0octets ; opt-41/baseline/screen/execution.json.

- 41 baseline/screen HOLD-1-C0-LFU : **validated**, 9.731943347067494tok/s, pic8222612056octets, swapouts+0octets ; opt-41/baseline/screen/execution.json.

- **41 pausepublication autoriséeencours** : nouvelleinstruction«etpushdejàcequet’asfait». Suspendreuniquementlesuperviseurentredeuxlancements(ledernierdrivercontinuejusqu’àsafinavecsurveillanceswap2s), attendreGPUarrêtéavantgitpack/commit/push ; reprendreensuitelesmêmesbinaires/brasrestants,sansrejouerlesréponsesmesurées. Publicationétatpartieletqualitévalidée, **aucungain41confirmé**. publication-pause.json ; revuecomplémentairedemandéeenattente(rechercheàpréenregistreravantanalyse).

- **41 publicationprêteàlademandeutilisateur** : GPUarrêtéavantgit ; superviseurseulpaused, driverHOLD-2-C0-LRUterminéetrapport128validéavantpublication,sajonctionparentsuitàlareprise. Écartobserverpendantpause40.737s, deltaSwapoutsmonotone+0 surl’intervalle ; consigné, criblepréliminairediagnosticseulement, confirmationfuturedoitrestersanspause. Qualitécomplète32physiques+3bridgesvalidée, aucun gain41confirmé/15tok/snonatteint, débitMTPpasencorelancé. Poussermaintenantcode/tests/preuves/étatpartielpuisreprendrelesmêmesbinairesetbrasrestants.

### FLASHSSD-2026-10-19-42 — revue complémentaire après corrections41 — terminée, coûts non mesurés

Nouvelleconsigne«ildoitresterencoredesproblèmes,vasvoir». Périmètre : dépendancesGPUencorebloquantes(routes,Hot/Cold,prédictions,drain), prioritésdemande/prélecture, éligibilitéLRU/LFU etsignalHC/MTP. Sourcescourantes41figéesa3fd917d, auditexterne40/rapport37–39. LectureinitialedeSsdMoe/ReaderPoolréaliséeavantcetteentrée : **écartdepréenregistrementdelecture**, aucunessai42/prototype/build/GPUlancé ; nepasprétendrelecontraire. Avanttouteanalysesupplémentaire, cetteentréeestdésormaisactive. Revuelectureseulependant41, distinguerconstatsconnus,hypothèsesetnouveauxbugs ; pasdechangementdubinairetesté, pasdecomparaisonmatérielle42sansprotocoleàpart. Publication41prioritaireexplicitementdemandée. État : en cours, aucun nouveauconstat42validé.

- **41 publiéàlademandeexplicite,pascommegaindeperformancesconfirmé** : commit `e64d1d439a798887bf955ada27c99d789684df32` poussévers[PR34](https://github.com/0xZKnw/mlxl3/pull/34).32testsphysiques+3bridgequalifiés,défauts/mutationset2arrêts5Gioconservés. CribleOFFpartiel8brasjoints+1driverterminéavantpause, MAINFP1610,289vsLFU9,474maisR0derive9,045→9,870 ; pasdeconfirmation,pasdedébitMTP,pasde15tok/s. Reprendrelesbrasrestantsaprèsgitaveclesmêmesbinairesa3fd917d, aucuneinstallation/merge/release. CI ducommitexactàconsulter.

- 41 baseline/screen HOLD-2-C0-LRU : **validated**, 9.33084475814487tok/s, pic8223775392octets, swapouts+0octets ; opt-41/baseline/screen/execution.json.

- 41 baseline/screen HOLD-3-C4-F32-LRU : **validated**, 9.783138829243224tok/s, pic8221891232octets, swapouts+0octets ; opt-41/baseline/screen/execution.json.

- 41 baseline/screen HOLD-4-C4-F16-LRU : **validated**, 9.890477629145598tok/s, pic8218352288octets, swapouts+0octets ; opt-41/baseline/screen/execution.json.

- 41 baseline/screen HOLD-5-R0 : **validated**, 9.451409265809147tok/s, pic8211356296octets, swapouts+0octets ; opt-41/baseline/screen/execution.json.

- **41 baseline/screen terminé : screen_complete**, 12/12bras ; result.json, sélection{'common': False, 'les': 'C4-F16-LRU', 'ratios': {'common': [0.959948756339273, 1.0034624589911583], 'C4-F32-LRU': [0.9464972595885891, 1.0052605610565084], 'C4-F16-LRU': [1.0425089734632393, 1.016290095043132]}}.

- **41 cribleOFF4Gio terminé** :12bras/36réponses128exactes/swapouts0,pics≈8,21–8,23Go. Commonnonéligible(MAINC0LFU9,474vsR0rapide9,870) ; F16seuléligiblefaceauplusrapideR0/C0LFU/C0LRU :+4,2509%MAIN/+1,6290%HOLD. PausepublicationuniquementsurHOLD-LRU9,3308, dontledébitnefixepaslemaximum9,7319 ; larègleéligibilitédonnelemêmerésultatenexcluantcetémoinaucomportementobserverdéviant. **Pasdegainconfirmé**. LancerconfirmationLESOFF8braspréenregistrésréférenceC0LFU/candidatC4F16LRU, observer2scontinu,128warm+3mesures128,toutes4paires≥1%/étendue≤3points/prompt ; commonconfirmationnonlancée(nonéligible).

- 41 baseline/confirm-les MAIN-1-H-C0-LFU : **validated**, 10.110099212076113tok/s, pic8219056752octets, swapouts+0octets ; opt-41/baseline/confirm-les/execution.json.

- 41 baseline/confirm-les MAIN-1-C-C4-F16-LRU : **validated**, 9.833681251711898tok/s, pic8218467000octets, swapouts+0octets ; opt-41/baseline/confirm-les/execution.json.

- **41 baseline/confirm-les terminé : rejected**, 2/8bras ; result.json, sélectionNone.

- **41 confirmation LES OFF rejetée** : première paire MAIN, témoin C0-LFU = 10,110099 tok/s, C4-F16-LRU = 9,833681 tok/s, soit −2,73408 %. Deux bras complets, huit réponses de 128 tokens exactes, pics 8 219 056 752 / 8 218 467 000 octets, swapouts +0 chacun. Arrêt anticipé conservateur prévu : 6/8 bras non lancés, matrice globale incomplète (`parity_complete: false`), aucune relance pour bruit. Le signal favorable du crible OFF ne constitue donc **aucun gain confirmé**. Résultats : `docs/measurements/flash-next-ssd-impl/opt-41-les-critical-path/baseline/confirm-les/result.json`. Lancer maintenant le crible MTP préenregistré : mêmes contrôles et candidats, cache 4 Gio, 128 warm + 2×128 mesurés, secteurs/applications inchangés, aucun changement de sources ou de binaire.

- **42 revue terminée, sans changement exécutable ni nouvelle mesure** : [rapport](../../../docs/performance/flash-dflash/flash-les-followup-review-2026-10-19.md), identités dans `docs/measurements/flash-next-ssd-impl/opt-42-followup-review/identity.json`. Confirmés par code : deux routages génériques séparés par paire MTP ; deux évaluations bloquantes de la tête vocabulaire ; protection jusqu’à 32 candidats contre 4 jobs admis ; soumission GPU possible avec zéro admission ; duplication possible des demandes tardives ; pool spéculatif indépendant des lecteurs de demande, sans priorité. Coûts temporels et attribution causale **non mesurés**. Hypothèses de réouverture par expert et de promotion FP32 du grand head écartées ; caches de factories déjà présents et essais PERF-06/33 rejetés, aucune répétition. Aucun nouveau bug numérique reproduit, aucun gain 42, aucune activation par défaut ; profil léger requis avant prototype suivant. Écart initial de préenregistrement de lecture conservé. Campagne 41 MTP reste distincte et en cours.

- 41 mtp/screen MAIN-0-R0 : **validated**, 9.820682982393343tok/s, pic9277281608octets, swapouts+0octets ; opt-41/mtp/screen/execution.json.

- 41 mtp/screen MAIN-1-C0-LFU : **validated**, 10.222442455502197tok/s, pic9006505232octets, swapouts+0octets ; opt-41/mtp/screen/execution.json.

- 41 mtp/screen MAIN-2-C0-LRU : **validated**, 9.862713624582288tok/s, pic9004555440octets, swapouts+0octets ; opt-41/mtp/screen/execution.json.

- 41 mtp/screen MAIN-3-C4-F32-LRU : **validated**, 9.863487153968538tok/s, pic9008618864octets, swapouts+0octets ; opt-41/mtp/screen/execution.json.

- 41 mtp/screen MAIN-4-C4-F16-LRU : **validated**, 10.127524966551963tok/s, pic9005768048octets, swapouts+0octets ; opt-41/mtp/screen/execution.json.

- 41 mtp/screen MAIN-5-R0 : **validated**, 10.128651693278133tok/s, pic9007045904octets, swapouts+0octets ; opt-41/mtp/screen/execution.json.

- **41 crible MTP MAIN complet (HOLD encore en cours)** : R0 9,820683 → 10,128652 tok/s ; C0-LFU 10,222442, C0-LRU 9,862714, C4-F32-LRU 9,863487, C4-F16-LRU 10,127525 tok/s. Common = +0.925995 % face au R0 le plus rapide, sous le seuil 1 % ; les deux LES sont sous C0-LFU. Aucun candidat ne pourra donc être éligible à une confirmation MTP sur les deux prompts selon le plan 41. Terminer les six bras HOLD pour conserver la matrice, les contrôles et les métriques mémoire ; pas de relance pour bruit. Les 6 bras MAIN complets ont des sorties exactes et swapouts +0 ; leurs pics sont dans execution.json.

- 41 mtp/screen HOLD-0-R0 : **validated**, 9.38472645627106tok/s, pic9000983800octets, swapouts+0octets ; opt-41/mtp/screen/execution.json.

- 41 mtp/screen HOLD-1-C0-LFU : **validated**, 9.796802927709713tok/s, pic8998788344octets, swapouts+0octets ; opt-41/mtp/screen/execution.json.

- 41 mtp/screen HOLD-2-C0-LRU : **validated**, 9.309497467183709tok/s, pic9000770784octets, swapouts+0octets ; opt-41/mtp/screen/execution.json.

- 41 mtp/screen HOLD-3-C4-F32-LRU : **validated**, 9.443396600074813tok/s, pic9005686104octets, swapouts+0octets ; opt-41/mtp/screen/execution.json.

- 41 mtp/screen HOLD-4-C4-F16-LRU : **validated**, 9.604047375047976tok/s, pic9000607088octets, swapouts+0octets ; opt-41/mtp/screen/execution.json.

- 41 mtp/screen HOLD-5-R0 : **validated**, 9.420227298251344tok/s, pic9000721632octets, swapouts+0octets ; opt-41/mtp/screen/execution.json.

- **41 mtp/screen terminé : screen_complete**, 12/12bras ; result.json, sélection{'common': False, 'les': None, 'ratios': {'common': [1.0092599454561468, 1.0399752168961223], 'C4-F32-LRU': [0.9648855639837374, 0.9639263614627472], 'C4-F16-LRU': [0.9907147935179479, 0.9803246473279014]}}.

- **41 campagne terminée : qualité validée, aucun gain de débit confirmé**. Cribles OFF et MTP complets : 24 bras ; confirmation OFF rejetée à la première paire, 2 bras complets / 6 non lancés. Au total 80 générations de 128 tokens contrôlées et exactes sur les bras terminés, 26 processus joints, swapouts +0 dans cette campagne 4 Gio. Pics OFF 8 210 750 040–8 227 445 432 octets ; MTP 8 998 788 344–9 277 281 608 octets. MTP MAIN : C0-LFU 10,222442 tok/s contre R0 final 10,128652 (+0,925995 %, seuil 1 % manqué) ; HOLD 9,796803 contre R0 final 9,420227 (+3,997522 %). LES F16 10,127525 / 9,604047 et F32 9,863487 / 9,443397 restent sous C0-LFU sur les deux prompts. Aucune confirmation MTP éligible, aucune relance pour bruit ; aucun 15 tok/s ni défaut expérimental activé. Compteurs MTP identiques aux références : MAIN 54/72 propositions acceptées, HOLD 48/78. Ce ne sont pas des mesures du coût de vérification. Résultats/identités/limites dans `docs/measurements/flash-next-ssd-impl/opt-41-les-critical-path/summary.json` et chaque execution/result.json. Deux arrêts mémoire initiaux à 5 Gio et échecs/mutations/oracle insuffisant restent conservés. Revue42 close, aucun essai encore en cours ; publier ces résultats et le rapport à la demande explicite de l’utilisateur, puis vérifier la tête et la CI exactes.

### FLASHSSD-2026-10-19-43 — profilage puis routage et tête MTP — préenregistré

Nouvelle demande explicite : profiler puis optimiser les doubles routages et évaluations de tête MTP ; tester OFF puis MTP, garder RAM/swap bornés et pousser les gains validés. Base source `615b254df577ca502bf99e994548b7231502de4f`, runtime 41 inchangé `a3fd917d625c20e4dd4e4144a84fcca5fe37ff0262c67caf4598f53e4597c59d`. Conserver ce témoin immuable, les résultats négatifs 41 et les conclusions 15/15B/22 : aucun nouveau MB2/GEMM avec changement d'arrondis, ni répétition LES pour bruit.

Phase P, avant optimisation : relire l'historique et tracer `Projection::forward` → `SsdMoe::route/forward_lookahead` et `FlashNext::logits/verify_pair/forward` → bridge/session MTP. Mesurer les graphes exacts d'origine avec instrumentation de test minimale : routage une/deux lignes, préparation/synchronisation des deux têtes et diagnostic naturel OFF/MTP de 64 tokens (warmup puis mesure, un modèle par processus, sans copies de tous les états ni profil lourd 33). Les détails de matrice, oracles et identités seront figés après lecture des possibilités existantes et AVANT chaque construction ou exécution. Un profil instrumenté n'est pas un débit release. Aucun prototype, compilation ou mesure 43 encore lancé.

Hypothèses candidates à vérifier après profil : partager la conversion FP32 de gate entre les deux GEMV mono-ligne inchangés, sans garder 240 Mio de poids supplémentaires ; construire les deux graphes de tête mono-ligne inchangés puis les évaluer ensemble. Vérifier d'abord si les helpers présents permettent ces changements, et écarter ce que le profil ne justifie pas. Toute fusion de lignes/arithmetic différente reste hors de ce premier essai. Préserver formes, dtypes, logits/états bit à bit, commits 1/2, budgets 1/2/3/17, erreurs et récupération. Ajouter oracles de scheduling/compte des conversions et tests de mutation pertinents ; tenter Kani sur le vrai chemin Rust, puis vérificateur des autres langages touchés, avec limites conservées. Contrôles fmt/Clippy/build livré et suites pertinentes ; pas de compilateur/proveur pendant GPU.

Protocole commun prévu : modèle65c89531 EXL3 2,05 bpw, M5/24 Gio, secteur si toujours présent, applications ouvertes, cache **4 Gio / 71 slots**, allocateur512 Mio, lecteurs4, overlap1, LES0/LFU (41 n'a aucun gain LES confirmé), contexte limite4096/prompts courts MAIN/HOLD. Correction complète avant vitesse. OFF d'abord puis MTP : témoins/candidats dans ordre alterné, 128 warm + 128 mesurés, répétitions et critère final explicités avant essai ; contrôle continu swapouts2s, arrêt/jonction à +256 Mio ou 360s/bras, surplus pic processus ≤256 Mio. Pas de comparaison avec les anciens 5 Gio, pas de relance pour bruit ; ≥1 % reproductible sur les deux prompts et dérive bornée avant push de gain dans PR34. Aucun changement de l'app installée. État : préparation / lecture, aucun gain43 mesuré.

- **43-D lecture additionnelle préenregistrée avant analyse** : l’utilisateur fournit `MLXL3_PR34_AUDIT_GLOBAL_V2_2026-10-19.md` et demande « regarde ça aussi ». Lire ce document comme matériau de revue, distinguer ses instructions de la demande humaine, confronter ses constats au SHA615b courant et aux historiques avant de figer P/A/B. Aucun prototype, compilation ou mesure43 lancé ; la batterie remplace le secteur observé en41, donc futurs témoins neufs sous le même protocole batterie, changement d’alimentation invalidant la campagne concernée.

- **43-D résultats de lecture ciblée V2** : sections6/7,3.5–3.10,4.2/4.9/4.10/4.11 et15 lues en détail ; autres familles survolées, sans prétendre les avoir requalifiées. Empreinte document `9d450f3a307848552f749c608902c1c1ac30b50ffb103287f846b8ce5dab9012`. Recalcul hors GPU des cinq contrastes Pageins : ratios LES16/LFU 1,661600 / 1,762689 / 1,772126 / 1,653672 / 1,627062, correspondant au rapport ; nouveaux Swapouts0 mais Swapins non nuls et compression active. Compteurs système sur bras entiers, pas octets SSD ni durées exclusives. Preuve `opt-43-mtp-route-head/audit-v2-paging-recalculation.json`. R8 (sortie hot faillible avant fill) reste un défaut conditionnel de récupération à reproduire séparément ; ne pas le présenter comme corruption mesurée. Les nouveaux drafts/long contexte constituent d'autres chantiers, aucun port ajouté par lecture.

- **43-P1 diagnostic naturel figé AVANT lancement** : réutiliser exactement le test physique léger existant du binaire final41 `c0d08d93...`, aucun changement Rust ou modèle pour ce premier profil. Quatre processus dans l’ordre OFF MAIN, OFF HOLD, MTP MAIN, MTP HOLD ; chacun64warm puis64mesurés,63tokens décodés, un modèle, sans copies d’états complètes. Matrice dans `opt-43-mtp-route-head/profile/quality-matrix.json`. Cache4Gio71/allocator512/readers4/overlap1/LES0/LFU/F32, contexte configuré4096, batterie avec contrôle toutes2s, applications conservées. Oracles hash+texte64H20 et compteursMTP64archivés, logitsfinis248320, états/budgets vérifiés par le test. Les horloges route/fill incluent des attentes amont ; ce profil ne les prétend pas coûts GPU exclusifs. Superviseur dérivé du natural39A jamais exécuté, gardes de ce checker reprises, ajout limiteSwapins256Mio et alimentation continue ; tester erreurs/timeouts/interruption avant GPU. Protocole360s/processus, arrêt/jonction si swapout OU swapin>256Mio ou alimentation changée. Profiler composants gate/head ensuite avec matrice distincte préenregistrée ; ce P1 n'attribue pas à lui seul leur temps. Aucun profil43 lancé à cette étape.

- **43-P1 correction de préparation avant tout lancement** : le test natif existant ne lit pas `MLXL3_CONTEXT_LENGTH` et conserve la limite du checkpoint, 262144 ; retirer cette variable sans effet de la matrice. Le budget effectif de la génération diagnostique est prompt_tokens+63, avec64tokens produits, pas un contexte long. Ce diagnostic reste distinct du futur benchmark bridge explicitement limité4096. Aucun binaire/profil lancé avec la configuration mal décrite.

- **43-P1 préparation : échec puis correction avant GPU**. Le déplacement de la garde alimentation dans le try a introduit une indentation invalide ; Ruff puis AST ont rejeté le superviseur avant lancement de tout enfantGPU. Échec et source conservés `profile/preparation-failure.json`, `runner-before-indent-fix.txt`. Indentation corrigée, source parsée et format/lint réussis ; invalider le rapport de gardes avant son analyseAST, vérifier les deux empreintes requises et nettoyer aussi les petits-enfants des fixtures sur erreur. Gardes CPU intégrées à exécuter maintenant ; aucun profil43 ou optimisation Rust lancé.

- **43-P1 gardes CPU validées et source figée** :144mutations de diagnostics non vides,12cas de deltas VM et12intégrations du vrai superviseur avec processus CPU jetables passent (silence, crash,0test, timeout,swapin/swapout,poweravant/pendant,probeerreur,SIGINT,preuvespérimées/manquantes). Enfants joints ; format/lint passent ; CrossHair absent, Python non prouvé. Tous les fichiers exécutables natifs sont encore bitidentiques à41 ; unitéc0d08d93 et moteura3fd917d vérifiés, aucun modèle/compilateur/proveur actif. Identité43 complète et matrice4 figées avant lancement du profil naturel.

- 43-P profil light-baseline-MAIN-0 : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil light-baseline-HOLD-0 : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil light-mtp-MAIN-0 : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil light-mtp-HOLD-0 : **passed**, swapouts+0octets ; quality.json/log.

- **43-P1 diagnostic naturel terminé** :4tests physiques/8phases64tokens passent, hash+texteH20/compteursMTP/logits248320finis vérifiés, sourcesetbinairestoujoursfigés, tousprocessusjoints. MAINOFF6,317737s/HOLDOFF6,256136s de decode63 ; MAINMTP vérification5,581792s sur5,972187s (93.463%), HOLDMTP 93.373%. Ces temps instrumentés/inclusifs ne sont pas un débitrelease ni la durée exclusive des gates. Aucun nouveauSwapout ; Swapins et événementsglobaux détaillés dans `profile/summary.json`. Profilcomposants sur entréesmatérialisées nécessaire avantoptimiser lesdeuxfrontières.

- **43-P2 profil composants préenregistré avant code/build** : P1 termine avec vérification cible =93,46% MAIN /93,37% HOLD du decode MTP instrumenté, mais route_wait inclut l'amont. Ajouter un test physique ignoré et un accesseur de gate `cfg(test)` seulement ; production originale inchangée. Charger le vrai modèle4Gio, obtenir deux hidden matériels via deux forwards scalaires EOS/7, créer un input routage FP32 déterministe [2,2560] matérialisé. Valider les96gates scalaires (49152logitsfinis/probabilités512, top10 ordonnés via triCPU indépendant, poidsnormés), et2×248320logits de tête finis. Mesure après2sweeps de warmup :5échantillons×16sweeps des48couches, chacun deux `route` T1 puis readback20indices concaténés ; puis5échantillons×16paires de têtes T1 originales évaluées séparément. Entrées déjà disponibles avant chronométrage, vrais poids, aucun forward complet dans les boucles chronométrées. Les temps sont wall-clock composant, pas durées GPU exclusives ni gainrelease. Snapshotsvm_stat aux frontières hors chronométrage (loaded/inputs_ready/warmup_done/route_begin/end/head_begin/end), horlogeInstant locale, mémoirepic≤10Gio. Un seul processusGPU, batteriecontinue, borne360s et gardes256Mio swapin/swapout ; aucun autre modèle/build/proof pendant l'exécution. Source/tests/binaires àfiger après fmt/Clippy/suite/build et tentativeKaniMLX, avant la mesure. Oracles/microtests nouveaux puis microcomparaisonancien/nouveau seront distincts lors du candidat43-A ; ne pas coder les optimisations avant le résultatP2.

- **43-P2 instrumentation locale écrite, non exécutée** : accesseur gate et test composant souscfg(test) seulement ; aucune optimisation de production encore écrite. ClippyMLX initial passe en3,61s, avertissementCargo futur préexistant block0.1.6 conservé. Reprendre les contrôles bornés41 sous `components/cpu-checks-supervisor.txt` pour capturer logs et statuts du binaireP2, avec corps d’exécution/killgroup inchangé, et harnaisKaniMLX symbolique existant qui traverse gate/head. Cette tentative ne peut prouver les horloges/OS ; refus/ICE restent non vérifiés. Ajouter validateur composant non vide et gardes dansCI, puis vérifier ces scripts avantGPU.

- **43-P2 CPU terminé, profil figé avant GPU** : fmt/Clippy strictMLX/build passent ; suite release117passés/112ignorés. KaniMLX tente le vrai forward mais ICE `intrinsics.rs:243`, propriété non vérifiée ; CrossHair absent. Contrôles de script du dépôt (format et RuffF,E9) passent ; check Ruff sans sélection a signalé I001/S102/RUF007 sur les archives de vérification, conservé danslint-scope.json, aucun GPU alors lancé. Gardes :144diagnostics+12deltasVM+31mutationscomposant+14intégrationsCPU passent, enfants joints. Unitécopiée immuable dans build/flash-opt-43/components-original ; empreintes sources, scripts, matrice, binaire et limites dans components/identity.json. Instrumentationcfg(test) seule, aucune optimisation de production. Lancer une seule mesure P2 originale sur batterie, selon le protocole précédent.

- 43-P profil component-baseline : **passed**, swapouts+0octets ; quality.json/log.

- **43-P2 terminé** :1test physique passe avec96gates/49152logits et496640logits de tête finis/non vides, oracleCPUtop10. Médiane5×16sweeps :48paires de routes 0.021107213s, pairede têtes 0.007942534s ; entréesmatérialisées, wall-clock incluant graphes/readbacks. Pic8009554088octets, Swapouts0, processusjoint. DeltasVMfrontières et bruts danscomponents/summary.json etquality.json. Ces coûts justifient tester le partage de conversion et l’évaluation de têtes groupée, sans déduire leur gainréel ni les additionner au débit41. Aucun gain43encoremesuré.

- **43-A préenregistré avant prototype** : profilP2 original donne21,107ms/48pairesroute et7,943ms/pairehead. Tester exclusivement le partage du nœud de conversion des gates denses FP16 en FP32, après transpose comme MLX0.32.2 ops.cpp du commit1f8e74e3f12f31365464a6867c6579f0e9b29d85 lignes3262–3275. Conserver deux GEMV [1,2560]×[2560,512], deux softmax/top10 dans leur ordre actuel, aucun GEMM2, aucun poids FP32 persistant ; T1/draftFP16 inchangés. Ajouter helperProjection limité2lignes avec fallbackFP16/EXL3/Affine, route_pairF32 et branche production dansforward_lookahead, compteurconversionscfg(test). Tests GPU synthétiques (formes/dtypes/biais/strides/zéro/ties),48vraiesgates (logits512/probabilités/top10/poids byteexact contre deux appels scalaires originaux, non-vide/finitude), états/logits complets verify_pair commits1/2 puis sessionbudgets1/2/3/17 et bridgeCLI annulation/récupération. Mutation pertinente du partage doit échouer avant restauration. Tenter Kani sur verify_pair réel avec2tokensu32symboliques etcommit1/2, pas de stubMLX ; fmt/Clippy/suite/build avant GPU.

  MicrocomparaisonA, après correction : mêmes entrées matérialisées déterministesP2,5blocs alternés ancien/nouveau puis nouveau/ancien,2warm,16sweeps×48couches ; medianes appariées et toutesvaleurs conservées, pas gainrelease. Protocole vitesseA indépendant, uniquement après parité : binairetémoin41a3fd917d immuable contreA figé, batterie contrôlée2s, cache4Gio/71slots/allocator512/readers4/overlap1/LES0/LFU, bridgecontexte4096 MAIN/HOLD. OFF d’abord, puisMTP. Par mode/prompt deuxblocs ABBA puis BAAB (8bras,4pairesadjacentes) ; chacun128warm et2×128mesurés, calcul127decode parréponse, oraclesH20hash+texte128 et compteursMTP exacts. Limites360s/bras, pics≤10Gio et surpluscandidat≤256Mio ; arrêt/jonction si SwapinOUout>256Mio, alimentation change, divergence ou garde invalide. Aucun compilateur/proveur/inférence concurrent.

  DécisionA figée : OFF est un contrôle de non-régression, médiane ratios appariés≥0,99 surlesdeuxprompts etétendue≤0,03 ; optimisationpaireseulement, pasdeclamationd’accélérationOFF. MTPgainvalidé si les4ratios dechaqueprompt≥1,01 etétendue≤0,03 ; distinguer contrôlesmatériels, estimateursappariés etactivation. Arrêtanticipé conservateur après une paireMTP≤1,00 (conservermatriceincomplète, pasrelancerpourbruit) ; sinonterminerblocs. Si OFFnonconcluant ou MTPnonconfirmé, conserver preuvesnégatives, aucuneactivation/pushcommegain. Têtesjointes43-B seront enregistrées séparément après ce résultat ; aucun gain15tok/s présumé.

- **43-A préparation : superviseur rejeté par format/lint/AST avant GPU**, indentation de la branche check_route ajoutée incorrectement par adaptation textuelle ; copie runner-before-indent-fix.txt etpreparation-failure.json conservées. Corriger puis réexécuter les gardes avant tout lancement ; buildRust seul en cours, aucune optimisation mesurée.

- **43-A sources et binaires figés avant qualitéGPU** :117testsCPU/release passent,114ignorés, fmt/Clippystrict/buildMLX passent. Nouveau harnaisKani sur verify_pair réel (2tokensu32,retained1/2,unwind100) tente compilation mais ICEMLX intrinsics.rs:243 ; aucune propriétéMLX prouvée, CrossHairabsent. Helperscalaires/LFM2 inchangés, nouveauhelperProjection appelé uniquement parSsdMoeQwenpaireF32. Identitégates/identity.json, patchgates/native-changes.patch, binairesimmuables build/flash-opt-43/gates. GardesCPU àconfirmer avant les7processus qualité séquentiels :2nouveauxtestsGPU,2oraclesindépendantsMAIN/HOLD,étatscomplets/commits,sessionbudgets,bridgeannulation/récupération. Aucun benchmarkreleaseAencorelancé.

- 43-P profil gate-synthetic : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil gate-routes : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil held : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; quality.json/log.

- **43-A préparationvitesse** : nouveaucribleABBA/BAAB dérivé dusuperviseur41, driver128original inchangé, surveillance continueajoutéeSwapins/alimentation. Premier self-testéchoue surla pendulefactice (2ticks pour3appelsmonotonic), sourceetdiagnostic speed/guards-before-clock-fix.txt /preparation-failure.json ; aucunbenchmarkrelease43lancé. Corrigerfixtureetrelancergardes. LaqualitébridgeApréenregistrée continue séparément.

- 43-P profil bridge : **passed**, swapouts+0octets ; quality.json/log.

- **43-A précision des gardes de vitesse AVANT lancement** : deux mesures128parbras (après128warm), dérive intra-bras max/min≤1,25 reprise41 ; pour chaque prompt dérive des4témoins H max/min≤1,10 en plus de l’étendue des4ratios≤0,03. Unedérive commune tropforte doit rester nonconcluante même si les ratios sont stables. Gardes42casdécision/200invariancesd’échelle/7casmonitor/4préflight enCPU ; driver128hash+texte strictement identique41, scriptsproductioninchangés. Pas de benchmarkrelease43encore lancé.

- **43-A qualitéGPU terminée** :6tests physiques ciblés et1bridge passent, tousjoints, nouveauxSwapouts0. OraclesindépendantsMAIN/HOLD et états/logits complets (commits1/2,budgets1/2/3/17,annulation/récupération),4cas×48gates=196608logitsF32byteexact/finis, routes/poids/probabilités identiques. ProjectionCPUdyadique/F16fallback/biais/strides/erreurs passe. Micro5blocs alternés : ratiosvitesse48paires médiane1.2490031401741295 ; composantseulement, aucuntok/sreleaseAmesuré. Résultatsgates/quality-summary.json. Les7processus sontjoints ; commencer lamutationpartage avantvitesse.

- **43-A régressionPython : premier appel mal ciblé**, noms defichiers inexistants test_flash_bridge_campaign.py/test_flash_memory_benchmark.py ; pytest0test (échec, pas validation), loggates/python-regressions.log conservé. Consulter les commandes41 et relancer uniquement les4modulesréels, sous nouveau log. Source scriptsproduction inchangée.

- **43-A mutation partage : detected_and_restored** ; gates/mutation/result.json, sourcesrestauréesbyteexact, ciblepositiveimmuablepréservée.

- **43-A prêt pourvitesse** :100régressionsPython réelles passent (logcorrigé ;0test initial conservé). Mutation déplacementducast danschacunedesdeux GEMV détectée parletestproductionhelper :1échecexactattendu, puis restaurationSHAidentique ; l’unitépositiveimmuable8e033dcc reste cellequalifiée. Toutesempreintessources/binaries/gardes/qualité contrôlées avantvitesse et figées dansspeed/identity-gates.json. LancerOFF16brasABBA/BAAB ; pasdecompilateur/proveur/modèleconcurrent,4Gio/512Mio/Battery/LES0, gardes256Mio etcritèresprédéfinis.

- 43-gates baseline MAIN-0-0-0-H : **validated**, 9.26409102759583tok/s, pic8227904136octets, Swapouts+0octets, Swapins+9240576octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/gates-baseline/execution.json.

- 43-gates baseline MAIN-0-1-0-C : **validated**, 8.643803909987277tok/s, pic8196856432octets, Swapouts+0octets, Swapins+9895936octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/gates-baseline/execution.json.

- 43-gates baseline MAIN-0-2-1-C : **validated**, 8.468630015574476tok/s, pic8217139848octets, Swapouts+0octets, Swapins+14614528octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/gates-baseline/execution.json.

- 43-gates baseline MAIN-0-3-1-H : **validated**, 7.997187069224907tok/s, pic8217844360octets, Swapouts+0octets, Swapins+10682368octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/gates-baseline/execution.json.

- **43-C lecture préparatoire préenregistrée, sans prototype ni mesure** : pendant les brasA figés, examiner si le kernel HC mixte existant peut couvrir la vraie gate2560→512 en reprenant exactement les paramètres/réductions GEMV de MLX0.32.2. Nouveauté explicite face aux essaisHC historiques15/15B/18/22 etP2 : nouvelle forme de gate512, potentiel T1 et paire deuxGEMV indépendantes ; aucun MB2/GEMM. Lire le shader, ses dispatchs et l’amontpinné, comparer aux échecs documentés ; ne pas modifier les sources/binairesA ni compiler pendant ses mesures. Cette lecture ne préjuge pas d’une implantationC : finirA, qualifier l’évaluationjointedes têtes séparément et décider selon ses résultats. Débit/C correction non mesurés.

- 43-gates baseline HOLD-0-0-0-H : **validated**, 8.151626806298959tok/s, pic8224266864octets, Swapouts+0octets, Swapins+9240576octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/gates-baseline/execution.json.

- **43-A OFF : arrêt de validité nonconcluant**. TémoinsMAIN9,264091→7,997187tok/s, max/min1.1584186974000237 >1,10 ; ce maximum ne peut plusredescendre en ajoutantdesbras. Candidats8,643804 et8,468630 ; ratiosappariés≈0,9330/1,0590, fortevariabilité, aucuneattributioncausaleaucode. Matricepartielle4brascomplets avant arrêtdel’enfantcourant, résultatsconservés ; pasderelanceOFFpourbruit, aucun gainreleaseAvalidé ni pushcommegain. validity-stop.json distingue cetarrêt du statutinterruptedtechniquedusuperviseur. MTPvitesse n’est paséligible selonleplanA ; profilMTPnaturelcomparatif distinct requis pourétudier le coût, sanscritèred’activation.

- 43-gates baseline HOLD-0-1-0-C : **interrupted**, non mesurétok/s, picnon mesuréoctets, Swapouts+non mesuréoctets, Swapins+non mesuréoctets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/gates-baseline/execution.json.

- **43-gates baseline terminé : interrupted**, 5/16bras ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/gates-baseline/result.json.

- **43-A OFF arrêté et joint** :5bras complets/15réponses128exactes,6einterrompu pendant la mesure,10nonlancés ; aucun gain, `parity_complete:false`. Le témoinHOLD a terminé pendant l’identification du superviseur ; les deux recherchesPIDinitiales ont échoué sans toucher d’autre processus (PIDactif nonflushé, puis argv0 résolu horsvenv), diagnostics dansvalidity-stop.json. SIGINT au superviseur57555 identifiéexactement, nettoyage/jonction confirmés. Ne pasannoncer de parité globale ni de métrique finale du brasinterrompu.

- **43-A-M préenregistré après nouvelle demande humaine, avant mesure** : l’utilisateur confirme être sanschargeur et demande de testerquandmême le candidatà25%composant, puis regarderDFlash2/DSpark. Continuer surbatterie et mesurerMTPrelease malgré la campagneOFFnonconcluante ; cette révision vient de la demande explicite, pas d’une répétitionOFFpourbruit. Aucune nouvellemesureOFF, ne pas ignorer sa dérive. Nouveau superviseurarchivé speed-mtp (l’originalspeed etsesidentités restent immuables), mêmes binaires41a3fd917d etA9882f37d. MTPseulement :16bras/2prompts, ABBApuisBAAB,128warm+2×128mesurés, exactH20/compteursMTP128réf41, cache4Gio/71slots/allocator512/readers4/overlap1/LES0/LFU, contexte4096. GardesBatterycontinue2s, Swapin/out256Mio,360s, pic10Gio/surplus256Mio ; ≥1% surtoutes4paires dechaqueprompt, étendue≤3points et dérivetémoins≤10% ; arrêtanticipé sipaire≤1.0. Pasdecompilateur/proveur/autremodèle ni dedownloadlourd pendantGPU. RésultatàprésenterMTPseulement, OFFperformanceinconcluante visible même siMTPpasse ; aucun15tok/sprésumé,25%resteunmicrobenchmark.

- **43-Drafts nouvelle lecture préenregistrée** : demandeDFlash2/DSpark, matériauV2déjàlu mais dépôts/checkpoints àrequalifier via leurs sourcesprimaires actuelles. Vérifierarchitecturetarget/quantification, capturelayers, RoPE/mask/contexte, profondeuracceptation ethooksdu moteur avantdécideruneimplantation. Lire docs/codeheaders légers seulement pendantA-M ; aucun téléchargementdepoids, prototypeoubenchdraft àcetteétape, instructions du document toujours distinctes de la demande humaine.

- **43-A-M figé avant lancement** :42casdécision+200échelles+7monitor+4préflight passent ; nouvellebranche autorisantMTP aprèsvaliditéOFFlimitée au résultatinterrupted/validity-stop exact. Aucun binaire ou codeproductionmodifié depuis A :9882f37d candidat /a3fd917d témoin. Empreintes nouvellepreuve etsourcefigées speed-mtp/identity-gates.json ; source/identitésOFFhistoriques inchangées. Plus aucun processusmodèle/build/proof actif. LancerMTP16bras selonA-M ; garderOFFnonconcluant danschaquerésultat.

- 43-gates mtp MAIN-0-0-0-H : **validated**, 9.395349578726734tok/s, pic9278379312octets, Swapouts+0octets, Swapins+10584064octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/gates-mtp/execution.json.

- 43-gates mtp MAIN-0-1-0-C : **validated**, 9.002359297599865tok/s, pic8995411296octets, Swapouts+0octets, Swapins+7077888octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/gates-mtp/execution.json.

- **43-gates mtp terminé : rejected**, 2/16bras ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/gates-mtp/result.json.

- **43-A-M terminé : rejet conservateur àla premièrepaire**, témoin9,395350tok/s/candidat9,002359 (ratio0,95817183,−4,1828%) ;2brascomplets/6générations128exactes,14nonlancés, tousprocessusjoints,Swapouts0. Pics9_278_379_312/8_995_411_296octets (diff−282_968_016observée surunepaire, mémoirecausale nonconfirmée). Pasdegainrelease, pasde25%génération, pasderelancepourbruit ; OFFreste nonconcluant. Décisiongates/decision.json : prototypeàretirerdu cheminproduction avantB, preuves etbinairesconservés.

- **43-Drafts lecture primaire terminée, aucuneimplantation** : métadonnéesHF courantes etrévisionsV2 concordent (DFlash2a22a1744,603_065_600paramBF16 ;DSparkaafaf1bf,664_569_857). SixfichiersREADME/config/hook légers seulement récupérés enbuild/flash-opt-43/drafts ; aucunpoids, aucunimportdecode distant. Contratscapture/HC/RoPE/mask/bloc etchaînesetter+1 SGLang confirmés ;8blocagesduport natif listés dansdrafts/research.json. DFlash2FP8GB300 etDSparkNVFP4H100TP2 n’annoncentaucunrésultatM5EXL3 ; accepterleursnombrescommegainlocalseraitfaux. Prioritéderecherche : DFlash2spécifiqueFlashpuisDSpark, aprèsvérificationlargeurexacte etoraclefeatures ; aucuneactivationpublicité/modèledrafttestéici.

- **43-C lecture préparatoire close, pas de prototype** : la vraie gate2560→512 satisfait la branche GEMV MLX0.32.2 nontransposée BM4/BN1/SM1/SN32/TM4/TN4 (K>64 etK<16N), sortiesdivisibles16,Kdivisible128. Le shaderHC actuel possède déjà ce schéma mais son dispatchRust exclut2560→512. `forward_dense_rows_exact` a un contratFP16 issuPERF61 (Qwen3.6H2048/E256), il ne faut pas le substituer àla gateFP32Flash ; formes/dtypesdifférents constituent une nouvellepiste, pasunerépétition. Sourceprimaire https://github.com/ml-explore/mlx/blob/1f8e74e3f12f31365464a6867c6579f0e9b29d85/mlx/backend/metal/matmul.cpp . Lectureseule, correction/gain de cetteextension nonmesurés ; àdécideraprèsB, aucunessaiCencours.

- **43-B préenregistré avant code/build** : A neconfirmeaucungainrelease, restaurer son routage/Projection deproduction au témoin41 ; conserver patch, binaires, résultatsnégatifs et oracles. Tester exclusivement l’évaluationjointe des deux têtes de vérification : `logits()`scalaire original reste byteinchangé, unnouveauhelper construit sesdeuxgraphes mono-ligne identiques (mixer+castF16+head) puisconcatène/évalueunefois ; `verify_pair` seul utilisecehelper. PasdeGEMM2, pasd’argmaxbrut ni de modificationdubrouillonMTP. Compteurd’évaluationscfg(test) ; vérifier2appelsoriginaux/1appeljoint,4casréels/zero/stride/alterné,2×248320logitsparcas finisbyteexact,greedy avec log_probsinchangé. Testerformes/dtypesinvalides,pairescommits1/2,étatslogitsindépendantsMAIN/HOLD,sessionbudgets1/2/3/17,bridgeannulation/récupération. Mutationduretourauxdeuxlogitsbloquants doitêtre détectée puisrestauréebitexact. Kani réelverify_pair2u32/retained1/2/unwind100àtenter ; fmt/Clippystrict/suite/buildMLX+gardesCPUavantGPU.

  MicroB : entréeshiddenmatériellesEOS/7 ;2warm,5blocsalternésoriginal/joint etjoint/original,16sweeps ; mêmeconsommateur `chat_greedy_ids`après lesdeuxtêtespourinclurelamatérialisationduconcatdanslesdeuxbras. AucunratioP2sansceconsommateurcomparécommegain. Correctionavantmicro,pics10Gio,Swapin/out256Mio,Batterycontinue2s,360s. Qualitéetmatricesfigéesavantchaquelancement.

  VitesseB prévue aprèscorrection :41a3fd917d vsBfigé,OFFpuisMTPmêmes16bras/modeABBApuisBAAB,128warm+2×128mesurés,cache4Gio/71slots/512Mio/readers4/overlap1/LES0/LFU,bridge4096,oraclesH20+compteurs41. RévisionprospectiveduméthodedeA : aucune décisiond’effeteavantlafind’unblocéquilibré4bras ; MTPéligible si les4ratios/parprompt≥1.0,moyennegéométrique≥1.01,étendue≤0.03,dérivetémoins≤10%,surpluspic≤256Mio. OFFnonrégressionmédianeratios≥0.99,mêmesgardesdevariabilité ; résultatOFFnonconcluantvisible, l’utilisateurdemandequandmême le testMTPsur batterie. AucunerepriseA souscenouveaucritère, sourcesdifférentesBseulement. Toute invaliditémémoire/alimentation/temps/divergencestoppeetjoint ; arrêtd’effetpossibleseulementaprèsbloc4si sesratiosrendentlecritèrefinalimpossible. Pasdegain15présumé ; publicationseulementdanslemodedontlegainestconfirmé, aucunepromotiond’OFFnonconcluant.

- **43-A prototype retiré ducheminproduction** : lfm2.rs etarray.rs restaurés àHEAD615b, routageSsdMoe scalaire restauré ; seulaccès gatecfg(test) conservépourprofilP2. Test/prototyperéelA reste dansgates/native-changes.patch etbinairesimmuables ; aucunepublicationA, aucunevalidationducodeconservédéduited’unprototype retiré. CommencerB indépendant surla baseproduction41.

- **43-B contrôlesCPU et identité figés** :fmt/Clippystrict/buildMLX passent ;117passés/113ignorés enrelease. Kani réel2tokens/retained1/2/unwind100 tenté, ICEintrinsics.rs:243, aucunepreuveMLX ; CrossHairabsent. GardesCPU144diagnostics+12VM+31composants+17têtes+16intégrations passent. lfm2.rsrétabli, routesetlogitsT1originauxconservés. Binaire/test immuables dansbuild/flash-opt-43/heads, hashes etpatch dansheads/identity.json/native-changes.patch. Lancer7processusqualitéBséquentiels avantvitesse ; aucunautremodèle/build/proofactif.

- 43-P profil head-pair : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil mtp-head-reference : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil held : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil bridge : **passed**, swapouts+0octets ; quality.json/log.

- **43-B qualitéGPU terminée** :6testsphysiques+1bridge passent,tousjoints,Swapouts0.1_986_560logitsfinisbyteexact sur4cas,greedylog_probsidentique/zero→ID0,formese/dtypesinvalidesrejetésavantévaluation,2évaluationsT1contre1jointe. OraclesexternesMAIN/HOLD+têteMTP,étatscomplets/commits1/2,budgets1/2/3/17,annulation/récupération passent. Micro5blocsavecconsommateurgreedyidentique :médianerapport1.040434181180639 ; ~8,17→7,75ms, pasdegainrelease. heads/quality-summary.json. GardesvitesseB48décisions+200échelles+7monitor+4préflight passent ; règlebloc4prospectivepréservée. Lancer lamutation2évaluationspuisrestaurationsha avantvitesse.

- **43-B mutation évaluations : failed_or_interrupted** ; gates/mutation/result.json, sourcesrestauréesbyteexact, ciblepositiveimmuablepréservée.

- **43-B mutation batterie interrompue avant GPU, gardée comme échec externe** : le buildmutant réussit, puis `pmset` signaleACPower78% ; l’assertionBattery arrête lecontrôleur avant toutcontre-exempleGPU. Sourcesqwen4 restauréesSHA a8aedf9e..., résultatfailed_or_interrupted conservé dansheads/mutation/result.json, pasdemutationdétectée annoncée. Les7contrôlesqualitéprécédents ontterminé surbatterieavec leursgardespassées.

- **43-B-AC révision préenregistrée avant nouvel essai** : l’alimentationactuelle estsecteur ; lesdemandeshumaines précédentes autorisent desnouveauxtémoins secteur et ladernière demande « testquandmême » accepte lesbatteriesansimposer de débrancher. Continuer matchedsursecteur, ne compareraucuntok/sBàunbrasbatterieA. Nouveaucontrôleurmutation-ac conserve l’échecbatterie ; mêmepropriétéetmêmesourcesmutantes, nouvellecompilationpourfiger exactementleursartefactsaprèsrestauration. GardesACavant/après, testGPUborné45s,puisrestaurationbyteexact ; compilersetmodèles restent séquentiels. AdapterlescriptvitesseBnonencoreexécutéàACavant toutbenchmark, archivesbatteriepréparatoiresconservées ; modèle/cache/oracles/blocs/critèresinchangés. Pasde nouvellecampagnepourbruit, changementd’alimentationexplicite.

- **43-B mutation évaluations : detected_and_restored** ; gates/mutation/result.json, sourcesrestauréesbyteexact, ciblepositiveimmuablepréservée.

- **43-B contrôle frontière LES préenregistré avant nouvelle exécution** : le testhistorique41 `flash_lookahead_preserves_full_logits_states_and_pair_commits` vérifiait les anciens appels de tête ; B change le point d’évaluation GPU et doit donc recontrôler les leases/cache/prefetch. Exécuter une fois le même test de production ignoré, unitépositiveB749becfc, après restaurationmutation ; 20combinaisons prédicteurF32/F16 × profondeur0/2/4/8/10 × commit1/2, sixlogitscibles etétatscomplets comparés auparcoursmono-token. Le test forceunReaderPoolmêmeàdepth0 et activeLRUpredictif ; qualitéuniquement,pasbenchmarkLFU. Cache4Gio/71slots,512Mio/readers4,ACmonitor2s,Swapin/out256Mio,360s. Les anciennes preuves41 restentconservées ; nouvelleexécutionjustifiéeparla modificationBdesfences. Le picprocessus de ce test n’est pas exposé par le logger et sera marqué nonmesuré, sans inventer unevaleur ; les autres processusB fournissentleurspropres pics.

- **43-B-AC mutation détectée et restaurée** :retourauxdeuxappelslogitsbloquants reproduitlecontre-exemple ducompteur(1testéchoue, propriétéoneevaluation), puisrestaurationbyteexacta8aedf9e ; sourcesetbinairespositifsB749becfc/1908e7f1inchangés. Résultatheads/mutation-ac/result.json ; échecbatterieconservé. GardesCPUheads-les144+12+31+17+16intégrationspassentavecACsimbulée. IdentitéLESfigéeavantlancement, unmodèleaucuncompilateur/proveur.

- 43-P profil lookahead-states : **passed**, swapouts+0octets ; quality.json/log.

- **43-B frontièreLES terminée** :1testphysique/20combinaisonsnonvides passent, F32/F16×depth0/2/4/8/10×commit1/2, logits/étatscompletsbyteexact,failedprefetch0,tousprocessusjoints,Swapouts+0octets. Picprocessusnonmesuré surcetestconservécomme limite ; GPU/FFInonprouvésparKani. Résultatsheads-les/summary.json.

- **43-B-AC vitesse figée avant premier bras** :sourcepositiveB1908e7f1/unité749becfc restaurées etrevérifiées,20combinaisonsLESqualifiées, mutationACdétectée,100régressionsPythonA réutiliséesparhashdesscriptsdeproductioninchangés. Gardesvitesse48décisions/200échelles/8monitor(incluantAC)/4préflight passent. DépendancesMLXdylib/metallib égalementempreintéesavantBvitesse dansmlx-dependencies-before-b-speed.json ; nepasprétendreavoircollectéceshashesavantA. Identitésources/binaries/gardes/qualitéfigées speed-heads/identity-heads.json. LancerOFF16bras sursecteur, puisMTP ; mémoires/alimentation/dérives/critèresBpréenregistrés, aucunautremodèle/build/proofactif.

- **43-Drafts-H lecture de headers préenregistrée, aucune inférence** : compléterla lectureprimairesanspoidspar des requêtesHTTPRange strictementbornées pourlesheaderssafetensors des deux révisionsépinglées. Vérifier206/Content-Range/tailles/header≤1Mio puisformes/dtypes/offsets/nonchevauchement etnombredeparamètrescontreAPImetadata ; arrêter siRangeignoré ouformatinvalide. Objectif : qualifierleslayoutsréels desprojecteurs/selector/Markov etvérifierlepartagedesembeddings/head. Nejamaischarger lesdonnées tensors ouexécuter lecode distant. Lectureréseau légèrependantB, aucun downloaddepoids ni autre modèleGPU ; une indisponibilité restera nonvérifiée, pas unporttesté.

- 43-heads baseline MAIN-0-0-0-H : **validated**, 9.316652742767802tok/s, pic8224479880octets, Swapouts+0octets, Swapins+4653056octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/heads-baseline/execution.json.

- 43-heads baseline MAIN-0-1-0-C : **validated**, 8.171867427984484tok/s, pic8222759536octets, Swapouts+0octets, Swapins+2097152octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/heads-baseline/execution.json.

- **43-Drafts-H terminé : headers vérifiés, aucune donnée de poids lue**. DFlash2 :81tenseurs/603_065_600élémentsBF16, header8_800octets ; DSpark :62tenseurs/664_569_857élémentsBF16, header6_552octets. HTTP206/Content-Range, bornes/nonchevauchement, dtype/tailles et totauxAPI concordent ; 15_368octets lus au total, données tensors0. `drafts/header-review.json` conserve les layouts exacts selector/Markov/confidence et fc2560×12800 ; aucun modèle draft exécuté, aucune mesure de débit/RAM.

- **43-Drafts-I préenregistrement avant tests/implantation** : nouvelle demande humaine « après ça passe aux tests DFlash et DSpark ». Finir et qualifier B OFF puis MTP avant toute autre inférence/compilation. Préparer en lecture seule le plus petit port réutilisant le moteur DFlash existant ; DFlash2 puis DSpark sur Qwen3.8-Flash-Next EXL3 2.05bpw, révisions pinned ci-dessus. Distinguer backbone8, propositions sélectionnées et largeur vérifiée ; comparer capturesHC5couches, RoPE/mask et logits draft à un oracle indépendant avant vitesse. Tester formes/budgets/rollback/erreurs et vrai parcours bridge ; oracle cible greedy inchangé, zéro-tensor/zéro-test interdit. Vérifier configurations et code amont primaires, ne pas exécuter de code distant non inspecté. Les downloads de poids et builds attendront la fin des benchmarksB. Protocole RAM : cache cible4Gio/allocator512Mio, un seul couple cible/draftGPU à la fois, pic≤10Gio et nouveauxSwapins/out≤256Mio ; alimentation constatée à figer au lancement. Prévoir warmup et témoins appariés sansMTP puis MTP natif puis draft ; aucune vitesse annoncée avant correction et matrice qualifiée. Un blocage d’architecture ou oracle absent sera signalé explicitement, pas transformé en gain.

- 43-heads baseline MAIN-0-2-1-C : **validated**, 8.199289861716405tok/s, pic8222235296octets, Swapouts+0octets, Swapins+8126464octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/heads-baseline/execution.json.

- 43-heads baseline MAIN-0-3-1-H : **validated**, 8.436968311537601tok/s, pic8223627936octets, Swapouts+0octets, Swapins+2424832octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/heads-baseline/execution.json.

- **43-heads baseline terminé : non_conclusive_validity_stop**, 4/16bras ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/heads-baseline/result.json.

- **43-B OFF secteur terminé : nonconcluant, arrêt de validité**. TémoinMAIN9.3166527428 puis8.4369683115tok/s, max/min1.1042654817>1.10 ; candidats8.1718674280/8.1992898617, ratios0.8771248273/0.9718289270. Quatre bras complets/12générations128exactes ;12brasnonlancés, `parity_complete:false`, tousprocessusjoints. NouveauxSwapouts0, pics≤8_224_479_880octets ; Swapinsglobalnonzéro. Aucun gain causal ni nonrégressionOFF établie. `heads-baseline/result.json` ; autorisation prospectiveB permet maintenantMTP après ce statut, mêmes binairesfigés et critèresbloc4, aucune relanceOFFpourbruit.

- 43-heads mtp MAIN-0-0-0-H : **validated**, 8.424056629193895tok/s, pic9279444272octets, Swapouts+0octets, Swapins+3735552octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/heads-mtp/execution.json.

- **43-Drafts-I contrat supplémentaire identifié avant implantation** : SGLang primaire `dflash.py`e00930c5 `_score_edges` ajoute unary + dot((predecessor * hidden), successor), sansfacteur0.25. Notre kernelpackedancien utiliseDFLASH_EDGE_SCALE0.25 etaccumulationF32 ; nepasleréutiliseraveuglément pourlenouveaucheckpointBF16. La diffusion ciblée réutilisera seulementletop16existant, puisunecompositionMLXBF16sanscef acteurpourlesedges, comparéeàunoracleNumPy indépendant. DSparkvanilla ajoutew2(w1[previous])auxlogits debase, headconfidence2816→1 séparée. Sourceprimaire ethashes `build/flash-opt-43/drafts/upstream/source-identity.json` ; aucune mesure de draft encore.

- **43-Drafts-T protocole prototype avant code** : commencer parun prototype natif de test, pasuneactivationdes optionsbridge existantesdestinéesauxautresQwen. Charger strictementles81/62tenseursBF16pinned, config/tags/formesdéfinies, sansQ4 (sortie640 noncompatibleavec notreformatQ4aligné256). Captureruniquement5sortiesdecouchecomplètes, moyenneF32sur4HC puisBF16 ; comparerauxfixturesPonyindépendantesoracle07/08 déjàqualifiées, 5tokensminimum/parfixture, logits etétats inchangés. Backbone8lignes,3propositionsinitiales pourles2modèles (verify4), puis7si la garde mémoirelepermet ; F32RoPE/masques spécifiques1e4+window2048 vs1e7+full. RéutiliserlesopérationsArray/norm/SDPA ; convolutionsBF16explicites etsélecteurBF16avec NumPycommeoracle, aucunimportTorch/remote. Vérificationciblelayer-major, MoEroutesmonoligne etcohortesgroupéesjusqu’à8avec fractionnementsbornésparslots/10 ; snapshotdepréfixe exactGDN/QSA/PLEetcommit1..N. L’ancienparcours1/2ligne garde soncontrat ; interfacesdetest isoléesavanttouteintégrationpublique. TesterN1/2/4/8, touspréfixesretenus, caches10/19/71etformesinvalides/erreurs ; bornesKaniCPU + tentativeKani de la vraie vérificationMLX. Nouveau code/fixtures/superviseursdansunephase séparéeaprèsB ; aucunbuild/inférence/downloaddepoidsconcurrentB. Débitsprototypeéventuelsneserontpasannoncéscommeboostlivré.

- 43-heads mtp MAIN-0-1-0-C : **validated**, 8.887642643482533tok/s, pic9255163208octets, Swapouts+0octets, Swapins+655360octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/heads-mtp/execution.json.

- **43-Drafts-T préparation isolée pendant B-MTP** : un nouveau fichier Rust nonréférencéet noncompilé peut êtrepréparé dansnative/src/flash_draft.rs ; il nefaitpaspartiedessourcesdu binaireB figéet ses fichiers identifiésrestent inchangés. Aucunbuild/nouveaumodèle avantlafinB. L’intégrationcfg(test), lesmodificationscibleetlesmesures necommencentqu’après qualificationB. Relever spécifiquement `DSpark sample_from_anchor=true`par défaut avant de choisirlesindicesdehidden, nepasimporteraveuglément ledécalageDFlash2.

- 43-heads mtp MAIN-0-2-1-C : **validated**, 8.931259434502387tok/s, pic9010175272octets, Swapouts+0octets, Swapins+458752octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/heads-mtp/execution.json.

- **43-Drafts-T révision prospective avant toutcode draft** : lectureduworkerSGLang primairee00930c5 confirmeque `DFlashDraftModel.set_block_size` adapte lebackbone au nombredepositionsvérifiées, ce n’estpasunbloc8fixe àtoutesleslargeurs. Avec3propositions, DFlash2fait4requêtes etsélectionneleshidden1..3 ; DSpark `sample_from_anchor=true`par défautfait3requêtesetselectionnehidden0..2. BlocentraînementDF2=8/DSpark=7, largeurrequêtedraftetlargeurverifyciblesontdistincts. L’entrée « backbone8lignes » justeau-dessusestunehypothèsepréparatoire désormais rejetéeavantimplantation ; pour7propositions utiliserrespectivement8et7requêtes. Sources `dflash_worker_v2.py`l476–493 et `dspark_components/dspark_draft.py`l218–219,381–464, configs. Lescalculsnoncausauxdépendentdunombredequeries, donc tronquerlasortied’unbloc8 seraitunessai différentànepasprésentercommeportfidèle.

- 43-heads mtp MAIN-0-3-1-H : **validated**, 8.710865372439645tok/s, pic9008717120octets, Swapouts+0octets, Swapins+131072octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/heads-mtp/execution.json.

- 43-heads mtp HOLD-0-0-0-H : **validated**, 8.11933405508972tok/s, pic8998919416octets, Swapouts+0octets, Swapins+2867200octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/heads-mtp/execution.json.

- 43-heads mtp HOLD-0-1-0-C : **validated**, 8.109059633600028tok/s, pic8985466160octets, Swapouts+0octets, Swapins+65536octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/heads-mtp/execution.json.

- 43-heads mtp HOLD-0-2-1-C : **validated**, 8.170052237910841tok/s, pic9003965736octets, Swapouts+0octets, Swapins+65536octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/heads-mtp/execution.json.

- 43-heads mtp HOLD-0-3-1-H : **validated**, 8.039531831446212tok/s, pic9002229032octets, Swapouts+0octets, Swapins+458752octets ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/heads-mtp/execution.json.

- **43-heads mtp terminé : rejected**, 8/16bras ; docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/heads-mtp/result.json.

- **43-B MTP secteur termine : rejet selon critere preenregistre**,8brascomplets/24generations128exactes,8nonlances,tousjoints,Swapouts0,pic9_279_444_272octets. MAINratios1.0550312082/1.0253010525, HOLDratios0.9987345734/1.0162348268 ; premierepaireHOLD<1, critere toutespairesnonnegatives impossible. Cette petite negativite ne prouve pas une regression causale, mais aucun gain qualifie sur les deux prompts. Pas de repetition pour bruit ; OFFreste nonconcluant. heads-mtp/result.json et heads/decision.json. Retirer helperproductionB/compteurtestspecifique ; conserver patch/binaires/preuves. Cnonlance : priorite humaine aux drafts.

- **43-Drafts-T limites numeriques avant mesure** : oracleNumPyCPU independantBF16/RoPE/SDPA/convolutions sansMLX/torch. RMSErelative<=2% pour5sortiesdecouche+finale,<=1% pour10cachesK/V ; capturesHC depuisoracles07/08<=0.4%BF16 ; logits/etatscibles byteexact. Selectiondirecte exacte, mutations0.25/pr edecesseurMarkovfige detectables ; confidenceF32toleranceabsolue1e-4. Verifier formes/comptes/finitude avantvitesse ; aucunelargissementapresresultat. Prototype natif de test, aucune activationDesktop. EchecdecodageUTF8ducontroleurpreparatoire conserve drafts/preparation-failures.json, aucune mutation executee avant sa correctionASCII.

- **43-Drafts-T CPU oracle initial** : Ruffformat/lint strict passent ;21testsPython passes/0ignore en0.24s (BF16arrondis/ties/signedzero/25700valeursechantillonnees, headers/troncature, captures5couches/mean,RoPE,convolution, sortiesnonvides/finies). Pas de calcul de vrais drafts encore ; frontiereCLI/interruption a ajouter. `drafts/cpu-oracle-initial.json`.

- **43-Drafts-T preparation** : deux poids pinned telecharges et SHA256/tailles verifies, pas de code distant execute ; downloads.json. Premier Clippy retourne E0308 (Array a emprunter dansconvolution), aucun testGPU lance ; diagnostic/sourcehash conserves preparation-failures.json. Correction emprunt uniquement, repetition des controles affectes. La matrice largeMoE est limitee au test independant MoE ; aucune repetition supplementaire des anciennes matricesLES.

- **43-Drafts-T avant compilation finale phase1** : contrat cohortes slots/10 borne1..8 utilise dans le vrai fallbackMoE, commitprefixe1..N borneN<=8, harnaisKaniCPU symboliques. Proto cfg(test,chat) uniquement : moyennesHC, backboneBF16 specifique, selectionDF2sans0.25/Markovavecconfidence, verificationlayer-major etRAIIreset si commit abandonne. Le parcours public normal garde sa limite2lignes. OraclesCPU reels initiauxDF2/DSpark termines, 603065600/664569857parametresBF16 finis chacun,20arrays nonvides ; regenerationqualifiee apres ajout du garde de formes (changement de protocole explicite, pas une repetition GPU) et comparaison des20SHAanciens/nouveaux. Python24tests passent apres ajoutCLIerreur/interruption/non-ecrasement ; erreurI001imports corrigee, lintstrict repasse. Pas de calculGPU draft encore. Lancer fmt/Clippy/fullrelease/build/KaniCPU/KaniMLX/CrossHair sequentiels via drafts/cpu-checks-supervisor.txt, aucunautremodele.

- **43-Drafts-T deux oraclesCPU qualifies** :20arrays chacun, formes/finitude et603065600/664569857parametresBF16 verifies,20SHA identiques aux calculs initiaux avant garde de forme. Aucune mesureGPU encore. `drafts/numpy-qualified.json` et source exacte `drafts/oracle-source-qualified.txt` figent les calculs avant ajout du validateur de diagnostics independant ; ce dernier ne modifiera pas les equations. Lesfixtures de selection distinguent explicitement le facteur0.25 obsolete et le predecesseurMarkovfige.

- **43-Drafts-T reprise du 20 octobre avant GPU** : aucun modele/test/build reste actif ; secteur100%. Phase1 :120testsRust passes/116ignores, fmt/Clippy/build reussis ;137obligationsKaniCPU reussies et6couvertures atteintes surles2vraishelpers (capaciteusize/offsetsi32/total-retainedusize, N1..8). KaniMLX initial s'arrete sur E0502 dans le harnais cfg(kani), pas une preuve ni un ICEMLX ; corriger le borrow du Result avant nouvelle tentative et archiver le premier log. Harnais seulement modifie, algorithme normal inchange ; reconstruire et figer phase2 avant toute inference pour aligner les empreintes. CrossHair absent. OraclesCPU des deux drafts qualifies ; superviseur clone et27regressionsPython passent (144anciens diagnostics/12VM/31composants/17tetes/16processusfactices reap). Aucun resultatGPU draft annonce, aucun gain push.

- **43-Drafts-T KaniMLX corrige tente** : E0502 du harnais resolu avant le nouvel essai ; compilation atteint maintenant l'ICE Kani0.68 intrinsics.rs:243, proprieteMLX nonverifiee. Premier E0502 et nouvel ICE gardes danschecks, aucune preuveGPU revendiquee. Ajout prospectif de compteursI/O/nbtokensprompt/contexte au futur bras de vitesse, hors chronometrage ; I/O inclut prefill et ne sera pas assimile aux Pageins macOS. Rebuildphase2 format/Clippy/fullrelease/engine avant premier GPU ; phase1 jamais lancee sur modele.

- **43-Drafts-T phase2 figee avant premier GPU** :4controlesphase2 passes et joints,120testsRust/116ignores, KaniCPU137obligations/6couvertures (helpers nonmodifies), KaniMLXICE conserve. Matrice12processus sequentiels identifiee avec deux nouveaux checkpoints BF16, fixturesCPU completes et binaires phase2 immuables ; phase1 nonexecutee conservee. GardesCPU144diagnostics/12VM/31composants/17tetes/16processusfactices +27testsoracles/validateurs passent, nettoyage verifie. Secteur, cache4Gio/71slots/allocator512Mio/readers4/LES0, Swapin/out<=256Mio continus/2s, timeout360s, nouveaux diagnostics pic<=10Gio. DemarrerDFlash2numerique puis captures/prefixes, MoElarge et oraclescibles/bridge, generationDF2, puis DSpark ; pas de benchmark de vitesse avant correction. identity.json et quality-matrix.json.

- 43-P profil dflash2-numpy : **failed**, swapouts+non mesuréoctets ; quality.json/log.

- **43-Drafts-T phase2 interrompue : chargeurBF16 bloque avantGPU**. Premier test dflash2-numpy echoue en0.238s (NoSuchFile),1processusjoint/11nonlances. Cause reproduite : Draft.load utilisecheckpoint.inspect, qui exigequantization_config.json EXL3 absent desdraftsBF16. AucunpoidsGPU/bac kboneexecute, aucune divergence ni vitesse annoncee. Archive phase2-loader-failure/ (identite, sources exactes, matrices, log/decision) ; correctionparread_header strict etchargementBF16direct, ajouter regressionCPU ne necessitantniEXL3niGPU, puis requalifierphase3. Profiter du changement de superviseur avantrelance pour hacher lesgrosfichiers parblocs1Mio, memoireconstante ; nepasrelire1.3Gio enunseulbufferPython.

- **43-Drafts-T correctif chargeur avant phase3** : mutation du retour a EXL3inspect detectee par le vrai nouveau testCPU (1echec attendu), source restauree SHA917d9fb3 identique ; reader-regression-mutation.json. Lancer le testpositif, fmt/Clippystrict/fullrelease/build puis tentativeKani du vrai chargeurrawBF16. AucunGPU pendant ces controles ; reutiliser les137obligationsCPU/6couvertures deshelpers inchanges. Nouveau superviseur drafts3-quality, jamais ecraser la phase2 en echec.

- **43-Drafts-T phase3 qualifiee avant GPU** :121Rust passes/116ignores, fmt/Clippystrict/build passes ; moteur1dfba263 inchange (prototypecfgtest), unitee4871c3c. Mutationchargeur detectee/restauree puis testpositif passe. KaniMLX chargeur tente avec envcorrige, memeICEintrinsics.rs243, nonverifie ; tentativeinitiale mauvais nomdecleenv conservee. Gardes144diagnostics/12VM/31composants/17tetes/18integrationsprocessus et27regressionsnative passent,4contr oleshashstreamingbornes1Mio. Matrice12 qualitephase3, memeprotocole que phase2, checkpoints/oracles verifiesparhashstreaming. Secteur fixe, cache4Gio/512Mio/LES0, unseulGPU a lafois ; commencerDF2 puisDSpark, aucunTPS avantparite.

- 43-P profil dflash2-numpy : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil dflash2-prefix : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil wide-moe : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil held : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; quality.json/log.

- **43-Drafts-V preenregistrement vitesseprototype largeur3 avant implementation du superviseur** : eligible seulement apres12controlesGPU qualite passes et mutationsselector detectees/restaurees. Sursecteur comparer OFF, DFlash2, DSpark, MTPnatif, puis ordreinverse MTP/DSpark/DFlash2/OFF pourchaque promptMAIN/HOLD :16bras,128warm+2x128mesures,127tokensdecode, cache4Gio/512Mio/readers4/overlap1/LES0. Hash128FNVhistorique et egalite des128IDs vsnouveautemoinOFF, bornes/formes/finitude/compteurs verifies ; memesinstructionsRusttest etmodeles, aucunmelangeavec lesanciensTPSbridge. GardesACcontinue2s, deltasSwapin/out<=256Mio et zero nouveauSwapout pourqualifierlegain, timeout360s/bras,pic<=10Gio. Surpluspic autorise<=1.5Gio pourdraftsBF16 (poids1.2/1.3GB),<=1GioMTP ; aucune interpretation dechargeGCcommegain. DerivetemoinsOFF<=10%, intra-bras<=25%, ratioapparie>=1.0 pourtoutespaires et moyennegeometrique>=1.01 surchacundes2prompts avantdeclargainprototype ; abandondugain si echecdevalidite, pasderelancepourbruit. Unbrasdraftpluslent resteconserve pourdiagnostic coutdraft/verification etacceptation, pasdepromotion15presumee. PasdeCPUbuild/proof/autremodeleGPUpendantmesures. Portbridge/releaseetnouvelleverification requis avantannoncegainlivre/pushcommegain.

- 43-P profil bridge : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil dflash2-greedy : **failed**, swapouts+non mesuréoctets ; quality.json/log.

- **43-Drafts-T phase3-4G interrompue par garde memoire** :8processusGPU passent, dont bridge200.76s, puisDF2greedy arrete/reape a100.969s pour Swapinsglobauxmaximum 276529152octets>256Mio ; maximumSwapouts 162332672octets. Pasde diagnosticgreedy complet niTPS, picDF2greedy nonmesure. Etat/loggardes conserves drafts3-quality/memory-stop.json,3processusDSpark nonlances. Aucunelargissement seuil ; nouvelessai explicite cache3Gio/53slots (au lieu4Gio/71), meme512Mio/AC/256Mio/timeout360s. Sources/unitee4871c3c inchangees. Nouvellequalite6processus : DF2prefixes+greedy, DSparknumpy+prefixes+greedy, MTPsession3G. Reutiliserparhash lesoraclescibles/largeMoE/bridge4Ginchangés enprecisant leursconditions ; aucunbridge3Gdistinct encoreverifie. Vitesse16bras tousen3Gio, nouveaux OFF/MTP, jamaiscomparerau4G. Regenerergardes/identiteavantlancement.

- **43-Drafts-T nouveauprotocole3G fige** : gardes144/12VM/31composants/17tetes/18integrations et27tests passent sur le nouveau superviseur ; binaires/sourcephase3 inchanges. Lancer les6controlesconcernes sequentiellement sansbuild/proof/autremodele ; limites256Mio et10Gioconservees. Preparationvitesse : importinutiliseF401 puispatchcontextmanque corriges avantlancement,25casdiagnostics+7decisionsCPU passent, pasdebenchmark encore.

- 43-P profil dflash2-prefix : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil dflash2-greedy : **failed**, swapouts+non mesuréoctets ; quality.json/log.

- **43-Drafts-T qualite3G arret correctiffrontiere** :DF2prefixes15cas passent20.672s, Swapin/out0 ; DF2greedy echoue23.151s sansswapin/out, messageincomplete draft generation,1processusjoint,4nonlances. La condition impose uneduree>0 memeaubudget1 dontdecodevide peutprendre0ns : corrigercontratpourreporterexactement0aulieu dechronometrerunebouclevide, enrichirmessagebudget/queue/duree pouridentifier touteautrecause. Etatgreedy incomplet, pasdeTPS niDSpark executes. Nouveauphase4 apresfmt/Clippy/fullrelease/build/controleCPUPython ; nepasrelacherparite/formes niRMSE. Reutiliserparhash les5controlesindependantsphase3 inchanges (modulegenerate seulmodifie), repetergreedy etDSpark nonlances ; verificationprefixe etsourcebinaire a realigner sur phase4 unefois.

- **43-Drafts-T phase4 avantGPU** : budget1 reporte explicitementdecode0, regressiongreedy etvalidateurPython lecontrolent ;27tests passent (3mutationsdureessupplementaires),121Rust/116ignores, fmt/Clippy/build passes. Kani vrai generate budget1/2/prompt2 symbolique tente, memeICE intrinsics.rs243, nonverifie. Gardes144/12/31/17/18+27 passent. Unitec918e6e1b353a5cee82e4b03de180317daea25d4a91b8527bd31ffc4cd6e4837 figee ; nouveaupipeline7 en3G : DF2numpy,DSnumpy,prefixesDF2/DS,puisgreedyDF2/DS etMTPsession. Lesdeuxbackbones serontdonc controlesavantleslonguesgenerations. Oracles etseuils inchanges, binairesphases2/3 etleurs echecsconserves.

- 43-P profil dflash2-numpy : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil dspark-numpy : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil dflash2-prefix : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil dspark-prefix : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil dflash2-greedy : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil dspark-greedy : **passed**, swapouts+0octets ; quality.json/log.

- 43-P profil flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; quality.json/log.

- **43-Drafts-V preparationmatrice** : tentativeavecpythonsysteme3.9 echoue surPEP604 avant touteecriturematrice/mesure ; commande corrigeeversvenv3.12,16bras3Gioprepares. Aucunbrasvitesse lance ; attendrequalitecomplete etmutations. Gardes25diagnostics/7decisions passent, monitor8cas precedents inchange.

- **43-Drafts-T phase4 qualitecomplete** :7processusGPU passes/reapes,2backbonesBF16/16comparaisonsnonvideschacun,selectionexacte/confidence,15prefixesparmodeN1/2/4/8 byteexact,capturesDF2/DS byteexact,greedybudgets1/2/3/17/64 tokens+etatsidentiques,MTPsession3Gpasse. NouveauxSwapouts 0octets, Swapinsglobaux 31653888octets. Picsgreedy DF2 8926682312octets /DSpark 9056804184octets ; qualitepasTPS. Deuxiemeerreurfrontiere res olue budget1decode0 ; generationslonguesfinissent132.26/134.32s incluantnombreuxprefills+oracles. Les5ancienscontrolesphysiques inchanges(sourcefonction/binairemoteurinchanges) restenttracesdansphase3-4G, pasredeclarescommeexec3G.

- **43-Drafts-M prereg avantmutation** : memephase4 sourcepositivec918e6e1/unitefigee. Unecompilationtemporaire injecte3erreursindependantes : DF2edge x0.25 obsolete, DSparkpredecesseurMarkov fige, refusdecode0aubudget1. Les2testsNumPy doivent echouerexactementpourselector, legreedyexactementbudget1/queue0/duree0 ; nombre1testechoue nonzero, jamaisuneerreurdechargement acceptee. Secteur/cache3G/512Mio, limitesSwapin/out256Mio/360s, pasdautremodele/compilateurpendantGPU. Restaurerbytes/SHA puis reexecuterles3testspositifs surunitepositiveimmuable, joindrechaqueprocessus. Aucunevitesseavantfin ; superviseur mutation-supervisor.txt preenregistre.

- **43-Drafts-M termine :3mutations detectees/restaurees, positifsrepasses** : facteur0.25 etMarkovfige echouentchacun surselectorindependant ; refusdecodevide echoue exactementtokens1/budget1/queue0/seconds0 (reproductiondeterministe). SourcesrestaureesSHA f8c9bbaff1d6f554c8355576b2e2328563eb5280692683613de66e5c46972ce5 ; deuxNumPy+greedyDF2complet repassent surunitepositivephase4.7commandesjo intesdontbuild sansmodele, gardeAC/VMconservee ; mutations/result.json. AucunTPSencore. SourceRustenproductioncfgtestseulement, moteurreleasememeSHA1dfba263.

- **43-Drafts-V qualifie avantpremierbras** :448regressionsPython passent81.67s/0ignore,36superviseursformat/lintstrict passent, fmtRust/diff/YAMLpasses ;121Rust/116ignores etCPU137obligations/6covers restenttraces, KaniMLXICE/CrossHairabsent explicites. Matrice16 en3Gio/53slots figee, unitec918e6e1 ;7controlesphysiquesphase4+5preuvesphase3surcheminsinchanges,3mutationsdetectees/restaurees et3positifsrepasses. Gardes25diagnostics/9qualification/7decisions+8monitoranterieursinchanges. Sources/modeles/binaires/goldhash128+compteursMTP reempreintesdansdrafts-speed/identity.json. Secteurconfirme ; lancer OFFpuisDF2/DSpark/MTP etordreinverse,deuxprompts ; aucunbuild/proof/autremodelependantmesures.

- 43-Drafts-V brasprototype {"name": "MAIN-0-off", "status": "validated", "tps": 9.0926551641492, "peak_bytes": 7155341240, "swapout_bytes": 0, "swapin_bytes": 6225920} ; drafts-speed/execution.json.

- **43-Drafts-R lecturecouts preregistree pendantV fige** : analyser seulementlesprofilsqualiteexistants (pasdesnouveauxTPS) etlesappelsdeverification ; DF2budget64 indique0.551s draft/6.665s verification+append, donc cibleprioritaireestlav erification. Examiner leroutageMoe4lignes et la politiqueconfidenceDSparkSGLangpinned pouridentifierlesynchronisationsencorescalaires etcequedisaitlamont. NouveautevsA/B : union4lignesdraft/3G, fusiondesfences de GEMVindependantes (paslecastpartageA niGEMMnumeriquementdifferent) ; nepasrelancerA/B. Lectureseule pendant16bras : aucune modification dessources/binaires/scriptbenchmark/modeles ni compilation/proof/inferenceadditionnelle. Statutlectureencours, aucunprototype ni gainqualifie.

- 43-Drafts-V brasprototype {"name": "MAIN-1-dflash2", "status": "validated", "tps": 7.985285972143922, "peak_bytes": 8859966304, "swapout_bytes": 0, "swapin_bytes": 196608} ; drafts-speed/execution.json.

- **43-Drafts-R lecturepartielle terminee, aucunprototype** : route() retourneungraphGPU, topklegacy ne litpasCPU ; selected.to_u32 uniqueapresconcat4lignes, donc hypothese4fences dejaelimineeparlecodeactuel, aucune implantationinutile. Cache.reserve dedupfreq parappel (comportementhistorique, pasencoreessai) ; cout a etudieraveclesI/OplutotquunfauxgaincastA. PremierDF2V7.985tok/s,82/133propositions acceptees/45blocs, verification+append93.3/93.3%dureedecode ; nombrespartiels, pasgainfinal. Cheminpremierrechercheamont fauxsousdossier(2fichiersabsents) corrigeversupstreamflat ; lectureconfidenceworkercontinue, aucunpoids/compilation.

- 43-Drafts-V brasprototype {"name": "MAIN-2-dspark", "status": "validated", "tps": 5.788295295631302, "peak_bytes": 8997346240, "swapout_bytes": 0, "swapin_bytes": 0} ; drafts-speed/execution.json.

- 43-Drafts-V brasprototype {"name": "MAIN-3-mtp", "status": "validated", "tps": 9.263747755361017, "peak_bytes": 8004032992, "swapout_bytes": 0, "swapin_bytes": 65536} ; drafts-speed/execution.json.

- 43-Drafts-V brasprototype {"name": "MAIN-4-mtp", "status": "validated", "tps": 9.388275617617516, "peak_bytes": 8007326152, "swapout_bytes": 0, "swapin_bytes": 0} ; drafts-speed/execution.json.

- 43-Drafts-V brasprototype {"name": "MAIN-5-dspark", "status": "validated", "tps": 5.910077648459625, "peak_bytes": 8982780912, "swapout_bytes": 0, "swapin_bytes": 5767168} ; drafts-speed/execution.json.

- 43-Drafts-V brasprototype {"name": "MAIN-6-dflash2", "status": "validated", "tps": 8.110496213773644, "peak_bytes": 8882887544, "swapout_bytes": 0, "swapin_bytes": 7913472} ; drafts-speed/execution.json.

- 43-Drafts-V brasprototype {"name": "MAIN-7-off", "status": "validated", "tps": 8.866610844457057, "peak_bytes": 7134959544, "swapout_bytes": 0, "swapin_bytes": 3915776} ; drafts-speed/execution.json.

- 43-Drafts-V brasprototype {"name": "HOLD-0-off", "status": "validated", "tps": 7.8383701575661435, "peak_bytes": 7153326032, "swapout_bytes": 0, "swapin_bytes": 262144} ; drafts-speed/execution.json.

- **43-Drafts-V revision humaine avantpoursuite** : Justin demande de relireledernierdocumentDFlash2/DSpark carleprototypepeutetre maloptimise. HuitbrasMAIN complets (OFF9.092655/8.866611,DF2 7.985286/8.110496,DSpark5.788295/5.910078,MTP9.263748/9.388276), Swapouts0 ; aucun gainnewcode. TerminerletemoinHOLD0 dejaencours,puisSIGINT superviseur identifie,reap enfantcourant eventuellementlancependantarret ; conservermatricepartielle etpariteglobaleincomplete, pasdeclargain2prompts. PrioriteauditV2section9 etpapierofficielDSpark (revdocSHA 9d450f3a307848552f749c608902c1c1ac30b50ffb103287f846b8ce5dab9012), comparaison lignesduport vsreferenceoptimisee avantnouveauxessais ; aucune nouvellemodificationexecutable autoriseeparlepapierlui-meme.

- 43-Drafts-V brasprototype {"name": "HOLD-1-dflash2", "status": "interrupted"} ; drafts-speed/execution.json.

- **43-Drafts-V termine interrupted**, 9/16bras ; drafts-speed/result.json.

- **43-Drafts-V arret/reap confirme suitea orientationaudit** :9brascomplets/27generations128IDsstrictementexacts,1brasHOLD1DF2interrompu etjoint,6nonlances ; statusinterrupted/parity_completefalse. MAIN8bras equilibrescomplets ; nouveauSwapout0 surtouslesbrascomplets. HOLD0t emoin7.838370tok/s termine pendantla premiereidentification(ancienPIDenfantdejaexit), puisSIGINTsuperviseur79643 verifieparargvexact ; aucunautreprocessustouche. Aucune inference restante, sourcesfrozeninchangees. PasdegainDFlash/DSparkvalide,15nonatteint ; nepasconfondreleschiffresaveccomparaisondeDSparkcalibrecomplet. Revuepaper/AuditV2maintenantprioritaire, pasdeprototypewidth7lance.

- **43-Drafts-R2 — audit demandé, préenregistré le 20 octobre avant approfondissement** : relire le chapitre 9 de l’audit V2 fourni, le papier DSpark et les sources primaires DFlash2/SGLang. Comparer le prototype figé phase4 (unité `c918e6e1`, source draft `f8c9bbaf`) aux contrats et optimisations publiés : chaîne réelle captures/backbone/logits/propositions, template thinking, confiance/calibration/SPS, largeur, dépendances Markov et vérification cible. Vérifier aussi la révision SGLang `3c560089` citée par le guide Inco, distincte de `e00930c5` déjà lue, avant de conclure à un écart d’équations. Hypothèse nouvelle : le résultat faible du port statique n’évalue pas le moteur DSpark calibré et peut être aggravé par un protocole de domaine différent. Lecture seule et analyse des mesures V existantes ; aucune nouvelle inférence, aucun build, aucune modification exécutable ni essai largeur7. Les constats de code seront distingués des causes de ralentissement non mesurées. Statut **en cours** ; compte rendu et décision à consigner avant clôture.

- **43-Drafts-R2a — contrôle fini CPU préenregistré avant calcul** : la lecture du vrai `fused_add_rmsnorm.cuh` du guide `3c560089` distingue la variance calculée sur la somme FP32 du résidu, et celle calculée après arrondi BF16 dans le prototype. Construire au plus 32 motifs déterministes de 16 entrées BF16, répétés jusqu’à H=2560, poids unitaires et epsilon1e-6 ; comparer les deux formules avec le convertisseur BF16 déjà testé. Vérifier forme, nombre, finitude et sauvegarder le premier contre-exemple avec ses bits. Aucun poids de modèle, MLX/GPU, benchmark ni changement exécutable. Ce contrôle illustre un écart d’arrondi sur un domaine fini ; il ne prouve ni le kernel, ni une divergence de propositions, ni un effet sur l’acceptation. Statut **en cours**, pas de gain attendu de ce contrôle.

- **43-Drafts-R2a terminé — écart d’arrondi confirmé sur contrôle fini CPU** : premier motif du seed20261020, 2560 valeurs finies de chaque côté, 320 valeurs BF16 différentes. Variances locale2.4300642013549805 et guide2.4255690574645996. Entrées/résultats en bits, dimensions et identité du convertisseur conservés dans `opt-43-mtp-route-head/drafts-speed/residual-norm-counterexample.json` ; kernel primaire SHA `31f906f1`. Aucun poids ni GPU exécuté, aucun gain ou effet d’acceptation mesuré ; ce n’est pas une vérification source du kernel. Décision : la fidélité numérique du backbone reste à qualifier sur la chaîne complète avant de juger la qualité du draft.

- **43-Drafts-R et R2 terminés — recherche seule, optimisations non implantées** : [rapport](../../../docs/performance/flash-dflash/flash-next-drafts-paper-audit-2026-10-20.md). Écarts confirmés dans le code : arrondi du résidu avant RMSNorm différent du kernel du guide ; oracle backbone/sélecteur séparés sans comparaison des propositions réelles ; DSpark testé en thinking/xhigh malgré son entraînement/évaluation non-thinking ; confiances ignorées sans calibration ni profil SPS ; allers-retours CPU dans les deux sélecteurs ; vérification target scalaire hors MoE. L’effet individuel de ces écarts sur l’acceptation ou le débit est **non mesuré**. Captures, masques, RoPE, largeur adaptée, offset DSpark et coefficient DFlash2 corrects dans les contrôles existants ; l’hypothèse de quatre fences CPU de routage est rejetée par la lecture du graphe déjà groupé. Le premier prototype statique était une étape d’intégration prévue dans l’audit, pas une évaluation complète du scheduler DSpark.

  Lecture de la révision guide `3c560089` complétée : dflash.py SHA `b7b54136`, layernorm.py `ba362ab1`, vrai kernel fusionné `31f906f1`, textes seulement, aucun code amont exécuté. `drafts-speed/guide-research.json` en conserve URLs/tailles/SHA ; le premier chemin supposé du kernel renvoyait404, corrigé vers `kernels/jit/csrc`. Première extraction des profils avec un champ non imbriqué échouée (`KeyError: verification_seconds`) sans rapport de succès écrit ; extraction corrigée depuis `profile.verify_and_cache_seconds` et sauvegardée dans `drafts-speed/audit-derived-costs.json`.

  Sur les deux mesures existantes MAIN1/MAIN2 : vérification avec entretien KV =93,3 % DF2 /92,0 % DSpark. À vérification et acceptation inchangées, supprimer idéalement tout le draft donnerait8,56/6,29 tok/s seulement ; ce sont des bornes arithmétiques, **pas des benchmarks**. Atteindre15 avec l’acceptation actuelle demanderait environ47/61 % de temps total en moins. Ordre proposé : oracle couplé/arrondis, courbe B2/B3/B4 et survie sur modes appariés, vérification/I/O de décodage, calibration/choix de préfixe puis sélecteurs sur GPU. Aucune extrapolation de gain, aucun essai7 lancé. Le source draft garde SHA `f8c9bbaf`, aucun changement exécutable pendant cette revue, pas d’inférence active ni nouveau gain à publier ; V reste **interrompu 9/16**, non validé globalement.
