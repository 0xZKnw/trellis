# Flash · TensorPool et issue 58 — 2026-10-29

[Journal du mois](../2026-10.md) · [Recherches](../README.md)

### ISSUE58-POOL-01 — pool global à capacité égale, replay CPU exact — préenregistrement 29 octobre

Demande utilisateur : implémenter et tester les pistes proposées après le rejet audité POSTPROFILE05. Ordre : pool global/replay, vrai top10 SIMD512, maintenance préfill DFlash, puis segment préparé ciblé selon les coûts. Aucun gain présumé, aucun push/app installée autorisé. HEAD7978fcea modifié, moteur de référence a60eb4ad/libtestd4bb7309 restaurés ; modifications locales préexistantes préservées. Skills formal-proof/Rust/Python et Ponytail relus ; Kani sur le vrai état CPU, tests d’oracle et mutation avant verdict.

Antécédents47/55 et rapportTensorFold relus : ne pas refaire l’allocation statique20..512 déjà négative ; replay55 froid ne reproduit pas les profils chauds53. Nouveau mécanisme : slots réellement partagés entre couches et politique d’éviction globale, pas une nouvelle répartition fixe. Premier jeu = calibration47 (deux générations128 depuis vide, cache conservé entre générations, routes par token), déjà capturé et validé ; vérifier de nouveau sur ExpertCache Rust actuel les compteurs de chaque phase/couche à53 avant tout calcul partagé. Cette répétition contrôle la compatibilité de l’oracle historique avec le cache actuel, pas sa vitesse. Corpus MAIN/HOLD actuel à capturer avec état initial complet si un candidat passe ce premier filtre ; aucune extrapolation de l’anglais historique vers notre débit actuel.

Matrice fixée avant exécution : LFU global et CLOCK global, chacun plancher0 ou20slots/couche, capacité totale2544=48×53 identique (2544×EXPERT_BYTES<3Gio), experts séparés par clé(couche,id), sélections complètes protégées pendant chaque réserve. Pour LFU conserver vieillissement après16réservations de CHAQUE couche, compter une seule fois chaque expert par cohorte ; départager par âge global/slot. CLOCK ne change pas la fréquence des routes. Modèle hors ligne sans leases GPU en vol : le résultat ne valide pas la sûreté/latence d’un futur port et n’est pas une borne universelle. Score principal = chargements uniques du decode de seconde génération, préfill/première phase conservés séparément. Porte pour approfondissement = économie>=1% et baseline exacte ; audit de l’implémentation avant rejet. Aucun ajustement post-hoc des planchers/politiques.

Implémentation CPU isolée dans flash_cache_profile, réutiliser CacheTrace/ExpertCache et validation existants. Tests déterministes labels inter-couches/budget/floors/protection batch/doublons/erreurs atomiques/aging/CLOCK, oracle explicite et traces invalides/rapport incomplet/overwrite ; tentative Kani réel sur petits états symboliques, bornes explicites. Format/Clippy/checks/tests CPU et CI PR/main touchée ; essai fichier borné180s, artefacts/source/binaire/traceSHA dans docs/measurements/issue58-20261029/. Aucun GPU ou changement de politique runtime pour ce filtre.

- 45-Q/R processus pool-kani : **failed_or_interrupted**, joint=True ; docs/measurements/issue58-20261029/pool-kani-plan-result.json.

**POOL01 contrôles initiaux.** Première compilation refuse tableau48 nonSerialize etfs::write(File), corrigésparVecetserde_json::to_writer(create_new), logsinitiauxconservés.3testsCPUréelspassent0,10s/1offlineignoré,incluant8192réservationsdéterministescontreoracleindépendantdemembership/budget/floors ; pasencorereplaytrace. KaniAPIréelleexpire150s,tousprocessusjoints,NONVÉRIFIÉ : unwinding1100 appliquéàtouslespetitsloops,mêmeuniquebatch2,explorationredondante ; pasdeverdict.

**POOL01 vérificationv2 avantrelance** : mêmeétats2couches/3slots,LFU/CLOCK,plancher0/1,au32symboliquedérivéd’u16(valide0..511etinvalide512..65535),batch2IDsindépendants0..511,4réservations. Remplaceruniquementl’égalitédugrandvecteurcounts1024parégalitéàunindiceindépendantsymbolique0..1023,touslesautreschampsrestentcomparés ; propriétépointwiseuniversellesansassume,domainenonréduit. Borne8surlesbouclespetitesavecassertionsd’unwindingconservées(aging16nonatteintdanscedomaine,untest16réservationscouvresoncalcul). Pasdestub ; timedoutv1conservé. Mutationdufiltredeprotectionbatchdoitfaireéchouertestavantrestauration ; puisreplayCPUreleasecomparantles4politiquespréenregistrées.

- 45-Q/R processus pool-replay-calibration : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-replay-plan-result.json.

- 45-Q/R processus pool-kani-v2 : **failed_or_interrupted**, joint=True ; docs/measurements/issue58-20261029/pool-kani-plan-v2-result.json.

**POOL01 premier replay terminé.** Uniforme53 reproduitexactementles2phases/48coucheshits/miss/octetsdutrace47,chargementsdecodechaud17419.2544slots/3174942528Bidentiques : LFUfloor0et20=17435(+0,092%lectures),CLOCK0=18538(+6,424%),CLOCK20=18533(+6,395%).1testofflineexécuté1,39s,0ignoré/sourcehashespool-identity.json,rapportpool-report.json. Mutationdufiltrebatchdétectée(testcode101),sourcerestauréeet3testsreleasepassent ;8192réservationsfrontières. Kaniétatv2expireaussi150s,mêmeAPI/domaine,boucles8assertionsconservées,tousprocessusjoints,NONVÉRIFIÉ ; pasdenouvellepreuvecomplète.

**POOL01-A audit avant rejet / correction préenregistrée.** BaselinehistoriqueexactemaiscomparaisonsLFUglobalesbiaiséesàl’aging : àl’appel16d’unecouche,sescomptessonthalvés,tandisquelesuivantessontencoreàl’époqueprécédente. Fréquencesbrutesnoncomparablespendantcettevague. Reproductiondéterministe2couches/2slots :15touchesL1puis15L0,puisnouvellecléL0 ; àfréquencesnormaliséeségales,l’ancienneL1doitpartirselonâge,alorsquev1évinceL0récemmentvieillie. Ajoutercecontre-exemplesurl’anciencode(failattendu),puisnormaliserseulementlafréquencecomparéeversmax(layer_clocks)/16,sanschangerlesagingphysiques/politiques/planchers/2544slots,niroutes. Reprendreexactementles4cellulesetbaseline,mêmescores. Sources/reportv1conservés. HarnaisKaniétatscompletsrestentnonvérifiésaprès2timeouts ; tenterciblemathématiquehelperréeldecomptesnormaliséssurtousu32/u64symboliques,avecunoraclearithmétiqueindépendant,pasprétendrequelacacheestprouvée.

- 45-Q/R processus pool-kani-aging : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-kani-aging-plan-result.json.

- 45-Q/R processus pool-replay-aligned : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-replay-aligned-plan-result.json.

