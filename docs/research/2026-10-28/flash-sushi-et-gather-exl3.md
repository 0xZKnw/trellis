# Flash · Sushi et gather EXL3 — 2026-10-28

[Journal du mois](../2026-10.md) · [Recherches](../README.md)

### POSTPROFILE-05 — Sushi : gather+produit des échelles EXL3 Cold et Hot — préenregistré

28 octobre2026. User choisit l'approche Sushi et demande de continuer. Hypothèse : supprimer les quatre primitives de gather par calculate_slots pour les petits groupes plats (1..10routes), en combinant l'indexation des banques d'échelles avec le produitFP16. Cold etHot couverts ; Hadamard MLX, QMV/splits/FMA, SwiGLU, réductiontop10, routage, LFU, deuxsoumissionsasync etfencesbank restentidentiques. Pasde nouveauflag public ; prototype enbinaireB séparé, baselineA immuablea60eb4ad/HEAD7978fcea/arbrelocalv1. Cache3Gio/53slots, alloc64Mio,4lecteurs, overlap/Hot/Wide/UNIQUE1, lookahead0, opérations/ressourcesMLX40/40.

Différence vsK1 rejeté : garderlesHadamardstock, enleverlesgathersquiétaientconservés, exercerCold autantqueHot ; aucunrerunK1. Nouveau moduleRust deprojectionbankée réutilisant expert_mapped_layout avecentrée déjàtransformée/sortieraw, nouveaukernel deproduitindexé (pasde réduction), helperCPU réel devalidationformes/bornes. Périmètreprojections1/2,largeurs640/2560,slots1..512,routes1..80pourhelper ; activationproduction seulementn<=10/groupementabsent, fallbackhistoriqueailleurs. Aucunebanque/temporairepersistantenplus, tensors intermédiaires degatherenmoins ; RAMprocessus àmesurer séparément.

Qualité avantvitesse : oracleGPU historique gather_scales+mul bitexact (valeursnormales/sousnormales/signées/zéros, layoutsstridés,répétitions,slotsabsents/invalides,formes/dtypes/bornesrefusés), comptages/finitude/nonvide ; mutation réelle du slotMSL doitêtre détectée puisrestauration. Kani symbolique surhelperCPU sansassume etavec covers, tentative vraieAPI MLX avecpointd'entrée explicite/ICE éventuelle ; aucunepreuveMetal inventée. Skillformal-proof/Rust etKaniRUST déjàchargés. Fmt/lintstrict/buildrelease/suitesCPU+mlx,chat, CI existante adaptéeaucontratCPU. PuisMoE Cold/Hot/Wide/unique/pending/erreurs etoverlapretardé, oracleindépendant5positions/248320logits etGDN/composants, vérificationpaires/MTP, bridgeavantpromotion. Aucunchronoavantqualité.

Siqualitépasse : CLIréelAR MAIN/HOLD128,1chauffe+3mesures/processus, ordreABBA avec2processus/bras, goldenexternetexte/hash/comptes128/127 etfootprint<12Go, mêmesoptions ; profilsCPU/GPUinstrumentés séparés. ConfirmationMTP/DF avantdéfautretenusigainAR ; nepasprésenterdurée12msinstrumentéecommerecouvrableentièrement. AucunboostdeSushitransposé. ExécutionGPUsansbuild/proveur/autreinférence, quiet/secteur/zéroSwapout ; nouvelancrew1 pourcettenouvellecampagneaprèsphaseCPUfermée, ancienséchecs03 inchangés. Rejet/retraitsi divergence,overlapcassé ouabsencedegain. Pasdepush/appinstall/release. Preuves dansdocs/measurements/post-sushi-20261028/ ; étatencoursavanttoutcode/mesure.

**POSTPROFILE-05 première implémentation / lint passé.** Nouveauxmodulelinear/banked_scales.rs etMSL indexé, helperCPUflash_banked_scale_count +test/frontières/harnesssymbolique ; callsiteSsdMoe n<=10 Cold/Hot, aucunefenceasyncchangée. Clippystrictmlx/chatall-targets passe4,75s (warningdépendanceblockpréexistant). AvantGPU : planCPUbornéfmt/helper/Kani150s/entréeMLXréelle120s/builds/suites. Le harnaisMLX expliciteévite lesfiltresvides03 ; échecICEattendu documentécommeNONVÉRIFIÉ, jamaiscommeparité. Protocole inchangé, aucunevitesse mesurée.

