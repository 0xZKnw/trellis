# Flash · composition après P08 — 2026-11-01

[Journal du mois](../2026-11.md) · [Recherches](../README.md)

### POSTP08-POLICY-02 — conservation et composition, décision du 1 novembre 2026

Demande utilisateur : remplacer les critères qui éliminent les petits candidats
à cause du bruit. Procédure courante et AGENTS.md révisés : aucun seuil de gain
individuel ; conservation expérimentale distincte d'un gain confirmé ; petits
ensembles compatibles évalués globalement ; audit/ablation ciblée si besoin.
Les résultats historiques restent inchangés. Aucun benchmark requis pour ce
changement documentaire, aucun seuil mémoire ni contrat numérique modifié.

Application à GDN-CONST-01 : **prometteur conservé pour composition**, qualité
composant v1 validée, petits signaux positifs B2/4/8, B1 dispersé, gain modèle
non mesuré. Ce candidat n'est ni rejeté ni supprimé ; défaut OFF pendant la
qualification de la composition, coût supplémentaire borné à 5,625 Mio de
payload pour les 36 couches. F02 reste lui aussi disponible, avec ses limites
AR/MTP/DF déjà documentées ; aucun gain combiné encore mesuré.

Amendement prospectif R2 avant édition/lancement : correction clone→emprunt
inchangée, mêmes qualité 1..8 et micro 96 samples sur le nouveau binaire ; la
capture Xcode devient **diagnostic différé, non requis pour conservation**,
car elle n'adresse pas ici une correction non résolue. Aucun code de capture
ajouté. Réutiliser CPU174 et tentative Kani v1 (ICE avant obligations, pas preuve)
pour leurs parties inchangées ; Clippy/build réel et suite MLX finale à refaire.
Pas de modèle complet ni de nouvel ensemble lancé dans cette sous-étape ; son
protocole et les chemins modèle/bridge seront qualifiés séparément avant pilote.
État : règles appliquées ; R2 en cours, résultats v1 intacts.

- 45-Q/R processus gdnconst-quality-v2 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-gdn-constants-20261101/gdnconst-quality-v2-plan-result.json.

- 45-Q/R processus gdnconst-micro-v2 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-gdn-constants-20261101/gdnconst-micro-v2-plan-result.json.

- 45-Q/R processus gdnconst-ordinary-mlx-v2 : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-gdn-constants-20261101/ordinary-mlx-v2-plan-result.json.

### POSTP08-GDN-CONST-01-R2 — résultats et conservation, 1 novembre 2026

Qualité physique R2 passée 1/1 (36 poids, 1 474 560 coefficients, 5 positions
externes, cohortes 1..8, sorties/états/histoires/préfixes byte-exacts, erreurs,
reset et mutant détecté/restauré). Le seul delta source R2 est le clone du
coefficient remplacé par un emprunt ; mêmes calculs, tests et fixtures.
Binaire `605f18cd29014964ba4781d64a88fb1af29432ee09429d59b7e3667dcd1e6005`,
644 empreintes, [identité](../../../docs/measurements/post-p08-gdn-constants-20261101/identity-v2.json).
Format et Clippy `--release --features mlx,chat --all-targets -- -D warnings`
passent, build réel réussi. Test qualité joint, 0 nouveau Swapout.

Micro R2 passé 1/1 : même protocole 96 samples / 1536 forwards / 24 chauffes,
aucune exclusion, parité exacte. OFF→ON µs par forward GDN complet :
B1 744,018→673,144 (+10,53 % agrégé mais médiane appariée +1,11 %, plage
−2,37..+80,86 % et dérive OFF première/seconde moitié +33,89 %) ;
B2 802,313→796,553 (+0,72 %), B4 1312,991→1305,971 (+0,54 %),
B8 2334,288→2313,351 (+0,91 %). Petits signaux positifs conservés ; aucun gain
B1 stable ou gain modèle déclaré. Les processus v1/v2 distincts ne permettent
pas d'attribuer leur différence au seul retrait du clone. Processus joint,
0 nouveau Swapout ; cumul ancre originale 14,6875 Mio sur les 32 Mio autorisés.
[Brut](../../../docs/measurements/post-p08-gdn-constants-20261101/micro-v2.json),
[résumé](../../../docs/measurements/post-p08-gdn-constants-20261101/micro-summary-v2.json).

