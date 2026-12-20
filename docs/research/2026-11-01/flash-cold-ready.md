# Flash · Cold Ready — 2026-11-01

[Journal du mois](../2026-11.md) · [Recherches](../README.md)

### POSTP08-COLD-READY-01 — deuxième proposition locale, avant crible et port

1 novembre2026, utilisateur réoriente explicitement vers proposition2 après
arrêtGDN/F02. Antécédent LOCAL-REVIEW-02 : 1381/1696lots multijobs,
15,5326ms/sortie d'avance premierdernierretour aprèsfrontièreGPU, **pas gain
récupérable**. T18a optimise attributionlecteurs et attend encore toutlelot ;
T18b n'a pas été implémenté/mesuré. Les essaisfusion des2async/73T/P01 existants
restent distincts et ne seront pas refaits sansraison.

Hypothèse : exécuter une première cohorte complète d'expertsCold pendant lafin
des lectures, conserver un nombre borné de vagues et l'ordre canonique de somme.
Avant réécriture, crible sur la traceP08r3 existante, mêmes1696lots/5985preadv,
calagehistorique, aucune nouvellemesureGPU : disponibilité des cohortes2/4/8
et du préfixe canonique face àla jointureglobale. Distinguer expertentièrement
prêt de premiersegment, tempsPOSIX deNAND et disponibilité de gaincausal.
Relever coûts supplémentaires possibles d'encodage/lancement/partition/scatter.

Audit en parallèle du vrai chemin Rust/C++ : ExpertFill, read_records/banks,
wait_all, leases/last, erreurs/cancellation/écrituresGPU ; vérifier prêts après
12segments, aucune lectureGPU d'un bufferincomplet ni réutilisation avanttous
lesconsommateurs. PasdeMLXdansworkers. Baseline actuelle : GDN/F02/T18aOFF,
cache3Gio/4readers etancreSwapoutoriginale/plafond32Mio inchangés. Derniercompteur
observé1008pagesSwapout×16384 moins262144B =16252928B (15,5Mio), Swapins356pages.
TousprocessusGPUprécédents arrêtés ; enfantzombie618 transitoire a disparu.

Cette entrée autorise le cribleCPU/revue et la préparation du plus petit port
justifié ; préciser le protocoleprototype,oracle,preuvesCPU/FFI et microGPU
avant toute éditionruntime ou nouvellemesure. Pasdepromesse15tok/s ni somme
avec les12msCPU : cheminsrecouvrants. Qualifier d'abord, puis comparer vrais
préfill/décode surmêmebudget. Statut : **en cours — crible et conception**.

COLD-READY-01 crible précisé avant calcul : utiliser les timings natifs parjob
complet (bytes1248012,failed0) et leurs index, rattachés aux1696spans Rust déjà
calés/auxfrontièresGPU historiques. L'epoch C++ nonexportée est bornée par
[span_start, span_end−max(job_end)] ; conserver la tolérancecalage±1375ns.
Calculer fenêtres de disponibilité pour k=1/2/4/8 (k1 contrôlehistorique),
préfixedesjobs et kpremiersprêts, sanscoûtCPU/GPU soustrait. Résultat borné,
pasgain. Tester la petitefonction de bornes contre oracle discret exhaustif et
entréesinvalides ; hashes/compteurs/bijection deslots avant résultatcomplet.

COLD-READY-01 — résultat du crible CPU : readiness.json conserve les hashes des
3 sources, la bijection 1696 lots / 5985 jobs complets / 7 469 351 820 octets.
Premiers 2 prêts : 9,0482–9,0527 ms/sortie disponibles dans 1071 lots ; préfixe
2 jobs : 5,6734–5,6754 ms dans 812 lots. k4 : 4,1655 ms, k8 : 0,2176 ms.
Ce sont des fenêtres avant jointure, pas des gains GPU ni tok/s. Script
readiness.py : 6592 cas exhaustifs finis +6 entrées invalides, Ruff/format OK.
CrossHair tenté : module absent, propriété non vérifiée symboliquement.
Preuves : docs/measurements/post-p08-cold-ready-20261101/{readiness.py,readiness.json,crosshair.log}.

COLD-READY-01 P1 — préenregistrement du prototype, avant édition runtime.
Flag MLXL3_SSD_COLD_READY=0|1, défaut0. ON seulement pour B1/B2 avec Hot,
lookahead0/prefetch absent, shared_exl3 et weighted_epilogue OFF ; autres chemins
stock. Lecture GCD statique, 4 lecteurs, mêmes banques 3 Gio : aucune seconde
banque ni copie des poids. Attendre au moins2 jobs entièrement terminés, prendre
les slots prêts observés dans une première vague si le lot reste incomplet ;
si tout est déjà prêt, calcul stock. Deux vagues maximum, occurrences distinctes
préservées même pour experts dupliqués, un seul réordonnancement canonique avant
le mul/sum stock. L'avance réelle peut différer du crible k2 si plusieurs jobs
finissent avant le réveil. Conserver Hot et W1, joindre les lecteurs et drainer
les sorties GPU sur toute erreur avant invalidation/réutilisation des banques.

Périmètre : disk_reader/FFI batch asynchrone avec publication release/acquire,
propriétaires MLX et fichiers retenus ; wrapper Array non Send/Sync ; appel
SsdMoe/fill/assemblage ; helper partition CPU ; tests et CI concernés. Pas de
MLX dans les workers, pas de threads créés par expert, pas de nouvelle fusion.
Avant vitesse : tests CPU délais/lectures partielles/EINTR/troncature/erreur/
libération/jointure et destinations qui se chevauchent, Kani sur partition réelle,
tentative CBMC source C++, sanitizers si praticables ; compilation mlx,chat,
format/lint strict et suites CPU pertinentes. Tests GPU explicites seuls :
B1/B2, Cold/Hot/mixed, doublons et disponibilités non contiguës, parité exacte
contributions/somme, échec après W1 puis reprise. Démontrer W1 évaluée avant
le dernier job avec retard contrôlé, puis vérifier oracles modèle/bridge avant
mesures réelles. Le retard synthétique vérifie le mécanisme, ne valide pas un gain.

Micro borné : échauffement puis ordre ABBA sur composant complet incluant
partition, soumission et assemblage, profil des cohortes réellement exécutées.
Pilote modèle seulement après correction qualifiée : même checkpoint65c89531,
3 Gio/4 lecteurs, GDN/F02/T18a OFF ; minimum10,5 Go disponibles modèle/2 Go léger,
secteur, pas de compilation concurrente, plafond32 Mio Swapout depuis l'ancre
F02 originale (15,5 Mio déjà consommés), autres gardes inchangées. Préciser les
plans, binaires et oracles avant lancement modèle. Gain actuellement non mesuré,
prototype local OFF, pas de publication ni remplacement d'app.

COLD-READY-01 P1 — incident CPU avant GPU, 1 novembre12:06UTC : premier build
libtest exit101, commande erronée --no-default-features --features mlx,chat
(retire metal nécessaire ici) + erreur locale Vec::as_slice sur [tuple;12].
Correction de la closure ; prochain build avec features par défaut conservées.
Diagnostic initial préservé dans build-tests.log. Aucun test GPU lancé.
Kani partition6×6 encore actif à5min (PID2584 cbmc enfant2435, RSS5 271 504Kio)
avec pression mémoire extrême : vm_stat Swapouts3 919 616pages×16384, Swapins
1 503 894pages ; disponible estimé2,54Go, compresseur803554pages. Arrêt demandé
aux proveurs propriétaires et aucune nouvelle compilation/proof/GPU pendant
récupération. Le plafond cumulatif32Mio de l'ancre F02 est dépassé ; aucune
réancre automatique ni benchmark GPU autorisé dans cette campagne. Attribution
fine des écritures non mesurée, vérificateur Kani seul gros processus observé.