- 45-Q/R processus fmt : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/cpu-plan-result.json.

- 45-Q/R processus cpu-geometry : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/cpu-plan-result.json.

- 45-Q/R processus kani-geometry : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/cpu-plan-result.json.

- 45-Q/R processus kani-mlx : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/cpu-plan-result.json.

- 45-Q/R processus build-cli : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/cpu-plan-result.json.

- 45-Q/R processus build-tests : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/cpu-plan-result.json.

- 45-Q/R processus mlx-suite : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/cpu-plan-result.json.

- 45-Q/R processus cpu-suite : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/cpu-plan-result.json.

**POSTPROFILE-05 PAUSE EXPLICITE USER avant GPU, 28octobre.** User teste lui-même3.8 horsdomicile/surbatterie etdemande de nepascontinuer. AucunGPU05n'aétélancé ; aucunanchor.jsonnouveaucréé. DernierClippyboundaries terminéexit0/3,57s, aucunprocessuscompile/proveur/prototype identifié actifdansnotretravail. Ne pasarrêtersoninférence ni reprendrelesGPU avantsonsignalderetour/secteur. CPUgeometry/Kani146SUCCESS+6coverssansassume passent, vraieentréeKaniMLX ICE243/NONVÉRIFIÉ ; suites279passés168ignorésMLX et249passés6ignorésCPU ; buildstest frontièrescomplété. DeuxbornesGPUcap1/512 ajoutées avanttoutGPU :50casprévus+poison/5erreurs ; actualitétestsfigésdansidentity-v1.json (CLI67434011…,libtest21788afe…). CompilerMetalofflineretourne1 carcomposantMetalToolchainabsentmalgréXcode ; log proof/metal-compile.log, compilationruntimeMLXetnumériqueencorenonexécutées. Aucunboostvalidé, prototypeprésentseulementdanscode/binairelocaux, appinstalléeinchangée.

Reprise : garderlespreuvesCPU etbinairesfigés, vérifieridentités/sources etconditionsquiet/secteur/RAM, créerpremièreancrew1 de05 puis lancerquality-plan.json (premierscale50cas,overlap,puisoracles/erreurs/Wide/paires/MTP). MutationMSL puisrestaurationavantvitesse ; comparatifreleaseABBAetMTP/DF de promotion ensuite siqualité/gain. Pasderecompilation/rerunCPU inchangé nécessaire. Userdemande de lirelanouvelleissuemaintenant, implémentationissue seulementAPRÈSfinissailSushi àsonretour. RevueGitHublectureseule/autoriséeencours ; aucunemutationmoteur/benchmarkpendantpause.

**ISSUE58-READ lecture/tri terminé pendant pause05.** Dernièreissue58ouverte28oct10:05:07UTC,0commentaire ;50dossiers etleurscontre-conditions examinés, snapshot63ko/hashconservébuild/post-sushi-20261028/issue58.md+issue58-source.json. LectureseulelocaleconfirmeSIMD256/top8vslegacy512,appendDFlashpartoken,RESIDENT_GATESexistant etGCD4workersàrépartitionstatique. Intérêtprioritaireaprès05 : pool/admission/suffixes/ARC12–15/49 avecsimulationàcapacitéégale, top10SIMD10distinctF06, maintenancecacheDFlash24 etPLEcertain33 ; graphes01–06visentencodagemaisplusgroschantier, option45déjàprésenteàqualifieravec240Miofacturés. I/O16–20àfiltrerpartraîne/contiguïtés/métadonnées, paspar31msprésuméesNVMe. Ancien4,5msGDN23ne vautpasfenêtreidleactuelle, pasdegainadditionné. Aucunprototype/benchmark/recompilation/proveur/installation/commentaireGitHub ; usertest3.8laisséintact. POSTPROFILE05restePAUSÉexpliciteuser, GPUjamaislancé, prochaineétapesaprèsretoursecteur dansPAUSED.md ; issueàtraiteraprèsfindutestSushi. Sources/runtimeinchangésparcetterevue.