Décision : **prometteur conservé pour composition**, défaut OFF, aucune
activation de l'app. La taille du signal ne motive pas son retrait ; pas de
nouvelle série pour améliorer les chiffres. Capture différée et gain global
non mesuré ; admission observée 8,75 Go sous les 10,5 Go du modèle complet,
aucun chargement modèle tenté. Suite MLX finale en cours à cette entrée.

Clôture R2 : suite MLX finale **202 passés, 0 échec, 187 ignorés** (19,25 s
hors lancement), processus joint ; tous les trois reçus R2 inspectés, aucun
processus restant. Recalcul indépendant des 96 samples concordant. Format et
`git diff --check` finaux passent. Kani non vérifié (ICE v1 inchangé) ; pas de
capture, de vrai bridge/modèle complet ou de composition R2 encore exécutés,
aucune CI distante du code local non publié. Les tests légers R2 sont terminés,
le candidat est **conservé**, la validation modèle/composition reste à faire.
[Rapport et commandes](../../../docs/measurements/post-p08-gdn-constants-20261101/README.md),
[checkpoint](../../../docs/measurements/post-p08-gdn-constants-20261101/checkpoint.json).
POLICY-02 appliquée et relue indépendamment ; aucun changement de garde mémoire,
d'app installée, aucun commit/push/publication.

### POSTP08-COMPOSE-01 — tok/s GDN, F02 et composition, préenregistrement 1 novembre 2026

Demande utilisateur : mesurer les tok/s du candidat GDN et reprendre le précédent
F02 pour décider de leur conservation/activation. Nouvelle fenêtre, mêmes
sources GDN R2 / F02 actuelles ; les mesures F02 historiques et leurs interruptions
restent distinctes. Pas de correction moteur prévue avant qualification ; nouveau
CLI release sur les sources courantes, libtest GDN R2 605f18cd déjà figée.

Quatre configurations isolables, flags lus au chargement en processus propres :
A=(PREPARED_CONV0,DENSE_EPILOGUE0), G=(1,0), F=(0,1), C=(1,1).
Même M5/24Go, checkpoint65c89531 EXL3 2,05bpw, draft a22a1744 pour DF,
cache experts3Gio/53slots×48,4lecteurs,64Mioalloc,MLX40/40,Hot/Wide/Unique/overlap1,
lookahead0,T04/T05/T17/T18off,préfillheads1. Surcoût GDN5,625Mio de payload,
F02 qualification historique conservée avec ses limites.

Qualité avant pilote : réutiliser tests composant GDN R2 et F02/192projections,
Kani F02/limitationKaniGDN, identités vérifiées. Refaire les oracles modèle
logits/états et transactions/acceptation/rollback sur G seul et C composé,
AR/paires/MTP/DFlash ; propriétés exactes et sélection non vide. Le parcours
F seul reprend le coefficient stockNone inchangé et sa qualité F02 historique,
complété par le vrai bridge sur nouveauCLI. Pour chaque mode AR/MTP/DF et chaque
configuration A/G/F/C, bridge17 avant pilote de ce mode, goldens externes MAIN/HOLD,
2chauffes +2réponses contrôlées ; un texte exact ne remplace pas les oracles.

Pilote128 : AR puis MTP puis DF, ordre fixé **A G F C C F G A** par mode,
8processus×3modes au maximum pour la matrice initiale. Chaque processus :
chauffe MAIN/HOLD puis mesure MAIN/HOLD (87/82tokens entrée,128sorties,
127transitions),1répétition aprèschauffe ; 48chauffes+48mesures au total.
Comparer débits agrégés à travail égal, mesures appariées parprompt, dispersion,
TTFT/préfill, propositions/acceptations et mémoire. Toutes données conservées.
Pas d'addition des gains individuels, pas d'attribution de leur somme au paquet.

