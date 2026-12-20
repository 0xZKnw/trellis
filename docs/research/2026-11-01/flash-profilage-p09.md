# Flash · profilage P09 — 2026-11-01

[Journal du mois](../2026-11.md) · [Recherches](../README.md)

## DECODE-PROFILE-09 — nouveau profilage après intégration, 1 novembre 2026 — interrompu sur garde swap

Demande explicite : campagne nouvelle, seul sans subagents, puis corrections
locales ciblées démontrées. Référence restaurable d5a776e53425bb4d0ba61c0774c5399ae7987c06,
Cold U conservé par défaut ; aucun ancien chrono considéré comme mesure de
cette source. Relire P08 et les contrôleurs existants avant instrumentation.
Première étape préenregistrée : inventaire en lecture des chemins AR/MTP/DFlash,
couverture des observateurs, instruments disponibles et ressources actuelles.
Pas de modèle, compilation, prover ni nouveau benchmark durant cet inventaire.
La matrice physique, identités, qualité, marge mémoire, gardes et instrumentation
seront figées avant chaque essai ; journaliser les refus avant chargement.
Mesurer séparément démarrage/chargement, prefill, premier token et decode stable,
coûts superposés, longue traîne et overhead des observateurs. Aucune somme
naïve de compteurs ; distinction mesure directe/estimation/non mesuré.
Réutiliser contrôleurs/tests fiables, sans nouvelle infrastructure générique.
Aucune application utilisateur fermée ni tuée, aucune app installée remplacée.
Le profilage et ses corrections restent locaux ; pas de nouvelle publication
automatique dans cette campagne. Rapport prévu docs/decode-profile-p09-20261101.md.

P09-OBS1 préenregistrement : le chemin fill_ready conserve déjà les timings
POSIX dans la FFI après finish(), mais son événement cold_ready_batch n'en
exporte ni le mapping ni les timings. Le collecteur ne voit ainsi que les
lots synchrones de fallback : attribution SSD incomplète avec Cold U actif.
Ajouter les données existantes uniquement sous cfg(test), après jointure,
et faire valider les deux types de lots par le même analyseur. Pas de nouveau
timer, fence, copie de tensor ou changement release. Tests positifs/négatifs
du parseur, vraie qualité Cold et oracle modèle avant capture ; contrôle de
parité six phases et overhead du diagnostic durant la campagne.
Étendre le benchmark bridge existant à un fichier de prompts explicite et
consigner le temps spawn→ready ; tests processus jetables avant modèle.
La nouvelle campagne demandée utilisera une nouvelle ancre identifiée après
préparation, zéro nouvelle écriture swap et au plus256Mio lus, sans réancrage
après incident. Admission≥10,5Go stable, RSS≤10Gio, footprint≤12Go ; un seul
modèle, secteur, gardes existantes conservées. Les anciens incidents restent
dans leurs campagnes closes, aucune correction rétroactive de leurs compteurs.

P09-OBS1 contrôles : le cas synthétique exécuté sur le vrai analyseur ancien
ignore10lectures ; le corrigé en compte10. Suite Python dépendante461passés,
contrôles supplémentaires et affectés222passés ; CrossHair non installé.
Le changement Rust est exclusivement un export serde sous cfg(test), après
la jointure existante ; aucun nouvel invariant de calcul/offset ou durée de
vie GPU modifié. Le chemin Kani MLX réel était déjà non vérifié par limite
compilation/mémoire lors de P2 ; pas de nouveau proveur coûteux pour cet export,
conformément à la demande de pertinence. Sa correction est testée sur le vrai
chemin physique, sans prétendre à une preuve source. Build libtest MLX/chat
release72s ; fmt passe, Clippy en cours. Matrice CLI et étapes inscrites dans
docs/performance/general/decode-profile-p09-20261101.md avant lancement.

P09 admission trois relevés13,856/13,861/13,868Go, secteur/quiet. Nouvelle
ancre créée une fois, dans decode-profile-p09-20261101/anchor.json ; sources
et binaires figés identity.json. Clippy strict et fmt passent. Qualité physique
Cold passée2,310s, oracle indépendant passé4,802s : cinq tokens/48couches,
248320logits et reset exacts,177vagues naturelles ; zéro nouvelle écriture
swap. Aucun gain de vitesse déduit de ces tests. Début du pilote CLI AR1.

P09 AR1 terminé114,562s, processus joint,0Swapout ;4mesures après2chauffes.
MAIN11,4791/11,4708tok/s, HOLD11,3951/11,3827tok/s ; sortie128tokens conforme
aux deux hashes historiques. Chargement annoncé0,5893s, spawn→ready1,6298s
(écart inclut démarrage/checkpoint/transport, attribution détaillée non mesurée).
Pas de candidat comparé : ce sont des références actuelles, pas un nouveau gain.
Suite de la matrice préenregistrée MTP/DF/DF/MTP/AR avec contrôle croisé des
textes/hashes et compteurs après chaque processus ; modèle unique et même ancre.

P09 interruption : baseline2 MTP119,394s, baseline3 DF114,671s et baseline4
DF112,699s complets, zéroSwapout et sorties128/hash/texte identiques à AR.
Baseline5 MTP arrêtée67,420s :196608octets(192Kio) de nouveau Swapout global,
1949696octets lus cumulés. Admission16,670Go estimés ; au déclenchement,
libre132759552B,file-backed8756396032B,compresseur2173796352B. Ces compteurs
globaux ne prouvent pas quel processus a provoqué l'écriture. Garde0 respectée,
parent40938 terminé(-15)/joint ; série5 partielle conservée, série6 non lancée.
Pas de nouvelle ancre ni relance GPU automatique. Question utilisateur :
plafond P09 cumulatif32Mio incident inclus, ou libération RAM puis nouvelle
campagne zéro écriture. Les anciens64Mio/1Gio visaient l'ancre précédente.
Captures corrélées, contextes longs et corrections de performance non lancés ;
analyse CPU et clôture des preuves continuent. Aucun débit partiel promu en gain.

- 45-Q/R processus quality-cold : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/quality-plan-result.json.

- 45-Q/R processus quality-oracle : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/quality-plan-result.json.

- 45-Q/R processus baseline-1-AR : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/baseline-1-AR-plan-result.json.

- 45-Q/R processus baseline-2-MTP : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/baseline-2-MTP-plan-result.json.

- 45-Q/R processus baseline-3-DF : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/baseline-3-DF-plan-result.json.

- 45-Q/R processus baseline-4-DF : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/baseline-4-DF-plan-result.json.

- 45-Q/R processus baseline-5-MTP : **failed_or_interrupted**, joint=True ; docs/measurements/decode-profile-p09-20261101/baseline-5-MTP-plan-result.json.