**POSTPROFILE-05 CPU-PREP autorisé, GPU toujours en pause.** Nouvelleinstructionuser : implémenter dèsmaintenantlepluspossibledeTESTSsansutiliserGPU, attendre sonsignalchezluipourleslancerphysiquement. Cetteautorisation lève l'attente pourpréparation/contrôlesCPUseulement ; elle n'autoriseaucuneinférenceGPU,benchmarkMetal, installationniinterruptiondesontest3.8. Préparerlesrégressionsdeprojectionbankéecomplète, wiringMoECold/Hot/fallback/erreurs,contrôlesdeplans/golden/provenanceetfixturesutilesauxpistes58 sansimplémenterleursoptimisationsmoteuravantfindeSushi. Compiler/checkCPUàunjob ettestsPython/CPUbornésseulement, aucunevalidationperformancesurbatterie. Lesnouveaxtestsphysiquesrestent#[ignore], leursplansne serontlancésqu'ausecteuraprèsaccorduser. PréservergelV1/50casetanciensrésultats ; versionnerlesnouvellessources/plans,nepasprétendrequ'unbinaireancieninclutlesnouveauxtests. Formal-proof/Rust/PythonetKaniRUSTréférenceschargées ; nouvellespreuvesCPU oudiagnosticsd'outilsàrapporteravecportée. L'ordreSushipuisimplémentationsissue58resteinchangé.

**POSTPROFILE-05 reprise autorisée GPU le28octobre.** User confirme retourdomicile etautoriseGPU/mesures. PréparationV2 terminée :96casprojectioncomplèteGU/Down/F16/F32/masks/strides/stable+16refus,9casMoECold/mixte/Hotavecassertionchemin4produitsparcohorte<=10etfallback>10. Testsphysiquesencorenonexécutés ; V1préservé. Cargo checkmlx/chat--tests6,79s etClippystrict4,66s passent ;151testsPython(superviseurs/profilage/golden)passent3,44s,dont7nouveauxrésultatssélectionnés/tronqués/ignorés/erreurs. Kani vraieprojectioncomplète tenté : mêmeICEintrinsics.rs243,exit1,NONVÉRIFIÉ, pasdepreuveMLX ; contratCPU146/6inchangé. PremièrecommandecargoabsentduPATHsort127,relancecheminabsolu réussie. CPUformat/lint Pythonpassent ; buildlibtestreleaseV2 encoursavantGPU. Aucuneancre05niGPU05jusqu’ici.

**POSTPROFILE05 V2 avant GPU.** LibtestreleaseV2 compilé68s ; kernel/moteurproductioninchangésdepuisV1,nouveaxtests#[ignore] ajoutés. 14contrôlesphysiquespréparésdont2microproduit/projectioncompletsavant12contrôlesMoE/modèle/états/erreurs. Gardereprise : secteur/quiet,deadline300s/RSS10Gio/CLIfootprint12Go,0nouveauSwapoutcumulédepuispremièreancre05,Swapins<=256Mio. EstimationadmissionhistoriquePagesfree+Filebacked>=8,5Go pourmodèle,>=512Mio pour2microbornés ; c’estuneheuristiquepasdeRAMlibregarantie. Le runnerarchivéréutiliselesuperviseurprocessus/moniteurhistorique,sanssamplerInstruments. 14caslimitesVMadditionnelspassent(total37testssuperviseurV2),CrossHairabsent(moduleintrouvable). AucunesoumissionGPUtantquebuildCLIen cours ; identitésfigéesetquietcontrôlésensuite.

- 45-Q/R processus quality-scale : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/micro-plan-v2-result.json.

- 45-Q/R processus quality-projection : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/micro-plan-v2-result.json.

**POSTPROFILE05 V2 premièrequalitéGPU passée.** Secteur/quietconfirmés,ancrePOSTPROFILE05-w1crééeaprèsphaseCPU ; CLIrebuildV2byteidentiqueV1SHA67434011…,libtestV2SHA0e24b725… . 2testsphysiquesexplicitessortis0/1passé0échecchacun/tousjoints,1,218set1,329s,zéroSwapout :50casproduit+poison/5refus puis96projectionscomplètesGU/DownF16/F32/masques/strides/stable+16refus,nonvides/finies/bitexactesfaceaugatherstock. Aucunbuild/proveurconcurrent. Planmicro-plan-v2.json,résultats/logsconservés. Aucunbenchmarkvitesseencore ; modèlecomplet/états/overlap/mutationencoreàvalider. UserconfirmeavoirlibéréRAM ; prévolmodèlepuis12contrôlesprévus.

- 45-Q/R processus quality-moe-wiring : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/model-quality-plan-v2-result.json.

- 45-Q/R processus quality-overlap : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/model-quality-plan-v2-result.json.

- 45-Q/R processus quality-oracle : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/model-quality-plan-v2-result.json.

- 45-Q/R processus quality-components : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/model-quality-plan-v2-result.json.

