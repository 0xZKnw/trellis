# DFlash2 et publication — 2026-10-10

[Journal du mois](../2026-10.md) · [Recherches](../README.md)

### DFLASH2-2026-10-10-KEY-VIEW-TPS-ISOLATED — avant répétition avec isolation corrigée

Raison nouvelle et explicite : l’essai du9octobre est invalide (MLXL3 lancé enparallèle confirmé parutilisateur, autreKani observé, timeout/swap), pas un échec bruité àrelancer. Machine actuellement sansMLXL3/compilateur/proveur détecté, secteur22%/charge, conditions complètes dansleplan ; nepas comparer lesdébits entrecampagnes ni avec le microCPU. Binaires A ad0bef/B23e0f3, bibliothèques et12sources identiques. Aucun nouveau code moteur/driver ni autre modèleGPU.

Protocole strictement conservé pourlesdeuxvariantes : DFlashAuto/COPY0/PIPELINE0/LOOKUP0/MTPoff, contexte4096, greedy/cachesoff, warm256 parprompt/passe,3×128tokens, repos30s, ABBA unique ; BAAB unique seulement si toutqualifie, gaincode≥3%, nonrégressionFR≥−1%, dérivesentrepasses≤1%. Nouveau contrôle d’isolation toutes2s : reconnaître les noms de processus normalisés dontcargo-kani/CBMC etlesappsMLXL3, exclure seulement ledriver etsesdescendants ; àinterférence, changementalimentation outimeout600s, terminer/rejoindre uniquement le groupepossédé, consigneréchec etaucunretry. ContrôlesCPU du guard avantGPU ; aucunecompilation/preuve pendantmesure. Ancienéchec conservéintégralement, pasdebenchmark27B/appinstallée/push. État **préenregistré**, aucun nouveau gain établi. [Plan](../../../docs/measurements/dflash2-key-view-tps-isolated-2026-10-10/plan.json).

- KEY-VIEW-TPS-ISOLATED démarrage ABBA : guard corrigé/8self-checks passés, aucun moteur/appMLXL3/proveur/compilateur externe détecté, secteur constant ; aucun gain annoncé.

- KEY-VIEW-TPS-ISOLATED résultat ABBA : {"order": "ABBA", "status": "complete", "command": ["/Users/justin/.codex/worktrees/dflash2-stable/mix-stq1_0/.venv/bin/python", "benchmarks/compare_native.py", "/Users/justin/Documents/mix-stq1_0/models/Qwen3.6-35B-A3B-EXL3-2.49bpw", "--baseline", "/Users/justin/.codex/worktrees/dflash2-stable/mix-stq1_0/build/dflash2-key-view-tps-2026-10-09/baseline/mlxl3", "--candidate", "/Users/justin/.codex/worktrees/dflash2-stable/mix-stq1_0/dist/MLXL3 Desktop.app/Contents/Resources/runtime/mlxl3", "--output", "/Users/justin/.codex/worktrees/dflash2-stable/mix-stq1_0/docs/measurements/dflash2-key-view-tps-isolated-2026-10-10/abba", "--prompt-file", "/Users/justin/.codex/worktrees/dflash2-stable/mix-stq1_0/docs/measurements/dflash2-key-view-tps-isolated-2026-10-10/code-prompt.txt", "--tokens", "128", "--warmup-tokens", "256", "--repeats", "3", "--order", "ABBA", "--settle-seconds", "30", "--dflash-mode", "1", "--dflash-draft", "/Users/justin/Documents/mix-stq1_0/models/Qwen3.6-35B-A3B-DFlash2", "--load-timeout", "120", "--request-timeout", "90", "--baseline-env", "MLXL3_DFLASH_CONTEXT_COPY=0", "--baseline-env", "MLXL3_QWEN_PIPELINE=0", "--baseline-env", "MLXL3_MTP_LOOKUP=0", "--baseline-env", "MLXL3_APP_HOME=/Users/justin/.codex/worktrees/dflash2-stable/mix-stq1_0/build/dflash2-key-view-tps-isolated-2026-10-10/baseline-app-home", "--candidate-env", "MLXL3_DFLASH_CONTEXT_COPY=0", "--candidate-env", "MLXL3_QWEN_PIPELINE=0", "--candidate-env", "MLXL3_MTP_LOOKUP=0", "--candidate-env", "MLXL3_APP_HOME=/Users/justin/.codex/worktrees/dflash2-stable/mix-stq1_0/build/dflash2-key-view-tps-isolated-2026-10-10/candidate-app-home"], "started_unix": 1791645534.529836, "conflicts_before": [], "parity": true, "timeout": false, "interference": [], "pid": 11357, "pgid": 11357, "exit": 0, "reason": null, "finished_unix": 1791645777.9046452, "seconds": 243.37543741601985, "decision": {"status": "inspected", "validation_errors": [], "measured_runs": 24, "completed_warmups": 8, "completed_parity": true, "observed": {"document": {"A_tps": 65.20956655417854, "B_tps": 67.17914592731587, "absolute_delta_tps": 1.9695793731373357, "change_percent": 3.020384089657968, "pass_medians": {"A": [66.6103611207247, 63.80877198763236], "B": [68.39907672254907, 65.95921513208268]}, "drift_percent": {"A": -4.205935962446949, "B": -3.5670972582909855}, "within_drift": false, "threshold_pass": true}, "short": {"A_tps": 55.36001740680774, "B_tps": 58.74134825942637, "absolute_delta_tps": 3.3813308526186248, "change_percent": 6.107893405761122, "pass_medians": {"A": [56.243385788902756, 54.47664902471273], "B": [58.49492893297938, 58.98776758587336]}, "drift_percent": {"A": -3.141234723707942, "B": 0.8425322705471583}, "within_drift": false, "threshold_pass": true}}, "qualifies_for_BAAB": false, "qualified_order": false}}

