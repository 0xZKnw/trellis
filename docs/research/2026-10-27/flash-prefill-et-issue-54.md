# Flash · préfill et issue 54 — 2026-10-27

[Journal du mois](../2026-10.md) · [Recherches](../README.md)

### RESEARCH-2026-10-27-ISSUE54-READ — consultation demandée, suite d'inspection locale sans prototype

- Dernière issue du dépôt0xZKnw/mlxl3 parcréation/is:issue :54 « Decode et préfill :30pistes issuesde15projets, prioritésMetal/MLXetqualification », ouverte, créée/miseàjour2026-10-26T19:02:22Z, aucuncommentaire. Corps lu via connecteurGitHub ; liste propose P06Gemma puisP01/P02/P03Flash. Référence7978fce identique ànotrebase. Aucun nouveau gain revendiqué par cetteissue.
- La consultation et la recherche de la garde can_batch ont déjà identifié le dossier pertinent ; suite de contrôle statique prévue : relire les sections P03/P06/R05/historique et vérifier les vrais appelants locaux restaurés. Aucunbenchmark, aucunprototype, aucune écritureGitHub ; nepas réexécuter SlotS2/S3 àl'identique comme des idées neuves. Toute future implémentation exigera son entréeprospectiveetmotifnouveau avantmesure.

### RESEARCH-2026-10-27-ISSUE54-READ — inspection terminée

- Issue54 etzérocommentaire relus/sauvegardés dansissue54-inspection.json ;30mécanismes proposés,aucunperformancegainpublié. Contrôlelocalconfirme Gemma4::can_batch(native/src/gemma4.rs640) bornéparoffset+tokens≤batch_limit etsonappelproductionmain1459 : P06estunposteconcretàétudier, retirerlagardeseuleseraitincorrect. PourFlashNext :P01/P02préfilllayer/expert puisP03pipelinebornéàroutesconnues ; P03distinguedemandeconnueetprédictiondecode. R05mémoireadmissionpicàprofiler, aucunGo niTPSdéduit.
- Inspectionstatique seulement surbase7978fce, aucune expérimentation/prototype/écritureGitHub, aucun gain promis ; nepasdupliquer lesprototypesSlotS2/S3 clos sansmotif/protocoleprospectif. La clôtureSlotStreamresteinchangée : moteurrestauré,correctifs deharnais conservés,974testsfinals, tous essaisqualifiésparleurstatut explicite.

### ISSUE54-2026-10-27-P01 — backbone préfill commit-total, avant prototype

- Autorisation nouvelle « bah go » après lecture de#54. Commencer P01/P02, puis P03 seulement après chemin synchrone qualifié. Base7978fce, origin/main7678456 rafraîchi : aucun diff native/src/ffi/shaders entrelesdeux, checkout/worktrees existants préservés. Skills formal-proof/Rust/Kani/Ponytail relus ; CI existantePR/pushmain inspectée.
- Nouveauté explicite contre SlotS2 fermé (jamaismesuré) : partager la préparation multiligne GDN existante du vérificateur, scan final sans tape de rollback et sans snapshots de préfixes, sorties/captures selon consommateurs ; SlotS2 faisait des prepare sériels. Reprendre niHCprédictif niPLEcache niOFFniRAMprefix. LayersMoE≤8/capacité53/réductions inchangées ; QSA/PLE causaux, heads finauxM1, appendDrafttoujoursrow1. MTPpréfill demeure son parcoursconsommant chaquehidden, exclu de la spécialisation.
- Un seul réglage interne expérimental MLXL3_FLASH_PREFILL_CHUNK=1|2|4|8, défaut1 pendantessai. Premier écran4 car40routes≤53slots, tester8 etsplitnumériquement, ne mesurer8 que surmotifnouveauprospectif après4. VoieARforward_tokens etvraientréeNative.forward_many pourFlash, DFlashprefill mêmesbuilder ; sharedprepare_rows reçoit conserve-prefixes=true pour verify/false pourpréfill. Pasdenouveaushader, pasd'approximation ou réassociation volontaire.
- Qualité avant temps : CPUparseurlittéraux/invalides/Kani réel domaine symboliqueutf8≤2octets(unwind4,coversbranches), KaniMLX vraieentréepréfill (limitesICE connues), format/Clippystrict/buildmlx-chat etmlxseul, suitesCPU/Python/lib/main. GPU composant GDN scanT2/4/8 avec/sanshistory identiques ettapes verifierinchangées ; modèleT1vsblocs sur1/2/3/7/8/9/17/87/256tokens (numérique parbloc, logits248320/états/captures12800pardtoken/draftKV nonvidesfinis byteexacts), continuation, limitescontextetokenvide/invalide/annulé/reset, mutation capture décalée ou omissionfinale détectée puisrestaurée. TestsproductionAR/DFlashbridge/erreurs/reprise, untestsélectionné=1réelpass obligatoire.
- Vitesse : M5standard24Gio/MLX0.32.2/cible65c89531 EXL3 2,05bpw/drafta22a1744 Q4ring/greedy/ctx4096/cache3Gio53slots/alloc64Mio/readers4overlap1/HotWideUNIQUE1/nofetch/B2fixe. Hflag1/Cflag4 surmêmebinairefigé, MAIN/HOLD87/82tokensetpromptLONGpublic~256 fixé avantmesure ;128sorties,warm+3mesures, HC puisCHseulement si≥1%TTFT/tempscompletchaqueprompt, aucune régressiondecode>1%, stabilité≤3%etdérivetémoins≤3%, gainsvariation≤3points. RapporterTTFT/préfill/total/décode séparés ; pasdeboostdécodeinféré. Qualifier avantpromotion, archiver/retirer sinon.
- require_quiet=true : ps avant/pendant(~2s)/après, aucun build/proveur/moteurexterne ; stop immédiat etdurable si conflit, aucunprocessusd'autretâchearrêté. Zéro nouveauSwapout/secteurcontinu/pic12Gio/extraC256Mio, warmup/timings exacts etjournalsourcesSHA. Si contrôle échoue, arrêter avantbras suivant ; nouvellecampagne uniquement avec motif externe/source/protocolecorrectif documenté. Preuves docs/measurements/issue54-prefill-20261027/, aucunpush/installation/publication.

**P01 — état avant GPU (2026-10-27).** Prototype Rust local, défaut sériel conservé. Appelants AR/bridge et DFlash câblés, MTP inchangé. Compilation MLX+chat, Clippy strict et compilation MLX sans chat (avec direct-metal) réussies. CPU sans GPU : 247 tests passés, 6 ignorés ; contrôle lib minimal : 155 passés, 5 ignorés. Kani parseur : 228 obligations, 0 échec, 12 inatteignables, 2/2 couvertures ; entrées UTF-8 symboliques sur 0..2 octets, unwind 4. Kani vraie entrée MLX : ICE intrinsics.rs:243 avant obligations, non vérifiée. Première compilation refusait un tableau de captures non emprunté : corrigé. Commande mlx seule sans direct-metal rejetée par le code préexistant array.rs:492 ; configuration corrigée réussie.
Suite pytest générale lancée trop largement : 1849 passés, 64 sautés, 51 échecs (imports du paquet ponyexl3 absent, hors changement moteur). Unittest discover était un runner inadapté aux skips pytest : 7 erreurs de collecte ; aucun résultat de ce lancement ne valide le moteur. Pas de correction hors périmètre. Ces sorties sont conservées. Aucune mesure GPU ou vitesse P01 encore effectuée. Sources et binaires figés dans source-v1.json, plan composant et ancre mémoire avant GPU dans docs/measurements/issue54-prefill-20261027/.

- 45-Q/R processus component-gdn : **failed_or_interrupted**, joint=True ; docs/measurements/issue54-prefill-20261027/component-gdn-plan-result.json.

**P01 — premier lancement composant interrompu.** La garde a classé le nom choisi mlxl3-check-prefill comme processus de vérification concurrent, bien que ce soit son propre enfant. Arrêt/jonction à ~2 s, aucun test terminé, aucune parité validée. Préserver component-gdn-plan-result.json. Correction de protocole avant répétition : réutiliser le nom prototype-engine déjà reconnu avec exclusion de son propre arbre ; copies lib/main avec mêmes empreintes. Aucun changement au superviseur ni au moteur. Attendre la fin du build Swift externe observé avant répétition v2.

- 45-Q/R processus component-gdn-v2 : **failed_or_interrupted**, joint=True ; docs/measurements/issue54-prefill-20261027/component-gdn-v2-plan-result.json.

**P01 — v2 refusé avant lancement GPU.** Un contrôle compilé externe de l’autre chat (/var/folders/.../mlxl3-check.../check, PID 87480) a été détecté avant création du modèle. Aucun test exécuté, aucune vitesse mesurée. Rapport component-gdn-v2-plan-result.json conservé ; attendre la fin de cette charge externe pour la répétition v3, sans changer le moteur ni les seuils.

- 45-Q/R processus component-gdn-v3 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/component-gdn-v3-plan-result.json.

**P01 — composant GDN v3 validé numériquement.** Un test Rust physique sélectionné, 1 passé/337 filtrés : scan sans tape contre scan avec tape et toutes les étapes sérielles, T=1..8, plusieurs géométries de têtes, préfixes et longueurs invalides. Sorties et états byte-exacts, 2,1 s de supervision (~1,72 s test), RSS enfant 74 383 360 octets, zéro nouveau Swapout, secteur, absence de conflit aux contrôles. Preuves component-gdn-v3-plan-result.json et .log. Cette validation composant ne mesure aucune vitesse et ne valide pas encore le modèle complet.

- 45-Q/R processus model-short : **failed_or_interrupted**, joint=True ; docs/measurements/issue54-prefill-20261027/model-short-plan-result.json.

**P01 — modèle court refusé avant lancement.** Une nouvelle compilation Swift externe (PID 89500) a été détectée à la précondition de silence ; aucun chargement ni test modèle, aucune donnée de vitesse. Rapport model-short-plan-result.json préservé. Reprise strictement à source et protocole identiques après fin observée de la charge externe ; les contrôles GDN réussis ne seront pas répétés.

- 45-Q/R processus model-short-v2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/model-short-v2-plan-result.json.

