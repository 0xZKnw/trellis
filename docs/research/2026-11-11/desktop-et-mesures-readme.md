# Desktop et mesures README — 2026-11-11

[Journal du mois](../2026-11.md) · [Recherches](../README.md)

### README-V2-BENCH-2026-11-11 — préenregistré avant mesures

- Demande explicite : README v2 complet, benchmarks des modèles disponibles,
  installation/architecture/API actuelles, titres utiles à la recherche et
  sources vérifiables. Ne pas reprendre les anciennes annonces 1.4/1.5 comme
  description courante. Les rapports historiques restent liés et qualifiés.
- Inventaire local : base LFM3-1.7B8, HereticNX8, VL2B8, Qwen27B2,
  Qwen35B-A3B2.49 et FlashNext2.05 présents. LFM2.5-24B4 absent : reprendre
  séparément les mesures historiques266prompt/128sorties/5répétitions, sans
  le télécharger pour refaire un résultat existant.
- Nouveau snapshot : Apple M5/24Gio, moteur hybrid2.0.5 propre construit
  après gel source, un modèle GPU à la fois, aucun compilateur/proveur actif.
  Même prompt UTF-8 de guide Rust, contexte4096, greedy/T=0/top-k0/pénalité1,
  MTP/DFlash/outils/réutilisation prompt OFF. Une réponse128tokens de warmup,
  puis trois répétitions de128 ; exiger comptages/hashes stables et métriques
  positives finies. Sauvegarder tout échec ou EOS prématuré sans bon score.
- Relever version/hash moteur, configs/poids, état alimentation/pression mémoire
  et alertes thermiques connues. Rapporter médiane/plage decode, prefill, TTFT,
  total et footprint processus séparé des allocations MLX. Applications usuelles
  conservées ; pas de gain causal ou comparaison entre backends différents.
- Qualité avant vitesse : contrôles natifs LFM3/VL texte/image et comparaison
  numérique à l'ancien moteur sur entrées imposées (KL≤.002, états L2≤.01,
  formes/128000logits/valeurs finies), plus contrôles existants Qwen/Flash.
  Preuves/compilations et correction des échecs précèdent les chronométrages.
- Prompt UTF-8 fixé avant mesures : SHA-256
  `7447c24f4d66adca67c19034f192b182d5f8a4d680489adcaec41e5de7a16e13`.
  Moteur hybrid2.0.5 construit depuis `82b6dba7033b` propre ; exécutable
  SHA-256 `932cfbd7ffb5f192c34ef397f17b2d89050d8c0eb07370c84b8964a265a29250`.
  Après fermeture volontaire de l'app, aucun modèle ni compilateur détecté ;
  secteur, batterie100 %, mémoire libre système71 %. La parité précède les
  mesures ; les échecs et EOS précoces restent enregistrés.
- Après construction de ce candidat hybride, comparaison 2.0.4→2.0.5 sur
  LFM3 original/Heretic/VL : KL0 sur3 et499 tokens ; 35 états courts identiques
  octet pour octet. Parcours réel Studio→bridge→VL8 : images rouge et bleue
  reconnues. Aucun benchmark de vitesse exécuté. L'utilisateur a ensuite
  poussé `f3f181e8` : livraison v2 désormais exclusivement MLX. Le candidat
  hybride et ses résultats ne qualifient pas le nouvel artefact MLX ; intégrer
  la nouvelle base, reconstruire et répéter les contrôles avant mesure.
- Protocole remplacé avant mesure : même prompt et même nombre de répétitions,
  mais moteur exclusivement MLX issu de `f3f181e8` intégré à cette branche.
  Comparer d'abord la parité LFM3 texte/VL, vérifier le vrai parcours image,
  identifier le binaire et les poids, puis mesurer chaque modèle séparément.
  Aucune mesure hybride ne sera étiquetée comme résultat du moteur MLX.
- Moteur MLX 2.0.5 construit depuis `a3cffdcaa7bafb513eb127c15319dc3c0a1f5046`
  propre, exécutable SHA-256 `7f5ea49e6768ffddf0ad10e39dfb2cae48410789ce92842d4d1a42e7660338a0`.
  Après intégration de la politique MLX : 84 tests packaging passés/13 natifs
  volontairement ignorés ; Rust CPU/chat 424+37+17+37+1 passés, 10 ignorés,
  Clippy et rustfmt passent, inventaire314 conforme. Comparaison 2.0.4→MLX :
  KL0 pour six cas LFM3 (3 et499 tokens), 35 états courts égaux par modèle ;
  trois cas Qwen de3 tokens KL0. VL réel : rouge et bleu reconnus via Desktop
  et bridge. Ces exemples bornés ne prouvent pas la qualité générale.