- KEY-VIEW-TPS-ISOLATED campagne terminée : {"status": "closed_no_established_gain", "established_generation_gain": false, "orders": ["ABBA"], "inspection_pending": true} ; aucun modèleGPU possédé restant, contrôles identité/liens à inspecter ensuite.

- KEY-VIEW-TPS-ISOLATED clôture **non concluant pour la vitesse**, uniqueABBA complet243,375s/exit0 :code65,20957→67,17915tok/s, écartindicatif+1,96958tok/s(+3,020%) ; FR55,36002→58,74135tok/s,+3,38133(+6,108%). DérivescodeA−4,20594%/B−3,56710%,FRA−3,14123%/B+0,84253%, au-delà duseuil1% ; **aucun gainqualifié**, pasBAAB/autreretry.24réponses128tokens+8warmups256tokens complets/exacts, champsfinis/positifs/caches0,paritytrue de lacampagne complète ; vitessevariable distincte de lapariténumérique. Guard8self-checks passé, aucuncargo-kani/autreMLXL3/compilateur détecté, secteurconstant ; swap3492,94/5588,00/6900,56/5546,88Mio variable, causeexacte desvariations nonmesurée. Aucun mouvement mathématique/quantification/source exécutable ;19empreintes sources/artefacts/driver/prompt inchangées avant/après, zéroprocessuspertinent aucontrôle final, gitdiffcheckréussi. Précision :22%était le relevéexploratoire,25%prérequis duplan puis28/29/29/30%auxpasses,31%enfin.

  Essai clos/code etbundlelocalinchangés, microCPU−24,9% restequalifié seulementpourrecherchedeclé ; autrepreuveC++nonvérifiée/alignementMPPstockouverts. PasGPU27B/MTP/appinstallée/push/publication. [Rapport et commandes](../../../docs/performance/flash-dflash/dflash2-key-view-tps-isolated-2026-10-10.md), [bilan](../../../docs/measurements/dflash2-key-view-tps-isolated-2026-10-10/final.json), [inspection](../../../docs/measurements/dflash2-key-view-tps-isolated-2026-10-10/post-inspection.json). Ancien essai9octobre et conclusions8octobrepréservés ; aucun nouvelessaiactif.

- KEY-VIEW-TPS-ISOLATED audit final : {"status": "passed", "failures": [], "json_files": 20, "links": 52, "identity_checks": 19, "active_processes_after": [], "git_diff_check_exit": 0, "report_sha256": "6dbf80691d89339d9717e31d51c94f5b2328904ed79d15393a77c9be5aab4c9e"} ; [preuve](../../../docs/measurements/dflash2-key-view-tps-isolated-2026-10-10/final-audit.json). Aucun gain de génération qualifié, aucun essai encoreen cours.

### PUBLICATION-2026-10-10 — push DFlash2, revue PR32 et release 1.4.3

Demande explicite utilisateur : push, revoir/corriger/fusionnerPR32 puis publier une sous-version moteur etDesktop avec lesdernièresfeatures. Archives de preuves sansperte préparées avantpush : logs/stdout/sourceprototypes conservés byteexacts en tar.gz déterministes, décompression/SHA256 vérifiés, index par dossier ; originaux conservés localement, aucun binaire de comparaison de9Mo ni modèles/.venv inclus. Les anciensSHA desrapports restent récupérables dans reports-original ; seulsliens etnote d’archive desrapports modifiés.

Revue à entreprendre sur checkoutisoléPR32/tête0f53d2ca/base8c08c4c, préserver checkout personnel et sesmodificationsMTP/website. IntégrationDFlash ensuite avecmaincourant etPR32, revalider seulement lesparcours affectés puis suite/CI duSHA réel livré. Contrôles35B seulement, pas27BGPU ; aucunbenchmarkvitesse supplémentaire prévu etpasgainTPS qualifié annoncé. Niveau1.4.3/build25 préparé maisnonpublié àcestade. Essai **en cours**, publicationautoriséemaintenant ; métadonnées/commandes/échecs/limitations àconsigner.

- Publication, archivage : contrôle de whitespace initial en échec sur deux patches historiques (lignes de contexte avec espaces). Les deux originaux sont conservés octet pour octet dans patch-evidence.tar.gz avec index SHA-256 vérifié ; sources locales intactes, aucune preuve supprimée ni code exécutable modifié.

- Revue #32 préenregistrée : base 8c08c4c45c1f7795f476ca514e7c7d3b8cebce7b / tête 0f53d2cadc9f5a556340abdc4d86763400a3f4a4. Relecture des essais MEMORY-2026-10-10-CACHE-COMPACT, MEMORY-2026-10-09 et FIX-2026-10-10-TUNE-FEEDBACK, puis des fonctions et appelants. Répétition ciblée autorisée comme revue : tests CPU des budgets/contrôleur et oracle Swift de conseil ; vérifier overflow, profils invalides, coût draft et absence de changement automatique. Les contrôles physiques de compaction/embeddings/transitions MTP seront répétés seulement sur la source fusionnée 35B, sans chronométrage de vitesse ni GPU 27B. Aucun changement numérique proposé.

- CI DFlash2 SHA4047483 : Linux échoue sur GCC13 -Werror=mismatched-new-delete dans le compteur d’allocations du test (replacement new→malloc/delete→free). Contrat app inchangé. Correctif préenregistré : empêcher l’inlining des opérateurs remplacés pour conserver la frontière allocation/libération ; pas désactivation du lint. Rejouer le test indépendant et ASan/UBSan, nouvelle CI Linux/macOS ; aucun microbenchmark chronométré répété, les anciens timings restent attachés à leur ancienne source de harnais.