**P01 — modèle court v2 validé numériquement.** 1 test physique passé (337 autres filtrés), 42 cas : longueurs 1/2/3/7/8/9/17 × blocs 2/4/8 × AR/DFlash. Référence sérielle avec captures et append draft row1 indépendant de la nouvelle boucle runtime ; 248 320 logits finaux et 12 800 valeurs de capture/token finies, états complets, KV du draft et trois tokens de continuation byte-exacts. Entrée vide, token invalide après un premier bloc, annulation, reset/reprise et limite de contexte contrôlés. 38,22 s de test, zéro nouveau Swapout, processus rejoint, silence contrôlé. Rapports model-short-v2*. Aucune vitesse établie.

- 45-Q/R processus model-87 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/model-87-plan-result.json.

**P01 — 87 tokens validés numériquement.** model-87 : 1 test physique passé, 6 cas AR/DFlash × blocs 2/4/8. Toutes les valeurs de capture (1 113 600), logits finaux, états, KV draft et continuation contrôlés comme le groupe court, byte-exacts ; 37,62 s, zéro nouveau Swapout, processus rejoint. Les contrôles d’erreurs sont également passés. Aucun résultat de vitesse.

- 45-Q/R processus model-256 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/model-256-plan-result.json.

**P01 — 256 tokens validés numériquement.** model-256 : 1 test physique passé/337 filtrés, 6 cas, 104,78 s ; mêmes contrôles complets, dont 3 276 800 valeurs de capture finies par variante. Totaux des trois groupes : 54 cas AR/DFlash, T1 contre blocs 2/4/8. Zéro nouveau Swapout, secteur, silence contrôlé, processus rejoints. Chaque rapport reste une validation numérique, aucune mesure de vitesse.

- 45-Q/R processus verifier-prefixes : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/verifier-prefixes-plan-result.json.

**P01 — contrôle indépendant/vérificateur validé.** verifier-prefixes : 1 test passé, 36 commits de préfixes pour largeurs 1..8, logits/états byte-exacts ; 64 000 captures comparées à la fixture NumPy indépendante, égalité byte et RMSE relative 0 (tolérance historique 0,004). 26,11 s, zéro nouveau Swapout, pic MLX 6 783 143 928 octets, empreinte processus max 7 378 327 744 octets. Rapports conservés.
**Avant renforcement du harnais (aucun changement de calcul).** Ajouter aux comparaisons byte déjà passées les métadonnées explicites de forme/dtype des captures et KV draft ainsi que la finitude/non-vacuité des KV de référence. Répéter les 54 cas avec ces assertions supplémentaires ; anciennes preuves conservées. Ensuite mutation négative row0 répétée à la place de chaque capture de rang row : elle doit faire échouer le test puis être restaurée exactement. Pas de mesure GPU pendant compilation de ces seuls tests.

**P01 — prompts figés avant mesure.** MAIN/HOLD historiques et LONG public (quatre paragraphes identiques sur LFU/MoE + question MAIN), texte exact dans prompts-v1.json. Taille de tokenizer brute calculée sans GPU, la taille réelle avec template sera relevée au bridge. Métadonnées de versions et SHA-256 JSON des deux checkpoints dans dependencies-v1.json (ne pas assimiler ces empreintes à celles de tous les poids). Chaque bras de vitesse utilisera ces mêmes textes ; aucun choix après résultats.

**P01 — avant contrôles négatif/final.** Mutant row0 compilé dans un binaire distinct puis source restaurée byte pour byte avant exécution (negative-source.json et negative-control.patch). Le nouveau harnais v2 ajoute les métadonnées/finitude KV ; compléter prospectivement les longueurs 4/5/6 pour couvrir toutes les queues 1..8 du modèle, soit 72 cas finaux. Les 54 succès historiques restent conservés. Aucun changement au calcul de production depuis le binaire moteur v1.

- 45-Q/R processus capture-row0-negative : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/capture-row0-negative-plan-result.json.

**P01 — contrôle négatif réussi.** capture-row0-negative : le mutant répète la première capture du bloc ; 1 test réellement exécuté, échec attendu 101/0 passé/1 échoué au contrôle des clés KV du draft (pas une erreur de chargement). 8,06 s, zéro nouveau Swapout, processus rejoint. Source bonne déjà restaurée et empreinte identique ; binaire mutant isolé. Reprendre avec le binaire v2 correct pour les 72 cas/métadonnées.

- 45-Q/R processus model-short-metadata : **failed_or_interrupted**, joint=True ; docs/measurements/issue54-prefill-20261027/model-short-metadata-plan-result.json.

**P01 — renforcement métadonnées interrompu.** model-short-metadata a été interrompu par la garde après apparition d’un build Swift externe (PID 93148). Aucun groupe complet supplémentaire validé ; résultat partiel conservé, enfant arrêté et rejoint. La correction précédente, ses 54 cas et son contrôle négatif restent documentés ; le statut final moteur reste prototype/non qualifié en vitesse. Une préférence de priorité a été demandée au user entre attendre la fin de l’autre chat et l’autorisation explicite de lui demander une pause des builds/tests lourds. En attendant, aucun message envoyé à l’autre chat ; poursuivre les contrôles CPU.

**P01 — priorité confirmée par l’utilisateur : attendre l’autre chat.** Réponse « attend quil finisse ». Ne pas lui envoyer de message ni modifier ses processus. Tous les essais GPU/speed P01 attendent sa fin ; aucune nouvelle conclusion de performance. Source correcte restaurée, contrôle négatif archivé. Poursuivre seulement la documentation/revue et les contrôles CPU pendant l’attente.

### ISSUE54-2026-10-27-P01B — lots longs par couche, avant modification

- Motif nouveau et limite explicite de P01A : le prototype A est validé numériquement sur 54 cas et 36 commits, mais n’a jamais été mesuré en vitesse ; il traverse encore les 48 couches pour chaque petit bloc 2/4/8. L’issue P01 précise que ces primitives de vérification ne constituent pas encore un préfill long. Conserver A, ses patches/binaires, son contrôle négatif et les interruptions.
- Hypothèse B : traverser chaque couche sur un lot jusqu’à 128 tokens améliore la réutilisation et supprime davantage de heads inutiles. Préparer/calculer en tuiles de 4 tokens maximum dans chaque couche, avec budget expert inchangé (40 routes maximum par appel, 53 slots par couche), causalité QSA/PLE/GDN et ordre des réductions conservés. Captures de tous les tokens/layers requises, append draft toujours row1. MTP préfill inchangé. Getter de taille de lot pour le vrai Native.forward_many afin que le bridge AR atteigne effectivement les lots longs. Aucun nouveau shader, aucune seconde banque permanente, aucun préchargement prédictif. P03 reste une phase suivante conditionnelle.
- Un seul réglage expérimental existant MLXL3_FLASH_PREFILL_CHUNK ; étendre ses littéraux à 32 et 128 (en plus de 1/2/4/8), défaut 1 conservé. Le 8 utilise désormais deux tuiles de 4 par couche : les validations A ne seront pas attribuées au code B. Premier candidat de vitesse B=128 contre H=1 sur le même binaire figé. Aucun résultat de vitesse A disponible ou transféré.
- Vérification prospective B : parseur Rust et Kani sur 0..3 octets UTF-8 symboliques, unwind5, oracles de bytes pour 1/2/4/8/32/128 et couvertures 4/32/128/rejet. Tenter à nouveau la vraie entrée MLX, garder diagnostics si ICE. Format/Clippy/build mlx+chat et mlx sans chat ; suites Rust pertinentes. Numérique : lots 2/4/8/32/128 contre référence sérielle, longueurs 1/2/3/4/5/6/7/8/9/17/87/129/256/257, captures et KV non vides/finis/formes/dtypes, tous logits/états byte-exacts, continuation, contexte/erreurs/annulation. Répéter le contrôle négatif row0 sur ce code B et restaurer exactement.
- Vrai bridge AR/DFlash sur MAIN/HOLD/LONG figés, 17 tokens puis campagne 128. Protocole vitesse H/C puis C/H, warmup +3 mesures/prompt/bras, critères P01A inchangés : ≥1% de TTFT et temps complet sur chaque prompt, pas de régression decode >1%, stabilité et dérive ≤3%, extra compression C≤256Mio, pic≤12Gio, zéro nouveau Swapout, secteur, require_quiet. Nouvelle ancre B prise uniquement avant GPU après fin de l’autre chat/contrôle absence de modèles concurrents ; l’attente et le changement de source interdisent d’utiliser silencieusement l’ancienne ancre pour comparer des résultats. Les preuves A restent valables pour A.
- User a choisi d’attendre l’autre chat : préparer uniquement code, tests, contrôles CPU et plans jusque-là. Aucun message à l’autre chat ni arrêt de ses processus. État B : en cours, prototype local non mesuré, aucune intégration par défaut/push/release/app installée.

**P01B — revue des appelants avant GPU.** Clippy B initial passé ; Kani du parseur étendu : 232 obligations, zéro échec, 8 inatteignables, 4/4 couvertures, UTF-8 symbolique 0..3 octets, unwind5. Revue du vrai prefill bridge : un lot AR128 retarderait l’annulation si forward_tokens continue d’utiliser son drapeau local toujours faux. Corriger avant test : méthode partagée avec drapeau réel, conserver l’API forward_tokens existante, brancher la voie Flash du préfill bridge sur ce drapeau et contrôler l’annulation dans chaque tuile/couche. Ajouter une injection de signal uniquement cfg(test), après deux tuiles réellement préparées/calculées, pour vérifier déterministement annulation AR et DFlash, états remis à zéro et reprise. Aucun gain ni parité B déduit de la revue ou du parseur. Comme demandé, aucune charge GPU tant que l’autre chat reste actif.

**P01B — annulation source préparée, GPU toujours en attente.** API forward_tokens conservée, nouvelle entrée partagée prefill_tokens recevant le vrai AtomicBool du bridge AR. Contrôle dans les tuiles/couches et après drain avant commit ; test déterministe cfg(test) déclenche le signal après deux tuiles, compare tous les états au reset, vérifie KV draft vide et reprise dans les deux modes. Ces dernières modifications ne sont pas encore compilées/testées. L’autre chat a terminé son scénario Qwen3.6 mais reste actif pour rendu3D et dernière suite Desktop ; attendre sa fin selon instruction utilisateur.

**P01B — plans préparés sans exécution.** Matrice finale explicite p01b/model-*-plan.json : 140 cas (14 longueurs × 5 lots × AR/DFlash). La même entrée physique testera l’annulation après deux tuiles et la reprise. En plus du contrôle row0, préparer une mutation désactivant le reset d’erreur dans le builder : le contrôle des états fresh doit la détecter. Les deux mutants seront compilés/isolés/restaurés et ne seront pas livrés. Bridge qualité17 et vitesse128 sur les trois textes figés ; candidat128, témoin1. Aucun de ces plans B n’est lancé avant fin de l’autre chat ; ancre mémoire B et binaires restent à produire.