- 45-Q/R processus quality-early-error : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/model-quality-plan-v2-result.json.

- 45-Q/R processus quality-wide : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/model-quality-plan-v2-result.json.

- 45-Q/R processus quality-unique : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/model-quality-plan-v2-result.json.

- 45-Q/R processus quality-claims : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/model-quality-plan-v2-result.json.

- 45-Q/R processus quality-pairs : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/model-quality-plan-v2-result.json.

- 45-Q/R processus quality-hot-error : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/model-quality-plan-v2-result.json.

- 45-Q/R processus quality-verify : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/model-quality-plan-v2-result.json.

- 45-Q/R processus quality-mtp : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/model-quality-plan-v2-result.json.

**POSTPROFILE05 qualitéGPUV2 14/14 passée.** Les12contrôlesmodèle/MoEpassent,0échec/0ignorépourlessélectionsexactes,tousprocessusjoints,zéroSwapoutcumulédepuisw1. Nouveauwiring9cas :smallCold/mixte/Hot=[1,3,1],7calculswidefallback,exactoracle ; overlapdemandeSSDpendantHotlentpréservé ; oracleindépendant5positions/248320logits+étatsGDN/composantspassent ; erreurHot/reset,Wide/Unique/claims,2routes,verificationpairesetMTPexactspassent. Brutsmodel-quality-plan-v2-result.jsonetquality-*.log. Ceci ne prouvepasles128étatsdechaquetexteCLI. Avantvitesse : mutationMSLpréenregistréefaitlireuneautrecasevalide,compilelibtestmutantséparépuisexécuteuniquementtestproduitaveccode101/divergenceattendue ; restaurationsourceexacteetcontrôlebinaireV2figéensuite. AucunGPUpendantcompilationmutant,aucunmodèleconservé.

- 45-Q/R processus quality-wrong-slot-mutant : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/mutant-plan-result.json.

**POSTPROFILE05 contrôle négatif MSL détecté.** Mutantdeproductionchoisit(slots[row/projections]+1)%capacity,compiléreleaseàpart. L’uniquevraitestproduitéchouecommeattendu(code101,0passé1échec)surroutes1/projections1/width640/unmasked/contiguous :bankedproductdivergence. Superviseurjoint0nouveauSwapout ; mutant-plan-result.json+quality-wrong-slot-mutant.log+identity-mutant.json. C’estunéchecnumériqueattendu,pasuntestqualitépassé. SourceMSLoriginalerestauréedepuiscopieexacte ; rebuildlibtestoriginalavantcontrôlesaffectés puisvitesseABBApréparée8processusMAIN/HOLD,24générationsmesurées+8chauffes. CLIoriginalB67434011restefigéinchangé ; aucunvitesseencoremesurée.

- 45-Q/R processus quality-scale-restored : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/restored-micro-plan-result.json.

- 45-Q/R processus quality-projection-restored : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/restored-micro-plan-result.json.

**POSTPROFILE05 restauration vérifiée avant vitesse.** Rebuildlibtestoriginaltermineexit0 ; SHA0e24b725identiqueàV2avantmutation. Les2contrôlesaffectésproduit50cas/projection96casrepassent/0ignoré,tousjoints,zéroSwapout ; restored-micro-plan-result.json. SourcesetbinairesA/Bfigésdansidentity-speed.json. LancementpréenregistréABBA MAIN puisHOLD,2processusparbras/prompt,1chauffe+3mesures/parprocessus :24mesures+8chauffes,externeGoldenAR128fulltexte/hashàchaqueréponse,mémoirephysique<12Goetcache3Gio. Pasdecompilation/proveur/autreinférencependantmesures,ancrew1conservée.

- 45-Q/R processus AR-MAIN-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-v2-result.json.

- 45-Q/R processus AR-MAIN-2-B : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-v2-result.json.

- 45-Q/R processus AR-MAIN-3-B : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-v2-result.json.

- 45-Q/R processus AR-MAIN-4-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-v2-result.json.

**Consigne utilisateur28octobre — audit avant rejet.** AjoutéeàAGENTS.md§journal11 : avantretirerchaquecandidatdécevant,vérifieradaptation/cheminréel/formes/dtypes/fallbacks/copies/allocations/synchronisations/options/fidélitéamont ; corrigerundéfautconcretetpréenregistrerréessai avantconclure. PourPOSTPROFILE05,aucunretraitdécidéprematurément. Auditstatiqueencoursenparallèledelacampagnefigée(sansmodifierlesexécutables) : les9casMoE prouventl’activationCold/mixte/Hotetfallbackwide ; comparermaintenantlesgraphesconstruits/argumentsprétransformés/rawetcoûtsgénériquesdel’adaptation. MesureducoûtaffectéaprèsfinABBA,pasdeGPUconcurrent.