Décision selon POLICY-02 : pas de seuil de gain individuel ni rejet sur dérive
seule. Si gain cohérent d'une configuration sans régression pratique des modes,
retenir cette portée ; si ambigu, code conservé expérimental et au plus une
confirmation A/C/C/A ciblée du meilleur candidat après audit prospectivement
consigné, jamais sélection de seuls runs favorables. Si coût reproduit,
audit adaptation puis ablation ciblée ; aucune activation aveugle du paquet.
Avant défaut ON : qualité des modes servis et configuration finale contrôlées.
Pas de mise à jour de l'app/push/publication implicite.

Protocole ressources inchangé : secteur/quiet, un modèleGPU, aucun build/proveur
ou autre inférence concomitant. 3instantanés20s≥10,5Go avant premiermodèle,
recontrôle avant chaqueprocessus ; timeout900s/silence180s,waitbridge180s,
RSS≤10Gio,foot/picnatif<12GB. AncreoriginaleF02SHA052bdca4 inchangée,
TOTALSwapout≤32Mio (14,6875Mio déjàconsommés),Swapin≤256Mio ; pasderéancrage.
Observation avantpréparation : secteur,disponibilité~11,04Go,cumulstable.

Réutiliser runnerS32 et validateurs bridge/golden/mémoire. Adaptateur minimal
pour identité4bras et contrôle desdeuxflags, sanscopier l'inspecteur complet ;
prévoir testsCPU positifs/négatifs, report incomplet/flag absent/erroné/mode/
identité refusés et étatfailed nonmasqué. Pasdenouveaumoteur Python : il orchestre
le CLI Rust. Plans/manifeste/identité figés avant GPU, sorties distinctes.
État : **en préparation, aucun nouveau modèle lancé**.

COMPOSE-01 préparation : CLI release `mlx,chat` construit en 55,94s,
SHA2b0ab6951ef850baa2bc728bcd19060edfc8ac69bbf598cd230d5bb5452ff838,
aucune édition native supplémentaire. Neuf sélections qualité retenues après
revue indépendante : oracle/pair/MTP/DF sous G et C, components48 sous C.
Tête MTP externe QSA et qualité F02 seule réutilisées avec limites explicites
(`post-p08-compose-20261101/reused-evidence.md`). Admission initiale passée :
10,723/10,722/10,706Go sur20s, secteur/quiet, mêmes compteurs ; ne préjuge pas
la marge au lancement suivant. Aucun GPU COMPOSE lancé à cette entrée.

- 45-Q/R processus compose-quality-G-oracle : **completed_expected_outcome**, joint=True ; docs/measurements/post-p08-compose-20261101/quality/compose-quality-G-oracle-plan-result.json.

- COMPOSE-01 adaptateur d'inspection prêt : réutilisation du validateur F02
  (goldens/modes/compteurs/mémoire/jointure), préflight quatre bras A/G/F/C,
  deux flags strictement concordants plan/rapport, ordre aller-retour et sources
  figées. Aucun changement moteur/runner. **72 cas CPU passent** (36 positifs,
  36 refus), ainsi que les **89 cas historiques** inchangés (17/72).
  Mutation de la vraie comparaison report GDN dans une copie jetable détectée ;
  production intacte. Échec initial de la recherche textuelle du mutant après
  format conservé dans inspection-selftest-r1.log, corrigé avant r2 réussi.
  Ruff strict/format/py_compile/YAML/diffcheck passent. CrossHair tenté mais
  module absent : propriété non vérifiée formellement, aucune preuve inventée.
  CI PR/main complétée pour ces contrôles ; aucun run distant du code local.
  Résultat : docs/measurements/post-p08-compose-20261101/inspection-verification.json.
  Tests CPU terminés, aucun processus GPU/modèle lancé par cet adaptateur.

- 45-Q/R processus compose-quality-G-pair : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/quality/compose-quality-G-pair-plan-result.json.

- 45-Q/R processus compose-quality-G-mtp : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/quality/compose-quality-G-mtp-plan-result.json.

