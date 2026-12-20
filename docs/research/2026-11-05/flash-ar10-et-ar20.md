# Flash · AR10 et AR20 — 2026-11-05

[Journal du mois](../2026-11.md) · [Recherches](../README.md)

## AR10-RESEARCH-20261105 — préenregistrement avant recherche

Nouvelle demande : rechercher au moins dix autres optimisations à fort potentiel dans les mêmes cinq projets (Strata, oMLX, MLX-LM, llama.cpp, TensorFold), puis les tester. Le potentiel guide la sélection, aucun « gros boost » n'est garanti avant mesure. Base source8c13e9229b6cc6400dc93e2c1e1c0062c4770f6d/PR130, compute4771b20d ; L1+MoE différé ON exactM5, quatre dernières et quatre anciennes options OFF. Les cinq pistes UAR précédentes sont closes et ne seront pas revendues comme nouvelles. Les expériences historiques restent opposables : raison nouvelle explicite nécessaire pour reprise. Toujours AR Flash Next/EXL3, sans MTP/DFlash, sans P04 ni encodeur expert annulé ; pas de retest L3/L5 demandé précédemment exclu. Poids et checkout original conservés.

Phase1 source seulement, avant tout prototype : vérifier les HEADs officiels actuels, lire les callers réels et les rapports négatifs pertinents, trouver au moins dix mécanismes distincts absents/incomplètement adaptés au moteur natif, relier chacun à une opportunité du profil et à un oracle indépendant. Audits parallèles Strata/SSD/cache et MoE ; oMLX/MLX-LM GDN/attention/dispatch ; llama.cpp/TensorFold kernels/banks/Metal. Root vérifie profil/code EXL3 et dédoublonne les idées. Rejeter la fausse nouveauté, les réglages ne concernant que batching/préfill/spec et les gains amont incompatibles avec M5/EXL3. Conserver aussi les conclusions d'inapplicabilité, sans les compter comme tests réussis.

Phase2 après matrice préenregistrée par candidat : petits prototypes, mêmes mathématiques/qualité avant vitesse, contrôles indispensables et fixtures existantes ; microbench après oracle composant, modèle/CLI avant vitesse modèle ; Kani sur helpers Rust réels et limites Metal explicites. Mesures courtes32tokens, L1+MoE comme référence acceptée, une compilation commune lorsque possible ; un modèle GPU à la fois, aucun compilateur/proveur/autre inférence pendant GPU, aucun arrêt swap. Prévoir contrôle frais, warmup, ordre et répétitions proportionnés, petits ensembles compatibles comparés à référence fixe plutôt que campagnes complètes par détail. Pas d'addition de pourcentages, pas de seuil individuel ou preuve de boost par retrait de garde. Publication en PR des résultats qualifiés selon autorisation persistante, sans merge/app/release. État RECHERCHE EN COURS, aucun nouvel essai GPU/prototype commencé sous cette entrée.

AR10-BASELINE-PROFILE-01 — avant mesure diagnostique : le profil précédent était antérieur à MoE différé ; nouvelle raison explicite = moteur accepté PR130 et frontièreCPU/GPU déplacée. Une seule répétition native8 (8tokens/7decode, pasbenchmarkvitesse), binairelibtestgelé543db49e/source4771+docs8c13, modèle65c89531/EXL3avg2.05/M5-24GiB/ctx4096/cache3GiB/4readers/depth0/prefixOFF ; toutesvariablesoptimisationnative ABSENTES, L1+MoEdéfautsON/autresOFF. Réutiliser oracleinitial84états/logits etcontinuation intégrés, compteurs238triples14doubles/336MoEwaits etascendancecorrigée ; untestRustexplicitenonvide/timeout180/join complet. Objectif : hiérarchieactuellecomposites/allocations/SSD, pasperkernel/deviceidle ougainprédit ; horlogesCPU/GPU nonalignées/intervalsnonadditifs. Aucunbuild/proof/autreinférence ; agentslectureprimaireseule, pasclone/compilation. Logs/JSONbrutgzip/SHA et conditions dans docs/measurements/flash-ar10-20261105/profile ; noter échec/interruption, jamaisrelancer silencieusement. ÉtatENCOURS.

AR10-BASELINE-PROFILE-01 validated_diagnostic_only joined=True parity=True

