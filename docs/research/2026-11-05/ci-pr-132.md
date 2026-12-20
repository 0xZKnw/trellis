# CI · PR 132 — 2026-11-05

[Journal du mois](../2026-11.md) · [Recherches](../README.md)

### PR132 CI maintenance — 2026-11-05

Non-optimization fix from `92feadef`: strict no-default/chat all-target Clippy reproduced `reused_destinations`/`fresh_destinations` dead fields in libtest. Restrict only those two fields and their initializers to `cfg(all(test, target_os = "macos", feature = "direct-metal"))`, matching their existing physical callers; CPU guards stay available. Same Clippy then PASS; fmt PASS; 19 SSD CPU tests PASS/0 ignored; existing real record-reuse Kani helper PASS1 obligation/5 covers on symbolic booleans/full usize depth, no assumptions/stubs. CPU process group 26353 absent/joined, no heavy work remains. No GPU or speed trial; Linux/remote CI not executed here (existing Native Rust ubuntu/macOS strict Clippy matrix inspected). [Evidence](../../../docs/measurements/pr132-cfg-20261105/README.md). Code local/awaiting root publication; no push by this agent.

PR132 CI-COVERAGE-20261105 CLOS maintenance: isolated exact PR132 head92feadefe01ee314fea0d5997218d752b8e9c615, no compute/shader/benchmark edits and no AR20 files touched. Read AGENTS/opti/AR10 final reports/formal-proof Python and check.yml first. Existing source inventory was not updated for reviewed AR10 configs/shader/method sites: production `python3 scripts/check_native_coverage.py` reproduced exit1 and41 differences. GitHub failed job42007354887/127177933488 retrieved with `gh run view 42007354887 --repo 0xZKnw/mlxl3 --job 127177933488 --log-failed` confirms same stale entries. Minimal repair only docs/native-coverage/mlx-sites.json + registry attribution to existing AR10 component/full-model/CLI reports; no claim that hosted CI executes GPU. New true-CLI regression fails on the old manifest (5PASS/1FAIL), then six testsPASS with repaired reference; disposable missing-config and wrong-source-path mutations each refused, restored reference accepted. Inventory now264files/204distinctconfigkeys/106distinctshaderreferences. Commands `python3 -m unittest discover -s tests -p test_native_coverage.py` PASS6/0ignored, `python3 scripts/check_native_coverage.py` PASS264files, venv Ruff check +format--check on checker/test PASS; `git diff --check` PASS. Existing check.yml already runs this complete unittest suite on PR/main, so no workflow expansion. CrossHair attempt `venv/bin/python -m crosshair check scripts/check_native_coverage.py --per_condition_timeout=2` refused No module named crosshair: formal verification not performed, production checker unchanged. AR10 numerical/proof artifacts reused without rerunning GPU, no performance measurement/no app/push/merge here; root will push the combined CI fix and inspect exact new-head runs.


PR132 CI maintenance publication — 2026-11-05: combined head2b16d1766ffa0000cf38f04954a5a2b4c4a4c930 pushed to existing PR132, two fixes only plus regression/evidence. Combined exacthead inventoryPASS264files, six inventory testsPASS, finaldiff reviewed/diffcheckPASS. GitHub native-coverage job127205703976 SUCCESS; Linux job127206217295 Clippy stepSUCCESS, remaining native tests/build underway. Flashprofile workflow42015736273SUCCESS; other workflows/jobs pending/inprogress, no globalCIgreen claim. Nativeworkflow42015736460 andRegression42015736446 inspected via connector. No runtimeperformancecode/GPU/app changed by these maintenance commits. Separate reaped cleanup investigation ongoing on isolated worktree, not yetfixedbythishead.

PR130 CI-REAP-20261105 prereg before CPU reproduction: review historical43-Drafts phase3/4 supervision (old144diagnostics/18processfixtures) for GitHub job127147306720 KeyError atguardline554. Workflow actually invokes drafts4-quality copy; drafts3 and drafts3-3g share cleanup. Reproduce using disposable CPU subprocesses/fake OS probes and bounded direct cleanup error injection, no GPU/model/Cargo. Property: every completed/failed/interrupted row has explicit truthful reaped status; terminate/kill races must not mask original failure or skip wait/report. Keep strict failure admission and record context, no get(True). Source-only fix plus focused tests/oldguard run, short deadlines and group join; strongest Python verifier attempt only if available, no installation/heavy proof during root GPU.

PR130 CI-REAP-20261105 CLOS CPU_supervision_validated: CI job41997784225/127147306720/head8c13e922 checked merge7de8ac53 and actually called drafts4-quality guard, not drafts3-3g. Its KeyError masks original stdout/row, exact CI cleanup exception unavailable. Concrete source defect reproduced by actual cleanup AST+real child reaped between poll/signal: ESRCH skips sole reaped assignment, outerfinally can publish incomplete row; initial4testregression12errors retained. Fixed4draftcopies (drafts/drafts3/drafts3-3g/drafts4): false initialstate, ESRCH tolerated, TERM/KILL eachwait5s, cleanup failure persisted/failed, PID handshake replaces sleep and guard retains strictfalse/context onmissingfield. Finalconstructor+cleanup tests4PASS/16subcases0ignored in0.07s, nativecoverage6PASS/inventory264PASS, Ruffformat/checktest+8sourcesPASS/diffcheckPASS. InitialRuff2testdiagnostics(S102reviewedASTexec/B023capturedchild) fixed and rerun. Fullactualdrafts4guard55sbound PASS24.46s:18processcasesjoined+144diagnostic/12VM/31component/17head/76nativevalidator; historicalproof/logoutputs restored, new receipts/sourcehashes [ci-pr130-reap](../../../docs/measurements/ci-pr130-reap-20261105/README.md). Other3fullmatricesnotrerun (identicalcleanup exercisedindividually); noGPU/model/Cargo/prover/benchmark. CrossHairattemptNoModule, sourceformalpropertyunverified. Workflowadds focusedtestsPR/main, noexternalCIresultclaimbeforepush; no push here.

PR132 REAP publication: 52befca7 contains bounded/truthful cleanup for four historical supervisors and regression workflow. Combined actual source inventory PASS264, four cleanup tests/16subcases PASS. Root final diff check found trailing ledger blank after append-conflict union; normalized below before final publication check. No runtime/kernel change. GitHub original trigger remains unknown because KeyError hid the cleanup exception; deterministic exit/signal race and cleanup-error cases now reproduced and covered.

AR20 finalCIreview found introducedstale Kani manifest name slru_four_actual_promotions... after pre-execution B12harnessrename; actualsource only slru_actual_promotions... exists. Existing portable tests check partitions butnotextraactualdeclarations, so didnotdetectit. Beforepatch: addsmallportableSLRUliteralproof-vs-requirednamesregression, require nonemptydeclaredproofs, reproduceREDwithstaleentrythenremoveonlyobsoletealiasandrerunaffectedPythonchecks. Actualharness/domainevidence/timeoutsunchanged; thisisCIinventoryfix notnewproofattempt/nospeedtrial. Full compiledinventory authoritative stillblockedbyknowncompilerICE locally.

AR20 QUIET-01 user-directed revision before new trial: user proposes heat then explicitly authorizes quitting apps while away and retesting. Prior campaigns remainNONCONCLUANT (controls+57%/+46.8%), no earlierdata erased. New reason torepeat: known heavyEquibop25.3+22.2%CPU/backgroundvideo, useraway/normalquitapp authorized. OnAC100%charged/no macOSthermal/performancewarningreported; temperature/frequency notyetmeasured. Quitonlyobservedheavyuserapp Equibop normally, preserveCodex/system/VPN, recordsuccess/remainingprocesses; optionalpowermetricsread onlyifpermitted/nopassword, no inducedthermalstress. RebuildfreshfinalsameRustmath withmergedtest-onlycfg+CIinventoryfix then freezeexactartifacts/currenttrackedsource beforeGPU (oldfrozencommonstillarchived), finishallbuilds/proofs, idlecool90s in <=45s chunks withupdates, observeconditions. Repeat onlyseven samebinary MAIN32groups newOFF/kernels4/attention3/finishmix2/hostIO2/compatible10/OFF, interleave OFF controls ifvariation persists; sameoriginalALL12 thirteenflags/cache3GiB/4readers/depth0/prefixOFF/32generated31decode/context4096/onewarmone measured. No B01knownslow/B12decodeworse trial, noMT P/DFlash. Newphysicalfullmodel/CLI qualification ONLY affectedrebuiltkernel4+compatible10 andnewOFFbinary beforetiming; reuseimmutableindependentreference andfullcomponentreceipts sinceGPUmath/sourcesidentical. Exactfullstate/logits/finiteness/actualpaths andrealbridgegolden/noMLX/shutdown mandatory. Alltimeouts/processgroups/defaults/oldresultsretained, sourceidentitiesdistinct, no defaultpromotion fromnoise. docs/.../quiet-01 planned; finishremainingCI/docs/PRaftercampaign.

AR20 QUIET-01 build CLOS: strictDIRECT/chatClippyPASS, CLIrelease40.30s/libtestrelease53.78sPASS. Finalfreeze549sources/headb849f5a5+documentedCItestdirtyfiles; libtest157a86d7 is BITIDENTICAL tocommon, CLIaf0bc861b4af4e9ccd3a340cdd867f9516c6b2c4fc49368d570b10ea66cd9318 changed. Thus12component/CPUproofreceipts inheritedexactlibtest; no component rerun. Fresh3phasequality bindsnewfreeze/CLI toindependentreference+10candidate andactualCLI before cooledspeed (reference/modelsamebinary repeatonlythiscampaignbinding, noper-candidatecapture). Equibop andBravequitconfirmed, AC100%; sudo-npowermetrics refusedpassword(no prompt), detailedthermal/frequencynotmeasured. No heavyCPUremaining. QUIETspeed prereg revised8arms OFF/kernels/attention/OFFmiddle/finishmix/hostIO/compatible/OFFend tointerleavecontrols; exactsameprotocol/quality/defaults. Cool90s AFTERquality, not alongsidecompilation/inference.

AR20 QUALITY reference STARTED

AR20 QUALITY reference REFERENCE_CAPTURED

AR20 QUALITY model STARTED

AR20 QUALITY model VALIDATED

AR20 QUALITY cli STARTED

AR20 QUALITY cli VALIDATED

AR20 QUALITY 3/3 QUALIFIED (reference capture parityfalse, candidate and CLI paritytrue)

AR20 QUIET-01 userrevision beforetiming: user cancelsartificial90sidle; clock.sleep45 interruptedbynewmessage after20.8389s, actual wallinterval recordedpreparation.json (-0.01s includingnormalbookkeeping), no90scoolingclaim. Appsconfirmedclosed; quality3/3PASS onquietfreeze, noGPUpendingelsewhere/builds/proofsended. FinishCIledger now and launch8MAIN32arms immediately. FullCPUfinalnoDirect379PASS10ignored/strictClippy+fmtPASS; DIRECT390PASS85ignored andstrictClippyfreshquietPASS; releasesPASS. Coverage272files/sixregressionsPASS. Kanimanifeststalealias regressionRED1fail2pass beforefix; firstcleanupmirrorstill1fail6pass16subtests, mirrorfixedthen7PASS16subtests; allfailurespreserved. AddedportableliteralSLRUdeclarationguard, manifest417obligations vswrong418includingnonexistentrenamealias. FormalKaniactualpropertyunchanged/timeoutsunchanged, nonewGPU/Rustmathchange. Python44Linux-onlyorchestrationtests skippedlocally/CIpending; no completeCIgreenclaim.

AR20 QUIET-01 selected-quality STARTED

AR20 QUIET-01 selected-quality VALIDATED numerical-gate

AR20 QUIET-01 off-start STARTED

AR20 QUIET-01 off-start VALIDATED 7.023266078206595

AR20 QUIET-01 kernels STARTED

AR20 QUIET-01 kernels VALIDATED 5.896138708685307

AR20 QUIET-01 attention STARTED

AR20 QUIET-01 attention VALIDATED 5.424945614920209

AR20 QUIET-01 off-middle STARTED

AR20 QUIET-01 provenancecorrection(légèrerevue): priorcooling_elapsed_seconds -0.008187792000000001 invalid becausePython3.9macmonotonic basesdifferbetweenprocesses. Valuepreservedasinvalid_cross_process_monotonic_delta_seconds; correctedwallclockepochinterval58.622785s(time.time), includingmessage/bookkeeping, actualclock.sleepwait20.8389s only. No90sidleoractualtemperatureclaim; no sourcecode/benchmarkchanged. Userrequestedtargetedlightreview startedSOURCEonlyparallelGPU:no compilers/provers/othermodel.

AR20 QUIET-01 off-middle VALIDATED 9.717218999867542

AR20 QUIET-01 finish-mix STARTED

AR20 QUIET-01 finish-mix VALIDATED 9.629734879755603

AR20 QUIET-01 host-io STARTED

AR20 QUIET-01 host-io VALIDATED 9.516373791857095

AR20 QUIET-01 compatible STARTED

AR20 QUIET-01 compatible VALIDATED 9.446447688105724

AR20 QUIET-01 off-end STARTED

AR20 QUIET-01 off-end VALIDATED 5.312800710893457

AR20 QUIET-01 CLOSED 8 MAIN32 groups, no sustained throughput claim