P09 clôture CPU après interruption : suite pertinente complète1286passés en96,35s,
incluant le vrai CLI du benchmark avec fichier de prompts et erreurs avant spawn.
Ruff check/format et git diff --check passent. Les ensembles461/222 précédents
se recouvrent avec cette suite et ne sont pas additionnés. Rapport actualisé :
docs/performance/general/decode-profile-p09-20261101.md ; statistiques complètes dans
docs/measurements/decode-profile-p09-20261101/baseline-partial-summary.json.
Médianes MAIN/HOLD : AR11,475/11,389 ; MTP11,985/11,090 ; DFlash B2
12,463/11,919tok/s. Prefill7,824/7,292s,8,373/7,698s,8,033/7,553s.
Ce sont des références partielles, pas un boost. DFlash vérification cible
74,927/77,671ms par token émis ; CPU/GPU/SSD critique non séparés à ce stade.
La queue AR HOLD est hors des trois timers DFlash, résidu non assimilé au CPU.
Piste de code future : prefill MTP calcule encore tous les heads intermédiaires ;
pas de prototype ni plafond mesuré, ancien HEADONLY excluait ce mode.
Contrôle de clôture prévu : comparer les hashes actuels aux sources/binaires
figés de P09 et vérifier l'absence de processus possédés, sans lancer de modèle.
Captures/overhead/contextes longs/candidats restent non exécutés. Réponse au
plafond32Mio depuis la même ancre toujours attendue ; zéro nouvelle relance,
aucune publication P09, aucune app installée modifiée.

P09 reçu final CPU :131empreintes de sources figées identiques, hashes CLI et
libtest inchangés, aucun processus de campagne restant. Preuve :
docs/measurements/decode-profile-p09-20261101/final-cpu-inspection.json.
Statut demeure interrompu, sans validation complète du profilage ni gain annoncé.

P09-ATTR1 préenregistrement : adapter l'analyse temporelle P08 dans un fichier
P09 distinct, en conservant son lecteur XML et ses contrôles finis d'intervalles.
Sélectionner jusqu'à40transitions complètes couvertes, minimum16, puis calibrer
les horloges sur les lots POSIX synchrones et vérifier leur nombre/octets. Ajouter
Cold U au rapprochement indépendant de chaque lot ; son GPU peut dépendre de W1,
donc ne pas reprendre l'ancien plafond « GPU indépendant » pour ces lots.
Rapporter unions/intersections CPU/GPU/POSIX et attentes visibles, sans déduire
une causalité SSD physique. Ajouter budgets de spans inclusifs et exclusifs,
partition CPU/GPU du créneau complet et garde des traces/parités incomplètes.
Tests synthétiques positifs et données corrompues avant analyse physique ;
conserver les fenêtres/critères identiques entre modes et mesurer l'overhead.

P09-S32 préenregistrement, reprise explicitement autorisée : l'utilisateur accepte
32Mio cumulés depuis l'ancre P09, incident192Kio compris. Ancre inchangée,
lectures≤256Mio et autres gardes conservées. Mettre à jour le wrapper P09 pour
appliquer ce plafond aussi au contrôleur de capture, sans changer le défaut zéro
des anciennes captures ; tester bornes exactes, dépassement, compteurs inversés,
identité et branchement réel des deux contrôleurs. Archiver leurs sources avant
modification et figer identity-s32.json, conserver les anciennes preuves.
Répéter seulement MTP5 interrompu sous nouveau nom puis terminer AR6, avant
les captures MAIN AR/MTP/DF préenregistrées. Mesures1–4 conservées ; interruption
et délai de reprise empêchent de supposer l'absence de dérive. Tests CPU achevés
avant GPU, un seul modèle, aucune compilation ou application utilisateur tuée.

P09-S32 contrôles :116tests des contrôleurs/ancres/processus passent en53,91s,
Ruff passe. Tentative CrossHair : module absent, aucune preuve source acquise.
Anciennes sources archivées before-s32 ; identité-s32 figée avec les mêmes
binaires et ancre. Une assertion préparatoire distinguant à tort chemin relatif
et absolu a arrêté la création avant écriture ; normalisation corrigée, seuls
run.py/capture.py ont changé dans les131sources précédemment figées.

- 45-Q/R processus baseline-5-MTP-s32 : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/baseline-5-MTP-s32-plan-result.json.

P09-S32 MTP5 terminé :4mesures après2chauffes, texte/hash128tokens et compteurs MTP identiques au passage2. MAIN [12.215191567266547, 12.232941157752094]tok/s ; HOLD [11.347655876974432, 11.23027508846218]tok/s. Cumul196608B écrits/12075008B lus ; processus joint. Inspection baseline-5-MTP-s32-inspection.json. Témoin AR6 suivant, sans candidat nouveau.

- 45-Q/R processus baseline-6-AR-s32 : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/baseline-6-AR-s32-plan-result.json.

P09-S32 AR6 terminé :4mesures après2chauffes, texte/hash128tokens identiques à AR1. MAIN [11.544058806826667, 11.494845743978491]tok/s ; HOLD [11.607772454755965, 11.45045751621612]tok/s. Cumul786432B écrits/12664832B lus ; processus joint. Inspection baseline-6-AR-s32-inspection.json. Aucun modèle actif avant tests CPU ATTR1.

P09-ATTR1 contrôles :9cas synthétiques passent, dont lectures Cold/synchrones,
GPU actif/idle, budgets exclusifs, octets faux, lecture manquante, mapping faux,
parité absente, enfant hors parent, trou CPU et fenêtre trop courte.3375unions+
3375intersections finies et cas XML corrompus passent ; ce n'est pas une preuve
générale. Ruff a détecté un check=False manquant dans le test, corrigé puis vert.
Workflow PR/main étendu, aucun run distant du diff local. Baselines complètes
dans baseline-complete-summary.json ; dérive dernier/premier processus de0,03%
à1,99% selon mode/prompt, délai de reprise conservé. Début capture AR MAIN S32.

P09-ATTR2 préenregistrement : conserver ATTR1/source AR puis ajouter aux mêmes
intervalles les échantillons Time Profiler du TID d'inférence, Running ou contexte
juste avant Interrupted identifié. Séparer samples CPUactif/GPUidle, scopes et
symboles MLX ; pas de conversion du nombre/poids de samples en ms exactes.
Rapprocher time-sample/time-profile par timestamp/TID et conserver inconnus,
frames manquantes et rejets. Témoins synthétiques avant réanalyse versionnée.
Historique POSTPROFILE03 relu : retirer le premier async_eval des indices viole
l'événement précoce des routes et l'overlap ; ne pas retester ce faux raccourci.