- Correctif compteur : première invocation de vérification avec option --check invalide (exit2, aucun test exécuté) conservée ; corrigée sans changer le harnais. Relance sans option : 262144 comparaisons, 256 clés et évictions128, allocations768→0 sur128hits, checks indépendants et ASan/UBSan passent. Compilation source avec goto-cc retentée, limites du frontend conservées, aucune preuve C++ annoncée.

- #32 fusionnée le 10 octobre 2026 après revue sans défaut bloquant, tête0f53d2c et 4/4 jobs SUCCESS dont52/52harnais Kani ; merge260cbf42cd4b5de0833ace8ee3f0f1ec7299a368. Contrôles revue :7tests memory_policy et240oracles Swift passent. Historiques de preuve/27B conservés, pas de nouveau GPU27B.
- Intégration UI préenregistrée : isTuningMTP couvre aussi TuneDFlash ; le nouveau contrôle de barre MTP de #32 afficherait donc un libellé MTP pendant DFlash. Réutiliser ce contrôle pour les deux boutons avec leurs lignes, erreurs et annulation propres ; exercer rendu natif idle/progress/résultat/baseline/erreur/cancel DFlash et vérifier navigation/historique sur vraie méthode StudioModel. Aucun état supplémentaire ni calcul numérique. Résolution des six conflits garde conseil/memory-saver/ScrollViewReader de main, les deux clés de calibration et drafts dynamiques.

- Première vérification source fusionnée58cd3ab : format/CPU passent, Clippy mlx/chat échoue E0061 sur nouveau caller DFlash de release_bridge_idle_state (argument memory_saver ajouté par main). Diagnostic conservé dans build/release-143-checks/clippy-mlx.log. Revue de tous les callers : raccord bool manquant ici et option omise dans MLXL3Bridge.tuneDFlash. Avant correctif de ce second cas, ajouter régression réelle StudioModel→NDJSON avec fixture dflash-memory-saver, politique ON/OFF, conservation du draft/historique ; reproduction attendue dans la suite Desktop en cours, puis réparer caller partagé et rejouer les checks affectés. Ajouter frontière physique DFlash cached=0 lorsque memory_saver=true au checker existant, aucun benchmark vitesse.

- Vérification COPY préenregistrée (révision de WEB-COPY, aucun benchmark) : les harnais LEN0..20 historiques ont dépassé leur limite locale, oracle par index symbolique dans un tableau de1024cases. Nouvelle formulation plus forte : contrôler chaque case du préfixe engagé par indices déroulables, plutôt qu’une seule case arbitraire ; conserver production réelle, prompt20/prefix7 symboliques u32 complets, accepted0..7, états ON/OFF/copied, LEN0..20, covers historiques et unwind33. Pas de nouveau assume/stub ni réduction du domaine. Essai Kani ciblé LEN7 borné puis suite CI. Réparer aussi la concurrence CI pour annuler les révisions supersédées et comparer les mêmes domaines avec2harnais en parallèle/plafond60min ; pas de preuve Metal ou génération complète.

- Régression mémoire DFlash reproduite avant fix : harnais Swiftstrict compile, exit133 sur « DFlash Tune did not receive the memory policy ». Logs negative-wire/compile.log/run.log etexit-code133 conservés ; fixture réelle et deuxTunes ON/OFF, pas modification du test après échec. Correction bridge et caller StudioModel transmettent même bool que MTP ; caller natif reçoit request.memory_saver. Checker Python étendu :20tests passent, frontières/childreap/silence/nonfinite/divergence incluses. Revalidation complète Desktop et moteur livré en cours, nouvelle mesure vitesse non lancée.

- CI56281b9 : Mac natif passe, Kani échoue avant preuve (jobs2 exige output-format=terse), Linux trouve un vrai défaut du bridge de test : signalhandler écrit dans stdout pendant un print, RuntimeError reentrant BufferedWriter. Ajouter injection déterministe de SIGUSR1 au raw.write de la fixture, reproduire erreur puis faire seulement enregistrer le flag dans le handler et émettre l’ack dans la boucle normale. Réparer option Kani sans retirer les contrôles/domaines ; états FAILED conservés, nouvelle CI prévue. Suite native locale finale a exécuté ses tests puis commande de résumé rg introuvable dans PATH restreint (exit127 final), logs des tests à inspecter sans les qualifier échoués ni les relancer inutilement.

- Annulation fixture reproduite déterministement : cancel_during_write exit1/RuntimeErrorreentrant avantfix ; handler sans I/O + ack boucle,21tests passent ensuite dont injection identique, silence/divergence/rapportsfailed/reap. Protocole realbridge inchangé. Kani CI ajoute output-formatterse exigé par version0.68, aucun domaine/safety/unwind retiré.

