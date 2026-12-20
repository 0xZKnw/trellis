# Flash · épilogue dense — 2026-10-31

[Journal du mois](../2026-10.md) · [Recherches](../README.md)

### POSTP08-F02-01 — épilogue dense statique S2, préenregistré avant code

**Demande et choix.** L'utilisateur demande d'implémenter et tester la meilleure
piste, sans imposer T09, et de garder seulement un gain sans régression.
Après P08 et audits indépendants, choix : reprendre la conception F02 du
25octobre (jamais implémentée/mesurée), réduction S2 + castF16 + H128 + SVH en
un kernel statique, préparation et QMV inchangés. Pas de compteurs atomiques
intergroupes ni de port DEC-ONE brut. T01A/T04/T17/pool et T18 ne sont pas
rejoués identiquement. Le plafond propre est inconnu ; les11,854ms P08 couvrent
toutes les soumissions et ne sont pas un gain promis.

**Sources/baseline.** HEAD7978fceac30d991a8c06d72114fc932b2443f555 avec
modifications locales préexistantes préservées. CLI1fea100a… et lib32cc1c36…
archivés ; photographie avant édition dans
docs/measurements/post-p08-dense-epilogue-20261031/before/.
P08 et son incident256Kio restent clos. Conception F02 review/inventory et
headers MLX0.32.2 installés/archives lus avant choix. Turbo087c7572,
dense/DEC-ONE et fragments déjà épinglés dans P08 ; ce candidat garde notre
arithmétique, pas celle de Turbo.

**Périmètre.** Exl3Linear de Flash qwen4_exp, accumulation de référence,
K4/MUL1,6144→2560,SG4,splits2, B1/B2 seulement, entréeF16/F32, SVF16,
sans biais. Deux sites de sortie mono-ligne/batch. Les projections de la tête
MTP qui satisfont réellement ce contrat sont incluses et seront qualifiées ;
QKVsplit1, autres largeurs/taux/rows/dtypes/modèles restent contrôles/fallbacks.
Flag strict0/1 MLXL3_FLASH_DENSE_EPILOGUE, défaut0 pendant qualification,
résolu au chargement dans le Linear. Contrat d'éligibilité CPU réellement
appelé, refus d'entrées invalides avant kernel, requêtes effectives comptées
seulement en test. Aucun readback/eval/synchronize ajouté au chemin.

**Arithmétique.** Reproduire sumMLX32bit (p1+0)+(p0+0), castF16 ;
H128 avec8threads/bloc128, radix16FP32→stockagehalf puis radix8FP32→half ;
scaleFP32 existant→half ; produitSVhalf→half. Ne pas précombiner scales ou
changer les points d'arrondi. Caller conserve dtype/reshape/biais stock.
Le vieux FUSE_OUTPUT NT8/split1 n'est pas activé sur NT1/split2.
Nombre réel de dispatchs à constater ; les estimations8→4/5 selon périmètre
de capture ne sont pas des résultats.

**Étape1 : correction et filtre composant.** Format/Clippy strict, builds
CPU/MLXchat réels et tests déterministes. Kani sur le vrai contrat d'éligibilité,
formes/budgets/launch et offsets calculés côté hôte, entrées symboliques/covers,
sans prétendre prouver Metal/H128/concurrence. Réutiliser diagnostics FFI
incompatibles inchangés ; pas de translation du MSL pour fabriquer une preuve.
Comparer aux vrais opérateurs MLX stock sur partiels identiques, B1/B2, formes/
cardinalités/dtypes/finitude, zéros signés/annulation/ULP/seuils/subnormaux,
valeurs non finies intentionnelles distinctes, scales non unitaires/strides/
erreurs/reprise. Comparer bytes des cas finis, documenter tout écart non fini.
Mutations pertinentes (arrondi radix16 et/ou somme−0/offset) doivent être
détectées puis restaurées. Projections complètes gdn0out etQSA15out fixtures
indépendantes, QKV contrôle ; fastpath réellement exécuté, B3+fallback.
Si exact, petit comparatif alterné de projection entière (construction+
soumission+complétion, pas temps GPU exclusif),3chauffes/12rounds alternés,
B1/B2, tous échantillons conservés. Débit modèle interdit avant ce filtre.
Si décevant, auditer adaptation/copies/fallbacks/allocations avant décision,
corriger seulement un défaut concret avec nouvel amendement préalable.