P09-LONG préenregistrement : compléter MAIN87/HOLD82 par le prompt historique
ultra-profile-20261027/prompts/context-512.txt (ancien essai long non exécuté).
CLI release inchangé,3Gio/mêmes options,64sorties,1chauffe+2mesures dans chaque
processus AR puis MTP puis DF. Figer le texte dans prompts-long.json avant départ,
relever le vrai nombre de tokens plutôt que supposer512. Comparer les sorties,
comptes/modes/acceptation, prefill/TTFT/décode/tempscomplet et mémoire ; corpus
différent, ne pas appeler l'écart à MAIN/HOLD un effet de longueur pur. Ce sont
des références supplémentaires, pas un candidat ni un A/B d'optimisation.
Même ancre S32/gardes, aucun build/proveur/export concurrent à ces mesures.

P09-MTPHEAD préenregistrement avant code : le profil courant confirme87heads
cible dans le prefill MTP MAIN,453ms inclusifs (amont compris), contre11AR/1DF.
L'ancien HEADONLY excluait MTP. Après fin des références LONG : déplacer le
prefill MTP existant dans une méthode FlashNext réutilisée par CLI et diagnostic,
conserver reset/cancel/extend_cache/last_hidden/ordre et ne calculer les logits
qu'au dernier token quand le flag HEADS existant est actif. Aucun changement
au decode AR/MTP/DF, pas de nouveau flag ni calcul approximatif. Référence
restaurable et binaires P09 conservés. État : préparation seulement, pas d'édition
des sources figées tant qu'un GPU baseline tourne.
Qualité : comparer au vieux parcours explicite target.forward pour longueurs
1/2/7/8/9/17, logits248320 finis/byteexacts, états cibles et KVhead, continuation
MTP/compteurs, comptes de headsN→1, invalides/empty/cancel/reset/récupération.
Oracle indépendant et bridge réel MTP MAIN/HOLD avant chronos ; contrôles AR/DF
inchangés. Tenter Kani réel ciblé et borné, sans GPU, puis fmt/Clippy/build/suites
pertinentes. Matrice avant/après MTP : même binaire flag0/1, MAIN/HOLD128 et
LONG512/64,1chauffe+2mesures, ordre A-C-C-A. Mesurer prefill/TTFT/décode/temps
complet et sortie/acceptation, garder seulement un gain sans régression decode
répétée. Auditer mécanisme/fallbacks/copies/fences si décevant, avant retrait.
Pas de publication/app installée ; plafond S32 original toujours conservé.

P09 AR capture S32 terminée :six phases, parité complète interne logits/états et golden externe validées ; cible/tracer joints. Cumul 786432B écrits/60407808B lus. Durées decode par phase [('warmup', 11.172184541), ('control_before', 11.455248458), ('trace_1', 12.789492083), ('trace_2', 13.504626459), ('trace_3', 10.9880265), ('control_after', 10.532484959)]. Capture enregistrée, couverture et attribution encore à inspecter. Trace2 peut chevaucher la sauvegarde xctrace ; ne pas attribuer tout son overhead aux seuls spans. Exports bornés puis analyse, aucun modèle pendant ces opérations.

P09-ATTR1 AR qualifié sur40transitions78–117 : calage−25282ns, demi-largeur1438ns,637lots synchrones témoins ;5885lectures/7344550620B rapprochées une fois, dont1054lots Cold et637fallback. Budget instrumenté101,376ms/token, GPU modèle58,931ms ; CPU actif37,058ms dont19,869ms GPUidle. Routes33,753ms dont33,662ms GPUmodèle ; soumission25,066ms dont12,620ms CPUactif/GPUidle. Lectures POSIX∩attenteCPU∩GPUidle20,352ms/token, pas une causalité NAND. Traces/export/attribution et source exacte archivées AR-attribution/. Overhead/dérive : témoins decode11,455→10,532s, ne pas extrapoler ces ms au CLI ni annoncer un gain.

P09 MTP capture S32 terminée :six phases, parité complète interne logits/états MTP et golden externe, cible/tracer joints. Cumul 786432B écrits/62078976B lus. Decode [('warmup', 10.504913542), ('control_before', 10.489123625), ('trace_1', 12.178224792), ('trace_2', 15.698221167), ('trace_3', 10.394442583), ('control_after', 9.963247417)]. Exports/attribution suivants, pas de modèle concurrent.

P09-ATTR2 contrôles10cas passent ; AR-r2 conserve exactement les budgets ATTR1.1433samples du TID,786éligibles CPUactif/GPUidle (prédécesseurs Interrupted explicitement dérivés),491dans host_async_submit. Fonctions MLX/allocateur/driver retrouvées, pas de ms déduites des comptes. MTP attribution complète40pas87–126, calage±1730ns :102,636ms muraux/66,060ms GPUmodèle,16,875ms CPUactif/GPUidle,17,569ms bloqué/GPUidle. Fenêtre AR78–117 différente : ne pas comparer ces budgets comme un gain entre modes. Nouvelle propriété avant DF : après les trois captures, calculer aussi leur intersection de tokens couverts (minimum16), sans choisir selon la vitesse, pour comparaison homogène. Aucun essai moteur nouveau.

P09 DF capture S32 terminée :six phases, parité complète target/draft/logits et golden externe, cible/tracer joints. Cumul 786432B écrits/65421312B lus. Decode [('warmup', 10.095573666), ('control_before', 10.053646666), ('trace_1', 11.624664166), ('trace_2', 12.124394792), ('trace_3', 10.08876825), ('control_after', 9.735442417)]. Exports/attribution communs suivants, pas de modèle concurrent.

P09 comparaison corrélée commune terminée :13tests de l’analyseur passent, fenêtre déterminée uniquement par couverture87–113(27tokens), exports et calculs sans GPU concurrent. AR97,861ms/token dont59,175GPUmodèle/19,545CPUactif GPUidle/17,910bloqué GPUidle ; MTP102,622/66,386/17,106/17,185 ; DF90,544/58,665/14,834/16,060. Durées instrumentées, pas des gains CLI. Résultats complets AR-common/MTP-common/DF-common ; les fenêtres initiales restent archivées. Prefill trace3 : heads AR11,MTP87,DF1 ; MTP453ms inclusifs et86extensions du head121ms. Ces453ms incluent une fin de travail amont : plafond du retrait des logits, pas gain assuré. Début LONG AR, binaires inchangés.

- 45-Q/R processus long-AR : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/long-AR-plan-result.json.

P09 LONG AR terminé :512tokens réels,64sorties/63decode,1chauffe+2mesures avec texte/hash identiques. {'prefill_seconds': [41.195511458, 41.729507209], 'decode_tps': [11.025398523503766, 10.843956363162937], 'elapsed_seconds': [46.910222958, 47.539804125]}. Cumul 786432B écrits/66076672B lus, processus joint. Référence courante LONG pour comparaison MTP/DF, pas golden indépendant numérique.

