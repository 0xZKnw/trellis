# Flash SSD · GDN et routage — 2026-10-13

[Journal du mois](../2026-10.md) · [Recherches](../README.md)

### FLASHSSD-2026-10-13-23 — leviers après HC mixte, recherche complémentaire — terminée

Avant recherche : relu journal13–22 et rapport amont13. Hypothèse : une fois les promotions HC FP32 retirées par20, les dispatchs HC/route et la lecture des poids restant dans la vérification limitent encore le débit. Comparer les kernels et ordonnancements actuels Sushi/MLX aux chemins locaux, sans recopier les tentatives déjà rejetées15/18/19 ni modifier le protocole22 en cours. Nouvelle raison : code20 validé et profil21 différent du profil09 utilisé par13. Recherche statique seulement pendant22, aucun modèle/compilateur/proveur supplémentaire. Consigner commits, fichiers et limites ; choisir ensuite un essai séparé avec oracle avant vitesse. Baseline candidate de travail :20 poussé23292112, ou22 seulement s’il est qualifié. Gain, RAM, swap : non mesurés pour23.

- 22 1-HOLD-baseline-H : **validated**, débit9.36474080961424tok/s, pic9296960976octets, swapouts+0octets ; opt-22-hc-pair/speed/execution.json et rapport du bras.

- 22 1-HOLD-baseline-C : **validated**, débit9.677061503888316tok/s, pic9293815224octets, swapouts+0octets ; opt-22-hc-pair/speed/execution.json et rapport du bras.

- 22 1-MAIN-mtp-H : **validated**, débit10.224388804201675tok/s, pic10340668720octets, swapouts+0octets ; opt-22-hc-pair/speed/execution.json et rapport du bras.

- 23 recherche statique : Sushi a avancé à2c602b9e ; sourcesHC/forward/perf etMLX388f227f épinglées dans opt-23-upstream/heads.json et sources.json. HC amont en trois kernels N/D/U, D fusionne activation et U mélange les quatre flux. Ses matrices affines8bits et réductions diffèrent du checkpoint FP16 local : aucun copier/coller validé. MLX0.32.2 utilise sigmoid(x)=1/(1+exp(abs(x))), puis1−y pourx≥0 ; la formule simple de Sushi changerait des bits. Nouvelle piste retenue pour essai24 : épilogues activation/porte directement après la réduction GEMV locale inchangée. Diffère de18 qui ne fusionnait que l’écriture résiduelle et de22 qui partage les poids entre lignes. Aucun gain encore mesuré. Recherche23 terminée ; regroupement norm/injection et projectionup/mix réservés à des essais séparés après ces preuves.

### FLASHSSD-2026-10-13-24 — épilogues HC intégrés au GEMV — rejeté, prototype retiré

Hypothèse : appliquer SiLU(x/4) au down et2sigmoid(x/4) à l’injection dans le kernel20/22 supprime deux dispatchs par lectureHC, sans nouvelle RAM persistante. Conserver formuleMLX, FP32/FMA/réductions exacts, poidsFP16 ; têteMTP FP16 et formes non prises en charge gardent le graphe historique. Portée : Projection::forward_flash_hc/helper, shaderHC, Hc::read et tests ; aucun changementEXL3, SSD, cache, MTPacceptation.

Préparer hors checkout pendant22 sans compilation/GPU/proveur ; appliquer seulement après décision22 sur baseline retenue20ou22 identifiée. Qualité avant timing : toutes matrices down/injection réelles, entrées finies variées/stridées/1ou2lignes, saturation/zéros/signaux alternés, formes/biais/FP16/fallbacks ; oracleMLX indépendant et test mutation de formule. Oracles complets/logits/états/transactions, bridge1/2/3/17/refus/annulations ; suites/fmt/Clippy/build et tentativeKani/CBMC réelle sansstubs.

Vitesse seulement si exacte : même batterie/M5/modèle65c89531/MLX0.32.2, cache5Gio89slots/allocator512Mio/readers4/overlap1/ctx4096. Baseline immuable retenue, nouvelles mesuresH/C128tokens/127decode, chauffe1+3mesures par processus, deux toursH-C/C-H MAIN/HOLD OFF puisMTP (16bras). Chaque paire≥1%, étendue≤3points, surplusRAM≤256Mio, swapouts≤256Mio, ratiointra≤1,25 ; arrêt au premier tour si gaininsuffisant. Tous résultats128/préfixes64 exacts ; un modèle seul sans compilation/proveur. Conserver essaisnégatifs ; pas de relance pourbruit. Source/fichiers/bruts dans opt-24-hc-epilogues ; aucune vitesse24 encore exécutée.

- 22 1-MAIN-mtp-C : **validated**, débit10.186822208479592tok/s, pic10124612960octets, swapouts+25362432octets ; opt-22-hc-pair/speed/execution.json et rapport du bras.

- 22 1-HOLD-mtp-H : **validated**, débit8.906274409043197tok/s, pic10135573856octets, swapouts+0octets ; opt-22-hc-pair/speed/execution.json et rapport du bras.

- 24 deux préparations archivées hors checkout : sur22 puis variante sur20, après premier résultatMTP22 sous seuil. Stage/candidate-on-22.patch etcandidate.patch ; aucune compilation/exécution24, source22 mesurée inchangée. Décision22 attendue après8bras conformément au protocole.

- 22 1-HOLD-mtp-C : **validated**, débit9.292459539048338tok/s, pic10179220856octets, swapouts+0octets ; opt-22-hc-pair/speed/execution.json et rapport du bras.

- **22 confirmation128 terminée : rejected**, 8/16bras ; first-round speed criterion failed. Résultat opt-22-hc-pair/speed/result.json, tous échecs et bras non lancés conservés. Décision d’intégration après inspection.

- **22 clos/rejeté** :8bras/32réponses exactes ; MAINOFF9,794→9,925, HOLDOFF9,365→9,677 ; MAINMTP10,224→10,187(−0,37%), HOLDMTP8,906→9,292(+4,34%). SeuilMTP+1% échoué, huit bras de confirmation non lancés. Swapouts cumulés25 362 432octets (seulMAINMTP C), surpluspicmax43 647 000octets ; tous sous bornes. Source/binaire22 archivé, restaurer20. Aucun gain22 publié. assessment.json etrapportHCpair complétés.

- 24 appliqué sur20 retenu23292112, après archivage/retrait22. SeulT1optimisé, T2restefallbackMLX ; têteMTPFP16 gardechaîneMLX. Qualité/suites/proofavantvitesse ; aucuneexécution24àcestade.

- 24 fmt : **passed**, opt-24-hc-epilogues/build-initial.json etlog ; aucun débitmesuré.

