# MTP · issue 160 — 2026-11-08

[Journal du mois](../2026-11.md) · [Recherches](../README.md)

## MTP-M1-20261108 — préenregistrement

Base `28cf4c210490f9a028e9bdda5b1e067e1cdbca13`, issue #160 M1 / #152 G03.
Hypothèse : après le premier forward cible D1, un rejet rend inutile le second
forward sur la proposition. Garder le préfixe après l'ancre, le cache draft et
les compteurs inchangés ; conserver rollback externe sur erreur et bonus pending.
Changement prévu : acceptation D1 paresseuse, contrôleur CPU utilisé en production,
tests déterministes rejet/acceptation/erreur et harnais Kani symbolique.
Protocole : format/Clippy/tests CPU/Kani, puis contrôle physique Flash MTP vs AR
incluant rejet et continuation avant tout benchmark. Matériel cloud Linux sans
Metal/checkpoint ; vitesse NON MESURÉE. Skill formal-proof absent du catalogue et
des chemins disponibles, référence Rust indisponible ; limites à consigner.
État : EN COURS code local, aucun push/merge/app installée.

MTP-M1 CLOS — code local préparé, vérification BLOQUÉE. Diff limité à
`FlashMtpSession::advance` et au contrôleur CPU paresseux `greedy_accept_one`.
Le premier forward et le draft sont identiques ; sur rejet le target reste au
préfixe après ancre sans second forward ni restore cutoff. Sur acceptation,
second forward, catch-up et pending restent identiques. Rollback externe sur
erreur et budget largeur zéro conservés. Test CPU ajouté : 64 couples IDs,
équivalence à greedy_accept et zéro appel du successeur sur rejet, erreur propagée
seulement sur acceptation. Harnais Kani sans hypothèse sur IDs symboliques u32.
`cargo fmt --check`, `cargo test --no-default-features --lib greedy_one`,
`cargo kani --lib --no-default-features --harness greedy_one_successor_is_evaluated_iff_accepted`
tentés : tous BLOQUÉS (`cargo: command not found`). Skill formal-proof/Rust
introuvable. `git diff --check` PASS, ce n'est pas une validation Rust/Metal.
Test physique existant `gpu::mtp::speculative_commits_match_stock_sequence_and_ordinary_state`
NON EXÉCUTÉ (GPU Apple, checkpoint et oracle indisponibles) ; il exige acceptation
et rejet non vides, budgets, pending, continuation et rollback. EOS réel/bridge,
Clippy/build et suite complète NON EXÉCUTÉS. Aucun gain mesuré, aucun test annoncé
passé, aucun push/PR/merge/release/app installée. Aucun essai encore en cours.

MTP-M1 publication autorisée EFFECTIVE : draft PR161, head initial56eba9c, blobs
vérifiés identiques au local. CI Rust Linux premier passage FAILED sur rustfmt
(harnais : if/else compact demandé). Correction strictement de format appliquée,
aucun comportement changé ; contrôle suivant en CI. Les preuves physiques et
mesures restent NON EXÉCUTÉES. Pas de merge ni activation/app installée.

MTP-M1 fixture — après revue, correction test-only : l'ancien EOF sur proposition
pouvait disparaître sur rejet D1 (comportement voulu). Ancre1 dans le fichier
contenant seulement ligne0 garantit désormais l'erreur indépendamment du draft.
Le test CPU paresseux couvre séparément erreur successeur accepté et absence
d'appel sur rejet. Cette fixture physique ne simule pas une erreur après mutation
cible ; contrôle physique complet NON EXÉCUTÉ. CI6578fee : fmt/Clippy/testsCPU PASS,
autres jobs en cours ; pas de gain mesuré. Relance CI sur correction fixture.

## MTP-M2-20261108 — préenregistrement