- 45-Q/R processus long-MTP : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/long-MTP-plan-result.json.

P09 LONG MTP terminé :sorties64 identiques à AR512,1chauffe+2mesures. {'prefill_seconds': [44.561578375, 44.866184042], 'decode_tps': [11.678768970519377, 11.676604934340075], 'elapsed_seconds': [49.9571195, 50.262683042], 'mtp_proposed_tokens': [34, 34], 'mtp_accepted_tokens': [29, 29], 'mtp_blocks': [34, 34]}. Cumul 786432B écrits/66994176B lus, processus joint. Début LONG DF.

- 45-Q/R processus long-DF : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/long-DF-plan-result.json.

P09 LONG DF terminé :512tokens/64sorties identiques à AR,1chauffe+2mesures. {'prefill_seconds': [43.741542833, 44.373937958], 'decode_tps': [12.153233366956012, 12.233272883256177], 'elapsed_seconds': [48.926611042, 49.524779792], 'dflash_proposed_tokens': [32, 32], 'dflash_accepted_tokens': [30, 30], 'dflash_blocks': [32, 32]}. Cumul 786432B écrits/68108288B lus ; processus joint. Références LONG complètes, pas de gain candidat. Début implémentation P09-MTPHEAD préenregistrée.

P09-MTPHEAD implémentation locale : boucle unique FlashNext::prefill_mtp utilisée
par bridge et profileur ; mêmes resets/annulation/extension KV/forward_inner,
logits seulement finaux sous flag existant. Tests physiques dédiés comparent
l'ancien parcours explicite, 6longueurs×2réglages, états/logits/3pas MTP et5erreurs.
Tentative Kani prévue sur l'entrée réelle avec token u32, bool head/cancel
symboliques, deux tokens ; aucune abstraction MLX. Budget30s/RSS groupe512Mio,
arrêt borné de ses seuls processus, aucune preuve annoncée si interrompu/FFI
incompatible. Avant compilation et sans GPU ; ancre P09 S32 conservée.

P09-MTPHEAD Kani réel arrêté à la limite mémoire après5,43s, pic groupe541622272B ; processus joint, aucune obligation ni couverture qualifiée, propriété non vérifiée. Compteurs après tentative depuis ancre :{'Swapins': 636960768, 'Swapouts': 365019136}. Pas de stub MLX ni preuve déclarée ; sources/log/commande dans mtp-head/kani*.

P09-MTPHEAD contrôle de reprise : dépassement déjà présent AVANT Kani,348,109375Mio écrits/607,453125Mio lus depuis ancreP09, strictement inchangés après cette tentative. LONG DF avait fini à0,75Mio/64,95Mio ; origine de la hausse globale entre ces relevés non attribuée. Aucun GPU candidat lancé. Plafonds32Mio/256Mio dépassés : campagne GPU bloquée, aucun réancrage automatique. Terminer uniquement compilation/contrôles CPU et préparation des plans avant demande de nouvelle campagne. Clippy mlx,chat all-targets passe ; avertissement dépendance block antérieur.

P09-MTPHEAD contrôles achevés avant GPU :fmt et Clippy strict mlx,chat all-targets passent ; builds release CLI57,60s/libtest74s. Python1302tests passent95,77s. Suite Rust sans fonctionnalités par défaut/chat :190+35+16+35tests passent,9ignorés,aucun échec ; ce contrôle CPU ne valide pas le nouveau chemin MLX. Tests physiques exacts présents dans libtest, mais non lancés. Ruff et diff-check passent. Kani non vérifié (limite mémoire, conservée). Identité finale mtp-head/identity.json :CLI07e6ea7300ed081dee413be41a248226c559acb7bd523e348d7293d36327244a,libtest140a99275bdacd5f8bb1f0ce0f6089c1cc9284f6f451230c97c79d4a44358581. Plans qualité/oracle/bridge et A-C-C-A courts/longs prêts ; campagnes non démarrées. État candidat :prototype local,qualité GPU et performance non mesurées,bloqué dépassement S32 ; pas de publication/app modifiée.

P09-MTPHEAD-S32 nouvelle campagne autorisée explicitement par la réponse
« j'ai fermé brave vas y » à la question32Mio écritures/256Mio lectures avec
nouvelle ancre. Préenregistrement : conserver ancreP09 et incident inchangés,
créer anchor-mtp-head.json, réutiliser le contrôleur P09 testé via une petite
entrée dédiée fixant cette ancre ; tester son branchement et refus d'ancienne
identité avant GPU. Aucun changement aux sources/binaires du candidat.
Brave fermé, secteur ; estimation initiale12,47Go supérieure au seuil10,5Go.
Plans existants : qualité physique, oracle, contrôle AR/DF, bridge réel puis
A-C-C-A MAIN/HOLD128 et LONG512/64, sans compilation concomitante. Même cache3Gio,
4lecteurs, mêmes plafonds et gardes. Statut en préparation CPU, aucun GPU lancé.

P09-MTPHEAD-S32 préparation :un mauvais nom du parseur (parse_vm_stat au lieu de parse_vm) a arrêté la création avant écriture de l’ancre ; tentative contrôleur suivante rejetée car identité inexistante, aucun processus GPU lancé. Log conservé quality-controller-preparation-failure.log. Nom corrigé.18tests de garde passent, Ruff passe ; CrossHair absent. Nouvelle ancre explicite docs/measurements/decode-profile-p09-20261101/anchor-mtp-head.json, UTC2026-11-01T18:16:55.205303+00:00, mémoire estimée13.144948736Go. Ancienne ancre conservée :{'Swapouts': 365019136, 'Swapins': 640286720}. Identité-restart figée, binaires natifs inchangés. Début des trois contrôles physiques séquentiels ; inspection avant chrono.

- 45-Q/R processus quality-mtp : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head/quality-plan-result.json.

- 45-Q/R processus quality-target-oracle : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head/quality-plan-result.json.

- 45-Q/R processus quality-ar-dflash : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head/quality-plan-result.json.

P09-MTPHEAD-S32 qualité physique :3tests exacts sélectionnés passent,aucun ignoré dans ces sélections. Nouveau MTP19,26s :6longueurs×2réglages,logits248320/états target+KVhead byteexacts,3pas continuation/compteurs,headN→1,5erreurs+reprise. Oracle indépendant modèle2,74s,177waves Cold. Contrôle AR/DFlash6longueurs×2modes,états/captures/KV/continuation/erreurs passe. Tous processus joints,zéro nouvelle écriture/lecture swap. Preuves mtp-head/quality-*.log et quality-plan-result.json. Prochaine étape bridgeMTP réel MAIN/HOLD avant A/C.