- Six modèles mesurés sur M5/24Gio, secteur, MLX0.32.2, prompt SHA enregistré,
  context4096,128sorties, warmup+3 passages, MTP/DFlash/cache OFF : médianes
  decode original49.47, Heretic46.80, VL texte46.62, Qwen27B8.33,
  Qwen35B-A3B42.75, FlashNext10.05 tokens/s. Les plages, TTFT, prefill, mémoire,
  poids SHA et contexte mémoire/SSD sont dans `docs/measurements/v2-models-20261111/`.
  L'OS avait environ2.8Gio de swap utilisé ; aucun contrôle de cache disque ou
  d'occupation GPU globale n'est revendiqué. Quatre tests vérifient les données
  et le runner, y compris interruption et données non finies.
- Le paquet Desktop construit depuis ce même commit est signé ad hoc et embarque
  exactement le binaire mesuré. Archive moteur `c2de4f7081823d8779f64619cb39ec3d5b0c9a3d8c1aad992eecefc0dc17c1cf`,
  DMG `a52665c603060e59bc120b73a189c05bdc17a601de090dc1351dc821ed246002` ;
  tous les fichiers runtime/hashes comparés, version/architecture/signature
  contrôlées et vraie installation moteur + préflight DMG réussis en bac jetable.
- CI Apple : le changement du backend par défaut rendait invisibles quatre
  doctests natifs. Ajouter `direct-metal` explicitement au seul contrôle de
  contrat conservé ; les quatre doctests passent localement, sans changer le
  moteur MLX livré. Les deux preuves Kani Flash non modifiées ont expiré à600s
  sur le précédent run, sans contre-exemple ; l'utilisateur demande de ne pas
  attendre la CI distante avant fusion/publication.

- Correction finale utilisateur de placement : conserver le sélecteur modèle uniquement dans l’en-tête, + à gauche du composeur et contexte/micro/envoi à droite. Les chiffres de contexte restent accessibles par infobulle et inspecteur. L’essai de sélecteur dans la barre est retiré ; aucun modèle ni état utilisateur modifié.

- Nouvelle demande : centrer le +, alléger les réglages et ne montrer le
  message de modèle absent qu'après une tentative d'envoi non vide. Le
  brouillon reste intact ; l'avertissement s'efface lorsque le modèle est
  prêt, que le brouillon est vidé ou que la conversation change. Les autres
  états bloquants restent visibles. Les images remplissent désormais leur
  aperçu arrondi sans grande bulle ; le bouton de retrait reste accessible.
- Retrait demandé ensuite : l'icône de contexte quitte aussi le composeur ;
  les réglages du modèle et les informations de contexte restent accessibles
  depuis l'en-tête.
- Le contrôle MTP adopte le style discret des autres boutons d'en-tête ; son
  état et ses erreurs restent visibles et annoncés à l'accessibilité.
- Compilation Swift, 72 contrôles images et 24 rendus MTP FR/EN passent après
  ces ajustements. États MTP off/on/en attente/erreur et panneaux de 200 à
  320 points vérifiés ; captures des deux états et du composeur sans icône
  de contexte inspectées. La suite Desktop complète reste à terminer.

### DESKTOP-FOLLOWUP-2026-11-11 — catalogue, ordre et dictée

- LFM3-VL 2B EXL3 ajouté aux recommandations LFM, révision immuable
  `15d4ec5cc43c5a6146dc675de0d89f939ec9c2da` et variante `8bpw` vérifiées
  sur le Hub ; cartes organisées en familles LFM et Qwen. Les 257 contrôles
  workspace vérifient les sept dépôts, les groupes, révisions et variantes.
- Reproduction du tri : une conversation nouvelle sans `updatedAt` était
  classée après des conversations déjà actives. Le test échoue avant correction,
  puis passe avec la date de création comme repli ; épingles, créations
  successives et rechargement sont vérifiés (48 contrôles expérience).
- Cinq rapports macOS montrent le même crash : callback d'autorisation Speech
  reçu sur une queue TCC hors MainActor, assertion d'isolation Swift. Les
  callbacks Speech et audio sont explicitement `@Sendable`, et l'accès au
  flux audio/sa fermeture est synchronisé. Le contrôle Swift 6 exécute 100
  retours d'autorisation sur un thread de fond et des appels audio concurrents ;
  la reconnaissance vocale réelle dépend encore des permissions et du matériel.
- Les préférences Desktop, notifications, logo et rendus de longues réponses
  passent après correction. Les groupes LFM/Qwen ont été inspectés sur des
  rendus de 480 et 840 points ; un premier harnais ne rendait qu'un fond vide,
  puis a été corrigé et contrôle maintenant la présence de pixels de texte.