Base PR161 `5da869888ac58bd1548054c38ddb2ac14fce0b7d`, issue160 M2.
Hypothèse : le rattrapage MTP nécessite K/V et index QSA retenus, pas Q principal,
attention, gate ni projection de sortie. Conserver mêmes projections K/V,
normalisation/rope, index tail/blocks et publication transactionnelle ; index Q
ne sera calculé que si nécessaire à la voie de référence, sans scores pendant catch-up.
Avant modifications : AGENTS/opti et QSA AR36 relus ; skill formal-proof et référence
Rust non disponibles au catalogue ni chemins locaux. Aucune nouvelle dépendance.
Protocole : comparaison physique state words et prochain forward contre ancien
forward à sortie jetée, f16/f32, offsets 0/3/31/32/1023/2050/2051, index/non-index,
fork/growth, erreurs avant/après encodage ; fmt/Clippy/tests et tentative Kani.
Pas de mesure de vitesse avant correction. Cloud sans Rust/Metal/checkpoint connu,
contrôles physiques à exécuter explicitement sur Mac. Statut EN COURS, non publié.

## MTP-ISSUE160-20261108 — préenregistrement intégration PR161

Demande explicite : intégrer les travaux de l'issue160 dans la PR161, sans merge.
Base isolée5da869888ac58bd1548054c38ddb2ac14fce0b7d ; modifications des autres
checkouts préservées. Historique M1/#152/AR43 et issue160 enrichie relus. Prévoir
lots indépendants : M2 catch-up K/V-only, M3 sélecteur normalisé GPU, M4 staging
transactionnel layer-major borné, M0/M5/M6 contrats mémoire/cohortes/politique,
M1 prompt dernière tête. Garder les expériences non qualifiées hors défauts.
Protocole avant modification : lecture callers/ownership, tests CPU déterministes
et harnais Kani sur fonctions réelles, compilation Metal/macOS si outil disponible,
fixtures physiques ignorées explicitement sans checkpoint ; validation numérique
physique avant benchmark ou activation. Matériel cloud sans cargo/Metal ; Mac
connecté à inspecter sans lancer benchmark. Skill formal-proof indisponible dans
catalogue cloud, recherche sur Mac en cours. Aucun tok/s mesuré ni gain promis.
État EN COURS, aucune publication supplémentaire ni app installée modifiée.

## MTP-POLICY-20261108 — préenregistrement

Base PR161 5da8698, issue160 M0/M5/M6. Construire des politiques CPU bornées
pour admission prospective (octets disjoints et pic retenu), cohortes d'experts
préservant l'ordre de contributions par ligne, profondeur choisie avant draft
à partir des cycles mesurés et lookup de suffixe borné au contexte de requête.
Aucune suppression de la garde AR-only, aucune allocation GPU/admission de runtime
promise par ces helpers. Intégration runtime à vérifier séparément par le parent.
Protocole : tests déterministes/exhaustifs bornés, arithmétique checked, Kani réel,
fmt/Clippy/tests ; aucun benchmark/Metal. Rechercher formal-proof-skill/Rust avant
édition. Pas de gain tok/s mesuré, statut EN COURS.
### MTP-ISSUE160-SHARED-QMV — planned, physical validation pending
- Read canonical native Flash reduction and historical MB2 findings (63V/120/19232); prior component parity does not establish native model speed. Add opt-in canonical MB2 NT1/NT2 for two to four target rows; B4 uses two MB2 groups. MB4 NT2 would exceed 32 KiB reference scratch, so do not instantiate it.
- Preserve SG4, input-tile order, row-then-group reduction, split order and FP16 boundaries. Exclude MTP hidden's distinct reduction, generic and routed-record paths. Default unchanged. Multirow projection dispatch does not alone turn the layer-major scalar verifier into a batched verifier.
- Planned checks: production dispatch selection CPU tests and Kani harness, native Metal component parity required before enablement. Cloud lacks Rust/Metal; no speed or parity claim until actually run.

### MTP-M2-20261108 — candidat KV-only, non qualifié physiquement