- Validation intégrée3ba367d : CPUchat74tests/3ignorés, moteur livrémlx-chat94/77ignorés, Python380/4sauts et Desktop complet réussis. Les77tests ignorés ne sont pas présentés comme exécutés ; huit tests physiques35B sélectionnés séparément passent (compaction bitexacte, tous patternsF16 empaquetés, cacheMetal, logits/80états du modèle, transitionsMTP D0↔D1..3, captures/commitsDFlash et copie/continuation). Rapport build/release-143-checks/physical-tests.json, huitlogs etidentités ; aucune inférence27B ni mesuretok/s. Compaction256IDs :196509696→69799936octets retenus pour69636096octets logiques ; embedding dense1017118720→packed897417216octets actifs, nombres de ce seul cas, aucune promesseRAMglobale/vitesse.
- CI3ba367d : Linux/macOS/Desktop SUCCESS ; jobKani114254388703/run38066251375 FAILED par arrêt du runner (« shutdown signal », opération annulée), pas de contre-exemple ni obligation échouée identifiée. Log complet conservé ci-kani-copy-failure.log ; localLEN7 interrompu à180s, non vérifié, enfant rejoint. **Relance préenregistrée avant modification :** une seule instanceCBMC par runner (--jobs1), même Kani0.68.0/domaines0..20/0..7/u32complets/assertions/unwind33/solveur/60min. L’origine matérielle de l’arrêt n’est pas démontrée ; ne pas affirmer OOM. Diminuer la concurrence évite le cumul mémoire connu des anciens essais. Cette répétition vérifie la même propriété COPY, aucun code d’inférence changé ni benchmark répété. États anciens/cancellations conservés ; release en cours.

- Gate artefacts1.4.3 préenregistré : scripts/build-macos-dmg.sh (moteurarchive +app +DMG), SDK26.5/deployment26.2/MLX0.32.2, HEAD commité propre pour les fichiers suivis, manifests Git etSHA256 àrelever. Répétition d’intégration de COPY/KEY-VIEW/MEMORY, raison : sources fusionnées +nouveau bundle livré. Après compilation locale terminée, un35B àla fois : checker DFlash complet (Tune/cancel/cache/budgets/memory_saver/foreign27B seulement rejetmetadata), checkerMTP etsmoke2tours. Aucun nouveau benchmarktps, comparaisons exactes aux oracles existants seulement. Desktopcheck avec véritable archive pour installationupdater jetable, DMGmount/signaturearm64/plist/manifests/fonts ethashes ; vérifierCI duSHA livré avantfusion/publish. Ne pas remplacerapp installée. Releasecorps reprenddocs structurées/thanks, ajouteSHA/tailles/SHA256 réels ; moteur --latest=false, Desktoplatest. État artefacts **en cours/non construits**, vitesse **non mesurée**. Preuves intégration54fichiers archivées sansperteetindexSHA vérifié dans docs/measurements/release-1.4.3.

- Packagingef8cc2b réussi exit0 : app1.4.3/build25, moteur1.4.3 etDMG créés dansdist, manifestsourceduHEADsansmodificationssuivies. Vérification archiveupdater réelle en cours. Premier audit métadonnées échoue avantcontrôle (hashlib.file_digest absent dePython système), diagnostic artifact-audit-first-failure.json ; utiliserPython3.12 configuré, aucune validationpartielle déclarée complète, artefacts inchangés.

- Artefacts audités avecPython3.12 : sourceef8cc2b92e9be12dd41f97bf8cc250d0ec43f3f7, build-info tracked_changes=false/runtime-info release/mlx-chat/version1.4.3/arm64. Toushashes runtime/TAR/manifests identiques, signaturesdeepstrict etarm64 passent, fontsprésentes. DMGverify/mountreadonly/14fichiers app bitexacts/runtime relocalisé/detach0 passent. Assets : [{"name": "MLXL3-Desktop-v1.4.3-b25-Apple-Silicon.dmg", "size": 73356632, "sha256": "85e5b067c3640a4fe8fb4660e09577181a9f21dcc38d6ada49096b8a669549bb"}, {"name": "MLXL3-Engine-v1.4.3-arm64.tar.gz", "size": 66910324, "sha256": "22e6728247a212dadb1ed3d5a9f335ee2bf858455271d08b72e92db9738f2d91"}, {"name": "MLXL3-Engine-v1.4.3-arm64.json", "size": 13587, "sha256": "6f0ee44c82bd925f69603d3ef9a453126210dd962fedead0865d2773d0f73593"}]. DiagnosticPython3.9 précédent conservé. Updater/bridge/signédéfinitif encore en cours, aucunepublication/appinstallée remplacée ni nouveauTPS.

- Archiveupdater réelle +Desktop complet réussis exit0 : installation, relocalisation, runtime-info etfallback signés1.4.3 ; mêmes suites de lifecycle/oneclickDFlash/Tune/mémoire/cancel/streaming etoracles114/240/64 passent. AllocationdiagnosticMetal64MiB également exécutée danscheck-desktop, sansmodèle ni mesurevitesse. Compilation locale terminée ; lancement maintenant checker signedDFlashCOPY0/fullTune etCOPY1/noTune, MTP/fullTune, smoke2tours, séquentiels etbornés avecprocessusreaped. Sourceartefactef8/sha dansartifact-manifest.json, GPU27Bexclu.

- Audit ancienneversion : premier garde de cardinalité erroné (>29 avantposition38) échoue avantcomparaison, deuxensemblesIDs égaux29 ; reportfailed/paritynull conservé cross-version-signed-first-failure.json. Reprendre le protocole entier documenté :33completions anciennes, décalage+2 aprèsrequest40 pour lesdeux nouveauxcontrôlesmémoire ; aucun anciencas exclu ni filtrevide accepté. Contrôle dequalité, pas de chronométrage.

- Suite signée finale complete/paritytrue : DFlashCOPY0/default47checks, COPY1/43checks, MTP/fullTune etsmoke2tours passent ; quatreprocessusreaped, un35B àla fois, aucun27B niTPS. Oracle ancienneversion corrigé vérifie33/33completions avecmappingexplicite+2, toushash/cache_context/nombresnonvides égaux ; diagnosticdugardefaux conservé. #33 fusionnée657a337c363cbcdd97385285d3a4d963b3dd4d60 à16:31:09UTC, têteef8 exacte. **Instruction utilisateur nouvelle : publier sansattendreCI.** Publicationmaintenant sursourceef8 etartefacts audités, snapshotCI etlimites joints ; jobsen cours ne serontpas déclarés verts.