- 24 clippy : **passed**, opt-24-hc-epilogues/build-initial.json etlog ; aucun débitmesuré.

- 24 compile-tests : **passed**, opt-24-hc-epilogues/build-initial.json etlog ; aucun débitmesuré.

- 24 primitives : **passed**, primitives.json/log etprototype-initial.patch conservés ; aucunevitessemoteurmesurée.

- 24 mutation échelleHC1/4→1/2 détectée paroracle ; shaderrestauré byteexact, testrepasse, binairetests SHAidentique. mutation.json ; aucunmutantchronométré.

- 24 fmt-check : **passed**, checks.json/log ; inspecter les diagnostics formels, aucune vitesse24.

- 24 cpu : **passed**, checks.json/log ; inspecter les diagnostics formels, aucune vitesse24.

- 24 release-suite : **passed**, checks.json/log ; inspecter les diagnostics formels, aucune vitesse24.

- 24 build : **passed**, checks.json/log ; inspecter les diagnostics formels, aucune vitesse24.

- 24 kani-actual : **failed**, checks.json/log ; inspecter les diagnostics formels, aucune vitesse24.

- 24 cbmc-metal : **failed**, checks.json/log ; inspecter les diagnostics formels, aucune vitesse24.

- 24 avantqualitémodèle : isoler les11testsQwen dans11processus séquentiels pour libérer les cachesMLX entre tests, suite22 avait+1,09Gio de swap. Mêmesoracles/assertions ; pasunbenchmarkdevitesse. Vérifierlecompte1partest, snapshotsVM/alimentationavant/après etarrêtsbornés. KaniICEavantobligations/CBMCMSLunsupported/CrossHairabsent ; propriétésnonvérifiées.

- 24 qualité flash_attention_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log. Aucun gainmoteur24 revendiqué.

- 24 qualité flash_components_match_reference_on_identical_inputs : **passed**, swapouts+0octets ; quality.json/log. Aucun gainmoteur24 revendiqué.

- 24 qualité flash_hc_write_matches_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log. Aucun gainmoteur24 revendiqué.

- 24 qualité flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; quality.json/log. Aucun gainmoteur24 revendiqué.

- 24 qualité flash_mtp_head_matches_reference_and_cache_only : **passed**, swapouts+0octets ; quality.json/log. Aucun gainmoteur24 revendiqué.

- 24 qualité flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; quality.json/log. Aucun gainmoteur24 revendiqué.

- 24 qualité flash_norms_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log. Aucun gainmoteur24 revendiqué.

- 24 qualité flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; quality.json/log. Aucun gainmoteur24 revendiqué.

- 24 qualité flash_ple_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log. Aucun gainmoteur24 revendiqué.

- 24 qualité flash_projections_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log. Aucun gainmoteur24 revendiqué.

- 24 qualité flash_qsa_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log. Aucun gainmoteur24 revendiqué.

- 24 qualité held : **passed**, swapouts+0octets ; quality.json/log. Aucun gainmoteur24 revendiqué.

- 24 qualité ssd : **passed**, swapouts+0octets ; quality.json/log. Aucun gainmoteur24 revendiqué.

- 24 qualité bridge : **passed**, swapouts+95354880octets ; quality.json/log. Aucun gainmoteur24 revendiqué.

- 24 qualité complète inspectée :11Qwen isolés+1held+3SSD passent ; bridge1/2/3/17/refus/annulations validé201,31s. Swapoutsbridge+95 354 880octets, autrescontrôlesmodèle+0, sousborne256Mio ; tousenfantsjoints. Sources/binairesbyteexacts. Débutcomparaisonrelease surbatterie avecnouveauxH20, commande speed-supervisor.txt ; pasdecompilation/proveur concurrent.

- 24 1-MAIN-baseline-H : **validated**, débit9.43066047657083tok/s, pic9298632192octets, swapouts+0octets ; opt-24-hc-epilogues/speed/execution.json et rapport du bras.

- 24 1-MAIN-baseline-C : **validated**, débit9.395250329986363tok/s, pic9272057320octets, swapouts+0octets ; opt-24-hc-epilogues/speed/execution.json et rapport du bras.

### FLASHSSD-2026-10-13-25 — préparation GDN Flash fusionnée — rejeté, prototype retiré

Relus23, profil21 etPERF109 (préparation GDN de Qwen3.5) : `gated_delta::prepare_qkv` existe mais n’est pas applicable directement à Flash. Flash normalise Q/K par somme des carrés FP16 avec epsilonFP16 ; l’ancien kernel calcule une RMSFP32. La convolution Flash et ses états restent séquentiels dansOFF etMTP. Hypothèse nouvelle pour ce port : fusionner concat/history, convolutionFP32→FP16, SiLUFP16 et normalisationsL2FP16 de Flash, en préservant ces arrondis. Ne pas reprendre la fusion complète préparation/récurrenceRapidMLX rejetée sur35B, niPERF34convseule. Inspiration de structure : kernel localPERF109 et Sushi2c602b9e qwen4-perf/GDN ; aucune performance amont attribuée auM5local.

Préparer horscheckout pendant24, sansbuild/GPU/proveur. Baseline aprèsdécision24 :20ou24 seulementsiqualifié. Portée `Gdn::forward` deFlash, helperprivé de préparation et shader spécialisé1×10240,4taps,16/48heads128. Garder projections, récurrenceFP32, étatsQSA/PLE, experts etbudgetsSSD inchangés. Restituerconv/Q/K/V/historique pour desoracles complets ; aucunétatpersista nt supplémentaire.

Qualité avant vitesse : chaîneMLX originale indépendante surpoidsréels/entréesdéterministes, toutesvaleurs/formes/finitude/octets des5sorties, historiqueinitial/nonvide/strides/invalides/valeurslimites ; mutantderéduction/arrondi détectable. Puis11testsQwen isolés,16positionsindépendantes, commits1/2/sessions/têteMTP,3SSD, bridge1/2/3/17/refus/annulations ; fmt/Clippy/build/suites etKani/CBMCsurcheminréel. Au premierécart numérique, diagnostiquer sans vitesse ; nejamais assouplirla tolérance. Protocole réel àfiger avant exécution surbaseline retenue ; aucunevitesse25 encoremesurée.

- 24 1-HOLD-baseline-H : **validated**, débit9.223453037875625tok/s, pic9296977408octets, swapouts+0octets ; opt-24-hc-epilogues/speed/execution.json et rapport du bras.

- 24 1-HOLD-baseline-C : **validated**, débit9.017486557487052tok/s, pic9294421456octets, swapouts+0octets ; opt-24-hc-epilogues/speed/execution.json et rapport du bras.