- Implémentation : `FlashQsaLayer::extend` utilise un append K/V dédié sous `MLXL3_NATIVE_MTP_KV_ONLY=1`, désactivé par défaut. Le chemin conserve les projections K/V, RMS/RoPE canoniques, les clés/tails/blocs de l’index et la publication après réussite de commande. Il omet projection Q principale, attention, gate, sortie et scores de sélection de l’index. La projection qk de l’index reste volontairement canonique hors optimisation key-only existante.
- Deux tests physiques ignorés ajoutés : égalité exacte de l’état retenu et de la requête suivante contre le chemin canonique, entrées F16/F32, frontières de pooling/croissance/sélection sparse, fork après restauration, erreurs avant publication et capacité épuisée ; second test via `FlashQsaLayer::extend` et continuation de couche réelle. Ce sont des comparaisons de non-régression contre le chemin canonique, pas une preuve indépendante des shaders.
- Validation cloud : `git diff --check` passe. Tentatives `cargo fmt --check`, tests Rust et Kani bloquées : `cargo: command not found`. Rustfmt, compilation, contrôles physiques sur checkpoint et contrôle négatif sont à exécuter sur le Mac avant qualification. Aucun résultat Metal, débit ou preuve Kani nouvelle n’est revendiqué. Les politiques CPU de croissance/fork existantes sont réutilisées sans modification.
- Shared-QMV implementation/checkpoint: strict opt-in M5 `MLXL3_NATIVE_FLASH_VERIFY_QMV=1`, canonical MB2 NT1/NT2 PSOs and production selector tests/Kani plus ignored physical B2/B3/B4 fixture parity test added. `git diff --check` passed; Rust/Metal execution remains pending in cloud (tools unavailable). Verifier currently calls scalar layer forwards: this batched-projection capability is not yet a weight-reusing model verifier. No speed or physical parity claim, default stays off.
## MTP-M4-20261108 — préenregistrement

Base PR161 `5da869888ac58bd1548054c38ddb2ac14fce0b7d`, issue160 M4/R1/R3/R4.
Relus AGENTS/opti M1 et AR43, contrats QwenVerification et snapshots Flash.
Hypothèse distincte des anciens verify_pair : staging layer-major natif 1..4
lignes avec snapshots par préfixe, restauration de l'état engagé avant retour,
commit consommant et Drop sans publication. Première version conserve kernels
scalaires exacts : aucun partage EXL3/débit/économie SSD annoncé.
Protocole avant code : réutiliser gardes CPU/Kani native_block_end et
native_retained_prefix ; tests physiques ignorés explicitement logits/états
vs forwards scalaires, tous keep, Drop, erreurs et continuation. lookahead SSD
et budget mémoire spéculatif non qualifiés refusés. Pas de benchmark sans parité.
Skill formal-proof/Rust introuvable dans catalogue et chemins disponibles ;
Rust/Metal/checkpoint indisponibles dans cloud. Vérification physique à exécuter.

Implémentation : `FlashVerification` emprunte exclusivement la cible, logits et
hidden par préfixe, commit consommant keep0..B ; restauration initiale avant
retour même en erreur. stage_block/cancellable 1..4, couches extérieures et lignes
intérieures, kernels scalaires canoniques, écritures différées inter-couches
complétées avant changement de ligne. Cancellation avant chaque ligne/head.
Tests physiques ajoutés : `layer_major_verification_matches_scalar_prefixes_and_continuations`
(toutes largeurs et tous keep, alignements QSA1..4, logits complets, hidden,
GDN et K/V/index/tail QSA byte exacts, quatre continuations tracées),
`dropped_invalid_failed_and_cancelled_blocks_preserve_target` (Drop, commit
invalide, IDs/taille invalides, cancellation et erreur après couche3). Non exécutés.
`git diff --check` passe. `cargo fmt --check` et `cargo kani --help` impossibles
ici : cargo absent. Worker Mac a ensuite trouvé et lu le skill formal-proof/Rust.
Gardes CPU/Kani existantes réutilisées, pas de preuve Metal annoncée. Pas de
benchmark, partage EXL3/SSD ni qualification mémoire spéculative ajoutés par ce
staging. Matrice physique exhaustive longue ; rollback peut être lancé d'abord.