AR20 QUIET-01 CLOS afteruserappquit: actualquality3/3+selected10model PASS,8MAIN32arms16/16goldenoutputs/alljoined. Tok/s{"attention": 5.424945614920209, "compatible": 9.446447688105724, "finish-mix": 9.629734879755603, "host-io": 9.516373791857095, "kernels": 5.896138708685307, "off-end": 5.312800710893457, "off-middle": 9.717218999867542, "off-start": 7.023266078206595}. Controls7.0233/9.7172/5.3128 stronglyvariable despiteEquibop/Braveclosed, speedNONCONCLUANT; no10target/AR20defaultpromotion orcausalheatreport. Source-onlylightreview B01–B12/mapping32tokens/CLIsha/counters/offsets/tails/owners/FDs foundnonewconcretefault; sourceproofnotexhaustive. All8qualifyingnewcasescorrectbutnot12localboostclaims. UsernowexplicitlyauthorizesDEFAULT-AR10 activation ofPR13212validatedoptimisations/13flags (historical8.3498); isolatedsourcepreparationinPR132, noAR20newoptionenabled. NoGPUbenchmarkrunning; readyCPU/proof/buildgrantforAR10defaultpatch aftersourceprepared.

AR20 reporting/verificationCLOS: quietpluspriorcommonMAIN48/48completegoldenoutputs(32generated/31decode), fastB01eightadditionalhistoricaloutputs separate, allgroupsjoined/noGPUremaining. README/matrix/rawreports/independentoracles/audits/proofreceipts andlosslessarchivesstaged; originalrawlogs retainedlocal. Lastdiffcheck found realKani logtrailingwhitespace; preservedrawbytes viaadjacentgzip+raw/compressedSHAindex andrestoreguide ratherthaneditingproofevidence, thenstageddiffcheckPASS. Originalarchive/manifestsnotrewritten, QUIETaddendumseparate. CIinventories272files/sixnative-coveragetests and7portableproofmanifest+cleanupregressions16subcasesPASS; 44Linux-onlyskipsnotgreenclaims. All12AR20remainOFF; userexplicit12AR10defaultpromotion nowprepared/testedseparatelyinPR132, noAR20perfacceptedbydefault. Source-onlylightreviewallB01–B12+actualCLIsha32tokensfoundnonewconcretefault, neitherexhaustiveproofnorperformanceattribution.


AR10-DEFAULTS-20261105 prereg BEFORE source change, explicit user instruction: activate only the accepted PR132 composition (13 exact flags in plan-final all, measured8.3498293887tok/s at source35c7c976/finalCLIa99c9cb4, OFF7.6850/7.5916) by default on qualified AppleM5. This changes selection defaults, not arithmetic/shaders. Keep every shape/dtype/capability/Shared/cohort/ownership fallback and explicit0 override; do not alter global experimental-OFF helper, L1/MoE, MTP/DFlash or AR20 options. Isolated PR132 worktree head d872a2f0; original/AR20 preserved. Dedicated AR10 strict policy, GPU initializers/expert four flags/recordreuse and M5-only split constructor; CPU/non-M5 ReadService defaults unchanged. Pure table cases absence/0/1/invalid/hardware and NonUnicode-result rejection without mutating environment; real policy Kani symbolic bytes<=4/no assumptions prepared, exact registry names. Physical new no-env default gate reuses full composition OFF/ON oracle,84archive/logits/hidden/continuation/actualuses and checks6PSO+48reuse layers+split; forced13ON counterpart in separate parent process, bridgeCLI likewise. Parent controls environment, no Rust set_var/remove_var. Source-only until root diff review; no Cargo/test/prover/build/GPU run here, no commit/push before review. Historical results and defaultOFF conclusions retained; current requested default promotion is a new dated revision, no new throughput claim.

AR10-DEFAULTS-20261105 CPU/source qualification CLOS (physical pending): production wires13accepted settings only; globalexperimentalOFF/L1/MoE/arithmetic/shaders unchanged. ReadService.new remains CPU/defaultsplitOFF and preserves explicit1; only Metal exactAppleM5 calls new_qualified(defaultsplitON), all actualShared/isolated/cohort/range/ownership guards retained. Parent review moved default model load BEFORE Cell reference toggles; no std::env mutation. Newsetting/table checks absent/0/1/invalid UTF8-literal/NonUnicode VarError cases and exact13plan names; sourcephysgate requires no13vars/6PSO/48reuse layers/splittrue, rawIOcounts+observedbools (zero means notobserved) onlyemittedafterfullparity. PrivateAPFSclonedtargets; Clippyall-targets noDirect/chat PASS10.89s andDirect/chat PASS2.67s, fmtPASS, lib291PASS70ignored then fullsuite380PASS74ignored33.64s (allphysicalignored), portablemanifest3PASS, RufftestsPASS/inventory265. InitialRuffimportsortI001fixed/rerun, no Rust failure. Newactualpolicy +renamedactualexpert Kani0.68/CBMC6.11 PASS2/2 in34.99s:0/474failed,460SUCCESS/14internalstdUNREACHABLE (alignment/UTF8/fmt),11/11covers; symbolicpresent/hardware/UTF8bytes<=4/unwind10/noassumptions, noenvFFI/OSString/Metal/concurrency proof. Registry410unique/exactdeclarednames, obsoleteoffaliasremoved (notAR20SLRU). ReleaseCLI42.35s SHA c3d37a4f97b5a29741bfc10600a39801aae347ff0c110b87eb25d8db1140b426/libtest40.76s SHA fff69d389d76973119840583f44e07cc0adadf4ffa50e331343802efc4e0ccba; source d872a2f0-dirty,534sourcehashfreeze build/ar10-defaults/freeze.json and [CPU/Kani/build receipts](../../../docs/measurements/flash-ar10-20261105/defaults-20261105/). Cargo/proverprocessgroupsabsent/joined before rootGPUhandoff. Knownblock futurecompatwarning retained, noGPU/benchmark/app/commit/push bybuilder; no newTPSclaim. Parent owns separate no-env/forcedON/model/CLIphysicalgate, publicationandfinalreview.

AR10 DEFAULT-GPU-01 prereg before execution: user explicitly requests all twelve mechanisms of qualified8.349829composition ON by default in engine (13 exact plan-final all flags). Source defaults/CPU/Kani qualified, freeze build/ar10-defaults/freeze.json534sources/d872a2f0+recordeddirty; CLIc3d37a4f97b5a29741bfc10600a39801aae347ff0c110b87eb25d8db1140b426, libfff69d389d76973119840583f44e07cc0adadf4ffa50e331343802efc4e0ccba. Source review confirms sevenGPU+fourexpert+recordreuse+split productionwiring, Desktop/packaging/src/scripts do not force any13 flagsOFF (rgchecked), other experiments unchanged. New no-env modelgate requires13varsABSENT/11actualconstructorflagsON/6PSO/48reuse-enabledlayers/splitrequestedtrue; modelLOAD happensON beforetestCelloracle toggles; full84archive/57606144states993280logits81920hidden continuationbitexact andactual11kernelcounters. Then samebinary13explicit0 verifies6PSOabsent, newCLI2tokenproductiongolden/noMLX/shutdown with13ABSENT. Onlyafter3qualitypass: twoMAIN32processes default13ABSENT thenforced13ON, onewarm/onemeasured32generated31decode/context4096/cache3GiB/fourreaders/depth0/prefixOFF, exactallfourwarm/measuredtext/hashgolden. IOactivityobservedbooleanfromrealcounters,zeroexplicitlyunobservednotfakeclaim. SourceflagsqualifiedexactM5/shape/capability/lifetimes unchanged, explicit0 diagnosticretained; noAR20/MTP/DFlashdefaultactivation. Process240s/bench180s/strictuniqueJSON/cleanupjoin/reportfalseuntilcomplete. Usercanceledtimedcooling; Equibop/Braveclosed/AC100%, noCPUcompile/prover/othermodelwhileGPU. Priorvariantcontrolsstronglyvariable; thisshortpair validatesdefaultvsforcedbehavior, no newspuriousboostclaim. Controller18source selfchecksPASS, snapshot/hash saved, noenvmutationsinGPUtest. Evidence docs/measurements/ar10-defaults-20261105; sourceCPUproofnote defaults-20261105 retained. No app/merge/release.

AR10 DEFAULT-GPU-01 CLOS VALIDÉ:5/5phases/alljoined,13varsabsentconstructor11GPUON+6PSO+48reuseenabled+splittrue/modelLOADON;84initialarchive/57606144statewords/993280logits81920hiddenbyteexact/counterspositive/legacycontinuation. Actualsplit2records4pieces;reuse0explicitNOTobserved,nospeedattribution. ForcedOFF6PSOabsent. NoenvCLI2tokensgolden/noMLX/shutdownPASS. FreshsamebinaryMAIN32default10.424959754/forced10.406348175tok/s,4warm+measuredcompletegoldenoutputs,T0/ARonly/context4096/cache3GiB/4readers/depth0/prefixOFF. No newboost/sustainedclaim fromtwo samples; historical8.349829retainedseparate. UserexplicitdefaultactivationQUALIFIÉE source/runtime, preservingotherexperimentsOFF/M5fallback/diagnostic0. NoDesktopoverride13flagsfoundinapps/src/scripts/packaging. CPU380PASS74ignored/2Clippy/fmtPASS;2Kani474reported460SUCCESS14stdunreachable/11coversUTF8len0..4/unwind10/noassumptionsnotMetalproof. Readyfinalreviewcommit/pushPR132. Prior d872CI Linux+macNativeSUCCESS/coverageSUCCESS; routes KaniFAILURE2historical600stimeouts(eightorigins/eightyinputs) unchangedbydefaultpatch, notcounterexamples; otherKanishards pending,noCIallgreenclaim.

AR20 DEFAULT-INTEGRATION prereg before CPU/build/GPU: merge qualifiedPR132 e555bc89 userrequested13AR10defaultON intoAR20. Reviewedconflictuniononly:7GPUAR10setting rewires,4expertsdefaultpolicy,recordreuse/ReadServiceexactM5defaultsplit,keepallB01–B12optinOFF,counters/guards/functions/2getters. Inventory273files preservesall272oldsites, addsar10module16configoccurrencesandtestgetter.sum;418realKaninames/no ghostalias,4portablemanifesttestsPASS. No newnumericalshader/body change; sourcepolicyproofs2Kani474/11 reuseonlyafterhelperhashmatch, previousAR20proofsremainleafscoped. Runfmt/strictDirect+noDirectClippy/fullDirectCPUsuite/finalreleases, noGPUalongside; thenonlyaffected no13defaultmodel(fullstate/archive/logits/counters)+CLI2golden/noMLX andMAIN32defaultfreshrootCLI toverifyfinalretainedcomposition, parentfrozenC3Ddefault10.425/forced10.406 remainsseparatecontrol. Reuse12Metalcomponents unchangedshaderhashes+flagscontexts, no rerunallkernels/noadditionalparametersearch. Appquituserdirective/noswapabort/noartificialcooling maintained. All trialsclosedexceptthisfinalintegration; reportplanned docs/.../default-integration.

AR20 DEFAULT-INTEGRATION CPU/buildCLOS beforeGPU: fmt/strictDirect+noDirectClippyPASS, fullDirect391PASS86ignored, releasesCLI28.80s/lib43.33sPASS. Nativeinventory273PASS,8portableproofmanifest/cleanup tests16subcasesPASS. Actualqualifiedar10_defaults filehashidenticalparent e555, sourcehelper/harnesssamepolicy proofreuseboundednotnewproof. Finalfreeze source0e59616c/current550files plusplan (actualcount inJSON), artifacts{"native-libtest": "4577d8cd14812f57bf312c8329e27be6cfa44fa0ecb161bc6e6c69eb83e4446b", "direct-cli": "3a8547c9061a5bb09131edc02784949bf2453d25929bfb2611a247f8b619d5e7"}. Shader/mathbodyunchangedfromquiet verified integrationdiff. Reuse identicalbytecopy parentcontroller: defaultmodel/forcedOFFidle/no-envCLI then2MAIN32default/forced samefinalCLI (the extra forcedpair checks finalbranchsamepolicy aftermerge), alltimeouts/uniqueJSON/qualitybeforetiming/default13absence. Original12componentoracles unchanged; only affectedconstructor/default/bridgechecks rerun. NoCPUcompilers/proversactive, no idle timer peruser.

AR20 DEFAULT-INTEGRATION CLOS VALIDÉfinalsource:5/5phases/alljoined;no13env realconstructor+modelLOADON/11GPUflags+6PSO+48reuseconfig/splittrue;independent84archive57,606,144states993,280logits81920hiddencontinuationexact/actualcounts. Reuse0notobserved/split2records4pieces, noIOspeedattribution. OFF6PSOabsent,realCLI2token/noMLX/shutdownPASS. FinalsamebinaryMAIN32default10.302951218/forced10.019800555tok/s,4goldencompleteoutputs,rootCLI3a8547c9/lib4577d8cd/source0e59616c551hashes. TwelveAR10ONbydefault,12AR20OFF. No additionalAR20gain/sustainedclaim; priorbad/nonconcluantallpreserved. FinalCPU391PASS86ignored/fmt/2strictClippyPASS/inventory273PASS/8portable+16subcasesPASS;Kani2defaultpolicyreuseexplicitexactfunctionhashes,7AR20guardproofs932checks26covers+SLRUtimeoutunchanged,notfullMetalproof. Finalarchive18logs/JSONL608699→150307Broundtrip+6JSON/sourceproofreuse,old12archivedocumentsunchanged. AlltrialsCLOS,noCPU/GPU/proverremaining; readyfinaldiff/sourcehash/PRpublish+CIinspection.