COLD-READY-01 P1 — suivi12:08UTC : Kani arrêté/joint, aucun PID restant ; RSS
final observé5,12Gio, durée5min25, signal15, 0 harnais vérifié. Après libération,
disponible estimé18,53Go, Swapouts4 584 918pages (75 119 296 512B absolus),
Swapins1 876 864pages. PicRSS/attribution exacte non mesurés, ne pas confondre
ces écritures avec une mesure du moteur (aucun GPU lancé). Preuves CPU :
cpu-verification.md et kani-partition-interrupted.json ; C++41cas sousASan/UBSan
puisTSan, syntaxe harnais OK dans cpp-verification.md. CBMC pas encore lancé.

Audit adaptation avant GPU : sélection W1/W2 et remap canonique cohérents ;
ColdConsumers se détruit après jointureCPU et avant invalidation ExpertFill.
Deux corrections avant qualification : COLD_READY avec DYNAMIC_READERS=1
retombe sur stock ; erreur de cloneHot attend ce consommateur avant retour.
L'échec fatal d'eval ET synchronize n'est pas une preuve de quiescence GPU.
Tentative build-r2 avec featurespar défaut+mlx,chat, seule compilation (1job),
après retour mémoire ; pas de Kani supplémentaire. Le harnais6×6 inchangé est
conservé séparément pour une reprise manuelle bornée en ressources, afin de ne
pas introduire une nouvelle charge CI connue comme dangereuse sans limite.

COLD-READY-01 P1 — tentative CBMC source prévue après récupération mémoire :
conserver harnais réel C++/GCD/preadv sans stubs, limite10s et512Mio RSS ; arrêt
et jointure du groupe sur limite, aucun solveur Kani relancé. Cette tentative
courte doit seulement qualifier la prise en charge du contexte C++ réel ;
une erreur de parse ou limite signifie non vérifié, jamais preuve réussie.

COLD-READY-01-GPU1 — nouvelle campagne explicitement autorisée par l'utilisateur
le1novembre : « Oui, nouvelle campagne avec plafond de 32 Mio ». L'ancienne
campagne reste interrompue avec son incident, sans réécriture de ses compteurs.
Nouvelle ancre immuable après fin des compilations et retour au calme ; plafond
32Mio Swapout /256Mio Swapin depuis cette ancre, minimum10,5Go modèle/2Go léger,
picnatif<12Go etRSS≤10Gio, secteur et absence d'autres builds/inférences.
L'adaptateur gpu-runner.py réutilise les gardes F02 et remplace uniquement le
chargeur de l'ancre : autorisation, chemin, hash, compteurs entiers et plafonds
vérifiés contre politique/identité gelées. Tests de refus/altération et CI avant
lancement ; pas de réancre implicite en cas d'échec.

QualificationCPU miseàjour : buildmlx,chat release-r2 passe en72s ;205testsCPU
passent/190ignorés ; test explicite du flaginvalide1/1sansGPU passe. Clippy1
signale type_complexity du helper ; aliases de type sans changement de calcul,
clippy-r2alltargets-Dwarnings passe. Format/diffcheck/Ruff/py_compile passent.
CBMC6.11 source réel tenté avec borne10s/512Mio : exit6 en0,114s, picobservé
12,4Mio, parse échoué dans libc++Apple, aucune obligation vérifiée. Les résultats
et la limite restent conservés ; aucune relanceKani. Prochaine validation des
aliases : suiteCPU complète sansMLX puis reconstructionlibtest/CLI finales.

COLD-READY-01-GPU1 — contrôle non-vacuous avant construction finale : ajouter
au test modèle/oracle existant un compteur de vagues Cold (déjà cfg(test)) et
exiger >0 lorsque COLD_READY=1, lecteursstatiques, depth0. Cela vérifie que le
nouveau chemin est réellement exercé sans retard artificiel avant qualification
complète ; le compteur n'est pas une mesure tok/s et n'entre pas dans la CLI.
Pas de relance des anciens tests GDN/F02 ni addition de leurs gains.

COLD-READY-01-GPU1 — qualification et pilote préenregistrés avant plans : deux
sélecteurs GPU composant (48cas + échec/reprise), puis oracles modèle existants
états/logits, vérificationpaire, MTP, DFlash (COLD_READY=1, autrescandidatsOFF).
Le contrôle oracle modèle exige une vague naturelle réellement exécutée. Les
tests synthétiques de retard servent seulement à la correction et au recouvrement.
On passe ensuite directement au pilote réel, sans attribuer de vitesse au retard
artificiel : bridge17 A/B dans chacun AR/MTP/DF, puis pilote128 ABBA par mode,
2promptsMAIN87/HOLD82, 1chauffe et1mesure chacun parprocessus, 127transitionsdécode.
MêmeCLI finale/3Gio/4lecteurs, sorties golden128historiques tronquées au besoin ;
ordre et tous échantillons conservés. Pas d'activation avant cette qualification.

L'inspecteur de rapports réutilise le corps F02 (goldens, états du bridge, nombres,
compteurs MTP/DF, mémoire, jointure) avec préflight A0/B1 Cold et nouvellepolitique
GPU1 ; vérifier aussi le flag effectivement rapporté, les hashes sources/binaires,
modèle/options/plans, ancrescohérentes. Tester les refus avant son utilisation ;
aucune modification des anciens inspecteurs ni des preuves historiques. Créer
les fichiersplans/manifeste/identité avant lancement, conserver les résultats
même négatifs ; audit adaptation si décevant, pas de retrait immédiat.

COLD-READY-01-GPU1 — vérifications finales avant GPU : clippy-finalalltargets
-Dwarnings etfmtcheck OK ; testsCPU sansMLX177passés/8ignorés, binairetests35,
contrats16+35passés ; 0testGPU dans cette variante. BibliothèqueMLX205passés/
190ignorés avant aliases, puis 3testshelper+1flaginvalide sur le libtest final.
Buildfinal libtest72s/CLI55,94s, release featurespar défaut+mlx,chat, jobs1.
Empreintes dans binaries.json : libtest5c3cbe0a…11200656B, CLI42dd7456…10744992B.
Sources locales modifiées conservées, pas de commit ni appmiseàjour. Adaptateur
nouvelleancre45tests et48régressionssuperviseurF02 passent ; CrossHairabsent.
Les trois snapshots d'admission espacés10s sont en cours ; ancrecréée seulement
après absence de compilateurs/proveurs/inférences concurrents et≥10,5Go.

- 45-Q/R processus cold-quality-component : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-cold-ready-20261101/quality/cold-quality-component-plan-result.json.

COLD-READY-01-GPU1 composant : **validé pour le périmètre testé**, 1test physique
avec48cas (20mixed/20Hot/2cachevide/4petitslots/1doublonactivationdistincte/
1fallbackB3), sorties byte-exactes et W1GPU terminée avant libération du job
retenu. Processusjoint,3,186s murales,0nouveauSwapout ; ce temps n'est pas un gain.
Preuves quality/cold-quality-component{.log,-plan-result.json} et identity-quality.json.
Nouvelle ancre9fdf6028… : Swapouts75267129344B/Swapins31404785664B, snapshots
16,61/14,98/16,59Go disponibles ; aucun compilateur/proveur/inférence externe.

- 45-Q/R processus cold-quality-failure : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-cold-ready-20261101/quality/cold-quality-failure-plan-result.json.

COLD-READY-01-GPU1 erreur/reprise : 1testGPU passe, échec injecté après soumission
W1, réservations invalidées, Hot terminé au retour, reprise/reset byte-exacts.
1,214sprocessusjoint,0Swapout. Limite : ne prouve pas tous entrelacements ni un
contexteGPUdéfaillant ; erreurOS/tardive couverte séparément C++/guardaudité.
Preuve quality/cold-quality-failure{.log,-plan-result.json}. Prochain oracle
modèle complet, seul processus GPU, même ancre et binaire gelé.