## MTP-POLICY-20261108 — préenregistrement

Base PR161 5da8698, issue160 M0/M5/M6. Construire des politiques CPU bornées
pour admission prospective (octets disjoints et pic retenu), cohortes d'experts
préservant l'ordre de contributions par ligne, profondeur choisie avant draft
à partir des cycles mesurés et lookup de suffixe borné au contexte de requête.
Aucune suppression de la garde AR-only, aucune allocation GPU/admission de runtime
promise par ces helpers. Intégration runtime à vérifier séparément par le parent.
Protocole : tests déterministes/exhaustifs bornés, arithmétique checked, Kani réel,
fmt/Clippy/tests ; aucun benchmark/Metal. Rechercher formal-proof-skill/Rust avant
édition. Pas de gain tok/s mesuré, statut EN COURS.

MTP-POLICY local — implémentation des quatre APIs bornées dans
native/src/speculation_plan.rs, export lib.rs. Admission reste un calcul prospectif,
pas une suppression de native_speculation_permitted. Statistiques de profondeur
interdisent mélange de profondeurs et overflow ; suffix lookup est request-local,
greedy-only et plafonné à3tokens/32ordre/4096historique. Cohortes restituent les
consommateurs(row,rank) et des vagues bornées, pas une scheduler I/O déjà branché.
Tests déterministes et recherche exhaustive binaire jusqu'à10tokens ajoutés ;
harnais Kani mémoire/admission et accumulateur sur fonctions réelles. Tentatives
cargo fmt/test/Kani BLOQUÉES : cargo command not found dans cloud. Diff-check PASS,
pas preuve de compilation/correction. Mac cargo+Kani disponibles signalés par
worker environnement ; transfert/validation finale à faire par l'intégrateur.

### MTP-INTEGRATION-20261108 — candidat en revue, qualification en attente
- Chemin existant depth1 conservé par défaut. Préfill conserve toutes les lignes hidden vérifiées pour catch-up mais calcule uniquement la dernière tête vocabulaire ; EOS vérifié arrête la seconde passe inutile. Les snapshots ne sont pas assimilés à une simple longueur de cache.
- `MLXL3_NATIVE_MTP_DEVICE_GREEDY=1` utilise le sélecteur Half normalisé existant si ses pipelines GPU sont disponibles (initialisation `MLXL3_NATIVE_DEVICE_GREEDY=1` également nécessaire), sinon référence canonique. `MLXL3_NATIVE_MTP_BLOCK_VERIFY=1` branche réellement le staging B2 dans la session : commit1 au rejet/EOS, commit2 et réparation draft par hidden vérifié à l'acceptation. Prototype scalaire layer-major, sélection cible host normalisée, lookahead non nul refusé ; il paie les deux lignes même au rejet et ne revendique aucun gain.
- Revue indépendante avant compilation : conversions Option/Result corrigées et parsing strict des nouveaux flags ajouté. Tests et compilation Mac/CI en attente ; aucune qualification physique ni débit annoncé. Admission mémoire, cohortes SSD et adaptation sont des fondations CPU non encore branchées, pas une réalisation complète de M0/M5/M6. Depth2/3 et partage des experts cible restent à intégrer après validation du contrat transactionnel.

### MTP-SSD-BLOCK-SCHEDULER-20261108 — préenregistrement, EN COURS
- Base250d1be7 isolée, protocole M4 étendu : regrouper les IDs exacts de1..4routes scalaires, chaque expert unique exécuté pour tous ses consommateurs avant éviction. Vagues bornées par les slots disponibles, commandes GPU attendues avant réutilisation, contribution conservée par(row,rank), mix canonique inchangé. Lectures fresh/direct existantes avec leases de génération ; aucun chevauchement inter-vagues ni promesse de débit.
- Activation seulement via opt-in de staging ; Hot, workspace HC, lookahead/prefetch, deferred et finish-mix refusés avant mutation par le caller et revérifiés dans MoE. Garde mémoire AR-only conservée. Comparaison scalaires/block sur routes, contributions, sorties ; comptage lectures réelles et erreurs EOF/cache/rollback ; tests physiques explicitement ignorés sans checkpoint, tests CPU cohortes/Kani existants et extension déterministe. Aucun benchmark avant parité physique.

