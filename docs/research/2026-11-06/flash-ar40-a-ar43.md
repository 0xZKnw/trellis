# Flash · AR40 à AR43 — 2026-11-06

[Journal du mois](../2026-11.md) · [Recherches](../README.md)

## AR40-TRIAGE-147-152 — revue demandée, 2026-11-06

Avant nouvelle analyse : relus AR39/#147, historiques AR20/30/35 et journal. Base de lecture main71530f09dfbc2f698b240d6bbfd6ebea09bd39fc ; worktree isolé codex/flash-ar40-triage-20261106, modifications racine préexistantes préservées. Demande : examiner #147 à #152 et prioriser les boosts Flash Next AR, sans MTP/DFlash ni AR3/AR4. #148/#151 sont des PRs ; séparer publication/correction et gain moteur. Contrôle de revue : les écarts proposés dans #149/#150/#152 existent-ils encore sur le main actuel et quelles fiches se recouvrent ? Réutiliser les données AR39 et références existantes ; aucun prototype, compilation, proveur, modèle ni benchmark GPU. Si une réanalyse CPU est utile, noter sa source/empreinte et ne pas la présenter comme une nouvelle mesure de tok/s. État EN COURS lecture des fiches, des annexes et des vrais callers ; qualité/performance d’une implémentation NON TESTÉES.

AR40 contrôle CPU préenregistré avant calcul : vérifier la propriété de l’annexe #150 (29.57893% de fenêtre couverte par des pread experts) sur le CSV AR39 déjà versionné, attendu SHA256cd5d9e2bcffcc302cdddf89eeac0d5b44033f2979d83f6371edb9c66721567fe. Fenêtre39704398458..54678780500ns, exclure5120Bembeddings, exiger19554appelscontenus/127embeddings/19427experts, aucun appel frontalier ni erreur, union indépendante via fusion des intervalles et balayage des deltas. Aucun nouveau profil/model/bench, ne pas appeler ce résultat NAND ou débit moteur.

AR40-TRIAGE CLOS — revue achevée, aucune optimisation implémentée/validée en débit. #148/#151 fusionnées vérifiées, pas de nouveau gain AR de leur seule intégration. Écarts principaux toujours présents sur main71530f09 : P02attenteHC/GDNavantP, P01contrat53slotsRust/Metal+bitsetu64, P03/P07septbuffers/tablesT05, P08Qindexinutilesavant2052positions, P05collecteallocationsavantpremierenqueue. Recouvrements #149/#150 dédupliqués ; grands lots#152préfill/MTPécartésdupérimètreARcourt. OrdreproposéP02puisP03/P08, capacité64séparée avecT05effectif, P05I/O ; recordsretirés/kernelsensuite. Aucun scénario chiffré pris pour gain.

AR40 réanalyse CPU CLOS REPRODUIT donnéesexistantes : SHA CSVattendu/19554appels/127embeddings/19427experts/22964668812Blogiques, union4429262048ns=29.57893044%, débitlogiqueconditionnel5.184761832Go/s, max4appels ; fusionintervallesetbalayagedeltasconcordants, zéroappelfrontalier/erreur. PasNAND/GPUidle/TPS. ReplaycapacitéNONREFAIT, ratioshistoriques #150 explicitementattribués/conditionnels. Rapport [AR40](../../../docs/measurements/flash-ar40-triage-20261106/README.md) et reçu. Étatlocaldocumentaireseulement, paspush/PRnouvelle/moteur/appmodifiés ; aucunprototype/build/prover/GPU/testnouveauniessaiencours. Worktreeutilisateurpréservé, sanssubagent.

## AR41-P02 — chaîne GDN vers routeur, AVANT implémentation

Demande utilisateur : réaliser le tri AR40 et aller vite, contrôles indispensables seulement. Base71530f09, FlashNextEXL3avg2.05/H4/M5/AR128, MTP/DFlashOFF, T05+AR2+13défauts conservés. HistoriqueAR39/AR35/AR30 relu ; mécanisme distinctAR3/AR4abandonnés. Hypothèse : supprimer la frontière synchrone GDN→P sur36couches. Choix étroit : **encoder GDN et P dans le même CB** plutôt que créer deux propriétaires asynchrones pour une première variante supplémentaire. Mêmes kernels/ordre/calculs ; conserverHséparé avantreadbackP et l'attentephysiqueCPU desroutes. Nouveauflagstrictopt-inMLXL3_NATIVE_GDN_ROUTE_CHAIN, gardesT05+hc_gdn+FP32+workspaceOFF, trace/capture/fallbackanciensinchangés. Les producteursMoEprécédents doiventêtre validés/libérésavantHsuivant(Pipelines.activeunique), maisaprèslasoumissionGDN/P ; nepasattendreGDNpourleslibérer. PublicationétatGDNseulementaprèscomplétionduCBcommun, rollback/error/dropdraininchangés.