- 45-Q/R processus cold-quality-oracle : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-cold-ready-20261101/quality/cold-quality-oracle-plan-result.json.

COLD-READY-01-GPU1 oraclemodèle : 1test états/logits externes passe, processus
joint4,374s,0nouveauSwapout. Le log contient le nombre de vagues naturelles et
les contrôles de trajectoire/reset/entréeinvalide ; tolérances historiques de
l'oracle conservées, pas de confusion avec paritébitexacteducomposant.
Préparation identitécomplète : premier assemblage a refusé les chemins MLX
externes à la racine (relative_to), aucun lancement benchmark ; correction
conserve ces chemins absolus comme l'identité historique. Identitéqualité
initiale inchangée et déjà validée par le superviseur.

- 45-Q/R processus cold-quality-pair : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-cold-ready-20261101/quality/cold-quality-pair-plan-result.json.

COLD-READY-01-GPU1 précisionoracle : 175vaguesCold naturelles exécutées ; toutes
comparaisons imprimées satisfont les tolérances historiques (dernières lignes
relative_rmse/max_abs affichées0). Vérificationpaire :1test passe, logits et tous
états/commits série selon oracle interne existant,8,733smurales,processusjoint,
0Swapout. Identitécomplète738sources et18préflightA/B passent ; aucun modèle
benchmark lancé avant MTP/DF qualité. Preuve quality/cold-quality-pair-plan-result.json.

- 45-Q/R processus cold-quality-mtp : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-cold-ready-20261101/quality/cold-quality-mtp-plan-result.json.

COLD-READY-01-GPU1 MTP :1test complet passe, séquencegreedy/cible/étatsdelatête
selon oracle existant,9,092smurales,processusjoint. Au totalGPU1 :0Swapout,
119111680B Swapin cumulatif maximum (plafond268435456), RSSmaxobservé6,52Go
sur ce test. Preuve quality/cold-quality-mtp{.log,-plan-result.json}. DFlash suit.

- 45-Q/R processus cold-quality-dflash : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-cold-ready-20261101/quality/cold-quality-dflash-plan-result.json.

COLD-READY-01-GPU1 DFlash :1test passe,36caspréfixes largeur1..8, captures64000
valeurs byte_equaltrue/RMSE0, logits/étatscible byte_exact. Processusjoint26,490s,
0Swapout, footprint7,34Go/pic7,37Go. Sixqualités complètes ; pasdegaintok/sencore.
Démarrage des18plansbridge/pilote gelés, ordrephase puis AR/MTP/DF ; superviseur
et inspection après chaqueprocessus, arrêt immédiat sur échec. État et PID dans
checkpoint.json, aucunmodèlemultiple ni compilation/proveur durant la campagne.

- 45-Q/R processus cold-bridge17-AR-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-bridge17-AR-1-A-plan-result.json.

**F02 inspection cold-bridge17-AR-1-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-bridge17-AR-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-bridge17-AR-2-B : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-bridge17-AR-2-B-plan-result.json.

**F02 inspection cold-bridge17-AR-2-B : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-bridge17-AR-2-B/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-bridge17-MTP-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-bridge17-MTP-1-A-plan-result.json.

**F02 inspection cold-bridge17-MTP-1-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-bridge17-MTP-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-bridge17-MTP-2-B : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-bridge17-MTP-2-B-plan-result.json.

**F02 inspection cold-bridge17-MTP-2-B : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-bridge17-MTP-2-B/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-bridge17-DF-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-bridge17-DF-1-A-plan-result.json.

**F02 inspection cold-bridge17-DF-1-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-bridge17-DF-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-bridge17-DF-2-B : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-bridge17-DF-2-B-plan-result.json.

**F02 inspection cold-bridge17-DF-2-B : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-bridge17-DF-2-B/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