AR20 finalpublicationlint correction: RuffI001extraimportblanklines in test_kani_manifest after conflictunion (format--checkalonepassed). Removedonlyblankimportseparation;RuffcheckPASS and4portablemanifesttestsPASS. Final-checks.json preservesfailure andold/newPythonhash; allfrozencompiledRust/Metal/C++/Cargo sourcehashesstillidentical. No GPU/build repeat forunaffectedengine; sourcefreezeoriginalnotrewritten. Coverage6testsPASS273files.

AR20 PUBLICATION CLOS: PR132 qualifieddefault e555bc89 pushed, PR134 https://github.com/0xZKnw/mlxl3/pull/134 stackedon132/e555, firsthead9b8d0cff49d41056edbb3ec6d346b24234184ef5 remotelyverifiedMERGEABLE/open. Issue133evaluation6taskschecked/twelvecasescomplete, leftopenforfurtheroptimisation; absolute10tok/s currentdefaultachievedinshortsample10.302951/forced10.019801, noadditionalAR20gain/sustainedclaim. PR132defaultbodyactual12ON/strictpolicy/proofs/CIrepairs updated withimmutablequalificationlinks; remoteprotocolsinglemetadataretry succeeded. Exact-headworkflow/jobs inspected:132e555EXL3+profileSUCCESS/AppleCANCELLED/Native+Regressioninprogress;1349bprofileSUCCESS/EXL3+Native+Regression+Applequeued. Earlierd872NativeLinux+macOS+coverageSUCCESS, groupedroute2x600sTIMEOUTunchangedbythispatch. NoCIallgreenclaim; publication-ci.json freezescheckpointbeforethisdocs-onlybookkeepingcommit. AllcompiledRust/Metal/C++/Cargo sourcehashessince0e59616cunchanged, onlyverifierimportspacingwasfixedandretakenchecks. Alllocaltrials/proofs/buildsprocessesjoined/CLOS; originaldirtyworkspace/weights preserved, rawlocalarchivedoriginalsremainintentionallyuntracked. No merge/appreplacement/release.

AR30-RESEARCH-20261105 prereg BEFORE new upstream research/prototype/benchmark: explicit user asks extensive further research across previous six projects and new engines, a new GitHub issue before testing, careful native implementations toward11–12tok/s. Baseline2035348319a76bd505ad6991ccdd510345225568/PR134 sourcecompute0e59616c/finalCLI3a8547c9, qualified AR10defaultsON/AR20new12OFF, MAIN32default10.302951/forced10.019801 only short historicalsamples notcontemporaneouscontrols. ReadfullAGENTS/opti relevant AR20/AR10/profile/cost audits/formalRust/C++/Python andPonytail first; originaldirtyworkspacepreserved. Newisolatedbranchcodex/flash-ar30-20261105. Research primary pinned implementation/callers/evidence inTurboEXL3/Strata/oMLX/MLX-LM/llama.cpp/TensorFold plusnewAppleMetalengines; comparewithalllocalcode/history and previous B01–B12, excludedP04/HC L3–L5/drafting. No repackaging old12 or rerunning negatives withoutconcretenewadaptation/domain. Candidateissue created BEFORE tests/profiling/prototypes, matrix registered BEFORE eachnewimplementation. Focus changedhotspots/allocations/synchronization/kernels/IO; objective11–12notpromised. Thenfew coherentcandidategroups: independentfinite/nonempty numericcomponentoracles+actualpathcounts beforemicro/fullmodel/CLI/MAIN32; retaindefaultaccepted12 andnobroadrollback. 32generated31decode/cache3GiB/4readers/depth0/prefixOFF/context4096/ARonly, noMTP/DFlash; no swapabort orartificialcoolingwait, appsalreadyquitunlessreopened. OneGPUmodel/compilers+proversstoppedforGPU; briefactualcontrols/alternation adaptedtodrift/no bogusgains/individualthreshold. No code/test/build/GPUlaunchedinthisresearchentry. Reports planned docs/measurements/flash-ar30-20261105, issue andexactmatrix pending research. UserauthorizesqualifiedpushPR as before, nomerge/app/release.

AR30-RESEARCH-20261105 ISSUE CREATED before tests/profiling/prototypes: https://github.com/0xZKnw/mlxl3/issues/135 . Three pinned primary-source reports in docs/measurements/flash-ar30-20261105/research-{runtime,attention,kernels}.md cover >15 projects and18 proposed mechanisms; deduplicated implementation priorities/conditional/reserves in matrix.md. No upstream headline treated as local speed evidence; BaseRT lacks public engine kernels, wrappers not independent optimizations. C01cooperativepackedloads/C02multioutputrouter/C03canonicalHalfGPUgreedy preregistered before code; C04ownershipreuse design-first, others profile-conditional. AR30-PROFILE-01 preregistered fresh unchanged native8 diagnostic on retained qualifiedlib4577d8cd/source20353483 compiledengineidentical0e59616c, known verifier-only Python whitespace delta documented, ancestry-aware composites and bounded joined child, intrusive notreleaseTPS. OneGPU, noothercompile/prover; source-only agents permitted in isolatedworktrees. No trial started yet; all statuses matrix.

AR30-PROFILE-01 validated_diagnostic_only parity=True joined=True

AR30-PROFILE-01 CLOS VALIDÉ diagnostic only: retainedlib4577d8cd exact551sourcehashes checked with sole known tests/test_kani_manifest.py importspacingdelta (compiledengineunchanged). One explicitnative8testPASS,7decoderows/28,803,072continuationstatewords/238cross-layer+14joinedscopes,12870events checkednonempty/finiteJSON/parentprecedence+acyclicancestry/exclusiveallocationequalsrows;180stimeout/joined52.46s. Currentdefaultenvironment13ABSENT andAR20OFF/cache3GiB/4readers/depth0/prefixOFF,AC100%,Equibop/Bravenotpresent/noexternalcompiler/prover/inference. Intrusive3639.714allocrequests/row155,624,089Brequested/18.331msAPIhost; MoEGPU46.869ms/crossGDN31.060/head6.869/logprobs0.0277mscomposites overlap, not releaseTPS/additivesavings. native.layer2092.714requests18.536MB/9.983msallocationAPI includesroutedwork;GDNframe115.46MBrequestsbut0.350msAPI so do notequatebyteswithcost. Evidence docs/measurements/flash-ar30-20261105/profile/{report,summary}.json/events.json.gz/native8.log.gz, rawlogsretainedlocal+roundtripSHA. Newcontroller3selfchecks: historicalrealtrace passes; empty/selfparent rejects. PythonCrossHair attempted exactvenv -m crosshair check controller: unavailable No module named crosshair; orchestration/Metal not formallyproved. C01/C02/C03 isolatedSOURCEprototypeinprogress aspreregistered, noCPUbuild/GPU/prover started byagentsyet.

AR30 reporting correction: the diagnostic contains exactly12,870events (report.json), not the provisional50k+ count in the prior documentation commit; summary above corrected before any further numerical interpretation. No source or diagnostic rerun. C01/C02 source prototypes reviewed and integrated (c3d00ef8/392ea4be), unqualified/OFF pending actual tests. Independent source review of C03 also found no remaining concrete fault; no execution claim.

AR30-C04 prereg design refinement BEFORE prototype: completed internal resident prepared/partial slots only at private FlashProjection encode wrapper, batch1/nonGeneric/nonMTP/nonRouted/Private/scratchNone. Actual escaping PendingExpertFinish partial path is separate and excluded; outputs/snapshots always fresh.168slots/336buffers per current model, computed5,216,256B (~4.975MiB), not a30MB estimate. Explicit global32MiB conservative charge cap, memoryledger distinct realbackings vscharge, completed-only reuse/idletrim, ownerCB replaced BEFORE encoding; sameCB/unsubmitted/inflight usesfresh no wait/no pendingeviction. Drop pending/error charge retained untilMetal lifetime ratherthan unsafe refund/reaper, honest fallbackifcapexhausted. Newdomaincross-tokenresidenttemporaries aboveacceptedA06, no oldHCworkspace/framepool repeat. RealguardKani+physical pending/retained/poison/abandon/shape/error checks before commonmodel/CLI/MAIN32 composition. Sourceonlyagentimplementation authorized; no extra benchmarks/compilation alongsideGPU. No speedclaim fromsourcecost.

AR30-C03 SOURCE READY before CPU execution: isolated574e4a8c afterissue135/preregisteredC03, strictM5 MLXL3_NATIVE_DEVICE_GREEDY OFF/optionalPSO. Actual bridge/CLI eligibility-before-prefill and scalarpending31decodeheads; public full-logit/prefix/stochastic/spec/tools paths preserved. DeviceexistingLSE+Halfsubtract+firstfinite index/invalidsentinel, oneCBhead/normalizer/scalar transaction with rollback. Independent11case CPUf64/fullwidth oracle+stocknormalizer/8valid3invalid, realpath counters and commongate fullheadlogits/hidden84statecontinuation/forcedinvalidrollback prepared, no execution. RealpolicyKani fullsymbolicinputs/5covers registered; root unionsC01/C02/CI. cargo fmt+git diff--checkPASS only; allbuild/tests/proofs/GPU/speed pending explicitgrant/commonrootbuild. Rootsource review no concretefault; code remains unqualified until execution. [Handoff](../../../docs/measurements/flash-ar30-20261105/C03-source.md).

AR30 CPU first gates CLOS: real parser/C02router/C03admission Kani0.68/CBMC6.11 PASS3/3 in26.675s,0/394reportedfailed,387SUCCESS/7UNREACHABLEstdalignment/UTF8/fmt,15/15covers; newguardsfullsymbolics/noassume, parserUTF8len<=4/unwind10. Exactcommands/sourcehashes/covers/limits/rawindividualobligations docs/measurements/flash-ar30-20261105/cpu/kani-first.{json,log}; alljoined, notMetal/concurrency/wholeengineproof. Firstsummaryparser usedwrongbracketregex; correctedtoactual '- Status:' and reviewedall7unreachableindividualsourcechecks before reporting counts;rawlogunchanged. RootcapturemergeunionkeepsC01compiled+realresident/routeddeltas,C02actualroutercounter,andC03capturedlogits/scalarcount/latefailurestaterecovery. C03flagname DEVICE_GREEDY alignedcontroller BEFOREexecution; qualitymustcontainallsixnumeric/modelphases, noemptyplanvalidation.10parser/nonemptyplanchecksPASS; independent borrowedprocesssupervisor4syntheticfail/successcasesPASSalljoined (twoinitialsyntheticharnesssetupmistakes fixed, notenginefailures). CrossHairunavailableasrecorded.

AR30 CIinventory intended regression reproduced on first3sourceunion: portable+coverage9PASS/1FAIL+2subtests because newconfig/shader/callsnotyetreviewedreference; actual13marker-countdeltas reviewed, allprevioussitespreserved, updatedreference273→275files then reran affected10testsPASS/2subtests (actualrunoutputauthoritative). No productionMLXdependencyadded; newnativegate .transpose andnativegreedytest .exp/.to_f32 areinventorymatches, notMLXruntimecalls. C04sourceinprogressnotyetintegrated, sofinalinventory/checksremainpendingafteritsunion; allnewoptionsOFF/unqualified, no speedmeasurement launchedyet.

AR30 commonCPU first attempt interrupted after fmtPASS/C04KaniPASS(387reported/6covers reviewpending)/strictnoDirectClippyPASS: directClippyFAIL large_enum_variant because C04scratchmetadata grew QSA vsGDN variant difference280B. No GPU/testspeed launched. Before correction traced everyLayer::Gdn/Qsa constructor/match (two loaders, methods auto-deref, no serializedState/API change); box both large layer variants like existingPLE, onlymodel-load allocations, no arithmetic/layoutcontract change. This addresses the introduced size imbalance without lint suppression or perprojection defaultOFF heap allocations. Rerun only affected direct/MLXClippy then pendingfullsuite/releases; unchangedCPUleafproofs reused by exactsourcehash, no redundantoldproofrun. Failure/rawlogs preserved cpu/cpu-all.json+clippy-direct.log. Finalcommonphysicaloracles remainprerequisites; no numericqualification claim yet.

AR30 commonCPU CLOS afterbox: fmt/strictnoDirect+Direct+MLXchatClippyPASS; fullDirect396PASS91ignored (actuallib306/87,bin36/1,contracts17/0+35/3+1/0+1/0,2emptytargets explicitnotcoverage). Portable10PASS+2subtests/inventory276filesPASS. RealC04Budget/eligibility/reserve/ResourcePlan Kani1PASS0/387reportedfailed/6covers; individualstdunreachable reviewedinfinal-review.json, noGPUcompletionproof. Existing3CPUleafsourcehashes unchanged, rootfirstproof3/394reported/15covers retained; global420+Kani suite not rerun locally because unrelated historical costly harnesses/known toolchain limits, exact-headCIwillreportseparately. New finalreleaseCLI/libtest38.46s/56.11s, frozenbuild/ar30/frozen and docs/.../freeze.json identify sourceafb9+recordeddirty/allnewfiles/helpers/modelmetadata hashes. Testcontroller final7nonemptyqualityphases+CLI and5MAIN32arms controls/kernels/host/combined/control; first readbackgroupsrequire32selections31heads. C04actualreuse andC02counterplusC01compiled+bothdispatches requiredbycommonmodel. Savedoldindependentoracle fromAR20quiet identicalcanonicalbaseline reusedbySHA, nocapture/duplicatebaselineGPUloadneeded. NoCPUcompiler/prover/otherinference remains beforeexclusiveGPU. Allnew4OFF inengine untilqualification, accepted13defaultsunchanged. AR30 QUALITY+MAIN32 nowENCOURS; stoponanyqualityfailure, no swapabort/coolingwait/appinstallation.