QA minimale utile : gardeCPU+Kani réel(tentativeborne),fmt/Clippy/builddirectchat, testsCPUaffectés ; untestphysiquesélectionné contrôlecommande/états/logits/hidden/continuationetfautes, vraiCLI128goldenavantvitesse. Uniqueécran128warm1+mesure1OFF/ON/OFF,mêmescache3GiB/53slots/readers4/depth0/prefix0/MAIN87/ctx4096/T0. Empreintessources+binairesgeléesavantGPU, pascompile/prover/autremodèleconcurrent, aucunefermetureapp/swapabort/pausefroid. Miseàjourimmédiatedeséchecs ; PRdèslotqualifié, pasmerge/release/appinstallée. État EN COURS source, vitesse NON MESURÉE.

AR41 CPU : premièrecompilation échoue sur inférence du type du masque dans le nouveau test (u8&i32), log conservé ; annotationu8/u32corrigée. Clippystrictalltargets/chatPASS,67testflash_supportPASS/0ignoré. Kani ciblé réelPASS en4.88s (gardebooléenneproduction, pasMetal/concurrence), obligations/coversàrevuefinale. Inventairenatifpremiercontrôle détecte3deltasAR41etunécartLFM3déjàprésentsurmain71530 ; baselineLF3revue et remiseàjour avec les appels nouveaux dufixcache déjàfusionné, pasdechangementLFM3runtime. Binairelib/CLIreleaseencompilation, pasGPUlancé. Contrôleslimitésauxcheminstouchés àdemandeutilisateur.

AR41 gelCLI34addd47/libtest74e64c1c/276sources. Premierpréflightwrapper échoueAVANTGPU(importnative_json_process, PYTHONPATHscriptsabsent), reçuconservé ; invocationcorrigéePYTHONPATH=scripts, aucunbinaire/sourcecalculchangé. Inventairetestmetadataancienredsurmanifestedeproofnouveaunomconservé ; nouveauharnessajoutéaulistedechangementsattendus,11testsPASS/2subtests/0ignoré. Kani17assertionsSUCCESS/4coversSATISFIED revus,1harnessPASS, paspreuveGPU. Plusdecompilateur/proveractif avantmodèle.

AR41 physique CLOS failed parity=False joined=True ; vitesse nonmesurée.

AR41 physique1 FAILED/tousjoints avantvitesse : compteurprises2/36 (logitsdelapremièreligneégauxmaisQAincomplète, parityfalse). Audit : gardeT05availableinclutActiveH/Fprécédent ; 34frontièresdeferredfallentavantlenouveauchemin. CorrectionpréenregistréeAVANTnouvelessai : distingueradmissionstructurellepourENCODER P et disponibilitéexclusivepourSOUMETTREH. AncienneAPIHCgardeavailable, nouvellevoieencodeGDN/Pavecguardstructurellepuisvalide/libèrepreviousFavantwith_pending_gate ; gardeavailableHréelleetone-shotinchangés. Mêmesmaths/protocole/compteurs36, pasretraitcontournantlecontrôle. RebuildciblépuisuniqueQAcorrective, pasvitesseavantPASS.

AR41 correctionducompteKani : le «17assertions» précédent étaiterroné ; décompteréeldujournal {"SUCCESS": 247, "SATISFIED": 4, "UNREACHABLE": 6} ;1harnessachevé,4couverturesSATISFIED, modèleCPUboolseulement.

AR41 physique CLOS failed parity=False joined=True ; vitesse nonmesurée.

AR41 physique2 FAILED/tousjoints avantvitesse :36prises et36CBretirésavec logits/hiddenpremièreligneégaux passent ; contrôleexport/continuationcombinééchoue. Auditsource : forward_trace désactive déjàdeferredwrite maistraverseGDNforward_deferredsansparamètreexport ; nouveaugardeP02manquaitdonccecontexte. Correctionpréenregistrée : scopedoverrideRAIIduseulflagP02danshiddenpourtrace/capture, restaurationycompriserreur ; paschangementT05/arithmetic/états. SéparerlesassertionsQAexport/correctionpourdiagnostiquediscriminant, gardercompteurs36etoraclesinchangés. RebuildcibléR3, uniquetestcorrectif,puisvitesse siPASS. ÉchecsR1/R2 conservés dansleursdossiers.