- 25 préparé horscheckout (build/flash-opt-25-stage) : kernelFlashspécifique1ligneconv4+L2half, cinqsorties etcontrôles358400valeurs/strides/zéros/faibles/grandesactivations/refus ; Kani3i8sansassume survraichemin. MétadonnéesSHA conservées ; aucunecompilation/exécution25. Source24 mesurée inchangée.

- 24 1-MAIN-mtp-H : **validated**, débit9.798763236876606tok/s, pic10340947296octets, swapouts+0octets ; opt-24-hc-epilogues/speed/execution.json et rapport du bras.

- 25 rapport de préparation : [GDN Flash](../../../docs/performance/flash-dflash/flash-gdn-prepare-2026-10-13.md), aucuneexécution25. La préparation resteisolée pendantlesmesures24.

- 24 1-MAIN-mtp-C : **validated**, débit10.220660026081195tok/s, pic10160395640octets, swapouts+0octets ; opt-24-hc-epilogues/speed/execution.json et rapport du bras.

- 24 1-HOLD-mtp-H : **validated**, débit9.398262260538404tok/s, pic10087650704octets, swapouts+0octets ; opt-24-hc-epilogues/speed/execution.json et rapport du bras.

- 24 1-HOLD-mtp-C : **validated**, débit9.391059543473457tok/s, pic10096022856octets, swapouts+0octets ; opt-24-hc-epilogues/speed/execution.json et rapport du bras.

- **24 confirmation128 terminée : rejected**, 8/16bras ; first-round speed criterion failed. Résultat opt-24-hc-epilogues/speed/result.json, tous échecs et bras non lancés conservés. Décision d’intégration après inspection.

- 25 préparation renforcée avantexécution :8cas/409600valeurs attendues, casnormeFP16débordante versinf (sortiesfinieszéro), refusdtype des3entrées etbatch2 ; source/stageSHAactualisés. Fixer maintenantmacro25 :mêmeprotocole24 sur20retenu (tousdeuxOFF24sousseuil), nouveauxH/C128/3mesures/deuxtours16bras, OFFpuisMTP,chaquepaire≥1%/étendue≤3points, RAMextra256Mio/swap256Mio/ratio1,25, batterieavant/après,ctx4096/cache5Gio/readers4/allocator512Mio/overlap1. Arrêtaprès8brassiseuiléchoué, aucune relancepourbruit. Seulequalitéprécèdera lavitesse ; aucun25exécuté.

- **24 clos/rejeté** :8bras/32réponsesexactes, huitbras nonlancés. ÉcartsOFF−0,38%/−2,23%, MTP+4,31%/−0,08% ; critèreséchoués, aucungainintégré. Swapouts+0surles8bras, surpluspicmax8 372 152octets. assessment.json etrapportfusioncomplétés ; sources24archivées puisrestaurées20.

- 25 appliqué aprèsretrait24, baseline20retenue23292112/7a9a2120. Seulsqwen4.rs etnouveaushaderFlashGDN modifiés ; aucunépilogue24 niHCpair22 conservé. Contrôlesavantvitesse, sourcesinitialesarchivées ; aucuneexécution25àcestade.

- 25 fmt : **passed**, build-initial.json/log ; aucun débit25mesuré.

- 25 clippy : **passed**, build-initial.json/log ; aucun débit25mesuré.

- 25 compile-tests : **passed**, build-initial.json/log ; aucun débit25mesuré.

- 25 primitivesinitiales : **failed**, primitives.json/log/sourcearchivée ; aucuntiming25.

- 25 premieroracle échoue surQ (sortie1), convolutionexacte ; aucunevitesse. Avantcorrection, ajouterdiagnostic des8premièresdifférences etdu premierheadconv, puis examiner réduction/arrondisL2MLX. Toléranceinchangée ; échecinitialpréservé.

- 25 diagnostic : premièresdifférencesQ auhead15, convexacte. SourcesMLX0.32.2 reduce.metal/ops.h : sommeF16 utiliseaccumulateurF16 etsimd_sumhalf, pasaccumulationfloat puiscastfinal. Correctionprécise : accumulerchaquelanesommeetsimd enhalf ; garderconvFP32 etnormalisationinchangées. SourcesURL/SHA dansmlx-reduction-sources.json, diagnosticinitialconservé. Recontrôle8cas avantmodèle, aucuntiming.

- 25 correctionaccumhalfencore enéchec (Qhead10), logsrepaired-primitives/half-accum.metal conservés. Nouvellecorrectionavantretest : forcerlesarrondisF16 du carréavantaddition etduproduitnormaliséavantscale parvolatilehalf, commelesbuffers séparésMLX ; éviterFMA/réassociationducompilateur. Pasderelâchementnumérique ni vitesse.

- 25 arrondiscorrigés : **8cas/409600valeurs passentbitexactes**, rounding-primitives.log, dontdébordementnormehalf etstrides. Échecsprécédents conservés. Avantqualitéglobale, mutationhistoiret+1→t pourvérifierlesoctetsd’état ; retirerleseuldumpverbeux128valeursdu diagnostic, conserverpremièresdifférences. Aucun débit25.

- 25 mutationhistorique détectée sursortie4, shaderrestaurébyteexact etoracle8casrepasse ; mutation.json. Aucunmutantchronométré.

- 25 clippy-final : **passed**, checks.json/log ; diagnosticsformelsàinspecter, aucunevitesse25.

- 25 fmt-check : **passed**, checks.json/log ; diagnosticsformelsàinspecter, aucunevitesse25.

- 25 cpu : **passed**, checks.json/log ; diagnosticsformelsàinspecter, aucunevitesse25.

- 25 release-suite : **passed**, checks.json/log ; diagnosticsformelsàinspecter, aucunevitesse25.

- 25 build : **passed**, checks.json/log ; diagnosticsformelsàinspecter, aucunevitesse25.

- 25 kani-actual : **failed**, checks.json/log ; diagnosticsformelsàinspecter, aucunevitesse25.

- 25 cbmc-metal : **failed**, checks.json/log ; diagnosticsformelsàinspecter, aucunevitesse25.

- 25 qualité flash_attention_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log, aucun gain25 revendiqué.

- 25 qualité flash_components_match_reference_on_identical_inputs : **passed**, swapouts+0octets ; quality.json/log, aucun gain25 revendiqué.

- 25 qualité flash_fused_gdn_prepare_matches_chain_and_boundaries : **passed**, swapouts+0octets ; quality.json/log, aucun gain25 revendiqué.

- 25 qualité flash_hc_write_matches_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log, aucun gain25 revendiqué.

- 25 qualité flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; quality.json/log, aucun gain25 revendiqué.

- 25 qualité flash_mtp_head_matches_reference_and_cache_only : **passed**, swapouts+0octets ; quality.json/log, aucun gain25 revendiqué.