- 45-Q/R processus AR-HOLD-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-v2-result.json.

- 45-Q/R processus AR-HOLD-2-B : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-v2-result.json.

- 45-Q/R processus AR-HOLD-3-B : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-v2-result.json.

**POSTPROFILE05-AUDIT-A préenregistré avantprofilage.** NouvelleinstructionauditavantrejetetrevuecodesansmodifiercandidatpendantABBA. Contrôlesstatiques : gu/downprétransformés/rawactivéscorrectement,aucuneHadamarddoublée,Cold/Hotactivésconformémentaucontrat,n>10fallbackvoulu. Hypothèseadaptation : scale_rowsajoute2vuesflatten+x_shape/métadonnéesparproduit ; factoryMetal/dispatchgénériquepeutabsorbergathersretirés. Pasencoreuncoûtmesuré. Aprèsfinde8processusABBAuniquement : profilerdétailléhistoriquequalité17tokens/4phases(warmup/oracle/trace/fenced)A[d4]puisB[0e24],mêmesMAIN/3Gio/40/40,sorties/étatsfinauxcompletsinternesetgoldenpréfixeexternes. ComparertraceunfencedconstructionGU/Down/cohortes/scaleetasync,nombre/appels,distributionparn ; fencedresteuncoûtavecattentepasGPUexclusif. Aucunevitesseinstrumentéemélangéeàrelease. Réutiliserbinairesexistants,pasderecompilationnioptimisationissue58 ; audit-plan.json/identity-audit.json. Si aucuncoûtd’adaptationconcretétabli,consignerlimitesplutôtquerejeterl’idéeamontouinventerunfix.

- 45-Q/R processus AR-HOLD-4-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-v2-result.json.

**POSTPROFILE05 V2 ABBA terminé, audit avant décision.**8processusjoints/24mesures+8chauffes/128tokens/127decode,externeGoldencompletpassé,zéroSwapout. RésultatsmeansA→B : MAIN decode 10.2849→10.2311tok/s (-0.52%),TTFT+0.17%,prefill-0.19%; HOLD decode 9.8749→10.0470tok/s (+1.74%),TTFT+0.25%,prefill-0.24%. Dérivecontrôlesetvaleursparprocessusdansspeed-inspection-v2.json ; pasdeboostcausalétabliparcesmoyennes,aucunretraitimmédiat. Pointconcretd’adaptation :4produits/calculate,chacunaplatitxetbankvia2FFIreshape ; ces8vuesremplacentnotamment4vuesdesgathers,doncmoinsdegathersneprouvepasmoinsdenœudsCPU. Audit-Aprévu lancéaprèsfinGPUABBA,sansmodifierBfigé. Premièreanalysesynthèseinterrompuesurassertionstatuscomplete(lesrapportsbridgeutilisentvalidated),corrigéesansrelanceGPU ; donnéesbrutesconservéesetanalysées.

- 45-Q/R processus audit-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/audit-plan-result.json.

- 45-Q/R processus audit-B : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/audit-plan-result.json.

**POSTPROFILE05-AUDIT-A GPUclos.** A91,347s/B90,582s,tousjoints,zéroSwapout. Deuxphysiquestests/1passé0échecchacun,17tokens/complets248320logits+étatsfinauxinternesidentiquesentre4phases ; tokens/hash/texte/promptIDsA/Bégauxetpréfixegoldenexternevérifié. Spanshosttrace,différenceinstrumentationetlimitesdansaudit-inspection.json ; duréesnestéesnonadditives,pasCPUactif/GPUexclusif. Aucunretraitprototypeavantcetteanalyse.

### POSTPROFILE05-C — correction d’adaptation avant décision, préenregistrement
Userexigel’auditavantrejet. Audit-AexactA/B17tokens/étatsinternespassé,zéroSwapout :1460calculs/16tokens ; constructionscalcul2,279→4,083ms/token,GU0,966→2,576,Down0,880→1,184 ;5840spansproduitB1,434ms/token. SpanshostnestésetinstrumentationsupplémentaireB,doncpasCPUactif/GPUidleexclusifniestimationgainrelease. Maisdéfautconcretstatique : scale_rowsaplatitxetbankàchaqueappel(8FFIreshape/calculate),alorsquel’accèsMetalcontigupeututiliserleursrangs2/3directement. CorpsMLX0.32.2CustomKernel::eval_gpuinspecté(sourceprimairearchivéeproof/mlx-v0.32.2-custom-kernel.cpp.txt) : corrigecontiguïtépuispassepointeurs/bribesdemétadonnées,rankbanknechangepasl’indexationlinéaire.