AR41 physique CLOS validated_physical_regression parity=True joined=True ; vitesse nonmesurée.

AR41 vitesse control-before validated_output ; brut /Users/justin/.codex/worktrees/flash-ar40-triage-20261106/mix-stq1_0/docs/measurements/flash-ar41-gdn-route-20261106/control-before/report.json

AR41 vitesse gdn-route validated_output ; brut /Users/justin/.codex/worktrees/flash-ar40-triage-20261106/mix-stq1_0/docs/measurements/flash-ar41-gdn-route-20261106/gdn-route/report.json

AR41 vitesse control-after validated_output ; brut /Users/justin/.codex/worktrees/flash-ar40-triage-20261106/mix-stq1_0/docs/measurements/flash-ar41-gdn-route-20261106/control-after/report.json

AR41 CLOS VALIDÉ opt-in AR128 : physiqueR3PASS1/0ignoré/442filtrés,2tokens×36prises/36CBretirés, full-logits/hidden et57606144motsétatsfinis/84tenseursparcasexacts, initiallogits+premiertenseurindépendants, erreursP+previousMoE/rollback/retry/exportflagrestauréPASS. CLI128×6golden/tousjoints. OFF9.51339051273952 / ON10.112197853717872 / OFF9.494652361340602tok/s, gainvscontrôlesmoyens~6.40%, dérive−0.197%. AucunprofilGPUperkernel/temperaturemesurés. Rapport docs/measurements/flash-ar41-gdn-route-20261106/README.md. Kani247SUCCESS/4SAT/6UNREACHstdinspectés, domainegardebooluniquement ;paspreuveMetal. Pasdenouveautestgénéral/GPUhorsQAaffectéeàdemandeutilisateur. Codeopt-inlocal, défautinchangéenattendantcompositionP03/P08 ; PRenpréparation, pasmerge/release/appinstallée. EssaisR1/R2FAILEDconservés/hash+logs(R2binaireécraséaugelcorrigé), aucunrecyclagedelesdébits. Aucunessaiencoursaprèsécran.

AR41 publication EFFECTIVE PR156 https://github.com/0xZKnw/mlxl3/pull/156 heada5a6a454/base71530f09. CIexactconsultée17jobsqueued/in_progress, pasverteannoncée. P02opt-inqualifié+6.399%surécran128, défauttemporairesentaitcompositionP03/P08. Essaisclos, tousprocessusjoints.

## AR42-P03-P08 — AVANT prototypes, 2026-11-06

Utilisateur demande réaliserlespistesAR40 etréduiretestsau strictnécessaire. Basea5a6a454(P02PR156), travailisolébranchecodex/flash-ar42-workspace-index-20261106. CompositionbaselineP02ON/T05+AR2+13défauts, MAIN87/128générés127decode/cache3GiB53slots/readers4/depth0/ctx4096/prefix0/T0,MTP/DFlashOFF. Deuxflagsstrictsopt-in indépendants MLXL3_NATIVE_HOT_WORKSPACE etMLXL3_NATIVE_QSA_INDEX_KEY_ONLY.

P03 : recyclerles5buffersnumériquesH(prepared102400,partial102400,gate12800,activated12800,slab51200B), poolglobalunique281600B/instanceGPU sousleaseActiveexistante ; map/argumentresteàchaquetransaction(P07distinctnonimplémentéici). BailH/Favantretourpool, stockage/device/taillesstricts, erreur/cancel/drop/poison etreset. Pasrecyclage desrecordsSSD ni sortiemixFP32retenue. AdmissionAUXexistantecouvreles5buffers ; compterlapersistanceréelleetviderau release_idle_stateaprèsdrain.

P08 : utiliserlescorpsQMV/finishH128canoniquesavecbaseglobaletile32 etTILES_N40 inchangés, sortiesK128compactes, splits/NT/ordre/castsoriginaux. SeulindexQSA2560→640éligible, residentformatsqualifiés, traceOFF,count≤512 ; premierQaupasoffset2051/2052positionsfallbackfull640. Projectionentréeinchangée ; tail/blit etpoolKutilisentoffset0pourKcompact,1024pourfull. AucunQnoninitialisé exposé. TesterKvsfullprojection,tail/blocs ettransition2046..2053composantseul,orphelins/annulation/repriseetlogits/étatsvraiCLI.