- 45-Q/R processus quality-bridge-MTP : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head/quality-bridge-plan-result.json.

P09-MTPHEAD-S32 bridge réel qualifié :2chauffes+2requêtes MAIN/HOLD128,texte/hash/tokens et compteursMTP exacts à baseline-5-MTP-s32. Processus/lecteur joints,swap0/0. Aucun gain conclu de cette qualification. Début matricecourte A-C-C-A préenregistrée,1chauffe parprompt+2répétitions parprocessus ; source/flags figés.

- 45-Q/R processus mtp-head-short-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head/short-ACCA-plan-result.json.

- 45-Q/R processus mtp-head-short-2-C : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head/short-ACCA-plan-result.json.

- 45-Q/R processus mtp-head-short-3-C : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head/short-ACCA-plan-result.json.

- 45-Q/R processus mtp-head-short-4-A : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head/short-ACCA-plan-result.json.

P09-MTPHEAD-S32 courte A-C-C-A terminée :24requêtes(8chauffes/16mesures),texte/tokens/compteurs exacts,binaireunique,processus joints. {'MAIN': {'medians': {'A': {'prefill_seconds': 8.168188063, 'decode_tps': 12.112766261523479, 'elapsed_seconds': 18.632224625, 'end_to_end_ttft_seconds': 8.168698021}, 'C': {'prefill_seconds': 7.896740042, 'decode_tps': 11.953921814280708, 'elapsed_seconds': 18.5215772915, 'end_to_end_ttft_seconds': 7.8973558745000005}}, 'prefill_time_reduction_percent': 3.323234221670246, 'decode_tps_change_percent': -1.3113804379049632, 'total_time_reduction_percent': 0.5938492892122782}, 'HOLD': {'medians': {'A': {'prefill_seconds': 7.670827729, 'decode_tps': 11.14941721386798, 'elapsed_seconds': 19.055425729, 'end_to_end_ttft_seconds': 7.671313355}, 'C': {'prefill_seconds': 7.5118826875, 'decode_tps': 11.135830292348984, 'elapsed_seconds': 18.914634729, 'end_to_end_ttft_seconds': 7.512520395999999}}, 'prefill_time_reduction_percent': 2.072071582302637, 'decode_tps_change_percent': -0.12186216784583204, 'total_time_reduction_percent': 0.7388499317847019}}. Statut performance provisoire,decode variations à contrôler sur LONG avant décision ; inspection short-inspection.json. Swap0écrit/393216B lus cumulés. RUSAGE_CHILDREN du superviseur multi-processus est un maximum cumulatif, pas un pic attribuable à chaque processus ; mémoire parrequête dans stats.memory. Début LONG préenregistré.

P09-MTPHEAD audit d’adaptation avant toute décision de retrait : bridge réel
appelle bien la méthode partagée ; aucun nouveau kernel/dtype/forme/copie ni
fallback inattendu. Flag0 reproduit toutes les projections,flag1 seulement la
dernière ; les états/compteurs ont passé l’oracle et les continuations. Chaque
streams.eval()/drain et extension KV MTP reste en place. Mémoire MLX active
MAIN première mesure A7294088672B/C7294094304B ; cache~67,5Mo,footprint~7,776Go.
Aucun surcoût mémoire matériel ni défaut concret trouvé. La légère baisse
MAIN decode ne peut être imputée au seul code inchangé : effets d’allocateur,
cache et conditions restent possibles. Le bridge ne conserve pas de temps par
token, donc son total ne sépare pas transitoire initial et régime stable. Ne pas
inventer cette décomposition. LONG en cours pour vérifier la tendance avant
une éventuelle expérience complémentaire ; aucune correction spéculative faite.

- 45-Q/R processus mtp-head-long-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head/long-ACCA-plan-result.json.

- 45-Q/R processus mtp-head-long-2-C : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head/long-ACCA-plan-result.json.

- 45-Q/R processus mtp-head-long-3-C : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head/long-ACCA-plan-result.json.

- 45-Q/R processus mtp-head-long-4-A : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head/long-ACCA-plan-result.json.

P09-MTPHEAD-S32 LONG A-C-C-A terminé :12requêtes(4chauffes/8mesures),sorties/tokens/compteurs exacts,processus joints. {'medians': {'A': {'prefill_seconds': 44.4321515835, 'decode_tps': 11.905834102177781, 'elapsed_seconds': 49.7409675205, 'end_to_end_ttft_seconds': 44.4337204995}, 'C': {'prefill_seconds': 42.9538175, 'decode_tps': 11.71764703624201, 'elapsed_seconds': 48.2832375415, 'end_to_end_ttft_seconds': 42.955251417}}, 'prefill_time_reduction_percent': 3.3271719482722117, 'decode_tps_change_percent': -1.5806289951692643, 'total_time_reduction_percent': 2.930642590334054}. Preuve long-inspection.json. Petites baisses decode surMAIN etLONG : auditaucundéfautconcret ; absence de régression pas validée à ce stade. Cumul écrit524288B/lu786432B.

P09-MTPHEAD-TAIL2 préenregistrement avant modification : variante finale-seule
(C1) correctement adaptée numériquement mais baisse decode MAIN−1,31%,LONG−1,58%
observée avec gain prefill2,07–3,33%. Pas d’activation validée en l’état.
Différence concrète à isoler : l’ancien loop conserve le logits précédent vivant
pendant forward(token) puis le remplace ; C1 n’en conserve aucun à l’entrée du
dernier token. L’allocateur/cache après prefill peut donc différer malgré états
identiques. Ce mécanisme est une hypothèse, pas une cause démontrée. C2 conserve
les deux dernières projections sous le même flag, donc le buffer précédent lors
du dernier token ; coût attendu une seule projection supplémentaire, non mesuré.
Conserver C1 et tous ses binaires/mesures. Changement unique de condition, tests
N→min(2,N) et anciennes parités/erreurs ; tenter Kani réel borné512Mio/30s et
vérifications affectées avant GPU. Même nouvelle ancreMTPHEAD32/256Mio.
Après qualification numérique, pilote CLI C2 puis A (ordre inverse), MAIN/HOLD,
128sorties,1chauffe+2mesures parprompt/processus ; comparer sorties exactes et
prefill/decode/tempscomplet. Si tendance favorable, confirmation A puis C2 (donc
C-A-A-C au total) et pilote LONG512 C2-A (64sorties,1chauffe+2mesures). Pas de
rejet automatique si mauvais : analyser l’hypothèse et les traces/allocations.
Aucun autre kernel/flag/config, aucune publication ni application remplacée.

P09-MTPHEAD-TAIL2 CPU :fmt/Clippy strict passent ; Kani réel arrêté à512Mio après3.54s,pic546258944B,processus joint,aucune obligation prouvée. Pas de GPU pendant compilation. Plans qualité/bridge puis pilote et confirmation distincts conservés ; ne lancer confirmation que selon résultat pilote comme préenregistré.