### MTP-SSD-COHORT-20261108 — préenregistrement, prototype isolé
- Base250d1be7, worktree mlxl3-ssd-block ; qualification Mac précédente inchangée.
- Hypothèse nouvelle : séparer les préparations temporelles GDN/PLE/QSA+HC du MoE stateless, puis mutualiser les lectures des experts sélectionnés entre lignes B2–B4. Préfixes/snapshots restent dans l'ordre temporel canonique ; accumulation par rang identique par ligne. La première version n'est pas un GEMM partagé.
- `MLXL3_NATIVE_MTP_SSD_COHORTS` strict, désactivé par défaut. Préflight de toutes les couches et options avant mutation. Workspace HC, lookahead, routes résidentes et producteurs/finitions fusionnées incompatibles refusés. Préparations possèdent activations/gates ; aucune vue de workspace réutilisée. Le vérificateur scalaire existant reste inchangé sans flag.
- Protocole : tests physiques scalar/cohort logits complets, bytes récurrents/QSA et tous keep/continuations, cohortes partage/désaccord, lectures physiques instrumentées (pas NAND), erreurs de lecture et rollback. CPU planificateur réel sous tests/Kani existants. Qualification avant débit ; aucun gain annoncé. Rust/Metal non disponibles ici ; transfert Mac requis. Skill formal-proof/Rust déjà lu par worker Mac et règles transmises (oracles indépendants, contrôle négatif, pas preuve GPU via CPU).

### MTP-ISSUE160-SHARED-EXPERT-BLOCK — implementation planned, physical parity pending
- Scope: connect existing multirow FlashExpert encoding to the SSD block scheduler without touching the publishing candidate. Pack contiguous-column mixed rows with same dtype using exact GPU byte copies, preserve per-row EXL3/activation rounding, split shared outputs to standalone offset-zero buffers for unchanged scalar switch/mix. No recurrent/cache mutation or routed accumulation change.
- Checks planned: byte-identical shared expert B1/B2/B3/B4 versus scalar for F16/F32, nonzero offsets, invalid shape/stride/dtype/device rejection; physical command errors must remain errors. Parent owns full block rollback and scheduler. No speed/default-enablement claim before physical parity. Read existing EXL3 MB2 and shared expert paths; formal-proof skill unavailable in selected environment, executable Metal validation pending on Mac.
- Shared helper authored in `gpu/moe/shared_block.rs`: validates all rows before encoding, supports nonzero element offsets, checks bounds/overflow and same dtype/device, byte-blits packing and separate F16 outputs. With shared-QMV flag off (or B1), invokes existing scalar shared expert per row. Physical test authored for F16/F32, B1–B4, distinct offset rows, invalid extents/strides/dtypes and independent output backings. `git diff --check` passed; cargo/Metal unavailable here, test not executed. Scheduler owns command completion and full rollback.