QA cibléeavantvitesse : Clippy/build/fmt, CPUhelpers/Kaniréelsbornesetgéométrie, uncomposantworkspace etunindexQSAphysiquessélectionnés, puisparitémodèle/CLIcomposition avec compteurspositifsetoraclesindépendants. Réutilisercontrôleursbornésexistants ; pasnouvellecaptureGPU/suitegénérale. Aprèscomposantsexacts, uniqueécran128 contrôle/composition/contrôle, pascampagnecomplèteparmicrogain. Snapshotsavanttoutretrait ;prometteurscompatiblesconservés, dérive≠rejet. Pascompile/proofautremodèlependantGPU. État EN COURS source, performancesNONMESURÉES.

AR42 source/CPU : trois erreursdecompilationpré-GPUconservées (empruntclosurePSOaprèsmoveddevice, associatedinspectinexistantdansharnais, placementinitialduguardrecyclabledanscompleted&selfaulieudeDrop). Corrigéesavantmodèle ; ClippyalltargetsPASS,68testflash_support et4device_hot_policyPASS/0ignoré, Metalcompileproduitcheck.air (warningshistoriques, paserreur). RaffinementdeslifetimesAVANTQA : uneFnonencorecommittée peutretenirlesbuffers, doncnepasrecycler sonworkspace mêmeaprèsH ; Dropne rendlepoolqu'aprèsHterminaletFabsenteouterminale, nouveauhelperKani/guardtestunsubmitted. ProfilageinterneP02scopeparentcorrigé#[cfgtest]etvérifiédansQAcompositionexistante, pasdeprofilagesystème. FinitudedesK128/tails/blocs ettracecourteoffenplusdutransitionsparse. AucunevitesseenregistréeAR42.

AR42 workspace CLOS validated_physical_gate parity=True joined=True ; vitesseNONMESURÉE.

AR42 index CLOS failed parity=False joined=True ; vitesseNONMESURÉE.

AR42 QA1 : workspacePASS1/0ignoré/447filtrés,256000Halfexactes,15réemplois,7→2requêtesMetal partransaction,poison/Fjoin/unsubmittednonrecyclé/idleclearPASS. IndexFAILED«compactkernel fellback», aucunmodèle/vitesse après. Auditsource : indexréelutiliseDÉJÀfixedK2/CB2/NT1/split1 ; gardeinitialeexcluaitfixed/staticettestdétecteabsence deprise. Correctionpréenregistrée : spécialiseruniquementceformatetlePSOfixedactif, corpsfixedinchangé+baseN32/grid8, pasremplacementparqmv dynamiquepluscoûteux. Autresformats gardentfull640. Garderoraclemêmes128Half/tails/blocs/transition/trace ; petitevalidationdebugcomposantavantrebuildreleasepourévitercompilationsinutiles. Unseulmodèle/composantGPU, aucuncompiler/proverconcurrentpendanttest.

AR42 indexdebug2 : kernelcompactK128 vsfull640 exact/finis passe ; harnais échoueensuitesurlecturehôte deblocsPrivate («invalidhostread»). CorrectionHARNAISSEULE parvraiexport_bytesGPUblit, mêmescomparaisonsdebits/tailles/transition, pascontournementdesoracle. ProductionP08inchangédepuisfixPSOfixed ; debugciblérejouéavantrelease. SourceKanicibleP08désormaisstrict[2560,640]/K2CB2NT1split1 avecfixedKey0actif ; autresformatsfallbackfull640, pasvariantedynamiquepluscoûteuse.

AR42 indexdebug3 échoueencoreuniquementdansharnais : export_bytes exigevuecouvrantbufferentier, paspréfixeblocs. VraieAPIdelectureidentifiée(view.rs103–126) ; lecturedupayloadentierinitialisépuiscomparaisondupréfixeprécisexercé, taillespositives/fulltailinchangées. Aucunparamètre/kernel/productionchangé. Échecconservé, debugindexseulrelancé, aucunprofil/vitesse.