- PR163 : `e4b5ff4ed410119c83be29d865ebe143de7791ba` est à la fois son
  merge et la base de cette branche. Les artefacts des deux bêtas restent à
  construire et comparer ; le Desktop de développement ouvert par l'utilisateur
  utilise encore le moteur installé 2.0.4.
- Vérification locale du parcours : 72 contrôles images/bridge/historique et
  affichage à 680 et 1040 points, dont avertissement avant/après tentative,
  chargement, conservation du brouillon et proportions des aperçus carrés,
  paysage et portrait, dans le brouillon et le message envoyé.
  Les 240 contrôles mémoire de contexte et la compilation Swift passent.
  Les captures utilisent des fixtures rouges et ne prouvent pas la qualité
  de compréhension visuelle du modèle physique.

## README-MTP-DFLASH-20261111 — v2 reference measurement

Requested: document the models' MTP and DFlash2 performance. This is a
measurement of existing behavior, not an optimization or a new release.
Target: Qwen3.6-35B-A3B EXL3 2.49 bpw; target safetensors SHA-256
`76ea0f66974e6af9768510e71e9cfd3ee7a5fedd2f2f6697c47916cd6a90e4bd` and
`d6c35735289908bd61c2f11dad7b4e4f3fd9b70b19dcd5ab4e77a461b475aa57`.
Runtime: installed engine 2.0.5, commit `a3cffdcaa7ba`, executable SHA-256
`7f5ea49e6768ffddf0ad10e39dfb2cae48410789ce92842d4d1a42e7660338a0`.
MTP stock 4-bit head SHA-256 `77fbc6594cdd830cae89e0b693f18278dd0a7a7c5749fd33d4bc5817dbb91bad`;
DFlash2 packed Q4 manifest SHA-256 `22aa0f68a76fa8b84245b81eb1606f25aaa002259663f84f361fd7c66f244418`.

Plan: after all UI builds/tests finish, run the existing `v2_snapshot.py`
ordinary-mode workload, followed by `compare_native.py --compare-mtp-dflash`
with MTP depth 1, DFlash Auto, the same snapshot prompt plus the driver's short
French prompt, context 4096, greedy, no prompt reuse, warmup and two measured
runs per prompt/pass, ABBA order. Only one model process at a time. Compare
output hashes and record complete/failed status and sampled decode, TTFT and
total times; report EOS-short runs, thermal/background conditions, drift and
the unpaired ordinary baseline rather than claiming a universal gain. Do not
run simultaneously with builds, other inference or GPU benchmarks. Raw local
results and conditions: `../ui-review/readme-benchmark/`.

Status: closed; completed results follow.

Result: ordinary run complete (one warmup, three measurements); MTP1 and
DFlash Auto completed all four ABBA processes, two prompts, one warmup and two
measurements per prompt/pass. All 24 speculative responses matched token, text
and history hashes; the ordinary snapshot output matched as well. Snapshot
62-token prompt: ordinary 50.60 (50.27–50.61), MTP1 75.12 (74.45–75.75),
DFlash Auto 70.56 (70.22–70.69) decode tok/s. French 27-token prompt: MTP1
70.71 (70.60–71.04), DFlash 61.11 (60.74–61.21); no new ordinary French run.
TTFT, complete latency, acceptance counters, prompts and repeat-level samples
are in [the report](../../../docs/measurements/v2-speculative-20261111/README.md).

Before and after the campaign, process-list probes showed Desktop open without
an engine child and no other known inference, compiler or prover. These probes
were not continuous and cannot exclude brief concurrent work. AC throughout, no reported thermal
warning, clocks and GPU occupancy unmeasured. Swap in use rose from 2.48 GiB
before the ordinary process to about 6.97 GiB at speculative preflight probes;
it was about 6.99 GiB after closure. The ordinary run was unpaired and no
relative speedup is claimed. Exact-output checks are sampled, not a proof of
arbitrary prompts or runtimes. All benchmark children exited; `status=complete`,
`parity=true`. Local raw outputs remain in `../ui-review/readme-benchmark/`;
the checked-in JSON redacts paths, PIDs and battery identifiers. No weights or
engine code changed. This measurement does not replace the historical Flash
Next or 27B campaigns and does not justify an optimization claim.

## README-QWEN27-SPEC-20261111 — v2 reference measurement