**P01B — reprise CPU après fin des tests locaux de l’autre chat.** Son compte rendu annonce dernière passe réussie et aucun nouveau test local ; il prépare désormais beta.4 (empaquetage/publication), donc GPU toujours réservé jusqu’à fin de la charge locale. Clippy strict MLX+chat avec annulation finale passé ; nouvelle tentative Kani vraie entrée B bloquée au même ICE intrinsics.rs:243 avant obligations, non vérifiée. Builds release/test et suite CPU B démarrés ; aucun GPU B ni vitesse lancé.

**P01B — binaires de tests compilés.** Compilation release MLX+chat/no-run réussie ; lib/main copiés dans build/issue54-prefill/p01b-{lib,main}/prototype-engine, empreintes dans p01b/source-initial.json, patch complet p01b/prototype.patch. Suite CPU B : 247 passés, 6 ignorés, aucun échec. Construire ensuite le vrai moteur ; la qualification physique B et la vitesse sont toujours non exécutées.

**P01B — builds finalisés avant GPU.** Vrai moteur release MLX+chat construit/copié (p01b/engine.json), configuration MLX sans chat compilée, 247 tests CPU passés/6 ignorés. Les deux mutants ont compilé dans des binaires distincts du bon ; bonnes sources restaurées exactement et vérifiées contre source-initial.json. Statut mutant : compilé/non exécuté, aucune conclusion de test négatif B. L’autre chat a publié beta.4 et termine sa fusion ; attendre sa fin puis absence de processus concurrents et ancre fraîche avant GPU. Les modifications P01B restent locales et ne sont pas automatiquement dans cette beta.4.

**P01B — lancement physique après fin de l’autre chat.** Le thread est idle et sa beta.4/PR56 terminée ; CI distante encore en cours, sans travail local concurrent. Préflight processus silencieux passé, ancre fraîche p01b/anchor.json, MLX/librairies/système tracés dans runtime-identity.json. Sources correctes restaurées et figées. Lancer modèle court B (100 cas) puis autres groupes seulement après inspection, zéro nouvelle écriture Swapout depuis cette ancre. Les contrôles numériques A ne sont pas comptés comme B.

- 45-Q/R processus model-short : **failed_or_interrupted**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/model-short-plan-result.json.

**P01B — premier modèle court interrompu par swap.** model-short-plan-result.json : 70 sous-cas achevés (longueurs1..7 ×5lots ×2modes), groupe final100 non achevé ; aucun succès de groupe B ni vitesse. Garde zéro nouveau Swapout déclenchée, delta observé 132300800 octets ; enfant arrêté/rejoint, exit -15. La suite des groupes et les contrôles négatifs B ne sont pas lancés. Diagnostiquer les conditions mémoire avant reprise explicitement motivée.

**P01B — diagnostic mémoire avant nouvelle validation.** Delta précis 132 300 800 octets (126,17Mio). À l’ancre : pages libres1 364 344 832o, compresseur769 179 648o ; au déclenchement : libres147 865 600o, compresseur4 440 801 280o. Cache allocateur64Mio est bien appliqué par array::initialize, vérifié dans le code ; ne pas attribuer l’échec à une option oubliée. Aucun autre modèle/build détecté. Après arrêt, les principaux consommateurs visibles incluent Brave/Deezer et l’app ; demande de libération RAM envoyée, réponse requise avant relance dépendante. Ajouter uniquement une trace MemoryStats par sous-cas dans le harnais Rust pour distinguer croissance du processus et pression système à la prochaine validation. Aucun calcul de production ni budget modifié. Ancienne ancre et interruption conservées ; nouvelle tentative uniquement avec condition mémoire changée/documentée et nouvelle ancre dédiée.

**P01B — attente de réponse RAM, état consigné.** Harnais diagnostique compilé et figé (p01b/memory-diagnostics-source.json), production inchangée vérifiée contre le préfixe de la source B initiale. Aucun nouveau GPU depuis l’arrêt. Récapitulatif mis à jour dans docs/measurements/issue54-prefill-20261027/README.md. Groupe B interrompu, mutants non exécutés, vitesse non mesurée, défaut sériel et app installée inchangés par cette tâche. Attendre la confirmation RAM ; ne pas relancer sur l’ancienne ancre ni remplacer l’app publiée par l’autre chat.

**P01B — état à la remise en attente RAM.** Clippy strict du harnais diagnostique passé, diff sans erreur d’espaces, aucun processus de test GPU en cours. 247 tests Rust CPU passés/6 ignorés, 16 tests superviseur passés ; Kani parseur B borné0..3octets/unwind5 : 232 obligations/0 échec/8 inatteignables/4 couvertures ; Kani MLX ICE/non vérifié. Modèle B : groupe interrompu après70 sous-cas, pas de qualification complète ; mutants B compilés mais non exécutés ; vitesse non mesurée, défaut1 conservé. Réponse à la demande de libération RAM encore attendue. Reprise nécessaire pour achever l’objectif ; ne pas présenter ces travaux comme gain intégré ou tâche terminée.

**P01B-R2 — reprise préenregistrée après libération RAM (2026-10-27).** L’utilisateur indique « je crois cest bon ». Répétition de validation explicitement motivée par la condition mémoire changée et le harnais diagnostique déjà compilé : même calcul B, mêmes poids/options/cache3Gio, même matrice140 cas, nouvelle ancre dans p01b/r2, échec B1 conservé. Relancer d’abord les100 cas courts avec MemoryStats par cas pour distinguer croissance du processus/pression système ; aucun bras suivant avant inspection. Ne pas compter les70 cas de l’essai interrompu comme groupe validé. Source de production inchangée, défaut1. Zéro nouveau Swapout, silence/secteur et seuils de qualification inchangés.

- 45-Q/R processus model-short : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/model-short-plan-result.json.

**P01B-R2 — groupe court validé.** model-short : 1 test réel passé/337 filtrés, 100 cas (longueurs1/2/3/4/5/6/7/8/9/17 ×5lots ×AR/DFlash). Logits248320, états/captures/KV/formes/dtypes/finitude et continuation3 byte-exacts. Annulation déterministe après2tuiles, états fresh, cache draft vide et reprise AR/DFlash contrôlés ; erreurs et limite contexte passées. 76,49s, zéro nouveau Swapout, pic empreinte processus7 847 188 936o ; mémoire stable sur les100cas (pas de croissance majeure observée). Secteur/silence et jonction vérifiés. L’échec B1 reste conservé, aucune vitesse mesurée.

- 45-Q/R processus capture-row0-negative : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/capture-row0-negative-plan-result.json.

**P01B-R2 — contrôle négatif capture-row0-negative :** échec101 attendu sur la propriété ciblée, 1 test réel échoué ; zéro Swapout, enfant rejoint. Binaire mutant isolé, source bonne restaurée avant exécution. Preuve p01b/r2/capture-row0-negative-plan-result.json ; aucune mesure de vitesse.

- 45-Q/R processus cancel-reset-negative : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/cancel-reset-negative-plan-result.json.

**P01B-R2 — contrôle négatif cancel-reset-negative :** échec101 attendu sur la propriété ciblée, 1 test réel échoué ; zéro Swapout, enfant rejoint. Binaire mutant isolé, source bonne restaurée avant exécution. Preuve p01b/r2/cancel-reset-negative-plan-result.json ; aucune mesure de vitesse.

- 45-Q/R processus model-87 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/model-87-plan-result.json.

**P01B-R2 — 87 tokens validés.** 1 test passé, 10 cas, 56,68s ; mêmes contrôles complets et annulation/reprise, zéro nouveau Swapout, pic empreinte7 905 860 088o. Aucun gain de vitesse déduit. Continuer129/256/257, inspection après chaque groupe.

- 45-Q/R processus model-129 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/model-129-plan-result.json.

**P01B-R2 — model-129 validé.** 1 test réel passé,10cas, logits/états/captures/KV et continuation byte-exacts, erreurs et annulation/reprise passées ; zéro Swapout, enfant rejoint, pic processus 7953013288o. Rapport p01b/r2/model-129-plan-result.json. Validation numérique, aucune vitesse mesurée.

- 45-Q/R processus model-256 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/model-256-plan-result.json.

**P01B-R2 — model-256 validé.** 1 test réel passé,10cas, logits/états/captures/KV et continuation byte-exacts, erreurs et annulation/reprise passées ; zéro Swapout, enfant rejoint, pic processus 7986403880o. Rapport p01b/r2/model-256-plan-result.json. Validation numérique, aucune vitesse mesurée.

**P01B-R2 — vérification de l’entrée bridge avant vitesse.** Réutiliser JsonProcess et le validateur du benchmark existants pour un contrôle réel AR/DFlash du binaire cfg(non-test), lots128, prompt LONG figé. Golden17 puis annulation sur context_usage (préfill) et delta, reprise17 exacte après chaque annulation ; dépassement de contexte32×LONG rejeté et reprise exacte. 14 requêtes au total,4 annulations,2 erreurs attendues,8 réponses complètes ; aucun benchmark chronométrique revendiqué. Transport existant borné/joint et rapport durable incomplete/failed/validated. CrossHair non installé (find_spec=None) ; pas de preuve Python revendiquée, contrôles du transport et du validateur existants réutilisés. Aucun changement de moteur pour ce contrôle.

- 45-Q/R processus model-257 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/model-257-plan-result.json.

**P01B-R2 — model-257 validé.** 1 test réel passé,10cas, logits/états/captures/KV et continuation byte-exacts, erreurs et annulation/reprise passées ; zéro Swapout, enfant rejoint, pic processus 7985076752o. Rapport p01b/r2/model-257-plan-result.json. Validation numérique, aucune vitesse mesurée.

**P01B-R2 — matrice numérique finale validée.** 140 cas complets,14longueurs ×5lots(2/4/8/32/128) ×AR/DFlash, groupes tous passés. Logits248320/états/captures12800par token/KV/formes/dtypes/finitude et continuation byte-exacts ; annulation/reprise et erreurs/contexte passent dans chaque groupe. Zéro nouveau Swapout sur tous les bras. Pics de processus <8 000 000 000o. Les deux mutations pertinentes échouent sur la propriété ciblée et bonnes sources restaurées. Aucune vitesse encore mesurée ; lancer suites lib/main puis vrai bridge/reprise.