COLD-READY-01-GPU1 — audit demandé explicitement par l'utilisateur pendant les
chronos (« regarde si t'as pas mal fait des trucs »), sans modification des
sources gelées ni compilation concurrente. AR17 provisoire : A11,609/11,764 vs
B11,647/11,755tok/s MAIN/HOLD, signal quasi nul à ne pas conclure avant128.
Audit ciblé : coût fixe construction/soumission de W1, préparation W2 aujourd'hui
après jointure ; étudier lectureseffectives/évaluationsimplicites avant de dire
que construireW2 pendantlectures est sûr et utile. Distinguer constructionde
graphe de l'encodage MLX des12ms historiques, vérifier fallbacks/slots/dtypes/
ordrecanonique et branche réellement exécutée ; aucune variante GPU lancée
sans préenregistrement. Une idée valide peut être masquée par son adaptation.

- 45-Q/R processus cold-pilot128-AR-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-pilot128-AR-1-A-plan-result.json.

**F02 inspection cold-pilot128-AR-1-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-pilot128-AR-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-pilot128-AR-2-B : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-pilot128-AR-2-B-plan-result.json.

**F02 inspection cold-pilot128-AR-2-B : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-pilot128-AR-2-B/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-pilot128-AR-3-B : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-pilot128-AR-3-B-plan-result.json.

**F02 inspection cold-pilot128-AR-3-B : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-pilot128-AR-3-B/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-pilot128-AR-4-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-pilot128-AR-4-A-plan-result.json.

**F02 inspection cold-pilot128-AR-4-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-pilot128-AR-4-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-pilot128-MTP-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-pilot128-MTP-1-A-plan-result.json.

**F02 inspection cold-pilot128-MTP-1-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-pilot128-MTP-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-pilot128-MTP-2-B : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-pilot128-MTP-2-B-plan-result.json.

**F02 inspection cold-pilot128-MTP-2-B : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-pilot128-MTP-2-B/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-pilot128-MTP-3-B : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-pilot128-MTP-3-B-plan-result.json.

**F02 inspection cold-pilot128-MTP-3-B : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-pilot128-MTP-3-B/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-pilot128-MTP-4-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-pilot128-MTP-4-A-plan-result.json.

**F02 inspection cold-pilot128-MTP-4-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-pilot128-MTP-4-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-pilot128-DF-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-pilot128-DF-1-A-plan-result.json.

**F02 inspection cold-pilot128-DF-1-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-pilot128-DF-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-pilot128-DF-2-B : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-pilot128-DF-2-B-plan-result.json.

**F02 inspection cold-pilot128-DF-2-B : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-pilot128-DF-2-B/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

COLD-READY-01-GPU1 AR128ABBA complet : décode508transitions/bras,
A11,209891→B11,663980tok/s (+4,051%brut) ; BvsAinitial+1,527%, Adernier/Ainitial
−4,737%. Préfill+0,255%global (MAIN−0,538/HOLD+1,117%). Aucunéchantillonexclu,
8mesurés+8chauffes. Compression/décompressions natives croissantes documentées ;
cause thermiquenonmesurée. Donc signal encourageant, pasde+4,05%causalpromis.
Preuves AR-independent-analysis.{json,md}. AR192KioSwapout ; GPU1à12:49UTC
192KioSwapout/237,72MioSwapin depuisancre, seuils32/256Miorespectés.

Audit adaptation (read-only pendantchronos) : flags/cheminsAR-B1/MTP-B2/DF-B2
corrects, aucune copie supplémentaire de poids ; duplicationdesfds/refsMLX/
notificationCV etchaîneMLXsupplémentaire ont un coût. Readiness photographiée
une fois avant construction/async : des lectures peuvent finir entretemps,
splitpeutalorscoûtersansmasquage.9,05ms historiques sont~0,338ms parlot éligible,
non9ms parvague. W2 est actuellement construit aprèsjoin ; anticipation du
seulgraphe estpossible en release, mais fencedprofile déclencheeval et exige
l'ancienplacement. Rapports adaptation-cpu-overlap-review.md et audit-adaptation.md.
Aucunchangementduprototype pendantmesures ; diagnosticnaturelciblé àpréparer
pourqualifier fenêtres perdues/coûtsCPU, avecperturbationduprofileurexplicite.

- 45-Q/R processus cold-pilot128-DF-3-B : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-pilot128-DF-3-B-plan-result.json.

**F02 inspection cold-pilot128-DF-3-B : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-pilot128-DF-3-B/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-pilot128-DF-4-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/plans/cold-pilot128-DF-4-A-plan-result.json.

**F02 inspection cold-pilot128-DF-4-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/runs/cold-pilot128-DF-4-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

COLD-READY-01-GPU1 — campagneP1 terminée :18processusbenchmark inspectés,6qualités,
contrôleur6685joint exit0, checkpointcompleted_all_planned_runs_not_gain. Rehash
738sources+3binairesconforme avant toutchangement, reçuall-modes-source-recheck.json.
Décodebrut AR11,20989→11,66398(+4,05%),MTP11,43837→11,86531(+3,73%),
DF12,19762→12,31269(+0,94%). BvsAinitial+1,53/+4,70/+1,49% ; dériveAfin/Adébut
−4,74/+1,88/+1,08%. Préfillbrut+0,255/+4,193/+1,258%. Pasd'additionentre modes,
pasde+4%ARcausalpromis ni d'objectif15tok/satteint. Tous échantillons conservés,
mêmesacceptances/tokens. Statut **prometteur conservé**, flagdefaultOFF enattente
dudernierauditprofilé ; pasd'appinstallée/publication.

COLD-READY-DIAG-01 — préenregistrement avant application du patchdiagnostic.
Motif nouveau : demandeutilisateur d'auditadaptation, absencemesurenaturelle du
moment oùla fenêtreI/Oexpire. P1qualifié/mesuré figé, archiver les sourcesavant
édition. Ajouter uniquement des spans cfg(test) au fill_ready (begin/wait/build/
submit/finish) et2snapshotsreadiness aprèsconstruction/aprèssoumission ; aucune
modification de décision, aucun retardartificiel, erreursdiagnostic explicites
sanschangerforward. L'erreuravantfinish laisse outerstatusincomplete, ne pas
la compter commeéchantillonvalide. Duréessnapshotsmesurées ; leurcoût et le
profileur peuventaugmenterlesfenêtresexpirées : pasde fréquence releaseexacte.
Aprèsasync allready ne prouvepas absenceGPUoverlap (GPUpeutavoirtravaillépendant
l'appel). Avantasync allready signifieI/Ofinieaupointobservé, danscetteinstrumentation.

Réutiliser qwen4::profile::flash_detailed_profile_preserves_full_outputs_and_states,
KINDnatural, ARMAIN128tokens,6phases (chauffe,contrôleavant,3traces,contrôleaprès),
states/logits/Tokenscomparés parharnais existant. C'est le plus petit mode naturel
existant sansrétentiondestages horschauffe ; pas denouveaumodeinventé. Pasdefenced,
MTP/DF nonreprofilés pourcecribleB1. Même3Gio/4readers/flagsP1 etancreGPU1, pasde
réancre ; constructionbinairetestdiagnosticdistinct, codeCLIchronométréconservé.
Format/lint/build etcontrôlesCPUaffectés avantGPU ; analyserbijectionspans/durées/
statuts/compteurs/cohortes sans transformerceprofil enbenchmarkgain. Vérification
formelle despointsMLX/Metal/concurrence reste nonacquise, pasdenouveauKani lourd
aprèsl'incident ; harnaisCPUpartitioninchangé etlimitesconservées.

- 45-Q/R processus cold-diagnostic-ar-main : **failed_or_interrupted**, joint=True ; docs/measurements/post-p08-cold-ready-20261101/quality/cold-diagnostic-ar-main-plan-result.json.

COLD-READY-DIAG-01 admission : bloquée avantPIDmodèle par gardeSwapins, aucun
GPU lancé ; preuve quality/cold-diagnostic-ar-main-plan-result.json. Les18mesures
P1étaient terminées sousleursgardes (derniermaximumSwapin261734400B<256Mio).
Aprèsla campagne, le compteurglobal dépasse256Mio ; écrituresnouvelles0,5Mio,
disponible~16,7Go. Ce blocage ne rendpasrétroactivement invalides lesmesuresP1.

Amendement explicitementautorisé : « Oui, lectures swap limitées à 1 Gio ».
Mêméancre9fdf6028…/mêmescompteursinitiaux, plafondglobalSwapin1073741824B,
Swapout33554432B inchangé ; autresgardes, notammentdelta parprocessus256Mio,
secteur/RSS/footprint/concurrence/margemémoire conservées. Anciennepolitique et
anciensrapports immuables. Créer un petit adaptateurdiagnostic +amendementJSON,
les inclure dansidentitégelée ; valider autorisation/identités/caps/refusavant
relanceadmission. Pasderéancre, aucun changementdefault/app/publication.
Directiveutilisateur reçue : poursuivre **seul**, aucunnouveausubagent ; tous
anciensagents terminés. Diagnostic build72s/clippystrict5,90s/fmtcheckpassent.

COLD-READY-DIAG-01 amendement prêt : gpu-diagnostic-runner.py réutilise GPU1/F02,
valide l'autorisation/mêméancre/hashanciennepolitique et ne relève que le plafond
cumulatifSwapin.2caspositifs+27refusCPU passent, Ruff/py_compile/fmt/YAML/diffcheck
OK ; CrossHairtentéabsent, aucune preuveformelle annoncée. Nouvelleidentité
identity-diagnostic-amended.json, planamendeddistinctpréservantrefusinitial ;
binaire9adf5831…11200656B. Aucune modificationdeCLIchronométrée, flagdefaultOFF.
Lancementdudiagnosticnaturel128ARMAIN,6phases ; résultats attendus dans
`diagnostic-ar-main/`, tokens/logits/étatscomparés. Décomptewindowexpirée ne sera
pasassimiléàduGPUidle sans timestampsGPUcorrespondants.

- 45-Q/R processus cold-diagnostic-ar-main-amended : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-cold-ready-20261101/quality/cold-diagnostic-ar-main-amended-plan-result.json.

COLD-READY-DIAG-01 terminé : 1 test physique passé, six phases complètes,
115,62 s natifs / 116,33 s superviseur, PID joint. Chaque phase rapporte
128 tokens identiques et 248320 logits avec états cible bit à bit identiques ;
validation externe du golden et analyse des traces encore en cours. Aucune
nouvelle écriture swap pendant ce diagnostic ; depuis l'ancre GPU1, maximum
524288 B écrits et 344129536 B lus, dans les plafonds autorisés. Aucun nouveau
chronométrage de gain. L'analyse préenregistrée ajoute un parseur local minimal,
avec refus des traces incomplètes, contrôle des parents/durées/comptages et
auto-tests adversariaux ; ne pas confondre ses intervalles CPU avec le GPU idle.

COLD-READY-DIAG-01 — **diagnostic terminé et validé dans sa portée**, aucun gain
de débit attribué à ce profil. Six phases conformes au golden externe MAIN
(128 IDs/hash/texte) ; logits et états finaux bit à bit identiques entre phases,
248320 logits finis et >100 buffers d'état non vides. Le contrôle indépendant
des états à chacun des 128 pas n'est pas revendiqué. Toutes les 1258570 entrées
des six traces sont analysées, sans suppression de lot incomplet. Rehash des
137 sources et trois binaires conforme ; l'ajout CI ultérieur ne change que
les contrôles du nouvel analyseur, pas le binaire mesuré.

Décode : 9782 lots éligibles, 9516 scindés. 705/9516 (7,41 %) déjà tous prêts
avant soumission W1 ; 1843 (19,37 %) terminent pendant l'appel, groupe ambigu ;
6968 (73,22 %) encore partiels après async_eval. Préfill : 7012 lots / 6911
splits, respectivement 4,38 / 19,24 / 76,37 %. Le mécanisme est bien exécuté ;
pas de fallback permanent trouvé. Ces proportions instrumentées ne sont pas
des taux exacts release ni une preuve de recouvrement physique GPU.

Temps hôte decode en ms/transition : begin0,357, attente2prêts8,542,
constructionW1 0,717, soumissionW1 1,495, snapshots0,023, join5,724 ; total
fill_ready inclusif16,961, non additionnable à ses enfants. La construction
W2 instrumentée vaut0,533ms ; son chevauchement optimiste avec join, somme des
minima par lot, vaut0,395ms (~0,47 % conditionnel). Éviter les soumissions déjà
tardives représente0,105ms pour ce poste seul (~0,12 %), avec risque de perdre
le gain en reconstruisant un graphe. Tout begin0,357ms est un plafond artificiel
pour le lecteur, non un surcoût différentiel stock. W2 anticipé reste une piste
non implémentée ; le mode fenced évalue implicitement les étapes et doit garder
le placement après join. Aucun de ces nombres ne résout les12msP08 à lui seul.

Perturbation : traces87,490ms/transition vs contrôles85,369 (+2,49 %), dérive
contrôleavant/après+1,98 % en temps. Pas de captureGPU corrélée ; join n'est pas
du NAND critique pur. Pas de nouveau test MTP/DF dans ce diagnostic AR.

Analyseur : 5 cas positifs +18 refus, 2 contrôles intégration erreur/préservation,
mutation de monotonie détectée ; Ruffformat/lint, py_compile, YAML/diffcheck OK.
Premier lint6C408 corrigé. CrossHair tenté absent, aucune preuve formelle nouvelle ;
limites Kani/CBMC P1 conservées, aucun proveur lourd relancé. Workflow PR/push main
complété ; aucun run PR retourné par GitHub pour SHA base7978fce, code local non
publié donc aucune CI distante correspondante. Résultats et commandes :
`docs/measurements/post-p08-cold-ready-20261101/diagnostic-conclusion.md`,
`diagnostic-analysis.json`, `diagnostic-analysis-verification.json`.

Décision P1 après audit : **prometteur conservé, default OFF** ; qualité passée,
débit brut +4,05 % AR / +3,73 % MTP / +0,94 % DF, sans transformer ces signaux
en gain causal fixe ni gommer DF HOLD−0,66 %. Aucun nouveau candidat runtime
introduit ici, aucun test en cours, aucune app remplacée/publication/push.

## COLD-READY-P2 — corrections du diagnostic, 1 novembre 2026

**Préenregistré, en cours.** Demande utilisateur : « fix tout ce que t'as trouvé
et si ça marche bien tu met dans le moteur ». Nouveau motif : mesures DIAG-01
(W2 construit après join ; 7,41 % des splits decode déjà complets avant async).
Archiver les sources du diagnostic avant édition. Aucun nouveau kernel ni
retrait de propriétaires/FD ; le coût begin de0,357ms n'est pas identifié comme
un défaut corrigeable et ne justifie pas un changement de durée de vie.

Correction combinée minimale : construire W2 lazy après W1 et avant finish,
sans l'évaluer avant réussite des lectures ; garder W2 après finish en profil
fenced. Revérifier readiness avant async W1 ; si tout est prêt, conserver W1
déjà construit mais différer son évaluation au graphe final, sans reconstruire
la cohorte. Même partition/ordre canonique/slots/budget3Gio, pas de nouvelle
option publique. Compteurs et injections de test pour queue encore retenue,
queue devenue complète, échec après préparation W2 et profil fenced.

Qualification : parité composant B1/B2/doublons/fallbacks, vérification W2 lazy
avec un job retenu, erreurs/reprise, oracle indépendant, paire, MTP et DFlash.
Fmt/Clippy strict/build MLX-chat et tests CPU pertinents. Tentative Kani ciblée
sur le chemin Rust réel, sans stub MLX ni nouveau harnais partition lourd ;
processus borné en temps/mémoire, unsupported explicite. Pas de proveur/build
pendant GPU. CI à adapter seulement aux contrôles touchés.

Débit après qualité : crible AR128 sur MAIN/HOLD, mêmes deux chauffes/processus,
ordre S/P/C/C/P/S : S=stock COLD_READY0 nouveau CLI, P=P1 gelé COLD_READY1,
C=P2 COLD_READY1 nouveau CLI. Six processus pour isoler l'ajustement et le
gain total sans répéter l'ancienne campagne entière. Si signal favorable,
MTP et DF en S/C/C/S128 sur les mêmes prompts ; toutes sorties/counters gardés,
inspection externe avant toute conclusion. Aucun seuil artificiel de +1 % ;
petits gains admis selon règles assouplies existantes, avec contrastes par prompt,
bras et dérive des contrôles. Si régression ou ambiguïté, auditer avant retrait,
isoler uniquement le correctif concerné et préenregistrer ce complément.

Même ancre GPU1, cumul32Mio Swapout/1Gio Swapin autorisés, garde256Mio par
processus, secteur/marge/footprint/concurrence conservés. Aucun réancrage.
Une intégration dans le moteur local est maintenant autorisée si les contrôles
sont favorables ; app installée et publication hors périmètre.

COLD-READY-P2 qualification : Clippy strict passe, build libtest71s/CLI55,47s,
205 tests ordinaires passés/191 ignorés. Sept sélections physiques passées :
nouveaux6cas (deferred2/fenced2/erreuraprèsW2+reprise), composant48cas,
erreuraprèsW1/reprise, oracle indépendant, paire, MTP et DFlash. Aucun nouveau
Swapout ; cumulGPU1 524288Bécrits/529776640Blus. Binairetest e3aafe19…,
CLI6956744e… ; harnais cfg(kani) seul ajouté après build, absent du binaire
normal. Tous processus joints. Rapports dans post-p08-cold-ready-20261101/p2/quality.

Kani : première tentative bloquée avant spawn (RLIMIT_AS refusée par macOS),
seconde bornée au groupe512MioRSS/30s arrêtée après3,70s, dernierRSS541671424B,
avant verdict. Harnais réel actual_cold_ready_refinement_entry avec choix
symbolique des chemins, aucun stub ; propriété non vérifiée, pas de relance
lourde. Logs kani*. Analyseur campagne :14acceptations/8refus et3contrôles des
bornes swap passent, garde globale1Gio vs256Mio parprocessus distinguée.

P2-MUT — préenregistrement de vérification ciblée : désactiver temporairement
la préparation W2 dans le seul libtest, construire un binaire jetable puis
restaurer exactement la source P2. Le test composant doit refuser « W2 was not
prepared before join » ; le résultat attendu est un échec, jamais une parité.
Pas de benchmark du mutant, aucune modification du CLI P2 gelé. Vérifier le
hash restauré avant de préparer les identités de la campagne de vitesse.

P2-MUT terminé : le mutant échoue exactement sur « W2 was not prepared before
join » (0passé/1échec attendu, exit101), processus joint,0nouveauSwapout.
Source P2 restaurée hash a930629c… ; même test repassé sur le binaire P2 original
e3aafe19… dans cold-p2-restored-component. CBMC sur le vrai pont C++ renommé
tente mlxl3_disk_batch_ready et échoue en parsing libc++ (exit6,0,14s) ; aucune
obligation prouvée. CrossHair absent. Ces limites restent séparées des tests.

P2 vitesse prête : 760 sources figées et identités S/P/C,14plans précontrôlés,
nouveau CLI6956744e… et P1gelé42dd7456… ; registre p2/manifest.json. Le binaire
mutant est isolé et ne participe à aucun chrono. Démarrer le crible AR S/P/C/C/P/S
seul ; MTP/DF restent conditionnels à son analyse. Une source test cfg(kani)
n'affecte pas les binaires normaux ; l'archive et les identités la distinguent.

- 45-Q/R processus cold-p2-quality-refinements : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-cold-ready-20261101/p2/quality/cold-p2-quality-refinements-plan-result.json.

- 45-Q/R processus cold-p2-quality-component : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/quality/cold-p2-quality-component-plan-result.json.

- 45-Q/R processus cold-p2-quality-failure : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/quality/cold-p2-quality-failure-plan-result.json.

- 45-Q/R processus cold-p2-quality-oracle : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/quality/cold-p2-quality-oracle-plan-result.json.

- 45-Q/R processus cold-p2-quality-pair : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/quality/cold-p2-quality-pair-plan-result.json.

- 45-Q/R processus cold-p2-quality-mtp : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/quality/cold-p2-quality-mtp-plan-result.json.

- 45-Q/R processus cold-p2-quality-dflash : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/quality/cold-p2-quality-dflash-plan-result.json.

- 45-Q/R processus cold-p2-placement-mutant : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-cold-ready-20261101/p2/quality/cold-p2-placement-mutant-plan-result.json.

- 45-Q/R processus cold-p2-restored-component : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-cold-ready-20261101/p2/quality/cold-p2-restored-component-plan-result.json.

- 45-Q/R processus cold-p2-AR-1-S : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/plans/cold-p2-AR-1-S-plan-result.json.

**F02 inspection cold-p2-AR-1-S : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/runs/cold-p2-AR-1-S/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-p2-AR-2-P : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/plans/cold-p2-AR-2-P-plan-result.json.

**F02 inspection cold-p2-AR-2-P : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/runs/cold-p2-AR-2-P/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-p2-AR-3-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/plans/cold-p2-AR-3-C-plan-result.json.

**F02 inspection cold-p2-AR-3-C : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/runs/cold-p2-AR-3-C/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-p2-AR-4-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/plans/cold-p2-AR-4-C-plan-result.json.

**F02 inspection cold-p2-AR-4-C : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/runs/cold-p2-AR-4-C/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-p2-AR-5-P : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/plans/cold-p2-AR-5-P-plan-result.json.

**F02 inspection cold-p2-AR-5-P : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/runs/cold-p2-AR-5-P/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-p2-AR-6-S : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/plans/cold-p2-AR-6-S-plan-result.json.

**F02 inspection cold-p2-AR-6-S : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/runs/cold-p2-AR-6-S/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

COLD-READY-P2 AR terminé : six processus inspectés/joints. Décode S11,361152,
P1=11,617946, P2=11,513654tok/s ; P2/P1−0,8977%, P2/S+1,3423% brut.
Préfill S11,064090/P1=11,329353/P2=11,087633tok/s ; P2/P1−2,1336%.
Dérive des témoins et compression conservées ; AR-result.json. Pas de promotion
P2 combiné ni lancement des huit chronos MTP/DF conditionnels. Correction
numérique passée ; efficacité comparative non confirmée.

COLD-READY-P2-ABL — préenregistrement avant modification : demande utilisateur
« t'as pas flop un truc ? ». Audit : même après I/O terminée, async W1 peut
recouvrir le CPU construisant W2/merge/shared ; appeler cette soumission inutile
était trop fort. Préparation W2 peut aussi déplacer de petites allocations et
modifier les contentions ; ce ne sont pas des économies garanties. Isoler les
mécanismes avant tout retrait. Deux constantes privées de compilation, aucune
nouvelle option publique : U=préparation W2 seule (sans snapshot additionnel en
release), D=différer W1 seul (W2 reste après join). P=ancien P1 gelé. Archiver P2.

Construire CLI/libtest distincts U et D ; mêmes tests composant/fenced/deferred
selon mécanisme, oracle/paire/MTP/DF, erreurs et invariants lazy. Les tests lisent
les constantes de politique pour choisir les attentes applicables ; oracle
numérique externe inchangé. Ancien mutant prepare_rest=false contre politique
préparationtrue reste détecté. La sûreté MLX/Metal demeure hors preuveKani/CBMC,
ne pas répéter le solveur partition ni annoncer une preuve par compilation.
CribleAR128 P/U/D/D/U/P, MAIN/HOLD et deux chauffes/processus identiques. Pas de
stock répété ici : la question nouvelle est l'écart au prototype P1. Toute
extension MTP/DF vitesse ou activation attend ce résultat et son audit.
Même ancre/gardes32Mioécritures/1Giolectures ; nouvelles identités et sources
archivées par variante, aucune modification pendant chrono. Aucun ancien
résultat effacé ni remesuré silencieusement.

P2-ABL incident mémoire avant tout test GPU : après les builds U/D, cumul
GPU1 observé40,046875Mio Swapout /729,75Mio Swapin ; garde32Mio dépassée,
aucun GPU actif au constat, attribution système non déterminée. Anciens chronos
P2 terminés sous32Mio conservés. Incident swap-incident-40mib.json.

P2-ABL amendement explicite utilisateur : « Oui, plafond total de64Mio ».
Même ancre GPU1 et incident inclus, plafond total64Mioécrits/1Giolus ;
parprocessus32Mioécrits/256Miolus, autres gardes inchangées. Préenregistrer
l'adaptation du contrôleur et inspecteur avec tests frontières/refus, archiver
les plans32Mio non exécutés, puis qualifier U/D avant cribleAR P/U/D/D/U/P.
Aucun réancrage, aucune modification des politiques ou résultats historiques.

P2-ABL prêt64Mio : contrôleur2caspositifs/33refus, inspecteur6positifs/4refus,
bornesswap1positif/2refus. Défauts des premiers selftests corrigés (chemin
dépendance de copie, résolution symlink tempfile) ; aucun lancement GPU avant
leur réussite. Fmt/lint/py_compile/YAML passent, CrossHair absent. U et D
ordinaires205passés/191ignorés chacun, limites Kani/CBMC conservées. Précontrôle
initial via Python système3.9 incompatible, corrigé par venv3.12 preregistré ;
six précontrôles réussis. Identités/archives séparées et aucun GPU actif.

- 45-Q/R processus cold-abl-quality-U-refinements : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/quality/cold-abl-quality-U-refinements-plan-result.json.

- 45-Q/R processus cold-abl-quality-U-component : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/quality/cold-abl-quality-U-component-plan-result.json.

- 45-Q/R processus cold-abl-quality-U-failure : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/quality/cold-abl-quality-U-failure-plan-result.json.

- 45-Q/R processus cold-abl-quality-U-oracle : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/quality/cold-abl-quality-U-oracle-plan-result.json.

- 45-Q/R processus cold-abl-quality-U-pair : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/quality/cold-abl-quality-U-pair-plan-result.json.

- 45-Q/R processus cold-abl-quality-U-mtp : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/quality/cold-abl-quality-U-mtp-plan-result.json.

- 45-Q/R processus cold-abl-quality-U-dflash : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/quality/cold-abl-quality-U-dflash-plan-result.json.

- 45-Q/R processus cold-abl-quality-D-refinements : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/quality/cold-abl-quality-D-refinements-plan-result.json.

- 45-Q/R processus cold-abl-quality-D-component : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/quality/cold-abl-quality-D-component-plan-result.json.

- 45-Q/R processus cold-abl-quality-D-failure : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/quality/cold-abl-quality-D-failure-plan-result.json.

- 45-Q/R processus cold-abl-quality-D-oracle : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/quality/cold-abl-quality-D-oracle-plan-result.json.

- 45-Q/R processus cold-abl-quality-D-pair : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/quality/cold-abl-quality-D-pair-plan-result.json.

- 45-Q/R processus cold-abl-quality-D-mtp : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/quality/cold-abl-quality-D-mtp-plan-result.json.

- 45-Q/R processus cold-abl-quality-D-dflash : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/quality/cold-abl-quality-D-dflash-plan-result.json.

P2-ABL qualité : 14/14 sélections GPU passées U/D, composant et erreurs/reprise, oracle, paire, MTP, DFlash36préfixes ; parité logits/états/captures byteexact. Tous processus joints,0nouveauSwapout, cumul40,046875Mio. Début cribleAR préenregistré P/U/D/D/U/P ; seules les vitesses restent à valider.

- 45-Q/R processus cold-abl-AR-1-P : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/plans/cold-abl-AR-1-P-plan-result.json.

**F02 inspection cold-abl-AR-1-P : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/runs/cold-abl-AR-1-P/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-abl-AR-2-U : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/plans/cold-abl-AR-2-U-plan-result.json.

**F02 inspection cold-abl-AR-2-U : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/runs/cold-abl-AR-2-U/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-abl-AR-3-D : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/plans/cold-abl-AR-3-D-plan-result.json.

**F02 inspection cold-abl-AR-3-D : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/runs/cold-abl-AR-3-D/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-abl-AR-4-D : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/plans/cold-abl-AR-4-D-plan-result.json.

**F02 inspection cold-abl-AR-4-D : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/runs/cold-abl-AR-4-D/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-abl-AR-5-U : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/plans/cold-abl-AR-5-U-plan-result.json.

**F02 inspection cold-abl-AR-5-U : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/runs/cold-abl-AR-5-U/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-abl-AR-6-P : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/plans/cold-abl-AR-6-P-plan-result.json.

**F02 inspection cold-abl-AR-6-P : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/ablation/runs/cold-abl-AR-6-P/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

P2-ABL AR terminé : P11,381849/U11,619700/D11,641437tok/s ; U/P+2,0897%,
D/P+2,2807% bruts. Préfill U/P−0,1414%,D/P−0,6136%. TémoinMAIN−0,416%decode,
HOLD−7,627% ; ne pas présenter ces écarts comme gains causaux établis.
14qualités et6chronos passés/joints,0nouveauSwapout. Sources/bins/rapports
conservés. U abandonné comme candidat selon demande utilisateur ; non effacé
des archives. D retenu pour extension, seulement0,187%decode devant U et
préfill0,473% inférieur ; choix orientédecode, pas supériorité universelle.

P2-D-FINAL — préenregistrement MTP/DF demandé par utilisateur avant tests :
D seul (source actuelle/binaire59637139…), P=P1gelé, S=stockflag0 mêmebinaireD.
Ordre S/P/D/D/P/S pour chaque mode, mêmes MAIN/HOLD87/82 et128sorties, deux
chauffes/processus. D qualité14sélections déjà passée, pas de répétition inutile.
Objectif distinguer amélioration globale S/D et effet incrémental P/D ;
acceptance/texte/logits/counters selon contrôles existants. Aucune promesse de
boost ni activation avant analyse ; mêmes ancre64Mio/1Gio et autres gardes.
Contrôleur/inspecteur adapté aux seules formes de plan MTP/DF, régressions
d’admission avant gel. Ne pas lancer les anciens plans P2combiné.

P2-FINAL révision avant tout chrono : utilisateur précise de tenir compte
du decode ET prefill. Choix corrigé U, D abandonné comme candidat. U11,6197
vsD11,6414tok/s decode (−0,187%), mais prefill11,2539vs11,2007 (+0,475%) ;
comparer aussi durée complète prefill+127transitions. U/D sont très proches :
sélection pratique, pas preuve de supériorité. Aucun chrono D-final lancé,
préparation du plan interrompue sur nom d’argument (CLI positionnelle).
Protocole final devient S/P/U/U/P/S pour MTP et DF. S=Uflag0, P=P1gelé,
U=binaireb0e58c31…/sourcesarchiveU. Restaurer exactement sourceU (deuxconstantes
seules), mêmes14qualités déjà passées. Ancienne décisionD reste historique.

P2-U-FINAL contrôles prêts :12admissions/8refus etbornesSwap passent, Ruff/fmt/py_compile/YAML passent. Temps complet AR agrégé quatre requêtes U73,752824s vsD73,813878s (écart0,083%, non significatif garanti), P74,623959s dérivant. SourcesU restaurées exactement, identitésS/P/U gelées ; 12plans MTP/DF précontrôlés.

- 45-Q/R processus cold-final-MTP-1-S : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/plans/cold-final-MTP-1-S-plan-result.json.

**F02 inspection cold-final-MTP-1-S : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/runs/cold-final-MTP-1-S/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-final-MTP-2-P : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/plans/cold-final-MTP-2-P-plan-result.json.

**F02 inspection cold-final-MTP-2-P : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/runs/cold-final-MTP-2-P/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-final-MTP-3-U : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/plans/cold-final-MTP-3-U-plan-result.json.

**F02 inspection cold-final-MTP-3-U : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/runs/cold-final-MTP-3-U/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-final-MTP-4-U : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/plans/cold-final-MTP-4-U-plan-result.json.

**F02 inspection cold-final-MTP-4-U : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/runs/cold-final-MTP-4-U/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-final-MTP-5-P : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/plans/cold-final-MTP-5-P-plan-result.json.

**F02 inspection cold-final-MTP-5-P : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/runs/cold-final-MTP-5-P/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-final-MTP-6-S : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/plans/cold-final-MTP-6-S-plan-result.json.

**F02 inspection cold-final-MTP-6-S : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/runs/cold-final-MTP-6-S/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

P2-U-FINAL MTP terminé6/6 inspectés/joints. Stock11,502368/P1=11,555652/U11,663897tok/s ; U/S+1,4043%decode, préfill10,546671→10,571387(+0,2343%), somme quatre durées76,212843→75,526297s(−0,9008%). U/P1+0,9367%decode,+0,9376%préfill. Signal brut avec dispersion parprompt ; aucune divergence texte/acceptance. MTP-result.json. DFlash6plans en cours, pas encore de décision intégration.

- 45-Q/R processus cold-final-DF-1-S : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/plans/cold-final-DF-1-S-plan-result.json.

**F02 inspection cold-final-DF-1-S : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/runs/cold-final-DF-1-S/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-final-DF-2-P : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/plans/cold-final-DF-2-P-plan-result.json.

**F02 inspection cold-final-DF-2-P : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/runs/cold-final-DF-2-P/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-final-DF-3-U : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/plans/cold-final-DF-3-U-plan-result.json.

**F02 inspection cold-final-DF-3-U : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/runs/cold-final-DF-3-U/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-final-DF-4-U : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/plans/cold-final-DF-4-U-plan-result.json.

**F02 inspection cold-final-DF-4-U : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/runs/cold-final-DF-4-U/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-final-DF-5-P : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/plans/cold-final-DF-5-P-plan-result.json.

**F02 inspection cold-final-DF-5-P : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/runs/cold-final-DF-5-P/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-final-DF-6-S : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/plans/cold-final-DF-6-S-plan-result.json.

**F02 inspection cold-final-DF-6-S : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/finalist/runs/cold-final-DF-6-S/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

P2-U-FINAL terminé12/12. DFlash S12,161812/P1=12,322499/U12,488118tok/s ;
U/S+2,6830%decode,+3,1265%préfill ; tempscomplet73,532850→71,478476s
(−2,7938%). U/P1+1,3440%decode,+0,7419%préfill. MAIN/HOLD tous deux
améliorés vsstockDF. MTPHOLD préfill−1,37%, tempscomplet quasiégal(+0,004%) ;
MTPgain global porté parMAIN, ne pas annoncer chaque métrique gagnante partout.
DériveDF stockdecode+2,06/+1,52% ; résultats bruts, pas garantie d’un gain fixe.
Tous textes/counters identiques. p2/finalist/results.json.

P2-U-INTEGRATION — avant édition/contrôle : conserver U, retirer le code
de sélection D abandonné et les deux constantes d’ablation ; garder W1async,
W2lazyavantjoin sauf fenced et tous drains/propriétaires. Activer COLD_READY
par défaut local (optout0 conservé). Pas de nouveau kernel/cache ;3Gio.
Valider le chargement réel sans variable COLD_READY avec le test composant
existant (ancien binaireUdefault0 doit échouer sur précondition, nouveau doit
passer), puis sept sélections qualité affectées sur nouveau libtest. Tests
CPU/fmt/Clippy/buildMLX-chat. Contrôle ARstock/ON/ON/stock128 sur MAIN/HOLD,
source finalegelée, pour ne pas inférer le gainAR depuis la dérive P1.
MTP/DFdébit précédents qualifient U ; parité finale vérifiera nettoyage/default,
aucune addition des gains. Même ancre64Mio/1Gioplusgardes. Build/proveurs hors
GPU. Kani réel encore borné30s/512Mio sans solverpartition ; verdictmanquant
reste explicite. App installée/publication hors périmètre.

P2-U-INTEGRATION CPU : Clippy strict passe ; Kani réel arrêté3,57s à538214400B RSSgroupe avantverdict, nonpreuve ; aucunGPUconcurrent. Buildrelease libtest73s f686d64a…/CLI57,42s 09db0413… . Fmt/lint/py_compile/YAML/diffcheck et inspecteur4positifs/4refus+bornes passent. Initialement cargo fmt pointait native/Cargo.toml absent ; relance racine correcte passée. Sourcesfinales archivées et identités figées ; quatre plansAR précontrôlés.

- 45-Q/R processus cold-integrated-previous-default-rejected : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/quality/previous-default-plan-result.json.

- 45-Q/R processus cold-integrated-quality-refinements : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/quality/cold-integrated-quality-refinements-plan-result.json.

- 45-Q/R processus cold-integrated-quality-component : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/quality/cold-integrated-quality-component-plan-result.json.

- 45-Q/R processus cold-integrated-quality-failure : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/quality/cold-integrated-quality-failure-plan-result.json.

- 45-Q/R processus cold-integrated-quality-oracle : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/quality/cold-integrated-quality-oracle-plan-result.json.

- 45-Q/R processus cold-integrated-quality-pair : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/quality/cold-integrated-quality-pair-plan-result.json.

- 45-Q/R processus cold-integrated-quality-mtp : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/quality/cold-integrated-quality-mtp-plan-result.json.

- 45-Q/R processus cold-integrated-quality-dflash : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/quality/cold-integrated-quality-dflash-plan-result.json.

P2-U-INTEGRATION qualitéGPU7/7 passe. Ancien binaireUdefault0 refuse le test composant sansflag avecexit101attendu ; même entrée sur nouveau binairedefault1 passe, puis composant/fenced/completion/erreurs/reprise/oracle/paire/MTP/DFlash qualifiés. Début AR S/U/U/S, aucune divergence connue.

- 45-Q/R processus cold-integrated-AR-1-S : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/plans/cold-integrated-AR-1-S-plan-result.json.

**F02 inspection cold-integrated-AR-1-S : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/runs/cold-integrated-AR-1-S/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-integrated-AR-2-U : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/plans/cold-integrated-AR-2-U-plan-result.json.

**F02 inspection cold-integrated-AR-2-U : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/runs/cold-integrated-AR-2-U/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

P2-U-INTEGRATION AR interrompu pour contamination identifiée : git fetch
demandé pour préparer publication/PR a déclenché maintenance détachée22178,
repack22179/pack-objects22182 (99,5%CPU,~2GoRSS). Incident attribuable ànotre
préparation Git, aucun proveur/build/modèle concurrent. S1HOLD6,2103tok/s et
U2MAIN/HOLD10,7089/10,3681 conservés, pas de gain déduit. Contrôleur21711
interrompu proprement, maintenancepropre terminéeSIGTERM ; preuvesJSON/logs.
MTP/DF terminés avantfetch restent distincts, qualitéGPU7/7 déjàterminée.
R2 préenregistrée avant relance : mêmes sources/binaires/options/ancre64Mio/1Gio,
quatre nouveauxprocessus S/U/U/S MAIN/HOLD128, deuxchauffes identiques ;
aucuneopération Git/archivage/autretravail durantGPU, contrôle explicite absence
maintenance. Aucun résultat ancien effacé/exclu silencieusement, aucunequalité
répétée nonaffectée. gitfetch futur avec maintenance.auto=false et gc.auto=0.

- 45-Q/R processus cold-integrated-AR-3-U : **failed_or_interrupted**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/plans/cold-integrated-AR-3-U-plan-result.json.

- 45-Q/R processus cold-integrated-r2-AR-1-S : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/r2/plans/cold-integrated-r2-AR-1-S-plan-result.json.

**F02 inspection cold-integrated-r2-AR-1-S : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/r2/runs/cold-integrated-r2-AR-1-S/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-integrated-r2-AR-2-U : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/r2/plans/cold-integrated-r2-AR-2-U-plan-result.json.

**F02 inspection cold-integrated-r2-AR-2-U : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/r2/runs/cold-integrated-r2-AR-2-U/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-integrated-r2-AR-3-U : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/r2/plans/cold-integrated-r2-AR-3-U-plan-result.json.

**F02 inspection cold-integrated-r2-AR-3-U : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/r2/runs/cold-integrated-r2-AR-3-U/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus cold-integrated-r2-AR-4-S : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/r2/plans/cold-integrated-r2-AR-4-S-plan-result.json.

**F02 inspection cold-integrated-r2-AR-4-S : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-cold-ready-20261101/p2/integration/r2/runs/cold-integrated-r2-AR-4-S/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

P2-U-INTEGRATION R2 terminée4/4, tousprocessusjoints. Binairefinal09db0413…
Stock11.719551→U11.883890tok/s (+1.4023%),
préfill11.282039→11.478059tok/s (+1.7375%),
tempscomplet73.305496→72.194434s (-1.5157%).
TémoinsdecodeMAIN−3,59%/HOLD−1,93% : gain brut modeste, non garantie fixe.
Aucuneélimination d’un échantillonR2 ; R1contaminéeGit séparée conservée.
Qualitéfinale7/7 etactivationpardéfaut vérifiée, CPU205/191ignorés ; défautON
retenu local, optoutMLXL3_SSD_COLD_READY=0. D abandonné/retiré, Uconservé.
MTP/DFvitesses mesurées surUavantnettoyage(defaultOFF avecflag1), étatsparité
revalidés surcodefinal ; ne pas appeler ces chronos mesures du binaire09db0413.
Publication/push/merge désormais explicitementautorisés parutilisateur ; aucun
encore réalisé au moment de cette clôture de campagne.

Publication autorisée : préparer commit du moteur/profilage et expériences locales déjà présentes (autres flags expérimentaux conservésOFF), scripts/tests et preuves utiles. Captures massives/telemetrie brute restent locales, inventaire explicite ; aucune suppression. Validationensemble269CPU passés/10ignorés,1266Python passés, moteurfinal205passés/191ignorés+7GPU physiques passés. Rapport docs/cold-ready-m5-20261101.md. PR61/62/63 ouvertesdraft, SHA etCI inspectés ; pas encore fusionnées, CIglobale nonverte (preuves incomplètes et Desktop61/63).