AR42 debugindex4PASS : K128exactfull640,8offsets2046..2053 tails/blocs/positionsfinis ettracecourtefallback,1test/0ignoré/447filtrés. Modèledebug1 échouesurl'invariantdeprofilage «HCrouteeventinsidetriple» avantcomparaisonglobale ; spanHC/GDNdéplacéjusteavantencodageMLP/routeur (#[cfgtest]seulement), parentGDNconservé. Celacorrelabaslamêmeanciennefrontière sémantique, aucunecodeexécutablereleasechangé. Gardercheckancestryetnonvide, pasdésactivationdugarde. Rejouerlemodèledebugciblé avantcompilationrelease ; écheclogconservé.

AR42 debugmodèle2 PASS1/0ignoré/447filtrés : deuxsorties,36P02prisesparcas,mêmes88/100CB,57606144motsétatsexacts,oracleinitialindépendant,rollbackP/previousMoE/couche20etprofilancestryPASS. Avantvitesse : gelreleasefinaldesmêmessources puis3gatesrelease sélectionnées,helpersCPU/KanicorrigéstrictetClippy ; pasnouvellecampagnegénérale.

AR42 CPUfinalFAILED67passés/1échec : testgéométrierestaitsurancienprototypeNT2/CB0/split2aprèsresserrementfixed. Correctiontestuniquement : casacceptéK2CB2NT1split1→8groupes, rejetsNT2/CB0/split2/formatsalternatifs. Productioninchangée, logéchecconservé.

AR42 workspace CLOS validated_physical_gate parity=True joined=True ; vitesseNONMESURÉE.

AR42 index CLOS validated_physical_gate parity=True joined=True ; vitesseNONMESURÉE.

AR42 model CLOS validated_physical_gate parity=True joined=True ; vitesseNONMESURÉE.

AR42 vitesse control-before validated_output ; brut /Users/justin/.codex/worktrees/flash-ar40-triage-20261106/mix-stq1_0/docs/measurements/flash-ar42-workspace-index-20261106/control-before/report.json

AR42 vitesse workspace-index validated_output ; brut /Users/justin/.codex/worktrees/flash-ar40-triage-20261106/mix-stq1_0/docs/measurements/flash-ar42-workspace-index-20261106/workspace-index/report.json

AR42 vitesse control-after validated_output ; brut /Users/justin/.codex/worktrees/flash-ar40-triage-20261106/mix-stq1_0/docs/measurements/flash-ar42-workspace-index-20261106/control-after/report.json

AR42 CLOS NON CONCLUANT vitesse / correctionVALIDÉE : release3gatesPASS,68+4CPU/11metadata+2subtests,Clippy/fmt/releasePASS,Kani3réelsPASSgéométriecorrigée. AR128 P02ON : 9.91354900595736 / 9.862855920595234 / 9.844882855963315tok/s, vscontrôlespoolés-0.164%,dérive-0.693%. Sixsorties128golden/tousjoints. Pasdegainétabli,P03/P08OFFpardéfaut, prototypeoptionnelcorrectnumériquementconservépourrevue ; pasinstallation/merge. [Rapport](../../../docs/measurements/flash-ar42-workspace-index-20261106/README.md). Aucunessaiencours. CIprécédentePR156consultée : buildLinux/inventairePASS ; DesktopSwiftchecktype-timeoutdansResponseUIpréexistant, Kaniancienharness600stimeouts/process_erroretICEtests, nonvert. FichiershorsdiffAR41, noncorrigésdansoptimisation.

## AR43-P01-P05 — AVANT modification, 2026-11-06

SuiteautoriséeAR40/#150, source04d42828. AR42P03/P08neutresOFF ; baselineP02ON,T05+AR2+13défauts,53slots/cache3GiB. P01 : capacité64stricte opt-in MLXL3_NATIVE_DEVICE_HOT_SLOTS=64, cache3.625GiB(64slots), mêmeT05effectif. SourceMetalesttoujourscompiléedepuissourceembarquée(gpu.rs783), pasdemetallibexternepourceskernels : unmacrocapacité53/64uniquegénéréaveclacapacitéhostgarantitABI, pasduplicatede5kernels. Snapshot/bitsetu64bornésà64, pas80/107. Hypothèseconditionnelleannexe#150~12%missesenmoins, coût11×48records=658950336B(~0.614GiB) ; pasgainTPSprésumé.