CorrectionminimaleC : retirerles2reshapeparproduit,passerxetbankdirectement ; gardebornesMSLdevienti>=x_shape[0]*WIDTH(xrank2). GéométrievalidéeCPUidentique(count=rows*width<=409600),aucunchangementréduction/dtype/slots/async/cache/3Gio. Avantmodification :copiesdansbefore-c.json,binairesBetpreuvesnégativesconservés ; nepasprésenterCcommeversiondéjàmesurée. BaselineAoriginalea60,ancienportB67434figés.

QualitéCavantvitesse :Kani vraieAPI(ICEpossibleàconsigner),format/lintstrictmlxchat/buildsrelease/suitelibnonignorée ; reprendreproduit50cas,projections96+16refus,Moe9caset14testsphysiquescompletsaffectés(pasdemutationwrong-slotrépétée:indexationinchangéeetmutantprécédentdétecté). EmpreintesCfigées/nouvellecampagneCidentifiéeaprèsCPU,pasdeGPUconcurrentcompilateurs/proveurs. Siqualitépasse:ARMAIN/HOLD128/1chauffe+3mesures/8processusABBA,Goldenexternetexte/hashcomplets/0Swapout/RSS10Gio/footprint12Go,3Gio53slots/40/40inchangés ; métriquesreleaseetprofilagedistincts. MTP/DFqualificationavantconservationdéfautsihypothèseARconfirmée ; sinonrevueadaptationfinaleetdécisiondocumentée. Aucunappinstallée/push/publication.

- 45-Q/R processus C-kani-mlx : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/cpu-plan-c-result.json.

- 45-Q/R processus C-build-cli : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/cpu-plan-c-result.json.

- 45-Q/R processus C-build-tests : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/cpu-plan-c-result.json.

- 45-Q/R processus C-mlx-suite : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/cpu-plan-c-result.json.

**POSTPROFILE05-C phaseCPU close.** Fmt etClippystrictmlx/chatalltargets5,47spassent ; buildsCLI57,00setlibtest65,38s ; suitecomplètemlx/chat279passés170ignorés0échec(physiquesignorésexplicitesàlancerensuite),tousprocessusjoints/0SwapoutCPU. KaniAPIréelle5,49sretombesurICE243/exit1,NONVÉRIFIÉ ; validateurCPU146/6inchangé.165testsPythonpassent3,52s,CIYAMLBaseLoader/triggersPR/mainetliaisonscheckspassent ; CIarbrenonpubliéNONEXÉCUTÉE. Empreintesidentity-c.json,binairestargetcopiésimmuables ; nouveauwindowC-w2aprèsCPU,deltaSwapoutdepuisw1=0vérifié. LancementqualitéC14casexactsexclusifsaveclesmêmesoptions/oraclesetgardes3Gio/0Swapout,aucuncompiler/proveuractif.

- 45-Q/R processus C-quality-scale : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/quality-plan-c-result.json.

- 45-Q/R processus C-quality-projection : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/quality-plan-c-result.json.

- 45-Q/R processus C-quality-moe-wiring : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/quality-plan-c-result.json.

- 45-Q/R processus C-quality-overlap : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/quality-plan-c-result.json.

- 45-Q/R processus C-quality-oracle : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/quality-plan-c-result.json.

- 45-Q/R processus C-quality-components : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/quality-plan-c-result.json.

- 45-Q/R processus C-quality-early-error : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/quality-plan-c-result.json.

- 45-Q/R processus C-quality-wide : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/quality-plan-c-result.json.

- 45-Q/R processus C-quality-unique : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/quality-plan-c-result.json.

- 45-Q/R processus C-quality-claims : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/quality-plan-c-result.json.

- 45-Q/R processus C-quality-pairs : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/quality-plan-c-result.json.

- 45-Q/R processus C-quality-hot-error : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/quality-plan-c-result.json.

- 45-Q/R processus C-quality-verify : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/quality-plan-c-result.json.

- 45-Q/R processus C-quality-mtp : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/quality-plan-c-result.json.