### MTP-ISSUE160-PREFILL-GREEDY — préenregistrement tests uniquement
- Comparer le prefill final-head-only au parcours canonique antérieur (head.extend + target.forward pour chaque token), mêmes états initiaux ; logits complets, hidden, états récurrents/QSA et draft, compte réel des appels tête cible (1 contre longueur).
- Comparer propose GPU au head.forward puis normalisation canonique CPU/GPU depuis le même snapshot draft, sur les lignes hidden du fichier oracle MTP existant. Exiger pipeline explicitement disponible et option activée, plusieurs lignes non vides, états draft exacts et compteur GPU réel ; pas de succès vide si désactivé.
- Tests physiques ignorés, checkpoint/Apple GPU requis ; aucune modification production, aucun débit annoncé. Contrôle négatif et exécution restent nécessaires avant qualification.
- Candidat local : `moe_block.rs` branché via `FlashMoeRow::forward_block`, cohortes résidentes d'abord pour éviter leur éviction avant consommation, puis vagues complètes attendues. Lectures fresh, aucune réutilisation record en vol ; sorties par(row,rank), statistiques bytes facturées une fois au premier consommateur et trace test issue des complétions du reader. Shared expert helper appelé une fois par bloc, fallback scalaire si flag QMV absent. Test CPU de priorité résidente, reconstruction canonique et limites10..40 ; fixture physique B1..4/F16/F32/capacités10,20,40/entrées répétées et variées/erreur de lecture+récupération. `git diff --check` passe ; cargo absent dans cloud, compilation/tests/Kani et toute mesure physique en attente. Aucun gain annoncé, défaut désactivé.
- Sous-passe préparation : GDN/PLE/QSA et HC séparés avant MoE ; snapshots après chaque ligne temporelle, finalisation HC avec la gate retenue. Audit d'ownership : HC workspace exclu, autres buffers sont alloués par ligne et conservés par les vues ; pas de réutilisation d'un scratch mutable entre lignes. Stage passe la cancellation au planificateur SSD. Test physique `ssd_cohort_verification_matches_scalar_and_rejects_unsafe_workspace` ajouté (B2–B4, tous keep, logits/hidden/GDN/QSA/continuations, workspace refusé avant mutation, erreur couche3 et Drop). `git diff --check` passe ; cargo fmt bloqué, cargo absent. Test non exécuté, aucun débit mesuré, code local seulement.
- Deux tests physiques écrits en fin de `gpu/mtp.rs` : `final_head_only_prefill_matches_per_token_heads` (suffixes 1/5, préfixes vide/3, états complets et compte tête) et `device_proposal_matches_normalized_host_on_oracle_rows` (4–31 entrées oracle, logits canoniques conformes à l’oracle, ID normalisé, état draft et compteur GPU). Le second échoue explicitement si le flag/pipeline manque. `git diff --check` passe ; cargo absent ici, tests non exécutés et rustfmt/compilation à réaliser sur Mac. Pas de qualification physique ni de mesure de vitesse.
- Revue scheduler : ready(true) attend tous les reads, ordre plan.routes confirmé égal aux IDs demandés, garde ExpertFill invalide les clés et DemandPlan nettoie les leases. Cancellation vérifiée avant entrée et après une vraie vague GPU soumise/attendue via injection test one-shot ; fixture exige cache invalidé, reader idle, commandes retirées et récupération exacte. Ces nouveaux contrôles physiques sont ajoutés mais non exécutés ici. Aucun contournement de la limite mémoire.

### MTP-SSD-READER-BOUND-20261108 — correction préenregistrée
- Résultat physique c86d7f8e : fixture block_experts_read_once_and_recover_after_failed_fill échoue en6,6s, `native SSD demand exceeds one AR cohort`. Compilation et tests CPU ne couvraient pas cette limite réelle du reader(10lectures), distincte du nombre de slots cache(10/20/40).
- Correction prévue : garder la réservation complète de chaque vague cache, qui protège les experts initialement résidents ; remplir ses leases par sous-lots séquentiels de10lectures au maximum, tous attendus avant commande GPU. Ne pas élargir la limite reader, ni tronquer arbitrairement la protection des résidents. Étendre fixture pour attester des sous-lots bornés et du passage effectif au-delà de10experts uniques. Refaire compilation/tests puis fixture physique avant toute mesure de débit ; statut EN COURS.
- Correctif local : sous-lots reader `.chunks(TOP_K)` sous la même DemandPlan, chaque batch vidé et publié avant le suivant ; cancellation recontrôlée entre batches. Fixture exige au moins un cas cache>10/experts uniques>10, trace chaque taille de soumission<=10 et conserve l'oracle union/bytes ; injection après premier batch attendu, avant suivant, vérifie reader idle, aucun command GPU, tous slots disponibles, clés invalidées et récupération canonique. Diff-check passe ; exécution Mac du correctif en attente.