P05 : préparerlesdescripteursetvalidertouslesextents/ownercountavanttravail, puisallouer/réutiliserunenqueueàlafois. CorefallibleiteratorréutiliseReadBatch/Ticket/Drop/deadlineexistants ; erreurmilieudebatchdrainecequiestdéjàenqueuedouconserveownershipworkerencasdetimedout. FlagstrictMLXL3_NATIVE_EARLY_READS opt-inpourcomparaison. Régressiondéterministevraifichier/premierticketretenu : premièrelectureenqueuedavantallocation2, erreurallocation2etcleanup/retry, gardeextents etownererrorsavantjobs.

Vérificationminimale : helpersCPU/Kaniréelsadmission53/64etbornesbitset/plan, Clippy/fmt/builddirectchat/inventaire. Composant64tousbindingsavecoraclecanoniqueindépendant, physiqueSharedreused/EOF/errors, modèle2tokenslogits/états/recoveryetcompteurT05/P02positifsà64, puisuniqueécranCLI128goldencontrol53/64+early/control53,warm1+mesure1. Pascompil/proof/modèleconcurrentGPU, MTP/DFlashOFF, MAIN87/readers4/depth0/prefix0/ctx4096/T0identiques, conditionexternesobservéesseulement. ActiverpardéfautP02déjàqualifiéM5 ; P01/P05uniquementsiqualificationpositive, sinonopt-inexplicite. Aucunmerge/release/appinstallée. EN COURS source, vitesseNONMESURÉE.

AR43 CPU26passés(5hot+21reads),5physiquesignorésnoncomptés ; Clippydirectchat+CPUstrictPASS,Kani2réelsPASS. Vérificationrégressionpréenregistrée : mutationtemporairecollecteavantpremierenqueuedanscorefallible, testpremierticketdoitéchouer ; restaureravantgelsGPU. Qualificationphysiquecomposants/modèleenDEBUGexactsource +CLIrelease128 ; pasrebuildlibtestreleaseinutileàlademandedetestsminimaux.

AR43 bank64 CLOS validated_physical_gate parity=True joined=True ; vitesseNONMESURÉE.

AR43 reads CLOS validated_physical_gate parity=True joined=True ; vitesseNONMESURÉE.

AR43 model CLOS validated_physical_gate parity=True joined=True ; vitesseNONMESURÉE.

AR43 physiqueDEBUG3gatesPASS1test/0ignoré/452filtréschacun :64slots/163840Halfcanonique/281600comparées,16Hréels+stale/retirebit63/mutant ; Sharedreuse2/fresh2/EOF/invalidplan ; modèle57606144motsétatsexacts,36P02prises/token etcontrôleP02defaultsansoverridePASS. RégressioncollectmutationRED/restauréeGREEN. MétadonnéespremièrerelanceFAILED10passés/1écart .try_clone dûauxtestsinvalidplanajoutésaprèsinventaire, référencerevueetmiseàjour ; pasruntimechangé. CPUKani85checks0fail/6covers(capacité)et1check0fail/2covers(plan) ; aucuneconcurrence/Metalprouvée.

AR43 vitesse control-before validated_output ; brut /Users/justin/.codex/worktrees/flash-ar40-triage-20261106/mix-stq1_0/docs/measurements/flash-ar43-cache-reads-20261106/control-before/report.json

AR43 vitesse cache64-early validated_output ; brut /Users/justin/.codex/worktrees/flash-ar40-triage-20261106/mix-stq1_0/docs/measurements/flash-ar43-cache-reads-20261106/cache64-early/report.json

AR43 vitesse control-after validated_output ; brut /Users/justin/.codex/worktrees/flash-ar40-triage-20261106/mix-stq1_0/docs/measurements/flash-ar43-cache-reads-20261106/control-after/report.json

## AR43-AUDIT — revue demandée avant publication

PropriétéhistoriqueAR43àrevérifier : neutralitémesuréen'est-ellequ'unfallback53/flagP05inactif ? LectureABI/callers/requests/readyAVANTnouveaucontrôle. ReçusCLIexécutésmontrent53/64/53slotsréels etallocations6614138880/7280246784/6614138880B. submit_shared_fresh→submit_shared→start_shared→start_shared_reusing atteintbienlecorelazy ; pasbypassT05. Lacunedepreuveidentifiée : QAmodèlecompteP02maisnepubliepaslesprisesP05/T05globales. Ajouterseulementcompteurs#[cfgtest]etassertionspositivesréelles, rejoueruniquegate modèleDEBUG10s ; aucunchangementexécutablerelease, pasnouvellemesuredevitessejustifiéesauféchec. Lesdeuxflagsrestentmesurésensemble : résultatnepermetpasderejeterindividuellementP01ouP05. Chercherrisquesretirebit63/ABI/ownerDrop/queues etvalidationavantallocation ; conserverpreuveancienne.