P09-MTPHEAD-TAIL2 builds terminés,CLI/libtest figés dans build/decode-profile-p09-20261101/mtp-head-tail2 ; seules deux sources natives attendues changées depuisC1. Identité mtp-head-tail2/identity.json. TentativeKani n’a ajouté aucun swap ; dernier cumul0,5Mio écrit/0,75Mio lu. Début du contrôle numérique affecté MTP, témoins AR/DF/oracle natifs précédents inchangés.

- 45-Q/R processus tail2-quality-mtp : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head-tail2/quality-plan-result.json.

P09-MTPHEAD-TAIL2 qualité physique passe :6longueurs×2réglages,5erreurs/reprise,logits/états/KV et continuation/compteurs exacts,comptes N→min(2,N) vérifiés. Processus joint,swapcumul524288B écrit/786432B lu. Début bridgequalité C2 avant pilote.

- 45-Q/R processus tail2-quality-bridge : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head-tail2/quality-bridge-plan-result.json.

P09-MTPHEAD-TAIL2 bridge qualifié :4requêtes MAIN/HOLD128,warmups compris,texte/hash/tokens/compteurs exacts à baselineP09 ; processus et lecteur joints. Ces chronos de qualité ne font pas partie du pilote. Début pilotecourtC2-A préenregistré,1chauffe+2mesures parprompt.

- 45-Q/R processus tail2-short-1-C : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head-tail2/short-pilot-plan-result.json.

- 45-Q/R processus tail2-short-2-A : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head-tail2/short-pilot-plan-result.json.

P09-MTPHEAD-TAIL2 pilotecourt terminé :12requêtes exactes,processus joints. Médianes{'MAIN': {'A': {'prefill_seconds': 8.463474270999999, 'decode_tps': 11.786459342807536, 'elapsed_seconds': 19.241046292}, 'C': {'prefill_seconds': 7.795246854, 'decode_tps': 12.215163627185126, 'elapsed_seconds': 18.192789979}}, 'HOLD': {'A': {'prefill_seconds': 7.888927000000001, 'decode_tps': 10.994752743872565, 'elapsed_seconds': 19.4404286045}, 'C': {'prefill_seconds': 7.9121824169999995, 'decode_tps': 11.217737846008696, 'elapsed_seconds': 19.235028083}}}. MAIN favorable et decode sans baisse sur les deux prompts ; HOLD prefill8,479s conservé,outlier non attribué,petit n et dérive empêchent conclusion. Confirmer par A-C2 déjà préenregistré (C-A-A-C total),puis piloteLONG conditionné à ce contrôle. Aucun gain confirméC2 ni activation.

- 45-Q/R processus tail2-short-3-A : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head-tail2/short-confirm-plan-result.json.

Publication explicitement demandée par l’utilisateur : rapport consolidé P09
publié dans https://github.com/0xZKnw/mlxl3/issues/65 (profilage terminé,limites,
protocoles,empreintes,CPU/GPU/POSIX,acceptation,classement et statut C1/C2 séparé).
Texte exact archivé dans published-issue-body.md. Aucun code/artefact brut poussé
ni application installée remplacée. C2confirmation courte reste en cours.

- 45-Q/R processus tail2-short-4-C : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head-tail2/short-confirm-plan-result.json.

P09-MTPHEAD-TAIL2 C-A-A-C court complet :24requêtes,16mesures,exacttexte/tokens/compteurs,tous processus joints. {'MAIN': {'medians': {'A': {'prefill_seconds': 8.258390896, 'decode_tps': 11.997435338425786, 'elapsed_seconds': 18.9865871045, 'end_to_end_ttft_seconds': 8.258874041999999}, 'C': {'prefill_seconds': 7.8528458335, 'decode_tps': 12.123513266083751, 'elapsed_seconds': 18.391596938, 'end_to_end_ttft_seconds': 7.853339667}}, 'prefill_time_reduction_percent': 4.9107031576384745, 'decode_tps_change_percent': 1.0508739918285492, 'total_time_reduction_percent': 3.133739429973603}, 'HOLD': {'medians': {'A': {'prefill_seconds': 7.763429479, 'decode_tps': 11.090091803480677, 'elapsed_seconds': 19.227353792000002, 'end_to_end_ttft_seconds': 7.7639042495}, 'C': {'prefill_seconds': 7.39021475, 'decode_tps': 11.13516743911288, 'elapsed_seconds': 18.885492042, 'end_to_end_ttft_seconds': 7.390689}}, 'prefill_time_reduction_percent': 4.807343584552958, 'decode_tps_change_percent': 0.40644961674758395, 'total_time_reduction_percent': 1.7779968772522525}}. OutlierHOLD8,479s conservé,dérive desprocessus visible ; ces hausses decode ne prouvent pas le mécanisme allocateur. Prefill favorable,pas de baisse decode médiane ; début piloteLONG C2-A prévu,64sorties et1chauffe+2mesures parprocessus.

- 45-Q/R processus tail2-long-1-C : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head-tail2/long-pilot-plan-result.json.

- 45-Q/R processus tail2-long-2-A : **completed_expected_outcome**, joint=True ; docs/measurements/decode-profile-p09-20261101/mtp-head-tail2/long-pilot-plan-result.json.

P09-MTPHEAD-TAIL2 piloteLONG terminé :6requêtes(2chauffes/4mesures),texte/hash/tokens/compteurs exacts,processus/lecteurs joints. {'medians': {'A': {'prefill_seconds': 44.999675708, 'decode_tps': 11.74776405055913, 'elapsed_seconds': 50.3638656875, 'end_to_end_ttft_seconds': 45.001128521}, 'C': {'prefill_seconds': 43.734215729, 'decode_tps': 11.66103375763078, 'elapsed_seconds': 49.138632541999996, 'end_to_end_ttft_seconds': 43.735894938}}, 'prefill_time_reduction_percent': 2.8121535524199937, 'decode_tps_change_percent': -0.7382706407371487, 'total_time_reduction_percent': 2.4327623163447942}. Cumul écrit1048576B/lu1163264B. Décision :qualité validée dans domaines testés ; prometteur conservé local pour composition (prefill/tempscomplet favorables),aucune validation inconditionnelle de non-régression decode ni gain decode attribué au mécanisme. LONG−0,74%environ garde incertitude petit n/ordreC-A ; aucun échantillon retiré. C1 non retenu comme réglage livré,binaires/preuves conservés. C2 reste prototype local,pas de push/app remplacée. Plan long-confirm préparé non lancé,aucun test/mesure en cours ; hashesfinaux exacts,rapport et issue à actualiser.