**POOL01-A correction testée, filtre clos.** Contre-exemple2coucheséchouesurv1(code101),passeaprèsnormalisation.4testsCPU/8192réservationspassent,baseline53exacte2phases48couchesencorevalidée. LFUglobalaligné0/20=17474(+0,316%chargementsvs17419),CLOCKinchangé18538/18533(+6,424/+6,395%) ; aucune celluleatteint1%d’économie. PasdeportageGPUdecettepolitiqueàcestade,sourceofflineconservéepourreproductibilité. NiARCnitraceschaudesMAIN/HOLDnileasesGPUqualifiés : négatiflimitéaucorpus/politiques,différentdesallocationsstatiques47/55. Rapportpool-report-aligned.json,décisionpool-decision.json.

Kanimathnormalisationréellepasse0/22échecs,4/4covers,tousu32count/u64epochs/sansassume ;1diagnosticoverflowformatinatteignable(shift<=32),paspropriétéprincipalevide. Cela ne prouvepaslapool :2timeout150sd’étatcompletconservés,nonvérifiés. ClippystrictCPUalltargetspasse3,26s ; checksfull/CIrestentàfinaliseraveclesprochainscontrôles. AucunmodèleGPUchargé.

### ISSUE58-SIMD-01 — reprise auditable du prototype28, formes actuelles — préenregistrement29octobre

Recoupementhistoriquecompletavantcode :28avaitdéjàimplémenté16SIMDgroups×10puisfusion160→10 ;192comparaisons/états/bridgepassaient.28Bvitesse5Gio/allocator512MioanciennebaselineHC20interrompuepartémoinHOLDinstable,uniquepaireOFFMAIN−0,474%,MTPnonmesuré ; retiré,gainglobalnonétabli. La formulationpréparatoire«nonexécuté»dansl’ancienentêteaétésupplantéeparlaclôture19octobre ; n’enpasdéduireabsencehistorique. Source docs/flash-top10-router-2026-10-13.md/candidate.patch/shader relus.

Raisonnouvelessai : pipelineFlashactuelGPUHot/Wide/Unique+EXL3SSD3Gio53slots/allocator64Mio,formes1..8contre1..2anciennement,cache/debugactuelssortentd’auditPOST05 ; protocoleancieninconcluantcorrigéavecsecteur/quiet/0Swapoutetcontrôlesalternés. Réutilisershader28inchangé(bits/opérations/scoreadd/divide),étendreseulementdomaineà1..8F16/F32,routes512/top10. Autresformes/top8/biased/drafttop16inchangés. Baselinea60/d4etétatlocalsauvegardésbefore-router ; replaypoolCPUseulnechangeaucunruntime. Pasd’early-exitF06niportedergather05.

Avantvitesse :oraclehistoriqueétendu192combinaisons/384comparaisons(contig/stride,rows1/2/4/8×F16/F32×12fixtures×normON/OFF),CPUtriindépendantindices/legacytousbitsscores,cardinalités/NaN/Inf±0/finitudeattendue,rawscorescontreCPUetdépartagelittéral ; erreurs/fallback9lignes ; mutationtiehistoriquevérifiéeetnouvelleextensiontestée. NouveaucontratCPUdegéométrieutiliséparledispatcher,testsfrontièresetKanitousi32/usize/bool,bornes512threads/160candidats/5candidatsparlane,aucunepreuveMSLprétendue ; tentativevraieentréeKaniMLX/CBMCactuelaveclimites. Format/Clippystrict/buildsmlxchat/suitescomplètes/CIavantGPU,1modèleGPUetseulementaprèscompilers/proveursjoints.

Puis14qualitésphysiquespertinentes(parité5positions248320logits/GDN/composants,MoE/overlap/erreurs/Wide/Unique/paires/MTP)+oracleSIMD,bridgeCLIréel/externegolden. Siqualitépasse :baseline/candidatARMAIN/HOLD128,1chauffe+3mesures/bras/8processusACCA(2processusparbras/prompt),cache3Gio/4lecteurs/overlapHotWideUnique1/lookahead0/40ops40MB,0nouveauSwapout/RSS10Gio/footprint<12Go/secteur/quiet. Aucun%amontpromis ; auditerl’adaptationavantrejet. SiARutile,seulementalorsqualifierMTP/DFavantdéfautconservé. MaintenancepréfillDFlashindépendanteensuite,pasdecombinaisonsnonmesurées. Pasdepush/appremplacée.

**SIMD01 prototype appliqué.** Shader28copiébitàbit,guard1..8+oracleétendu192combinaisons/384comparaisons,détecteurdispatchréeltest-onlyetaucunreadbackhôteàconstruction. Réapplicationpatchhistoriquereproduitl’ancienlintchunks_exact ; remismêmeas_chunksdéjàcorrigéen28,loginitialgardé. ClippystrictMLXv2passéavantCPUplan. CBMCbundléKaniappelésurleMSLréeléchoueparlangage/fichiernonpris encharge(aucuneobligation,nonvérifié) ; tentativeKaniMLXréelleencoreprévue. ContratCPUutiliséparpublictopk,bornesettestfrontières,CIFlashKaniciblée+agingCPUetvraireplaytraceajoutésPR/main. Builds/suite/KaniplanbornésavanttoutGPUrouteur ; sourcepoolrestetest-only.

- 45-Q/R processus router-kani-domain : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/router-cpu-plan-result.json.

- 45-Q/R processus router-kani-mlx : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/router-cpu-plan-result.json.

- 45-Q/R processus router-build-cli : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/router-cpu-plan-result.json.

- 45-Q/R processus router-build-tests : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/router-cpu-plan-result.json.

- 45-Q/R processus router-mlx-suite : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/router-cpu-plan-result.json.

**SIMD01 phaseCPU terminée, priorité cache demandée par utilisateur.** PlanCPU5processus tous joints/exitattendus, buildsCLI/libtest et suiteMLXpassent ; détails/compteurs router-cpu-plan-result.json et router-mlx-suite.log. Kani contratCPU réussit, vraieAPIKaniMLXICE243/nonvérifiée. Binairesrouteur figés build/issue58-20261029/router/{engine,libtest}/prototype-engine avant toute autre édition ; aucunGPUrouteur encore lancé. Ne pas les présenter comme qualifiés/intégrés. Reprise après étude cache explicitement demandée.

### TENSORPOOL-02 — contrôle fidèle TensorFold et traces actuelles, préenregistrement29octobre

Nouvelle demande explicite utilisateur : tester le cache adaptatif où les couches ne possèdent pas toutes53slots. Priorité temporaire sur SIMD01. Le premier filtre POOL01 reste négatif sur calibration47 uniquement, pas un rejet universel. Raison nouvelle : comparer précisément CLOCK/protection/leases TensorFold au simulateur, puis exploiter les traces AR actuelles déjà enregistrées si leur état initial peut être reconstruit et contrôlé. Lire source TensorFold épinglée et vérifier le blob courant ; pas de répétition inchangée calibration47. 2544slots/3174942528octets pour les banques identiques, aucun slot additionnel ni réglage de budget selon résultat. Aucun gain TPS déduit des compteurs.

Avant nouveaux essais : identifier trace et phase initiale complètes ; reconstruire les48ExpertCache53 et exiger compteurs exacts à chaque couche/phase. Si traces existantes insuffisantes, préenregistrer capture physique bornée sur MAIN/HOLD indépendants : état initial vide explicite, préfill+première génération de chauffe puis seconde génération128, même budget/cache/allocator/protocole, sources/binaire et oracles exacts avant toute mesure. LFUaligné et CLOCKglobal0/20 inchangés, contrôle CLOCKlocal53 pour isoler partage/politique ; simulations sans leases en vol restent nonqualifiées pour GPU. Pas de retuning pour obtenir un chiffre favorable. Auditer implémentation avant décision ; formal-proof/Rust/Python références relues. Aucunport runtime avant signalutile et protection/rollback exacts, aucunpush/appinstall.