**Étape2 si filtre utile.** Captures physiques stock/candidat de projections
réelles, plafond total1,5Gio ; constater dispatchs, aucune déduction de gain
depuis leur nombre. Étendre qualité aux48projections et formeB2, oracleAR
indépendant, composants/paires/commits, MTPtarget/head/session, DFlash36préfixes
et largeurs1..8, puis vrai bridge17A/C dans AR/MTP/DF. Mêmes logits/états et
tolérances/égalités des oracles existants ; goldens128MAIN/HOLD.
Préparation d'un inspecteur adapté au flag candidat, erreurs/silence/jointures/
rapports incomplets couverts avant lancement. Une capture n'est pas la preuve
d'une latence GPU native par kernel.

**Étape3 si prometteur.** Même CLI release avec flag0/1, pilote128 AR ACCA,
chaque processus chauffe MAIN/HOLD puis mesure MAIN/HOLD une fois (127transitions).
Si AR utile après audit, MTP puis DF ACCA, sans mélanger modes ou campagnes.
Mesurer préfill réel, décode, mémoire/IO/counters et dispersion. Conserver tous
échantillons/dérives ; pas de répétition pour stabiliser des décimales. Activation
ou conservation comme boost seulement dans la portée qualifiée sans régression
identifiable ; aucun gain général si modes mixtes. Sinon OFF/rejet après audit.