- 45-Q/R processus compose-quality-G-dflash : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/quality/compose-quality-G-dflash-plan-result.json.

- 45-Q/R processus compose-quality-C-oracle : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/quality/compose-quality-C-oracle-plan-result.json.

- 45-Q/R processus compose-quality-C-pair : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/quality/compose-quality-C-pair-plan-result.json.

- 45-Q/R processus compose-quality-C-mtp : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/quality/compose-quality-C-mtp-plan-result.json.

- 45-Q/R processus compose-quality-C-dflash : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/quality/compose-quality-C-dflash-plan-result.json.

- 45-Q/R processus compose-quality-C-components48 : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/quality/compose-quality-C-components48-plan-result.json.

COMPOSE-01 : neuf sélections qualité modèle passées, 9/9 tests explicites non vides, aucun ignoré/échec, sorties/logits/états exacts dans les domaines documentés ; tous processus joints, zéro nouveau Swapout. G et C couvrent AR/paires/MTP/DF, C les48composants ; quality-summary.json. Bridge AR puis pilote AR à lancer sur le CLI figé.

- 45-Q/R processus compose-bridge17-AR-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-bridge17-AR-1-A-plan-result.json.

**F02 inspection compose-bridge17-AR-1-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-bridge17-AR-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-bridge17-AR-2-G : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-bridge17-AR-2-G-plan-result.json.

**F02 inspection compose-bridge17-AR-2-G : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-bridge17-AR-2-G/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-bridge17-AR-3-F : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-bridge17-AR-3-F-plan-result.json.

**F02 inspection compose-bridge17-AR-3-F : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-bridge17-AR-3-F/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-bridge17-AR-4-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-bridge17-AR-4-C-plan-result.json.

**F02 inspection compose-bridge17-AR-4-C : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-bridge17-AR-4-C/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-pilot128-AR-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-pilot128-AR-1-A-plan-result.json.

**F02 inspection compose-pilot128-AR-1-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-pilot128-AR-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-pilot128-AR-2-G : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-pilot128-AR-2-G-plan-result.json.

**F02 inspection compose-pilot128-AR-2-G : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-pilot128-AR-2-G/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-pilot128-AR-3-F : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-pilot128-AR-3-F-plan-result.json.

**F02 inspection compose-pilot128-AR-3-F : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-pilot128-AR-3-F/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-pilot128-AR-4-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-pilot128-AR-4-C-plan-result.json.

**F02 inspection compose-pilot128-AR-4-C : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-pilot128-AR-4-C/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-pilot128-AR-5-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-pilot128-AR-5-C-plan-result.json.

**F02 inspection compose-pilot128-AR-5-C : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-pilot128-AR-5-C/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-pilot128-AR-6-F : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-pilot128-AR-6-F-plan-result.json.

**F02 inspection compose-pilot128-AR-6-F : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-pilot128-AR-6-F/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-pilot128-AR-7-G : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-pilot128-AR-7-G-plan-result.json.

**F02 inspection compose-pilot128-AR-7-G : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-pilot128-AR-7-G/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-pilot128-AR-8-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-pilot128-AR-8-A-plan-result.json.

**F02 inspection compose-pilot128-AR-8-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-pilot128-AR-8-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

COMPOSE-01 AR complet : 4 bridges17 +8 pilotes128 inspectés, 48 réponses chauffe comprise golden exactes, tous processus joints. Résultats agrégés AR-summary.json : [{'decode_tps': 10.48155, 'decode_gain_percent': 0.0, 'prefill_gain_percent': 0.0}, {'decode_tps': 10.41334, 'decode_gain_percent': -0.65075, 'prefill_gain_percent': 1.55049}, {'decode_tps': 10.45675, 'decode_gain_percent': -0.23655, 'prefill_gain_percent': -0.59461}, {'decode_tps': 10.57961, 'decode_gain_percent': 0.93561, 'prefill_gain_percent': 1.87795}] dans ordre A/G/F/C. Aucun échantillon exclu ; mix petit signal positif, pas un gain vers15tok/s ni interaction causale établie. Audit CLI sansflagperdu/fallbackglobal dans adaptation-audit.md. Continuer MTP/DF préenregistrés avant décision générale.