AR30 QUALITY windows VALIDATED

AR30 QUALITY resident VALIDATED

AR30 QUALITY routed VALIDATED

AR30 QUALITY router VALIDATED

AR30 QUALITY greedy VALIDATED

AR30 QUALITY scratch VALIDATED

AR30 QUALITY model VALIDATED

AR30 QUALITY CLOSED validated_quality joined=True

AR30 MAIN32 control-start VALIDATED 7.582778717401473

AR30 QUALITY CLOS VALIDÉ8/8explicitphysical/bridgephases/alljoined (~48s phase totals), beforefirstspeed: C01 2,300,928statewindows/8960bitbasis+3mutants/K5–8fallback;48residentfixtures fullbinaryindependentstock equality andpositivecompiled/dispatch counters; routedallselectedstockfiniteoutputs. C02all11,264logits+11,264probs/220routeIDs+scores/10cases inclnegative/broadcaststrides+wrongrowmutant,10actualpaireduses. C03 eleven248320-wide distributions/8valid3invalid independentCPUf64+stocknormalizedHalf ties/subnormal/signed0/maskedlastindex/NaN/±Inf/wrongextent,rawargmaxmutationcaught. C04 eightcompleteoutputs81,920Half/poison/retaineddistinctdestinations/pending+sameCBfresh/failedowner+abandon/idle-refund,2completedreuses46080Bpair. Commonmodel independentoldoracle171bea94… matches57,606,144statewords/993,280logits/81,920hiddenbytes/84initialstates, lateinvalidscalarrollback+continuation, C01bothactualdispatches/C02realrouter/C03[2,2]deviceheads/C04real936reuses/charge5,821,440B/allreadersjoined. SourceC04estimate5,216,256B/168slots wasapproximate anddiffersfromobservedallocation; keepoldestimateasestimate, measuredchargeauthoritative/bounded32MiB, sourceauditpendingwithoutnewtest. ActualnoMLXCLI2tokenGolden/shutdownPASS. No additionalnumericfailures. FrozenCLI f24201e3…/lib b2848886…/577source+helper+modelmetadatahashes. MAIN32fivearms nowrunningonlyafterallqualityPASS; no productiondefaultactivation/performanceclaimyet, noGPUconcurrency/compilation/prover.

AR30 MAIN32 kernels VALIDATED 8.854881067521605

AR30 MAIN32 host VALIDATED 7.243154034714211

AR30 MAIN32 combined VALIDATED 5.543504394255463

AR30 MAIN32 control-end VALIDATED 8.361276460784955

AR30 SPEED CLOSED validated_speed joined=True

AR30 MAIN32 firstscreen CLOS numericVALIDÉ/performanceNONCONCLUANT:5arms/alljoined10/10completegoldenwarm+measuredoutputs/32generated31decode. Measuredcontrol-start7.582778717/kernels8.854881068/host7.243154035/combined5.543504394/control-end8.361276461tok/s; controlspread10.267% andwarmvalues9.112/5.719/5.497/6.077/9.269 stronglyvariable, no individualorcomposedboost/defaultpromotion claim. Host/combinedrealGPUgreedy32selections31heads eachwarm+measuredverified; extraMetalallocated~6.9MBvscontrol, no runawaymemoryobserved. MidconditionsAC100%, pmsetnotthermal/performancewarningrecorded (NOT measuredtemperature), Codex41%CPU/OSservicesactive, anunidentifiedPythonPID36915~9% disappearedbeforeinspection: no establishedinterferencecause. No compiler/prover/secondknownmodel duringGPU; allprocessgroupsjoined. Rawsource/hash/metadata/docs/.../speed/report.json individualreports keptunchanged. Current8.85 not11/12 andnot comparablecausallytohistorical10.3.

AR30 CONFIRM-01 prereg BEFORE repeat: justifiedvalidation of firstscreen kernels8.85 vsnewOFFcontrols7.58/8.36 with10.27%drift, and newOFF code vsretainedoldbaseline (C04addedmetadata/boxedLayer/C03bridgeintegration couldotherwisehideOFFregression). No numericalsourcechange. Exactly5freshMAIN32processes: oldqualifiedCLI3a8547c9 OFF/newCLIf24201e3 OFF/newkernels(C01+C02only)A/newkernelsB/oldOFFend. Keepaccepted13defaultsON/AR20OFF/hostC03+C04OFF, same1warm+1measure32/31/context4096/cache3GiB/readers4/depth0/prefixOFF/T0/noMTP/DFlash. Reuseall8physicalnumericqualificationsbecausecandidatepathsidentical; newcontrolleronlyusesauditedboundedprocesshelpers/strictbenchmark+golden+binaryhash+complete/reaped checks, current577source/hashfrozenplanunchanged. Logpowerswap/topCPUasconditions, no wait/coolingtimer/swapabort/extraGPU. Stopaftermatrix; ifdriftremainsnonconclusive doNOTinventboostorautomaticallyextendtests. Reportdocs/.../confirm-01. No newupstream/sourceexperiment/repetitionofrejectedoldkernel.

AR30 CONFIRM-01 old-start VALIDATED 9.83960908081233

AR30 CONFIRM-01 new-off VALIDATED 9.672806402524163

AR30 CONFIRM-01 kernels-A VALIDATED 8.940462217570618

AR30 CONFIRM-01 kernels-B VALIDATED 8.741836576557851

AR30 CONFIRM-01 old-end VALIDATED 9.628187108869787

AR30 CONFIRM-01 CLOSED completed_short_samples_only joined=True

AR30 CONFIRM-01 CLOS numericVALIDÉ/performanceKERNEL-BUNDLE REJETÉ:5freshMAIN32arms/alljoined10/10goldenoutputs. Oldqualifiedstart9.839609081/end9.628187109tok/s (-2.149% drift); newOFF9.672806403 insideoldcontrolrange, no materialOFFpathregressionestablished. NewC01+C02kernels8.940462218/8.741836577, bothbelowbotholdcontrols(~7.14–11.16%dependingendpoint), sofirst8.85signalnotacceptedgain. This rejectscomposition only, notlogicalproof eachmembernegative. Sourceadaptationauditbeforedecision: samephysicalindependentwindow+stockfixtures+allmodelstates/heads verified, actualbothrouted/resident/correctsupportedK, allcanonicalFMA/reductionunchanged; no missedguard/silentfallback/arithmeticfaultfound. Cooperativewordloads tradeexistingcoalesced/cacheable loadsfor4shuffles/retainedregisters; no DRAMtransaction/instructioncounter measured, so that explanationremainshypothesis. C02aloneunattributed; cannotdiscardpotentialsmallcompatiblegainbecausebundleloses. Old10.3historical notcurrentcontrol. No defaultchange.

AR30 SPLIT-01 prereg BEFORE finalattribution: priorstableCONFIRMcontrols2.15% andtwoC01+C02losses requireseparating4alreadycorrectcomponentssothebundlecannotmaskausefulsmallgain. Exactly6MAIN32processes newOFFstart/C02routeronly/C04scratchonly/C03greedyonly/C01cooperativeonly/newOFFend, samefrozenCLIf242/577sourceplan/noenginechange, 1warm+1measure32/31/cache3GiB/readers4/depth0/prefixOFF/T0/noMTP/DFlash. Nofactorial/grid/prolongedcontext orper-parametersearch; reusecompleteall4numeric/component+fullmodelgatesbecauseallmodifiedstagefunctions bitexactagainstindependentstock, actualCLItrajectorygoldenandC03countscheckedinthissplit. Newruntimecompositions only, no newprototype. Rootsource/freecontrollerusesauditedstrictreap/timeout/helpers; no app/coolingsleep/swapabort/GPUconcurrency. Reportdocs/.../split-01; stop aftermatrix fordecision unlessanactualbugorfreshwinningcompositionrequiresaffectedvalidation. Defaultactivationrequiresmeasuredretainedcomposition, no promise11/12.

AR30 SPLIT-01 control-start VALIDATED 10.40929895017919

AR30 SPLIT-01 router VALIDATED 10.323522401348606

AR30 SPLIT-01 scratch VALIDATED 10.35591094517898

AR30 SPLIT-01 greedy VALIDATED 10.24736787728449

AR30 SPLIT-01 cooperative VALIDATED 9.38432626358283

AR30 SPLIT-01 control-end VALIDATED 10.253031450885238

AR30 SPLIT-01 CLOSED completed_short_samples_only joined=True

AR30 SPLIT-01 CLOS numericVALIDÉ6arms/12goldenoutputs/alljoined, performanceC01 REJETÉ/C02C03C04NONCONCLUANT individually: control10.409298950→10.253031451tok/s (-1.501%);router10.323522401/scratch10.355910945/greedy10.247367877 allwithinnearcontrolnoise, cooperative9.384326264 belowbothcontrols~8.47–9.85%. C03actual32selections31heads perwarm+measured verifiedbyfollowupreceipt; old/newOFFvalidationremainsstable. No missedadaptationfault identified in final independentcombinedsourceaudit; inventoryfalsealarmfromtruncateddiffwasretractedafterexplicitrootverification. Read-onlymidPython9%couldbeobserveritself (snapshotcollectedfromPython); no evidenceofexternalworkload/heatcause. SourceC04revision fullyexplains5,821,440B=108GDNslots3,907,584+48QSAq/k/v/index915,456+head998,400;12QSAoutSharedexcluded;157slots314buffers; headalreadyadmittedbylateinvalidtransaction, no extrapolatedextraheadcharge. Oldestimatesretained+datedcorrectionC04-design.md. CurrentqualifiednewOFF10.25–10.41 short samples, target11–12NOTachieved. Accepted13defaultsstillON, allnew4OFF.

AR30 COMPOSE-01 prereg BEFORE finalcomposition: perrepo small-compatible-gain rule, neutralstandaloneC02/C03/C04cannotberejectedonlybecauseeachbelowindividualsignalthreshold. RemoveconfirmedregressorC01, exactly2freshMAIN32processes combined C02+C03+C04 ON thennewOFFclosingcontrol; immediatepriorSPLITclosing10.253031 retainedasprecedingcontrol (notinterpolated). FrozenCLIf242/577sourceunchanged, same32generated31decode/1warm+1measure/context4096/cache3GiB/4readers/depth0/prefixOFF/plainT0AR/noMTP/DFlash. Priorall4component+fullstate/CLIqualifications remainvalidbitexact; actual32/31GPUgreedy statsandgoldenfulltext/hash checkedagain. NoGPUconcurrency/compile/prover/swapabort/coolingtimer. Final2processesonly, no broadgrid; reportcompose-01. Userstatusansweredhonestlynotfinished/11–12notreached; thenpublishqualifiedevidencePR(allnewdefaultsOFFunlessretainedcompositiongainconfirmed).

AR30 COMPOSE-01 compatible VALIDATED 9.911237539908683

AR30 COMPOSE-01 control-end VALIDATED 9.345470622821193

AR30 COMPOSE-01 CLOSED completed_short_samples_only joined=True

AR30 COMPOSE-01 CLOS numericVALIDÉ2arms/alljoined4goldenoutputs,actualC03GPU32selections31heads verified, performanceNONCONCLUANT: compatibleC02+C03+C04=9.911237540tok/s; priorSPLITcontrol10.253031451, closing9.345470623 (8.851%controlspread), candidatebetweencontrols, noacceptedgain/defaultpromotion. All4newoptionsremainOFF; C01rejectedstable8–10%loss, othersneutralindividually/compositioninconclusive. AllAR30trialsCLOS; qualifiedresearch/code/evidencepublicationpendingfinalarchive/diff/PR, noextra32tokenscreenplanned. Usernewsteeringexplicitlyrequestsdetailedprofilingfromretained10.4baseline thenresearchguidedbyit, notnewblindkernelprototypes.

AR31-DEEP-PROFILE prereg BEFORE further profiling research/toolruns/code: user2026-11-05 requests millisecond-level nativeARcriticalpath profiling basedonqualified10.4tok/s, thenfocusedupstreamresearch. Readupdatedopti/AR30allclosed and oldnative8/profileanalyzer/source beforework. Baselineaccepted13ON/newAR20twelve+AR30fourOFF, frozenCLIf242/native b284 exact577source/metadata hashes, lateststableMAIN32newOFF10.409/10.253tok/s, oldOFF9.840/9.628 separateconditions. Existingnative8intrusive191.8ms/row is NOT release96msbudget; need diagnose observercost/anytest-onlypathdifference first. First SOURCE/capability phase: inspect actualproductionCPUencode/allocator/routing/head/selection, SSDworkers/queues/readiness, everyGPUCB/dispatch and existingtraces; queryInstruments/xctrace availability/templates/support andprimaryAppleclock/counterdocs withoutlaunchingmodel. Thenregisterpreciseboundedcapturematrix BEFORE recording: actualproductionpath/unchangednumericflow, lowoverheadtyped/preallocatedevents ifneeded, separateCPUmainscopes/workerI/O/GPUcommands+kernelcounters, commonverifiedclockmapping/uniqueIDs/exclusiveCPUandGPUunioncriticalpath/nondoublecount, completeness+unaccountedgaps instead ofclaimingperfectattribution. CompareobserverOFF/ON overheadfreshsameprotocol32tokens withnumeric/goldenactualpathgates andoneGPUmodel; nocompilers/proversduringGPU, noCPUstagefences/extraCBsintheproductionqualificationpath. Deepcounter/capturemodeifintrusiveclearlyseparated; noclaimedCPU/GPUutilization fromcompositeCBintervals. Boundedwaits/join/failurepersist, finite/nonemptydata/errors/overflowstatus, actualRustguardKani andregressions if executablechangesneeded. No privilegedapproval/silentOSchange/coolingtimer/swapabort; toolpermissionlimitsreportedifencountered. Reportsplanned docs/measurements/flash-ar31-profile-20261105, followupwithinissue135beforetrials, newisolatedbranchafterAR30qualifiedpublication. Researchnewoptimisationsonlyafternewprofilefindings. No newprofile/capture/prototype launched yet.