**Ressources et nouvelle campagne.** Avant GPU après fin compilation/preuves,
créer UNE nouvelle ancre prospective explicite au compteur courant (le256Kio
historique n'est ni effacé ni accepté comme nouveau dans une mesure) ;0nouveau
Swapout, Swapin≤256Mio,secteur/quiet,RSS≤10Gio,picnatif<12e9B,un seulmodèle.
Composant léger admission2Go ; modèle complet3instantanés20s≥10,5Go. Aucun
abaissement automatique ni demandes répétées de fermeture d'apps. Timeout
composant300s/modèle900s,silence180s,processus arrêtés/rejoints sur échec.
Même checkpoint65c89531,drafta22a1744,cache3Gio/53slots×48,4lecteurs,
allocator64Mio,MLX40ops/40MB,Hot/Wide/Unique/overlap1,lookahead0,
T04/T05/T17/T180. Source/options/bins/fixtures figés avant chaque campagne.

Aucun push/merge/release/app installée demandé. État : préenregistré avant
implémentation, aucun GPU de cette expérience encore lancé.

- F02-01 revue de l'adaptation avant tests : sumB2(axis1) a le même reducer
S2 que B1(axis0) dans les sources MLX0.32.2 ; seul l'offset extérieur change.
Les headers installés sont identiques aux archives, mais le dispatch hôte reste
une déduction à confirmer par oracle physique. Core codé avec sortieF16 et
caller dtype/reshape conservés ; aucune activation du vieux FUSE_OUTPUT.
- Vérification CPU prévue en complément : mutation jetable du garde de layout
B2, sur copie du vrai module, pour confirmer que le harness Kani refuse le
mauvais domaine. Conserver la commande, le contre-exemple et les sources ;
production inchangée, puis reprendre résultat du module original. Ce contrôle
ne prétend pas vérifier le MSL ni le protocole GPU.

- F02-01 qualification CPU terminée :3tests ciblés puis174passés/8ignorés
dans la libCPU, format et ClippyreleaseMLX/chat strict tous targets passent.
Kani sur le vrai geometryRust :201obligationsSUCCESS,9/9covers,0échec/
inatteignable ; rowsi32,dimensionsi32 et flagsdtype symboliques, rangs
partiels0..5/SV0..3,unwind17,kissat. Les adresses supplémentaires sont un modèle
arithmétique du MSL, pas une preuve source du shader/H128/MLX/concurrence.
Avertissements whole-crate caller_location/FFI non atteints consignés.
- Mutation CPU sur copie du vrai module : largeurB2=2559 erronément admise,
compilation correcte et contre-exemple sur l'assert d'équivalence du domaine,
1/202obligations échoue/exit1 ; source originale inchangée/restaurée vérifiée.
Les anciens diagnostics incompatibles MLX ne sont pas présentés comme preuve.
Logs/détails dans post-p08-dense-epilogue-20261031/{kani*,cpu-*,proof-*}.
- Cinq sélections physiques préparées mais NON lancées : partiels, refus/
reprise, projections indépendantes+B1/2/3, micro alterné, captures. Métadonnées
et requêtes de fastpath/flags/fallbacks contrôlées. CLI puislibtestrelease en
construction séquentielle ; aucuneinférence/mesureGPU, ancrefuturepasencorecréée.

### POSTP08-F02-CLI-TIMEOUT — correction du raccord de supervision avant GPU

L'inspection réelle du CLI a trouvé que benchmark-flash-bridge.py dispose du
paramètre API timeout=300, mais pas de l'argument argparse --timeout. Lesfixtures
de préflight avaient accepté cet argv qui aurait échoué avant chargement.
Aucun GPU ni benchmark modèle n'a été lancé avec cet argv ; échec d'adaptation
consigné, pas de résultats de vitesse invalidés.

Choix minimal avant édition : exposer l'API déjà existante par --timeout
(float, défaut300 identique au CLI précédent), puis passer args.timeout à run.
Les plans F02 utilisent180 comme préenregistré. Pas de nouveau driver.
Ajouter régression vraie entréeCLI pour propagation du délai sur fauxbridge
silencieux, erreur/jointure/rapportfailed, et valeurs0/nan/inf refusées avant
enfant ; succèsCLI/default préservés par tests existants. Ruff/format/compile,
suitebridge/POOL et52contrôlesinspecteur après correction, CrossHair absent
repris explicitement. Photographie script/tests avant édition. Ce changement
de contrôleur n'affecte pas le binaireRust en construction. État :préenregistré
avant correction et toute campagneGPU.

- F02-01 builds réels terminés : CLI6f35338c74d940c28bee9d37bd2284c5c505926fa918d5133325b38db5f6eee5,
libteste5e464948a54007cf209991d4ddb112eda3d520b37dab1c07d4c18fb8b147a5e.
Identité compilation106sources ; aucun compilateur/proveur restant.
- Nouvelle ancre prospective F02-w1 créée après ces builds et avant tout GPU :
Swapouts262144B (incidentP08historique conservé),Swapins0,secteur/quiet,
disponibilité14,236Go. La garde reste0NOUVEAU Swapout ; aucune mesureP08
réhabilitée. Source574figée pour composants dans light-v1/identity.json ;
les2fichiers benchmarkCLI en correction sont explicitement exclus car non
appelés par la libtest ; ils seront gelés avant bridge/modèle.
- Début qualificationGPUlégère : suiteordinaireMLX puis partiels/refus/
projections, quatre plans séparés avant PID. Pas de vitesse ni modèle complet
à ce stade. Ancrew1 commune inchangée pour la suite de cette campagne.

- 45-Q/R processus f02-v1-ordinary-mlx : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/light-v1/f02-v1-ordinary-mlx-plan-result.json.

- 45-Q/R processus f02-v1-parts : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/light-v1/f02-v1-parts-plan-result.json.

- 45-Q/R processus f02-v1-refusals : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/light-v1/f02-v1-refusals-plan-result.json.

- 45-Q/R processus f02-v1-projections : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/light-v1/f02-v1-projections-plan-result.json.

- F02-v1 première qualité physique passée : libMLX202passés/183ignorés,
partiels12cas finis byte-exact +10cas non finis (classe/signe/valeurs finies ;
payloadsNaN non contractuels),15refus avant kernel et2reprises,21projections
complètes dont3fixtures indépendantes et18cas B1/B2/B3 F16/F32. Flag chargé
réellement, ONrequêtes1 surB1/B2, OFF/QKV/B30 ; aucunreadbackajouté. Quatre
processus joints,0nouveauSwapout/Swapin sous F02-w1. Pas encore de vitesse.

### POSTP08-F02-NEG01 — oracle physique sensible à l'offset B2, avant mutation

Avant la mesuremicro, construire une libtest négative depuis le vrai shader
avec une seule mutation : partial_base lit toujours la ligne0, tandis que
l'index de sortie conserve la bonne ligne. B1 reste valide, B2 écrit des valeurs
finies mais incorrectes, sans accès horsbornes ni sortie non initialisée.
Attendre échec101 du sélecteur partiels sur comparaison byte-à-byte B2,
après les contrôles B1, et conserver stdout/artefacts/SHA. Un exit0 n'est pas
une validation de l'oracle. Archiver le shadermutant/identité de compilation
distincte, restaurer le shader original octetpour octet avant tout positif.
Le CLI6f et la libnormalee5 restent immuables ; aucune mesure modèle sur mutant.
Pas de GPU pendant compilation. AncreF02-w1 inchangée ; si nouvel incident
swap, arrêter, pas de réancrage. Ensuite réutiliser le positif v1 uniquement si
ses sources/binaires originaux sont bien restaurés/conformes. État :
préenregistré avant mutation/build/contrôle négatif.

- 45-Q/R processus f02-neg01-b2-offset : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/negative-offset/negative-plan-result.json.

- F02-NEG01 exécuté : shader B2 volontairement faux détecté, exit101 attendu, F02_FIRST_MISMATCH rows=2 et comparaison bytewise échouée (0passé/1échoué). Processus joint,0nouveauSwapout/Swapin ; prod restaurée SHAac5dfbdc, CLI6f/libe5 intacts. Artefacts negative-offset/negative-plan-result.json + log + identités ; ce négatif valide la sensibilité de cet oracle, pas la correction complète.

- 45-Q/R processus f02-v1-micro : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/light-v1/f02-v1-micro-plan-result.json.

- F02-v1 micro projection complète terminé :96échantillons×32forwards,3chauffes/bras,12roundsAB/BA,bitexact/nonempty sur tous. GDN0B1 OFF312,60→ON283,46µs (+10,28% débit local), B2386,81→382,95µs (+1,01%) ; QSA15B1282,65→283,25µs (−0,21%), B2325,69→327,14µs (−0,44%). Mélange : pas de gain modèle établi ni retrait décidé. Processus joint,0nouveauSwapout/Swapin. Artefacts light-v1/{micro.json,micro-summary.json,f02-v1-micro-plan-result.json}. Audit adaptation et captures prévus pour vérifier le mécanisme réellement exécuté avant décision.

- 45-Q/R processus f02-capture-v1-OFF : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/captures-v1/OFF-plan-result.json.

- 45-Q/R processus f02-capture-v1-ON : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/captures-v1/ON-plan-result.json.

- F02 capturesOFF/ON réalisées séparément :3projections par bras, sorties exactes fixtures, requêtesF02 attendues (GDN/QSA1ON, QKV0). Deux processus joints,0nouveauSwapout/Swapin. Limite1,5Gio commune respectée ; captures-v1/{OFF,ON}/metadata.json. Décompte dispatchs encore à inspecter physiquement, aucune latence native déduite du replay. CI complétée de4lignes pour les2scriptsinspecteur (format/lint/compile/selftest52) ; YAML PR/main passe, actionlint absent et aucunrunGitHub de cet état local. Identitécapture599sources conserve les positifs574sources antérieurs, deltaCI/contrôleurPython explicite.

- F02 inspection Xcode27.2 sans profilage supplémentaire : GDN0out8→5dispatchs etQSA15out8→5,2commandbuffers/1computeencoder chacun. ContrôleQKVOFF6 ; QKVON nonencoreinspecté (dialogueGoTo incohérent, Xcode quitté via menu). AucuntempsGPU déduit. Voir captures-v1/dispatch-inspection.json. Audit deuxagents : voiefast réellement appelée, flagsloadseulement, aucun nouveau readback/eval/sync/SSD, pas de copie contiguë production démontrée, donation/volatile/registres restent limites et aucun défaut concret justifiant correction. Micro32forward+eval isolés ne mesure pas la soumission accumulée48couches : poursuitequalité puis piloteprévu justifiée par dispatchssupprimés, pas par le+10% local dépendant du premierOFF haut.

### POSTP08-F02-48 — complément qualité déjà prévu, avant ajout du test

Étendre le test léger à48out (36GDN+12QSA), B1/B2×F16/F32=192cas. Même checkpoint, entrées déterministes distinctes ligne/couche, candidat flag réellement chargé=true et batch=true, oracle scalaires indépendants du candidat (dense_epilogue=false explicite), bytes/formes/counts/finitude +1requête/lastrows, absence de readback dans forward et repriseOFF. Les fixtures externes du testcomponents48couches×au moins5positions restent preuve indépendanteB1 distincte de cet oracle stockB2. Ancien testflash_reference_batches4poids utilise F02 des deuxcôtés sousenv1 et ne suffit pas comme oracleF02 ; ne pas le qualifier autrement. Ajouter testcfgseulement, production/nativeCLI6f inchangés ; rebuildlibisolé,fmt/Clippy, rerun uniquement contrôlesaffectés et nouvellecouverture. Sources nouvellesfigées ensuite, ancrew1 inchangée ; pasGPU pendantbuild.

- F02 capture complément : QKVON lu après redémarrage de Xcode,6dispatchs confirmé ; contrôle6→6 inchangé. Sixcaptures inspectées, workload arrêté et Xcode quitté. L’échecUI antérieur reste consigné ; aucun nouveau benchmark ni échantillon remplacé.

- F02-48 testcfg192cas ajouté ;fmt--check etClippyreleaseMLX/chatalltargets strict passent, rebuildlibseul en cours. Aucun changementproduction/CLI6f niGPUpendantbuild. Logs quality48-v2/checks.json ; qualificationphysique nonencorelancée.

- 45-Q/R processus f02-quality-v2-all48 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/quality48-v2/physical-plan-result.json.

- F02-48 physique terminé :192comparaisonsON et192reprisesOFF sur48poids/B1B2/F16F32, oracle stock explicitementOFF,1requêteON par cas, bytes/formes/finitude corrects. Libv243c55cd1 ; processusjoint0newswap. quality48-v2/physical-plan-result.json, identité606sources conservée physical-identity-v2.json. SourcesproductionCLI6f/Kani inchangées, seuleadditioncfgtest. Admission3snapshots20s :12,82/12,81/12,84Go ≥10,5Go,secteur/quiet0newswap.
- Préflightbridge réel refusait les2goldens absents de l’identité. Réparations de métadonnées interrompues : hypothèse fausse de cheminsmiroirs déjàgelés, puis miroirDocuments inexistant ; un appelrunner dépendant lancé trop tôt a lui-même refusé identitéabsente avantPID. AucunprocessusGPU/modèle/bridge surceséchecs. Correctiondonnéesseule : gel des2goldensréels, SHA MAINhistorique076a…,HOLDa02e… et FNV128historiques f6b5f974c6db2e7a/9d02c1a97e015196 vérifiés ; identitéfinale608sources distincte et18préflightspassent. Anciennepreuve606 conservée. Aucuncode/argv/modèle/protocole changé. Voir prepared/final-preflight.json.

- 45-Q/R processus f02-quality-v2-oracle : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/model-quality-v2/oracle-plan-result.json.

- 45-Q/R processus f02-quality-v2-components48 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/model-quality-v2/components48-plan-result.json.

- 45-Q/R processus f02-quality-v2-pair : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/model-quality-v2/pair-plan-result.json.

- 45-Q/R processus f02-quality-v2-mtp : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/model-quality-v2/mtp-plan-result.json.

- F02 qualitéMTP : le plan initial couvrait target/paires/session mais omettait le sélecteur de tête indépendante pourtant prévu dans F02-01. Avant sonPID, ajout du test existant flash_mtp_head_matches_reference_and_cache_only avec oracleheld02 (stages/logits/caches byte-exact, entrées invalides/cache-only/reset) ; même libv2,envF02=1,3Gio,ancrew1,identitésource+fixtures dédiée head-identity.json,aucun nouveaucode/build/essaioptimisation. ModèlesAR/components48/paires déjàpassés,0newswap,processusjoints ; sessionMTP en cours.

- 45-Q/R processus f02-quality-v2-mtp-head : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/model-quality-v2/head-plan-result.json.

- 45-Q/R processus f02-quality-v2-dflash : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/model-quality-v2/dflash-plan-result.json.

- F02 qualitémodèle complète réussie :6sélections séparées (ARoracle,components48,paires,sessionMTP,têteMTPheld02/10positions,DFlash36préfixes/largeurs1..8), chaque1passé0échoué0ignoré, joints,0nouveauSwapout/Swapin. Bitexact auxfixtures quandasserté (logits/récurrents/composantsattention/têteetcaches), formes/counts/finitude et contratsserial vérifiés ; layer_iAR seulementforme/finitude et testsserialcorrélés distingués de référencesindépendantes. Voir model-quality-v2/summary.json etlogs, lib43c55cd1. Début bridge17AC pourAR/MTP/DF avecCLI6f,sansperformance128encore. Identité608sources contient bienbenchscript/tests malgréancienchampdescriptifexcluded_unconsumed_editing_files conservé/stale.

- 45-Q/R processus f02-bridge17-AR-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/prepared/f02-bridge17-AR-1-A-plan-result.json.

**F02 inspection f02-bridge17-AR-1-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-dense-epilogue-20261031/prepared/runs/f02-bridge17-AR-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus f02-bridge17-AR-2-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/prepared/f02-bridge17-AR-2-C-plan-result.json.

**F02 inspection f02-bridge17-AR-2-C : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-dense-epilogue-20261031/prepared/runs/f02-bridge17-AR-2-C/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus f02-bridge17-MTP-1-A : **failed_or_interrupted**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/prepared/f02-bridge17-MTP-1-A-plan-result.json.

**F02 inspection f02-bridge17-MTP-1-A : failed_external_inspection.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-dense-epilogue-20261031/prepared/runs/f02-bridge17-MTP-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- F02-w1 INTERROMPU pendant chauffe bridge17MTP-A (flagF02=0), après2chauffes/0mesure : Swapouts262144→786432B, soit524288B nouveaux (512Kio),Swapins0. Garde0nouveau arrêt24,55s, exit−15,reapedTrue ; aucunmodèle/compilateur restant. Rapportbridgeincomplete rejeté parinspecteur, aucune parité complète/performance validée. AR17A/C précédents restent compatibilitévalidée avantincident, pasgain. Aucunpilote128 niDFbridge/MTP-C lancé. Ancrew1 ne sera ni abaissée ni réancrée automatiquement aprèsincident. Analyse ressources et étatprototypeOFF en cours ; preuves prepared/f02-bridge17-MTP-1-A-plan-result.json etruns/.../report.json.

### POSTP08-F02-S32 — amendement explicitement autorisé avant correction/reprise

Utilisateur : « Oui, plafond total de32Mio ». Conserver ancrew1 originale/262144B,512Kioincident déjàconsommés ; plafondcumulatif32Mio (33554432B) depuiscetteancre, pasparprocessus et aucunréancrage. Toutesautresgardes restent inchangées (Swapin≤256Mio,quiet/secteur,1modèle,RSS≤10Gio,foot/pic<12GB,admission10,5Go,timeout/silence). Qualités etAR17A/C complets antérieurs conservés, MTP17Ainterrompu échoué nonréutilisécommesuccès.

Avant toutnouveauPID : contrôleur dédié minimal réutilisant superviseur, cap32fixe et observationsd’échec exactes ; inspecteur existant avecbudgetexpliciteaccordmanifest/identity/anchor, défaut0 préservé, refuscapabsent/invalide et dépassementcumulatif/counterinvalides ; tests déterministes auxbornes0/32Mio+1 etnégatifs, toolCPUonly, CrossHair absentdiagnostic conservé. Snapshotssources0avantédition dans swap32-amendment. Nouveau manifeste/identité S32, noms/sorties fraîches pour les essaisrestants, ordreAC17/ACCA128 inchangé ; ancienAR17 contrôlé puisréutilisésansGPU. MêmesCLI6f/lib43c55/flags/modèle/cache3Gio/readers4. Aucuneactivationcandidate ni gaininventé. Étatpréenregistré avantédition/reprise.

- F02-S32 contrôleurs prêts/qualifiés :48tests garde CPU (vrai superviseur/fauxenfants joints,overshoot/timeout/admission/types/reset/ancre) +89casinspecteur (52existants+37S32,17positifs72refus) passent ; mutationsplafond supprimé/cap+1 détectées etrestaurées. Ruff/format/compile/YAML PR/main passent, KaniF02conservé ; CrossHair absentdiagnosticexit1, aucunepreuveformellePython/CIremote. R1garde42passés4échecsfixtureMONITOR/chdir conservés puis48/48 sansrelaxergarde. Capfixe32Mio cumulé/ancre052bdca4, maximaavantrejet. Sourcesauditées2eagent ; contrôlepériodique≈2s, pasquotaOSinstantané.
- S32 identitéfigée 636sources, CLI6f/lib43c55inchangés ;18préflightspassent. DeuxAR17réutilisés parpreuve dérivée sansécraseranciennesinspections,16plansrestantsàsortiesfraîches (MTP17Ainterrompu nonréutilisé). Nouvelleadmission14,15/14,20/14,18Go ; cumulativeSwapout512Kio stable,aucunréancrage. Voir final-identity-s32.json/prepared-s32/* etswap32-amendment/{runner-verification.json,inspector-checks.json}. RepriseMTP17A prévueavantautresbridge/pilotes.

- 45-Q/R processus f02-s32-bridge17-MTP-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/f02-s32-bridge17-MTP-1-A-plan-result.json.

**F02 inspection f02-s32-bridge17-MTP-1-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/runs/f02-s32-bridge17-MTP-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus f02-s32-bridge17-MTP-2-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/f02-s32-bridge17-MTP-2-C-plan-result.json.

**F02 inspection f02-s32-bridge17-MTP-2-C : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/runs/f02-s32-bridge17-MTP-2-C/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus f02-s32-bridge17-DF-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/f02-s32-bridge17-DF-1-A-plan-result.json.

**F02 inspection f02-s32-bridge17-DF-1-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/runs/f02-s32-bridge17-DF-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus f02-s32-bridge17-DF-2-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/f02-s32-bridge17-DF-2-C-plan-result.json.

**F02 inspection f02-s32-bridge17-DF-2-C : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/runs/f02-s32-bridge17-DF-2-C/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- F02-S32 bridge17AC terminé AR/MTP/DF : tokensgolden/forme/modes/compteurs/reader+processusjoints/foot+pics<12GB passent (ARréutiliséavantincident0 ;MTP/DFfreshS32). ZéroSwapout additionnel dansces4processusS32, cumulglobaltoujours512Kio depuisw1. Vitesses17descriptives seulement, nonpiloteéquilibré ; MTPA/Ccompteurs8proposés8acceptés8blocs identiques. Débutpilote128ARACCA selonprotocole, pasencoregainvalidé.

- 45-Q/R processus f02-s32-pilot128-AR-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/f02-s32-pilot128-AR-1-A-plan-result.json.

**F02 inspection f02-s32-pilot128-AR-1-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/runs/f02-s32-pilot128-AR-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus f02-s32-pilot128-AR-2-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/f02-s32-pilot128-AR-2-C-plan-result.json.

**F02 inspection f02-s32-pilot128-AR-2-C : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/runs/f02-s32-pilot128-AR-2-C/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus f02-s32-pilot128-AR-3-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/f02-s32-pilot128-AR-3-C-plan-result.json.

**F02 inspection f02-s32-pilot128-AR-3-C : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/runs/f02-s32-pilot128-AR-3-C/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus f02-s32-pilot128-AR-4-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/f02-s32-pilot128-AR-4-A-plan-result.json.

**F02 inspection f02-s32-pilot128-AR-4-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/runs/f02-s32-pilot128-AR-4-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- F02-S32 AR128ACCA terminé :4processus joints, sortiesgoldens128/mode/counters/mémoire conformes,0swapadditionnel(cumul512Kio). Débitagrégé mesuresseules A10,362654586→C10,680156742tok/s (+3,06%observé), préfillréel10,213598334→10,649524280tok/s (+4,27%observé). Mais A1→A4 :decode10,585675→10,148837(−4,13%),préfill10,546421→9,901140(−6,12%,MAIN−11,45%) ; C2→C3decode10,784553→10,577762(−1,92%). Touséchantillonsconservés,aucuneexclusion/retestpourstabiliser. Gaincausalnonétabli,aucuneactivation. Analyseindépendante/auditconditions avantdéciderMTP/DF128préenregistrés ; voir prepared-s32/AR128-root-summary.json etraw/inspections.

- F02 décision aprèsAR128/contre-audit : ARresteNONCONCLUANT (agrégatpositif maisdérive), candidatOFF. PoursuivreUNEFOIS MTP/DF128 déjàpréenregistrés pourleurformeB2 distincte (DF17directionnel+3,50%, qualitéexacte), sansrejouerARni modifiercode/source/paramètres. Cecomplémentdemode netransformera pasARen gain établi ni autorisation d’activationgénérale. Avisindépendant prepared-s32/AR128-independent-analysis.json,636sources/4binsréhashésidentiques. Compressionlogiqueobservée0,750→1,510Go corrélée à l’ordre, pascauseprouvée.
- F02 auditmémoirelectureseuleprévu : relirehistoriquesHENK0O05/résidencewiredrejetéeet52DFlashsource/sonde0, chercherpolitiquedéjàprésenteetportéedescompteurs avantd’attribuerdérive. Aucunnouveauprototype/mémoirewired/benchdiagnostique autorisé par cettesimplecorrélation ; seulsMTP/DF128 en cours restentmesures.

- 45-Q/R processus f02-s32-pilot128-MTP-1-A : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/f02-s32-pilot128-MTP-1-A-plan-result.json.

**F02 inspection f02-s32-pilot128-MTP-1-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/runs/f02-s32-pilot128-MTP-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus f02-s32-pilot128-MTP-2-C : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/f02-s32-pilot128-MTP-2-C-plan-result.json.

**F02 inspection f02-s32-pilot128-MTP-2-C : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/runs/f02-s32-pilot128-MTP-2-C/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus f02-s32-pilot128-MTP-3-C : **failed_or_interrupted**, joint=True ; docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/f02-s32-pilot128-MTP-3-C-plan-result.json.

**F02 inspection f02-s32-pilot128-MTP-3-C : failed_external_inspection.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-dense-epilogue-20261031/prepared-s32/runs/f02-s32-pilot128-MTP-3-C/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- F02-S32 MTP128C3 INTERROMPU après4,11s : gardequiet a détecté cargo43101 install wasm-bindgen-cli0.2.105 --locked, concurrent autrechat/projetnomad (sourceuserétaitpriorityattendreautrechat). Processusbenchmarkjoint,aucunéchantillonC3validé ; rapport/inspectionfailedconservés. MTP128A1/C2 completsavantinterruption, paritégolden/countersidentiques ; nouveauxSwapoutsrespectifs1638400B/589824B consignés, cumulorig total2752512B. Pasderéinitialisation/réessaiactif pendantcompile ; attenteotherchat, futureseulevalidationinterrompueàprére-enregistrer soussortiefraîche avantreprise.