- 45-Q/R processus native-lib : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/native-lib-plan-result.json.

**P01B-R2 — native-lib terminé.** Résultat attendu passé, zéro Swapout, processus rejoint ; résultat/log p01b/r2/native-lib. Pas de mesure de vitesse.

- 45-Q/R processus native-main : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/native-main-plan-result.json.

**P01B-R2 — native-main terminé.** Résultat attendu passé, zéro Swapout, processus rejoint ; résultat/log p01b/r2/native-main. Pas de mesure de vitesse.

- 45-Q/R processus bridge-recovery : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/bridge-recovery-plan-result.json.

**P01B-R2 — bridge-recovery terminé.** Résultat attendu passé, zéro Swapout, processus rejoint ; résultat/log p01b/r2/bridge-recovery. Pas de mesure de vitesse.

**P01B-R2 — suites et bridge/reprise validés.** Lib MLX :182passés/156ignorés, main MLX :44passés/8ignorés (nonzéro,156/8 restent non exécutés). Vrai binaire bridge :14requêtes,4annulations sur contexte/delta,2erreurs de contexte attendues,8complétions17tokens ; reprise et AR/DFlash byte/hash texte identiques. Rapport bridge-recovery/report.json validated/reaped, zéro Swapout, 200,55s. Aucune performance inférée de ce contrôle de correction. Poursuivre qualité H1/C128 sur MAIN/HOLD/LONG avant vitesse.

- 45-Q/R processus bridge-quality-AR-H : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/bridge-quality-AR-H-plan-result.json.

**P01B-R2 — bridge-quality-AR-H qualité passé.** Rapport complet validé/reaped/reader_joint,3warmups+3réponses17tokens,87/82/246tokens de préfill, zéro Swapout. Parité H/C vérifiée à la clôture de chaque paire. Ces mesures de qualité ne valident pas un gain de vitesse.

- 45-Q/R processus bridge-quality-AR-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/bridge-quality-AR-C-plan-result.json.

**P01B-R2 — bridge-quality-AR-C qualité passé.** Rapport complet validé/reaped/reader_joint,3warmups+3réponses17tokens,87/82/246tokens de préfill, zéro Swapout. Parité H/C vérifiée à la clôture de chaque paire. Ces mesures de qualité ne valident pas un gain de vitesse.

- 45-Q/R processus bridge-quality-DF-H : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/bridge-quality-DF-H-plan-result.json.

**P01B-R2 — bridge-quality-DF-H qualité passé.** Rapport complet validé/reaped/reader_joint,3warmups+3réponses17tokens,87/82/246tokens de préfill, zéro Swapout. Parité H/C vérifiée à la clôture de chaque paire. Ces mesures de qualité ne valident pas un gain de vitesse.

- 45-Q/R processus bridge-quality-DF-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/bridge-quality-DF-C-plan-result.json.

**P01B-R2 — bridge-quality-DF-C qualité passé.** Rapport complet validé/reaped/reader_joint,3warmups+3réponses17tokens,87/82/246tokens de préfill, zéro Swapout. Parité H/C vérifiée à la clôture de chaque paire. Ces mesures de qualité ne valident pas un gain de vitesse.

**P01B-R2 — correction validée avant vitesse.** Parité H1/C128 sur6réponses17tokens par bras, dans les2modes AR/DF et3prompts(87/82/246), hashes/textes/nombre de tokens et compteurs DFlash identiques ; rapports validated/reaped/reader_joint, zéro Swapout. Les140cas physiques,2mutations,226tests lib/main et14requêtes de cancellation/recovery sont inspectés. Démarrer écran vitesse H1 puisC128, mêmes binaires/options et seuils préenregistrés,128sorties et3répétitions/prompt après warmup. Aucun gain encore revendiqué.

- 45-Q/R processus speed1-DF-H : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/speed1-DF-H-plan-result.json.

**P01B-R2 — premier témoin vitesse terminé.** 3warmups+9mesures128tokens, sorties déterministes, processus et lecteur joints, zéro nouveau Swapout. Analyse stabilité brute dans p01b/r2/speed1-H-analysis.json : stable=False. Aucune comparaison ni gain encore disponible ; inspecter ce contrôle avant bras C.

**P01B-R2 — écran vitesse interrompu avant C, témoin non stable.** MAIN/HOLD stables. LONG TTFT24,710..25,853s, range/médiane4,576%, total36,824..38,016s (3,206%), au-delà de3%. Aucun brasC de vitesse lancé, aucun gain/rejet de méthode inféré. R2 H conserve9mesures/3warmups, zéroSwapout et tous artefacts.
**P01B-R3 — correction de protocole préenregistrée avant nouvelle mesure.** Hypothèse à vérifier : premier tour LFU/cache/JIT insuffisamment stabilisé sur LONG ; aucun diagnostic certain du bruit. Source/binaire/poids/options/mémoire inchangés. Deux tours de chauffe complets de3prompts puis3mesures par prompt. Réutiliser benchmark.run repeats=4 : repeat0 et1 classés warmup, repeat2/3/4 seuls mesurés, uniformément pour chaque prompt et bras, décision prise avant résultats. Raw report conservé sans réécriture. Même critèrestabilité3%, mêmes seuilsgain≥1/decoded≥-1/compression256Mio/pic12Gio, zéroSwapout/silence/secteur. Refaire H puis inspecter ; C seulement si Hqualifié, puis ordreC/H siécran favorable. Aucunassouplissement de seuil ni exclusion rétrospective d’un échantillon.

**Révision utilisateur avant bras C (2026-10-27).** L’utilisateur indique « la variation on s’en fiche un peu tant que ça boost ». Lever le veto automatique range/dérive3% ; conserver et publier les plages brutes. Reprendre la comparaison appariée R2 (témoin complet3mesures/prompt, aucun point exclu) et lancer C avec le même warmup/protocole. La répétition R3 supplémentaire est arrêtée pour éviter de multiplier les témoins ; toute donnée partielle reste interrompue/non utilisée. Aucun changement de calcul/options/binaire, zéroSwapout, parité et limites mémoire inchangés. Juger TTFT et temps complet ; décodage et compression toujours contrôlés, ordre inverse si signal favorable. L’ancienne conclusion de stabilité R2false reste conservée et n’est pas renommée stable.

- 45-Q/R processus speed1-DF-H : **failed_or_interrupted**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r3/speed1-DF-H-plan-result.json.

- 45-Q/R processus speed1-DF-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/speed1-DF-C-plan-result.json.

**P01B-R2 — première paire vitesse complète.** H/C128,12requêtes par bras dont3warmups et9mesures128tokens, parité hashes/textes/compteurs exacte, zéroSwapout et processus/lecteurs joints. Résultat et ranges complets p01b/r2/screen1.json ; favorable selon critères utilisateur sans veto3%=False. Ne pas appeler cette seule paire une qualification finale ; décision après examen.

**P01B-R2 — écran positif en latence, qualification encore ouverte.** MAIN/HOLD/LONG : TTFT réduit24,49/24,83/28,05%, temps complet8,83/8,58/17,86%. Décodage -3,42/-3,29/-2,59%, compression logique C-H +2061,94/+1861,78/+2035,12Mio : les critères initiaux decode/compression ne sont pas satisfaits, ne pas annoncer qualification complète. ZéroSwapout, parité complète, source/binaire identiques.
**Répétition de validation motivée avant mesure inverse.** Suite à l’instruction utilisateur acceptant les variations, conserver le signal latence sans l’activer par défaut ; effectuer une seule paire inverse C puisH prévue, pour vérifier si la compression et le décodage suivent l’ordre/la pression mémoire ou la variante. Même texte128/répétitions3/warmup/options, aucun point exclu et aucun seuil de correction/swap/peak relâché. Publier allocation/empreinte séparément des octets logiques compressés ; ne pas confondre compression supplémentaire et allocation supplémentaire. Arrêter/qualifier si divergence ou autre échec.

- 45-Q/R processus speed2-DF-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/speed2-DF-C-plan-result.json.

**P01B-R2 — speed2-DF-C terminé.** Rapport128tokens complet, parité interne déterministe, zéroSwapout, lecteur/processus joints ; aucune sélection d’échantillon. Comparaison inverse à inspecter à clôture.

- 45-Q/R processus speed2-DF-H : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/speed2-DF-H-plan-result.json.

**P01B-R2 — speed2-DF-H terminé.** Rapport128tokens complet, parité interne déterministe, zéroSwapout, lecteur/processus joints ; aucune sélection d’échantillon. Comparaison inverse à inspecter à clôture.

**P01B-R2 — ordre inverse inspecté.** C/H confirme les réductions de TTFT et temps complet sur les trois prompts. Médianes groupées6mesures/bras : MAIN8,875→6,667s et19,880→18,187s ; HOLD8,412→6,252s et19,958→18,284s ; LONG24,624→17,969s et36,691→30,506s. Tous hashes/textes/compteurs identiques sur les4bras, aucun échantillon exclu ; zéroSwapout/lecteurs et processus joints. Décodage groupé -4,56/-3,83/-3,41% et compression logique supérieure aussi dans l’ordre inverse : ce n’est pas seulement un effet d’ordre. Les critères initiaux decode/compression restent non satisfaits ; utilisateur a levé seulement le veto de variation. Allocation MLX identique, empreinte/pic à distinguer de compression logique ; pas de revendication de qualification intégrale selon les critères initiaux.

**P01B-LONGOUT — diagnostic préenregistré avant mesure.** Nouvelle raison : ralentissement du décodage répété dans les2ordres128tokens ; vérifier si le gain net disparaît sur une sortie plus longue avant décision de défaut. Même binaire/poids/options/cache/ancreR2 et prompt HOLD82tokens, plus faible économie de préfill des2prompts courts ; budget512 au lieu128,1warmup+2répétitions par bras H1 puisC128. Accepter une fin EOS native entre128 et512tokens, contrôler nombres effectifs/hash/texte/compteurs identiques entre répétitions et bras ; ne pas présenter512sorties si EOS plus tôt. Réutiliser le validateur existant avec nombre effectif explicite ; rejet des nombres invalides, manque/vides/timings/compteurs inchangés. Conserver durées/ranges, zéroSwapout/secteur/silence/pic12Gio. Ce diagnostic n’efface ni les résultats128 ni les seuils initialement échoués ; aucune modification native ni activation par défaut avant inspection.