### MTP-ISSUE160-QUALIFICATION — completed correctness checks

Qualified source: 830bb38a9039fb56f2474a3735a5872d51efaaee.
Strict Clippy passed. The complete serial standard suite passed 442 tests,
with 128 ignored; selected physical tests were executed separately.
The physical campaign passed 12 non-mutant invocations. Three initial failures
were retained in the qualification summary and subsequently resolved: SSD read
submission bound, invalid test-fixture cache capacity, and automatic load admission.
The unchanged admission policy was retained. A deliberate KV cache-copy mutation
failed its state oracle; exact source restoration and a passing rerun followed.
Three focused bounded CPU Kani contracts passed; Metal and concurrency are not proven.
Shared QMV, shared experts, SSD read-once/recovery, KV catch-up, staging rollback,
final-head prefill, proposal selection, B2/EOS and full-model SSD integration were
qualified in the explicitly tested modes. No throughput or memory-peak benchmark
was run. Recursive depth 2/3, adaptive runtime policy and prospective admission
remain unqualified. All validation processes completed; no merge or installation.
See [public qualification summary](../../../docs/measurements/mtp-issue160-20261108/README.md).

### MTP-M0-R1-CAMPAIGN — preregistration, before diagnostic code
Frozen runtime source 830bb38a, existing MAIN/HOLD text corpus, context 4096,
128 generated tokens (127 decode), greedy canonical normalized selection.
Controlled cohort-compatible baseline, not shipped-best AR. One target load
with normal admission, fixed per-layer capacities checked across arms; no forced
cache, OS purge or wiring change. Five arms AR/D1/B2scalar/B2SSD/sharedB2SSD,
five Latin rotations after warmups, exact full-token golden parity required.
Common AR conditioning precedes every measured arm. Drafts loaded separately
and accounted explicitly; existing DFlash checkpoint only, no downloads.
Test-only counters report submitted expert-read bytes, not physical disk traffic.
Cycle wall time and useful tokens separate from optional profiling; sampled memory
separate from process-lifetime peak. First request reported separately; all-hit
requires measured zero submitted reads or remains unavailable. Estimate 25–45 min,
not a performance claim. Raw evidence local; only sanitized summaries publish.
Before measurements: compile/lint, deterministic helper tests and smoke parity,
stop on mismatch/error. No compiler/prover concurrent with measured GPU work.

MTP-M0-R1 campaign stopped on the latest user request after one complete MAIN
measured rotation, following warmups. All five arms matched the same 128-token
AR golden. Controlled cohort-compatible AR 8.0285, D1 7.6708, scalar B2 6.5978,
SSD B2 4.7507, shared SSD B2 4.7404 tok/s. These are individual samples, not
medians or shipped-best AR comparisons. Same naturally admitted 11 slots/layer;
no admission override. Remaining rotations/HOLD/DFlash/all-hit not executed.
The owned benchmark was terminated and reaped after the fifth record was saved;
raw report explicitly marks the protocol truncated on request. No process remains.
Release diagnostic compiled; strict Clippy and deterministic rotation test passed.
No speed gain established; preserve slower results for review. Public-safe summary:
[preliminary speed](../../../docs/measurements/mtp-issue160-20261108/speed-preliminary.json).
Focused native inventory check matches 300 files; all six inventory tests pass after
registering the implemented runtime and test-only diagnostic references. The full
standard suite was not rerun for the diagnostic-only source additions.

### MTP-SSD-RECOVER-20261108 — reconstruction preregistered, in progress
Baseline: published PR161 head 6b034b0. The previous overnight workspace and its unpushed changes are unavailable; old ephemeral test reports do not validate this reconstruction. Restore bounded read submission before shared/resident GPU compute, safe record backing reuse only after drain, and canonical per-row expert-axis/slab paths. Preserve row/rank accumulation and read-once generation leases. Planned validation: extended physical read-once/rollback/cancellation fixtures, Rust format/lint/CPU tests/Kani when available, static ownership review. Physical Mac tests and throughput measurement are forbidden until the user confirms the Mac is on; no performance or parity claim.