- 25 qualité flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; quality.json/log, aucun gain25 revendiqué.

- 25 qualité flash_norms_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log, aucun gain25 revendiqué.

- 25 qualité flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; quality.json/log, aucun gain25 revendiqué.

- 25 qualité flash_ple_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log, aucun gain25 revendiqué.

- 25 qualité flash_projections_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log, aucun gain25 revendiqué.

- 25 qualité flash_qsa_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log, aucun gain25 revendiqué.

- 25 qualité held : **passed**, swapouts+0octets ; quality.json/log, aucun gain25 revendiqué.

- 25 qualité ssd : **passed**, swapouts+0octets ; quality.json/log, aucun gain25 revendiqué.

- CI20publié23292112 inspectée : NativeLinux/macOS etKaniFlashciblé réussis ; Regressionchecks réussis. SuiteKanicomplète annuléeparlimite1heure, annotationGitHubconfirmée(commebase36bae3ad), pasCIintégraleverte. opt-25-gdn-prepare/ci-23292112.json etci-kani-annotations.json.

- 25 qualité bridge : **passed**, swapouts+0octets ; quality.json/log, aucun gain25 revendiqué.

- 25 qualitécomplèteinspectée :12Qwen+1held+3SSD etbridge1/2/3/17/refus/annulations passent, swapouts+0pourtouscontrôles. Sources/binairesSHAinchangés. Débutvitesse surbatterie, nouveauxH20 ; speed-supervisor.txt réutilisegardes24(ASTbyteidentique/14cas), aucuncompilateur/proveur/autremodèle.

- 25 1-MAIN-baseline-H : **validated**, débit9.998060645473892tok/s, pic9297321424octets, swapouts+0octets ; opt-25-gdn-prepare/speed/execution.json et rapport du bras.

- 25 1-MAIN-baseline-C : **validated**, débit10.122709255056575tok/s, pic9297255912octets, swapouts+0octets ; opt-25-gdn-prepare/speed/execution.json et rapport du bras.

- 25 1-HOLD-baseline-H : **validated**, débit9.747831997004658tok/s, pic9295060408octets, swapouts+0octets ; opt-25-gdn-prepare/speed/execution.json et rapport du bras.

- 25 1-HOLD-baseline-C : **validated**, débit9.783586018034558tok/s, pic9271860688octets, swapouts+0octets ; opt-25-gdn-prepare/speed/execution.json et rapport du bras.

- 25 1-MAIN-mtp-H : **validated**, débit10.323326554355127tok/s, pic10266137928octets, swapouts+0octets ; opt-25-gdn-prepare/speed/execution.json et rapport du bras.

- 25 1-MAIN-mtp-C : **validated**, débit10.42068282876955tok/s, pic10071446904octets, swapouts+0octets ; opt-25-gdn-prepare/speed/execution.json et rapport du bras.

- 25 1-HOLD-mtp-H : **validated**, débit8.889384610126902tok/s, pic10207368568octets, swapouts+0octets ; opt-25-gdn-prepare/speed/execution.json et rapport du bras.

- 25 1-HOLD-mtp-C : **validated**, débit9.02466140620693tok/s, pic10107835744octets, swapouts+0octets ; opt-25-gdn-prepare/speed/execution.json et rapport du bras.

- **25 confirmation128 terminée : rejected**, 8/16bras ; first-round speed criterion failed. Résultat opt-25-gdn-prepare/speed/result.json, tous échecs et bras non lancés conservés. Décision d’intégration après inspection.

- **25 clos/rejeté** : inspection indépendante des8bras/32réponses exactes, compteursMTP identiques, toutes empreintes inchangées et enfants joints. OFF +1,247%/+0,367%, MTP +0,943%/+1,522% : seuil≥1% échoué dans deux cellules, huitbras suivants nonlancés. Tousswapouts+0octet, aucun surpluspic candidat. Sources/shader25archivés puis retirés ; code20/23292112 restauré exactement. assessment.json et rapportGDN consignent la décision ; objectif15tok/s nonatteint.

- Clôture22–25 : retour exact aux sources20 publiées. Répétition de contrôle limitée, sans benchmark : reconstruire le releaseMLX/chat pour retirer le binaire25 du target partagé, vérifier son empreinte contre20 et le diff natif nul. Les oracles et suites20 ne sont pas relancés si sources/binaire identiques. Consigner la commande et le résultat dans opt-25-gdn-prepare/retained-build.json/log. Aucun nouvel essai de vitesse.

- Clôture : build releaseMLX/chat réussi32,48s, diff natif nul. SHA4d4f9780 différent de7a9a2120 car identité de compilation36bae3adc7be-dirty→23292112fc16-dirty ; otool vérifie __text et données identiques, seules deux chaînes de révision changent dans les constantes inspectées. retained-build.json et retained-binary-inspection.json conservés. Les chiffres de débit restent ceux du binaire20 archivé ; aucune nouvelle vitesse attribuée au binaire reconstruit.

### FLASHSSD-2026-10-13-26 — vérification MTP et frontières SSD après les rejets22–25 — recherche en cours

Nouvelle demande utilisateur : poursuivre sur batterie avec témoins frais, OFF/MTP et RAM/swap bornés. Avant recherche, relus les essais13/14B/17/20/21/22/24/25 et leurs rapports. Source retenue fb782d98 (natif identique23292112), moteur20 immuable7a9a2120 ; aucune nouvelle inférence lancée. Examiner les synchronisations de routes, le calcul des hits/misses et les états de vérification pour trouver une transformation distincte des groupements15/22, des fusions18/24/25 et de l'overlapOFF17 rejetés. Commencer par lecture statique et données21 ; ne pas relancer un profil identique sans propriété nouvelle. Consigner appels, invariants et raison avant tout prototype ou mesure. Toute piste concrète aura un protocole séparé : correction/logits/états/bridge avant vitesse, nouvelle baseline batterie, cache5Gio/allocator512Mio/readers4, surpluspic et swapouts≤256Mio/bras, pas de compilation concurrente. Recherche26 n'établit aucun gain.

- 26 lecture statique terminée : `SsdMoe::forward_many` calcule les routes, soumet les hits avec `async_eval`, attend `fill_many`, puis construit l'expert partagé. `Array::async_eval_all` existe déjà ; les banques sont évaluées/stables et le lecteur écrit seulement les slots froids protégés. Nouvelle piste27 : joindre le partagé résident à la soumission des hits **après** les routes et avant les lectures. Distinct des essais34-C/D/E de l'ancien projet (soumission avant retour route/second stream), de17 (suppression overlap) et15 (GEMV partagé deux lignes). Aucun changement de stream, précision, experts ou capacité. Recherche26 close, aucun gain mesuré.