- Release moteur publiée : https://github.com/0xZKnw/mlxl3/releases/tag/engine-v1.4.3, tagengine-v1.4.3/sourceef8/--latest=false, archive+manifest+validation attachés ; Desktop v1.4.3 enupload. Métadonnées distantes conservées engine-remote-release.json, vérification finale tailles/digests/latest/tag en cours. CI nonattendue sur instruction explicite utilisateur.

- **PUBLICATION-2026-10-10 clôturée : publié/artefacts validés**, Desktop https://github.com/0xZKnw/mlxl3/releases/tag/v1.4.3 (latest/build25), moteur engine-v1.4.3 (latest=false). API distante : tous5assets (validationjointeauxdeuxreleases) tailles/SHA256 identiquesauxlocaux, tagseff8 exacts, endpointlatest sélectionneDMG1.4.3. publication-final.json conserveidentités. Tests logiciels94Rust/77ignorés,380Python/4sauts, Desktopcomplet+archive,8GPU35B et47/43DFlash/MTP/smoke/33anciennescompletions exacts. CI nonattendue surinstructionutilisateur ; KaniCOPY nonvérifié àpublication (locale180stimeout, jobGitHubencours), aucunCIvertglobal annoncé. AnomalieQ4héritée etlimitesformellesconservées, aucun27BGPU/TPSnouveau, appinstalléepersonnelle intacte. Journauxetpreuves depublicationàarchiver/pushdocumentaire ; tousessaislocaux lancésclos, aucunmodèle ni prouveurlocalrestant.

- 20 prototype GEMV écrit ; premier contrôle clippy : **failed**, commandes/logs `opt-20-hc-gemv/build-initial.json`. Aucun débit20 exécuté.

- 20 premier Clippy refuse le placement du module de test avant des items de production ; aucun test/kernel exécuté. Module déplacé en fin de fichier sans changer le calcul, relance des mêmes contrôles sous noms distincts ; échec conservé.

- 20 mixed_gemv_matches_mlx_cpu_and_fallbacks: **passed** ; `opt-20-hc-gemv/primitives.json` et log nommé. Aucun débit20 lancé.

- 20 mixed_gemv_matches_every_flash_hc_weight: **passed** ; `opt-20-hc-gemv/primitives.json` et log nommé. Aucun débit20 lancé.

- 20 mutation effective de la réduction inter-SIMDgroup archivée ; résultats `opt-20-hc-gemv/mutation.json`, source originale restaurée et reconstruite. Qualifier les résultats avant vitesse.

- 20 vérifications build/proveurs exécutées, commandes et résultats `opt-20-hc-gemv/checks.json`, sources/binaires immuables `identity.json`. Mutant réduction détecté, restauration testSHA19a12f37 exacte ; tous les298poids/1056392valeurs et21128valeurs synthétiques passent. Diagnostics formels à inspecter avant conclusion ; aucun débit20.

- 20 qualité qwen : **passed**, 35.14s ; `opt-20-hc-gemv/quality.json` et log. Débit modèle20 non mesuré.

- 20 qualité held : **passed**, 4.42s ; `opt-20-hc-gemv/quality.json` et log. Débit modèle20 non mesuré.

- 20 qualité ssd : **passed**, 1.47s ; `opt-20-hc-gemv/quality.json` et log. Débit modèle20 non mesuré.

- 20 inspection formelle : Kani réel (2i8 symboliques sans assume, vrais tableaux/FFI) échoue avant obligations par ICEintrinsics.rs243 ; CBMC6.11 ne reconnaît pas MSL. **GPU non prouvé**, pas de contre-exemple. Fmt/Clippy/build,87testsCPU/2ignorés et107release/98ignorés passent ; oracles physiques11Qwen+1held+3SSD passés. `opt-20-hc-gemv/proof-inspection.json`.

- 20 qualité bridge : **passed**, 183.63s ; `opt-20-hc-gemv/quality.json` et log. Débit modèle20 non mesuré.

- 20 qualité micro : **passed**, 1.31s ; `opt-20-hc-gemv/quality.json` et log. Débit modèle20 non mesuré.

- 20 qualification physique et bridge complète : 11Qwen+1held+3SSD, bridge1/2/3/17/5refus/2annulations-reprises exacts (183,63s), micro15paires terminé. Sommaire micro `micro-summary.json`, séparé du débit réel. Sources immuables moteur7a9a2120/tests19a12f37 ; lancer maintenant le protocole20 MAIN/HOLD OFF puisMTP sans changer budgets/critères.

- 20 lancement macro : Python système3.9 refuse les unions de types du pilote ; une seconde orchestration JS est refusée au parsing avant action. **0 modèle/0 bras lancé** ; erreurs conservées dans `launcher-errors.json`. Relance du même protocole avec le Python3.12 existant.