Requested model coverage: Qwen3.8-27B EXL3 2 bpw, existing local weights and
matching MTP/DFlash drafts, on engine 2.0.5 (`a3cffdcaa7ba`, executable SHA-256
`7f5ea49e6768ffddf0ad10e39dfb2cae48410789ce92842d4d1a42e7660338a0`).
Target safetensors match the prior v2 snapshot: `c6557d7a8cc61277ecee4582530b138b9c89df3cfc2c00f2a05e30faabfb0c98`
and `29e7a567199b701ec80688faeaf21f0919cbab569a1903a17f098d40e4096bd3`.
MTP 4-bit head SHA-256 `76663c101e7e8ea9c0ae17bcb95183cd7f733ce424c912b8b264a7b1c48e4cc6`;
the six local DFlash draft file hashes are retained in the raw identity file.
No changes to the executable, model or quantization.

Plan: existing `v2_snapshot.py` ordinary snapshot first, then
`compare_native.py --compare-mtp-dflash`, same v2 prompt plus the short French
prompt, context 4096, 128 output tokens, greedy, prompt-cache off, one warmup,
two measured responses/prompt/pass, ABBA with 3 s between passes. One model
at a time. A process-list watchdog polls for another local model/compile/proof
and stops only this campaign if a conflict appears; polling is not a GPU
occupancy measurement. Check complete status, outputs, draft counters, drift,
thermal/power and memory before presenting numbers. Preserve and report any
failure, interruption or collision; the ordinary run is unpaired.
Raw local records: `../ui-review/readme-benchmark/qwen27/`.

Status: closed; completed results follow.

Result: ordinary and all four speculative ABBA processes completed; one warmup
and two measurements per prompt/pass. All 24 speculative responses matched
within each prompt for token, text and history hashes, and ordinary matched the
snapshot output. Snapshot 104-token input: ordinary 8.88 (8.61–9.04), MTP1
12.73 (12.57–13.23), DFlash Auto 6.55 (6.36–6.60) decode tok/s. French
69-token input: MTP1 12.76 (12.49–12.97), DFlash Auto 6.00 (5.85–6.23).
All responses generated 128 tokens. No ordinary French run. Full metrics,
acceptance, identities and conditions: [27B report](../../../docs/measurements/v2-speculative-20261111/qwen27/).

Process-list watchdog (one-second polling) observed no competing model, compiler
or prover. It does not measure exclusive GPU usage or exclude short processes.
Swap changed from 6.43 GiB at ordinary preflight to 3.44–6.37 GiB during
speculative passes; individual speculative rates spanned up to about 6.5%.
The ordinary result was not interleaved and no stable speedup is inferred.
Sampled output parity is not a proof for arbitrary inputs. Both child processes
exited normally; campaign `complete`, `parity=true`. Raw files are in
`../ui-review/readme-benchmark/qwen27/`; checked-in receipts redact local paths,
PIDs and battery identifiers. No engine, checkpoint or quantization changed.

- Q36-ENGINE-209, préenregistrement de release. Base origin/main 369e0e63 et moteur publié 2.0.8-beta.1. Porter le replay AR R3 qualifié, les corrections de robustesse associées et la préparation experts T1 confirmée. Garder MTP1 par défaut et le tune existant. Exclure les lecteurs K4/K6 et les autres essais non confirmés. Vérifier la parité du paquet livré (12 instantanés/80 états, 4 logits CLI, sessions et bridge profondeurs1/2/3), puis comparer la version publiée et le paquet extrait en AR/MTP1/2/3 sur FR27/code43 en ordre BAAB, 128 de chauffe/sortie, deux répétitions et aucun job GPU simultané. Pour isoler et confirmer MTP3, comparer aussi au témoin 52307481 par BAAB ; la composition sera identifiée séparément. Publier le profilage historique du 35B en issue et le canal moteur en prerelease/latest=false après validation.

- Q36-ENGINE-209 validation physique et performances closes. Source e7923197, package 68086449 octets SHA256 7d8c6eb1f5c116d16783f443f499aad41b24f2b683fe34859006ac3075b56c6c. MTP1 par défaut, Tune conservé. Replay AR + experts actifs. MTP1/2/3 des experts reproduit dans les deux ordres sur deux prompts. Release vs 2.0.8 : AR +6,51/+9,30 %, MTP1 +2,78/+2,84 %, MTP2 +5,25/+4,06 %, MTP3 +5,15/−0,05 % FR/code. Paquet extrait, logits/états bitexacts sur les cas testés, profondeur, annulation/reprise, installer et relocalisation vérifiés. CPU 526/10 ignorés, MLX 565/254, cinq Kani dont une obligation inatteignable, 14 covers satisfaits ; C++ non prouvé. Échec de fixture TensorFold corrigé. Voir docs/releases/engine/release-engine-v2.0.9-beta.1-validation.md, docs/measurements/qwen36-profiles/qwen36-engine-2.0.9-bench.json et issue #172.