### FLASHSSD-2026-10-13-27 — expert partagé pendant les lectures SSD — préenregistré, non exécuté

Hypothèse : les ~27ms/pas de remplissage mesurées21 peuvent masquer une partie du calcul partagé encore construit après les lectures. Déplacer son graphe exact en amont du remplissage, et le soumettre avec les hits dans **un seul** `Array::async_eval_all`, uniquement si overlapON et au moins un miss. Sur all-hot et overlapOFF, conserver l'évaluation différée sans nouvelle soumission. Pas de copie persistante ni d'option, lignes T1 conservées pour le partagé en vérificationMTP. Portée : `SsdMoe::forward_many` et son test réel ; callers cibleOFF/verify_pair/têteMTP et gestion erreurs. Après échec de lecture : invalider puis terminer hits/partagé soumis avant reprise, en conservant l'erreurI/O.

Avant vitesse : oracle MoE indépendant90paires/capacités10/20/143/lecteurs1/2/4/overlapON-OFF et entréesinvalides ; renforcer erreurs avec hits+misses simultanés et reprise exacte. Mutation d'omission du partagé détectée puis source restaurée. Oracles modèle16positions/logits/états, transactionsMTP, tête/session et vrai bridge budgets1/2/3/17/refus/annulations ; chaque testmodèle dans un processus séparé pour éviter le swap du harnais22. Fmt/Clippy strict/buildMLXchat/suitesCPU etrelease ; Kani tenté sur le vrai chemin via harnais existant ou ajouté, limites FFI explicites. Inspecter workflows et CI du commit exact.

Vitesse seulement après correction : H20immuable7a9a2120 versus C27identifié, M5/24Gio/MLX0.32.2/checkpoint65c89531 EXL3 2,05bpw. **Batterie** avant/après chaque bras, nouvelles mesuresH, apps ouvertes, cache5Gio89slots/allocator512Mio/readers4/overlap1/ctx4096. MAIN/HOLD×OFFpuisMTP, H-C puisC-H (16bras), une chauffe128 puis3générations128 (127décodés), médiane3. Paritécomplète128 etpréfixe64 avant timingcandidat ; compteursMTPinchangés. Chaque paire≥1%, étendue≤3points/cellule ; surpluspic≤256Mio, swapouts≤256Mio/bras et ratio intra-bras≤1,25. Arrêtaprès8siunseuiléchoue ; arrêtimmédiatsurqualité/mémoire/power/dérive, processusbornés360s et enfantsjoints. Unseul modèle, aucunbuild/proveur concurrent. Pasderelancepourbruit ; pousserdansPR34si validé. Preuves : opt-27-shared-overlap. Aucun débit27 mesuré.

- 27 clippy : exit0, build-initial.json/log ; pas de vitesse.

- 27 compile-tests : exit0, build-initial.json/log ; pas de vitesse.

- 27 compile-primitives : exit0, primitives.json/log ; avant vitesse.

- 27 primitives : exit0, primitives.json/log ; avant vitesse.

- 27 oracle MoE renforcé réussi,90paires et18reprises avec hits+misses ; mutation omettant le partagé détectée, source restaurée et oracle repassé. mutation.json/logs ; aucune mesure de débit.

- 26 complément de lecture : le routeur Flash512/top10 utilise encore le classement quadratique legacy, alors que `router.rs::top8_simd` est limité à256experts/FP16. Piste distincte28 à étudier statiquement après lancement de la campagne27 : adaptation top10/512 FP32 ou FP16 conservant clés, NaN/zéros/ties, ordre croissant des gagnants et sommes exactes. Aucune modification ni exécution28 autorisée par cette seule note ; protocole numérique requis avant prototype. Cette recherche vise la frontièreGPU→routes qui bloque les lectures SSD.

- 27 fmt : **passed**, checks.json/log ; aucun débit27.

- 27 clippy : **passed**, checks.json/log ; aucun débit27.

- 27 cpu : **passed**, checks.json/log ; aucun débit27.

- 27 release-suite : **passed**, checks.json/log ; aucun débit27.

- 27 build : **passed**, checks.json/log ; aucun débit27.

- 27 kani-actual : **unverified**, checks.json/log ; aucun débit27.

- 27 qualité flash_attention_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log, aucun gain revendiqué.

- 27 qualité flash_components_match_reference_on_identical_inputs : **passed**, swapouts+0octets ; quality.json/log, aucun gain revendiqué.

- 27 qualité flash_hc_write_matches_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log, aucun gain revendiqué.

- 27 qualité flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; quality.json/log, aucun gain revendiqué.

- 27 qualité flash_mtp_head_matches_reference_and_cache_only : **passed**, swapouts+0octets ; quality.json/log, aucun gain revendiqué.

- 27 qualité flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; quality.json/log, aucun gain revendiqué.

- 27 qualité flash_norms_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log, aucun gain revendiqué.

- 27 qualité flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; quality.json/log, aucun gain revendiqué.

- 27 qualité flash_ple_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log, aucun gain revendiqué.

- 27 qualité flash_projections_match_upstream_rounding : **passed**, swapouts+0octets ; quality.json/log, aucun gain revendiqué.

- 27 qualité flash_qsa_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log, aucun gain revendiqué.

- 27 qualité held : **passed**, swapouts+0octets ; quality.json/log, aucun gain revendiqué.

- 27 qualité ssd : **passed**, swapouts+0octets ; quality.json/log, aucun gain revendiqué.

### FLASHSSD-2026-10-13-28 — top10 SIMD pour les routes Flash512 — préparation hors checkout, non exécutée

Relus MTP-05/C (top8/256 FP16 et correction NaN), router.rs et profils09/21. Le chemin Flash512/top10 reste quadratique512×512 ; aucun top10SIMD n'est présent. Adapter la structure locale à16SIMDgroups×10gagnants, puis fusion160→10 sur32lanes. Préserver clés monotonesFP32, ±0 égaux, NaN classés au-dessus, tie par indice supérieur, ordre ascendant des10gagnants et addition/division sérielles du dtype. Portée : routeur topk seulement pour1/2lignes,512experts,top10,F16/F32 ; autres routes inchangées. Inspiration déjà attribuéeMTPLX dans THIRD_PARTY_NOTICES, étendre l'attribution si retenu. Pas d'approximation de probabilité ni de sélection d'experts.