AR30 publication-ready checkpoint: all4prototypes numericqualified/OFF; C01measuredregressionrejected, C02/C03/C04 standalone+compatiblecomposition notacceptedasspeedgain. All18MAIN32processes/36warm+measuredcompletegoldenoutputs32/31/alljoined; actualC03counts32/31 recheckedinallapplicablereports. Raw111files5,898,489B archivedlosslessly1,887,815Bgzip+SHAroundtripindex, raworiginalsremainlocal/notstaged. FailureinitialClippy/fixedrun/ignored+zerotests/CPUprooflimits retained. Finalindependentsourcereview noremainingconcretefault,13accepteddefaults unchanged, 276inventory+3newrealKaninamesunionsvalid. No GPU/CPU/prover processesremain. README/matrix/evaluation/freeze/commandssnapshots reflectretainedcode, notupstreamheadlines;11–12NOTachieved. NewAR31source/capabilityaudits arecompletewithoutcapture/code: native8 observerJSONbeforecommitscanchangeSSDreadiness/cohorts; allocationmeterincludesguards+TLSnotpureAPI; uncalibratedclocks/repeatedwaits/missingI/Oqueue/publication/PLe+embedding boundaries found. Xcode27.2availableviaDEVELOPER_DIRdespiteCLTxcode-select, noOSchange; InstrumentsMetalSystemTracefeasiblehelp-only/permissionuntested; avoidmetal0.33resolve_counter_rangeunsafezero-bytecopy wrapper. Issue135updatedbeforeAR31recording. PublicationthenisolatedAR31capturematrix, no newoptimisationprototypeuntildeepfindings.

AR31 STOP/AR32 HANDOFF 2026-11-05: userexplicitlyabandoneddeepprofilingafter2failedfullcapturesand1savedwindowedtrace. Source/tool/profilinghelper/349passingPythonchecksandrawartifactsremainlocalonlyunder /Users/justin/.codex/worktrees/flash-ar31-profile-20261105/mix-stq1_0/docs/measurements/flash-ar31-profile-20261105 (oldopti containsfullprereg/results); noengine/default/appchanged. CAPTURE01/02 targetgoldennumericPASSbutrecorderfinalizationtimeout/coveragefalse, originalsretained. CAPTURE03normalcapture/fullwarm+measuredgolden32/31PASS/alljoined; traced6.523858985tok/s/closingcontrol8.914623822, earliercontrol8.511199287; noattributionofallms/31transitions/per-kernel/SSDcoverageverified. Allagentsstoppedexports/analysisimmediatelyandjoined; noGPU/processleft/Braveopen. Usernowprioritizesupstreamresearchandexplicitlycancelsprofilage: doNOTresumeprofilingtofinishit. PR136qualifiedAR30published82fff/base203; noadditionalspeedgain/defaultpromotionclaimed.

AR32-RESEARCH-20261105 prereg BEFORE web/source research: rootreadopti/AR30matrix/runtime/kernels/attention andpriorAR20negativebounds. Newisolatedcodex/flash-ar32-research-20261105 fromqualified82fff; originaldirtycheckout+AR31localstateretained. Userasksimmediateprimarysourceaudits of JitEngineFlashNext, latestNiko1221/Strata (previousAR30pin c3b3f5035506f3e966f1b4b7b188aeaabae92f1d), andAllosaurusv0.2. ThreeparallelSOURCEONLYaudits identifyexactrepos/releases/commits/callers, changessincepriorpin, documentedhardware/quant/model/protocolandwhichclaimsarenotmeasuredlocally. ARonly:noMTP/DFlash/noP04orHC L3/L5retest/swapabort/cooldown/Bravequit. Dedupactualnative82fffpaths+allAR10/20/30attempts; doNOTcountalreadylocalmechanismorCUDA-onlyheadlineasnewboost. Rankconcreteportablegapsandminimaladaptation/numericalcontract/risks, pinprimarylinks, distinguishindependentproof/speedclaims/inference. No model/benchmark/prototype/newenginecode underresearchentry; beforeeachactualtrialneedseparatematrix/opti+GitHubissue/update+independentcorrectnessgate. Reportsplanned docs/measurements/flash-ar32-research-20261105/{jitengine,strata,allosaurus}.md plusroot synthesis. PublicationauthorizedbyearlieruserrequestpushPRoncequalified, no merge/release/appinstall. Cancelledprofilingstayscancelled.

AR32-RESEARCH-20261105 — recherche source close, 2026-11-05.

- Rapports : docs/measurements/flash-ar32-research-20261105/README.md, jitengine.md, strata.md et allosaurus.md. Trois identités et versions vérifiées sur leurs sources primaires ; appelants AR/MTP, quantification, matériel, budgets et limites distingués.
- JitEngine 2c34508d : slot-map/générations/réparation réellement appelé en AR, mais adaptation de scheduling importante ; ses kernels Q4 et sa somme séquentielle ne préservent pas nos réductions EXL3. Éviction cyclique EMA64 distincte seulement avec une portée globale, pas une greffe cosmétique sur nos 48 caches. PLE issue/collect a un seul appelant amont MTP ; le warm MAIN32 remplit déjà le cache PLE persistant (déduction source, pas nouveau compteur mesuré).
- Strata main9f7d977d / releasev0.2.11 : zéro changement moteur depuis notre pin c3b3f503 ; trois commits de documentation/funding/Docker. Cache de descriptions CPU = ancienne réserve AR30-R5, pas nouveau boost attesté.
- Allosaurus v0.2 HF40567ada / vmlx-swift8b1e19e+934dbeff : AR34→56.1tok/s attesté par l'auteur sur M5 Max/JANGHT avec27.2GiB résidents et budget48GiB émulé sur128GiB, pas notre M5/24GiB/EXL3/SSD3GiB. Les optimisations MLX compilées/env sont déjà couvertes conceptuellement ; injection F32 change l'arithmétique. Table exacte JANGH adjacente = nouvelle référence pour l'ancienne réserve K7, pas cause établie du56.1 ni gain natif mesuré. Préfixe durable concerne TTFT.
- Statut : audit source validé pour publication documentaire ; gain de vitesse NON MESURÉ, aucune option promue. Aucun prototype, benchmark, test GPU, build ou preuve lancé en AR32. Aucun changement exécutable, donc pas de nouvelle obligation Kani/CBMC ; les tests amont sont lus, pas exécutés localement.
- Vérifications documentaires : quatre rapports non vides, liens locaux présents et blobs GitHub épinglés ; git diff --check passe ; native/, Cargo.toml, Cargo.lock et build.rs identiques à82fff. Revue indépendante finale en cours avant commit/push. Publication autorisée en PR documentaire empilée sur136 ; pas de merge/app/release. Profilage abandonné reste arrêté, tous ses processus joints, Brave ouvert. Aucun essai d'optimisation laissé en cours.
- Revue finale close : une incohérence documentaire de priorité PLE a été corrigée avant publication (réserve cold/new prompts seulement, pas warm MAIN32). Reset/cache vide initial et borne1888<16384 confirmés dans les appelants ; aucune nouvelle mesure/cache-counter inventée. Index final = cinq fichiers Markdown uniquement, liens locaux et diff --check conformes. Aucun essai AR32 en cours ; commit/push documentaire maintenant.
- Publication effectuée : PR137 https://github.com/0xZKnw/mlxl3/pull/137, recherche commit2246be07d5132dcf4470cf048067596aefd37aeb, base82fff5a5/PR136. Les quatre rapports sont publiés, code moteur inchangé. Ce reçu est documentaire ; aucun nouveau protocole ou essai. CI du nouveau HEAD encore à inspecter, pas de déclaration « verte ».

AR33-TRIALS-20261105 — préenregistrement avant prototype/essai, 2026-11-05.

Nouvelle autorisation explicite : « test tout ça essaie de faire exploser les tok/s ». Issue138 créée AVANT les prototypes : https://github.com/0xZKnw/mlxl3/issues/138. Branche isolée codex/flash-ar33-trials-20261105 depuis01da8f01, moteur inchangé82fff, original dirty et profilage annulé préservés. Journal/AR32troisrapports/AR30matrix-K7-C05-R5/anciensSushi-POOL-SLRU relus. Aucun profilage Instruments repris ; Brave DOIT rester ouvert. AR seulement, treize mécanismes acceptés ON, douze AR20 et quatre AR30 OFF ; pas MTP/DFlash/P04/L3/L5/swapabort/pause de refroidissement/OS change.

Matrice AVANT implémentations :
- T01 : table Half exacte1021 valeurs après hash cb2 (ancienne K7 jamais testée). Nouveau motif : demande utilisateur + référence primaire lookup JANGH adjacente. Même hash/somme d'octets/FMA downstream ; oracle indépendant GPU canonical pour65536 états et tous codebooks, mutations/tails, vraies projections resident/routed puis états/logits/continuation/CLI avant vitesse. Opt-in OFF, compilation réelle/compteurs exigés ; table générée via sémantique Half canonique, pasapproxfloat. Risque traficcache>FMAéconomisée.
- T02 : ancienne C05 validation immuable des capacités PSO hors boucle AR. Prototype borné aux requêtes réellement répétées des pipelines possédés (GDN/QSA/HC/MoE/PLE) ; conserver guards dynamiques forme/device/offsets et erreurs/fallback. Aucun changement à buffer bounds ou synchronisation. Tracer appels retirés, tests frontieres/syntheticcaps et Kani sur vrai helper Rust. Même calcul/commits/allocations, opt-in OFF si comparaison nécessaire.
- T03 : ancienne R5 descriptions CPU dispatch stables. Gate structurel sur plus petit segment actif : valider coût/bindings possédés frais/état dynamique et invalidations ; pas nouveau shared encoder ni recommit. Décision explicite même si port rejeté avant modèle.
- T04 : cycle-aware EMA64+d Jit, replay CPU offline budget identique2544slots/étatsinit/48couches, comparer per-layer baseline et global candidate avec protections. Vérifier provenance des routes existantes ; si absent ou incompatibles, ne pas prétendre valider performance. Différent des anciensPOOL/CLOCK/SLRU ; observer hit/miss/perlayerdistribution et limites, aucun gain tok/s dérivé du replay.
- T05 : gate d'opportunité native slot-map/générations/repair/anticipation intra-token. Vérifier vrais backings/bindings PSO et fréquence hits/rollback sous3GiB ; plus petit plan conserve kernelsEXL3 et somme canonique complète. Ne pas copier Q4/somme séquentielle ni ignorer leasing/erreurs. Un gate négatif documenté interdit grandportaveugle ; aucun test de token futur.
- T06-T08 : PLE known-token, pipeline AR asynchrone et préfixe durable : gates réels de scope/callers et opportunité, pasbenchmensonger. PLE MAIN32warm déjàhits (1888<16384/source), préfixesTTFT horsdecode ; todo ne signifie pas gain établi.

Protocole commun future vitesse : code figé/SHA/helpers/modelmetadata avant lancement ; QA indépendante nonvide/finie et compteurs réels avant timing. MAIN32=32générés/31decode, warm1+mesure1, contexte4096/cache3GiB/4lecteurs/dynamic0/depth0/prefix0/T0/topk1/penalty1/modèle65c89531EXL3avg2.05/M5/24GiB. Groupe bref OFF/T01/T02/T01+T02/OFF si tous qualifiés, comparer aussi ancien binaire si baseline bouge ; pasgrilleexhaustive. Une seule inférenceGPU à la fois, agents CPU/compilers/provers arrêtés pourGPU, attente et enfants bornés/joints. Dérive/paritémanquante=>nonconcluant, paspourcentadditionné. Corriger défauts, checksfmt/Clippy/build/CPU+preuvesKani avantGPU. Publier incréments qualifiés en PR ; défauts activés seulement sur gain composition retenue validée. Tous résultats négatifs/interrompus à consigner immédiatement. Aucun prototype ou essai encore lancé dans cette entrée.

AR33-T04-REPLAY-01 — protocole précis AVANT replay/prototype : réutiliser docs/measurements/issue58-20261029/current-capture.json (9,958,454B, SHA256fd8cee874b73379db02a6f2f7e22fe8426870331fba79ac167e166e36f4eb884), sidecar .sources.json et ses12captures/complete/golden Oct27. Historique qualifié issue58 replayLFU7.90s/SLRU1.13s ; nouvelle raison = politique cyclique EMA64+d distincte autorisée après auditJit, pas repriseSLRU. MAIN87/HOLD82, chacun3phases et48×127decode, après2générationsinitiales ; chaque scénario indépendant. D'abord vrai reconstruct/current.rs doit reproduire CHAQUEslot/hit et compteurs baseline48×53. Candidats globaux :2544slots total, LFU global contrôle et cyc EMA64+distance pour séparer partage/politique ; mêmepréfill/init/routes réelles, pasconnaissancefuture, toutesroutescurrentes protégées et tiesdéterministes. Préfill/decode/phase séparés etdistributionparcouche ; EMAJitactiveb1decode, préfillfallbackprécis à documenter. Scoring drained n'a pas de chronologie GPU/pending : tests synthétiques doivent refuser victims leased/pending, aucune validationconcurrenceprod parreplay. Conserver mismatch/timeout/absenceinputs explicitement, aucun tok/s déduit ni données présentées comme natifMAIN32actuel. CommandesCPU bornées et processusjoints, arrêterCPU avantgrantGPU. Aucun replay encore lancé ici.