AR10-RESEARCH CLOS : treizemécanismessources distincts dédoublonnés (GUfinishpaired/upfinish variantesd'unmêmeessai), matricepréprototype12IDsA01–A12 conservée docs/measurements/flash-ar10-20261105/matrix.md. Leprofilcourant543lib/passé : row137.134ms, waitcentral71.231/MoE8.415msinclusifs ; compositesGPU MoE35.073/HC-GDN18.001/HC-route8.801ms/row, nonadditifs/aucuntempsrécupérablepromis ;1097records et51batchesà1miss, profil41.80snonbenchmark. AncienneshistoiresNT2guardrésidentK3/4,scratchrouté,T04/17/25/POOL04/73 relues. NouveauconstatA02 : NT2défautn'aJAMAISciblélesrecordsroutésK2, from_backing nt=1 etPSOfixedK2NT1 ; ajouterdeuxPSOfixedNT2 sansperdreconstantes, testerGU/down/bothcommeUNmécanisme. Matrice12préenregistrée AVANT toutprototypeexécutable, qualité/micro/modèle/vitesse etlimites parID ; aucun«10grosboosts»promisavantmesure. RechercheprimaireStrata/oMLX/MLX-LM/llama/TensorFoldHEADsépinglés, troisnotesconcrètes. LestrèsgrandesfusionsA06/A07ontprioritésourceetobligationspropres ; ellesnepeuventpascomptercommevalidéessiellesfallbackoudivergent. SourceCPUseulementmaintenantautoriséeparlot, GPU/builds/proofcoordonnésparrootuniquement, prototypestousOFF. Aucuneautreinférenceactiveaprèsprofil, tousgroupesjoints.

AR10-A01/02/03/04/05/06/07/08/09/10/11/12 — états PRÉENREGISTRÉS/EN COURS pourprototypesbornésdécritsdanslamatrice. RéférencecommuneacceptéeMoE+L1PR130, conditionsetprotocolematrice ; chaqueamendementdeforme/algorithmeexigeajoutavantessai, résultatsqualité/perf/intégrationséparés, nepasrépéterdesgatesinchangés. Comptelesdouzeidentifiantscommehypothèsesdistinctes, pascommegainsétablis.

AR10 A10 source variant before code : joint a/b only, two fresh zero-offset48Half outputs, group0..11a/group12..23b remap to canonical GEMV localgroup. No cast fusion, weights concat, new FMA/tree, allocations saved or input reorder. StrictOFF/M5 flag MLXL3_NATIVE_GDN_JOINT_AB, privateF32/nontrace guard reused. Root will compile/prove common batch; noGPU/build/prover here.

AR10 A08 source variant before code : fuse Q24/K2 norm+RoPE only, retain materialized Half norms in threadgroup memory, same local32-lane reduction/contractoff normalization and default RoPE expression scopes. Separate zero-offset query/key outputs; existing KVblit/COW untouched. Publictrace/F16 fallbacklegacy. Flag MLXL3_NATIVE_QSA_PREPARE OFFexactM5; no append/directKVvariant bundled.

AR10 A09 source variant before code : one-pass/dense/keys1..1023/F32/private nontrace only, clonecanonicalqsa_attention body/traversal/reductions unchanged and appendliteralHalfstore→hc_sigmoid→Halfmultiply at finalwrite. Two-pass/sparse/trace/publicF16 fallbacklegacy. FlagMLXL3_NATIVE_QSA_GATEOFFexactM5, independentofprepare. No tunedpartition/softmax/math change.

AR10 A07 exact source amendment BEFORE whole-body adapter : one512-threadCTApervaluehead; SG0/1/2 computeq/k/v prework with exactnativeHalfconv/L2 materializations, Q/Khistorywrittenonlyhv%3==0, Vhistoryunique. Canonicalgated_delta_packed body retainedvia LOCAL_QKV pointeradapter (suppressT1TGpointeradvanceonly), not a handwritten reduction. SG0 performs canonicalF32norm+T17gate afterHalfdelta inTG. Public/trace/nonF32 orpipeline<512threads fallbacklegacy. FlagMLXL3_NATIVE_GDN_WHOLE OFFexactM5; actualcounter36/modelrequired. Existing API/newFrameownership unchanged; no debuggeroutputorsnapshotaliasing inproduction. Source-only; compile/CPUproof/GPU pendingparentgrant.

AR10 A07/A08/A09/A10 SOURCE READY : A10fb6962b1/A08e892706f/A09ca8313ba etwholeA07 preparedwithsamecanonicalpackedheader math (onlyLOCAL_QKVpointerorigins/T1pointeradvancebranch). Wholeguardactualsimd32/threads>=512, privateF32/nontrace; state/historyoutputs freshdistinctfromsavedframes. Components ignoredpendingGPU : jointa/b2cases192Half ;QKprepare4positions26624Half ;gate3contexts18432Half ;whole2initial/recurrentsteps1572864F32state/61440Halfhistory/12288Halfgated/5120F32out andretainedprefixframes, strictactualwholeuses2. Rootcommonmodel/CLI mustexercise countersGDN36/whole36/QSAprep12/QSAgate12 on real model beforeMAIN32. NoCPUbuild/prover/GPU launchedhere; cargo fmt/gitdiffcheck onlyPASS, no numeric/performance claim. NewKanihelperharnessnames ar10_qsa_gate_requires_every_actual_short_dense_guard and ar10_whole_gdn_requires_every_real_private_capability_guard registeredCI; existingprivateF32guard/parser proofs reusableunchanged. Metal/IO/concurrency stillunverified. Status code local/source-only, flagsOFF and no push/app/merge/release.

AR10 A09 pre-build precision hardening : explicitvolatileHalf attention scalar at fusedfinalstore prevents optimizerfromelidingthecanonicalHalfmaterialization beforegate, matchingmatrixcontract. Noalgorithm/shape/treechange andnoGPU/buildhasrunhere. Sourceonlyamendmentbeforefirstqualification.
AR10-A03/A04/A05/A06 SOURCE CONTRACT before edits — isolated flash-ar10-experts@118a1b74. Four independent strict defaultOFF/exactM5 flags: MLXL3_NATIVE_EXPERT_UP_FINISH, MLXL3_NATIVE_EXPERT_GU_PREPARE, MLXL3_NATIVE_EXPERT_OUTPUT_SLAB, MLXL3_NATIVE_EXPERT_AXIS_QMV. A03 keeps the canonical up H128 and explicit half up before the unchanged half sigmoid/product; gate stays materialized. A04 uses two disjoint prepared prefixes (additional5120B/live routed expert), different Suh and explicit extents; no extra partial. A05 writes canonical down prefixes in one fresh51200B slab, keeps ten original mix bindings with byte offsets and exact reduction, no new mix arithmetic or cross-row pool. A06 will batch only each already-ready cohort using at most ten directly bound complete record buffers; no waiting to fill, no argument-buffer residency abstraction. Routed K2/Mul1/splits1 geometry only; shared/batch/other formats retain legacy. Existing APIs/standalone projections preserved. Actual selected counters, independent stock component and full-state/CLI gates planned before timing. CPU guards and checked prefix arithmetic get actual-source Kani attempts after grant; shader/Metal concurrency not proved. Source edits and fmt only authorized now; compilation/proof/GPU NOT RUN.

AR10-A03/A04 SOURCE READY (uncompiled): A03 commit46fa2b52; A04 adds the dual input kernel and explicitly addressed gate/up prepared prefixes, preserving shared partial and all canonical QMV/finishes. Physical gate now has four flag combinations ×four real records ×two strided dtypes, 81920 independent stock output words; dual prepared prefixes separately compared against canonical prepare_view with distinct Suh and poisoned output. Flags OFF and counters real; no GPU/CPU tests/proofs yet, only rustfmt/diff. Kani/prefix guards retained for common CPU grant.

AR10-A05 SOURCE READY (uncompiled): fresh slab and checked canonical route offsets wired through actual hot/cold loops and the existing ten-pointer mix, shared output and reduction untouched. Canonical slots copied into a bounded stack array before mutable plan publication; no borrow across publish or completion-order offset. Component gate adds ten reordered real expert encodes into poisoned disjoint prefixes, duplicate record identities, owner drops before commit, 25600 stock output words and actual request count; model cache/error/trace/snapshot validation awaits root common gate. Source-only fmt/diff passed, no compilation/proof/GPU or speed result.

AR10-A06 SOURCE READY (uncompiled): cohort-only compute grid, not canceled encoder reuse. Three real QMV dispatches/cohort (gate/up/down) replace3N, all preparations/finishes retain canonical kernels, A03/A04 optional composition explicit. Four K2 shape×NT1/2 PSOs each include original canonical body, direct12bindings (prepared, up to10complete record buffers, partial), expert axisZ remapped to canonical row0/split0. No wait for cohort fill, no affine conversion, no generic dimensions. Hot loop batches readyhits only; each CPU-complete cold wave publishes generation-checked records then computes that wave, unchanged demand/commit boundaries. Cohort scratch fresh bounded by10, reuses partial across GU/down with tracked hazards; possible lost overlap/CPU vectors noted, no gain inferred. Root A02 dynamicNT2 selector must be composed into axis_nt before combined tests; current source retains NT1 baseline. Actual physical gate physical_expert_axis_matches_independent_stock_and_ready_cohorts prepared:48cohorts1/2/10×stridedF16/F32×A03/A04OFF/ON,532480external stock words, ten distinct/permuted/duplicate records in poisoned slab against captured canonical branch, empty/length mismatch errors before encode, late bad destination error leaves NotEnqueued then recovery. Four actual-source CPU harnesses cover strictflag, eligibility, bounded readytable and wide checked disjointprefixes; not shader/Metal/concurrency proof. CI native Rust workflow already runs PR/main Kani inventory; new names added manifest+regression test. All source-format/diff checks only so far, GPU/proofs/builds remain NOT RUN pending root grant.

AR10-A04 QA-only amendment before execution: actual checkpoint Suh GU are not required to differ. Preserve both prefix comparisons, and add a separate guaranteed-distinct synthetic1/2 Suh oracle plus actual swapped-bindings counterexample followed by restored pass. This avoids falsely rejecting a legal identical-transform checkpoint while still proving the oracle notices crossed GU outputs. Runtime/source stocks unchanged; no checks/GPU launched.

AR10 experts source handoff — allfour prototypes remain source-only/UNVERIFIED pending common CPU/GPU grant; no owned compiler/prover/model processes. Source reviewer found stale localstage name in extractedfinish before anybuild, corrected8392a52d. Tinyread-onlySuhsample two retained fixture experts (20480Bpayload) shows GU differ2544/2539 of2560halfwords; hashes/commandscope archived experts/suh-inspection.json, no globalidentityclaim and no adaptive singleprep shortcut. Source/flags/gatecommands/memory/Metalprooflimits in experts/README.md. Independent source review requested, no executable run or new timing.

AR10 independent source review caught that the previous QA text replacement had left the real-record expected_gate!=expected_up assertion in place (despite the documented amendment). Remove that final conjunct now; both bitwise prefix oracles and the guaranteed-distinct synthetic/swap case remain. Two sampled real records differ, so no observed GPU failure is being erased. No build or GPU has run in this worktree; correction is test-only.
AR10-A11-OWNERSHIP-v1 — avant prototype : guard depth0/no-prefetch/directShared etflagstrictM5OFF. ConserverunownerBufferprivéparslotSEULEMENTpourrecorddirectreçudanscetteinstance ; aucunownerpréfecth/nontracéàrecycler. Étendrel’uniqueétapeexistinglastcommandavantDemandPlan : enmodeéligiblewait/checkTOUStousproducteurs,conserverpremièreerreuraprèsjoins. Réserver/invalidergénération,retirerFlashExpertvictimeetowner,droptoutesvuesdeprojection,puismoveownerauReadService ; anciensMTLCommandBuffersCompletedpeuventencoreretenirbuffermaispasleréexécuter. Aucunsnapshotmodèlecontientexpertweights ; prefetchOFFrendlesseulsownersfutursprivésslot+expert. PasretainCount/unsafeSend/poolglobal/modificationLFU53slots/budget ; fallbackfreshsiprovenance/mode/extent/deviceincompatible. Publicationaprèsreadentieretchecksusuels. RawI/Ophysiquecompareoctetspointeurreuse/EOF/recovery ; helperéligibilitéKani etmutationsréutilisationavantCompletedàpréparer,aucuneexécutionavantgrantroot. A12séparéaprèscommitA11, pasSharedEvent.

AR10-A11 v1 SOURCE PRÊTE/nonqualifiée : flagMLXL3_NATIVE_RECORD_REUSE strict0/1 exactM5/defaultOFF dansFlashMoeRow. Backingsdirectsstockésprivésparslot ; gardeactualdepth0/noprefetch/direct puisuniquepréDemandPlandrainwait/checkTOUSlastCB,premièreerreurconservée. Takeexpertvictime+backing/dropvuesavantmoveauReadService ; sources/extent/device/modevalidésetfreshfallbacksinon. GenerationDemandPlaninvalidéeavantpread, publishaprèsreadentier, cachepolicy/capacité inchangées ; clear/shrink/prefetchattachlibèrenttrackowners. SnapshotsState/hidden necontiennentpasexpertbackings. AucunretainCount, nouveauunsafeSend oupoolglobal. ReadService.reused_destinations/fresh_destinationscfgtestcomptentownerschoisis/allocssuccessavantdispatch ; preuvephysiquedoitexigervraieslecturescomplètesetcomparaison nonvide,pascompteursseuls.

Contrôlesécrits : helperproductionrecord_reuse_eligible testCPU+Kani bool/usize complet5covers,nouveauphysical_record_reuse_preserves_bytes_and_rejects_invalid_owners(17bytes,2reusesdontEOF,2freshdontfallbackinvalidextent,pointeurstableetbytes/recovery). InventaireKani+policyCIajouté ; inventairecoverageNORMALàfusionnerdansroot. rustfmt+diffcheckseulementexécutés, aucun test/build/prover/GPU/benchmark ; concurrency/Metal/OS etexclusivefutureaccessrestentàqualifierphysiquement/revue. Rootintègrepourbuildcommun ; A12pasencoreéditéetnebloquepascecommit.

AR10-A12-OWNERSHIP-v1 — avant prototype : seulforegroundShared/cohort1miss/readers2..4/record>=8192 et<=EXPERT_BYTES/exactAppleM5/flagOFF. Deuxplagescomplémentaires séparéesàpage4096, mêmesoctetslogiques/offsetinitial/deadline ;2jobsdanslesworkersexistants,sanspool/thread/vagueGPUextra. UnArcSplitRecordretientReadentier(payload/FD/ticket/resultsender) ; adressebrutederivéeunefoisAVANTjobs,allocationnibougéeniréallouéejusqu'àfinDESDEUXécritures. AucununsafeSend : Arc<Mutex<Read>>retientBufferouVecpropriétaire ; deux&mut[u8]temporairesexclusifsseulementsousplagesdisjointesvérifiéeshelperréel. Compteurremaining/error2sousmutex ; seuldernierretireReadetpublieCompletedOUerreuraprèsdeuxretours physiques. Abandon/timeout/enqueuepartielgardentownerparjobsArcjusqu'àfin,aucunretouraubackingslotavantcompletion. File::read_exact_atconservebouclepositivepartial/EINTRstdlib ; erreurdechaquepartie/drain/repriseàtester. PasSharedEvent/barrièreGPUnihausseadmission ; nouvelleprimitivemémoireunsafeexplicitementbornéepourdeuxslices,CPUproofneprouverapasOS/concurrence/provenance. Source+fmtseulementavantgrantroot.
AR10-A12-v1 amendementAVANTajoutclaim : chaquejobdoitclaimsonbit0/1sousmutexAVANTconstructiondeslice ; helperréelrefuseindexhors2/bitdéjàpris/masqueinvalide. Celaempêchedeuxslicesmutableschevauchantesmêmesienqueuecallbackdupliquéparfaute. Kani réel surclaimsymboliqueetdeuxclaimsconsécutifs,distinctdepreuveconcurrenceindisponible.

AR10-A11 sourcefollowupa2f1451d : OFFrestevraicheminsubmit_sharedorigine,sansVecownersalloué ; ONreste4a912inchangé. Sourceonlynontesté, éviteunusedlegacyfn/overheadoff ; rootinforméavantbuildcommun.

AR10-A12 v1 SOURCE FIGÉE/nonqualifiée : MLXL3_NATIVE_READ_SPLIT strict0/1/defaultOFF snapshotReadService ; activationseulementSharedforegroundexactM5/1miss/2..4workers/8192..EXPERT_BYTES/off+lenchecked. DeuxjobsWorkPart/fileclonesdansqueuesexistantes, unArcReadowner/ticket, deuxclaimsuniquesAVANTslicesdisjointes, mutexscopesclaim/offset/completionfermésAVANTpread ; allocationVec/Bufferstable,nireallocniretourdestinationjusqu'à2retours. Le dernierretourpublieunCompletedoupremièreerreurparindex ; enqueuepartiel/timeout/dropgardentownerparArcjobsjusqu'àfinphysique, niretiengénérationnipuublicationprécoce. Admission/taille/nombrethreads/deadline/hits/cache inchangés ; aucunSharedEvent/vagueGPU/poolI/Oextra/unsafeSend.

QA sourceindispensable : split_record_ranges_are_disjoint_complete_and_bounded ; split_record_whole_bytes_eof_and_retry_use_one_logical_completion ; split_record_timeout_and_partial_enqueue_retain_owner_until_both_jobs_end ; split_record_overlaps_both_jobs_and_never_publishes_after_one_piece (part0retenue,part1finit,started2/finished1/pollNone ; unexpectedearlypayloadretenujusqu'àjoinsmutantsansUAF). PhysicalShared exact1recordEXPERT_BYTES/2pieces/byteoracleentier, markerAR10_READ_SPLIT logical_records1/pieces2/bytes1248012/paritytrue. HelpersKani réels isolated_record_rangesetclaim_record_part : usize/u64/bool/u8symboliques, partitionsbornées/disjointes,offsetoverflow,claimsnooverlap/norepeat ; manifest/policyajoutés. Filesystempositivepartial/EINTRrestent gérésparFileExt::read_exact_atstdlib,nonsimulésspécifiquement ; EOFchaqueplage/timeout/enqueuepartiel/recoverydansfixturesàexécuter. CPUproofneprouvepasprovenance/OS/concurrence/Metal.

Rustfmt/diffcheckPASSseulement, aucunCPUtest/build/proof/GPU/bench ; inventairecoverageNORMALàfusionnerparroot. CounterscfgtestReadService.split_records/split_pieces(aprèssuccèsenqueue),split_started/split_finishedatomiquesdansrégionIOaprèsunlock ; gatecommune/CLIdevraexigercheminréelavantvitesse. SourceA11/A12prêtepourqualificationcommuneparent, niqualificationnigainprésumé. Tousprocessownedjoints, aucunjobencours ; paspush/app/merge/release.

AR10 COMMON INTEGRATION avantbuild : douzesources intégrées, conflitspréservantunionguards/counters/owners résolus ; A06axis_nt reprendhelperA02exact pourcomposition (pasNT2silencieusementperdu). A07barrièresCTA relues : deuxbarrièresuniformes/aucunebarrièreincludepacked,512threads/head explicites. Premièrecompilation/format/Clippy/CPU/Kani puisphysiquescommunsexacts, aucunevitesse avantqualité. RéférenceactuelleinchangéeL1+MoE, tousdouzeOFF.

AR10 build01 ÉCHEC : Clippy compile3erreurs (testtraitForeignType absent2sites ;borrowexpert_refs traversantclosuremove1site). Corrigés sanschangementmath/runtime ; axisNT2usagecounter alignéréelPSO pourcomposition. AucunGPU/mesurefait ; mêmeprotocolebuild02.

AR10 COMMON MODEL QA avanttest : uniquegateallA01-A10vsOFF, tokens248044/1+continuationlegacy11, archive84etfulllogits/hidden/états/counters ; preregsourceagent867cbabf/b96421eb transféréavecincludeGPUexpliciteaprèscherrypickrefusdirty. AucunGPUlancé. CPU379PASS/71ignored;MetalofflinePASS37warnings, Kani7/7guardsPASS32coversaucunéchec, paspreuveMetal/concurrence. Deuxièmelibtestajouteuniquementcegate, runtimecommuninchangé.

AR10 build02/commonmodelQA : Clippyrejetteuniquementmanual_range_contains dugatetest ; syntaxeRange corrigée avantGPU, aucunruntimemathmodifié. Build03mêmescommandes. 44testsPythonorchestrationskipcarprlimitLinuxabsent, pasPASS ; inventaireet2checksmanifestpursexécutésexplicitement ensuite.

AR10 COMMON03 build/CPU CLOS : strictClippyPASS, DIRECT/chat379PASS71ignored, releaseCLI/libtestPASS etMetalofflinePASS37warnings (dontheaderscanoniques). Kani ciblé7/7PASS258obligations/32covers ; expertagent4/4PASS476obligations15covers/hashsourceidentique. TentativeinventaireglobalKani ICE intrinsics.rs243/tyI32héritécommeUAR : inventaireglobalNONVÉRIFIÉ, logsconservés, aucuneéquivalenceCIverte. Débutphysiques10phasesexactesaprèsgelSHA, timeout180/join ; enéchecconsigneretpoursuivreautresphasesseulementsiGPUlibéré. Aucunevitessecandidatavantqualitécorrespondante.

AR10 COMPONENTS A01 STARTED

AR10 COMPONENTS A01 VALIDATED

AR10 COMPONENTS A02 STARTED

AR10 COMPONENTS A02 VALIDATED

AR10 COMPONENTS A03-05 STARTED

AR10 COMPONENTS A03-05 VALIDATED

AR10 COMPONENTS A06 STARTED

AR10 SPEED CONTROLLER SOURCE-ONLY handoff under the existing preregistered matrix, before any screen execution : nine short MAIN32 arms drafted (publishedPR130, samebinaryOFFstart, A02NT2, A03–06experts, A07+A10GDN, A01+A08+A09HC/QSA, A11+A12IO, compatibleall, OFFend), one warm+one measured32generated/31decode. Draft plan may remove unqualified flags or compose NT2 with experts after component results and root records the exact finalplan BEFORE GPU. Reuse existing qualified benchmark driver/validator/processgroup helpers, hashes and golden output captured. Preflight requires10component phases+model+CLI qualified/joined; report startsparityfalse, every failure retained, endpointdrift/noaddition/noindividualattribution limits. Source-only helper prepared by ar10_speed; no build/parser/selfcheck/prover/GPU executed here, parent owns grant and checks.

AR10 COMPONENTS A06 VALIDATED

AR10 COMPONENTS A07 STARTED

AR10 COMPONENTS A07 VALIDATED

AR10 COMPONENTS A08 STARTED

AR10 COMPONENTS A08 VALIDATED

AR10 COMPONENTS A09 STARTED

AR10 COMPONENTS A09 VALIDATED

AR10 COMPONENTS A10 STARTED

AR10 COMPONENTS A10 VALIDATED

AR10 COMPONENTS A11 STARTED

AR10 COMPONENTS A11 VALIDATED

AR10 COMPONENTS A12 STARTED

AR10 COMPONENTS A12 VALIDATED

AR10 COMPONENTS 10/10 VALIDATED components only; no model-speed claim

AR10 QUALITY model STARTED

AR10 QUALITY model VALIDATED

AR10 QUALITY cli STARTED

AR10 QUALITY cli VALIDATED

AR10 QUALITY 2/2 VALIDATED before MAIN32

AR10 QUALITÉ 12/12 candidats/10gates physiquesPASS ; modèleallA01-A10vsOFF+legacycontinuation2casexact,57,606,144statewords/993,280logits/81,920hiddenbytes/archive84 ; compteursréelsHC82/GU960/down480/experts480,480,48,480/whole36/QSA12,12/joint36/axis144vs1440dispatches ; L1+MoE34inchangés. CLI2tokens4096golden/noMLX/shutdownPASS. IOflagsONintégration, activitéreuse/splitmodèlenoninstrumentée : composantreuse17B/EOFetSharedsplit1248012Bdistinct ; pasgainIOattribué. CorrectioncomptableKani7guards=29covers (entrée32erronée),11guards=734checks/44covers ; paspreuveMetal/concurrence.
AR10 MAIN32 avantmesures : planfigé docs/measurements/flash-ar10-20261105/plan.json neufbras (publié,OFFdébut,NT2seul,expertsA03-06,GDN07+10,HCQSA01+08+09,IO11+12,all,OFFfin),1warm+1mesuré32/31decode/cache3GiB/4readers/prefixOFF. Groupesnepermettentpasattributionindividuelle ; aucunseuilminimum, contrôlesfraisetdériveexplicites. A02microalterné6×16=82.495µsOFF/94.480GU/90.595down/99.613both, fortevariance/nonconcluant, pasrejetavantauditdesPSOfixeddim/copies/occupation. Planmodèlecomplèteencorelagardeavantdécision. Contrôleurselfcheck6plansinvalidesPASS ; CrossHairabsent/nonvérifié, réutilisationvalidators/processgroupqualifiés. TousCPU/build/proofsarrêtés, unmodèleGPUàlafois.

AR10 MAIN32 published STARTED

AR10 MAIN32 published VALIDATED 7.401531353772969

AR10 MAIN32 off-start STARTED

AR10 MAIN32 off-start VALIDATED 7.589933365901215

AR10 MAIN32 nt2 STARTED

AR10 MAIN32 nt2 VALIDATED 7.413658086632902

AR10 MAIN32 experts STARTED

AR10 MAIN32 experts VALIDATED 7.492045215861746

AR10 MAIN32 gdn STARTED

AR10 MAIN32 gdn VALIDATED 7.481795855459187

AR10 MAIN32 hc-qsa STARTED

AR10 MAIN32 hc-qsa VALIDATED 7.57056183367799

AR10 MAIN32 io STARTED

AR10 MAIN32 io VALIDATED 7.915627833607247

AR10 MAIN32 compatible-all STARTED

AR10 MAIN32 compatible-all VALIDATED 8.399582593418618

AR10 MAIN32 off-end STARTED

AR10 MAIN32 off-end VALIDATED 7.684633704585731

AR10 MAIN32 CLOSED {"published": 7.401531353772969, "off-start": 7.589933365901215, "off-end": 7.684633704585731}

AR10 MAIN32 matriceCLOSE/QUALITÉVALIDÉE : publié7.401531354, OFF7.589933366/7.684633705, NT27.413658087, experts7.492045216, GDN7.481795855, HCQSA7.570561834, IO7.915627834, all8.399582593tok/s ; dérivecontrôle+1.24771%,18sorties32tokensidentiquesgolden, tousenfantsjoints. Ensemble+9.3036/+10.6674%vsOFFfrais ; +13.4844%publiéfrais ; aucunboostindividuelétabli. Conserverpetitscandidatscorrectsencoreopt-in, auditcoûts docs/.../audit.md.
AR10-IDLE-FIX avantédition/mesure : auditidentifie6PSOsexpertscréésmêmeOFF etVecNone/batchSharedOFF. Corrigeruniquementcoûtsnonactifs : PSOOptionchargéssiflaginitialON (erreurcontextuelleavantencodesiabsents), destinationsfreshpariteratorquandreuseOFF. Pasdechangementmath/shader/caches/threads/flagsdefaults. AjoutergatephysiqueOFF6PSOabsents, gardercommongateONexact etCLI ; refairestrictCPU/buildsaffectés puisuniquementOFF/ALL32surartefactsfinaux. Lematériel/modèle/protocoleinchangés, anciensrésultatsconservésnotclaimfinalcode. Defaultsdes12restentOFF/prototypesopt-in ; aucunminimumindividuelexigé, pasderetraitparbruit.

AR10-IDLE-FIX compile/CPU CLOS : strictClippyPASS etDIRECT/chat379PASS73ignored (2nouveauxgatesphysiquesexplicitementignorésdanssuite), releasesCLI/libtestPASS ; aucuneformule/shader/helperprouvémodifié. Kani11preuves734checks44coversréutilisésauxSHAhelpersidentiques ; inventaireglobalICEtoujoursnonvérifié. Archivesexpert290ecbfe copiéesbyteidentiques. Nouveaugelavant3gatesGPUidleOFF/modelON/CLION, puis3MAIN32OFF/ALL/OFFseulement ; pasrelance10composantsarithmétiquementinchangés. ChacungateliecommandesetSHA ; anciensgelsetmesuresconservés.

AR10 QUALITY idle STARTED

AR10 QUALITY idle VALIDATED

AR10 QUALITY model STARTED

AR10 QUALITY model VALIDATED

AR10 QUALITY cli STARTED

AR10 QUALITY cli VALIDATED

AR10 QUALITY 3/3 VALIDATED before final MAIN32

AR10 MAIN32 off-start STARTED

AR10 MAIN32 off-start VALIDATED 7.685042815382792

AR10 MAIN32 all STARTED

AR10 MAIN32 all VALIDATED 8.349829388703746

AR10 MAIN32 off-end STARTED

AR10 MAIN32 off-end VALIDATED 7.591637957724497

AR10 MAIN32 CLOSED {"off-start": 7.685042815382792, "off-end": 7.591637957724497}

AR10 FINAL CLOS : source35c7c976/531SHA, CLIa99c9cb4/lib44d543fa, runtimeident83e118cc-dirtydocumentéavantcommit. Réexécutionaffectée3/3PASSidle6PSOabsents+modèlefulllogits/états+CLI/noMLX ; finalOFF7.685042815/7.591637958 vsALL8.349829389tok/s (+8.6504/+9.9872%,dérive−1.2154%).24/24sortiesMAIN32complètesidentiques, tousprocessuslecteursjoints. Pasdechangementdéfaut12optionsOFF ; L1+MoEON. A01-A12tousCLOS : correctionVALIDÉE, performanceINDIVIDUELLEnonconcluante/grouponly, PROMETTEURSCONSERVÉSopt-in ; compositionqualitéVALIDÉE/écrancourtfavorable, pasdébitdurable. Auditavantdécisionfait, deuxcoûtsOFFcorrigés/retestés ; aucunepisteretiréeparbruit. Sourcesprimaires5projets/matrice12/commandes/fixtures/hashes/proofs/logs docs/measurements/flash-ar10-20261105/{README,summary,log-archive}.md/json ; aucunlogtemporairemanquant.379testsPASS73ignored,11Kani734checks44coversCPUbornés ; inventaireglobalICE/PythonCrossHairabsent/IOactivitémodèlenoninstrumentée/MLXFFIautresGPUlongctxnonvérifiésconservés. Aucuneappinstallée/merge/release. PrêtpublicationPRsur130commeautorisé, aucunessaiGPUencours.

AR10 PUBLICATION — PR132 https://github.com/0xZKnw/mlxl3/pull/132 empiléesur130/base8c13e922 ; premierhead6d6efd551297294d577dbc8d2867b6738f96e808 confirméàdistance. Issue13112casescochées+résultats/limitesactualisés. 5runs+jobsduheadexactinspectés(Native42007116865/Regression42007116988/Apple42007117138/Profile42007116962/EXL342007116922) queued/inprogress ; aucunCIglobalvertdéclaré. Relecturefinalediff,531SHAsourceet2binaires,61logsgzip+archivesexpert vérifiés ; 2pytestmanifest+Ruffcheck/formatPASS. Bookkeepingdocumentaireseul, sourcecompute35c7c976etpreuvesinchangés. TousessaisCLOS, aucunjobGPU/CPU/prooflocalrestant, originworkspace/poidspréservés.


## AR20-RESEARCH-20261105 — preregistration before new upstream research

User requests ten further upstream-implemented and attested native AR mechanisms, adding Turbo XL3/TurboEXL3 to Strata, oMLX, MLX-LM, llama.cpp and TensorFold, then native adaptations/tests targeting at least10 decode tok/s. Identity and primary implementation of TurboEXL3 must be verified rather than guessed. Start92feadef/PR132, compute35c7c976; all twelve AR10 flags explicitlyON form the accepted8.349829tok/s composition reference, not the defaultOFF7.59–7.69engine. All A01–A12 retained and excluded as new ideas; variants do not inflate the ten count. No guaranteed10tok/s or ten individual gains before actual measurements. AR Flash Next EXL3 only, no MTP/DFlash/P04/cancelled sameexpert encoder/HC L3-L5 retest. Original dirty checkout/weights/app preserved; isolated codex/flash-ar20 worktree. Publication authorized in PR, no merge/app/release.

Phase1 source research only before any prototype: pin current official HEADs and exact implementation/caller links in six projects, check their actual mechanism/evidence and compatibility with canonical EXL3/Half/FMA/state semantics. Read AR10 reports and relevant historical failures before considering overlap. Parallel kernel/EXL3, GDN/attention/dispatch and SSD scheduling/cache audits; root deduplicates at least ten concrete missing mechanisms and maps them to current profile. Upstream measured speedups are evidence only on their original setup. No downloads of new model weights or infrastructure costs. A new preregistered profile of ALL12 current composition is allowed only after its exact command/oracles are reviewed and logged; the former diagnostic was before AR10, so it cannot prioritize the new bottleneck alone.

Phase2 requires per-candidate matrix registered BEFORE executable code or benchmarks; smallest coherent prototypes, quality/oracles first, real counters, Kani on actual CPU guards and meaningful failure tests. Batch compilation once per coherent group; one GPU model at a time, no compile/prover/other inference during GPU; no swap abort. Component microbench after nonempty finite oracle; shared full logits/hidden/84-state+continuation/CLI gate before short MAIN32 speed screens,32generated/31decode, one warm+one measured, cache3GiB/48x53/four readers/depth0/prefixOFF/T0K1/repetition1. Compare above ALL12 using frozen final CLIa99c9cb4/lib44d543fa, fresh controls and measured compatible compositions, no sum of percentages or minimum individual threshold. Audit disappointments before rejection; preserve bounded small candidates and all failures/uncertainty. Record exact source/binary/env/options and immediately update statuses after tests. Phase1 RESEARCH IN PROGRESS; no new prototype/build/prover/GPU started.

AR20-PROFILE-01 prereg AVANT lancement : nouvelle raison = les12AR10sontON, précédentnative8profilaitL1+MoEseulement. Uneuniquegatenative8originale/nonmodifiée viafrozenfinal lib44d543fa/source35c7c976(531hashes),all13flagsAR10ON/nouvellespistesabsentes, autresflagsnativeABSENTS(parcontratdugate), cache3GiB/readers4/dynamic0/depth0/prefixOFF/model65c89531/M5-24GiB. Troisparcoursinterneswarm/control/profile8tokenssurMAIN87,7decodeobservés,continuation84états28,803,072F32words+hidden/logitsfinisidentiques ; oracleinitialindépendantpremierétat+logits, pas84initialarchivesdanscegateprécis (full84initialAR10gateprécédemmentqualifié). Assertionsancestry/97HCreads/allocationattribution/238triples14doublesconservées, aucuneadaptationaprèsrésultat. Intrusifpasbenchmark/niprévisiongain,pasadditionduréesoverlapclockCPU/GPU. Timeout180/processgroupjoin/reportfalsepardéfaut/logsconservés. RootGPUexclusifaucuncompilateur/prover/autreinférence, agentslectureprimairelégèreseule.

AR20-PROFILE-01 validated_diagnostic_only parity=True joined=True

AR20-PROFILE-01 CLOSqualitéPASS1/1, triple238/double14/MoE336/continuation28,803,072F32words/archivepremierétat+logits, tousjoints. Intrusifrow190.76ms/centralwait101.15/MoEwait11.41/centralencode16.23ms, milieuPCnonisolé(Codex/Equibop/OSmetadata), aucunecomparaisonvitesseavecancienprofil137ms.3626.3Metalrequests/rowenviron/155.62MBdemandés/API20.16ms(nonRAMpic). PremierrollupGPUparentimmédiatmalgroupé«central_wait» ; correctionmetadataancestrysansrelanceGPUetanciennecléconservée, résumédétaillé profile/summary.json. Profilguidebudgetsrelatifsseulement,pasduréesrécupérablesadditives. Recherchephase1resteencoursaucunprototype.

AR20 phase1RESEARCHCLOS : sixprojetsprimaireHEADsrevérifiés,TurboEXL3identifiédavidtai/c3bb0e26 ; notes3dansdocs/.../flash-ar20-20261105. DouzemécanismesdistinctsB01–B12préenregistrésAVANT prototypes dansmatrix.md ; B01gatescalairesprioritaire, 4kernelsTurbo, 3QSA/resident, downfinishmix, boundedspin, F_RDAHEAD0, SLRU. HistoriquesMLXSWARON/54Qreaderconservésavecnouveaudomaineportnatifall12 ; pasdéferredMUL1float/P04/DECONEabandonné/L3L5. Upstreamimplémenté≠boostnatifprouvé; B07defaultOFFperfisoléeamontnonmesurée, SLURvsLRU1–5%nontransférableLFU. Capturemodelcrossprocessrequise pourmacros/IOimmutables, pasfauxOFF/ONsamebinarynewmath. B01–B12tousENCOURSsourceàimplémenter, aucunprototype/GPU/build/proofencore. Correctioncomptableprofil3640.571Metalrequests/row (mention3626.3erronée), moyennescalculéesdesbruts. Prochainrootgèrecompilationcommune/grantsGPU ; agents4+4+2source+root2, optionsOFF.

AR20-B10 sourceprototype : 50µs/4096pollsdoublebound helper réel, strictOFFexactM5flagGPU_SPIN_WAIT, centraldispatch+submit/MoEcompleted/drainactualcallersreliés, terminalErrorretourversstatuscheckexistantetdrainallinchangé. Compteurscfgtestterminal/spinsuccess/blockfallback/polls ; aucuneaffectationGPUFailedinventée. Unitfrontières+Kani4coverssymboliquespréparés ; sourceuniquementaucunbuild/test/mesure.
AR20 B01 SOURCE READY (pending common build/GPU): strict M5/OFF MLXL3_NATIVE_GDN_HEAD_GATES, independent original+shared-head PSOs so OFF/ON component oracle is real. Whole body moved byte-identically into shared include except explicit gate adapter; original path keeps its literal per-lane formula, candidate computes native Half beta/softplus/float precise decay once at SG3lane0 and uses existing uniform prework barrier. Actual runtimecounter gdn_head_gate_uses, whole/public/trace/capability guards preserved through new real CPUhelper; Kani6symbolic inputs/noassumes/3covers registered. Physicalgate source covers3boundarycorpora2359296F32state+92160Halfhistory+18432Halfgated then2realcheckpointrecurrentrows withretainedframesandactualuses2. CanonicalHalf/softplus/log1p/preciseexp/T17typedepilogue unchanged. fmt/diffcheckPASSonly; no build/test/prover/GPU launched in agent worktree. Source-only commit is not numeric/performance validation.

AR20-B01-FAST preregAVANTbuild/GPU : premierécranisoléduhoisting pourretourrapidependantsourceB02–B12. BaseALL12exacte, B10présentmaisOFF etautresnouveauxabsents ; compilationcommuneprovisoireformat/clippy/suite+2KaniB01/B10puisB01composant+AR10commongate+CLIavantMAIN32. AnciencommongateindépendantpourB01carset_newOFFdésactivewholeGDNdonclehoistingestabsentdelaréférence, ONactive36selected ; archive84fullinitialconservée. ContrôlefrozenCLIa99cALL12fresh puiscandidatHEAD_GATES=1 puiscontrôleendpoint : 3brasonewarm+oneMAIN32, conditionsmatrice/tokens32etpasSwarautresmacros. Résultatsqualifientpremiersourceprovisoireseulement ; contrôlesaffectésaprèsintégrationB02–12serontrefaits. AgentsresteSOURCEONLY, aucunautrebuild/GPU/proof. PremièrepréparationpreregjournalrefuséeSyntaxErrorquoteavanttoutecompilation, aucuneinférence/mesure ; corrigéavantlancement.

AR20-B01build01ÉCHECAVANTGPU : 10accèsTensorStorage.bufferprivésdansnouveaucomposant. QAconvertitstockagesenMatrixViewparAPImatrixexistante, checkedu32/i64len, pasouverturevisibiliténiarithmeticchange. Reprendmêmeprotocolebuild02 ; aucunrésultatnumérique/vitesseencore.

AR20-B09 source amendment BEFORE prototype: avoid a new raw slab/copy. Reuse the existing per-ready-cohort Float32 down partial backing and return checked PendingExpertFinish views {partial Buffer clone, i*10240offset, record/SVH clone+offset}. The tracked CB already retains these allocations through completion, so no new raw GPU buffer is needed. Keep canonical slot→pending-view map and current hot/cold cohort/command submission order; final encoder binds ten Float32 partial views+ten SVH views+shared/scores/multiplier/output (25buffers≤31). One20CTA×640threads kernel, route=tid/64/localLane=tid%64, each64threads performs exact partialHalf/H128/Halfnorm×SVHHalf in its TGfloat[10][128]; storeTGhalfcontrib10×128 then uniform640barrier. Route0/local64threads calculate exact native8stripes+2F32contractoff mix and shared branch. No early return before uniform barriers. Preserve unsupportedPSO/trace/F16 fallback and producer/error/rollback ownership; selectedrequiresA06axis. A05Halfslab not allocated when replaced, so oldA05usecounter0 is intentional while A06count480/48mixuses required. Turbo reviewer confirms partial layout/SVHalignment/25bindings and H128SIMD64wrapper compatible with localLane perroute; physical mixed-route tests must exercise640CTA +B08 composition. Source only not yet applied; matrix raw-slab estimate superseded by retained existing-cohort views, old estimate retained.

AR20-B01-FAST component STARTED

AR20-B01-FAST component VALIDATED

AR20-B01-FAST model STARTED

AR20-B01-FAST model VALIDATED

AR20-B01-FAST cli STARTED

AR20-B01-FAST cli VALIDATED

AR20-B01-FAST control-start STARTED

AR20-B01-FAST control-start VALIDATED

AR20-B01-FAST head-gates STARTED

AR20-B01-FAST head-gates VALIDATED

AR20-B01-FAST control-end STARTED

AR20-B01-FAST control-end VALIDATED

AR20-B01-FAST CLOSED all phases PASS, short screen only

AR20-B01-FAST CLOS : qualitécomposant3corpus2359296statewords+2runtime/retainedframes, modèlefull/CLI3/3PASS. MAIN32frozenALL12start9.172587372/candidatHEAD_GATES=1 5.273850874/end9.108995075tok/s,6sorties32tokenstext/hashidentiques, tousjoints. Régressionobservéeprototypesansattributionencore ; contretempsfortenviron−42%, referencefraisepas8.35historique. AuditadaptationdemandéAVANTtoutrejet ; possiblecompileruniformité/registres/TGavecgatebroadcast, not512instructionséconomiséesaffirmées. PreregISOLATE-01 : UNbrasMAIN32samebinary05b082HEAD_GATES=0/ALL12ON/spinOFF, mêmeprotocole/cache/tokens, pourdiscriminerhoistingvsbaselineheaderextraction/B10OFF. Pasautrevariant/boucle ; qualitéOFFhéritéecommongatemodèleetcomposants, outputgolden/joinrequired. Aprèsisolationconsigneretsourceauditavantdécision, garderanciensrésultats.

AR20-B01-ISOLATE validated_short_screen joined=True tps=8.41958837453211

AR20-B01 adaptationauditCLOSavantdécision : nofaultconcretmath/guards/barrières/scoping, bodyoriginalsansadapterbyteidentique etSHARED_GATESundefpropre. Ancienneexpressionidentiqueparlane ne prouvepas512instructionscoûteuses, compilerSIMD/uniformitéamortitpossible ; sharedproducerajouteloadsTG/dépendance, ressourcesàlireauprochainbuildpasnouveaubuildpourdiagnosticseul. ISOLATEOFFsamebinary8.419588375tok/s vsON5.273850874, frozencontrols9.172587372/9.108995075 ; toutes8sortiescomplètesexactesetprocessusjoints. B01correctionVALIDÉE/performanceREJETÉEpourcompositioncouranteaprèsaudit ; prototypeconservéOFF, nidéfautactivéniseuilminappliqué. SamesourceOFFvsONindiqueforteralentissementécrancourt, nondébitsoutenu ; écartfrozen/OFF−7.6%nonattribué(conditions/compilationdiff). Aucuneautrevariantehoistinglancée. Sourcetest.MatrixViewQAconservéecommitpourliergelprovisoire, metricsoldtests381PASS74ignored/KaniB01+B10PASS3checks7covers(CPUbornés, paspreuveMetal).
AR20 B05-B08 source worktree before edits: four immutable strict OFF/exactM5 settings feed actual Metal source defines, CPU mask and GPU-compiled introspection agree; no PSO table duplication. Canonical helper oracles stay available to test kernels only; shader math remains original per-element half/codebook/accumulation. B05 starts packed byte-pair sum only; B06/B07/B08 delivered separately. Source-only/fmt permitted; no compiler/prover/GPU before root grant.

AR20 B05 source prepared: original codeword helper retained; strictM5/OFF SWAR replaces only integer byte sum and uses the same Half fma. GPU exhaustive65536states against originalMetal and independentCPU +omitted-high-byte mutant gate prepared; actual compiled bits read back from GPU and compared to CPU mask. New mask real-source Kani harness registered CI; no claim of Metal proof. Initial rustfmt rejected a quote-escaped include literal before compilation; corrected raw Rust literal, fmt/diffcheck nowPASS. No build/test/prover/GPU run.

AR20 B06 source amendment before edits: 8-state reader uses one64-bit ending window from3wrappedwords for integer K1..6, K7/8 retain original reader. Changes bit extraction only; same weight Half codebook and8FMAchains/row-groupreduce. New source helper used by real QMV and testkernel; CPU codec unpack and old GPU state provide independent complete-state oracle, include everylane/wrap/boundarypattern and high-word-omission mutant. No new tensor/weight layout, tests/build/GPU pending root.

AR20 B07 source amendment before edits: preload two SIMD-assigned Ktiles (strideSG, not adjacent global tiles) encoded word windows before either codebook/FMA, then consume originaltileorder. Independent of B06: stage originaltwo4windows whenreaderOFF, one8windowwhenreaderON; registerdataonly, no tensor/barrier changes. Test actual generic rawQMV against independent CPU reconstructed Half weights and original row→group FMA order forK2/3/4,input128/256/384,split1/2/3 (odd/emptytail chains), plus frozenroutedstock; full modelcrossprocess root. No tests/build/GPU run.

AR20 B08 source amendment before edits: keep64threadcallers and TGinput/output contract; SG0 fourF32values/lane performs5xorsteps then2registerbutterflies, Halfatstep8and64exact, uniformCTAinitial/finalbarriers. No globaltidassumption: local0..63supports10independentroutesinside640threadCTA(B09). Original8barrierhelperretainedasoracle. Physicalsourcegate64blocks8192finitevalues+stage8omissionmutant and4blocks×10routes5120floatwords, signedzero/subnormal/cancellation/randomfinitehalf; original native helper parity, then frozenstocks/model crossprocess root. No build/test/proof/GPUrun.

AR20 shared cross-process QA source before run: immutable macro/IO flags require separate reference/candidate processes, sourcegate predeclared in matrix. New typed deny-unknown/duplicate-field oracle contains complete nonempty finite logits/hidden and84state SHA+shape/byte fingerprints for2forcedtokens+continuations, independentinitial84archive andfullcount validation. Referenceonly kernelbits0, statusreference_captured/parityfalse, atomictemp+persist_noclobber nooverwrite; candidateexactfullfingerprints+captureSHA onlythenparitytrue. Invalid/incomplete/divergence markerfalse, no partial capture published. Metadata guard CPU regression prepared; actual compiled bits reused/read back, known AR10/SSD path counters included, parentfills new merged B01-B12 fields before model timing. No source build/test/GPU/proof here.

AR20 credits source-only audit: TurboEXL3 c3bb0e26 LICENSE verifiedMIT/Copyright2026DavidTai; existingTHIRD_PARTYMITsectionexpandedtoB05–08mechanisms/pinnedpaths. ExistingPonyEXL3/MLXattributionsretained, no source copiedfromunlicensedmaterial/noamonttimingsasnativeclaims. Shader/executable filesunchanged; no build/test/GPU/prover.

AR20 capture QA source-only amendment before execution: bound oracle JSON input to1MiB before read; retain SHA of the exact bytes parsed and reject a changed capture file before success. Prevent reporting the hash of a different file rewritten during the GPU phase. Numerical/shader code unchanged, no run launched.
AR20 B02/B03 SOURCE READY (shared component body, independent options/trials): MLXL3_NATIVE_QSA_CHAINS/PREFETCH OFFexactM5, independent original QSA PSOs retained. Chains use48x2CTAs/128threads, twoqueriesperKVload and separate canonical1024threadcombine; F32 scratch786432+3072+3072B/call. Prefetch is independent on original24x1024CTA or pairedchains, stages4K/V andscores but performs each onlineupdateinoriginalorder; partialtailsguarded. AllnormalHalfoutputandA09gatecastsformulasunchanged, densekeys1..1023/privateF32/nontraceonly, sparse/long/F16 fallback. Actualcountersqsa_chain_uses/qsa_prefetch_uses plusA09countermaintained. Newactualhostcapabilityhelper+Kani/noassume4coversregistered. Physicalgate source60cases/10contexts/368640finiteHalfwords againstuntouchedcanonicalPSOs, poisonedoutputs, individualandcomposedpaths/rawandgated and5uncommittedfallbackcases. ParentmusttogglebothnewCellsOFFinmodelreferenceorusecrossprocesscapture; oldAR10set_newalonewouldleaveB02/B03activeonbothbranches. B01helpercfgvisibilityalignedotherrealguardsforLinuxnonMetal; TensorStoragetesthandlesfixedonownbranchasparentalreadydid. fmt/diffcheckPASSonly, nobuild/proof/GPU.

AR20 B04 SOURCE READY / exact metadata gate: authorized metadata-only read before root MAIN32 examined five safetensors headers (serializedmetadata42.87MB,0.86s,zero tensorpayload/GPU). All36qkv[2560,10240] and36z[2560,6144] are K4/Mul1; nativeNT2/default and splits1 apply. Actual read summary resident-formats.json. PrototypestrictOFF/M5 MLXL3_NATIVE_GDN_RESIDENT_BUNDLE, acceptsONLYtheseexactresidentzerooffset/no-bias/K4CB2NT2split1pairs/cap128SIMD32; overrideNT1/otherformats/trace/publicconsumer fall back. Two canonicaldistinctinputSuhprepares andtwoHalf/H128/Svhfinishesremain, one fixedK4/NT2QMVdispatch walks320qkv+192zgroups withoutconcat/copy/weightduplication. Originalcanonicaltileheaderincludedliterally; no genericKdowngrade, outputdimensionsselectedfromtwofixedshapes. Countergdn_resident_bundle_usesactualoneperpair. Component source4cases/65536finiteHalfwordsrealandsyntheticdistinctSuh,F16/F32negative-strides,zerooffsetoutputs,3uncommittedfallbackcases. RealhostguardKani fullinteger/booleaninputs,unwind40/3coversregistered; CPUcoversnotMetalproof. Nobuild/test/prover/GPUlaunched; fmt/diffcheckPASSonly. Parent modelreference mustdisableB04Cellorusecrossprocessfrozenreference.

AR20 B01 adaptation audit SOURCE ONLY after parent reports exact-quality success but MAIN32regression: original/candidate both48x512threads andtwoexistinguniformCTAbarriers; gate/T17/arithmetic/scopingchecked, SHARED_GATESundef correct, canonicalbodycopyexact. No functional defect found. Source512lanes is not512physicalALUinstructions; compileruniformity/SIMDamortization may already help original. Candidate addsSG3lane0TGstores beforepreworkbarrier andbroadcastreadsafterstate loads; resource/occupancy andmemoryschedule may differ, unmeasured. Parent isolates samebinaryOFF before decision; no speculative rewrite. Before sourceeditaddONLYPSOmetadataoriginal/candidate(width,maxthreads,staticTGbytes)toexistingphysicalgate fornextcommonbuild, no newGPUrun or registercountclaim.
AR20-B11 source-only : dedicated per-inode expert File::open descriptions, identity check before F_RDAHEAD0, only exactM5 direct Shared callers select them; checkpoint originals never mutated. Per-shard configuration/record counters and byte/inode/seek-isolation/EOF/EBADF component written. No new IO/build/proof/GPU executed, source pending root common qualification.

AR20-B12 source variant before execution : per-layer Option<SLRU> probation/protected queues,53slotsunchanged, hitpromotionsbeforemissvictims, protectedcapfloor(cap/2), free/pending/fullcohortprotectionretained. ExactM5strictOFFflag inFlashMoeRow; forcedLRU/prefetchexplicitlydisablesSLRU, shrinkpreservesmodeafterdrain, invalidateclearsqueuesnotleases. Timestamp-tableindependentoracle+deterministicchurn/duplicates+abandon/genfailuretests and boundedactualtransitionKani written, noCPU/GPU/proofrun. Replaymustreconstructbaselinehistoricalcapturefirst beforemetrics.

AR20-B12 source QA beforeexecution : matchupstreamhitpromotionorder(uniqueoriginalroutingorder)BEFOREsortedmissinsertion, whilecanonicalreturnedroutesunchanged. A64bytefixedbitsetdeduplicateshits; independenttimestamporacleusesitsownVecseen. AvoidretellingSLRUwithdifferentwithincohortrecency. Noexecutablereceiptexistsyet; fmt/diffcheckonly.

AR20-B12 source QA amendment beforeanyproof : Kaniactualqueueprefix6validpromotionsforcesprotectedoverflow/demotionreachable, then4symbolic(u8slot,boolhit)transitionsatcapacity10/11 +symbolicclear, unwind40/allassertionsretained, demotioncoverrequired. ThisisfiniteboundedCPUtransitionsonly, notproofall53slots/unboundedsequences/MetalIO. CPUboundarytestoutofrange/demotionwritten; direct-onlyconstructorscfgkeepsLinuxidlelibraryfreeofunusedhelpers. Noexecutionstarted.

AR20-B09 source-only : pendingreadycohortreturnenumretainsF32partial/SVHoffsetviews, noGPUslab/copynew ; samehot/coldwavesandtrackedCBs, final25bindingskernel20x640threadsretainscanonicalHalf/H128/SVH/8+2routeorder. ExactM5OFFflag/privateF32/nontrace/A06/capabilityguard, A05slabsuppressedonlywhenselected. B08samehadamard128APIlocaltid%64compatibleconfirmedbykernelagent, allCTAbarriersuniform. Physical4casesN1/N2/N10/frozenstock76800routewords+distinct2recordreordereddupsmix10240F32words, badF16/offsetviewsandownersdroppedbeforecommit written. ActualCPUadmission/prefixguardKani4covers fullsymbolicdomainsregistered. NoCPUbuild/test/prover/GPU; sourcependingrootqualification.

AR20 COMMON sourceintegration : tousB01–B12sourcesprésents, unionspréserventB10MoeOutputwaitstats etB04/B09projectiontests cfgtestdistincts. B01horscompositionperformance maisgatepourmétaressourcesconservé. Commoncrossprocessgateactual_paths étenduB01/B02/B03/B04/B09/B10/B11/B12(étatscache48couches+réservations+FDrecords, pasfausseactivité) ; captureexigeTOUSnouveauxflagsOFFycomprisIO/cache, pasuniquementmacros0. Uniquementlecturemetadata/testhelpersnoimpactmath. CPUcompilecommunpuiscomposantsavantmodèles/timing ; profils/provisoiresanciensséparés etpasrevendusfinalcode.

AR20 COMMONbuild01 : compiletypeset390testsPASS85ignored, releaseartefactscréés maisClippy3diagnosticsrefusentvalidation(needlessborrowweights,2chunks_exactconstant→as_chunks). Chaîneshellnecontenaitpasset-e, doncbuildsattemptésaprèséchecClippy ; aucunequalitéGPU/speedlancéeetaucunPASSstrictrevendiqué. Deuxcontrôlesdepropriétédugroupeavantannulationontrefusépargarde(processusexecCargopuisdéjàterminé), aucunprocessusétrangerinterrompu. Corrige3styles sanschangementmath/ordre/len, gardeancienslogs etnouveaubuild02STRICTset-e; garderfulltests390carsemanticsinchangée,puisgatesphysiquescompiléesfinalesexécutées. NouveaucodecaptureétenducompilédanscesartefactsmaisnonqualifiéGPUencore.

AR20 COMPONENTS-01 controller source prereg before writing/execution: adapt AR10 bounded controller, exactly12 phases B01/B05/B06/B07/B08/four-macro-routed/four-macro-resident/B02+B03/B04/B09+B08/B10/B11. ALL12 baseline read from AR10 final plan, old optional flags OFF, all new options OFF except each phase; L1/MoE defaults retained. Freeze-common artifact path/hash/source hashes required; missing routed/NT2 fixtures refuse preflight, independent resident stock copied to disposable phase directory before native outputs. Every child180s, exact1test/nonempty finite marker or full resident binary comparison, process-group cleanup finally, continue only joined, any failed phase keeps global parityfalse; journal immediately. No B12 replay/GPU/build/parse run in this source-only preparation; root executes CPU replay first and qualifies controller/physical gates. Resource metadata B01 requires two viable nonzero pipelines, not an occupancy/performance inference.

AR20-B12-REPLAY validated_simulation joined=True (CPU simulation, not numerical parity or speed)

AR20 COMPONENTS-01 B01 STARTED

AR20 COMPONENTS-01 B01 VALIDATED

AR20 COMPONENTS-01 B05 STARTED

AR20 COMPONENTS-01 B05 VALIDATED

AR20 COMPONENTS-01 B06 STARTED

AR20 COMPONENTS-01 B06 VALIDATED

AR20 COMPONENTS-01 B07 STARTED

AR20 COMPONENTS-01 B07 VALIDATED

AR20 COMPONENTS-01 B08 STARTED

AR20 COMPONENTS-01 B08 VALIDATED

AR20 COMPONENTS-01 B05-08-routed STARTED

AR20 COMPONENTS-01 B05-08-routed VALIDATED

AR20 COMPONENTS-01 B05-08-resident STARTED

AR20 COMPONENTS-01 B05-08-resident VALIDATED

AR20 COMPONENTS-01 B02-03 STARTED

AR20 COMPONENTS-01 B02-03 VALIDATED

AR20 COMPONENTS-01 B04 STARTED

AR20 COMPONENTS-01 B04 VALIDATED

AR20 COMPONENTS-01 B09-B08 STARTED

AR20 COMPONENTS-01 B09-B08 VALIDATED

AR20 COMPONENTS-01 B10 STARTED

AR20 COMPONENTS-01 B10 VALIDATED

AR20 COMPONENTS-01 B11 STARTED

AR20 COMPONENTS-01 B11 VALIDATED

AR20 COMPONENTS-01 CLOSED 12/12 validated; components only, no model-speed claim

AR20 COMMON02 CLOS before GPU: fmt/strict DIRECT-chat Clippy PASS, release libtest+CLI PASS; full affected CPU suite390PASS/85ignored reused from COMMON01 after three style-only fixes. Offline Metal canonical/allfour+TESTS compile PASS40/63warnings; no Metal proof. Freeze docs/measurements/flash-ar20-20261105/freeze-common.json: lib157a86d728031888dd575282d0c193f6be439c3c84e289f88fb5aeeb35249192, CLI8d74a852d2bbdbfb08a6754c8e33585afa6b6e1fb54ed461c66c5aff26634875, HEAD41988dca+five hashed dirty Rust files/548sources. No-default Clippy inherited two test-counter cfg failures reproduced separately and fixed in isolated PR132 head2b16d176, not yet integrated into this frozen AR20 source. No numerical code changed by that fix.
AR20 COMPONENTS-01 CLOS: 12/12 exact physical phases PASS, 50.9s aggregate gate time, all joined. Four kernel codebook/reader/preload/H128 independent/mutant oracles, routed+resident full frozen stock, QSA60cases/368640Half words, resident bundle4cases/65536words, finish/mix4cases/10240F32+76800stockHalf, rollback full115212288statewords, actual read-ahead inode/EOF/EBADF gate passed. Evidence docs/measurements/flash-ar20-20261105/components-01/report.json; no performance claim.
AR20 QUALITY-01 prereg before execution: same common frozen artifacts, separate reference process ALL12 baseline/new12OFF creates immutable SHA-bound typed oracle; candidate process11new flagsON excluding B01 (known slowdown), then production CLI2token golden/noMLX/shutdown. B12ON here only to qualify numerical/actual cache path despite worse decode replay, selection for speed remains pending source audit. Full84initial archive, 57606144state words,993280logits,81920hidden bytes, continuation/restoreprefix and actual per-operation counters; finite/nonempty and exact hash parity required. Three phases240s maximum each, no overwritten evidence, join process groups on every path, any failed phase keeps global parityfalse. Controller source docs/.../quality.py.txt reuses reviewed helpers; bounded selfchecks requested, CrossHair unavailable (no proof). No compile/prover/other GPU during this qualification. Physicalcomponents12/12 PASS is required preflight.

AR20 QUALITY reference STARTED

AR20 QUALITY reference REFERENCE_CAPTURED

AR20 QUALITY model STARTED

AR20 QUALITY model VALIDATED

AR20 QUALITY cli STARTED

AR20 QUALITY cli VALIDATED

AR20 QUALITY 3/3 QUALIFIED (reference capture parityfalse, candidate and CLI paritytrue)

AR20 QUALITY-01 CLOS: 3/3 phases complete (separate reference captured/parityfalse, candidate11options/model exact/paritytrue, CLI2token verified/paritytrue), all joined; reference7.764s, model7.064s plus CLI. Full84initial/57606144statewords/993280logits/81920hiddenbytes exact, actual new kernel/runtime/IO/cache counters nonzero as applicable. Immutable oracle and report docs/measurements/flash-ar20-20261105/quality. No speed yet.
AR20 MAIN32-01 prereg before controller/prototype measure: same frozencommon source/artifacts as COMPONENTS/QUALITY, eight arms in order frozenAR10-control-start / samebinary-allnewOFF / B05-08kernels / B02-04attention / B08+B09finishmix / B10+B11hostIO / compatibleB02-B11 / frozenAR10-control-end. B01 current adaptation rejected after audit and excluded, B12 excluded from decode composition after prereg replay worse decode misses pending finalsourceaudit, kept opt-in/quality11alreadyPASS. Same unchanged priorALL12 thirteenflagsON, old7optionalOFF/dynamicreadersOFF, model65c89531 EXL3avg2.05/M5 24GiB, cache3GiB/4readers/no lookahead/prefixOFF, MAIN32 one warm+one measured32generated/31decode/context4096, benchmark180s/group240s, exact complete text+hash golden on each warm and measured/ARonly. Before any speed, reuse immutable independent reference to rerun ONLY model comparison with B12OFF for final10-option composition (affected cache path); no repeat reference/CLI2token. Actual all10 path counters mandatory; real32token bridge warm/measurement checks quality across remaining groups. NewOFF intentionally checks added-code dormant cost; oldfrozenstart/end drift explicit. No full campaign each detail, no gain addition or minimumthreshold, audit weak/negative adaptations beforedecision, smallcompatiblevariants kept. Conditions Codex/desktop unisolated/no other known inference/compilation/prover; concurrent short CI Python controls mayrun, not sustained speed claim. Do not benchmark before final qualityvariant gate PASS; all children timeout/cleanup and partialfailedreportfalse. Evidence planned docs/measurements/flash-ar20-20261105/main32.

AR20 B12 auditCLOS beforedecodecompositiondecision: source-only review 82bb6968, no replay rerun. Same48x53slots/26protected, same two-generation warmup/no reset, original routing hit order then sorted misses exactly llama.cpp, no adaptation fault found. Decode misses SLRU +1.7674%MAIN/+1.4473%HOLD, prefill -1.8394%/-2.5362%; miss ratios not throughput. Identical phase IDs/stable SLRU plausibly explain repeated counts while LFU clock/frequency ages. B12OFF AR composition, candidate retained opt-in for unmeasured prefill potential; numerical model11options PASS includesactual48SLRU/layer reservations. docs/.../slru-audit/{README.md,audit.json}. B12Kani remains timeout/~81s solve, neither proof nor counterexample; domain10/11slots/6promotions+4symbolictransitions/unwind40 unchanged.
AR20 proof receiptscopied metadata-only from b67a63b1(attention),c24c933d(kernelmask),10ab9526/ef11b1b6(IO). New targeted totals7harnessPASS933obligations26covers plusSLRUtimeout; CPUboundedguards only, notMetal/arithmetic/concurrency/fullgeneration proof. Existing globalKaniinventoryICE remains unverified. Archives docs/.../{attention-proofs,kani-kernel-mask,io-proofs}, sourcefunction hashes retained.

AR20 MAIN32-01 selected-quality STARTED

AR20 MAIN32-01 selected-quality VALIDATED numerical-gate

AR20 MAIN32-01 control-start STARTED

AR20 MAIN32-01 control-start VALIDATED 4.847053096280905

AR20 MAIN32-01 new-off STARTED

AR20 MAIN32-01 new-off VALIDATED 6.536786517329563

AR20 MAIN32-01 kernels STARTED

AR20 MAIN32-01 conditions snapshot after first freshfrozencontrol4.847053096tok/s: no thermal/performancewarning orpowerstatusreported bypmset; swap3686.88/4096MiB used (no abort as userdirected), Equibop32.5+27.1%CPU/WindowServer13.3/Wallpaper7/VTDecoder5 knownactive. Only campaignCLI identified asmodelprocess. Do not comparedirectly previous9.17/8.35 historicalor attribute slowdown; currentgroupmatrix/endcontrol willqualifydrift. docs/.../main32/conditions.json.

AR20 MAIN32-01 kernels VALIDATED 8.14990291844845

AR20 MAIN32-01 attention STARTED

AR20 MAIN32-01 attention VALIDATED 6.152138719492336

AR20 MAIN32-01 finish-mix STARTED

AR20 MAIN32-01 finish-mix VALIDATED 4.78525797856386

AR20 MAIN32-01 host-io STARTED

AR20 MAIN32-01 host-io VALIDATED 5.011479859152707

AR20 MAIN32-01 compatible STARTED

AR20 MAIN32-01 compatible VALIDATED 8.92249556886708

AR20 MAIN32-01 control-end STARTED

AR20 MAIN32-01 control-end VALIDATED 5.096781230012872

AR20 MAIN32-01 CLOSED eight MAIN32 groups, no sustained throughput claim

AR20 MAIN32-01 CLOS: all8groups/+selected-quality fullmodel PASS,16/16new MAIN32warm/measured outputs completegolden, alljoined. Fresholdfrozencontrol4.847053096/end5.096781230tok/s (+5.15216%drift), samebinarynewOFF6.536786517, kernels8.149902918, attention6.152138719, finishmix4.785257979, hostIO5.011479859, compatible10 8.922495569. Component/state/logit/CLI parity qualified, group speed singlepoints/exploratory only; 10tok/s not reached. Do not infer individualbenefits/sum groups or attribute old/newOFFcompiler gap to anycandidate. Adaptation audits clean so far: B02scratch36allocations/row~9.51MB+secondcombine, B03key<=128 no futurewindowloadbutextraregisters; B04onlydispatch/binding saving, samecompute; B09holdsallfinishtilllastcoldreads and20CTA640threads/mix64active; B10fewspinhits vsfallbacks, B11onefstat/record. Retaincompatiblecandidates OFF/optin, B01performanceREJECTEDafteraudit and B12decode-missOFF retained. Reports docs/.../main32/report.json, runtime-cost-audit and attention audit forthcoming.
AR20 CONFIRM-01 prereg BEFORE controller adaptation/rerun: only necessary samebinary OFF/compatible10/compatible10/OFF (ABBA), same frozencommon CLI/source/model/checkpoint/protocolcache3GiB/4readers MAIN32onewarm+onemeasured/context4096/ARonly. This repeats MAIN32-01 newOFF6.5368 and compatible8.9225 to test reproducibility after +5.15%endpointcontrol drift and separate group/source binary differences; no new modelcapture/component repeats because exactqualified10 composition unchanged. Validate existing selected-quality receipts+immutableoraclehash and reuse fullmodel/CLI qualification,16prioroutputs; all8new warm/measured outputs mustequalgolden. Fourprocess240s/bench180s, flagsstrict/groupjoin/failedreportfalse, new docs/.../confirmation report, preserve originalcontroller/hash snapshot before adaptation. No additional parameter sweep or individualfullcampaign. Source/proofs/builds stopped, desktopconditionsknown and endpointdriftreported; no promised10tok/s.

AR20 CONFIRM-01 off-start STARTED

AR20 CONFIRM-01 off-start VALIDATED 6.08263887817464

AR20 CONFIRM-01 compatible-A STARTED

AR20 CONFIRM-01 compatible-A VALIDATED 5.209880344804168

AR20 CONFIRM-01 compatible-B STARTED

AR20 CONFIRM-01 compatible-B VALIDATED 5.0764818730560615

AR20 CONFIRM-01 off-end STARTED

AR20 CONFIRM-01 off-end VALIDATED 9.564412488177737

AR20 CONFIRM-01 CLOSED 4 MAIN32 groups, no sustained throughput claim

AR20 CONFIRM-01 CLOS all4processes/all8goldenoutputs/joinPASS, speedNONCONCLUANT: samebinaryOFF6.082638878/end9.564412488tok/s (+57.24%drift), compatibleON5.209880345/5.076481873, firstscreen8.9225 not replicated. No reliable gain orregressionattribution/10tokclaim; no sourcechanges/newcompilation. Auditsbeforedecision preserved; runtime10 composition notpromoted, optionskeptOFF. Strongdesktop/systemvariation doesnotjustify closinguserapps/reinstatingswapstop.
AR20 KERNELS-CONFIRM-01 prereg before trial/controller edit: finalbounded confirmation only B05-B08kernel4, which showed8.1499 firstscreen vsnewOFF6.5368; sharedruntimecomposition variable rejected asunprovenbenefit, notremovingcorrectcandidates. SamefrozencommonCLI/lib/no newcode or parameterprototype. Reuse immutableALL12reference and rerun only fullmodelcomparison withfourmacrosON/runtimenewOFF (actualkernelbits15, allnewruntimecounters0), then samebinaryOFF/4kernelsON/4kernelsON/OFF MAIN32onewarm+onemeasured each, identicalcache/model/flags/context/goldentext/hash, processlimits/join. This is new kernel-only composition qualification (affectedpaths), not repeatunchangedinitial84oraclecapture/CLI2token. Evidence docs/.../kernels-confirmation. Preservebothcontrolleroriginalandconfirmationrevision; lints/selfchecksbefore. Strong endpointdrift marks speednonconcluant, no endlesssweep/retry/claim, target10onlyifactualmeasuredandqualified. No GPU compile/prover/otherinference alongside.

AR20 KERNELS-CONFIRM-01 selected-quality STARTED

AR20 KERNELS-CONFIRM-01 selected-quality VALIDATED numerical-gate

AR20 KERNELS-CONFIRM-01 off-start STARTED

AR20 KERNELS-CONFIRM-01 off-start VALIDATED 6.096655541916403

AR20 KERNELS-CONFIRM-01 kernels-A STARTED

AR20 KERNELS-CONFIRM-01 kernels-A VALIDATED 5.151793653048387

AR20 KERNELS-CONFIRM-01 kernels-B STARTED

AR20 KERNELS-CONFIRM-01 kernels-B VALIDATED 5.269744404222035

AR20 KERNELS-CONFIRM-01 off-end STARTED

AR20 KERNELS-CONFIRM-01 off-end VALIDATED 8.94999705129355

AR20 KERNELS-CONFIRM-01 CLOSED 4 MAIN32 groups, no sustained throughput claim

AR20 proof-count correction after original log inspection: root B01/B10 guards.log contains two SUCCESSFUL harnesses, each0of1failed, total2reported assertions/7covers (prior3checks was a counting error, retained above). Therefore newtargeted total7harnessPASS932reportedobligations/26covers plus1SLRUtimeout, not933. Logsunchanged, boundsandlimitationsunchanged; receipts preserve argv notserialized asunknown ratherthaninvented.

AR20 KERNELS-CONFIRM-01 CLOS: fullmodel kernels-only fourmacros actualbits15/newruntime0 exactstate/logit/archive/continuation PASS; fourMAIN32process/all8warm+measuredgoldenoutputs PASS/alljoined. OFF6.096655542/8.949997051tok/s, ON5.151793653/5.269744404tok/s; endpointdrift+46.801750%. SpeedNONCONCLUANT underlargevariation, earlier8.1499 notreplicated; no boost/defaultpromotion and10tok/s notachieved. All12research/prototypes/componentgates and chosenmodelcompositions tested; commonMAIN32matrix+twoessentialconfirmationcampaigns32/32completegoldenoutputs, allprocessesjoined, noGPUtrialpending. Weak/negativeadaptationaudits done beforedecision; keepcorrectboundedoptinexperiments withlimits, notproductionboostclaim. No furtherbenchmark retry inthisbatch. Nextonly integrateCI cfg (test-only; sameactiveASTforDIRECTlibtest andabsentinreleaseCLI), lexicalinventory andPythoncleanup, runaffectednoDirectCPU/CIchecks, documentation/PRpublication. MeasuredGPU/Rustfunctions/mathremainfrozencommon; cfgpatch doesnotinvalidate samefeaturegeneratedcode.