Pendant27 : seulement patch/stage hors checkout, aucune compilationGPU/proveur ou inférence28. Après clôture27, baseline = dernier code validé/poussé, jamais un prototype rejeté. Avant vitesse28 : oracles legacy complet + triCPU indépendant sur96combinaisons (1/2rows×F16/F32×normalisationON/OFF×12cas), valeurs extrêmes/±NaN/±inf/±0/ties/valeurs prochesFP32/fixtures déterministes ; comparer formes/cardinalités, tous IDs et bits scores, classifier explicitement les nonfinis attendus. Strides, erreurs et fallback3lignes/autresk/dtypes ; mutationtie détectée, puis restauration. Modèle/oracles16positions, sessionsMTP etbridge réel, fmt/Clippy/build/suites, tentativeKani cheminréel etCBMCMSL ; pas depreuveGPU déduite des tests. Aucun microbenchmark demandé pour décider le gain : seul débit moteur réel après correction.

Prévoir même protocole batterie27 avec nouveauxtémoins : cache5Gio89slots/allocator512/readers4/overlap1/ctx4096, deuxpromptsOFFpuisMTP,16brasH-C/C-H, chauffe128+3mesures128, toushashes/textes128/préfixes64 etcompteursMTP exacts. Chaque paire≥1%, étendue≤3points, surpluspic/swap≤256Mio/bras, ratio≤1,25. Arrêtà8si seuiléchoué, pasderelancepourbruit. Identités finales à fixer avant toute exécution. Gain28/RAM/swap : non mesurés.

- 27 qualité bridge : **passed**, swapouts+0octets ; quality.json/log, aucun gain revendiqué.

- 27 qualité inspectée :11Qwen+oracleheld+3SSD etbridge1/2/3/17/refus/annulation réussis ; toutes les14exécutions sans swapouts supplémentaires. fmt/Clippy/build,87CPU/2ignorés,107release/98ignorés passent. Kani cheminréel échoue intrinsics.rs:243 avantobligations, pasdepreuveGPU. Candidat59e694a0/tests e44ef8bf fixé dansidentity.json ; lancement vitesse batterie contre20, guardes25identiques/14cas24 réutilisés. 28 restehorscheckout/nonexécuté.

- 27 1-MAIN-baseline-H : **validated**, débit9.383844891241127tok/s, pic9296584144octets, swapouts+2359296octets ; opt-27-shared-overlap/speed/execution.json et rapport du bras.

- 27 revue avant rétention : nouvelle branche de préparation/soumission partagé peut échouer après réservation et avantfill, laissant des clés valides sans chargement. Arrêt explicite du superviseur initial pour correction, pas pour bruit. Première garde de nom refusée (Python majuscule), aucun signal alors ; commande réelle vérifiée avantSIGINT. Préserver source59e694a0/qualité et campagneinterrompue. Déplacer construction partagée avant réservation et invalider/join sur échecasync ; ajouter défaut de projection partagée/reprise. Répéter les contrôles affectés et repartir avec nouveauxtémoins sur le binaire corrigé, mêmes critères ; aucun gain initial27 revendiqué.

- 27 1-MAIN-baseline-C : **interrupted**, débitnon mesurétok/s, picnon mesuréoctets, swapouts+non mesuréoctets ; opt-27-shared-overlap/speed/execution.json et rapport du bras.

- **27 confirmation128 terminée : interrupted**, 1/16bras ; KeyboardInterrupt(). Résultat opt-27-shared-overlap/speed/result.json, tous échecs et bras non lancés conservés. Décision d’intégration après inspection.

- 27 nouvelle régression reproduite sur prototypeinitial : projectionpartagée invalide laisse des slots nonlus marquésvalides ; oracle échoue sur ce message. failure-reproduction.json etpatchpréfix conservés. Correction de cet état requise avant toute reprise vitesse.

- 27 corrigé fmt : **passed**, repair/checks.json/log.

- 27 corrigé clippy : **passed**, repair/checks.json/log.

- 27 corrigé cpu : **passed**, repair/checks.json/log.

- 27 corrigé release-suite : **passed**, repair/checks.json/log.

- 27 corrigé build : **passed**, repair/checks.json/log.

- 27 corrigé kani-actual : **unverified**, repair/checks.json/log.

- 27 corrigé qualité ssd : **passed**, swapouts+0octets ; repair/quality.json/log.

- 27 corrigé qualité flash_attention_stages_match_upstream : **passed**, swapouts+0octets ; repair/quality.json/log.

- 27 corrigé qualité flash_components_match_reference_on_identical_inputs : **passed**, swapouts+0octets ; repair/quality.json/log.

- 27 corrigé qualité flash_hc_write_matches_upstream_rounding : **passed**, swapouts+0octets ; repair/quality.json/log.

- 27 corrigé qualité flash_matches_independent_reference_states_and_logits : **passed**, swapouts+0octets ; repair/quality.json/log.

- 27 corrigé qualité flash_mtp_head_matches_reference_and_cache_only : **passed**, swapouts+0octets ; repair/quality.json/log.

- 27 corrigé qualité flash_mtp_session_preserves_greedy_sequence_target_and_head_states : **passed**, swapouts+0octets ; repair/quality.json/log.

- 27 corrigé qualité flash_norms_match_upstream_rounding : **passed**, swapouts+0octets ; repair/quality.json/log.

- 27 corrigé qualité flash_pair_verification_preserves_serial_logits_and_all_states : **passed**, swapouts+0octets ; repair/quality.json/log.

- 27 corrigé qualité flash_ple_stages_match_upstream : **passed**, swapouts+0octets ; repair/quality.json/log.

- 27 corrigé qualité flash_projections_match_upstream_rounding : **passed**, swapouts+0octets ; repair/quality.json/log.

- 27 corrigé qualité flash_qsa_stages_match_upstream : **passed**, swapouts+0octets ; repair/quality.json/log.

- 27 corrigé qualité held : **passed**, swapouts+0octets ; repair/quality.json/log.

- 28 préparation statique horscheckout : top10/512 et oracle96combinaisons/192comparaisons avec copie explicite pour produire de vrais strides surdeuxlignes. Piège repéréavanttest : compact_for_cache aurait conservé la vue, doubletranspose aurait annulé les strides ; remplacé par copie de bytes transposés. Aucun28exécuté. Stage etempreintes sousbuild/flash-opt-28-stage.

- 27 corrigé qualité bridge : **passed**, swapouts+0octets ; repair/quality.json/log.

- 27 corrigé qualifié avantvitesse : nouvelle régression repasse avec18échecspréparation/reprises,90pairesMoE et18échecsI/O mixtes. Les11Qwen+held+3SSD etbridge restent exacts, toutes14exécutions swapouts+0octet. Binaire3faac16c/testse17266f8 etsource fixés dansrepair/identity.json ; nouvellesmesuresHbatterie maintenant, mêmesgardes/seuils etanciensrésultatsinterrompusconservés. Batterie35%, secteur nonutilisé.

- 27 corrigé 1-MAIN-baseline-H : **validated**, débit9.53957094886844tok/s, pic9298353616octets, swapouts+0octets ; opt-27-shared-overlap/speed/execution.json et rapport du bras.