- 20 1-MAIN-baseline-H : **validated**, débit7.015828651117032tok/s, pic9324731904octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 1-MAIN-baseline-C : **validated**, débit9.966174395961536tok/s, pic9275940328octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 1-HOLD-baseline-H : **validated**, débit7.200775283197844tok/s, pic9319783888octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 1-HOLD-baseline-C : **validated**, débit10.09409317100349tok/s, pic9264602552octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 1-MAIN-mtp-H : **validated**, débit7.391754682445598tok/s, pic10151780464octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 1-MAIN-mtp-C : **validated**, débit10.584843844328207tok/s, pic10045808680octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 1-HOLD-mtp-H : **validated**, débit7.2225268201259345tok/s, pic10147487784octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 1-HOLD-mtp-C : **validated**, débit9.636326749255723tok/s, pic10045530176octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 2-HOLD-baseline-C : **validated**, débit9.772973628697159tok/s, pic9275481552octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 2-HOLD-baseline-H : **validated**, débit7.218819634388506tok/s, pic9323388416octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 2-MAIN-baseline-C : **validated**, débit9.919098728647075tok/s, pic9274416544octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 2-MAIN-baseline-H : **validated**, débit7.238179639756088tok/s, pic9322290664octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 2-HOLD-mtp-C : **validated**, débit10.138432110524702tok/s, pic10199127416octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 2-HOLD-mtp-H : **validated**, débit7.18680506040576tok/s, pic10151370888octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 2-MAIN-mtp-C : **validated**, débit10.33907255113887tok/s, pic10041892880octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 2-MAIN-mtp-H : **validated**, débit7.330455935451265tok/s, pic10146259104octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 3-MAIN-baseline-H : **validated**, débit7.050576856358387tok/s, pic9316736488octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 3-MAIN-baseline-C : **validated**, débit9.956837636715278tok/s, pic9276218808octets, swapouts+0octets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- 20 arrêt anticipé : les étendues de gains dépassent déjà3points après deux tours, le dernier ne peut plus qualifier20. Deux gardes de l’orchestration d’arrêt refusent avant signal (bras terminé/pid non encore persisté) ; processus réel identifié par sa commande unique, SIGINT au superviseur puis nettoyage des enfants. Preuve speed/early-stop.json ; conserver tous bras, critères/sources inchangés, gain non publié.

- 20 3-HOLD-baseline-H : **interrupted**, débitnon mesurétok/s, picnon mesuréoctets, swapouts+non mesuréoctets ; opt-20-hc-gemv/speed/execution.json et rapport du bras.

- **20 campagne réelle terminée : interrupted**, 18/24bras ; KeyboardInterrupt(). Résultat opt-20-hc-gemv/speed/result.json, tous échecs et bras non lancés conservés. Décision d’intégration après inspection.

- 21 profil exécuté : **validated_diagnostic**, 125.53s, détails opt-21-profile/execution.json et run.log. Contrôles/compteurs à inspecter ; aucun gain débit déduit.

- 21 diagnostic clos/validé :64logits complets et tous états exacts, MTP tokens/états exacts ; MAIN/HOLD natif101,21/101,63ms/pas, verify83,69/86,05ms par token émis du préfixe32 (16/16acceptations). Ce sont des diagnostics instrumentés, pas les débits release ; swapouts système+0octets, RAMprocessus non mesurée. Source prototype20 identique avant/après ; opt-21-profile/summary.json. Aucun essai21 en cours.

- 20B lanceur prêt : callback réel de parité128 vérifié sur8cas (succès, hash/texte/préfixe divergents, vide, compte tronqué, NaN), données jetables ;31régressions du pilote existant passent. Scripts exacts en confirmation-driver.txt/supervisor.txt, controles en confirmation-driver-check.json/benchmark-regressions.json. Source moteur inchangée7a9a2120 ; début de la matrice préenregistrée16bras.

- 20B 1-MAIN-baseline-H : **validated**, débit7.237872452288652tok/s, pic9341574656octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-128/execution.json et rapport du bras.

- 20B 1-MAIN-baseline-C : **validated**, débit9.85152602920279tok/s, pic9292012960octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-128/execution.json et rapport du bras.

- 20B 1-HOLD-baseline-H : **validated**, débit7.215425192928167tok/s, pic9341378000octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-128/execution.json et rapport du bras.

- 22 patch isolé préparé (kernelROWS1/2, HC groupé, attention/PLE séquentielles avec snapshot du premier token, tests pair/strides/refus et harnais réel3i8). Fichiers et empreintes sous build/flash-opt-22-stage/status.json ; aucune compilation/exécution22. Les3sources20 mesurées restent byteexactes à leur manifeste.

- 20B 1-HOLD-baseline-C : **validated**, débit7.777425811835609tok/s, pic9290718672octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-128/execution.json et rapport du bras.

- Rapport21 : [profil après HC](../../../docs/performance/flash-dflash/flash-profile-after-hc-2026-10-12.md), tous processus joints ; aucun débit release inféré du diagnostic.

- 20B 1-MAIN-mtp-H : **validated**, débit6.3287830055935546tok/s, pic10185695368octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-128/execution.json et rapport du bras.

- 20/21/20B correction des conditions : **tous les relevés de ces trois essais sont sur batterie**, contrairement au secteur repris par erreur du protocole historique ; sources/bruts inchangés et hypothèse secteur corrigée.20 reste non concluant.20B présente une dérive importante surHOLD C (4,0185/7,7774/7,7956tok/s), arrêt borné et résultats conservés dans confirmation-128/early-stop.json. Utilisateur répond « Je le rebranche sur secteur » ; une confirmation distincte20C pourra qualifier le même code avec cette condition nouvelle vérifiée, pas une relance silencieuse pour bruit.

- 20B 1-MAIN-mtp-C : **interrupted**, débitnon mesurétok/s, picnon mesuréoctets, swapouts+non mesuréoctets ; opt-20-hc-gemv/confirmation-128/execution.json et rapport du bras.

- **20B confirmation128 terminée : interrupted**, 5/16bras ; KeyboardInterrupt(). Résultat opt-20-hc-gemv/confirmation-128/result.json, tous échecs et bras non lancés conservés. Décision d’intégration après inspection.