- 45-Q/R processus longout-DF-H : **failed_or_interrupted**, joint=True ; docs/measurements/issue54-prefill-20261027/p01b/r2/longout-DF-H-plan-result.json.

**P01B — REJETÉ et retrait demandé (2026-10-27).** L’utilisateur précise « si ça ralentit vire ça » puis demande d’autres boosts de préfill. Décodage -3,41 à-4,56% sur les médianes groupées malgré un gain TTFT24,9..27,0% et temps complet8,4..16,9% ; rejet selon sa priorité, aucune activation. Cause non établie : ordre d’accès/cache experts et compression logique suspects, pas démontrés. Diagnostic512H arrêté à sa demande : enfant/groupe22351 arrêté et rejoint,72,29s ; C512 non lancé. Rapport partiel conservé, aucun résultat de ce diagnostic utilisé pour qualification. Première commande de lancement avait SyntaxError avant tout enfant, corrigée avant le vrai lancement. Bonne source et patch P01B final archivés dans p01b/rejected-final ; restaurer uniquement les7fichiers natifs de cette expérience à leur base7978fce, retirer le harnais CI devenu absent ; préserver journal/archives et correctif superviseur indépendant. P01A/B clos sans intégration moteur/app/push.

**PREFILL-2026-10-27-HEADONLY — recherche/préparation avant nouvel essai.** Demande explicite d’une autre piste préfill, sans régression decode. Examiner les appels des heads Flash sériels et DFlash avant modification ; relire anciens S2/P01 pour distinguer leur batching du mécanisme isolé. Hypothèse nouvelle : supprimer uniquement les heads intermédiaires inutiles, tout en préservant l’ordre token→couches, routes/lectures/cache et opérations récurrentes. P01B mélangeait ce mécanisme au parcours par couche/groupement MoE ; aucun gain ni échec de tête seule n’en découle. Réutiliser une entrée hidden existante si disponible, pas de nouveau kernel/banque/scheduler. Préciser contrat/oracles/protocole après inspection, avant prototype et mesure. Ce nouvel essai ne réactive pas P01B/P03.

**HEADONLY — historique et protocole fixés avant prototype.** S2a ancien faisait déjà la tête finale seule en DFlash, parité courte passée mais **vitesse jamais mesurée** (closure-results.json) ; il a été retiré à la clôture, pas rejeté sur chrono. Réutiliser ce mécanisme isolé/compléter sa qualification, avec vraie voie AR8 en plus et matérialisation explicite du hidden pour éviter une rétention lazy des slots. Ce n’est pas une découverte nouvelle ni la relance d’un essai de vitesse négatif. Hypothèse et différence P01B inchangées : ordre token-major et caches experts inchangés ; ne pas attribuer ici les gains du batching.
- Un booléen expérimental MLXL3_FLASH_PREFILL_HEADS=0|1, défaut0 ; API forward/trace/capture de decode continue toujours à calculer son head. AR forward_tokens : un head par appel (lot bridge8 conservé) ; DFlash : un head au dernier token, captures/draft.append à chaque token et casts inchangés. MTP inchangé. Pas de nouveau kernel ni cache.
- Qualité avant vitesse : référence sérielle indépendante sur longueurs1/2/7/8/9/17/87/129/257, états/logits248320/captures/draftKV/continuation et nombre de heads effectivement exécutés via profiler existant ; erreurs/contexte/annulation/reprise. Mutant headintermédiaire rétabli doit échouer au contrôle du nombre de heads, et mutation capture doit être détectée. Vrai bridge AR/DF3prompts17tokens + annulation/recovery avant chrono.
- Source Rust réelle/Kani MLX tenté (ICE antérieur conservé), CPU/tests/build/fmt/Clippy. Binaire figé commun H0/C1, modèle/draft/profil/matériel identiquesR2, mêmes textes87/82/246 et128sorties. Écran H puisC,1warmup+3mesures/prompt ; ordreinverse si TTFT+tempscomplet≥1%chaqueprompt et decode≥-1%. User tolère variation mais aucun relâchement correction/zéroSwapout/pic12Gio, mémoireprocessus extra256Mio contrôlée séparément de compression ; ranges conservés. Si régressiondecode répétée, retirer selon dernière instruction. Ne pas lancer pendant build/proof/inférence concurrente. Sourcebase restaurée7978fce et preuve du retraitP01B figées avant nouveaux changements.

**HEADONLY — builds/CPU terminés avant GPU.** CPU246passés/6ignorés (le247e était le parseurP01B retiré). Première commandeClippy sansMLXL3_MLX_ROOT refusée parbuild.rs, aucuneexécutionGPU ; commande corrigée. Clippy initial signale méthodeinutilisée/typecomplexity, corrigés sansallow viaappelwrapperettraceparamètre ; Clippystrictv2 etbuildreleaseMLX+chat/tests passent. Kani première tentative sans--tests ne sélectionnait pas le harnais, résultat nonvalide ; tentativecorrecte --lib --tests --featuresmlx,chat --harnessactual_final_prefill_head_contract : ICEintrinsics.rs243 avantobligations, nonvérifié. Sources/binairesfigés headonly/source-v1.json/prototype-v1.patch. Deuxmutants isolés compilés avant GPU, sourcesbonnesrestaurées aprèschaque build ; plansqualité/écran/inverse préparés sans exécution. Défaut0, aucuneappmodifiée.

**HEADONLY — précision état des mutants.** Au message précédent, leurs builds venaient de démarrer ; ils ne sont pas encore achevés/exécutés. Aucun succès mutant ni qualité GPU revendiqué. Le contrôleur restaurera les bonnes sources avant toute exécution. Les suites contracts/openai_transport/runtime_gpu normales (ignorés à compter) sont ajoutées à la qualification du package.

**HEADONLY — préparation des contrôles négatifs.** Premiermutant(heads rétablies) compilé et sourcebonne restaurée. Préparationsecondmutant arrêtée avant modification : assertion de sélection de texte ambiguë(deux occurrences deconcat). Correction du constructeur en ciblant uniquementforward_captured_optional ; compilationcapture en cours, toutesrestaurations enfinally. AucunGPU lancé ni parité déduite de ces builds.

**HEADONLY — qualité physique démarre.** Deuxmutants compilés/isolés et troisbonnes sources égales au gel source-v1.json. Contrôle silence sansprocessusconcurrent réussi, secteur et nouvelleancre de cetteexpérience dansheadonly/anchor.json ; tousrésultatsP01Bconservés. Lancer d’abord12comparaisons courtes(1/2/7/8/9/17 ×AR/DF), inspectionavantlongs/mutants/bridge ; aucunevitesse encore.

- 45-Q/R processus model-short : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/model-short-plan-result.json.

**HEADONLY — court validé.** 1testphysique réel passé/336filtrés ;12comparaisons H/C (1/2/7/8/9/17 ×AR/DFlash), logits248320/états/KV/formes/dtypes/continuationbyte-exacts,17capturesindividuelles12800finiesidentiques ; headsN→1 vérifiés parprofiler, erreurs/contexte/annulationprécoce/reprise passés.26,17s, zéroSwapout, processusjoint. Continuermutants/87/129/257/suitesetvraibridge ; aucunegainencoremesuré.

- 45-Q/R processus head-negative : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/head-negative-plan-result.json.

**HEADONLY — head-negative terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/head-negative. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus capture-negative : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/capture-negative-plan-result.json.

**HEADONLY — capture-negative terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/capture-negative. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus model-87 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/model-87-plan-result.json.

**HEADONLY — model-87 terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/model-87. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus model-129 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/model-129-plan-result.json.

**HEADONLY — model-129 terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/model-129. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus model-257 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/model-257-plan-result.json.

**HEADONLY — model-257 terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/model-257. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus native-lib : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/native-lib-plan-result.json.

**HEADONLY — native-lib terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/native-lib. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus native-main : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/native-main-plan-result.json.

**HEADONLY — native-main terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/native-main. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus contracts : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/contracts-plan-result.json.

**HEADONLY — contracts terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/contracts. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus openai_transport : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/openai_transport-plan-result.json.

**HEADONLY — openai_transport terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/openai_transport. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus runtime_gpu : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/runtime_gpu-plan-result.json.

**HEADONLY — runtime_gpu terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/runtime_gpu. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus bridge-recovery : **failed_or_interrupted**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/bridge-recovery-plan-result.json.

**HEADONLY — numérique/suites inspectés, bridge première préparation échouée.** 18comparaisons complètes(9longueurs ×AR/DF) passent, ycompris87/129/257 ; deuxmutants échouent101 surleurspropriétés, zéroSwapout, tousjoints. SuitesMLX : lib181passés/156ignorés, main44/8, contracts16/0, OpenAItransport35/0, runtime_gpu0/2ignorés(cesdeuxne sontpas exécutés). Total276passés/166ignorés, physiques sélectionnés séparément. Bridge-recoverypremière commandeéchoue0,10savanttoutmoteur : fixtureprompts.jsonmanquante dansnouveaudossier, rapportsincomplete/failedconservés ; pasdequalitébridge. Copierstrictement lafixturefigéeR2, mêmeshashes, relancepréenregistrée bridge-recovery-r2puisqualitéAR/DF ; aucunemodificationnative/nouvellecompilation, aucunevitesseencore.

- 45-Q/R processus bridge-recovery-r2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/bridge-recovery-r2-plan-result.json.

**HEADONLY — bridge-recovery-r2 terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/bridge-recovery-r2. Ce résultat ne mesure pas un gain de vitesse.

**PREFILL-2026-10-27-NEXT-READ — inspection statique avant recherche complémentaire.** Pendant les validationsHEADONLY, sans nouveauprototype/GPU/build : examiner les politiques de réserve/comptage des doublons et les autres frontières préfill pour sélectionner une piste réellement distincte si HEADONLY ne suffit pas. Relirelesantécédents regroupement65/66, LFUparoccurrence72R, PLE-S1 etP01B ; nepasrelancer àl’identique ni conclure que la cause du ralentissementP01B est prouvée. Aucune modification du cache ou réactivation du batching autorisée par cette seule inspection ; consigner résultat même négatif.

- 45-Q/R processus bridge-quality-AR-H : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/bridge-quality-AR-H-plan-result.json.

**HEADONLY — bridge-quality-AR-H terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/bridge-quality-AR-H. Ce résultat ne mesure pas un gain de vitesse.