- 27 corrigé 1-MAIN-baseline-C : **validated**, débit9.331523058223162tok/s, pic9274269136octets, swapouts+0octets ; opt-27-shared-overlap/speed/execution.json et rapport du bras.

- 27 corrigé 1-HOLD-baseline-H : **validated**, débit9.191632085533893tok/s, pic9291505104octets, swapouts+0octets ; opt-27-shared-overlap/speed/execution.json et rapport du bras.

- 26 complément statique pendant vitesse27 : vérifier aussi le dispatch EXL3 des slots experts, sans modifier le candidat mesuré. Comparer la forme FlashH2560/I640/K2/MUL1 au kernel local et aux sources Sushi épinglées23 ; ne pas réintroduire NT2/T2 déjà rejetés15. Objectif : identifier si une projection lit ou transforme des données inutilement ; aucun nouveau benchmark/prototype lancé par cette lecture.

- 27 corrigé 1-HOLD-baseline-C : **validated**, débit9.02867251305265tok/s, pic9273843152octets, swapouts+0octets ; opt-27-shared-overlap/speed/execution.json et rapport du bras.

- 26 inspection EXL3 : `expert_slots` relit de petits indices créés surCPU, pas des routes calculéesGPU ; aucune synchronisation GPU coûteuse nouvelle démontrée par ce seul appel. Les transforms/gathers existent déjà, leur fusion exigerait un nouvel oracle d'arrondis. Correction de portée :15 regroupait MB2 des projections résidentes en gardant NT1 ;10 testait NT2 résident. Le chemin **slots** gardeNT1/SG4/réductionréférence et n'était pas NT2 dans ces essais. C'est une piste future distincte, nonprototypée/nonmesurée ; ne pas modifier la campagne27 ni réintroduire le groupement15. Priorité28 préparé maintenue.

- 27 corrigé 1-MAIN-mtp-H : **validated**, débit9.644333314386396tok/s, pic10353694048octets, swapouts+0octets ; opt-27-shared-overlap/speed/execution.json et rapport du bras.

- 27 corrigé 1-MAIN-mtp-C : **validated**, débit9.484284382085148tok/s, pic10136229168octets, swapouts+0octets ; opt-27-shared-overlap/speed/execution.json et rapport du bras.

- 27 corrigé 1-HOLD-mtp-H : **validated**, débit8.88032451621885tok/s, pic10090272072octets, swapouts+0octets ; opt-27-shared-overlap/speed/execution.json et rapport du bras.

- 27 corrigé 1-HOLD-mtp-C : **validated**, débit9.041888238167608tok/s, pic10094777720octets, swapouts+168493056octets ; opt-27-shared-overlap/speed/execution.json et rapport du bras.

- **27 corrigé confirmation128 terminée : rejected**, 8/16bras ; first-round speed criterion failed. Résultat opt-27-shared-overlap/speed/result.json, tous échecs et bras non lancés conservés. Décision d’intégration après inspection.

- **27 clos/rejeté** : 8bras/32réponses128 exactes, compteursMTP identiques, empreintes inchangées/enfants joints. OFF −2,181%/−1,773%, MTP −1,660%/+1,819% : trois cellules échouent, seconde moitié non lancée. Swapouts0 sur7bras,168493056octets (160,69Mio) sur dernierMTPcandidat ; surpluspicmax4505648octets. assessment.json et rapports conservés. Retrait du seul prototype27, retour SSD exactfb782d98 ; aucun gain publié.

- **28 démarrage après clôture27** : code retenu20/fb782d98, SSD restauré ; stage top10 appliqué seul au routeur/shader. Première exécution limitée à compilation puis oracle192comparaisons ; identitésbinaire à fixer après correction. Aucun débit28 avant validation complète.

- 28 compile-oracle : **passed**, primitives.json/log ; avant toute vitesse.

- 28 oracle : **passed**, primitives.json/log ; avant toute vitesse.

- 28 mutation départage : [{'name': 'mutant-build', 'command': ['cargo', 'test', '--locked', '--release', '--features', 'mlx,chat', '--lib', '--no-run'], 'limit': 180, 'exit_code': 0, 'status': 'passed', 'reaped': True, 'seconds': 28.468553499958944}, {'name': 'mutant-oracle', 'command': ['/Users/justin/Documents/mix-stq1_0/target/release/deps/mlxl3_native-28585053ede733ec', 'router::tests::flash_top10_matches_legacy_cpu_and_boundaries', '--exact', '--ignored', '--test-threads=1', '--nocapture'], 'limit': 60, 'exit_code': 101, 'status': 'failed', 'reaped': True, 'seconds': 0.3855732499505393}] ; shader original restauré dansfinally, recompilation/repasse requises avant qualité modèle.

- 28 fmt : **passed**, checks.json/log ; aucun débit revendiqué.

- 28 clippy : **failed**, checks.json/log ; aucun débit revendiqué.

- 28 Clippy initial échoue chunks_exact_to_as_chunks dans le nouvel oracle ; remplacement par as_chunks::<512>() sans changement du kernel, diagnostic initial conservé. Mutationtie détectée puis restauration à recompiler.

- 28 fmt : **passed**, checks.json/log ; aucun débit revendiqué.

- 28 clippy : **passed**, checks.json/log ; aucun débit revendiqué.

- 28 cpu : **passed**, checks.json/log ; aucun débit revendiqué.

- 28 release-suite : **passed**, checks.json/log ; aucun débit revendiqué.

- 28 build : **passed**, checks.json/log ; aucun débit revendiqué.

- 28 kani-actual : **unverified**, checks.json/log ; aucun débit revendiqué.

- 28 cbmc-metal : **unverified**, checks.json/log ; aucun débit revendiqué.

- 28 restored-oracle : **passed**, checks.json/log ; aucun débit revendiqué.

- 28 float-router : **passed**, checks.json/log ; aucun débit revendiqué.

- 28 qualité ssd : **passed**, swapouts+0octets ; quality.json/log.

- 28 qualité flash_attention_stages_match_upstream : **passed**, swapouts+0octets ; quality.json/log.

- 28 qualité flash_components_match_reference_on_identical_inputs : **passed**, swapouts+1966080octets ; quality.json/log.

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

- 28 protocole avant vitesse : réserve batterie5% ajoutée comme condition d’interruption avant nouveau bras (pas de changement de seuil de gain). H20 SHA7a9a2120 / C28 SHA248a35c3, tests02b32302. Gardesqualité/vitesse/RAM27 ASTidentiques ; garde réserve8cas frontières/entréesinvalides passent, CrossHair absent. PremierpassageClippy corrigé ; suites87CPU/2ignorés et107release/99ignorés, fmt/clippy/build/oracles routeur passent. KaniICE avant obligations, CBMCabsent : aucune preuveGPU. Qualité modèle/bridge en cours, pas de vitesse avant son succès.