- 20C avant lancement :5cas de garde secteur passent, callback128 inchangé8cas et31régressions déjà contrôlés ; sources20 byteexactes. Tentative CrossHair du runtimePython3.12 : module absent, garde non vérifiée symboliquement ; confirmation-ac-guard-check.json. Pas de preuve GPU nouvelle.

- 22 revue du patch hors checkout : corrigé le reshape gate [rows,HC] oublié, avant toute compilation/exécution. Stage/status.json et candidate.patch actualisés, source20 mesurée inchangée.

- 20C 1-MAIN-baseline-H : **validated**, débit7.055779642021145tok/s, pic9342230040octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- 20C 1-MAIN-baseline-C : **validated**, débit9.762569379892993tok/s, pic9297649080octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- 20C 1-HOLD-baseline-H : **validated**, débit7.026766292097188tok/s, pic9345244672octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- 20C 1-HOLD-baseline-C : **validated**, débit9.6290012172536tok/s, pic9286213048octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- 22 portée relue statiquement pendant20C : constructeur Dense impose FP16/formes, FFI Metal impose row-contiguous ; EXL3 Flash conserve son accumulation T1 par ligne. Sauvegarde PLE du premier token distincte du snapshot attention. Ces constats ne remplacent aucun test22 ; stage toujours non exécuté.

- 20C 1-MAIN-mtp-H : **validated**, débit6.959564410179518tok/s, pic10352579936octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- 20C 1-MAIN-mtp-C : **validated**, débit10.029754510603212tok/s, pic10089977208octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- 20C 1-HOLD-mtp-H : **validated**, débit6.3496455443717394tok/s, pic10181468296octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- 20C 1-HOLD-mtp-C : **validated**, débit9.208086829232746tok/s, pic10096137544octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- 20C 2-HOLD-baseline-C : **validated**, débit9.63798416096309tok/s, pic9291128272octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- 20C 2-HOLD-baseline-H : **validated**, débit7.090943582355057tok/s, pic9342049768octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- 20C 2-MAIN-baseline-C : **validated**, débit9.93392547868469tok/s, pic9291701688octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- 20C 2-MAIN-baseline-H : **validated**, débit7.173047989484312tok/s, pic9342148072octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- 22 protocole de vitesse fixé avant toute exécution22, conditionnel à20C validé/poussé : micro du futur binaire22 T1×2 contre T2, cinq paires alternées×32évaluations après8chauffes, distinct de la comparaison moteur. Puis comparaison moteur20 immuable7a9a2120 contre22 identifié, même128tokens/127décodés, chauffe1+3mesures par processus, médiane3, MAIN/HOLD×OFF/MTP, deux tours H-C/C-H (16bras). Le chemin OFF demeure un contrôle : chaque paire≥−2% et étendue≤3points ; MTP doit gagner≥1% à chaque paire, étendue≤3points par prompt. Finir le premier tour puis arrêter si une cellule échoue ; aucune confirmation supplémentaire pour bruit. Toutes réponses128 et préfixes64 exacts, conditions/cache/lecteurs inchangés ; picC≤H+256Mio, swapouts≤256Mio/bras, AC avant/après, ratio max/min intra-bras≤1,25, borne360s et nettoyage. Un seul modèle sans compilation/proveur pendant la vitesse. Si gain absent/non concluant, archiver et retirer22 pour conserver20 validé. Aucun timing22 exécuté à ce stade.

- 20C 2-HOLD-mtp-C : **validated**, débit9.307744048545088tok/s, pic10355266912octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- 20C 2-HOLD-mtp-H : **validated**, débit6.4972571662604235tok/s, pic10180993112octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- 20C 2-MAIN-mtp-C : **validated**, débit10.197760778498665tok/s, pic10091205912octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- 20C 2-MAIN-mtp-H : **validated**, débit7.077867714458807tok/s, pic10189152296octets, swapouts+0octets ; opt-20-hc-gemv/confirmation-ac/execution.json et rapport du bras.

- **20C confirmation128 terminée : validated**, 16/16bras ; all preregistered criteria passed. Résultat opt-20-hc-gemv/confirmation-ac/result.json, tous échecs et bras non lancés conservés. Décision d’intégration après inspection.

- **20C inspection finale validée** :16bras/64réponses exactes, huit paires gains OFF+35,92à38,49% etMTP+43,26à45,02%, étendues0,035à1,761point. PicC OFF8,659Gio/MTP9,644Gio, plus grand surplus166,2Mio≤256, tous swapouts+0octet, AC avant/après, tous enfants joints. CompteursMTP identiques ; sources/binaires SHA inchangés. confirmation-ac/assessment.json et rapportHC mis à jour. Kernel20 retenu, commit/pushPR34 suivant ; application non installée.20 court/20B restent non concluants/interrompus ;21 diagnostic clos,22 encore préparé/non exécuté.

- 2026-10-13 reprise20 : tentative de commit précédente arrêtée par diff-check sur trois marqueurs de contexte blancs du patch archivé, aucun commit/push effectué. Préserver le patch byteexact ; attribut whitespace déjà utilisé pour les archives étendu aux patches Flash uniquement, contrôles du code conservés (commit-unblock.json). Utilisateur autorise désormais les prochains benchmarks **sur batterie avec nouvelle baseline** ; aucun mélange avec20C secteur. Aucun ancien processus modèle actif.