AR33-128 — révision du protocole AVANT vitesse, demande utilisateur : « sur128tokensmtn aussi ». Conserver le tri MAIN32 et ajouter MAIN128 pour les mêmes trois variantes T01/T02/composition et contrôles OFF, pas une grille de paramètres.128générés=127decode, mêmeMAIN/cache3GiB/4lecteurs/depth0/prefix0/contexte4096/T0/topk1/penalty1/warm1+mesure1. Créer d'abord une référence indépendante128 avec l'ancien CLI qualifié f24201e3 (T01/T02 OFF), sorties warm+mesure complètes/finies et cohérentes, budget et compteurs exacts ; cette sortie ne peut pas être validée par le seul golden32. Épingler sa source/commande/binaire/checkpoint/helpers et fulltexte/hash128 puis comparer chaque variante àcegolden. Les deux groupes ne partagent pas de taux pour calculer des gains ; dérive/échec => nonconcluant/failed. Le contrôleur doit vérifier les dénominateurs31/127 explicitement, refuser référence absente/incomplète, préserver les erreurs et joindre tous enfants. Source/CPU+QA num avant référence/timingGPU. Aucun benchmark vitesse encore lancé.

AR33 CPU première compilation : checkdirect/chat PASS7.44s ; Clippyalltargets a reproduit E0433 dans le nouveau test routed (super=projection, ar33_kernel_tests appartient àgpu). Log initial conservé build/ar33/clippy-direct-before-module-fix.log ; chemin corrigé en crate::gpu::ar33_kernel_tests sans changer de calcul. Relance affectée prévue, aucune vitesse/QA GPU lancée. Nouvelle préférence utilisateur : DEEZER et BRAVE doivent tous deux rester ouverts ; aucune fermeture d'app autorisée pour cette campagne. Les gardes T01/T02 passent Kani2/2,346obligations/339SUCCESS/7stdUNREACHABLE/11covers20.26s, pas preuveMetal/concurrence ; reçu cpu/kani-caps-flags.json.

AR33 GPU ordre figé : tous checksCPU/builds/replays terminés et agents inactifs. L'ancien CLI f242 est déjà qualifié indépendamment (AR30 états/logits/CLI), donc sa capture MAIN128 peut précéder la QA du candidat afin de créer le golden128 nécessaire au plan immuable commun ; ce n'est pas une vitesse du nouveau moteur avant sa correction. Ordre : référence128 OFF ancienne version, gel unique source+binaires+deuxgoldens, T01+T02 cinqgatesQA, speed32 puis speed128. Brave et Deezer ouverts ; pas d'autre inférenceGPU ni CPUchecks/compiler/prover/export durant chaque période exclusive. Table+caps prod OFF par défaut ; Kani2/2 et403testsCPU/93ignorés, troisClippy/buildsreleaseCLI+libtest PASS après correction E0433 etformat. Zérotestbinaries2noncomptés. Contrôlesphysiques explicitementsélectionnésàvenir.

AR33 old-off128 STARTED

AR33 old-off128 VALIDATED

AR33 REFERENCE128 CLOSED validated_independent_reference joined=True

AR33 T04 validation répétée préenregistrée : résultat original15.617s conserve sourceexacte cycle-replay-source.py.txt et échecsaucun. Après cette exécution, uniquement corrections RuffC408 et ajout d'un test deadline ; relancer les8tests ciblés puis UNE fois le même replay pour qualifier les octets finalement conservés, en sauvegardant cycle-replay-final.json sans effacer le premier. Aucun changement politique/capacité/matrice et aucune mesure vitesseGPU durantcecontrôleCPU. Référence128 ancienne f242CLOSvalidée9.207339702tok/s/alljoined/full128golden, sourcecontrôleur35cef conservée sousreference128/controller-executed.py.txt. T02validator de compteurs ajouté avantgel avec casmutation ; aucune nouvelle formule/état moteur.

AR33 gel avant QA : sources/binaries/helpers/fixtures/2goldens/modelmetadata épinglés freeze.json (head01da8 +dirtyexplicit). FinauxCPU :403PASS93ignored, 3Clippy PASS, fmt PASS, Kani2/2/346obligations11covers ; 28testsPythonuniques validés (27pass+inventairemismatchinitial attendu, revue8deltas+correction puis6tests affectésPASS). Deux compilationsMetalOFF/ON passent avec40warningsanciens ; premierappelcheminmetalincorrect127 conservé, relancexcrunSDKcorrigée. Replayfinal16.745s identique au15.617s initial aprèslint, négatifs conservés. TousjobsCPUjoints, BraveDeezerouverts, passage àQA GPU exclusive. Aucun gain vitesse candidat encore mesuré.

AR33 codeword STARTED

AR33 codeword VALIDATED

AR33 resident STARTED

AR33 resident VALIDATED

AR33 routed STARTED

AR33 routed VALIDATED

AR33 model STARTED

AR33 model VALIDATED

AR33 cli STARTED

AR33 cli VALIDATED

AR33 quality CLOSED ALL_JOINED

AR33 control-start STARTED

AR33 control-start VALIDATED

AR33 control-start TPS 8.15100097414322

AR33 table STARTED

AR33 QA GPU CLOS VALIDÉ :5/5phases explicites codewords592137/3codebooks/highbits+tails/6mutations, resident48cas738304Halfstock/routed20480Halfstock, modèle57606144statewords993280logits81920hiddenbytes84étatsinit/continuation, vraiCLI2golden/noMLX/shutdown. CompteursT01resident+routedpositifs, T02deltaqueriescached/liveparrow=[[621, 549, 0, 0], [621, 549, 0, 0]]. Tousenfantsjoints ; 32puis128 vitesse en cours, pas encoregainannoncé. CLI d00476ff etlibtest cfc3e52c/source279fichiersfigés. Brave etDeezerouverts.

AR33 table VALIDATED

AR33 table TPS 8.274966458024066

AR33 caps STARTED

AR33 caps VALIDATED

AR33 caps TPS 8.688591931346112

AR33 both STARTED

AR33 both VALIDATED

AR33 both TPS 8.345306436455555

AR33 control-end STARTED

AR33 control-end VALIDATED

AR33 control-end TPS 8.37011797681288

AR33 speed CLOSED ALL_JOINED

AR33 MAIN32 CLOS numericVALIDÉ5bras/10sortiesgolden32/31/alljoined : {'control-start': 8.15100097414322, 'table': 8.274966458024066, 'caps': 8.688591931346112, 'both': 8.345306436455555, 'control-end': 8.37011797681288}. T02caps8.6886au-dessusdescontrôles8.1510/8.3701maiséchantillonscourts ; T01table8.275etcomposition8.345àlintérieurdescontrôles. Pasdéfautpromu/gaindestinataireannoncéavantMAIN128. ConditionsAC/thermalwarnings(pastemp)/swapcontextconsignées, BraveDeezerrestentouverts ; MAIN128méthodeidentiquedémarremaintenant, CPU/prover/compiler/exportsinactifs.

AR33 control-start STARTED

AR33 control-start VALIDATED

AR33 control-start TPS 8.6745937390613

AR33 table STARTED

AR33 table VALIDATED

AR33 table TPS 8.553074817769417

AR33 caps STARTED

AR33 caps VALIDATED

AR33 caps TPS 8.322254922871595

AR33 both STARTED

AR33 both VALIDATED

AR33 both TPS 8.082438903941416

AR33 control-end STARTED

AR33 control-end VALIDATED

AR33 control-end TPS 7.845044374651861

AR33 speed CLOSED ALL_JOINED

AR33 MAIN128 CLOS numericVALIDÉ5bras/10golden128/127/alljoined : OFF8.674593739/table8.553074818/caps8.322254923/both8.082438904/OFF7.845044375tok/s. Contrôlesdérivent−9.56%, touscandidatsentrecontrôles ; performanceNONCONCLUANTE pourT01/T02/composition. MAIN32signalT02nonconfirmé, aucunefusiondedéfaut/autour12annoncée. Aucunechaleur/appcauseprouvée. AvantT05, validationciblée AR33-OFF-OLD128 préenregistrée : UN contrôle ancienCLI f242128warm1+mesure1 immédiatementaprès ce derniernewOFF7.845, mêmesparams/golden128, sourcegel inchangé ; vérifier si baisse atteint aussi l'ancien moteur, pas refaireunegrille ni présenter gain. Ancien9.207référenceauparavantpascomparaisoncausaleactuelle. CPUs/provers/compilersinactifs, BraveDeezerouverts. AprèscecontrôlepublierT01/T02qualifiésOFF puisprototypeT05natifborné(preregplusprécisavantcode).

AR33 old-off128 STARTED

AR33 old-off128 VALIDATED

AR33 CONFIRM_OLD128 CLOSED validated_independent_reference joined=True

AR33 clôturepublication : référenceancienne128confirmée8.807120846 aprèsnewOFF7.845044375 ; séquencene séparepasoverheadOFFetconditions, aucuneabsence-régressionougainaffirmée. DeuxnouveauxoptinsT01/T02restentOFFexpérimentaux ; intégrationpardéfautNONqualifiée.279sources/helpers/meta et101logs/binsbruts archivéslossless+indicesSHA+roundtrip (10,355,976Barchives) ;原fichierslocauxconservés. 340testsprofilageCIpertinentsPASS2.73s, Ruff/fmt/diffcheckPASS ; documentrévisionT04final16.745s+mêmevariantsdonnéespréservées. TousessaisAR33closetGPU/CPUprocessusjoints ; T05réelcontinueenAR34depuis01da8/native82fff SANS T01/T02nouveaux pourpréserverbaselinequalifié. PublicationenPRexpérimentaleavecperformancesnonconcluantes, pasmerge/app/release. Lesancienséchecs E0433/inventaire/metalpath etlimitesKani restentvisibles.

AR34-T05-A — préenregistrement précis AVANT prototype, issue138, 2026-11-05.

L'utilisateur confirme vouloir TOUT tester et demande si138terminée : réponse NON, T05resteimplémentation/mesure. Nouveauworktree codex/flash-ar34-device-hot-20261105 depuis01da8f01, moteurqualifié82fff/f242 avec13defaultsON. T01/T02 restent dans leur brancheexpérimentaleOFF sansgainconfirmé ; ne pas les ajouter au baselineT05 faute de bénéfice établi. Profilageannulé, pasMTP/DFlash/P04/L3/L5, Brave ET Deezer DOIVENT resterouverts. Ancienconfirm128f2428.807120846aprèsnewOFF7.845044375 n'isolepasunegression ; variation/baselineOFFimpactrestentnonconcluants, paspromu de défaut.

Hypothèse distincte deSushi all-hot/lookahead : exécuter les contributions des experts présents ENINTRACOUCHE avant le retourCPU des IDs routeurs, réutiliser contributions partielles (≈68–70%hits tracehistorique), puis traiter misses et refaire TOUJOURS somme nativecanonique complète. Aucun GDNsuivant provisoire, aucun token futur, aucune copieQ4/somme séquentielleJit. Pasde proba future/évictioncyclique aprèsreplay négatif. Premierprototype peutrester pluspetit quefullJitmais doit faire vraiGPUlookupavantwaitCPU, pas seulement prépartagerunexpertconnu.

Séquence prévue P→H→CPU : (1) garderHC/route P+ReadBuffers/GateBuffers dans producteurpossédé, commitPsanswait sousguardexactM5/Tier2/depth0/prefetchOFF/traceOFF/ARsimple. (2) Snapshot immuable map512→53,générations etownersReady ; ProuteGPUconsomméparH surmêmequeue. Metalargumentbuffer53pointeursviaFunction.new_argument_encoder/set_buffer, PAScastusize/gpuaddress ; computeencoder.use_resources(Read) et owners explicites. Slotsmanquants=>mapinvalid+skipCTAuniformavantdereference, outputzero provisoire seulement pourmiss, CPUreserve valideIDsavantpublication. PuiscommitH avantattendreP. (3) aprèsPCompleted lireexactsmêmes10IDs ; valideridentités/générations, protections53→selectedhits ; reserve tousIDsréels parplanexistant. (4) PendantH, lecturesmisses dansdestinationsShared FRAÎCHES : aucun ancienbackingdu snapshot nepeut être écrasé ; conserverA11ailleurs. RetenirH/snapshotjusqu'à terminal etdrain, nepasgardersnapshots53au-delàconsommateur/prochaines48couches. Extra vieuxrecords retirés borné10×1248012=12480120B partransaction, plusmap/AB/scratch ; accounting/admission et bornes d'inflight àétabliravantfullmodel. (5) Coldnormal, sortiesHalf gardéespositionsoriginales, mix canonique huitstripes+2 INCHANGÉ ; pas d'ajout incrémental des repairs. Lesétats/offset restent transactionnativeexistante.