**POSTPROFILE05-C qualitéGPU14/14 passée avant vitesse.** SourcesCfigéesCLI1cf6523b…/libtest126a72c2…;50produits+96projectionscomplètes/16refus+9MoEchemins,oraclesindépendants5positions248320logits/GDN/composants,Cold/Hot/overlap/erreurs/Wide/Unique/paires/MTPpassent,pasdesortiesvides,0échec0ignorépourlessélections,tousjoints,zéroSwapoutdepuisw1vérifiéavantC-w2. Brutsquality-plan-c-result.json. NouvellemesureACCA MAIN/HOLD8processus24mesures+8chauffes128tokens/127decode,mêmesGolden/caches3Gio/secteur/quiet/gardes ; ArefreshauxconditionsC,pascomparaisoncausaleCavecanciennesmoyennesB. AncienportBetsonauditconservés ; aucundéfautfinaladmisavantageabsent.

- 45-Q/R processus C-AR-MAIN-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-c-result.json.

- 45-Q/R processus C-AR-MAIN-2-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-c-result.json.

- 45-Q/R processus C-AR-MAIN-3-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-c-result.json.

- 45-Q/R processus C-AR-MAIN-4-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-c-result.json.

- 45-Q/R processus C-AR-HOLD-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-c-result.json.

- 45-Q/R processus C-AR-HOLD-2-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-c-result.json.

- 45-Q/R processus C-AR-HOLD-3-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-c-result.json.

**POSTPROFILE05-C-AUDIT préenregistré, pasencorelancé.** AprèsfinACCAreleaseuniquement,reprendremêmeprofilter17tokens/4phasespourC(1processus)afindecomparerB/Càinstrumentationbankedidentique,etAcommecontrôlehistoriqueinstrumenté. VentilerconstructionetasyncparHot(ancêtregpu_resident_hot_prepare)/Cold,comptes/taillesn,conservermédians/totauxhostnonadditifs. Vérifierinternestokens/logits248320/étatsfinauxsur4phases,prefixegoldenexternesetcrossarmsA/B/Ctokens ; nepasconvertirtempsavecprofilerenboostrelease. Raison : compléterl’auditd’adaptationaprèsretraitdes8vues ; nepasjeterl’idéeamontsurunrésultatglobaldécevant. SourcesFFIlectureSSDdéjàvérifiéesexigentrow_contiguoussurlesbanquesréelles,doncpasdecopieentièreévidentecrééeparlepassagerank3 ; masque/tailles/fallback/rotationsrestentvérifiés. MêmeancreC-w2/3Gio/quiet/secteur/0Swapout/RSS10Gio/footprint12Go. AucunoptimisationDniissue58lancée.

- 45-Q/R processus C-AR-HOLD-4-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/speed-plan-c-result.json.

**29octobre — POSTPROFILE05-C ACCA terminé avant audit final.**8processusjoints/24mesures+8chauffes/128tokens/127decode,externeGoldenvalidé,zéroSwapout. MAIN A→C decode 10.5593→10.1602tok/s (-3.78%), agrégé-3.81%,TTFT+3.02%,prefill-2.89%; HOLD A→C decode 10.4442→10.3891tok/s (-0.53%), agrégé-0.54%,TTFT+0.33%,prefill-0.33%. Valeursparprocessus/bornes/footprintdansspeed-inspection-c.json. Pasdegainétabliaprèscorrection,minimalauditCcomponentavantdécisionconformémentàconsigneuser ; aucunequalificationMTP/DFperformance lancéesurunARsansgain.

- 45-Q/R processus audit-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/audit-plan-c-result.json.

**POSTPROFILE05-C audit final physique terminé.**1processus85,051s/1testpassé0échec0ignoré,tousjoints,zéroSwapout ; sortie17tokens/hash/texte/promptIDsidentiquesA/B/C,prefixegoldenexterne,248320logits+étatsfinauxcompletsinterneségauxentre4phasespourchaquebras. VentilationHot/Cold/tailles/clésdansaudit-abc-inspection.json ; mêmeinstrumentationB/C,nestingsnonadditifs etconditionshistoriquesdistinctesinterdisentd’endéduireCPUactif/GPUidleexclusif. Revueadaptationenfinalisationavantdécisionetintégration/retrait.