**PREFILL-NEXT-READ — différence cache concrète, sans causalité vitesse prouvée.** ExpertCache::reserve déduplique les IDs, incrémenteclock unefoisparréserve, divise lesfréquencespar2 tousles16appels et incrémenteuneseulefois parIDunique. Donc lesréservations multi-tokenP01B changent cadence de vieillissement/fréquences et protectiondesvictimes malgré étatsnumériquesexacts ; LFUparoccurrence déjànoté72R, pasunedécouverte niunfixporté. Cela ne prouvepas que les3–5% viennentduLFU (octetsdecodeCétaientlégèrementmoindres). HEADONLYpréserve lesmêmesréservations tokenmajor etévitecemélange. P03 resteconditionnel, aucuneimplémentation/campagnegroupéeréactivée par cetteinspection. Statiqueclose, poursuivrepreuveetchronoHEADONLY.

- 45-Q/R processus bridge-quality-AR-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/bridge-quality-AR-C-plan-result.json.

**HEADONLY — bridge-quality-AR-C terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/bridge-quality-AR-C. Ce résultat ne mesure pas un gain de vitesse.

**HEADONLY — contrôle trace indépendant préenregistré.** Revuefinale identifie forward_trace public touché par leparamètretrace mutable(aucun calcul changé). Aprèslesbridges encours, sélectionner seul le testexistant flash_matches_independent_reference_states_and_logits avecoracle07/MLX0.32.2pinnés ; vérifiernonvacuitédeslignesdecontrôle attendues pourchaquetrace référencée, ≥5tokens/48couches/étatsGDN etlogits248320. Laqualitédifférentielle18cas resteacquise au mêmebinaire, mais n’exerce pas cetteAPItrace. Pasdenouveaucode/compilation/GPUconcurrent, seulcontrôleaffectéajouté ; aucunevitesseinférée.

- 45-Q/R processus bridge-quality-DF-H : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/bridge-quality-DF-H-plan-result.json.

**HEADONLY — bridge-quality-DF-H terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/bridge-quality-DF-H. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus bridge-quality-DF-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/bridge-quality-DF-C-plan-result.json.

**HEADONLY — bridge-quality-DF-C terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/bridge-quality-DF-C. Ce résultat ne mesure pas un gain de vitesse.

**HEADONLY — vrai bridge qualifié avant vitesse.** 4brasAR/DF H0/C1, chacun3warmups+3réponses17tokens sur87/82/246 ; hashes/textes/nombres/compteursDFlash identiques entrevariantes etgoldensR2. Recovery14requêtes :4annulations,2erreursattendues,8complétions/reprisesexactes,247,79s. Tousrapportsvalidated, processus/lecteursjoints, zéroSwapout. Avantchrono128, exécutertraceoraclepréenregistré puis vérifierlignesnonvides ; pasdechiffredegain tirédequalité17.

- 45-Q/R processus trace-oracle : **failed_or_interrupted**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/trace-oracle-plan-result.json.

**HEADONLY — trace : test natif passé, garde de libellé échouée.** Test réel1passé/336filtrés,3,08s, logitsfinauxetreset byte-exacts ; enveloppesuperviseurfailed parcequelibelléattendu s4/gdn_state_46 absent. Inspectionfixture07 : elle contient les48layersmais uniquement GDN0/1 par token, pasGDN46. Ne pas annoncer un oracleindépendant des36états àpartirdecettefixture. Réanalyse sans nouvelleinférence :255contrôlesnonvides(240layers/10étatsGDN/5logits), RMSEetmax_abs0, reset248320,5tokens ; preuve headonly/trace-nonvacuity.json. Échecdel’enveloppe conservé, aucunseuilnumériquechangé. Les36étatsrestentcouvertsparledifférentielsériel18cas, pas indépendammentparcefixture. Sources/binairesidentiquesaugel, processusjoint/zéroSwapout. Démarrerécran128H0 puisC1 selonprotocole déjàpréenregistré, en conservanttoutesmesures ; aucunevitessejusqu’ici.

- 45-Q/R processus speed1-DF-H : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/speed1-DF-H-plan-result.json.

**HEADONLY — speed1-DF-H terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/speed1-DF-H. Bras vitesse complet, gain à analyser après comparaison appariée.

- 45-Q/R processus speed1-DF-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/speed1-DF-C-plan-result.json.

**HEADONLY — speed1-DF-C terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/speed1-DF-C. Bras vitesse complet, gain à analyser après comparaison appariée.

**HEADONLY — écran H/C positif, avant confirmation.** 3warmups+9mesures128tokens parbras, source/binaire communfigés, textes/hashes/compteursDFlashexacts ; octetsdemandéspendantledécode identiques répétéparrépété. MAIN TTFT8,873→8,396s(−5,373%), total19,857→19,102s(−3,801%), decode+2,638% ; HOLD8,375→7,901s(−5,662%), total19,892→19,046s(−4,252%), decode+3,280% ; LONG24,656→23,096s(−6,328%), total36,781→34,793s(−5,404%), decode+4,102%. AllocationMLXidentique ; surchargeempreintemediane≈2,4..4Mio/pic+4,7Mio ; compressionlogiqueC≈352Mio moindre. Rangesetmedianscomplets headonly/screen1.json, stablefalseconservé(selonwaiveruserpasveto), favorabletruepourlesautrescritères. ZéroSwapout, processus/lecteursjoints. Ne pas promouvoirle+decodecommecausedémontrée ; confirmerordreinverseC/H déjàprévu.
**Conditions avant ordre inverse.** Nouvelle réponse utilisateur àl’anciennedemandeRAM : « Je libère de la RAM ». L’alerte126,2Mio concernaitB1ancien, pasHEADONLY ; pasderebasagedel’ancre ni d’effacementd’échec. Lafermetured’appspeutmodifierlesconditionsdelapaireinverse : mêmesoptions/sources/poids, snapshotspré/postconservés, analyserlesdeuxpaires etcontrôlestémoinsaveccettelimite. LancerC1puisH0, mêmechauffeet3répétitions/prompt ; aucunpointéliminé, aucunegarantieDegainuniversel.

- 45-Q/R processus speed2-DF-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/speed2-DF-C-plan-result.json.

**HEADONLY — speed2-DF-C terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/speed2-DF-C. Bras vitesse complet, gain à analyser après comparaison appariée.

**PREFILL-2026-10-27-P01L — nouvelle piste de localité, avant prototype.** Demande de boostspréfillplusimportants. Nouvelle raison tirée de l’inspectionLFU : isoler le simple ordre par couche deP01 en **gardant toutes les opérations et réservations d’experts scalaires**. S2b/P01A/B utilisaient MoEgroupé ; aucun deleursrésultats ne mesure cettevariante. Hypothèse : réutilisation poids d’unecouche et localité ducachefichierSDD, sansGDNmultiligne/nouveaukernel ni changementduvieillissementLFU. Aucunpourcentageanticipé/attribué, cause du−decodeP01B nonprouvée.
- Prototype bloc≤128 : couches puis tokens, appelLayer::forward_lookahead(...None,0) inchangé pourchaquerow, matérialiserchaquesortieavant réutilisation desbanks ; mêmes headfinal/capturescausales/appenddraftrow1. Aucunbatch deroutes/dense, nouveaucacheexpert ou banque. Fallbackheadonly si lookahead>0 ouoptionHEADS0. MLXL3_FLASH_PREFILL_LAYERS=0|1, défaut0 ; headsresteconditionnéàvalidationHEADONLY. Vrai getterbridge128 et drapeauannulationpartagé, contrôleàchaquerow/couche, reset+reprise.
- Exiger mêmesétats/logits/captures/KV et **métadonnéesLFU/slots** faceausériel depuiscacheinitialidentique ; clone/resetmétadonnéesuniquementcfg(test), GPUdrainavantreset etbankinchangée. Matricecourte+87/129/257, compteheadfinal, continuation, contexte/erreurs, annulationaprèsdébutdetuileetaprèsunpremierblocdéjàcommité ; mutationsdétectées, anciennelimite numéricalesconservée. Oracles/bridgeAR/DF/erreursavantvitesse, cache3Gio53slots/allocator64Mio. Kani réel symbolique tenté, MLX nonprouvé siICE ; tests/Clippy/build/cfgsanschat/CI applicables.
- Baseline vitesse : HEADONLY1/LAYERS0 **seulement si confirmationHEADONLYpositive**, candidatHEADONLY1/LAYERS1 ; mêmesprompts/options/protocolerépétitions3 etordresH-C/C-Hconditionnels, seuilsTTFT+total≥1%chaqueprompt/décode≥−1%/extrafootprint256Mio/pic12Gio/zéroSwapout, ranges sansveto3% selonuser. Ne pasadditionnergainsincompatibles ; comparerchaquemécanismeisolément. DéfautLAYERS0 jusqu’àgainqualifié.
- Préparer les sources pendantl’ordreinverseHEADONLY estpermis ; **pasdecompilation/proveur/modèleconcurrent**. MesuresHEADONLYtoujourssurbinaires/source-v1figés, copiescomplètesdansheadonly/source-v1 etpatchpourrestauration. P01L sera uneidentitédistincte etne pourrarevendiquercespreuves commequalification de ses nouvellesboucles.

- 45-Q/R processus speed2-DF-H : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/speed2-DF-H-plan-result.json.

**HEADONLY — speed2-DF-H terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/speed2-DF-H. Bras vitesse complet, gain à analyser après comparaison appariée.