- **22 démarrage2026-10-13, avant prototype/mesure** :20 validé et poussé23292112 dansPR34 ; mêmes sources20/binaire7a9a2120. Appliquer maintenant le patch préparé hors checkout. L'utilisateur demande explicitement « Continue sur batterie avec une nouvelle baseline » : remplacer la condition secteur du protocole22 par Battery Power vérifié avant/après chaque bras. Refaire tous les témoins20 sur batterie, aucun chiffre20C secteur utilisé comme témoin.128tokens/3mesures/16bras, seuilsOFF−2%/MTP+1%, stabilité3points, mémoire256Mio/swap256Mio et arrêt sur dérive1,25 restent inchangés. Qualité avant tout timing ; pas de compilation/proveur concurrent avec modèle. Sources préparées/portée déjà relues, skillformal-proof et référencesRust/C/Python chargés.

- 22 fmt : **passed**, commandes/résultats dans opt-22-hc-pair/build-initial.json et fmt.log. Aucun timing modèle22 lancé.

- 22 clippy : **passed**, commandes/résultats dans opt-22-hc-pair/build-initial.json et clippy.log. Aucun timing modèle22 lancé.

- 22 compile-tests : **passed**, commandes/résultats dans opt-22-hc-pair/build-initial.json et compile-tests.log. Aucun timing modèle22 lancé.

- 22 qualité primitives : **passed**, 3tests, opt-22-hc-pair/primitives.json et log. Aucun débit22 mesuré.

- 22 qualité hc-pair : **passed**, 1tests, opt-22-hc-pair/primitives.json et log. Aucun débit22 mesuré.

- 22 mutation réelle alias ligne2→ligne1 : détectée ; shader restauré byteexact. opt-22-hc-pair/mutation.json ; rebuild et recontrôle requis avant vitesse.

- 22 mutation clôturée : test pair restauré réussi, binairetests revenu au SHA963f01b2 exact. Aucun timing sur mutant.

- 22 fmt-check : **passed**, opt-22-hc-pair/checks.json et fmt-check.log ; diagnostics preuve à inspecter, aucun débit réel22 mesuré.

- 22 cpu : **passed**, opt-22-hc-pair/checks.json et cpu.log ; diagnostics preuve à inspecter, aucun débit réel22 mesuré.

- 22 release-suite : **passed**, opt-22-hc-pair/checks.json et release-suite.log ; diagnostics preuve à inspecter, aucun débit réel22 mesuré.

- 22 build : **passed**, opt-22-hc-pair/checks.json et build.log ; diagnostics preuve à inspecter, aucun débit réel22 mesuré.

- 22 kani-actual : **failed**, opt-22-hc-pair/checks.json et kani-actual.log ; diagnostics preuve à inspecter, aucun débit réel22 mesuré.

- 22 cbmc-metal : **failed**, opt-22-hc-pair/checks.json et cbmc-metal.log ; diagnostics preuve à inspecter, aucun débit réel22 mesuré.

- 22 qualité qwen : **passed**, exit0, 38.28s ; opt-22-hc-pair/quality.json et qwen.log. Le micro est distinct du débit réel, aucun gain moteur22 revendiqué.

- 22 qualité held : **passed**, exit0, 4.66s ; opt-22-hc-pair/quality.json et held.log. Le micro est distinct du débit réel, aucun gain moteur22 revendiqué.

- 22 qualité ssd : **passed**, exit0, 1.55s ; opt-22-hc-pair/quality.json et ssd.log. Le micro est distinct du débit réel, aucun gain moteur22 revendiqué.

- 22 qualité bridge : **passed**, exit0, 189.92s ; opt-22-hc-pair/quality.json et bridge.log. Le micro est distinct du débit réel, aucun gain moteur22 revendiqué.

- 22 qualité micro : **passed**, exit0, 1.27s ; opt-22-hc-pair/quality.json et micro.log. Le micro est distinct du débit réel, aucun gain moteur22 revendiqué.

- 22 qualité inspectée : 12Qwen+1held+3SSD passent, bridge complet budgets1/2/3/17 et annulations/reprises. Micro T1×2/T2 : [{"shape": [10240, 320], "T1_twice_median_ms": 0.31258725, "T2_median_ms": 0.27128515625, "time_reduction_percent": 13.21298093572274, "pairs": 5}, {"shape": [320, 10240], "T1_twice_median_ms": 0.41995053125, "T2_median_ms": 0.32258203125, "time_reduction_percent": 23.185707066539152, "pairs": 5}, {"shape": [10240, 4], "T1_twice_median_ms": 0.29618228125, "T2_median_ms": 0.26165887499999996, "time_reduction_percent": 11.656134899190585, "pairs": 5}]. Valeurs micro uniquement, aucun gain moteur établi. Attention : suite physique Qwen (plusieurs modèles dans certains oracles) a produit1 168 244 736octets de swap système ; held/SSD/bridge/micro+0. Le bridge réel ne reproduit pas cette poussée ; RAM/swap moteur22 restent à mesurer. Garde batterie/seuils :13cas passent ; tentative CrossHair module absent, non vérifiée symboliquement. Voir quality-inspection.json, speed-guards.json, crosshair-guards.json.

- 22 1-MAIN-baseline-H : **validated**, débit9.79418648144973tok/s, pic9292062160octets, swapouts+0octets ; opt-22-hc-pair/speed/execution.json et rapport du bras.

- 22 rapport de qualification créé : [HC pair sur batterie](../../../docs/performance/flash-dflash/flash-hc-pair-2026-10-13.md). Vitesse en cours, intégration non décidée. Correction de formulation : le surcroît de swap de la suite Qwen n’est pas attribuable à une génération isolée ; causalité précise non profilée.

- 22 1-MAIN-baseline-C : **validated**, débit9.92523371614854tok/s, pic9289948624octets, swapouts+0octets ; opt-22-hc-pair/speed/execution.json et rapport du bras.