- 28 qualité bridge : **passed**, swapouts+27328512octets ; quality.json/log.

- 28 qualité complète inspectée :11Qwen+held+3SSD etbridge1/2/3/17/refus/annulations/reprises passent. 14processus tousjoints ; swapouts qualité 29294592octets. Sources/empreintes candidat248a35c3 inchangées, SSD égalcode20. Lancement du débit préenregistré après arrêt de toute compilation/preuve/qualité. Now drawing from 'Battery Power' /  -InternalBattery-0 (id=23461987)	18%; discharging; 0:25 remaining present: true /

- 28 1-MAIN-baseline-H : **failed**, débitnon mesurétok/s, picnon mesuréoctets, swapouts+non mesuréoctets ; opt-28-router/speed/execution.json et rapport du bras.

- **28 confirmation128 terminée : failed**, 0/16bras ; ValueError('Battery power required before and after every arm'). Résultat opt-28-router/speed/result.json, tous échecs et bras non lancés conservés. Décision d’intégration après inspection.

- **28 vitesse interrompue par changement d’alimentation** : premierHbatterie18%→secteur18% pendantlebras ; garde échoue comme prévu, enfantjoint,15brasnonlancés. 4réponses128exactes, aucun bras conforme au protocole, aucun candidat28mesuré. Données brutes conservées, aucune vitesse interprétée commegain. Qualiténumérique28 restevalidée ; choix du nouveauprotocole demandé à l’utilisateur, reprise seulement après clarification/conditionappropriée. power-interruption.json.

### FLASHSSD-2026-10-13-28B — top10 SIMD, nouvelle baseline secteur — préenregistré

L’utilisateur autorise explicitement de continuer sur secteur après passage batterie→AC pendant28. Reprendre mêmesbinaires H20/7a9a2120 et C28/248a35c3, qualité/source inchangées ; aucune répétitionqualité nonaffectée. Nouveaux témoins intégralement **secteur**, aucun résultatbatterie réutilisé ou regroupé. Même matrice128 : MAIN/HOLD×OFF/MTP, H-C puisC-H,16bras, chauffe1+3répétitions,127décodés ; cache5Gio/89slots, allocator512Mio/readers4/overlap1/ctx4096, apps ouvertes. Chaque paire≥1%, étendue≤3points/cellule, picsurplus≤256Mio, swapouts≤256Mio/bras, ratio≤1,25, tous128hashes/textes etcompteursMTPexacts,360s/bras/enfantsjoints, unseulmodèleGPU. GardesACavant/après remplacent gardesbatterie ; arrêtà8siune cellule échoue. Aucunecompilation/preuve en parallèle. Preuves séparées sous opt-28-router/ac.

- 28 1-MAIN-baseline-H : **validated**, débit9.828482405189364tok/s, pic9291914704octets, swapouts+1507328octets ; opt-28-router/ac/speed/execution.json et rapport du bras.

### FLASHSSD-2026-10-13-29 — NT2 pour les slots experts Flash — préparation seulement

Après lecture26 et relecture10/15/15B, distinction confirmée :10 modifiait le dispatch dense résident,15 groupait MB2 résident avecNT1. Les slots SSD restentNT1/SG4/réductionréférence ; cette forme n’a pas été testée par ces essais. Hypothèse : deux tiles de sortie par groupe réduisent les lectures redondantes d’activations et le nombre de groupes sur les banques d’experts. Risque : registres et mémoirethreadgroup doublés, occupationGPU moinsbonne. Réutiliser exactement le shader existant, aucune approximation et aucun nouveau poids résident.

Portée proposée : seulement expert_mapped_layout(slot_major), M5/K2/MUL1, formes Flash2560→640 avec2projections et640→2560 avec1projection. NT2, SG4 et splits/ordre deréférence conservés ; toute autreforme NT1 inchangée. Callers expert_slots→SsdMoe OFF/verify_pair/tête ; aucun changementdu cache, des lectures ni des erreurs. Pendant28B : préparer horscheckout seulement, aucune compilation/proveur/GPU29 en parallèle. Baseline29 sera le code finalement retenu après28B, identités à fixer avantexécution.

Qualité prévue avant vitesse : oracle résident NT1 contre slots sur formesréelles, F16/F32,1/2/10/20routes incluant doublons etbornes ; formes/comptes/finitude/tousoctets, scales etentrées déterministes nonnulles, strides. Gardercontrôle128etentréesinvalides ; mutation d’indiceou d’accumulation détectée, restauration/retest. TestsMoE90paires/cold-hot/readfail, oraclesindépendants16positions/logits/états etheld, MTP/commits etbridgebudgets/refus/annulations. Fmt/Clippy/build/suitesCPU/release ; tentativeKani cheminréel, shaderinchangé/proofGPU nonacquise. Aucun microbenchmark nécessaire.

Après qualité : même protocole secteur28B autorisé par l’utilisateur, nouveaux témoins uniquement,16brasH-C/C-H×2promptsOFF/MTP,128tokens/127decode,chauf fe1+3répétitions ; cache5Gio/89slots,allocator512Mio,lecteurs4/overlap1/ctx4096. Gainschaquepaire≥1%,étendue≤3points,extraPic/swapouts≤256Mio/bras,ratio≤1,25,textes/hash128 etcompteursMTPidentiques ; arrêtaprès8siéchec,immédiatsurqualité/power/mémoire/dérive,360s/enfantsjoints. Pasderelancepourbruit. Aucun résultat29 mesuré, prototype horscheckout à préparer.

- 28 1-MAIN-baseline-C : **validated**, débit9.781850265032284tok/s, pic9295240656octets, swapouts+0octets ; opt-28-router/ac/speed/execution.json et rapport du bras.

- 28 1-HOLD-baseline-H : **failed**, débit6.641728617140188tok/s, pic9291161064octets, swapouts+non mesuréoctets ; opt-28-router/ac/speed/execution.json et rapport du bras.

- **28B confirmation128 terminée : failed**, 2/16bras ; AssertionError('severe within-arm throughput drift'). Résultat opt-28-router/ac/speed/result.json, tous échecs et bras non lancés conservés. Décision d’intégration après inspection.

- Clôture28B le2026-10-19 : résultat interrompu par forte dérive intra-bras du témoinHOLD (2bras conformes/16,1témoin échoué,13nonlancés). Unique paireOFFMAIN −0,474%, aucun gain établi ; MTP nonmesuré. Code top10 et attribution spécifiques archivés puis retirés pour isolerLES ; preuves antérieures conservées.29 reste préenregistré/préparation seulement, aucun prototype exécuté, différé à la demandeLES.