Premiergate capacité/syntaxe : probeMACréel argumentBuffersSupport Tier2 (read-onlynoinference), compilerpetitkernelargument53etqueryencodedlength/alignment ; prototype OFF/fallback si unsupportedavantdispatch. PrototypeGPUisolé contrôleindépendant10bindingsstock vsAB, tousslots0..52,0/1/9/10hits, mapinvalid/IDinvalid/générationstale/retainedsnapshot/remap, mutationspointer/wrongslot/sum ; inputs/outputnonvidesfinis/codewordcanonique. CPUhelpersKani suradmission/maps/extent/generationpeak+testsleases/latefailure/abandon, budget et cleanup survraisappels. Puis modèle84états/logits/continuation/rollback etvraiCLI avantvitesse32ET128 selonprotocoleAR33, quelquesbrasOFF/ON/OFF etoldqualifiedsiOFFdrift. No compiler/prover/replay/othermodeldurantGPU. Tousrésultatsnégatifs/erreursconsignésavantpoursuite. Aucun code/T05prototype/capabilityGPUqueryencore exécuté danscetteentrée. Lesinterfaces interagents devrontêtrefigéesavantmodificationcommune ; pasd'importP04niwaitGPUstrandedderrièrepread.

AR34 état source — PR139 publiée DRAFT au SHA6ef5b27d4cfa1e21368e52e92f13892ea3eeaba7 (https://github.com/0xZKnw/mlxl3/pull/139), T01/T02 OFF sans gain établi. Snapshot CI tête exacte : 3success(native-coverage, packing-proof, python-profile),6in_progress,7queued,0failure au relevé ; CI globale EN COURS, pas verte. Merge-ref6f07ffc2bad00869c5281668186de83ee04a8f1f parents base01da8+head6ef5, zéro check-run direct.

AR34 capacité préliminaire CLOS : probe read-only AppleM5/Tier2 PASS1.77s,0dispatch/0modèle, maxBufferLength14302248960, preuve build/ar34/argument-capabilities.json ; pas encore compilationMSL ni testGPU. Prototype en cours : P possédé et H argumentbuffer53/owners, garde globale1transaction, réserve14,577,272B dans load/request/ResourcePlan avant admission et shrink. Kani CPU prévu sur vraies fonctions policy+ResourcePlan (fullu32positions/context, u64observed/limit) ; mémoireGPU/concurrence non prouvées par ces harnesses. BaselineAR34 reste native82fff, paswrapperAR33. Caches Cargo/Kani clonés APFS depuisAR30 pour réutiliser dépendances, aucun ancien binaire considéré nouveau. Brave/Deezer restent ouverts.

AR34 CPU intermédiaire : Kani3/3PASS7.681s,211obligations/0failure/10covers (cpu/kani.json+log), domaines symboliques complets guards/ids/offsets/readers/peak etnativeResourcePlanu32positions/context/u64observed-limit ; paspreuveMetal/concurrence/cachephysique. Cargo check--lib direct-metal,chat PASS6.01s puis Clippy--all-targets--no-default-features--featureschat-Dwarnings PASS2.78s, sourcesWIP non gelées. PremierMSLOFF PASS40warningshistoriques ; ON a ÉCHOUÉ sur idattribute C-array. Remplacé parmetal::array pointer53, premierfix aensuiteéchoué car commandehelpersAR20 omettait macroAR30 ; secondecommandeON+helpers+AR30=0 PASS46warnings (incluant6nouveauxunusedlocalsNT2, àrevoir),0dispatch. Touséchecs conservés cpu/metal-1.log/metal-1-fixed.log ; succèsmetal-1-fixed-tests.log. Prototype source seul reste EN COURS, pasQA physique ni vitesse.

AR34 revue/compile physiqueAVANTvitesses : relectureindépendantea trouvé2omissionspropriété, poolsautoreleaseP/H puisabandonMoeOutputavantFterminal. P/Hpools corrigés ; premierDropMoeOutput corrigeabandonmaisClippyalltargets a détecté E0509 main.rs1254(route.indicesdéplacédepuispublicMoeOutputDrop) +modulede testsavantproductiondansdevice_hot_cache. SuiteCPUfinalstoppée/clippy101, logclippy-direct-before-consumer-owner-fix.log/checks-before-consumer-owner-fix.json conservés. Correctifprévu : F retenu parHotOutputprivé etdrainF→H dansDropHotOutput, attachementAVANTcommitF ; retirerDropMoeOutputpourpréserverAPIpublique, déplacer modtestsàfin. Aucun GPUdispatch/timingavantcorrection. CPUinventory8deltasrevus (flag/shader/méthodes/fixtures) misàjour ; Pythoninventaire tests8PASS (voirlogs), orchestrationLinux44SKIPPEDsurMac/4PASS ; 2assertionsportablesinventory exécutéesdirectementPASS, pasprétentionexécutionLinux.

AR34 CPU CLOS avantGPU : finalsource400PASS/95ignored (310lib+36bin+17contracts+35runtime+1+1,2groupeszéroexclus) ; Clippydirect/chat etmlx/chat PASS3.81s/9.36s, no-direct/chat précédentPASS2.84s (testassertseulementcorrigéensuite). Nouveau testReady snapshot avaitassertiongénérationglobaleinvalide : deuxslotsdistincts peuventvaloir1 ; assertioncorrigée versSlotLeasecomplet(slot/expert/gen), stale-publishfalseetreadysnapshotdifférentsmaintenus. Premieréchecfullsuiteconservé avantfix. RelectureAPIpublique : HotOutputprivéretientFdèsAVANTcommit, DropF→H ; pasDropMoeOutput, pascloneindices/mainmodification. Clippycollapsible-ifcorrigé ; logséchecsinitiauxconservés. Kani3/3 réexécuté sourcefinale4.536s/211obligations/0fail/10covers, SHAspurehelpersdanscpu/kani-final.json ; preuvesbornéesCPU seulement. Contrôleur11PASS/ruf+formatPASS aprèsmockSTDOUT etB023/SIM117 corrigés (initiauxconservés), CrossHairabsent exactvenv diagnosticconservé. Nativeinventory279fichiers/8deltasrevus,10PythonPASS+2subtests/4manifestPASS et44LinuxSKIPPED ;2assertionsportablesinventorydirectPASS ; CPUcompilations/provers tousjoints.

AR34 GEL avantQA :274source/helper/fixture/golden/modelmetadata pins freeze.json, CLI83ee43130fe02bcc5af00c76c700fe749081f8116ce16856f6b9f5a39bfef34b etlibtest40be11d623ede8ff9d60d74bdae3bfbac1f82a25402d154992c1e737d5388df1. Head01da8+dirtyexplicite, modèle65c89531/EXL3avg2.05 et5métadonnéesépinglées, pasnouveaurehashcompletpoids. QA6phases P/H/cachefreshSSD/Moeerror-abandon/modeloracle+rollback/CLI démarrentmaintenant sousgrantrootexclusif. Brave/Deezerrestentouverts, pascompiler/prover/replay/autremodèle/profilage. PasdevitesseT05avantcorrectionfinie.

AR34 pending STARTED

AR34 pending VALIDATED

AR34 hot STARTED

AR34 hot VALIDATED

AR34 cache STARTED

AR34 cache VALIDATED

AR34 moe STARTED

AR34 moe VALIDATED

AR34 model STARTED

AR34 model VALIDATED

AR34 cli STARTED

AR34 cli VALIDATED

AR34 quality CLOSED ALL_JOINED

AR34 QA physique CLOS VALIDÉ6/6/tousenfantsjoints : P12814F32+10IDs/workspaceOFFguard/abandon/publicationfailure/recovery ; H53slots/15vraies soumissions/10cas/256000Halfcomparés/135680Halfcanoniques/0-1-9-10hits+mutantwrongpointerdétecté/IDsinvalides+duplicate/stale/remap/consumerunsoumis ; cachelectureSSDfraîche1248012B/ancienownerinchangé/reuseaprèsterminal ; MoE Fblit5120B/Hfailurepostterminalrestelatchéesur2completed/abandonFdrain. Modèle57606144statewords993280logits81920hiddenB84étatsinit égauxoraclear20indépendant, continuation+injectionProllbackoffset2+recoveryexacte ;289soumissionsHréelles/288transactionsvalidées/1582hits+1298misses, peakretired0danscecourtmodèle(paspreuvechargecache53chaud). VraiCLI2tokensgolden9f850af1cbba074b/noMLX/shutdown. InjectionHsynthetiqueaprèsCompleted n'estpasuneréelleerreurdriverMetal. Preuves quality/report.json etlogs ; aucune performanceT05encoreannoncée. PassageMAIN32puis128 OFF/ON/OFFpréenregistrés, samegel274pins/CLI83ee4313, CPU/prover/compilerinactifs/BraveDeezerouverts.

AR34 control-start STARTED

AR34 control-start VALIDATED

AR34 control-start TPS 8.711772824451225

AR34 device-hot STARTED

AR34 device-hot VALIDATED

AR34 device-hot TPS 9.038257485277041

AR34 control-end STARTED

AR34 control-end VALIDATED

AR34 control-end TPS 8.749574957643942

AR34 speed CLOSED ALL_JOINED

AR34 MAIN32 CLOS : OFF8.711772824451225 / T05ON9.038257485277041 / OFF8.749574957643942 tok/s ;6sortieswarm+mesuregolden32complètes,31decode/tousjoints. T05 +3.30à+3.75%observéau-dessusdescontrôles, signalcourt NONencoreconfirmé128, pasdéfautpromu/pasgaincausalétabli. Driftcontrôles+0.43%, gelinchangéCLI83ee4313. MAIN128/127 OFF/ON/OFFmêmeprotocole démarreimmédiatement ; CPU/prover/compilerinactifs/BraveDeezerouverts.

AR34 control-start STARTED

AR34 control-start VALIDATED

AR34 control-start TPS 8.88934097759495

AR34 device-hot STARTED

AR34 device-hot VALIDATED

AR34 device-hot TPS 9.00126417241141

AR34 control-end STARTED

AR34 control-end VALIDATED

AR34 control-end TPS 8.841412078453008

AR34 speed CLOSED ALL_JOINED

AR34 MAIN128 CLOS VALIDÉnumériquement/tousjoints : OFF8.88934097759495 / T05ON9.00126417241141 / OFF8.841412078453008tok/s,127decode,6sortieswarm+mesuregolden128exactes. ON+1.259à+1.809%observé, contrôles−0.539%. AvecMAIN32+3.30à+3.75%, signalpositifdanslesdeuxlongueurs àcontrôlesproches, ampleurmodeste ; paspreuve statistique/causale complète, pas11–12promis. Gel de 274 sources inchangé depuis la QA ; 12 phases (6 QA + 6 bras vitesse), toutes closes, aucun run supplémentaire. Utilisateur : « ça va c'est bien quand même ». CodeT05gardéexpérimentalOFF (13défautsqualifiésONinchangés), Publication PR prévue avec les preuves et limites. TousessaisAR34clos, aucuneinférence/prover/compileractivemaintenant.

AR34-DEFAULT — préenregistrement avant modification, 2026-11-05. L’utilisateur demande explicitement « active ça par défaut, et va voir la nouvelle issue ». Promouvoir T05 par défaut uniquement sur l’Apple M5/Tier2 déjà qualifié ; conserver l’override strict 0/1 et tous les gardes de forme, cache53, mémoire et ownership. Réutiliser le parseur des défauts AR10, sans changer leur liste historique de13. Aucun calcul/shader/cache différent. Vérifier le nouveau défaut sur le vrai modèle/CLI en ABSENCE de MLXL3_NATIVE_DEVICE_RESIDENT_ROUTE, compteursH positifs et mêmes états/logits/continuation/rollback ; court128 final uniquement pour qualifier le binaire conservé, pas refaire la grille32/128 ni cumuler des gains. Ancien gel/QA/speed AR34 expérimental conservé intégralement. CPU/Kani sur le vrai parseur+qualificationTier2, Clippy/builds/format et inventaire affectés avant GPU. Publier la composition par défaut en PR après ces contrôles. Nouvelle issue recherchée en parallèle, sans lancer une autre inférence pendant cette qualification.

AR34-DEFAULT CPU CLOS : défaut ON exactM5/Tier2, override0/1strict etlistehistorique13inchangés. Clippyalltargetsdirect/chat3.30s etmlx/chat6.21s PASS ;4testsCPUaffectésPASS/2physiquesignorés/396filtrés, suite400PASSprécédenteconservée (pasannoncéecomme nouvelleexécutiondéfaut). Kani4/4PASS25.37s,460obligations/453SUCCESS/7stdUTF8UNREACHABLE/19covers, parserUTF8symbolique0..4/unwind10 etguardsu32/u64originaux ; pasMetal/concurrence. Contrôleur15PASS(4nouveaux+11hérités)/ruffformatPASS, ancienPython3.9zipstrictéchecconservéavantbonnevenv3.12 ; aucune modif5helpersanciens. Inventaire280fichiers/1nouveauconfigmodulepolicyrevupuiscorrigé,2assertionsportablesregistryPASS ; fmt/diffPASS. BuildsCLI32.03s/libtest47.71s tousjoints.

AR34-DEFAULT GEL277pins : CLIb9e7adb899aaa5339d9570d44987571d174c0567cd181ebab1a355d79d09d9cc /libtest99037fa404c1eb3e55bfb9fcbe9ee4b8a4d824e0a05eb0490c55899e717109db ; plan séparédefault/freeze.json etbinairesdefault-frozen. Archiveprototype source274+raw73roundtripSHAvalidés ;4sourcesrestauréesdanssnapshottemporaireparannulationstrictedeseditsdefault, touteségalesauxSHAgelinitial (pasreconstructionprotocole). AncienneQA+vitesses intactes. Qualificationdéfautdémarremaintenant : modèleoraclerollback+vraiCLI sansvariableT05, puisUNMAIN128/127 mêmegolden pourbinairefinal. Aucuncompiler/prover/autremodèle, Brave/Deezerouverts.

AR34 DEFAULT model STARTED

AR34 DEFAULT model VALIDATED

AR34 DEFAULT cli STARTED

AR34 DEFAULT cli VALIDATED

AR34 DEFAULT quality CLOSED ALL_JOINED

AR34-DEFAULT QA CLOS VALIDÉ2/2/tousjoints : vraiMetal::new sansvariableT05 confirmeactivitéH+markerdevice_hot_default_environment_unset=true ; mêmes57606144statewords/993280logits/81920hiddenB/84étatsinit/continuation+rollback etCLI2tokens9f850af1cbba074b/noMLX/shutdown. Source277pins/binaireb9e7adb8inchangés. DémarrageUNEqualificationMAIN128défaut(warm1+mesure1,127decode), anciengoldenf242inchangé ; pasnouveauoffonoff/pasgainadditionné. Nouvelleissue140lueviaGitHub : AR1froidN2..10puisAR2indexQSA≤2051aprèsappend, AR3/4ensuite ; pasprototype/benchmark140ici, MTP/DFlashséparés.

AR34 DEFAULT default STARTED

AR34 DEFAULT default VALIDATED

AR34 DEFAULT default TPS 9.27321889295128

AR34 DEFAULT speed CLOSED ALL_JOINED

AR34-DEFAULT CLOS VALIDÉ : code final activé par défaut sur Apple M5/Tier2, override strict `MLXL3_NATIVE_DEVICE_RESIDENT_ROUTE=0` conservé. Sans variable T05, QA modèle+CLI validée puis MAIN128 = 9.273218892951 tok/s, 127 decode, warm+mesure au golden indépendant, tous enfants joints. C'est une qualification du binaire final b9e7adb8, pas un boost supplémentaire à additionner au signal de +1,26 à +1,81% du screen128. Les 277 empreintes sources restent inchangées. Publication PR en préparation ; aucune fusion, release ou app installée. Issue140 lue, prochaine priorité structurelle AR1 sur cohortes froides déjà prêtes, puis AR2 QSA. Aucun essai140 lancé.

AR34-MAIN-INTEGRATION — préenregistrement avant intégration/contrôles. Main vient d’être revérifié à f5118ad897071bbdb858d1e609dd3719addca60a : il contient les ajouts Qwen natifs d’un autre chantier, absents du head expérimental01da8. Ne pas les écraser ni publier la branche comme composition courante sans contrôle. Intégrer origin/main dans la branche isolée ; conserver séparément les gels et résultats antérieurs. Examiner les conflits et les seuls changements de composition, relancer les checks/builds nécessaires puis modèle+CLI sans flag et UNE128 sur le binaire final. Pas de grille ni de gain additionné. L’archive source prototype274 et delta défaut277 ont été vérifiés avant cette intégration ; tous leurs résultats restent rattachés à leurs propres sources.


I125-L2 GEL sourceb37903a2 (runtime+QA+CPUreçus), freeze docs/measurements/issue125-ssd-wave-20261104/freeze.json etbuild/ssd-wave/freeze.json. Bytehashes13sources/manifest/build/workflow liant2binaires ; GPUparityfalse tantquecomposant/modèle/CLI nonexécutés. Tousenfantsjoints ; commitmétadonnéesseul suit, aucunpush/merge/app/release.

I125-L2 QUALITY component STARTED exclusive root grant

I125-L2 QUALITY component VALIDATED {"actual_extra_submissions": 2, "cases": 4, "finite_words": 10240, "max_commands": 4, "oracle": "unchanged OFF schedule; independent full-model oracle separate"}

I125-L2 QUALITY model STARTED exclusive root grant

I125-L2 QUALITY model VALIDATED {"actual_extra_submissions": 191, "cold_control_and_candidate": true, "compared_logits": 1986560, "compared_state_words": 115212288, "context": 4096, "explicit_legacy_continuation": true, "initial_archive_states": 84, "parity": true, "steps": [{"actual_extra_submissions": 47, "control_extra_submissions": 0, "snapshot_position": 1, "token": 248044}, {"actual_extra_submissions": 48, "control_extra_submissions": 0, "snapshot_position": 2, "token": 1}, {"actual_extra_submissions": 48, "control_extra_submissions": 0, "snapshot_position": 3, "token": 42}, {"actual_extra_submissions": 48, "control_extra_submissions": 0, "snapshot_position": 4, "token": 7}]}

I125-L2 QUALITY partial STARTED exclusive root grant

I125-L2 QUALITY partial VALIDATED {"cold": {"cpu": [{"event": "hot_submit", "remaining_reads": 10, "time_ns": 613083}, {"event": "w1_submit", "remaining_reads": 9, "time_ns": 761208}, {"event": "extra_submit", "remaining_reads": 3, "time_ns": 1869750}, {"event": "final_submit", "remaining_reads": 0, "time_ns": 2315500}, {"end_ns": 702666, "event": "read", "expert": 4, "slot": 0, "start_ns": 570083}, {"end_ns": 1127250, "event": "read", "expert": 371, "slot": 8, "start_ns": 573250}, {"end_ns": 1244083, "event": "read", "expert": 27, "slot": 1, "start_ns": 573791}, {"end_ns": 1381708, "event": "read", "expert": 126, "slot": 3, "start_ns": 1245166}, {"end_ns": 1387458, "event": "read", "expert": 367, "slot": 7, "start_ns": 576416}, {"end_ns": 1603250, "event": "read", "expert": 168, "slot": 4, "start_ns": 707625}, {"end_ns": 1739291, "event": "read", "expert": 192, "slot": 5, "start_ns": 1127833}, {"end_ns": 1972625, "event": "read", "expert": 319, "slot": 6, "start_ns": 1388208}, {"end_ns": 2177833, "event": "read", "expert": 60, "slot": 2, "start_ns": 1603958}, {"end_ns": 2268000, "event": "read", "expert": 481, "slot": 9, "start_ns": 1739833}], "gpu": [{"end": 217734.04909887502, "start": 217734.04881875002}, {"end": 217734.049211375, "start": 217734.0489487917}, {"end": 217734.05170291668, "start": 217734.050209125}, {"end": 217734.053415625, "start": 217734.051704125}]}, "hot": {"cpu": [{"event": "final_submit", "remaining_reads": 0, "time_ns": 3310208}], "gpu": [{"end": 217734.05651287502, "start": 217734.05385350002}]}}

I125-L2 QUALITY cli STARTED exclusive root grant

I125-L2 QUALITY cli VALIDATED {"child_joined": true, "completed": 1, "context_length": 4096, "mlx_loaded": false, "parity": true, "status": "verified", "token_hash": "9f850af1cbba074b"}

I125-L2 QUALITY 4/4 VALIDATED no speed measurement

I125-L2 incident metadata au lancement : la commande ajoutant le résumé de protocole échoue SyntaxError avant écriture (chaîne non terminée) ; le contrôleur déjà préenregistré a démarré ensuite le composant avec son journal START avant enfant. Aucun changement des binaires ni du gate composant. Correction immédiate de cette écriture, échec conservé dans le reçu outil ; pas de relance GPU causée.
I125-L2 protocole essentiel confirmé root : composant forcé1/2/7, modèleOFF/ONctx4096, partial_record_read_recovers_before_a_replacement_is_visible, puis CLIshort4096golden/noMLX réutilisée L1 ; longueCLIcancel déférée après premiers chiffres/finalecomposition. Contrôleur build/ssd-wave/quality.py reprend strictJSON/members/stop/exact_fields P13 exécutés et selfchecks missing/zero/partial/wrongtype ; étatfalse jusqu’à4/4. Rootgrant exclusif après L1default6/6/tousPGIDvides, sourcesb379/CLI4c5f/lib4bb5 immuables, pas de compilation/prover/autre modèle. Pas de vitesse avant qualité.

I125-L2 AR32 avant lancement : ESSENTIAL4/4 validé21,36s cumulés de gates,191vraisextras modèle/2composant, archive84/logits/hidden/continuation exacts, partial4CB→hot1 etCLI4096golden/noMLX, tousprocess/lecteurs/PGIDjoints. RéférenceP13CLI3dfea63e figée contre candidat4c5f1f7d littéral1, autres8flagsABSENTS/défautsqualifiés,32tokens31decode/MAIN-HOLD/ABBA4process/warmup+1mesureparprompt/cache3GiB4readers/dynamic0/depth0/prefix0/T0K1penalty1. AC100%, aucunwarningthermal/perf enregistré, température nonmesurée. Contrôleur vitesse L1 exécuté réutilisé avec chemins/flag/qualitéL2 et rehash final source/binaires, aucune nouvelle grille ni gain minimum. Protocol.json écrit avant premierenfant ;rapportfalse avant4bras/16sorties exactes etvidageprocess. GPUexclusifrootmaintenu, pascompiler/prover/autreinférence ; longueCLIcancel/budget àfaire aprèschiffres/finalecomposition.

I125-L2 AR32 STARTED MAIN/HOLD ABBA, preregistered protocol.json, exclusive GPU/no compilation

I125-L2 correction metadata pendant AR32 : actual-plan du contrôleur essentiel avait sérialisé l’environnement hérité complet. Avant tout commit/publication de qualité, conserver uniquement les variables fixes MLXL3_/DYLD_/PYTHONPATH ; aucune valeur ambiante n’est exposée ni archivée. Rapport de validation, commandes, sources et binaires inchangés ; pas de relance GPU. Le runner local doit appliquer ce filtre avant réutilisation/archivage.

I125-L2 AR32 1 reference VALIDATED {"MAIN": 6.164171676754617, "HOLD": 6.254705582726789}

I125-L2 AR32 2 candidate VALIDATED {"MAIN": 6.179640556223466, "HOLD": 6.0882139983653145}

I125-L2 AR32 3 candidate VALIDATED {"MAIN": 6.2044721835499015, "HOLD": 6.554852282305977}

I125-L2 AR32 4 reference VALIDATED {"MAIN": 6.615252404296095, "HOLD": 5.99892125849821}

I125-L2 AR32 CLOSED {"all_children_joined": true, "outputs_checked": 16, "parity": true, "prompts": {"HOLD": {"all_candidate_gt_all_reference": false, "candidate_drift_percent": 7.66461698070986, "candidate_median": 6.321533140335646, "candidate_tps": [6.0882139983653145, 6.554852282305977], "median_percent": 3.1781565122914968, "metal_allocated_bytes": [6608617472, 6608617472, 6608617472, 6608617472], "metrics": {"elapsed_seconds": {"candidate": [19.041050375, 18.059159084], "median_percent": -0.7271276529686954, "reference": [17.804464709, 19.567486542]}, "ttft_seconds": {"candidate": [13.949226792000001, 13.329815834], "median_percent": 0.11464885304464101, "reference": [12.848174083, 14.399629249]}}, "reference_drift_percent": -4.0894702531636735, "reference_median": 6.1268134206125, "reference_tps": [6.254705582726789, 5.99892125849821]}, "MAIN": {"all_candidate_gt_all_reference": false, "candidate_drift_percent": 0.4018296388036191, "candidate_median": 6.192056369886684, "candidate_tps": [6.179640556223466, 6.2044721835499015], "median_percent": -3.093342382021047, "metal_allocated_bytes": [6608617472, 6608617472, 6608617472, 6608617472], "metrics": {"elapsed_seconds": {"candidate": [19.073994625, 20.127626541], "median_percent": 5.1536222916861885, "reference": [18.849348875, 18.430984709]}, "ttft_seconds": {"candidate": [14.057506875, 15.131211125], "median_percent": 5.890319123375276, "reference": [13.820267750000001, 13.744780917]}}, "reference_drift_percent": 7.317783332390371, "reference_median": 6.389712040525357, "reference_tps": [6.164171676754617, 6.615252404296095]}}, "status": "measured_short_screen"}

I125-L2 AR32 verdict CLOS NON CONCLUANT après4bras/16sorties exactes/tous enfants etlecteurs/PGIDjoints. MAIN médianeP13 6.389712→L2 6.192056tok/s(-3.093342%),HOLD6.126813→6.321533(+3.178157%) ; témoins dérivent+7.317783%MAIN/-4.089470%HOLD,candidats+0.401830%MAIN/+7.664617%HOLD. ChaqueB n’estpasau-dessusdesdeuxA ; mémoireMetal6608617472Bidentique8mesures. MAINtotal+5.153622%/TTFT+5.890319%,HOLDtotal-0.727128%/TTFT+0.114649%,aucun gain établi ni régression causale isolée. Qualité191vraisextras4rows/2extrascomposant, pluspartial/CLI, resteVALIDÉE ; défautOFFmaintenu, aucune2ecampagneautomatique/installation/push. Sources13empreinteset2binairesrehashidentiques. RootreprendGPU ; agentCPU/proofs/buildsinactifs. Audit adaptation source d’abord, kernels ensuite selonroot. Bruts etprotocoles conservés docs/measurements/issue125-ssd-wave-20261104/{quality,performance},limitesextendedCLIcancel/budget encoreNONEXÉCUTÉS.
