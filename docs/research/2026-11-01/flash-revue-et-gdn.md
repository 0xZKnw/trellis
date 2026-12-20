# Flash · revue et GDN — 2026-11-01

[Journal du mois](../2026-11.md) · [Recherches](../README.md)

### POSTP08-LOCAL-REVIEW-02 — reprise et priorité au profil/code local (1 novembre 2026)

Demande utilisateur : finir la comparaison, puis chercher dans nos profils et notre
code les coûts supprimables et les pièges, sans choisir d'abord des kernels amont.
Avant nouvelle recherche : revue CPU/lecture seule P08r2/r3, F02 et historiques
T01/T04/T17/T18/cache ; tracer les appels production et les recouvrements réels.
Distinguer temps GPU utile, soumission CPU, attente dépendante et I/O conditionnelle ;
aucune addition des postes recouvrants ni plafond par fonction déduit d'échantillons.
Livrable : classement étayé, tests falsifiables, plafonds bornés ou non mesurés,
risques numériques/mémoire/ordonnancement ; pas de nouveau prototype dans cette revue.

F02 reste prototype OFF, AR non concluant, MTP128 incomplet après C3 interrompu
par compilation externe, DF128 non lancé. Autre chat maintenant idle et aucun
compilateur actif observé. Avant reprise : nouvelle admission 3 instantanés/20s,
même ancre originale et plafond TOTAL32Mio autorisé, identités inchangées.
Premier instantané disponible ≈6,96Go <10,5Go : aucun PID modèle lancé.
Si confirmé, garder la campagne interrompue pour ressources et avancer seulement
la revue indépendante, sans abaisser les gardes ni redemander plusieurs fermetures.
Un C3 éventuel utilisera une sortie fraîche ; anciennes preuves conservées et
longue interruption explicitement distinguée d'un ACCA continu.

- POSTP08-LOCAL-REVIEW-02 admission terminée :6,714/6,547/6,160Go, seuil10,5Go
non atteint, secteur/quiet, aucun PID modèle lancé.636sources/4binaires inchangés.
Cumul original15 400 960B Swapout (14,6875Mio),5 570 560B Swapin ; plafond32Mio
inchangé, consommation hors campagne pendant l'attente distinguée des essais.
Preuve F02/resume-20261101/admission.json. F02 MTP/DF reste interrompu pour
ressources, pas rejeté numériquement, pas de reprise C3 mélangeant silencieusement
les conditions du31octobre et1novembre.
- Filtre sur traces existantes prévu avant calcul : compter/coûter les fstat du
vrai fill_many→TensorInfo::source et Array::read_records dans la fenêtre P08r3
76–115 ; reprendre parser/calage/40sorties existants, vérifier identitéPID/TID,
comptages preadv/octets et fenêtres. Distinguer somme temps syscall, overlap GPU
et coût hôte inconnu. Pour T18b, calculer seulement la disponibilité précoce
premier→dernier expert et l'intersection avec la queue conditionnelle des lots ;
ce n'est pas une simulation de gain (coût Cold/soumissions et nouvelle contention
inconnus). Aucun nouveau profil ni benchmark GPU/SSD exécuté.

- POSTP08-LOCAL-REVIEW-02 terminé en lecture/analyse seule : rapport
`docs/measurements/post-p08-local-review-20261101/README.md`, contre-audit
independent-review.md et trace-filter-independent-audit.{md,json}.
Le recalcul indépendant XML reproduit5985preadv/7469351820B/1696lots,40sorties,
calage−26989±1375ns et affectation unique. Doublesfstat :0,126153525ms/sortie
wall, dont0,005155450ms sansGPUActive ; faiblepriorité, pas le coût total des
vecteurs/validations. Huitcputime>duration du provider conservés, pas de partition
CPU+wait. L'auditindépendant r1 avait inclus40fstatembedding : erreur de filtre
conservée puis corrigée, résultatroot inchangé.
- Avance premier→dernierretourCold15,848011075ms/sortie, aprèsfrontièreGPUfixe
15,532648225ms ;1381lotsmultijobs/1696. Disponibilité du premierjob seulement,
pas cohorte utile publiée ni gain/plafondcausal ; coûtsCold/soumissions/merge/
contention non soustraits. T18b mérite un crible borné, pas un port immédiat.
- Premier petit essai recommandé : vérifier le travail réellement exécuté par
le cast immuable conv GDN F16→F32 répété36couches, puis seulement si évitable le
préparer àload sans changer l'arrondiF16 ni les kernels. Temps propre/plafond
non mesurés ; payloadnet+2,8125Mio si ancienF16 libéré. Nouveau prototype ou
mesure de cette piste NON lancé ; P01/P01B/P01L,73T,T01A etPOSTPROFILE03 déjà
essayés ne sont pas proposés à nouveau sans changement de mécanisme.
- Vérification documentaire/diffcheck/liens passée ;636sources/4binairesF02
inchangés, aucun code exécutable/CI changé ni test GPU/build/proof relancé.
`post-p08-local-review-20261101/final-checks.json`. F02 reste INTERROMPU pour
marge mémoire, ARNONCONCLUANT, MTP128incomplet, DF128nonlancé, prototypeOFF ;
README/checkpoint actualisés. Aucune activation/app/push/merge/publication.