**29octobre — POSTPROFILE05 rejet APRÈSaudit etcorrection.** AuditA/B/Cclos,tousGPUjoints/0nouveauSwapout ; lescompteursLFUhits/miss/bytesavantpréfill/aprèsidentiquesbitexactA/B/Cdansdiagnostic17tokens,22clésEXL3observéesdanschaquebras(coveragefactoryglobaleincomplète). CconstructioncomplèteHot1,051+Cold1,080=2,132ms/tokencontreA1,157+1,122=2,279 ; hostasync14,843vs16,940ms/token,donnéeshostinstrumentéesetconditionshistoriquesdistinctes,pasGPUidleexclusif. **Rectificationdesous-spansGU** : Aconstruitgathersd’entréeAVANTlegu_build,B/Càl’intérieur ; leschiffresGUprécédentsontdesfrontièresdifférentes,nepasinterpréterleursdeltascommeuncoûtàcalculégal. Comparerl’enveloppeexpert_calculate_build ; limitesconservéesaudit-abc-inspection/retirement.json.

Défautd’adaptationidentifié(8reshapes),corrigéetretéstéCPU+14GPU+ACCA24mesures/8chauffesavantdécider. RésultatC−3,78%decodeMAIN/−0,53%HOLD,aucunboostpréfill. Pasd’autredéfautconcretévidentaprèsrevueformes/dtypes/masques/n<=10/fallback/rotations/contiguïté/CPUcache/async. Rejetdelavarianted’adaptationincrémentaleB/Cdansceprotocole,pasdel’approcheSushiglobale ; causetemporelleGPUexclusiveencorenonmesurée,ni«toutespistesépuisées». Aucunmodedégradéconservépar défaut.

SourcesCcomplètesfigéesretired-c-sources.tar.gz(empreintedansretirement.json),binaires/anciensrésultatsnégatifspréservés. Retraituniquementdesdelta05 :3fichiersrestaurésdepuisbefore-sourcepréexistantvérifié,moduleMSL/Rust/testswiringprototypesretirésaprèsarchivage,harnessCIretiréavechelperinutilisé. ConsigneAGENTS11,testsPythondegardesetCIassociéeconservés. Aucuneappinstallée/push/release. Dernierscontrôlessurcodefinalrestauréenpréparation ; pasdeGPUàrelancerpourunbinairestatuidentiquedèsquehashAconfirmé. MTP/DFperformancesnonmesuréescarARn’aqualifiéaucungagnant ; qualitéMTP/pairesdéjàpassée,nonsubstitutvitesse.

- 45-Q/R processus restored-final-build-cli : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/restored-final-cpu-plan-result.json.

- 45-Q/R processus restored-final-mlx-suite : **completed_expected_outcome**, joint=True ; docs/measurements/post-sushi-20261028/restored-final-cpu-plan-result.json.

**29octobre — POSTPROFILE05 clos, code final vérifié.** Rejetaprèsaudit→correction→nouvellemesure,pasderetraitimmédiat. Cheminstockrestaurédepuis3sauvegardespréexistantesvérifiées ; hybrid_testségalaugelV1horsnouveautestretiré ; archive101sourcesCcomparéesauxempreintesidentité,toutesexactes. Buildfinal54,34s donneCLIa60eb4ad…etfullsuite164,08slibtestd4bb7309…,tousdeuxbyteidentiquesauxréférencesavant05. Suitefinale278passés0échec167ignorés ;165testsPythonpassent ; fmt/Clippystrictmlxchat(5,68s)/Ruff/format/build/YAMLPR/mainetCItestsguardspassent. Derniersprocessuscompiler/testsrécoltés ; aucunprototypeGPUactif.

Totalcampagne05 :33contrôlesphysiquespositifs+1mutantMSLéchouécommeattendu,48générationsreleaseMESURÉES+16chauffes(sériesBetCdistinctes,nepasadditionnerleursdeltas),0Swapoutpendantlesmesures. CPUKani146obligations+6coversréussiesdansprototypearchivé ; vraieAPIKaniMLXICEetCrossHairabsentnonvérifiés,pasdepreuveMetal/concurrence. MTP/DFperformanceetcontexteslongsnonmesurés,nongagnantARdoncpasdepromotion ; qualitépaires/MTPpasséesavantrejet. AGENTS11auditavantrejetettestsPython/CIdegardesconservés ; autresmodificationslocalespréservées,aucunpush/merge/appinstall/release. CIarbrenonpubliéNONEXÉCUTÉE,requêtebaseHEADnevoitaucunrundePR(paspreuveabsencederunpush). Résumédocs/measurements/post-sushi-20261028/README.md,identitésfinal-state.json,décisionretirement.json. Aucunessai05encours.