**HEADONLY — confirmation close, limites strictes conservées.** OrdreinverseC/H : TTFT MAIN/HOLD/LONG−3,094/−2,883/−3,310%, tempscomplet−1,225/−0,958/−1,998% ; decode−0,286/−0,708/−1,015%. Anciengateglobalfavorablefalse(HOLDtotal0,958%<1%, LONGdecode−1,015%<−1%), stablefalse ; nepasrenommer ceséchecs. Premierordre resteTTFT−5,373..−6,328 etdecode+2,638..+4,102.36réponsesmesurées+12warmups exactes, expert-demandbytesidentiques parrépétition/ordre, zéroSwapout/lecteurs etprocessusjoints. Résultatscomplets screen1/2 etpooled.json ; conditionsRAMchangéesparuserentrelespairesexplicitementnotées. PremièrecommandeanalysegroupéeSyntaxError avantécriture/calculeffectif, corrigée danscetterévision ; aucunnouveautestGPU.
**Décision portant sur la priorité préfill.** GainTTFT confirmé3..6%danslesdeuxordres, tempscomplet positifdansles6comparaisons, aucunralentissementdecode répété. Qualifierle gainpréfill local deHEADONLY, sans qualifier un gaindecode ni prétendre que touslesseuilsglobaux initiaux ontpassé. La priorité utilisateur porte désormais surlepréfill et accepte lavariation ; garder headsfinal dans le code(local), défautHEADS1préparéaprèsmesures etencoreàcontrôlerensélectionsansvariable. Activationapp/push nonfaits. Lesnombresdécode restentsimplementdescriptifs etune garantieuniverselle serait injustifiée.
**P01L — préparation source terminée, avantCPU.** Boucles scalaires par couche etgetter128préparés, capturesrow1 etannulationréelle ; métadonnéesExpertCacheclonablesuniquementcfg(test) etresetaprèsdrain pourlesoracles. ComparaisonscontreH0sériel, Cheadonly etClocal danslamatrice ; LFUcompletetI/Odoiventêtreégaux. Despatchesinitiaux ontétérefusés pourcontexte nonidentique, aucunesourcepartielle ; patchesciblésappliquésensuite. HEADONLYaétéchronométrésursonsource/binairev1figé, pas surP01L. NouveauKani porte surtokenU32symbolique(tousvalides+invalides) etdeuxbooléens,2tokens : forme/offsets/rejet,covers ; pasdestubGPU. Aucun résultatP01Lencore. Maintenant finGPUHEADONLY : compilation/proof autoriséesseules, puisqualificationavantnouveauchrono. BaselineP01LHEADS1/LAYERS0 commeprévu ; aucunpourcentaged’additionentreprotocoles. Lescopiesheadonly/source-v1permettrontleretraitdeP01LsansperdreHEADONLY ; sonnouveaudéfaut1devraquandmêmeêtrevalidédanslabinairesourcefinale.

**HEADONLY — appréciation utilisateur explicite.** Après communication des écarts −1..+4%decode, user « ça va −1à+4% enmoyennec’estduboost ». Garderlesrésultatsgroupés sansmoyennedesextrêmes : médianes6/bras/prompt, decodeMAIN/HOLD/LONG+1,079/+0,955/+1,778%, TTFT−4,210/−3,827/−5,074%, total−2,509/−2,107/−4,008%. SonacceptationconfirmelemaintienHEADS1pardéfautdanslecode ; anciensgatesfalseconservés, aucunboostuniverselouappinstalléeprétendu. P01Lresteexpérimentaldéfaut0 etencoursdecompilation/vérification.

**P01L — build etCPU terminés, premierGPUdémarre.** Clippystrictmlx/chat/all-targets passé, buildrelease moteur/tests passé, MLXsanschat compiledavec17warningspréexistants(notamment prédictionstests), CPU246passés/6ignorés. Kani réellement symbolique2tokens/U32+2bools : compilationICEintrinsics243 avantobligations, propriétésnonvérifiées. Source/binairegelp01l/source-v1.json etprototype-v1.patch ; HEADSdéfaut1/LAYERSdéfaut0, nosbenchmarksHEADONLYv1nonconfondus. Préflightsecteur/silenceréussi, nouvelleancrep01l/anchor.json pourcetteexpérience, aucuneanciennefailureeffacée. MatriceH0/Head1/Local1 depuismêmecachemétadonnéesfreshmaisbanquesinchangées ;24comparaisonscourtespuislongsseulementaprèsinspection. Mutantsseront compilésandexécutésdansphaseCPU/GPUdistinctesavantpromotion, pasenparallèledecepremiertest.

- 45-Q/R processus model-short : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/model-short-plan-result.json.

**P01L — premiermodèlecourt validé.** 1testphysique/336filtrés,24comparaisons(6longueurs×2modes×2candidats) faceausériel, LFUcomplet(keys/counts/ages/clock/pending/prédictions) etI/O exacts,248320logits/états/captures/KV/continuationbyte-exacts ; annulation après2rows et6146rows(premierbloc128déjàcommité), resetdraft/target/reprise passent.65,02s, zéroSwapout, enfantjoint. AvantautreGPU, phaseCPUcompile2mutantspréenregistrés : clockLFUcorrompuuniquementcheminlocal(doitéchouerLFUàlongueur1), capturesrow0répétéesuniquementlocal(doitéchouerKVàlongueur2). Sourcesnormalesrestauréesavanttouteexécution ; nivainepariténichronodéduitdesbuilds.

**Suite utilisateur miseenfile(2026-10-27).** « PouraprèsregardeTensorFoldpourdesidéespréfilletdecode ». Terminer/qualifier ourejeterP01L etmaintenirHEADONLYvalidépréfill, puis rechercherTensorFold(identité/révisionetantécédentslocauxàrésoudreavantnouvelleanalyse). Cetteinstructionnedemandeaucunmessageexterne,pushouinstallation. Aucun nouveauportageTensorFoldpendantleprotocoleP01L ; futureinspectionpréenregistréedanssonentréepropreavantrecherche.

- 45-Q/R processus lfu-negative : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/lfu-negative-plan-result.json.

**P01L — lfu-negative terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/lfu-negative. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus capture-negative : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/capture-negative-plan-result.json.

**P01L — capture-negative terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/capture-negative. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus model-87 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/model-87-plan-result.json.

**P01L — model-87 terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/model-87. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus model-129 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/model-129-plan-result.json.

**P01L — model-129 terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/model-129. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus model-257 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/model-257-plan-result.json.

**P01L — model-257 terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/model-257. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus native-lib : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/native-lib-plan-result.json.

**P01L — native-lib terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/native-lib. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus native-main : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/native-main-plan-result.json.

**P01L — native-main terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/native-main. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus contracts : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/contracts-plan-result.json.

**P01L — contracts terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/contracts. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus openai_transport : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/openai_transport-plan-result.json.

**P01L — openai_transport terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/openai_transport. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus runtime_gpu : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/runtime_gpu-plan-result.json.

**P01L — runtime_gpu terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/runtime_gpu. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus bridge-recovery-r2 : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/bridge-recovery-r2-plan-result.json.

**P01L — bridge-recovery-r2 terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/bridge-recovery-r2. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus bridge-default-AR : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/bridge-default-AR-plan-result.json.

**P01L — bridge-default-AR terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/bridge-default-AR. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus bridge-quality-AR-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/bridge-quality-AR-C-plan-result.json.

**P01L — bridge-quality-AR-C terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/bridge-quality-AR-C. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus bridge-default-DF : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/bridge-default-DF-plan-result.json.

**P01L — bridge-default-DF terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/bridge-default-DF. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus bridge-quality-DF-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/bridge-quality-DF-C-plan-result.json.

**P01L — bridge-quality-DF-C terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/bridge-quality-DF-C. Ce résultat ne mesure pas un gain de vitesse.

**P01L — correction complète inspectée avantvitesse.** 36comparaisonsfull-logits/états/captures/KV/continuation faceausériel :9longueurs×AR/DF×headonly/local ; LFUcompletetI/Oexacts depuismêmesmétadonnéesinitiales, nombredeheadsvérifié ; erreurs/contexte etannulationaprès2rows/aprèsbloc128avecreset/reprisepassent. Deuxmutants LFU/capture détectés101etsourcesnormalesrestauréesaugel. SuitesMLX276passés/166ignorés, CPU246/6 ; aucuneinférenceinventéedepuislesignorés. Bridge14requêtes/4cancellations/2erreurs/8réponses complètes passé,301,57s ; qualitéAR/DF3prompts87/82/246,3warmups+3réponses17parbras, hashes/textes/compteursidentiquesauxgoldHEADONLY, octetsdeDecodeDFégaux. DefaultH sansHEADS/LAYERSaexercéle sourceHEADS1/LAYERS0. ZéroSwapout/enfantslecteursjoints surchaquegroupe ; vraiKaniMLXICE/nonvérifié. Débutécran128H=HEADS1/LAYERS0 puisC=HEADS1/LAYERS1,mêmebinairesource-v1,mêmesrèglesdéjàpréenregistrées ; aucuneperformanceP01Lencorequalifiée.

- 45-Q/R processus speed1-DF-H : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/speed1-DF-H-plan-result.json.

**P01L — speed1-DF-H terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/speed1-DF-H. Bras vitesse complet, gain à analyser après comparaison appariée.

- 45-Q/R processus speed1-DF-C : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/p01l/speed1-DF-C-plan-result.json.

**P01L — speed1-DF-C terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log p01l/speed1-DF-C. Bras vitesse complet, gain à analyser après comparaison appariée.

**P01L — REJETÉ, retrait avant suiteTensorFold.** Écran128H=HEADS1/LAYERS0 vsC=HEADS1/LAYERS1 : MAIN TTFT8,827→9,969s(+12,935%temps), total20,205→21,666s(+7,231%), decode−3,394% ; HOLD8,554→9,437s(+10,328%), total20,630→21,815s(+5,742%), decode−2,433% ; LONG23,989→26,865s(+11,991%), total37,040→39,515s(+6,682%), decode−0,998%. Toushashes/textes/compteursetoctetsdemandésexacts ;3warmups+9mesuresparbras, zéroSwapout/lecteurs etprocessusjoints. Rangesetcomparaisonp01l/screen1.json, favourablefalse/stablefalse ; aucuneconfirmationinversée ni recherchedepointfavorable. Pertepréfillnette, doncretirerleprototype ;2eordrenonlancé. LesmétadonnéesLFUégales excluentcechangementdanscetessai, ellesneprouventpasunecausepourP01B. Synchronisationssupplémentairesparrowplausiblesmaisnonisolées ; aucunprofiltimingGPUexclusifréalisé.
- Archivagep01l/rejected-final(sourcesentières/patch/SHA), modèles/tests/erreurs etmesuresconservés. Restaurer3sourcesHEADONLYv1dontdéfautHEADS1, main/ssd_moe/flash_supportàHEAD ; aucuneprotection oubarrièreGPUretiréepourforcerungain. GarderseulementlecodeHEADONLYqualifiéetlescorrectifssuperviseur. NouveauKaniSymboliquefinal2tokens/allU32+bool, puisformatClippy/buildmlxs/CPUetvraibridgedéfaut(headssansvariable)finalàinspecter. Aucunappinstall/push/release.