AR43 model CLOS validated_physical_gate parity=True joined=True ; vitesseNONMESURÉE.

AR43-AUDIT4 — avant contrôles du tableau : diagnostic natif MAIN87 warm128+mesure128 une fois53/earlyOFF puis64/earlyON, compteurs T05/P02/misses et golden128, sans profiler ni vitesse diagnostique. Micro séparé10records Shared temporaires : timestamps test-only juste avant read_exact_at et après allocation, OFF/ON, scheduler libre, aucun délai forcé ni assertion de timing ON. Relever RAM/compression/allocations des CLI release déjà exécutés. Aucun runtime release modifié, ni Kani helper CPU touché.

AR43-AUDIT4 pread validated_observation parity=True joined=True ; observationciblée,pasTPS.

AR43-AUDIT4 slots53 failed parity=False joined=True ; observationciblée,pasTPS.

AR43-AUDIT4 microPASS :10recordsvaleursintégralesexacts, premierpreadOFF395625ns/aprèsfinalloc305709ns ; ON36500ns/avantfinalloc83042ns. UneobservationinstrumentéeOFFpuisON, pasboostquantifié. Counts53FAILEDavantdecodeaprèsprefill : helperforward_greedyexigeunflagdevicegreedyquiestOFFdansleCLIgelé. CorrectionHARNAISSEULEutiliseforward→greedy_from_logits, commelaCLI, sansactiverunflagdifférent. Microvalidénonrejoué ; relanceruniquementcounts53/64. TentativeClippyCPU--all-targets échouesurvision_inputconfiguréchat(absent)dansopenai_transport/mainpréexistants, pasrégressionAR ; variantepertinente--no-default-features--libmaintenue.

AR43-AUDIT4 slots53 failed parity=False joined=True ; observationciblée,pasTPS.

AR43-AUDIT4 countsR2FAILEDencoreavantdecode : greedy_from_logitsestégalementunhelperDEVICE-greedy(etnonhost), lectureduvraicallerCLI direct_bridge::select33–55faitavantnouvellecorrection. Harnaiscorrigéexactementgpu.flash_log_probs→speculative::greedy_log_prob_idàT0/penalty1 ; nespasremplacerparargmaxbrut(numericaltiesFP16), aucunflagactivé. R1/R2conservés, aucunrésultatdemissesfabriqué. Retestcountsuniquement.

AR43-AUDIT4 slots53 validated_observation parity=True joined=True ; observationciblée,pasTPS.

AR43-AUDIT4 slots64 validated_observation parity=True joined=True ; observationciblée,pasTPS.

AR43 CLOS : audit4PASS, missesdecode53=18401,64=16117(-12.412%),6096H/4572P02chaquephase,128tokensgoldenexacts. MicrohostpreadavantfinallocONPASS. Allocation+666107904B,compressionplusforteobservée,causalitéNONPROUVÉE. TPS[10.132285093305907, 10.085712408004225, 10.019308667307495],vscontrôlespoolés+0.102%NONCONCLUANT. CorrectionVALIDÉE,P01/P05opt-inOFFdéfaut ; P02ONexactM5qualifiéAR41. ÉchecspréfillharnaisR1/R2etClippyvariantelargepréexistanteconservés. SourceReleasegelée20e039d7inchangéepartest-onlyaudit. [Rapport](../../../docs/measurements/flash-ar43-cache-reads-20261106/README.md). Aucunessaiencours,tousprocessusjoints ; publicationPRenpréparation,pasmerge/release/appinstallée.

AR43 publication EFFECTIVE : PR158 https://github.com/0xZKnw/mlxl3/pull/158 empilée sur PR157/156, sources/rapport1c7a1c3f. P02 défautON exactM5 ;53slots etP05OFF par défaut, options64/P05numériquementqualifiéesmaisgainTPSnonconcluant. Aucuneapp/moteurinstalléremplacé, pasmerge/release. Tousessaisclosetprocessusjoints,7sélectionsphysiquesPASS/2tentativesharnaisFAILEDconservées. CIduheadpubliéàinspecter, aucunvertannoncé.