### POSTP08-GDN-CONST-01 — poids conv préparés une fois, avant implémentation/test

1 novembre2026, utilisateur « vas y test » après LOCAL-REVIEW-02. Nouveau
mécanisme : hoister seulement transpose/cast F16→F32 immuables de Gdn::convolve
au chargement, conserver produit/somme/SiLU/normes/epsilon et tout kernel stock.
Ce n'est ni T17 ni un nouveau kernel ; gains et dispatchs propres non mesurés.
F02 reste OFF/nonconcluant et MTP/DFinterrompus. Archiver sources F02 courantes
avant nouvelle édition ; cette nouvelle identité ne revendique pas ses mesures.

Prototype minimal à flag strict MLXL3_FLASH_PREPARED_CONV=0|1,défaut0.
Gdn::load part toujours du vrai half_weight F16, transpose vers[1,4,10240],
convertit F32 et matérialise une fois siON. Garder un Option<Array> préparé
pour A/B exact sur mêmebinaire ; ancienpoidsF16 conservé donc surcoût payload
5,625Mio/36couches (ne pas annoncer le net2,8125Mio avant retraitancienbuffer).
Appelants mono, forward_rows2..8, ARpréfill/décode, MTP/DFlash inchangés.

Qualité avant vitesse : fixture externe GDN couche2 ≥5positions/stages, stock
explicitementOFF facecandidat réellementchargéON, formes/counts/finitude et
bytes outputs/histoires/états ; 1..8lignes/préfixes/répétitions/reset. Vérifier
coefficient préparé contre transpose+conversionCPU f16 indépendante, sans
bypasser l'arrondiF16 ; mutant décalant un coefficient/ligne doit être détecté.
Kani vraie fonction de préparation appelée avec bitsF16 symboliques (échecFFI
possible à consigner), fmt/Clippy/buildreleasemlxchat/suites applicables.

Puis crible composant GDNcomplet,couche2,pasconvolutionseule : entrées/poids
évalués,histoires/états identiques,3chauffes et12roundsAB/BA×16forwards+eval
parbras, B1 puis B2/4/8 si qualité passe, durées construction+soumission+
complétion host séparées de toutelatenceGPUnonmesurée. CapturesOFF/ON B1
facultativesbornées512Mio pour vérifier cast réellement supprimé (aucun temps
replay assimilé au gain). Micro seul n'autorise aucuneactivation.
Si crible prometteur, oracles complets et bridgeAR/MTP/DF avantpilote128ACCA
surmêmeCLI flag0/1,préfill/décode séparés,conditions et dérives conservées.

Secteur/quiet/unmodèle, pasbuild/proveurpendantGPU ; légeradmission2Go/modèle
10,5Go×3instantanés20s, timeoutléger300s/modèle900s/silence180s,foot<12GB/RSS≤10Gio.
Conserver l'ancreoriginaleF02 et plafond TOTAL32Mio explicitementautorisé
(14,6875Mio déjàobservés,aucunréancrage),Swapin≤256Mio. Réutiliser superviseur
S32 éprouvé via nouvelleidentitésource/plan, pasdenouveaudriver. Aucunprototype
exécutéencore. Échecs conservés,audit adaptation avantretrait,pasapp/push.

