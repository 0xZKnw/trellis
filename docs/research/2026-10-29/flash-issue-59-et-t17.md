# Flash · issue 59 et T17 — 2026-10-29

[Journal du mois](../2026-10.md) · [Recherches](../README.md)

### ISSUE59-READ — recherche seule préenregistrée, 29 octobre

AprèsclôturePOOL04, ouvririssue59etcommentaires dans0xZKnw/mlxl3, enregistrercontenu/date/URL, comparerlesmécanismesproposésaucodeetantécédentsopti pertinents. LectureviaGitHubconnecté, sourcesexternestraitéescommeélémentsàévaluer. Aucunprototype/bench/poidspush/commentaireexterneautoriséparlaseulelecture ; la consigneglobaleimplémenter/testerlesidéess’appliqueensuiteavecpréenregistrementpropreetqualitéavantvitesse. Sous-agentspourcomparaisonsindépendantes ; aucunretouràuneexpérienceidentiquesansraisonnouvelleexplicite.

**ISSUE59-READ tri source actuel, 29 octobre.** Issue59snapshot37349caractères,maj2026-10-29T17:57:09Z/0commentaire,MLXL3publiéf3f2…vsarbrelocal7978modifié/CLIa60. Turboépinglé345bee9e35920ee77292055d873fca891146529c, KERNELS/RESULTS/LICENSE/NOTICE archivés. Recherche3sous-agents : T01vrailaunchpréparé distinctfactory19 maiscacheconfigseuln’éliminepassourcegen/hash ; HostGpuupstreamrequiertgestionvariants/pipelinelifetime, neprometpasrécupérer12,142ms. T02K2commun8codewordsrépète54Qdéjàmesuré ; denseK4resteàvérifierISA/CSE, pasprioritaire. T03largementPOSTPROFILE05-Cnégatif déjàaudité ; T04SwiGLUdéjàmx::compile, fusiondown-inputpossiblemaisarrondisattention. T05nouveauconsommateurpondérépluspetitquefin7, distinct80HcopieF16préparéeetancienconsommateur /43 (#58/42concerneGDNdanssnapshot, nepasconfondre). T06sharedK4vsroutéK2ettableSigmoidamontnonprésuméeidentique. VraispréfillT14/15nécessitentnouvelleintégrationdistincteP01Brejeté ; pasdeportbackendE01numériqueapproximatifautorisé. Rapportssourcés sousissue59-20261029, aucunbenchnouveauàcetteétape.

### ISSUE59-T05-WEIGHTED-01 — préenregistrement avant code, consommateur Hot/Cold pondéré exact

Autorisationglobaleimplémenter/testerlesidéessansrégressiondecodeetdernier«continue»maintenues. Hypothèse : remplacerla concaténationHot/Cold,restaurationtake,castversx.dtype etpondérationparunseulkernelconsommateur, sansmodifierlecalculEXL3,nileHadamard,nilerouteur,nileslectures,nilaSwiGLU. **Petitpérimètremixeduniquement** : lorsqu’unHotoutputphysiqueetunColdoutputnonvideexistent ; cheminstoutHotetsansHotinchangéscommecontrôles. CasHotmasquélogique0maisbufferHotphysiqueexistant = mixed physique, mappingd’origineconservé. Pasd’ajoutdelancementHot,readback,fence,cacheexpertouallocrésident.

BaselineA=CLIa60/libtestfinalretiré(pasSIMD/pool),cache3Gio53/4readers/overlapHotWideUnique1/lookahead0/allocator64/40ops40MB,MLX0.32.2/M5/24Gio/Qwen3.8EXL3checkpoint65c89531. PrototypeCflagMLXL3_SSD_WEIGHTED_EPILOGUE=0|1,défaut0,activéseulementSsdMoeFlashadmis. GuardsavantGPU : inputsFloat16stridesmatérialisésparcontratMLXstock,shapes2Dlargeurcommune,Hot/Coldphysiques1..80routes,order1..80tousindex<nh+nc,weightsmêmecompteetF16/F32,xdtypeF16/F32,arithmétiquecheckedindices/grilles. Conservernhphysique(earlyHotrows*10),paslenhitscompacte. Duplicatsexpertsrestentoccurrencesdistinctes ; sélectionnerunbufferavantlecture,pasadditionmasquezéro/signedezéro/NaN. Contrat :v=cast<Tx>(sourceF16),p=cast<Tp>(v)*cast<Tp>(weight),Tp=promotionMLX(Tx,Tw),F16×F16→F16/autres→F32. **sum(1,false)MLXetsharedaddstrictementinchangés**, ordrecanonique(token,rangTop10). Garderlast/earlyHot/erreursownership.

Avantvitesse : géométrieCPUréelle/Kanisymboliquesusize/u32sansassumptionsartificielles,coversvalides/invalides ; tentativeMSLsourceCBMC(logunsupportedconservé),format/ClippystrictCPU+mlxchat/buildsvraivariant/suitesetCI. OracleGPUindépendantconcat/take/astype/mulstock +litérauxdistincts,1024partitionsHot/Cold10routes,FP16/FP32weights etTx,largeursfrontière/padding/strides,mapsinvalidesatomiques,duplication/réordonnancement/Hotpoisonmasqué,frontièresR1..80etformesproductionH2560/rows1..8. Mutationmapping/pondérationdétectée puisrestaurée. Compternonvides/finitude etbitsexactsavanttoutmicrochrono. Qualitémodèleindépendante5positions248320logits/GDN/composants,MoEHot/Cold/overlap/échec,paires/MTP/DFlash36préfixes etvraibridge17MAIN/HOLDgoldenexterne.

Vérifierensuiteparcapturetestlesnœuds/dispatchsréellementretirés(cast/mulpeuventfusionner,aucuncompteGPUinventédepuisgraphelazy). Siqualitépasséeetconsommateuratteint,lancerreleaseAR128ACCA×MAIN/HOLD,8processus,1chauffe+3mesures=24mesures+8chauffes,envstrictementégalhorsflag,oraclesexternescomplets,processusjoints. Secteur/quiet/0nouveauSwapout/ancrecumulée/Swapin<=256Mio/RSS10Gio/footprint12Go,1modèleGPUetaucuncompiler/proveurconcurrent. SiARutile,qualifierMTP/DFperformanceavantpromotion. SiC déçoit,auditchemin/formes/dtypes/copies/fallback/plan/sourceetcoûtdispatchAVANTrejet,rechercherdéfautconcret,pasretirerautomatiquement. Aucuneappinstallée/push/merge/release. Sources/binairesidentitésfigéesaprèsimplémentationavantGPU ; journauxmêmeéchecsconservés.

**T05 première revue avant build/GPU.** GéométrieCPUetkernel/integrationmixedécritsparsous-agent, oracles4096partitionsenpréparationettestcapturephysiqueMetalCapture séparé. AucunGPU/compile/proveurexécuté. Revueindépendante découvreunvraicasfrontière : MLXgénèreuneentréeparréférencepourweightsrank0, incompatibleavecweights[row]. Décisionminimalepourproto : refuserexplicitementrank0AVANTorderupload/requêtekernel, conserverweightsrank>=1mêmecompteR (productionrank2inchangée), couvrirR1rank1/rank2positifs+scalairenégatif. Pasdereshapesupplémentaireproduction. ContratCPUactualgeometryguardes1..80,grillei32,adressesu32 ; 2harnessesKani symboliquespréparés(scalaraddresset81indices/longueur0..81),noassumes,unwind3/82. SommeMLXgardée, flag0conservepositionconstructionconcatStock ; compteurtestmesuredesrequêtesdegraphe, jamaisdispatchGPU.

Pourcompterlesdispatchsréels,T05réutiliseraMetalCaptureexistant : entréesdéjàévaluées/chauffe,séparémentungraphelegacyetl’unfusionnéen.gputrace,eval/finish,paritéhorscapture. LesanciennestracesTimeProfiler+GPUavaient0encodeur détaillé,etleursintervallesgrossiersnesuffisentpas. InspectionXcodecommandescompute/blitattendue ; aucuneconversionrequêtes→dispatchssanspreuvephysique. Cettecaptureestundiagnostichorschrono. PasdenouveausetupXcode/autorisationaujourdhui, seulementAPIetoutilsdéjàqualifiés.

- 45-Q/R processus t05-fmt : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-check-plan-result.json.

- 45-Q/R processus t05-check-cpu : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-check-plan-result.json.

- 45-Q/R processus t05-check-mlx : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-check-plan-result.json.

**T05 implémentation initiale prête, vérificationCPU démarrée.** Sourcesnouvellesweighted_epilogue.rs/MSL, câblageSsdMoe/lib ettestintegrationréel ; flagdéfaut0/mixedseul,Poidsrank0refusés,nouveaukernelnefaitaucunesomme. 4oraclesGPUignorésexplicitespréparés :4096partitions+1288formes/strides/frontières+16litéraux=5400caspositifs,39refus ; intégrationréellecounter1+physHot10/Cold5+oracle puisallHot/allColdstock,ettestcaptureMetal2graphes. **Nonexécutés** àcetteentrée. Revueindépendantecibléedesimplémentations/oracles enparallèleCPU seulement, pasmodèleGPU. TentativeCBMC6.11surle vrai fichierMSL échoueavanttouteobligation : Failedtofigureouttypeoffile(.metal),logt05-msl-cbmc.log ; NONVÉRIFIÉ,aucunetraductionC++substitutiveprétendue. Plan t05-check-plan.json format+checkCPU+checkmlxalltargetsavantKani/build/tests.

- 45-Q/R processus t05-kani-address : **failed_or_interrupted**, joint=True ; docs/measurements/issue59-20261029/t05-proof-plan-result.json.

**T05 contrôles initiauxCPU passés, premièrepreuve interrompue.** fmt0,46s/checkCPU3,95s/checkMLXalltargets7,70s passent ; logsfuturavertissementdépendanceblock0.1.6préexistant, pasuneerreurduchangement. KaniadresseCaDiCaL expire90s(64930variables/301343clauses dansdernierétat),groupejoint/0contre-exemple/nonvérifié ; les2commandessuivantesduplan80lignes/FFIn’ontPASdémarré. Rapport/logt05-proof-plan-result.json conservé.

RéparationduHARNAIS seuleavantnouvelletentative : mêmesentréesusize/u32/6covers/propriétés, aucunassume/stub ; arithmétiqueoracledansbranchevalidepasseu128→u64aprèsassertionsconversionssanspertehot/cold/row/height→u8,width/column→u32.Lesbornesprouvées≤160×(2^31−1)<2^39justifientl’équivalence,pasréductiondedomaine. Productiongeometry/API/MSLinchangées. NouvelleexécutionKissatbundlé(180s)pouradresse,puis80lignes(180s),FFIréel(90s/ICEprécédentàinspecter) ; modèles/proveurs/compileursneconcurrencerontpaslesGPU.

Revueindépendanteavantphysique : aucunautredéfautconcretaprèsguardrank0 ; confirmerHotpendantI/O,cohortes6+2/4+4etévictionfuture/récupérationavecflag1. LacunenumériquecorrigéedansoraclesavantGPU :64casfrontièresfiniesF16subnorm/maxsubnorm/minnormal/maxfinite±0,voisinsdetiesetpetitspoidsF32,pour4Tx/Tw. **5464caspositifs+39refuspréparés**,pasencoreexécutés ; oracleGPUstockprimairesurlessubnormaux/FTZ,littérauxCPUindépendantsnormauxconservés. Aucunbenchmarkvitessecandidatencorelancé.

- 45-Q/R processus t05-kani-address-v2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-proof-v2-plan-result.json.

- 45-Q/R processus t05-kani-eighty-v2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-proof-v2-plan-result.json.

**T05 Kaniadresse v2 réussit.** MêmeAPI/inputsdomainetassertions, oraclearithmétiqueconversionssansperte/u64 +solveurKissat :1harness/0échec sur169obligations(1inatteignable),6/6coversatteintes,124,80ssuperviseur. Ancien90stimeoutCaDiCaLconservé, pasdecontre-exemple. Prouvecontratgéométrie/adressesCPUdansdomaineannoncé,paslecodeMetal/concurrence. Harnais80lignesencours,FFIréelpasencoreexécuté ; aucunGPUmodèleactif. PlansGPUprêtsmaisnonlancésdansprepared-t05-gpu(19testsphysiquessélectionnés/4bridge17/8speed128), inventorieretfigersources/binairesd’abord.

- 45-Q/R processus t05-kani-mlx-v2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-proof-v2-plan-result.json.

**T05 preuvesCPU terminées avant builds/GPU.** Géométrieadresses169obligations0échec1inatteignable/6covers124,80s ; géométrie81indices,longueur0..81/unwind82 :172obligations0échec1inatteignable/4covers99,56s,Kissat. Entréessymboliquescomplètesannoncéesetassertionsd’unwindconservées,aucunassume ; propriéténeprouvepasMSL. VraiappelMLXKani testliteral tenté5,74s : ICEintrinsics.rs243/exit1avantobligations,NONVÉRIFIÉ ; diagnosticconservé(t05-kani-mlx-v2.log), pas«preuveGPU». Les2harnessesfixentdésormaisKissatparattribut(effectifidentiqueauCLIvalidé),CIpinned0.68exposebinbundléavantpreuvesPR/main, pasdesolveurmanquantoucheckdésactivé. Le timeoutv1resteconservé.

ÉtapesCPU suivantespréenregistrées : construireunmutant de la véritable sourceMSL(supprimeruniquementlapondération,adressesinchangées),figerlibtest/source/SHA;restaurerexactshaderbonpuisbuilds/suites/lintsfinauxetfigerCLI/libtestbons. AucuneactivitéGPUpendantcesbuilds. EnsuitebonnepreuveGPUlittéraleavantmutantattendu101puisqualitéscomplètesbonbinaire. Le mutantdoitéchouerparoraclepondéré(casdistintnonunitweights),pasparcrashoucompilation ; ancienéchecn’effacepasbonneparité. CettepréparationévitecompilerpendantlacampagneGPUetnecréeaucunhookmutationpermanentdansruntime. Pasvitesseavantqualité/capturedispatch/bridgepréenregistrés.

- 45-Q/R processus t05-build-mutant-libtest : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-mutant-cpu-plan-result.json.

**T05 mutant figé AVANTGPU etshaderbonrestauré.** Libtestmutantddffe4a3… construit65,86s/joint,sourceMSLseulepondérationomise/adressagesinchangés,identitét05-mutant-identity.json/sourcet05-mutant-omitted-weight.metal. Shaderbonad4e5857… restauréexactementparfinallyetvérifiébytes. PasdeGPUrunnégatifencore. Plan t05-good-cpu-plan.json lancefmt/ClippyCPU+MLX/suitesCPU+MLX/buildCLI/inventairelibtestbons, séquentiels ; nepasutilisertarget/release/deps courantencoremutantpourGPUavantfigementbonbin.

- 45-Q/R processus t05-good-fmt : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-good-cpu-plan-result.json.

- 45-Q/R processus t05-clippy-cpu : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-good-cpu-plan-result.json.

- 45-Q/R processus t05-clippy-mlx : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-good-cpu-plan-result.json.

- 45-Q/R processus t05-cpu-suite : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-good-cpu-plan-result.json.

- 45-Q/R processus t05-build-good-cli : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-good-cpu-plan-result.json.

- 45-Q/R processus t05-mlx-suite : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-good-cpu-plan-result.json.

- 45-Q/R processus t05-good-libtest-inventory : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-good-cpu-plan-result.json.

**T05 prévol initial interrompu AVANTGPU.** Préparationmicro minavailable8,5Go échoueà8 327 462 912B(−172 537 088B) AVANTécritureancre ; lanceur suivant refuséparancreabsente,logt05-micro-v1-runner.logconservé. AucunPID/testGPU/mesure,liste/identitépréparéesseulement. Ne pasdégraderlesguardesswap/correction.

**Correction prospective d’admission par périmètre, avanttoutGPU T05.** Le seuil8,5Go vientduchargementFlashcomplet(~7Gofootprint), maisles5oracles+mutant nechargentaucuncheckpoint : matricesHot/Cold≤80×2560F16,sorties≤80×2560F32,fixtures/scratchbornés etprocessusindépendants. Pour cesmicros etla capture2graphes SEULEMENT, seuilheadroom2Go (gardeRSS10Gio/footprint12Go/0nouveauSwapout/Swapin256Mio/secteur/quietinchangée). Ce changementneconcerneaucunchrono ni testdumodèlecomplet,qui garde8,5Go. Préparerplanmicrodistinctt05-micro-light-v1-plan.json etidentitéétendue ; anciennesadmissionsetlogsconservés. UserprévenuetinvitéeàlibérerRAMpourphasefullmodel ; progressersanscelapourlesmicrosnondépendants. PremièreancreT05-w1àcréermaintenant(aucuneanciennet05ancreexistante,nouvellecampagneparrapportPOOL04clos).

**Première ancreT05-w1 créée** : disponible8897003520B,Swapouts140864897024B,Swapins53725347840B ; modèlecompletnonlancé.6microprocessusbons/mutantspréenregistrésviaidentity-v1-micro-light, sources/binairesbonsfigés etshaderad4e5857inchangé.

**T05 lanceur refuse métadonnées AVANTtouttestGPU.** Les plans préparés contiennent le texte strict «1 passed;0 failed;0 ignored» mais le wrapper historique exige AUSSI le membre exact«1 passed;0 failed» dansrequired_text. Contrôleinitialéchoueavantcréationrapport/PID ; logt05-micro-light-v1-runner.logconservé, aucuneparité/performanceévaluée. CorrigerlesplansparcopiesnormaliséesenAJOUTANTlepréfixeexigé,toutengardantlesélections --exact/--ignored/1threadetassertioncomplète0ignoré. Aucunassouplissementdelavalidation,aucunefonctiondulanceurmodifiée. MêmeancreT05-w1déjàcrééeetswapcumulatif inchangé, sources/binairesgelésinchangés. Anciennesmatricesconservéesetidentitéétenduepourlescopiesnormalisées.

- 45-Q/R processus t05-positive-literal-v1-light : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-micro-light-v1-plan-result.json.

- 45-Q/R processus t05-negative-omitted-weight-v1-light : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-micro-light-v1-plan-result.json.

- 45-Q/R processus t05-micro-invalid-light : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-micro-light-v1-plan-result.json.

- 45-Q/R processus t05-micro-partitions-light : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-micro-light-v1-plan-result.json.

- 45-Q/R processus t05-micro-shapes-light : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-micro-light-v1-plan-result.json.

- 45-Q/R processus t05-micro-finite-boundaries-light : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-micro-light-v1-plan-result.json.

**T05 premièrequalitéGPU réussie.** 5testspositifs physiquesexactschacun1passé0échec0ignoré :16littéraux/4096partitions/1288formesR1..80etH2560/64frontièresFP16&FP32=**5464casbyteexacts**,39refusavantrequêtekernel(readbacks0/aliasesinchangés). Le6eprocessusmutantddffe… sort101avec«weightedresultdiffersfromCPUorstockMLXoracle»et1testéchouéattendu,pascrash/JIT ; contrôlenégatif crédible,bonneversiontestéeavantetaprèsdansmêmematrice. Tousprocessusjoints/0Swapout,preuves t05-micro-inspection-v1.json +t05-normalizedlogs/result. AucunepreuveGPUformelle ni gain dedébitdéduit. MêmeancreT05-w1, sources/libtestbons9ea659inchangés ; passeraux8testsMoEréelsquiqualifientmixed/allHot/allCold/pending/cohortes/erreuravantmodèlecomplet etcapture.

- 45-Q/R processus t05-ssd-mixed-integration : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-ssd-quality-plan-result.json.

- 45-Q/R processus t05-ssd-pending-hot : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-ssd-quality-plan-result.json.

- 45-Q/R processus t05-ssd-early-hot-failure : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-ssd-quality-plan-result.json.

- 45-Q/R processus t05-ssd-wide-hot : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-ssd-quality-plan-result.json.

- 45-Q/R processus t05-ssd-unique-cohorts : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-ssd-quality-plan-result.json.

- 45-Q/R processus t05-ssd-pending-slot-ownership : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-ssd-quality-plan-result.json.

- 45-Q/R processus t05-ssd-hot-failure : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-ssd-quality-plan-result.json.

- 45-Q/R processus t05-ssd-two-route-controls : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-ssd-quality-plan-result.json.

**T05 qualitéMoE/SSD8sur8physiques réussie.** Sélectionsexactes1passé0échec0ignoré,tousjoints/0SwapoutT05-w1. Nouvelintegrationprouveflag1etrequêtefusionréelleavecHotphysique10/Cold5/order10,5hits5miss,oracleindépendantcomplet/fini ; toutHotetCold sansHotrestentstockcounterinchangé. TestsHotpendingpendantI/O,échecs/récupération,pendingownership,widehotetcohortes6+2/4+4/évictionfuturepassent,ainsiquecontrôles2routes(cachespetits/Hot/Cold/fail). Preuves t05-ssd-quality-inspection.json etlogs/planresult. Passeraux5qualitésmodèle indépendantes(logits/états/composants/paires/MTP/DF36préfixes)avecminavailable8,5Goinchangé etancreT05-w1 ; aucunchrono encore.

- 45-Q/R processus t05-model-oracle : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-model-quality-plan-result.json.

- 45-Q/R processus t05-model-components : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-model-quality-plan-result.json.

- 45-Q/R processus t05-model-pairs : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-model-quality-plan-result.json.

- 45-Q/R processus t05-model-mtp : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-model-quality-plan-result.json.

- 45-Q/R processus t05-model-dflash : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-model-quality-plan-result.json.


**T05 qualité modèle 5/5 inspectée ; priorité publication demandée.** Les sélections physiques oracle indépendant/logits/états, composants, paires, MTP et DFlash2 (36 préfixes) passent chacune avec 1 passé/0 échec/0 ignoré ; processus joints et zéro nouveau Swapout sur T05-w1. Preuves `docs/measurements/issue59-20261029/t05-model-quality-inspection.json` et plan-result normalisé. Aucun chrono T05 ni capture de dispatch encore lancé. À la demande explicite de l’utilisateur, pause des lancements GPU le temps de publier une issue de synthèse exhaustive du profilage antérieur ; deux sous-agents recoupent les rapports existants en lecture seule. Aucun nouvel essai de profilage, compilation ou modèle lancé pour cette publication. Sources/binaires/identité T05 restent figés, ancre cumulée conservée ; reprise prévue capture/bridge/vitesse après publication.


**Publication du profilage demandée — terminée.** Issue https://github.com/0xZKnw/mlxl3/issues/60 créée puis relue via API : corps identique au brouillon, 30177 caractères, SHA256 f507ef9b40fc4b6a9249d5641073ee109b360304c69a768b813d965e8e83c077. Publication issue seule, aucune nouvelle mesure pour la rédaction, aucun push/artifact brut/app/release. Neuf datasets, CLI AR/MTP/DF, attribution CPU/GPU12ms vs22ms, calibration, lectures logiques vs physique non mesuré, plafonds et essais négatifs ultérieurs couverts. Relecture de trois sous-agents, corrections acceptation MTP stable et portée logits/états finaux incluses. Preuve docs/measurements/profile-publication-20261029/publication.json. T05 reste en cours, qualité passée, capture/bridge/vitesse encore non exécutées ; reprise des plans figés avec ancre T05-w1 conservée.

- 45-Q/R processus t05-dispatch-capture : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-capture-plan-result.json.


**T05 captures Metal acquises, comptage encore en cours.** Test physique exact1passé0échec0ignoré/25 600valeurs F32 soit102 400octets byteexacts, sorties finies, captures legacy/fused nonvides,0SwapoutT05-w1,tousjoints0,723s. Libtest9ea659inchangé. Preuve t05-capture-inspection.json, captures prepared-t05-gpu/t05-capture/*.gputrace. Xcode ouvert uniquement pour lire/rejouer ces petites captures synthétiques (aucun checkpoint, pas de compilation projet, admission légère2Go et mêmes gardes cumulatives). Le replay de ces commandes sert au diagnostic de dispatch, jamais au débit release. Les shaders peuvent être recompilés par le débogueur pendant ce diagnostic ; aucun test modèle/chrono concurrent. Ne pas compter les requêtes lazy comme dispatchs.


**T05 capture v1 : capteur non qualifié, défaut concret audité.** Xcode inspecte legacy ET fused : chacun1commandbuffer/0computeencoder/0dispatch dans la capture, seules création/commit/wait et quelquesressources sont visibles. Ce n’est PAS zéro travail réel : Apple ne capture que les commandbuffers créés APRÈS start, alors que MLXv0.32.2 commit() crée immédiatement le buffer suivant et synchronize AVANT start le laisse préexistant. Sources primaires Apple + device.cpp blob2f25f894… / metal.cpp e95b6f0… recoupées par sous-agent. Inspection t05-capture-v1-xcode-inspection.json ; captures conservées, aucun résultat de dispatch ni vitesse validé. Replays stoppés, secteur et Swapouts8597711pages inchangé ; pas de modèle/chrono pendantXcode.

**T05-CAPTURE-02 préenregistrement avant correction TEST seulement.** Ajouter synchronize immédiatement APRÈS chacun des deux MetalCapture::start pour commettre le buffer préexistant et créer pendantcapture celui du graphe, puis construire/eval/finish identiques. Mathématiques/kernel/runtime/CLI inchangés ; conserver parité complète25600valeurs et présence kernels REELLEMENT visibles dans Xcode, pas seulement fichier nonvide. Archiver capture_tests.rs v1, fmt/ClippyMLX/buildlibtest séquentiels sansGPU ; vérifier CLI et sourcesproduction byteidentiques. Nouvelles identité/plan/répertoire capturesv2 uniquement ; réexécuter seulement capture affectée sur mêmeancreT05-w1 gardesswap/RAM2Go/quiet/secteur. Les autres18qualitésGPU restent acquises surproductionidentique, nepaslesrépéter. Aucunbenchmark release avantcapteurqualifié ourévisionexplicite. TentativeKaniMLX précédente ICEavantobligations reste applicableàcetteAPI ; nouveaux appels de synchronisationMLX/Metal nonprouvésformellement.

- 45-Q/R processus t05-capture-v2-good-fmt : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-capture-v2-cpu-plan-result.json.

- 45-Q/R processus t05-capture-v2-clippy-mlx : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-capture-v2-cpu-plan-result.json.

- 45-Q/R processus t05-capture-v2-build-good-cli : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-capture-v2-cpu-plan-result.json.

- 45-Q/R processus t05-capture-v2-mlx-suite : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-capture-v2-cpu-plan-result.json.

- 45-Q/R processus t05-capture-v2-good-libtest-inventory : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-capture-v2-cpu-plan-result.json.


**T05-CAPTURE-02 CPU passé et identité v2 figée.** fmt/Clippy strict MLX/buildCLI/suiteMLX290passés0échec177ignorés agrégés sur4cibles+doctests/inventaire passent,tousjoints. Extractioninitiale cherchaitàtort290suruneseuleligne,refusavantidentité ; lanceurGPUsuivantrefuséavantPIDparidentitéabsente, logconservé. AucunGPUv2lancéparcesrefus, compteursagrégésinspectés. Une seule source différente de113sourcesfigées : testcapture(+2syncaprèsstart/+commentaire), archivev1conservée. CLIreconstruit byteidentique2fb12d79… ; shaderetproductioninchangés. Nouveau libtestcapturev2 96a0cdfc5839075d5757b8dab78da2987b2b6d04d6a580512ecdb940113dd6bc sousbuild/issue59-20261029/t05-capture-v2/libtest, identitét05-identity-v2-capture.json. Capturesv1restentnonqualifiéespourdispatchs ; capturev2seuleàrelancer,pasles18qualitésdeproductioninchangées. Aucunecompilation/proveurencoreen coursavantGPU,mêmeancreT05-w1.

- 45-Q/R processus t05-dispatch-capture-v2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-capture-v2-plan-result.json.


**T05-CAPTURE-02 validé comme diagnostic de dispatch, pas vitesse.** Nouveau test exact1passé0échec0ignoré/sorties25600F32=102400octets completsfinisbyteexacts,0SwapoutT05-w1,tousjoints. Xcodev2montre legacy5dispatchsréels(2copiesF16/gather/castF16→F32/multiply) contre fused1(custom_kernel_mlxl3_flash_weighted_epilogue_v1…float_float), commandes9/15/23/29/37 vs13 ; chaquegraphe2commandbuffers/1computeencoder/0blit. Défectuositécapteurv1confirméeetcorrigée,testuniquement ; v1conservée. FormeR10/H2560/Hotphys10/Cold5/TxTwF32 ; pasd’extrapolationcomptageau modèlecomplet, pasdeTPS/GPUidlemesuréici. ConseilsXcodecréationtardivedefence/bufferconsignés,paschronoreplay. Preuve t05-capture-v2-xcode-inspection.json. Replaysarrêtés/Xcodequitté vérifiéavantvitesse, sourcesruntimeetCLI2fb12inchangés. AuditindépendantT05aucunnouveaudéfautconcret : conversions/promotion/mappingHotphysique,contiguïté,fallbacks,ownership/sync/formes/Turbofin7sommestockrelus ; coûtsfactory/générationsourceMLX/bindings/mallocencorepayés. Passerbridge17réel4processus puisreleaseACCA128préenregistré, mêmesidentitév2/ancrew1/gardes.

- 45-Q/R processus t05-17-MAIN-1-A : **failed_or_interrupted**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-bridge17-plan-result.json.


**T05 bridge17 admission interrompue avant PID.** PremierA MAINrefusépargardeheadroom : libre+fichiers=7702003712B,seuil8500000000B,manque797996288B. Aucuncheckpointchargé/aucunemesurebridgevitesse, processusabsentdoncjoint ; sourcesetCLIinchangés. Plan-result/log initialconservé,tousles3autresbridge et8chronosnonexécutés. L’ancreT05-w1restevalablezéroSwapout,noreset. DemanderlibérationRAMpourchargementcomplet ; capturelégèrev2qualifiée5→1dispatchresteacquise. StatutT05en cours,bloquépourmesuremodèleparadmissionRAM,paspourqualiténumérique.


**T05 bridge17 reprise r2 préenregistrée après réponse RAM.** Disponibilité8865038336B>=8500000000B,Swapouts140864897024B inchangéT05-w1,secteur. Première admission échouéeavantPIDconservée ; mêmes4configurationsA/C MAIN/HOLD17(1chauffe+1mesure), mêmesCLI/fusion/ancre/options, seulesnomslogs/plan-r2changés. Identitéétenduet05-identity-v3-bridge-r2.json, plan t05-normalized/t05-bridge17-r2-plan.json ; vitesse128resteaprèspassagebridge.

- 45-Q/R processus t05-17-MAIN-1-A-r2-headroom : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-bridge17-r2-plan-result.json.

- 45-Q/R processus t05-17-MAIN-2-C-r2-headroom : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-bridge17-r2-plan-result.json.

- 45-Q/R processus t05-17-HOLD-1-A-r2-headroom : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-bridge17-r2-plan-result.json.

- 45-Q/R processus t05-17-HOLD-2-C-r2-headroom : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-bridge17-r2-plan-result.json.


**T05 bridge réel17 r2 terminé4/4.** A/C MAIN/HOLD chacun1chauffe+1mesure17, reportsvalidated,reaped/reader_joinedtrue,SHA CLIa60/2fb12corrects, textes/hashpréfixegolden/comptes17/16 etfootprints<12Go. Superviseur4completed_expected_outcome/joints/0SwapoutcumulatifT05-w1. Durées24,27/25,89/22,11/21,52s ; pasdesgainsdédecode17. Admissionr1sansPIDresteconservée. Passeraucomparatifrelease128ACCA×2promptspréenregistré8processus/24mesures+8chauffes,goldenscomplets/3Gio,mêmesoptions/identitév3ancreT05-w1,aucuncompiler/proveur/Xcodeouautreinférence. Résultatsdemicros5→1nepréjugentpasdesTPS.

- 45-Q/R processus t05-128-MAIN-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-speed128-plan-result.json.

- 45-Q/R processus t05-128-MAIN-2-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-speed128-plan-result.json.

- 45-Q/R processus t05-128-MAIN-3-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-speed128-plan-result.json.

- 45-Q/R processus t05-128-MAIN-4-A : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-speed128-plan-result.json.

- 45-Q/R processus t05-128-HOLD-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-speed128-plan-result.json.

- 45-Q/R processus t05-128-HOLD-2-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-speed128-plan-result.json.

- 45-Q/R processus t05-128-HOLD-3-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-speed128-plan-result.json.

- 45-Q/R processus t05-128-HOLD-4-A : **completed_expected_outcome**, joint=True ; docs/measurements/issue59-20261029/t05-normalized/t05-speed128-plan-result.json.


**ISSUE59-T05-WEIGHTED-01 — phase close, gain global NON CONCLUANT ; prototype local conservé OFF.** ComparatifAR128terminé8/8processusjoints,24mesures+8chauffes,ordreACCA×MAIN/HOLD,chaqueréponsegolden128complet/127transitions/modeAR/binairesA a60etC2fb12/optionsvérifiés,0nouveauSwapoutcumulatifT05-w1/Swapin48218112B/picnatif7155652608B. Inspection indépendante `t05-speed128-inspection.json` contrôle123sources/6binaires etbruts. Débitagrégé tokens/somme durées MAIN10,144611→10,351204tok/s(+2,03648%),préfill9,955162→10,109127tok/s(+1,54658%),TTFT8,739832→8,606639s(−1,52397%). HOLD10,064316→9,991023tok/s(−0,72825%),préfill10,050932→9,702572tok/s(−3,46595%),TTFT8,158987→8,451867s(+3,58967%). RéférencesMAIN−0,716%/HOLD+2,241% entreprocessus ; CMAIN10,51336puis10,19398,C HOLD10,00945puis9,97267. Variance acceptée par utilisateur consignée ; elle n’est pas à elle seule motif de retrait. Signal MAIN positif, préfill/HOLD hétérogènes : aucuneactivationpardéfautni promesse15tok/s.

**Audit final de l’adaptation avant décision.** Chemin réellementexercé confirmépar18testsqualitéphysiques+bridge4/4/capture5→1dispatchs : Hotphysique/Cold F16,R1..80,H2560,Tx/TwF16F32,promotion/casts,mappingoccurrencesduplicats,early/pendingHot/échecs/cohortes/fallbacks,contiguïté etownershipconformes. Aucunecopie/sync/readbackajoutéeenproduction ; factories/sourceMLX/bindings/allocation/validationhôteencorepayés. Capturev1avaitunvraidéfautdecapteur, corrigé(+2syncTESTseulement),capteurv2prouve5dispatchsréels→1surlaformeannoncée,paritécomplète25600F32/102400B. Aucun autre défaut concret identifié après revue indépendante et relecture des résultats ; causalité exclusive CPU/GPU du delta release non mesurée. Contrôle chrono Cflag0 contre Cflag1 (mêmebinaire) reste NONMESURÉ : A/C compareanciennebaselineetnouveauCLI ; nepasprétendreavoirisolétoutlecoûtcodegen/structduflag.

Décision : **qualification numérique et capture validées**, **gain global non concluant**, **code local expérimental conservé avec MLXL3_SSD_WEIGHTED_EPILOGUE=0 par défaut**, sansretraitautomatique,sanspromotiondansapp/PR/release. LesperformancesMTP/DFlash2 restentnonexécutées ; leursqualitésnumériques36préfixes/oraclespassentmaisneprouventpasundébit. Aucunessaiencoreactif/PIDGPUàclôture ; ancres/refusadmission/capturesvides/timeouts/ICE/mutantattendu101conservés. CPU254passés8ignorés,MLX290passés177ignorés(fmt/Clippy/buildpassés,dernièreversiontestcapturev2),18qualitésphysiques5464cas+39refus+mutantnégatif,capturev2etbridge4/4. KaniCPUadresses169obligations6covers/unwind3 et80rangs172obligations4covers/unwind82 passent ; vraiMLXICE/MSLCBMCunsupported,tests/preuvesbornéesneprouventpasGPU/concurrence. CI locale contrôlée, pas de run distant d’arbre local non poussé. Rapport `docs/measurements/issue59-20261029/T05-results.md`. Issue de profilage demandée https://github.com/0xZKnw/mlxl3/issues/60 publiée/relue, distincte de ce candidat.


### ISSUE59-READ-02 — revue de la mise à jour demandée (préenregistrement, 29 octobre 2026)

État en cours, lecture seule. Nouvelle condition explicite : utilisateur signale avoir modifié l’issue59 après notre revue initiale et le comparatifT05 clos. Baseline documentaire `docs/measurements/issue59-20261029/issue59.json` (miseàjour17:57:09Z), résultatsT05/rapport et sourceslocales conservés. Protocole : fetchcorps+commentaires viaAPI, archiveruneversiondistincteetdiff exact, distinguerajouts/correctionsréelsdespistesdéjàessayées ; comparercoût/API/contratdesnouvellesprioritésauprofilageissue60etcodeactuel. Sous-agents lecture seule surpistesindépendantes. Aucunprototype/compile/proveur/GPU/bench/push/commentaireGitHubautoriséparcetterevuedocumentaire. Résultatàconsigneravechorodatage/hashdusnapshotetlimites.


**ISSUE59-READ-02 — terminé, revue documentaire seule.** Nouvelle issueupdated21:43:44Z (22:43Paris), 50807caractères, SHA2568cb16d55ad092ddc2c78c1ff8a60ca2349c786bbce9f7cc144e95521e776f1f8,0commentaire ; ancienneversion17:57préservée, snapshot/diff/revue sousdocs/measurements/issue59-20261029/update-v2/. TroisrevuesindépendantesrecoupentT17,T04/T01,T18aveclocalethistorique. Ordre retenu pourunfuturessai : T17minimal(norme/récurrence/H128stock)→T04frontièreSwiGLU-down→T01filtreborné, T18adistinctavantColdprogressifconditionnel. T17normedF32confirmé : castF32gratuit,4primitivesrestantespotentiellespascomptagedispatch ; sigmoidsymétriqueMLXexp(abs(z))àpréserver,amontTurbo7500027APIdécode<=16refusée,norme/tableactivationdtypeincompatibleFP32local. HENK09avaitdéjàtableVALEURSF32indexéeF16pourSiLU,différencesigmoidseul/normestockFlash,donnouveautépascelledudtypeLUT. T04SwiGLUdéjàcompilé, flagsSSDslot_major/masques/groupesàpréserver ; T01neporteaucunplafond12ms. T18astaticworkerloopréel,filedynamiquenonessayéepar14/14B ; T18bestnouvellepublication/leases,surchargeencodageàqualifier. ChiffresT18rapprochésdel’issuemaisNONrecalculésindépendammentici ; GPUactifinclutstalls,pasGPUutilearithmétiqueexclusif. Aucunprototype/GPU/CPUtest/build/proveur/mesure/postGitHub, 123sourcesT05figéesinchangées. GainsnouveauxNONMESURÉS ; recherche terminée,pasd’essaicachéen cours.


### ISSUE59-T17-GATE-01 — épilogue GDN exact minimal B1 et vrai B2 (préenregistrement 29 octobre 2026)

**En cours, avant toute modification/prototype/mesure.** Autorisation utilisateur explicite «fais déjà leT17». Périmètre : qwen4 Gdn::forward/forward_rows, conserver norm.forward parligne, zprojectioncastF16, récurrence/états/tape/conv/HC/PLE, projectionout/H128 et ses splits. NormedestdéjàF32, soncastF32no-opn’estpasun dispatchéconomisé. Remplacer uniquement zF16→F32/sigmoidF32/produitF32/castF16 parun kernelconsommateur, sortie[rows,6144]F16, normedF32parlignepassédirectementsansconcatF32ajoutée. ROWS1..8 (B1/B2/B4/B8 tests, B2naturelMTP/DF),48heads×128. Flag expérimentaldéfaut0 MLXL3_FLASH_GDN_EPILOGUE, T05explicitement0,pascombinaisond’optimisations. Branchestockconservéeexactement,mêmebinaireflag0/1pourcomparaisonprincipale afin d’éviterconfusioncodegenbaseline/candidatobservéeT05 ; ancienCLI2fb12d79…contrôlequalitéindépendant. État/sourcesavant sousdocs/measurements/issue59-t17-20261029/before.json etarchives.

**Différence historique/source :** HENK0O-QWEN27-09 fusionnaitnorme+SiLU avectableF32indexéeF16,microgainfaibleetmodèlenonqualifié ; Flash25/Rapidvisaienpréparation/récurrence. Ici sigmoidSEUL,z*sigmoid(z)interdit, normef32nativeinchangée, Flash48heads etvraiblocB2. Turbo7500027gdnOutPrep refusepubliquement<=16rows etnorme/tableF16/BF16 : inspirationfrontière,pasportverbatim. PremièrearithmétiqueàessayercelleMLXv0.32.2 : y=1/(1+exp(abs(zF32))), sigmoid=z<0?y:1-y, puisproduitF32etcastF16. Ne pasprendreuneformulemathéquivalentecommecontratbits. Siécartconcret, consigner/auditeroptions/JIT/intermédiairesavantrejet ; varianteLUTsigmoidF32nepourraitêtreadmisequ’aprèspréenregistrementséparéetbudget/lifetimeexplicites.

**Correctionavantvitesse :** guardsCPUshape/dtype/rank/rows/comptebornes,productionfn géométrieavecKani symbolique réel/cover/unwinds,pasassumeinjustifié ; tentativeMSLsourceCBMCdiagnosticunsupportedconservésioutilneparsepasMetal. OraclesGPUstockMLXindépendantsnonvides/finis/bitexacts surl’entréeout, gatesF16exhaustivesfinies63488patrons(signés±0/subnorm/min/max/ties/±infseloncontrat),normedF32variésdontfrontièresproduitsF16etpoison/strides/sourceimmutabilité, formesB1/B2/B4/B8 etrefusavantrequête. Literauxindépendants àz=0 etvaleursgatesexactes ; mutationMÉTALomettrelefacteurporte doitêtredétectée,puisrestaureretsélectionsaffectéesseulement. TestsintégrationGDNconfirmentflag/helpersatteints,états/logitsindépendants5positions248320,composants/paires/MTP/DFlash36préfixes/rollback/continuations. Bridge/CLIréel17MAIN/HOLDsurbranchesstock/fusionavecgoldenexternetexte/hash/counts,footprint/lecteursjoints.

**Compteravantchronométrer :** capturessynthétiques B1/B2 stock/fusion viaMetalCaptureAPIdéjàqualifiée,start→synchronize(pournouveaubuffer)→graphe/eval→finish,paritéhorscapture. VérifierXcodecommandes/pipelinescomputeetblits, pasnombrelazy. <1Gio totalnouveauxgputrace,8.5Goheadroommodèle/2Go seulementoraclescourts,cumulSwapout0/Swapin<=256Mio/RSS10Gio/footprint12Go,secteur/quiet/1modèleGPU,aucunecompilation/preuveconcurrente. AncreT17nouvelleaprèsCPUcarT05clos ; documenteradmissionavantGPU. Fmts/ClippyCPU+MLXalltargets/builds/suitesréelles etCI PR/main inspectéesavantgelbinaires/sources ; Kani/CBMC/CPUdéroulésséquentiels.

**Vitesse réelle conditionnéeparqualité/capture :** comparerSTRICTEMENTlemêmeCLIflag0/1,T05OFF,mêmecheckpointFlash2.05,drafta22a1744,cachetarget3Gio/53slots/4lecteurs/lookahead0/HotWideUnique/overlapactifs,alloc64Mio/limites40ops40MB,context4096,greedy,promptsMAIN87/HOLD82,128sorties127transitions. AR,MTPdepth1,DFlashB2mode1séparés ; petitpiloteACCAparmodeavec1chauffe+1mesureparpromptetparprocessus(2prompts),soit4processus/mode,8mesures+8chauffes/mode,ordreidentiquedesrequêtes. Stock0/fusion1/fusion1/stock0,aucunétatdeprefixeréutilisé. Oraclesexternescomplets etcompteursacceptation/blocs/mémoire/joinsavantdequalifierchaqueprocessus. Analyseagrégéetokens/sommedurées,prefill/TTFT/ranges/drift ; pasdepromesseissue60/12ms. Siunmodemontresignalutile,préenregistrerconfirmationélargieseulementsurlescontrôlesaffectésavantpromotion. TousmodesqualitésprioritairesB2,mêmeenARmodeste : pasd’extrapolationAR→MTP/DF. Varianceuseracceptéeconsignée,sansinventergainnimélangerdestestsincompatibles ; auditavanttoutretrait. Aucuneapp/push/merge/releaseautoriséeparcetessai.