**TENSORPOOL02 protocole affiné avant exécution.** Les profilsnaturalAR MAIN/HOLD contiennent trois générations tracées après deux générations complètes nontracées(warmup/control_before), démarrageFlashNextneuf. Reconstruction proposée : depuis48cachesvides rejouer deux fois les routes du premier tracé ; accepter cette reconstruction SEULEMENT si les compteurs cumulésavanttrace1 et CHAQUE paire(slot,hit) de CHAQUE appel/phase des trois traces sont exactement reproduits, avec contrôles des compteurspréfill/final. Le score partagé n'est calculé que si ces contrôles indépendants passent. Sinon aucune conclusion et capturefreshbornée à préparer, pasdefallbacksilencieux. LFUglobalaligné0/20 et CLOCKglobal0/20, plus CLOCKlocal53 pour isoler lapolitique ; aucun réapprentissage/réglage. Mêmeétat initial vide et deuxchauffes pourchaque variante ; conserver les troisdecode séparés et demander>=1%économie surchacunMAIN/HOLDpourenvisagerunruntime. Les routesrécentes qualifiées sontARseulement. Pasde leases en vol/forecasts/latenceGPU ouTPS qualifiés.

TensorFoldmain7c0688951584497dad8b0d5894b657d432fa917f(28oct21:05Z) relu : cache.zig inchangé facepinb30 ; arena.demand protège l'union, trie lesclés, réserveCLOCK, publieaprèslectures puis résident. Le tri de nos experts reproduitdoncl'amontARavecforecastsOFFetdrainentreappels. Les leases empêchent l'écrasementpendantl'utilisation mais necréentpasderéutilisation supplémentaire ; sécuritéasynchrone nonportée/nonprouvée.

- 45-Q/R processus current-pool-replay : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/current-replay-plan-result.json.

- 45-Q/R processus current-pool-kani : **failed_or_interrupted**, joint=True ; docs/measurements/issue58-20261029/current-kani-plan-result.json.

**TENSORPOOL02 premier résultat courant, audit avant clôture.** Replay1test/0échec0ignoré7,90s/0Swapout : lesdeuxchauffes reconstruites et chaque(slot,hit) de troisphasesMAIN/HOLD reproduisent exactementExpertCache53actuel, compteurscumulés/préfill/décode48couches compris. AucunGPUrelancé. LFUglobal MAINlecture−0,915%à+0,944%(selonphase), HOLD+1,087..1,320%; CLOCKglobalMAIN+2,460..3,586%, HOLD+3,829..4,188%. Répartition réelleLFU21..73slots etCLOCK26..81, budgetbanques3174942528Bconstant. Aucunbras>=1%économie surlesdeuxprompts/troisphases. ContrôleCLOCKlocal53encorepire : partageCLOCKaideunpeucontreCLOCKlocal, maistoujourspiresurLFUuniforme. PasdeTPS déduits. Rapports current-report.json et current-replay-plan-result.json. Audit indépendantCLOCKetvérificationsfinales encoreàterminer avantdécision.

Kani observe/réserveCPU tenté avec53slots/source réelle,symbolicallusizefirstslot+boolhit(unwind55), compilationICEintrinsics.rs243avantobligations ;NONVÉRIFIÉ,mêmehorsMLX. Log current-pool-kani.log et rapportcurrent-kani-plan-result.json, processusjoint. CrossHairmoduleabsent,current-crosshair.log. La preuveaging22obligations/4coversPOOLO1reste limitéeauhelper.

### TENSORPOOL-03-ARC — demande explicite, préenregistrement avant recherche/implémentation

Utilisateurdemande«etarc?» ; ARC pasencoreimplémenté/mesuré. Vérifieralgorithme primaireMegiddo/Modhaetantécédents58/59 avantport. Une seule variante globaleARC avecT1/T2résidentesetB1/B2fantômes(listeidentifiantsuniquement), ciblep adaptativebornée[0,2544], résidents<=2544 etfantômes<=2544,total<=5088. Pasdechargeexpertfantôme,banquesidentiques3174942528B(3Gio), métadonnéesRAMdistinctesnonqualifiéesphysiquement. Aucuntuningp/floor aprèsrésultats, p0initial,domaine[0,512)×48couches.

Réutiliser mêmesroutesMAIN/HOLD et reconstruction baseline exacte02 ; deuxgénérationsdechauffedepuisvidepuis troisphases observées parprompt. Avantvitesse : oracle indépendant/testsexplicitantT1/T2/B1/B2/REPLACE etp, protection de l'union complète avant touteéviction,mêmesordres experttrié/conventionsdedup10/20/80, erreurs/bornes/budgets/clé(couche,id), ghostsanspoids. Cachemultiroute : leshitsprédemandesdoiventresterhitsmêmes'ilsarriventtard, promotionsunefoisparclé ; documenter l'adaptation exactedeREPLACE auxexpertsprotégés etconserverminimumfindépart(T1/T2)si possible. Oracle de référence distinctpourstreamscalaire etunions, testsdéterministes/mutationpertinente,KaniAPIréelborné sansfaussepreuve. AucunportGPUavantéconomie>=1% chacune destroisphasesMAIN/HOLDetauditimplémentation ; leases/readers/retoursGPU nonprouvésparsimulation. Rapports/code003distinctspourconserver02.