Clôture P09/TAIL2 :rapport local actualisé et bilan C2 ajouté à issue65,corps relu viaGitHub strictement identique au fichier published-issue-body-final.md. Reçu publication-receipt.json. Toutes campagnes lancées terminées et jointes,aucune mesure GPU en cours ; planLONGsupplémentaire non exécuté explicitement. Source/binaires C2 toujours exacts à identity.json. Dernier cumul sous nouvelle ancre :1048576B écrits/1163264B lus. Qualité validée dans domaines testés,performance prometteur conservé local,pas de garantie globale decode,pas de push/app remplacée.

- 45-Q/R processus storage-0 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dynamic-cold-20261101/quality-01-result.json.

- 45-Q/R processus storage-1 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dynamic-cold-20261101/quality-02-result.json.

- 45-Q/R processus invalid-option : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dynamic-cold-20261101/quality-03-result.json.

- 45-Q/R processus cold-static : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dynamic-cold-20261101/quality-04-result.json.

- 45-Q/R processus cold-dynamic : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dynamic-cold-20261101/quality-05-result.json.

- 45-Q/R processus cold-preparation : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dynamic-cold-20261101/quality-06-result.json.

- 45-Q/R processus cold-recovery : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dynamic-cold-20261101/quality-07-result.json.

- 45-Q/R processus target-oracle : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dynamic-cold-20261101/quality-08-result.json.

- 45-Q/R processus mtp-states : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dynamic-cold-20261101/quality-09-result.json.

- 45-Q/R processus df-prefixes : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dynamic-cold-20261101/quality-10-result.json.

- 45-Q/R processus bridge-AR-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dynamic-cold-20261101/bridge-AR-1-A-plan-result.json.

- 45-Q/R processus bridge-AR-2-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/bridge-AR-2-C-plan-result.json.

- 45-Q/R processus bridge-MTP-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/bridge-MTP-1-A-plan-result.json.

- 45-Q/R processus bridge-MTP-2-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/bridge-MTP-2-C-plan-result.json.

- 45-Q/R processus bridge-DF-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/bridge-DF-1-A-plan-result.json.

- 45-Q/R processus bridge-DF-2-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/bridge-DF-2-C-plan-result.json.

- 45-Q/R processus short-AR-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/short-AR-1-A-plan-result.json.

- 45-Q/R processus short-AR-2-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/short-AR-2-C-plan-result.json.

- 45-Q/R processus short-AR-3-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/short-AR-3-C-plan-result.json.

- 45-Q/R processus short-AR-4-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/short-AR-4-A-plan-result.json.

- 45-Q/R processus short-MTP-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/short-MTP-1-A-plan-result.json.

- 45-Q/R processus short-MTP-2-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/short-MTP-2-C-plan-result.json.

- 45-Q/R processus short-MTP-3-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/short-MTP-3-C-plan-result.json.

- 45-Q/R processus short-MTP-4-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/short-MTP-4-A-plan-result.json.

- 45-Q/R processus oracle-assertion-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/oracle-assertion-A-plan-result.json.

- 45-Q/R processus oracle-assertion-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/oracle-assertion-C-plan-result.json.

- 45-Q/R processus short-DF-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/short-DF-1-A-plan-result.json.

- 45-Q/R processus short-DF-2-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/short-DF-2-C-plan-result.json.

- 45-Q/R processus short-DF-3-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/short-DF-3-C-plan-result.json.

- 45-Q/R processus short-DF-4-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/short-DF-4-A-plan-result.json.

- 45-Q/R processus diagnostic-MTP-HOLD-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dynamic-cold-20261101/diagnostic-MTP-HOLD-C-plan-result.json.

- 45-Q/R processus diagnostic-MTP-HOLD-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dynamic-cold-20261101/diagnostic-MTP-HOLD-A-plan-result.json.

- 45-Q/R processus long-AR-1-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/long-AR-1-C-plan-result.json.

- 45-Q/R processus long-AR-2-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/long-AR-2-A-plan-result.json.

- 45-Q/R processus long-MTP-1-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/long-MTP-1-C-plan-result.json.

- 45-Q/R processus long-MTP-2-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/long-MTP-2-A-plan-result.json.

- 45-Q/R processus long-DF-1-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/long-DF-1-C-plan-result.json.

- 45-Q/R processus long-DF-2-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/long-DF-2-A-plan-result.json.

- 45-Q/R processus confirm-MTP-1-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/confirm-MTP-1-C-plan-result.json.

- 45-Q/R processus confirm-MTP-2-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/confirm-MTP-2-A-plan-result.json.

- 45-Q/R processus confirm-DF-1-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/confirm-DF-1-C-plan-result.json.

- 45-Q/R processus confirm-DF-2-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-cold-20261101/confirm-DF-2-A-plan-result.json.

- 45-Q/R processus storage-default : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-default-20261101/quality-01-result.json.

- 45-Q/R processus storage-0 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-default-20261101/quality-02-result.json.

- 45-Q/R processus storage-1 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-default-20261101/quality-03-result.json.

- 45-Q/R processus invalid-option : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-default-20261101/quality-04-result.json.

- 45-Q/R processus cold-dynamic : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-default-20261101/quality-05-result.json.

- 45-Q/R processus cold-preparation : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-default-20261101/quality-06-result.json.

- 45-Q/R processus cold-recovery : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-default-20261101/quality-07-result.json.

- 45-Q/R processus target-oracle : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-default-20261101/quality-08-result.json.

- 45-Q/R processus mtp-states : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-default-20261101/quality-09-result.json.

- 45-Q/R processus df-prefixes : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-default-20261101/quality-10-result.json.

- 45-Q/R processus bridge-AR-default : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-default-20261101/bridge-AR-plan-result.json.

- 45-Q/R processus bridge-MTP-default : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-default-20261101/bridge-MTP-plan-result.json.

- 45-Q/R processus bridge-DF-default : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dynamic-default-20261101/bridge-DF-plan-result.json.

- 45-Q/R processus cpp : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-01-result.json.

- 45-Q/R processus asan : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-02-result.json.

- 45-Q/R processus mutant : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-03-result.json.

- 45-Q/R processus cache : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-04-result.json.

- 45-Q/R processus cold : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-05-result.json.

- 45-Q/R processus cold-preparation : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-06-result.json.

- 45-Q/R processus cold-recovery : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-07-result.json.

- 45-Q/R processus target-oracle : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-08-result.json.

- 45-Q/R processus mtp-states : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-09-result.json.

- 45-Q/R processus df-prefixes : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-10-result.json.

- 45-Q/R processus asan-r2 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-prepared-eval-20261101/quality-asan-r2-result.json.

- 45-Q/R processus cache-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-r2-04-result.json.

- 45-Q/R processus cold-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-r2-05-result.json.