**TENSORFOLD-2026-10-27-READ — avant recherche, suite explicitement demandée.** P01Lclos/rejeté, HEADONLYretenu ; lirel’historiqueTensorFold/TensorFlod etsesrapports, résoudrerepodéjàconsulté, vérifierSHAcourantviaGitHubetdiffdepuislespinsanciens. Lirelesfrontièrespréfill/décodepertinentesetnotrecodefinalpourretenirquelquespistesdistinctes ; neréexécuteraucunessaihistoriqueparsimplechangementdenom. Inspectionreadonlyseulement, rapportavecsrc/SHAs/limites etrésultatsdéjàconnus ; pasdenouveauproto/benchmark/processeurGPU avantpréenregistrementdistinct. Pasdemessageextérieuroupushautorisé. RéaliserpendantlesvérificationsCPUducodefinal, sansautreinférenceconcurrente.

**HEADONLYfinal — source retenue construite, validationaffectée avantclôture.** P01Ltotalementretiré ;qwen4identiquev1mesuréexceptédéfaultexpliciteHEADS1, flash_draftbyteidentique, runtimehorsharnaisKaniidentique ; seulharnaisfinalmodifiépourtokenU32symbolique/headsbool/formes-offsets-rejet2tokens. Clippystrict/buildengine+tests/MLXsanschatpassent. Kani finalcompileICE(nonvérifié). Hashesheadonly/final/source.json, patchretained.patch. Préflightsecteur/silenceetnouvelleancrevalidationfinale ; exécuter12casphysiquescourts/suitesnormalesetvraibridgedéfautAR/DFsansvariableHEADS(autresflagsB2pinnés), comparésàgoldheadv1. Pasdenouveauchrono/répétitiondesmesuresinchangées. Sourcev1preuvesdéjàacquisescommecalculretenu, nouvellebranchdefaultàcontrôler.

- 45-Q/R processus model-short : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/final/model-short-plan-result.json.

**HEADONLY — model-short terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/final/model-short. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus native-lib : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/final/native-lib-plan-result.json.

**HEADONLY — native-lib terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/final/native-lib. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus native-main : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/final/native-main-plan-result.json.

**HEADONLY — native-main terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/final/native-main. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus contracts : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/final/contracts-plan-result.json.

**HEADONLY — contracts terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/final/contracts. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus openai_transport : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/final/openai_transport-plan-result.json.

**HEADONLY — openai_transport terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/final/openai_transport. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus runtime_gpu : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/final/runtime_gpu-plan-result.json.

**HEADONLY — runtime_gpu terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/final/runtime_gpu. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus bridge-default-AR : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/final/bridge-default-AR-plan-result.json.

**HEADONLY — bridge-default-AR terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/final/bridge-default-AR. Ce résultat ne mesure pas un gain de vitesse.

- 45-Q/R processus bridge-default-DF : **completed_expected_outcome**, joint=True ; docs/measurements/issue54-prefill-20261027/headonly/final/bridge-default-DF-plan-result.json.

**HEADONLY — bridge-default-DF terminé.** Résultat attendu vérifié, zéroSwapout, processusjoint ; rapport/log headonly/final/bridge-default-DF. Ce résultat ne mesure pas un gain de vitesse.

**HEADONLYfinal — clos, code local retenu.** Inspection des8plans finale : statuts attendus complets, zéro nouveauSwapout,8enfants joints ; bridges AR/DF également reader_joined. Suites figées finales : lib181passés/156ignorés, main44/8, contrats16/0, OpenAI35/0, runtimeGPU0/2, total276/166. Test physique sélectionné séparément1passé/336filtrés :12cas1/2/7/8/9/17×AR/DF, logits248320/états/captures12800/KV/continuation bitexacts, headcounts et erreurs. Bridge final sans variablesHEADS/LAYERS :3warmups+3réponses17 parmode, textes/hash/comptes et profilDF horssecondes dont octetsdemandés égaux aux goldsHEADONLYv1explicite1 ; binaire SHA4e3fb4122b4a26b1dcc58ebdc75ef605b6263e5060d52b10f95b23d705f28125. La première lecture de comparaison traitait à tort dflash_profile=null enAR comme dictionnaire ; arrêt avant publication du rapport, erreur conservée inspection-r1-error.txt, lecteur corrigé puis comparaison réussie sans nouvelle inférence. verification-inspection.json et source.json décrivent le code réellement retenu : qwen4diffv1seulementdéfaut1, flash_draftbyteidentique, runtimehorscfgKaniidentique. CPU246/6 et testsPython16 du superviseur déjàpassés, compilationsfmt/Clippystrict/buildmlxchat/MLXsanschat réussies ; pasde répétition nonaffectée. Kani réel2tokens tokenU32/headsbool échoue avant obligations parICEintrinsics243 : nonvérifié, aucune preuveGPU. Aucun nouveauchiffre depuis les validations17 ; gains128DFB2 et anciensgatesreverseéchoués restent décrits sansrequalification dans README/pooled.json. P01B/P01L retirés, aucunessaiGPU encours, aucunpush/appinstall/release.

**TENSORFOLD-2026-10-27-READ — terminé, recherche seulement.** Repo ashhart/TensorFold fixé b30d5b9d36786ff778b4bb7a7e1c4b5d26de126e (27oct09:35:14Z), moteur natifZig ; comparaison parblob avec pin46a08c18608153bfc566703a88acc883bc6140f4 et recherchePython0.6.6 antérieure. Treecomplet,18fichierscollectés/régionspertinentesinspectées ; listesAPIcompareplafonnées, pasd’auditcomplet1885commits. Manifeste URLs/blobs/SHA256 etlimites docs/measurements/tensorfold-20261027/sources.json ; sourcesamont sousbuild/tensorfold-review/<sha> horsGit. Deuxpistes distinctes : fusionexacte d’offsetsSSDadjacents versiovec(sanssurlecture, LFUinchangé) ; poolglobaldynamique multi-couches àsimuler avantport, déjàévoquéarchitecturalement59 etmaintenantillustréparFSR. Aucunbénéficechiffréprévu.
- Recoupement final corrige la première idée cache :31 était préparation mais47R aensuitemesuréunprofilstatique(nonqualifié, OFF−0,766/−0,536%),55replaydédupliquérejetéhorsMAIN(HOLD+0,462/+0,541%jobs). VariableLAYER_SLOTSdéjàprésente ; aucunretry47/55 ni nouvellecalibration lancés. Rapport54/55 relu etrésultatsconservés. Le poolglobalCLOCK/leases est une autrearchitecture, pasunprofilretouché.
- PrototypeMetalEXL3amont trouvéetinspecté(projection/kernel/tests/banc), maisBF16+sommescompenséesTwoSumdiffèrentdeFP16/FMA/splitK ; packEXL3pasencoreserviparmoteurnatif. Partage/décodagehoisté déjàprésentouexploréchez nous(Q27/54), pasdeportdirect. FSR9composants/qualification16..48Gio n’estpasnotreEXL3 12segments/cache3Gio ; testsdeviceetcheckpointencore requis parleurcontrat. Prioritédemandes/AIO nejustifiepasretourF_NOCACHE12F/G, prédictions72/73 ouPLEcacheS1déjàrejetés.
- Rapport docs/measurements/tensorfold-20261027/README.md : sourcesprimairespinnées, différencescode/histoire, pistesetsuitesconditionnelles. Aucuneexécutionamont/prototype/benchmarkTensorFold, aucunevitesseprésumée, tousessaisactuelsclos ; touteexpériencefutureàpréenregistrerséparément.

**TENSORFOLD-MIA-2026-10-27-READ — avant extension demandée par l'utilisateur.** Identifier le TensorFold de Mia via sourcesGitHub publiques, fixerrepo/branche/SHA/date et lienavecashhart(basediff/fork), puis lireleschangementspréfill/décode distincts. Compareraupinb30d5b9 etauxrejets47/55/Q27/54/P01B/P01L ; aucun doublon debenchmark ni code moteur modifié. Recherche seule, preuves/limites dansle dossierTensorFold ; aucun nouveauGPU/build/prover ni publication. HEADONLYfinaletvérifications restent clos.

**TENSORFOLD-MIA-READ — terminé, aucune expérience.** MiaAI-Lab/TensorFold est un forkashhart, main71377a5373ed7b394f1b480ba2a6a3986b03af1c du28septembre, ancêtre4591commitsderrièreb30d5b9. Trentebrancheslistées ; flash-next-prefill-rows e0f08fa8adb86f657a489cd3e546adb376907718 a1commitnonamont du2octobre, mais overrideCUDAignoreEXL3. Travailrécent pertinent dans MiaAI-Lab/Qwen3.8-Flash-Next-Single-DGX-Spark-TensorFold e1f564eb915bb5272474b6c1c527aec3b9ed3de6 du25octobre, baseashhartdb281878ddb836fd0df510d8771ecb7e0fe47d26+patches, moteurZigCUDA. Neuffichierscollectés/régionscibléesinspectées, patches14/15/21/29/30 etconfigREADME, pasd’auditcompletdesgrossespatches0001..0013 ; sources/métadonnées/SHA sousdocs/measurements/tensorfold-20261027/mia-sources.json etbuild/tensorfold-review/mia/<sha>.
- 0014 rapporte+13,4..14,7%préfill enA/Balternés3démarrages/bras×3prompts surGB10/FP4/KVFP8 : résultatamont seulement, pasreproduit. Vraikernelpartagepoids/cp.async/mémoirepartagée, seuil1024lignes ; pasactifsurnos82/87/246tokens. PasdeportCUDA/NVFP4→MetalEXL3présumébitexact, pasréactivationP01B/P01L ni promessedecodeinchangépournotrepipelineSSD.
- Cachesnapshots0029/21(ownership/drain/générations/budgets) pertinent pourS3Flash+DFlash connu : productionclearePromptCache ; ancienS3replayexactmaisdernièreadmissionbackingnonqualifiéeavantretrait. Aucunerepriselancée, pasidéeprésentéeneuve. FaiblesTTFTamont68..78mssontpromptsrépétés/restaurationàun token, paspréfillfroid ; documentsdistinguentlesdeux.0015réactivitéconcurrente aveccoûttotalmixte+22%, pasgaindecodeisolé ; mémoiresystèmeCUDApasgaindébitdémontré.
- Rapportmia.mdliédansREADME : critères/identités/limitesetantécédents. Aucunmoteurtiers/image exécuté, aucunnouvellemesure/prototype ni codeexécutablemodifié ; aucunessai encours, HEADONLYetbilanfinalinchangés. Touteimplémentationfutureàpréenregistrerséparément.