- GDN-CONST-01 prototype localOFF prêt : seul coefficient conv immuable en
Option<Array>, préparation réellement àload aprèsF16 ; 2helpersoracles rendus
visibles au modulecfgtest. Aucune epsilon/kernelnouvelle. F02 sourcespré-édition
archivées dansbefore, comparaisonsF02 interrompues nonvalidantes pourcetétat.
TentativeKani réelle avecu16symbolique,40960F16,mêmehelperMLX,forme/dtype et
extrémitésF32/unwind3/sansassume : écheccompilationICEintrinsics.rs243,4,85s,
0obligation vérifiée ; harness utile conservé, logs kani-real-mlx*. AucunGPU.
CI PR/main inspectée :buildMLX etClippytoustargets couvrent changements ; tests
physiques modèle àexécuter explicitement localement, aucunrunremoteprétendu.

- 45-Q/R processus gdnconst-quality : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-gdn-constants-20261101/gdnconst-quality-plan-result.json.

- 45-Q/R processus gdnconst-invalid : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-gdn-constants-20261101/gdnconst-invalid-plan-result.json.

- 45-Q/R processus gdnconst-ordinary-mlx : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-gdn-constants-20261101/ordinary-mlx-plan-result.json.

- GDN-CONST-01 qualitév1 passée :fmt/Clippyreleasemlxchatalltargets strict,
CPU174passés/8ignorés ; libtestrelease0c9d8f000655bbce77d47fa9a932025fdaf2e002c2278dec9dfb2f046cfbbe2e,
641sources figées.1testGPUqualité réel :36poids/1474560coefficients contre
transposeCPUdesbitsF16,5positions/stagesexternes,cohortes1..8 etpréfixes/
histoires/états/continuation byte-exacts,invalidesatomiques/resetetmutation
coefficients détectée puisrestaurationpassent. Testflaginvalidé avantpoids1/1,
suiteMLX202passés/187ignorés (ignorés nonexécutés).3processusjoints,0swapnouveau
parprocessus,ancreoriginaleinchangée. Aucun gainvitesseencore ; microalterné
préenregistréàlancer surlemêmebinaire/source sanscompilation concurrente.

- 45-Q/R processus gdnconst-micro : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-gdn-constants-20261101/gdnconst-micro-plan-result.json.

- GDN-CONST-01 microv1 terminé1/1,1536forwards/96samples/24chauffes,bytes/states
exacts,3,04s test,processusjoint0swapnouveau. B1OFF762,376→ON734,113µs(+3,85%
agrégé), B2801,189→799,403(+0,223%), B41310,059→1307,509(+0,195%),
B82323,042→2310,500(+0,543%). B1A612..1409µs/C608..1497µs etA1ère→2emoitié
−30,67% : pas de gainB1 établi, toussamples conservés. Plafond/globalgain inconnu.
Analyse2eagent concordante ; micro-summary.json. Modèlecomplet nonmesuré,
disponibilitéobservée~9,5Go<10,5Go.

### POSTP08-GDN-CONST-01-R2 — audit d'adaptation et contrôle affecté, avant édition

Audit révèle un surcoût concret ajouté : Some(prepared).try_clone() alloue un
wrapperC++newmx::array parconvolve. Remplacer uniquement ceclone par un emprunt
aucoefficientpersistant ; temporairestock construit seulementdansNone. Pasde
copieGPU attribuée auclone ni promesse quececoutexpliquelechrono. Anciennev1
archivée avecsesrésultats ; pasderejetavantcettecorrectionlocale.
Ajoutercapturecfgtest GDNcomplet B1OFF/ON, mêmesentrées/étatdéjàévalués,
paritéoutput/histoire/état aprèscapture,limitecumulative512Mio. Lire nombreet
naturedispatchs sansutiliser le replay commegain. Format/Clippy/buildlibv2,
refairequalité1..8 etmicroidentique96samples parcequelecheminONachangé ;
aucunautreparamètre/répétition/exclusionmodifié. Kanihelperinchangé : diagnostic
ICEv1 resteapplicable(nonpreuve), aucune nouvellepropriétéCPUinventée.
Ancre/budget32Mio etgardes inchangés ; GPUaprèsfinbuilduniquement. Modèlecomplet
restera conditionné àadmission10,5Go etintérêt, aucunactivationautomatique.