- 45-Q/R processus cold-preparation-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-r2-06-result.json.

- 45-Q/R processus cold-recovery-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-r2-07-result.json.

- 45-Q/R processus target-oracle-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-r2-08-result.json.

- 45-Q/R processus mtp-states-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-r2-09-result.json.

- 45-Q/R processus df-prefixes-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/quality-r2-10-result.json.

- 45-Q/R processus micro-1-0-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/micro-r2-1-plan-result.json.

- 45-Q/R processus micro-2-1-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/micro-r2-2-plan-result.json.

- 45-Q/R processus micro-3-1-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/micro-r2-3-plan-result.json.

- 45-Q/R processus micro-4-0-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/micro-r2-4-plan-result.json.

- 45-Q/R processus bridge-AR-1-A-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/bridge-AR-1-A-r2-plan-result.json.

- 45-Q/R processus bridge-AR-2-C-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/bridge-AR-2-C-r2-plan-result.json.

- 45-Q/R processus bridge-MTP-1-A-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/bridge-MTP-1-A-r2-plan-result.json.

- 45-Q/R processus bridge-MTP-2-C-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/bridge-MTP-2-C-r2-plan-result.json.

- 45-Q/R processus bridge-DF-1-A-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/bridge-DF-1-A-r2-plan-result.json.

- 45-Q/R processus bridge-DF-2-C-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/bridge-DF-2-C-r2-plan-result.json.

- 45-Q/R processus short-AR-1-A-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/short-AR-1-A-r2-plan-result.json.

- 45-Q/R processus short-AR-2-C-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/short-AR-2-C-r2-plan-result.json.

- 45-Q/R processus short-AR-3-C-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/short-AR-3-C-r2-plan-result.json.

- 45-Q/R processus short-AR-4-A-r2 : **failed_or_interrupted**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/short-AR-4-A-r2-plan-result.json.

- 45-Q/R processus short-AR-4-A-resume-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/short-AR-4-A-resume-r2-plan-result.json.

- 45-Q/R processus short-MTP-1-A-r2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/short-MTP-1-A-r2-plan-result.json.

- 45-Q/R processus short-MTP-2-C-r2 : **failed_or_interrupted**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-prepared-eval-20261101/short-MTP-2-C-r2-plan-result.json.

- 45-Q/R processus quality-1 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-cold-shared-20261101/quality-1-result.json.

- 45-Q/R processus quality-2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-cold-shared-20261101/quality-2-result.json.

- 45-Q/R processus quality-3 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-cold-shared-20261101/quality-3-result.json.

- 45-Q/R processus screen-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-cold-shared-20261101/screen-A-result.json.

- 45-Q/R processus screen-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-cold-shared-20261101/screen-C-result.json.

- 45-Q/R processus component-1 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/component-1-result.json.

- 45-Q/R processus component-2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/component-2-result.json.

- 45-Q/R processus component-3 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/component-3-result.json.

- 45-Q/R processus r2-quality-0 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/r2-quality-0-result.json.

- 45-Q/R processus r2-quality-1 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-quality-1-result.json.

- 45-Q/R processus r2-quality-2 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-quality-2-result.json.

- 45-Q/R processus r2-quality-3 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-quality-3-result.json.

- 45-Q/R processus r2-bridge-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-bridge-1-A-result.json.

- 45-Q/R processus r2-bridge-2-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-bridge-2-C-result.json.

- 45-Q/R processus r2-pilot-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-pilot-1-A-result.json.

- 45-Q/R processus r2-pilot-2-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-pilot-2-C-result.json.

- 45-Q/R processus r2-pilot-3-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-pilot-3-C-result.json.

- 45-Q/R processus r2-pilot-4-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-pilot-4-A-result.json.

- 45-Q/R processus capture-r2-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/capture-r2-A-result.json.

- 45-Q/R processus capture-r2-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/capture-r2-C-result.json.

- 45-Q/R processus r2-MTP-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-MTP-1-A-result.json.

- 45-Q/R processus r2-MTP-2-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-MTP-2-C-result.json.

- 45-Q/R processus r2-MTP-3-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-MTP-3-C-result.json.

- 45-Q/R processus r2-MTP-4-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-MTP-4-A-result.json.

- 45-Q/R processus r2-DF-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-DF-1-A-result.json.

- 45-Q/R processus r2-DF-2-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-DF-2-C-result.json.

- 45-Q/R processus r2-DF-3-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-DF-3-C-result.json.

- 45-Q/R processus r2-DF-4-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-DF-4-A-result.json.

- 45-Q/R processus r2-MTP-MAIN-confirm-1-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-MTP-MAIN-confirm-1-C-result.json.

- 45-Q/R processus r2-MTP-MAIN-confirm-2-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p09-dec-one-20261101/r2-MTP-MAIN-confirm-2-A-result.json.

- 45-Q/R processus r2-head-external-audit : **failed_or_interrupted**, joint=True ; docs/measurements/post-p09-dec-one-20261101/r2-head-external-audit-result.json.

- 45-Q/R processus r2-head-external-audit-envfix : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/r2-head-external-audit-envfix-result.json.

- 45-Q/R processus r3-quality-0 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/r3-quality-0-result.json.

- 45-Q/R processus r3-quality-1 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/r3-quality-1-result.json.

- 45-Q/R processus r3-quality-2 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/r3-quality-2-result.json.

- 45-Q/R processus r3-quality-3 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/r3-quality-3-result.json.

- 45-Q/R processus r3-quality-4 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/r3-quality-4-result.json.

- 45-Q/R processus diagnostic-R2-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/diagnostic-R2-A-result.json.

- 45-Q/R processus diagnostic-R2-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/diagnostic-R2-C-result.json.

- 45-Q/R processus diagnostic-R3-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/diagnostic-R3-C-result.json.

- 45-Q/R processus r3-MTP-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/r3-MTP-1-A-result.json.

- 45-Q/R processus r3-MTP-2-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/r3-MTP-2-C-result.json.

- 45-Q/R processus r3-AR-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/r3-AR-1-A-result.json.

- 45-Q/R processus r3-AR-2-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/r3-AR-2-C-result.json.

- 45-Q/R processus r3-DF-1-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/r3-DF-1-C-result.json.

- 45-Q/R processus r3-DF-2-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/r3-DF-2-A-result.json.

- 45-Q/R processus direct-1-AR-r2 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/direct-1-AR-r2-result.json.

- 45-Q/R processus direct-2-AR-r3 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/direct-2-AR-r3-result.json.

- 45-Q/R processus direct-3-DF-r3 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/direct-3-DF-r3-result.json.

- 45-Q/R processus direct-4-DF-r2 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p09-dec-one-20261101/direct-4-DF-r2-result.json.