- 45-Q/R processus compose-bridge17-MTP-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-bridge17-MTP-1-A-plan-result.json.

**F02 inspection compose-bridge17-MTP-1-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-bridge17-MTP-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-bridge17-MTP-2-G : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-bridge17-MTP-2-G-plan-result.json.

**F02 inspection compose-bridge17-MTP-2-G : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-bridge17-MTP-2-G/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-bridge17-MTP-3-F : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-bridge17-MTP-3-F-plan-result.json.

**F02 inspection compose-bridge17-MTP-3-F : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-bridge17-MTP-3-F/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-bridge17-MTP-4-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-bridge17-MTP-4-C-plan-result.json.

**F02 inspection compose-bridge17-MTP-4-C : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-bridge17-MTP-4-C/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-pilot128-MTP-1-A : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-pilot128-MTP-1-A-plan-result.json.

**F02 inspection compose-pilot128-MTP-1-A : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-pilot128-MTP-1-A/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-pilot128-MTP-2-G : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-pilot128-MTP-2-G-plan-result.json.

**F02 inspection compose-pilot128-MTP-2-G : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-pilot128-MTP-2-G/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-pilot128-MTP-3-F : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-pilot128-MTP-3-F-plan-result.json.

**F02 inspection compose-pilot128-MTP-3-F : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-pilot128-MTP-3-F/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-pilot128-MTP-4-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-pilot128-MTP-4-C-plan-result.json.

**F02 inspection compose-pilot128-MTP-4-C : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-pilot128-MTP-4-C/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-pilot128-MTP-5-C : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-pilot128-MTP-5-C-plan-result.json.

**F02 inspection compose-pilot128-MTP-5-C : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-pilot128-MTP-5-C/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-pilot128-MTP-6-F : **completed_expected_outcome**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-pilot128-MTP-6-F-plan-result.json.

**F02 inspection compose-pilot128-MTP-6-F : passed_external_oracle_mode_and_memory_not_gain.** Preuve /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/runs/compose-pilot128-MTP-6-F/external-inspection-v2.json ; aucune validation de gain issue de cette seule réponse.

- 45-Q/R processus compose-pilot128-MTP-7-G : **failed_or_interrupted**, joint=True ; /Users/justin/.codex/worktrees/slotstream-flash/mix-stq1_0/docs/measurements/post-p08-compose-20261101/plans/compose-pilot128-MTP-7-G-plan-result.json.

### POSTP08-COMPOSE-01 — arrêt demandé par l'utilisateur, 1 novembre 2026

Utilisateur : « oublie ça ... passe à la 2eme proposition ». Arrêt immédiat de
la campagne, sans nouveau lancement : SIGINT au contrôleur propriétaire98599,
finally du superviseur arrête/joint le groupe de test ; exit130 du contrôleur.
MTP128 F6 venait de terminer et reste conservé ; G7 interrompu à8,94s, aucun
succès attribué à cette réponse partielle. A8 et tous les bridges/pilotesDF non
lancés. AR complet inchangé : A10,48155/G10,41334/F10,45675/C10,57961tok/s,
petit signalC+0,94%/préfill+1,88%, pasdevalidationgénérale. MTP4bridges+6pilotes
complets, matrice8 incomplète ; pasdegainglobalMTPdéduit. 9qualités,22processus
benchmark complets et1interrompu conservés. CandidatsGDN/F02 OFF, pasactivation.

Audit adaptation CLI fait avant toute décision : aucun flagperdu/fallbackglobal,
supplémentGDN cohérentavec5,625Mio ; limites allocations/donation/overlapnonisolées
consignées. L'arrêt est un changement de priorité utilisateur, pas une preuve
que l'idée soit inefficace. Aucun résultat effacé ni benchmark relancé pour
lisser le bruit. Reprise sur proposition2, expertsColdprêts avantjointureglobale.