**ARC03 qualité avant replay.** Troiscontrôles ARC passent : étatslittérauxfigure4,ratioB2/B1=3/clamp/tieB2,scanrésistantet8192réservationsmulticouches/unions/doublons/erreurs/budgets. Échecinitialtestlittéralconservé : aprèsrequête4,B1contient3(plutôtqu'êtrvide),attenteoraclecorrigéeaprèsvérificationfigure4 ; algorithmeinchangé. PremierbuildempruntdoubleT2refuséparRust,corrigéenretraitpuispromotion. Avantreplay : mutationréelle supprimeaugmentationp surghostB1 ; oraclelittéraldoitéchouer, puisrestaurationexacteettestsaffectés. Sourceavantmutationarchivée. Les8192fluxCLOCKsupplémentairescomparent aussi toutesclés/references/handàfilecirculaireindépendantepourauditTensorFold02.

- 45-Q/R processus arc-feedback-mutant : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/arc-mutation-plan-result.json.

- 45-Q/R processus arc-current-replay : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/arc-replay-plan-result.json.

- 45-Q/R processus arc-kani : **failed_or_interrupted**, joint=True ; docs/measurements/issue58-20261029/arc-kani-plan-result.json.

**Révision utilisateur29octobre avant décisionARC/POOL : lectures≠TPS.** L'utilisateur rappelle qu'une augmentation deslectures peutcoexisteravecungaindébit siellesmieuxmasquées ouleCPUmoinscoûteux. Le seuil>=1%lectures estunfiltre demétriqueslogiques,pasundroitdeconclure«runtimepluslent» ; aucunevariante02/03n'aétéchronométréeenproduction. Retirer touteconclusiondevitesse/abandonfinalfondéeseulementsurcefiltre. Lesrapportsnégatifsdelecturesrestentexacts/conservés. Comparerunport réellementbranché àlabaseline, correctionavantvitesse/0swap/3Gio/sorties/états exacts ; évaluercoûtsmétadonnées/ordonnancement/leasesetattenteI/Oexposéeavecscopesnonadditifs.

Étapeimmédiate : achevercontrôlesCPUde02/03etinspecterfrontièresréelles nécessairesaupool(7banquespartagées/12segmentsEXL3,slotsglobaux>512,mapsparcouche,leases/fills/Hot/casdemiss), préparerunprototypeexpérimentalminimalisolable. Ne pasrenommeruneallocationfixe«pooladaptatif» niassurerunTPSavantmesure. LeprototyperouteurSIMDdoitresterisolépournepasconfondrelescauses. Aprèsarchitecturefigée,préenregistrermatrice/braspooluniforme/global/LFU/CLOCK/ARC,domaineARpuisMTP/DFetqualiténumériqueavantlancerGPU. AucunGPU/proveurconcurrent,aucunappinstall/push.

### TENSORPOOL-04-RUNTIME — préenregistrement avant code, comparaison A/U/C

Instructionglobaleimplémenter/testermaintenue ; rappelutilisateur«plusdelecturespeutboosterTPS» lèvela limitation01/02/03d'admissionbaséesurjobsseuls. PréparerportminimalréelARFlashEXL3 :7banquespartagées2544slots, mapslocales512IDsversslotsglobaux, politiqueARC03inchangéeetcontrôleUsharedavecpartitionuniforme53/LFUréel. A=baselineavantSIMD(a60),U=banquescommunesavec48LFU53,C=mêmesbanquesARCglobal. 3174942528octetsexpertsidentiques,envprototypeexplicite/défautoff, budget3Gioexactpourpremièrequalification ; refusercombinaisonsnonqualifiéeslookahead/prélectures/layer_slots/groupedsharedEXL3 plutôtquefallbackcaché. GarderGPUHot/Wide/Uniqueetlecturedirecte4workers,pasmodifierlesréductions/EXL3/précision. Lesleasesconsommateursprécédents doiventêtredrainéesavantévictionglobale ; protégerunioncouranteHot+Cold, publieraprèsfillcomplet/erreurinvalideaupluspoolentier. Décrirebarrièresajoutéesetlesmesurersanslesqualifierdirectement«GPUidle».

Isolation : SIMD01nonqualifiéarchivéavecbinaires68d/5db ; restaurerseulement3sourcesbaselineavantSIMDetretirershadercopié/sauvegardé,aucunemodificationlocalepréexistanteécrasée. Copiesavantpool/manifestdansbefore-runtime-pool. PasdegainARCvalidé ; échecs/rapports03etKani120stimeoutjointsconservés. HarnaisARCcorrigépourpermettreaussiunpréfixerésidentoptionnel : deuxbatchesdepuisvide seulsnepeuventpasatteindreB1, nouvellecouverturehonnêteencorenonexécutée.

AvantGPU : testsréelsdesviews/indicesglobaux>512/budget/étiquettesetpartitions53/exact53, invalidation/pending/refus, KaniCPUAPIréelle(géométrie/tickets/états), fmt/ClippystrictCPU+mlxchat/buildrelease/suitespertinentes/CI. Qualiténumériquekernelsauxslots512/2543etgarde2544/padding, oraclesFlash5positions248320logits+étatsGDN, Hotenattente/lectures/défauts/rollback/MTPpairesavanttoutchrono. A/U/CbridgeMAIN/HOLD17puis128goldenexterneetcache3Gio ; performanceAR1281chauffe+3mesuresA-U-C-C-U-Aparprompt(12processus),mem<12GoRSS10Gio,secteur/quiet0Swapoutancrecumulée,1modèleetaucuncompiler/proveurconcurrent. Siunsignalutile,confirmationcontrôles/modesMTP/DFavantpromotion. Lesbenchmarksréels restentnonlancésàcetteentrée, aucunpush/appinstall.

**POOL04 premier câblage préparé, aucunGPU.** Nouvellevariableoff/uniform/arc, défautoff ; poolingactuel3Gioexact/lookahead0/autoexplicite/groupedEXL3off. Modèlecible48vuespartage7buffers2544slots ; MTPheadresteisolée. PolitiqueARC03réutiliséesourceidentique(horsvisibilité/invalidation) maintenantdansmodulenatifexpert_pool ; pasdecopiealgorithme non testée. Wrappercache garde ready/pendingetpublieseulementExpertFill.commitaprèsretourI/O,dropechec invalidepool ; uniformedélègueaux48ExpertCache53réels. Drainconsommateursglobauxaprèsreadbackroutesetavantéviction,pasavantconstructiondurouteur. PrototypesSIMDsourcearchivés/restaurésbaselineisolée,appinstalléeinchangée. Deuxnouveauxphysiquesignorésexplicites préparés(globalcoords512/2543/masks+MoEsharedlabels/Hotpending/échec/recovery),nonexécutés.

NouveauxcontrôlesCPU :4096réservationsuniformescontrebaselineLFUindépendante,publisnonvisiblesavantcommit/invalidationerreurs/sameIDdifferentlayer,refusprélecturesetconfig ;bornesdestinationsélargiesà2544avecKanicommande/propriétéàrelancer(domainevraimentélargi,paspreuve512réutilisée). PremierscompileCPUrésident/checkmlx7,09spassentavertissementsconstructeursnonencoreexercés,testsenvueajoutésensuite ; lintstrict/fullsuiteetpreuveen coursavantGPU.

- 45-Q/R processus pool-kani-geometry : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/runtime-proof-plan-result.json.

- 45-Q/R processus pool-kani-first-fill : **failed_or_interrupted**, joint=True ; docs/measurements/issue58-20261029/runtime-proof-plan-result.json.

- 45-Q/R processus pool-cpu-suite : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/runtime-cpu-plan-result.json.

- 45-Q/R processus pool-build-cli : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/runtime-cpu-plan-result.json.

- 45-Q/R processus pool-build-libtest : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/runtime-cpu-plan-result.json.

- 45-Q/R processus pool-mlx-suite : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/runtime-cpu-plan-result.json.

**POOL04 CPUv1 terminé avantGPU.** CPUfullsuite/buildCLI56,36s/buildlibtest67,85s/MLXfullsuite104,11s terminés/joints/0Swapout,logs pool-*-suite.log et runtime-cpu-plan-result.json. ClippystrictCPU/MLXpassent(aprèsgatingdesmodulesMLXhorsbuildCPU),aucunGPUencorelancé. Prototypesappdefautoff,binaireARCnouveaupasencorequalifié. Slotdestinations<=2543 etremappinguniformeKani passent7/7covers,bornearithmétiquetoususize ; paspreuveGPU. VraipremierfillglobalARC+publish/invalidateavec2544slots,symboliquesu8layer/u16id,sansassume,unwind2546 :timeout90s/tousjoints/nonvérifié, preuveentièrecache nonétablie. Harnaisétatscompletslongsplacéssouscfg(kani,test) pournepasfairependrelasuiteKanicourteCI ; commandesciblées explicitesàconserver, aucunstub/réductiondedomaine.

**ARC03 scoreslogiquesclos, décisionTPSouverte.** currentreconstruction60912appels/609120paires(slot,hit) physiquesexactes sur3phases×2prompts. ARCMANdecode19477/19461/19477 vs18212/18260/18412(+5,78..6,95%lectures),HOLD20146×3vs19694/19626/19685(+2,30..2,65%). Banques3174942528Bconstantes,ghostpayload0,stockagemétadonnéesVecs290432Baprèschaqueprompt(niRAMprocessusniallocationMetal). AucunrejetTPSfondésurcesjobs ; port04enpréparationpourvraiA/U/C. ARCmutantadaptpB1détecté/restauréexact ; auditétestsétatsratio/clamp/tie/scans et8192réservations, CLOCK8192contreoracledéfilerotative completpasse.

AprèsCPUv1 : ajoutseulementtestsphysiquesassertionHotencorependingàdébutI/Oetparitédelasortieétrangèrepending,testPythoncap2544/garde2545,spécificationsKani lourdesisoléesharness tests. Aucune arithmétiqueproductionchangéeparcesajouts. Profilageparseracceptecapacitéphysique2544sansélargir512IDsexperts. Rebuildlibtest/CLI finauxetKaniFFIréelavantGPU, sourceidentitésàgelerensuite ; pasdevitesseprétendue.

- 45-Q/R processus pool-kani-mlx : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/runtime-final-cpu-plan-result.json.

- 45-Q/R processus pool-final-libtest : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/runtime-final-cpu-plan-result.json.

- 45-Q/R processus pool-final-cli : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/runtime-final-cpu-plan-result.json.

**POOL04 sources/binaires finaux figés avantpremierGPU.** KaniFFIréel sharedbank tenté5,36s :ICEintrinsics243/exit1avantobligations,NONVÉRIFIÉ ; physique encoreàexécuter. Libtestfinal17fcdf66(68,19s),CLI934164bd(55,87s),baselineA a60eb4ad ; identitépool-identity-v1.json contientles sourcesnatives/scriptsrequis. 266Pythonpassent2,87s ; fmt/ClippystrictCPU+MLXpassent. CPUfull254passés8ignorés,MLXfull290passés172ignorés(physiquesàsélectionnerexplicitement). Aucuncompiler/proveur/inférenceconcurrent identifié,secteur100%,admissionfree+file>=8,5Go ; premièreancreGPU04danspool-gpu-anchor.json,cumul0Swapout/Swapin<=256Mio. Premièrepréparationancreavecpython3système3.9échouesurannotationdict|None,aucuneancre/aucunGPUcréé ; lancementmanquantancreéchoueavantinférence,aussiarchivé. Relancecorrecteinterpréteurvenv3.12ci-dessus,aucundégâtsmesureniancienrésultatsupprimé.

Qualitéconcrète :2physiquesbornes16projections+48masques/runtime2politiques+Hotpending+échec,puistestsindépendantsmodèle/composants/paires/MTP/DFlash36préfixespourUetC(10tests),toussolo/exacts/0ignoré/nonvides,pool-micro-quality-plan.json/pool-model-quality-plan.json. Modesexplicitesoff/uniform/arc ; aucunSIMD. Pasdevitesseavantcescontrôlesetbridge17MAIN/HOLDgoldenexterne. Aucunappinstall/publication.

- 45-Q/R processus pool-edges : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-micro-quality-plan-result.json.

- 45-Q/R processus pool-runtime : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-micro-quality-plan-result.json.

**POOL04 premiers tests GPU physiques réussis, 29 octobre.** Les deux sélections exactes passent chacune 1 test/0 échec/0 ignoré : bornes des banques 1,94 s (16 projections EXL3 et 48 masques FP16/FP32, lignes 1/2/4/8, slots 512/2543, capacité 2544, égalité exacte avec banque53), puis runtime MoE 1,40 s (Uniform/ARC, namespaces0/47, Hot encore pending au démarrage I/O, consommateur étranger en vol, erreur et récupération exactes). Sorties non vides/finies ; tous processus joints, zéro nouvelle écriture swap depuis l’ancre04-w1. Preuves pool-micro-quality-plan-result.json et logs pool-edges/pool-runtime. Aucun débit encore mesuré. La qualité modèle U/C préenregistrée (10 tests indépendants, paires, MTP et DFlash) est l’étape suivante ; sources/binaires V1 inchangés.

- 45-Q/R processus pool-uniform-oracle : **failed_or_interrupted**, joint=True ; docs/measurements/issue58-20261029/pool-model-quality-plan-result.json.

**POOL04 admission modèle interrompue avant GPU.** Le premier contrôle U-oracle est arrêté AVANT création du processus : free+file=7 815 446 528 B, sous8 500 000 000 B. Aucun PID de modèle, aucun test modèle ni vitesse exécuté ; résultat/runner conservés sous admission-pool-model-quality-*. L’utilisateur libère de la RAM. Reprise autorisée du même plan/sources/binaires/ancre si gardes cumulées toujours valides ; sinon consigner la cause sans effacer cette interruption. Préparation CPU seule du driver bridge17/128 réutilisant benchmark-flash-bridge ; contrôler FNV des IDs externes, préfixe texte17/nonvide et texte128 exact, rapport échoué et processus joints sur erreur. Nouveaux scripts d’artefact ajoutés à une identité distincte sans modifier les sources natives figées. Tests déterministes de ces gardes et tentative CrossHair (déjà absent) avant leur exécution physique.

**POOL04 préparation des mesures terminée, GPU modèle toujours non lancé.** Driver pool-speed-driver.py réutilise le vrai benchmark bridge ; oracles externes128 tokens et FNV17 confirmé par les anciennes captures natives A/B/C (4b46ba2824c9f47c MAIN), texte nonvide/préfixe17 et texte128 exact, footprint/lifetimepeak<12Go. Tests driver+runner78 passent (5,76s), puis mutation supprimant le contrôle hash détectée par les tests (2 échecs attendus), source restaurée bitexact et12tests driver repassent. Ruff/format passent ; CrossHair tenté : module absent, vérification symbolique NON EXÉCUTÉE. CI PR/main couvre ces tests ; YAML parse,3jobs ; CI distante non exécutée pour cet arbre local non publié.

Matrice figée pool-bridge17-plan.json (6 processus A/U/C×MAIN/HOLD, chacun1chauffe+1mesure), puis pool-speed128-plan.json (A-U-C-C-U-A×2prompts,12processus,36mesures+12chauffes), identité pool-identity-v1-speed.json inclut driver/configs/golden/workflow/tests. Comparer A→U (banques) puis U→C (politique), A→C (total), sans addition de pourcentages. Pas de vitesse avant qualité modèle ; aucune de ces18commandes n’est lancée.

Audit statique en attendant mémoire : 7allocations Metal communes à la création, vues des48couches par clonage de handles, pas copie de banques par token ; seulement maps512 et métadonnées CPU. Drain global explicite après readback routes/avantreserve, ajouté aux gardes de consommateurs par couche ; sa durée exclusive GPU reste non mesurée. Erreurs fill_many drainent déjà Hot avant retour et invalidation RAII, pas de défaut concret constaté dans cette branche. ARC utilise recherches VecDeque et scan2544 pour resident_map/free slot : coût CPU potentiel, pas encore chronométré, à vérifier dans l’audit si C déçoit avant tout rejet. Capacité logiqueU53 préserve les cohortes existantes, C2544 peut éviter leur fractionnement ; numériquement à qualifier avec les10tests modèle prévus. Aucun changement des kernels/arithmetic EXL3, aucun défaut de perf affirmé sans mesure. État04 : microqualité validée, modèle/bridge/débit en attente de marge RAM ; aucun modèle/proveur/compileur actif.

**POOL04 reprise après interruption utilisateur, 29 octobre.** Aucun processus GPU/compilation/proveur actif ; sourcesV1 exactes, secteur100%, nouvelle disponibilité free+file=9 001 369 600 B ≥8,5Go. Swapouts8597703pages inchangés depuis04-w1 ; Swapins3277201pages (hausse4543pages=74 432 512B <256Mio). Admission antérieure archivée, même plan10qualités U/C et même ancre cumulative repris sans changement de protocole ou de source. Modèle complet puis bridge17 puis vitesse128, sous gardes inchangées.

Reprise04 : le superviseur refuse de réutiliser le nom du rapport d’admission existant avant tout démarrage. Aucun résultat écrasé, aucun GPU lancé. Plan strictement identique copié sous pool-model-quality-resume1-plan.json pour rapport distinct ; ancien résultat en place, refus conservé pool-model-quality-resume-overwrite-refused.log. Aucun paramètre modifié.

- 45-Q/R processus pool-uniform-oracle : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-model-quality-resume1-plan-result.json.

- 45-Q/R processus pool-uniform-components : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-model-quality-resume1-plan-result.json.

- 45-Q/R processus pool-uniform-pairs : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-model-quality-resume1-plan-result.json.

- 45-Q/R processus pool-uniform-mtp : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-model-quality-resume1-plan-result.json.

- 45-Q/R processus pool-uniform-dflash : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-model-quality-resume1-plan-result.json.

- 45-Q/R processus pool-arc-oracle : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-model-quality-resume1-plan-result.json.

- 45-Q/R processus pool-arc-components : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-model-quality-resume1-plan-result.json.

- 45-Q/R processus pool-arc-pairs : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-model-quality-resume1-plan-result.json.

- 45-Q/R processus pool-arc-mtp : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-model-quality-resume1-plan-result.json.

- 45-Q/R processus pool-arc-dflash : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-model-quality-resume1-plan-result.json.

**POOL04 qualité modèle physique terminée : 10/10 réussis avant vitesse.** U et C passent chacun oracle indépendant5positions/248320logits et étatsGDN, composants, paires de vérification, séquence MTP cible+tête, DFlash captures et36préfixes largeurs1..8/commit/états/logits complets. Chaque sélection exacte1passé/0échec/0ignoré, sorties nonvides/finies selon assertions ; tous10processus joints, zéro Swapout depuis04-w1. Oracle indépendant utilise ses tolérances explicites (logits0,003, composants0,005, captures0,004), étatsGDN bitexact et comparaisons sérialisées/paires/MTP/DFlash bitexact selon tests : ne pas confondre ces contrats ni prétendre tous les futurs tokens prouvés. Preuves pool-model-quality-resume1-plan-result.json, logs individuels et pool-model-quality-inspection.json. Aucun gain vitesse encore établi. Passage au bridge17 A/U/C MAIN/HOLD préenregistré, même ancre/sources et3Gio.

- 45-Q/R processus pool-17-MAIN-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-bridge17-plan-result.json.

Précision contrat qualité04 après inspection directe : le test trajectoire vérifie EN PLUS du résumé de tolérance l’égalité bit à bit des248320logits FP32 à chacune des5positions, les étatsGDN bitexact et les routes exactes. Le check final de logits est0,01 avant cette égalité,0,003 concerne les entrées de trace hors couches ; la formulation précédente «logits0,003» était trop imprécise. Les composants/captures gardent leurs tolérances0,005/0,004 et les assertions exactes explicitement présentes. Aucune modification/test relancé pour cette correction descriptive.

- 45-Q/R processus pool-17-MAIN-2-U : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-bridge17-plan-result.json.

- 45-Q/R processus pool-17-MAIN-3-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-bridge17-plan-result.json.

- 45-Q/R processus pool-17-HOLD-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-bridge17-plan-result.json.

- 45-Q/R processus pool-17-HOLD-2-U : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-bridge17-plan-result.json.

- 45-Q/R processus pool-17-HOLD-3-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-bridge17-plan-result.json.

**POOL04 bridge17 réel réussi sur les6processus.** A/U/C×MAIN/HOLD passent tokens17/16decode, FNV externe et texte nonvide préfixe du golden128, compteurs/modes/temps/footprints valides. Chacun1chauffe+1mesure, rapports validated, enfants/lecteurs et superviseurs joints,0nouveauSwapout cumulatif. Preuves pool-bridge17-plan-result.json, pool-bridge17-inspection.json et rapports individuels. Les petits chronos17 ne servent pas à décider d’un gain. Qualité préalable donc passée ; lancement matrice128 alternée A-U-C-C-U-A pour chacunMAIN/HOLD, mêmes3Gio/Hot/Wide/Unique/4lecteurs/lookahead0/allocator64/40ops40MB,36mesures+12chauffes, sources/binairesV1/ancre04-w1 inchangés. Aucun MTP/DFlash chrono avant un signal utile AR.

- 45-Q/R processus pool-128-MAIN-1-A : **failed_or_interrupted**, joint=True ; docs/measurements/issue58-20261029/pool-speed128-plan-result.json.

**POOL04 vitesse128 interrompue sur A avant première mesure.** Série pool-speed128-plan-result.json : premierprocessusbaselineA seul,43,03s puis8pages×16384=131072B (128Kio) nouvelles écritures swap système. Garde stricte déclenchée, processusgroup arrêté/joint(exit−15), aucun autre moteur/proveur/compileur actif aprèsnettoyage. Une chauffe128 a terminé et validé goldenexterne (9,753tok/sdecode,13,021s,87prompt/127decode,empreinte7,156Go) ; **0mesure**,5brasMAINet6HOLD NONLANCÉS. Rapportbridge incomplete conservé ; ne pas transformer cette chauffe en référence mesurée ni conclure surU/C. Swapins cumulés75 612 160B<256Mio ; Swapout ancre04-w1 désormaisdépassé. Cette ancre est close,nepasla remplacer silencieusement ni reprendre des mesures propres sous elle.

Lecturediagnostique : modèleA7,156Gofootprint et~2,191Gocompressionlogiqueaprèschauffe, souslesplafondsprocessus ; lecompteurSwapoutestglobaletsapuissance131072Bnepeutpasêtreattribuéeaucachepartagé(aucunU/Cchrono lancé). L’utilisateur libère de nouveau de la RAM aprèsdemande de fermerBrave/Deezer pendantcampagne. Nouvelle série de validation128 autorisée aprèscechangementexterne documenté, mêmesourcesV1/matriceA-U-C-C-U-A/3Gio/36mesures+12chauffes, nouvelleancre04-w2distincte,0nouveauSwapout, gardes/processusinchangés. Conserverqualités10+bridge6déjàpasséesavantécriture ; nepaslesrelancer sanschangementcode. État : qualitévalidée, TPSnonconcluant/interrompu, aucunmodèleactif ; nouvelancresetmatrice128pasencorecréés/lancés.

**POOL04-w2 démarrage après libération RAM observée.** Plusieurs gros processus Brave/Deezer ont disparu du haut RSS, free+file remonté de7,815Go à13777256448B, compresseur3068706816B. Nouvelle ancre distincte pool-gpu-anchor-w2.json : Swapouts=140864897024B, Swapins=53695807488B ; secteur100%. Ancienne04-w1 close/131072Bécritureconservée, aucun résultat déclaré effacé. Même matrice128/qualitédéjàpassée/sourceV1/binaire934164/a60/3Gio,0nouvelleécrituresous04-w2, pas de relâchement de garde. Plan pool-speed128-w2-plan.json, identité pool-identity-v1-speed-w2.json.

- 45-Q/R processus pool-128-MAIN-1-A-w2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-speed128-w2-plan-result.json.

- 45-Q/R processus pool-128-MAIN-2-U-w2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-speed128-w2-plan-result.json.

- 45-Q/R processus pool-128-MAIN-3-C-w2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-speed128-w2-plan-result.json.

- 45-Q/R processus pool-128-MAIN-4-C-w2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-speed128-w2-plan-result.json.

- 45-Q/R processus pool-128-MAIN-5-U-w2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-speed128-w2-plan-result.json.

### TENSORPOOL-04-AUDIT — préenregistrement conditionnel, avant diagnostic

Les deux premiers processusC surMAIN ont chacun3mesures cohérentes autour10,38tok/s, souspremiersA/U ; campagne128encours, ne pas conclure/rejeter. Aprèsfin des12processus seulement, si l’écartdéfavorable seconfirme, auditer adaptation aveclesbinairesV1 existants, aucun nouveaucodekernelnipolitique. Nouveau motif : mesurer les coûts réels de ARC/banques/barrières, jamais chronométrés sous ce port, conformémentAGENTS11.

Matrice diagnosticMAIN : (1) 3processus `flash_light_profile_preserves_natural_decode` enoff/uniform/arc, mêmes3Gio etoptions, chaqueprocessus2phases64tokens (chauffe+diagnostic) ; sorties64IDs exactscontre128goldenexterne/textepréfixe/nonvide,248320logitsfinis,empreinte<12Go. **Limitepréenregistrée** : ce harnaispréremplitserial1token contrairementbridgechunk8, donc sesTPSnevalidentpasledébitrelease ; lescompteursI/Oetroute/fill/importCPU serventaucoûtdesappelsréels. A0=nouveaulibtestV1modeoff, contrôlemêmeinstrumentation, pasnouvellebaselineCLIrelease. (2) 2processus `flash_detailed_profile_preserves_full_outputs_and_states` U/C, kindquality17/4phases, préfillchunks8. Exiger4summaries, tokens/texte et248320logits+étatsfinauxexactsinternes, oraclegoldenexterne, parsercap2544, profilsroute/bank/Hot/Cold/fills etleases. Mesurershared_pool_previous_consumers_wait etduréeshostnombre/taillescohortes ; scopesinclusifsnonadditifs, aucunGPUidle exclusif oulecturephysiqueSSDprétendu. RecouperI/Ologiqueutile/masquée sansaddition wallspans.

Même ancre04-w2/secteur/quiet/0Swapout/Swapin<=256Mio/RSS10Gio/footprint12Go, sélectionsexactes1passé0ignoré, délais300/600s, tousprocessusjoints. Résultatsauditsdistinguésdelavitesse. Siuncoûtd’adaptationconcretdominantesttrouvé, corrigeretpréenregistrerseulementcontrôlesaffectésavantnouvellemesure ; nepasretirercandidat surseule régression. PréparationdesplansseulependantGPUrelease, aucuncompiler/proveur/secondmodèleconcurrent.

- 45-Q/R processus pool-128-MAIN-6-A-w2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-speed128-w2-plan-result.json.

- 45-Q/R processus pool-128-HOLD-1-A-w2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-speed128-w2-plan-result.json.

**POOL04-w2 MAIN terminé, HOLD encours.** 6processusMAIN/18mesures+6chauffes joints, goldenexternevalidé/0Swapout. Agrégé127tokens/tempsdecode : A=10.7033tok/s, U=10.7658tok/s, C=10.3304tok/s ; comparaisonC/A=-3.485%, C/U=-4.044%. ContrôleA dérive entre début/fin (plage[10.310271310240019, 10.867745826148472]), nepasqualifierunpetitgainUcommeétabli. Bruts et calcul pool-speed128-MAIN-partial-inspection.json ; HOLDnonterminé, décisiontoujoursouverte/auditpréenregistrépasencorelancé.

- 45-Q/R processus pool-128-HOLD-2-U-w2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-speed128-w2-plan-result.json.

- 45-Q/R processus pool-128-HOLD-3-C-w2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-speed128-w2-plan-result.json.

- 45-Q/R processus pool-128-HOLD-4-C-w2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-speed128-w2-plan-result.json.

- 45-Q/R processus pool-128-HOLD-5-U-w2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-speed128-w2-plan-result.json.

- 45-Q/R processus pool-128-HOLD-6-A-w2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-speed128-w2-plan-result.json.

**POOL04-w2 release128 terminé, avant audit.** 12processus/36mesures+12chauffes validésgoldenexterne128/127decode, tousjoints,0nouveauSwapout sous04-w2. Donnéescomplètes/footprints/dérive/agrégationtokens÷temps dans pool-speed128-w2-inspection.json. MAIN A=10.70334tok/s, U=10.76577tok/s, C=10.33036tok/s ; C/A=-3.485%, C/U=-4.044%, U/A=0.583%. HOLD A=10.58490tok/s, U=10.66413tok/s, C=10.35785tok/s ; C/A=-2.145%, C/U=-2.872%, U/A=0.748%. PasdegainARC, petitdeltabanquespartagéesnonétablivuplages/retourscontrôles ; aucunretraitencore. ConditionAUDITpréenregistréeatteinte : lancerles5diagnosticsMAINsoloavecmêmesbinaires/ancre04-w2, pasdecompiler/proveurconcurrent ; pasdeMTP/DFperformance caraucunbrasARqualifiégagnant.

- 45-Q/R processus pool-audit-light-off : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-audit-plan-result.json.

- 45-Q/R processus pool-audit-light-uniform : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-audit-plan-result.json.

- 45-Q/R processus pool-audit-light-arc : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-audit-plan-result.json.

- 45-Q/R processus pool-audit-detail-uniform : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-audit-plan-result.json.

- 45-Q/R processus pool-audit-detail-arc : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/pool-audit-plan-result.json.

**POOL04 audit terminé avant décision, 29 octobre.** Cinq diagnostics physiques réussis/5tests exacts1passé0échec0ignoré, tousjoints/0Swapout04-w2 ; sorties64IDs/textespréfixes externesvalidées(light), qualité17×4phases/248320logits+étatsfinauxinternesbitexacts etgoldenexterne(detail), parseur/signatures/jobs/compteurs contrôlés. pool-audit-light-inspection.json et pool-audit-detail-inspection.json, analyses/csvU/C.

Coûts observés diagnosticlight MAIN63decode : reserve/importCPU off0,1103ms/token,U0,1161,C0,6633 ; jobslogiquesoff/U9207,C10115(+9,862%) ; fillwall inclusifoff26,833,U27,964,C30,752ms/token (nonadditifs/GPUHotmasqué, pasNVMephysique). Diagnosticdetail17 : attenteconsommateursglobaleU0,02427/C0,01873ms/token ; host-selfrouter(incluantmapCPUetbookkeepingnonenfants)U0,12153/C0,15525ms/token ; MoEhost-selfU0,40452/C1,00533ms/token. CesclocksdiagnosticsnesontpasdesmesuresGPUidleexclusives et neconstituentpasuneprévision causalerigoureusedugainrelease.

**Correction d’interprétation de formes** : APIpréfillARreçoit bienchunks8(HEADONLY), maisforward_tokensappelleforward_innerscalairepourchaquetoken ; les4176callsMoE87×48destracesU/Cconfirmentrows1. La capacitéC2544 ne modifie donc PAS lescohortes dupréfillARactuel ; sonintérêtmultilignesconcerneMTP/DF, numériquementqualifiésmaisnonchronométrés. Le lightprofil appelleserialforwardavecheadàchaquetoken contrairementAPIchunks8quiomettêtesinutiles ; comparaisonTPSlight/releaseinterdite. HistoriqueP01B-R2 relu : vrai layer-major/batchingdéjàqualifiénumériquement puisretiré àlademandeutilisateur pourdecodedégradé(−3,41..−4,56%) malgréTTFTmeilleur. Ne pas annoncer cettevoiecommeuneidéeneuveni larelancerinchangée.

Audit adaptation : mêmes7banques,allocation3 174 942 528B,poids/dtypes/masques/kernels/sourcesfigés, aucunfallbackcaché ; routage/cohortesréellesidentifiés, ready/pending/IOdirect4workers/consommateurs/récupérationexercés. Aucunbugconcretdebranchement/copie/arrondi/synchronisationcoûteuseobservé. ARC àrechercheslinéairesajoute~0,55ms/tokenCPUdanslight ; uneversionindexéeO(1)resteNONMESURÉE, nepasgénéraliserlerejetàtoutARC/TensorFold. L’augmentation dechargements etfillcoïncideavecledéficitrelease ; causephysiqueexclusive nonprouvée.

**Décision POOL04 : adaptation actuelle rejetée APRÈS audit**, Ubanquesseulesnonconcluant(+0,58/+0,75%decode,préfill+0,34/−0,94%), ARCaucungain(−3,48/−2,15%decode,préfill−1,58/−2,27%). PasdepromotionMTP/DFperformances(appeligibilitéARsansgagnant), pasd’appmodifiée/push. Archiverles sourcesV1/identités/bruts avant retrait des seuls branchements runtime du pool ; conserverreplaysCPU/ARC, tests/scripts devalidation etparsercompatibletracesarchivées2544. Restaurerles5sourcesnativesexactesavantpool(lib/flash_support/qwen4/ssd_moe/linear), remettreKey+ARCofflineetgarderharnaislongs horssuitecourte, retirerharnessCIuniformslotabsent. SIMDresteisolénonqualifié,pasréintroduit. Contrôlesfinaux prévus : fmt/ClippystrictCPU+mlxchat,buildCLIréel,suitesCPUetMLX,testsPythonaffectés/YAML, tentativeKanicibléedestinationsfinales512 ; comparer empreinteCLIa60 siidentique, sinoninspecterdiffavantqualifier. Sourcesprécédentesetmodificationslocalespréexistantespréservées. Clôtureensuite, puisissue59 selonlademandeutilisateur.

Clôture04 avec sous-agents demandés : retraite ciblée des5sourcesruntime par un agent, audit numérique/conditions indépendant par un autre ; root conserve journal/CI/contrôles. Harnaisoffline LFU/CLOCK pooled_reservations_keep_batch_slots_distinct_and_bounded (deux anciens timeouts150s) etARCdeuxbatches(cfgkani) restent disponibles souscfg(all(kani,test)), horssuitecourteCI ; aucun domaine/assertion réduit. HarnaisuniformslotruntimeabsentretiréCI, replayCPU/ARCettestsdegardesconservés. Vérifications finales après restauration seulement, aucunGPUconcurrent.

- 45-Q/R processus retired-kani-slot : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/retirement-cpu-plan-result.json.

Audit indépendant sous-agent : recalcul des12rapportsbruts/36+12générations et91sourcesarchivées conforme aux chiffres/décision ; aucun défaut concret de câblage observé. Précision terminologique : les0,663ms/token sont un chronomètre **hôte réserve/import**, incluant d’éventuels désordonnancements OS, pas une mesure exclusive deCPUactif. Même réserve pour«host-self»destraces. Agentretrait confirme les5sourcesruntimebyteidentiquesauxsauvegardes etseuls2gatesproofchangésdansoffline ; aucunpoolruntime restant, SIMDnonréintroduit. Workflowcandidat reconstituéavantretraitàpartirdulignageexact,empreinteégaleàidentitéfigée, conservé retired-runtime-v1-workflow.yml. VérificationsfinalesCPU/Kani/build/MLX/ClippyetPython encours, pasd’inférenceGPU.

- 45-Q/R processus retired-cpu-suite : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/retirement-cpu-plan-result.json.

- 45-Q/R processus retired-build-cli : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/retirement-cpu-plan-result.json.

**POOL04 retrait : premiers contrôles finaux inspectés.** Kani ciblé réel slotsfinaux0..511 :0/228obligationséchouées(1inatteignable),2/2covers,6,20ssuperviseur ; paspreuveGPU/IOphysique/concurrence. SuiteCPU252passés/0échec/8ignorés,110,92scompilationcomprise ; buildCLI57,36s et empreinte **a60eb4ada3a948110fc057d9551032b6d03598ab404201145f5a5410f26f8e75**, byteidentiqueàbaselineavantPOOL04. 344Pythonpassés/0ignoré17,09s, Ruffformat/lint/py_compile/YAMLPR+mainpassent, rapports retirement-python-inspection.json etlogs ; CI distante nonexécutée pourarbrelocal. SuiteMLX/Clippy/fmt finaux encoreencours, aucunGPUmodèle/proveurconcurrent àcettephase. Ne pasannoncerclôturecomplèteavantcesrésultats.

- 45-Q/R processus retired-mlx-suite : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/retirement-cpu-plan-result.json.

- 45-Q/R processus retired-clippy-cpu : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/retirement-cpu-plan-result.json.

- 45-Q/R processus retired-clippy-mlx : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/retirement-cpu-plan-result.json.

- 45-Q/R processus retired-fmt : **completed_expected_outcome**, joint=True ; docs/measurements/issue58-20261029/retirement-cpu-plan-result.json.

**POOL04 CLOS — retrait final vérifié, aucun essai04encours.** Tous7contrôlesfinaux terminés/joints/0échec : Kani ciblé6,20s(228obligations/0échec/1inatteignable/2covers),CPU252passés8ignorés110,92s,CLI57,36s,MLX288passés170ignorés172,44s,ClippystrictCPU2,76s/MLX8,24s,fmtpassé.344Python/0ignoré+Ruff+YAMLpassent ; diffcheckpasse. **CLI final a60eb4ad… byteidentiqueàbaselinephysiquementmesurée**, doncaucunGPUdeconfirmationinutilepourcebinaireinchangé ; lesmodèlesGPUignorésdelasuitefinalerestentexplicitementnonrelancés. Sourcesexactes/binaire/compteursdansretirement-final-state.json, décisionruntime-retirement.json. Sourceprototype934164et91fichiersarchivés, brutsnégatifsconservés, aucunpush/appinstall/release. ReplaysCPU/ARC,scriptsetgardesdestraces2544conservés ; paspoolruntimegagnantintroduit. Kaniétatscachecomplets/FFIMLXnonvérifiés(timeout/ICE)etCrossHairabsentconservés ; paspreuvecomplètemoteur/Metal/concurrence. SIMD01resteisolé/nonqualifiéetnonlancéGPU, prochaineprioritéutilisateurissue59.