### QMV-RECOVER-20261108 — reconstruction preregistered, in progress
Baseline: PR161 6b034b0, campaign QMV OFF still packs rows because packing checks pipeline presence independently of the dispatch override. Use one effective pipeline/override predicate for packing and dispatch, scoped override restoration on errors, and actual-path counters/tests; align campaign_reads cfg with macOS/direct-metal/chat callers. Preserve historical measurements but mark the QMV ablation invalid. Planned format/lint/CPU and physical path tests, with physical tests pending user-authorized Mac availability. No new speed claim; old ephemeral tests not reused as validation.

### MTP-RECOVERY-STATE-CI-20261108 — preregistered, in progress
Baseline: PR161 6b034b0 and issue162 review. Inspect production cancellation propagation and transactional rollback; GPU terminal-command drain cleanup; trace-only PLE allocations; CI bounded cleanup and Swift typecheck failures. Apply only source-confirmed defects, add deterministic regressions and run cloud checks. Do not reinterpret logical cancellation as bounded physical I/O retirement. Existing physical results qualify only their historical source. No Mac access, merge, default promotion, release or benchmark in this recovery.
- Recovery results (cloud Linux): reconstructed SSD scheduler restores submitted-read/compute overlap, bounded completion processing, AR expert-axis/slab paths, record backing reuse after drain, and pool-scoped GPU retirement on errors. Extended physical fixture asserts actual axis/reuse/submission paths and recovery. CPU policy tests: expert destinations 1 passed, reuse ownership 1 passed, speculation plan 6 passed. Physical scheduler compilation/parity pending; no speed measured.
- QMV recovery: common effective predicate now gates packing and dispatch; scope override restores on nested/error/panic exit; campaign reports actual path counts. Targeted CPU regression 1 passed. Historical M0-R1 b2_ssd retained packing despite OFF and is NOT a valid public QMV-OFF ablation; raw slower results preserved. Physical OFF/ON oracle extended, not run.
- Cancellation: production request AtomicBool now reaches Flash staging; checkpoints before/after scalar steps and before publishing results; error/cancellation restores session counters/pending plus both target and draft. Added pre-cancel pending-token and post-real-GPU-submit physical regressions. Blocking I/O retirement remains bounded only by underlying operation, not promised immediate Stop.
- Issue162 N02: drain waits every command then clears terminal queue even on errors. Integrated CPU helper tests 3 passed, original-error-path mutant fails both new regressions. P05: trace-disabled PLE omits 81,936 diagnostic bytes/call and their writes; ignored F16/F32 output/history/allocation oracle added. Not a measured speed gain; Metal validation pending.
- C01/C02: Swift render criterion rewritten as typed loop; independent one-second cleanup confirmation deadline and bounded process snapshots; direct child cleanup attempted even if discovery fails, unconfirmed descendants remain errors. 26 controller tests passed, Ruff format/lint passed; old-source reproduction skips child.wait on discovery error. Swift compilation pending hosted CI. CrossHair unavailable.
- Fresh complete Linux CPU library suite: 329 passed, 9 ignored. Reviewed inventory refreshed for source changes; 6 inventory tests passed. Initial strict Clippy caught collapsible_if in new drain helper, corrected. An all-targets/no-chat invocation fails existing vision_input feature gating; using actual CI chat feature matrix next. Rust stable1.99.1 installed in isolated cloud tool directories. Kani attempted for new real CPU helpers but unavailable (`no such command: kani`); formal-proof skill absent from catalog/filesystem. Proofs and Apple qualification remain explicitly unverified. No Mac accessed, no default enabled, no merge/release/app install.
- Final cloud check: `cargo clippy --locked --all-targets --features chat -- -D warnings` passed (actual CI feature set); `cargo fmt --all --check` and diff-check passed. This Linux result does not compile macOS-gated scheduler/Metal code. Publication will trigger hosted macOS compilation; any physical tests stay ignored until authorized.
