# Image21 · Studio et M5 — 2026-11-22

[Journal du mois](../2026-11.md) · [Recherches](../README.md)

### 2026-11-22 · IMAGE21-STUDIO-M5 · validation fonctionnelle locale

Suite du checkpoint EXL3 de Qwen-Image-2.1 (source d26bb612, 3,999249 bpw).
Base Studio 418836fe. Le contrôle CUDA précédent reconstruisait le débruiteur en BF16.
Cette validation exerce le shader QMM Metal sur poids compressés et le chemin de génération de Studio.
Un M5 de 24 Gio, un modèle à la fois. Oracle NumPy indépendant sur 3/4/5 bits,
128 entrées, 256 sorties et 1/32/35 lignes, seuil d'erreur relative L2 de 0,004.
Neuf comparaisons physiques conformes (maximum 0,000613). Premier PNG 512 × 512 à deux étapes par le moteur Python.
En cours : exercice du paquet Desktop local sur 512 × 512, 40 étapes, contrôle de l'image et des erreurs.
Aucune comparaison de vitesse, de consommation ou de fidélité de l'image avec BF16 prévue.

**Validé sur le M5**. Depuis la barre latérale de Studio, sélection du dossier local
et génération effective d’une théière bleue dans la fenêtre, graine 987406473, 512 × 512,
40 étapes (3 min 59 s pour le débruitage sur un essai). PNG affiché et enregistré,
251 076 octets, SHA-256 7b018ca8fc9418ba2d6659cc6909a0d013dde0baaa12558fdb9fd710c1cd87cd.
Commande de construction locale `scripts/build-desktop-test.sh`, signature vérifiée.
SHA-256 du binaire bc43dd94793e510e6d8985c8698e9a9ca7091640ff92e1eb59f968425192271d,
du manifeste 1f61ed6a36d89530d43946a89a3c45faad7a120acfac357ffd25b131a3f399e0.
Test physique final `python tests/image21-metal.py` avec MLX 0.32.4 : neuf matrices/tailles
comparées et six entrées invalides rejetées, aucun contrôle sauté. Le test Swift a vérifié
le double appel, le dossier sans manifeste et une nouvelle tentative. Format et lint Python réussis.
CrossHair indisponible, pas de preuve formelle du parcours GPU. Première compilation Swift
interrompue sur le constructeur de NSBitmapImageRep, corrigée avant le test utilisateur.
VRAM, RSS et comparaison BF16 de cette génération non mesurées. Édition, 768, 1024,
autres GPU et CI distante non testés. Paquet de test signé localement.
Preuves locales dans le dossier de travail `build/image21-studio/` du dépôt de départ :
`gui-worker.log`, `kernel-test-final.log`, `studio-build-final.log`, `generation-m5.png`.
[Utilisation et composants](../../../docs/studio-image21.md).

#### PR 186 · contrôle de visibilité des longues réponses (2026-11-22)

Avant modification, le même test échoue sur main 418836fe et sur 67c8b702 à
code-hotel. Le journal indique une fenêtre de 700 points, document de 31806 et
offset de 31106 (fin atteinte). L'OCR transcrit « VISIBLE Long generated source
remains CODE HOTEL ». Hypothèse : le marqueur multi-mots est coupé sur deux
lignes et Vision intercale du texte voisin. Essai prévu : identifiant de fin
unique en un mot pour chaque fragment de code, même ligne source géante et même
oracle visuel strict. Vérifier tous les points de contrôle sur le Mac et en CI,
y compris les étapes après le code. Aucun changement de rendu prévu.

Résultat local : macOS M5, binaire du contrôle Swift 6 optimisé, 30/30 vues
validées par capture native et OCR CPU, zéro première lecture manquée, y compris
code-hotel, outils, fin et redimensionnement (journal visibility-fixed.log).
Le premier lancement local s'est terminé avant le premier marqueur ; un second
a détecté un redimensionnement externe. La capture bitmap s'effectue désormais
en arrière-plan ; le contrôle explicite d'affichage physique conserve sa fenêtre
au premier plan. Une compilation intermédiaire interrompue par modification de
StudioView a été reprise sur les sources finales. Pas de preuve formelle de Vision.
Le test de clics de desktop-and-protocol a aussi signalé que la nouvelle entrée
image déplace le bouton de création de conversation. L'action image passe sous
l'historique pour préserver les coordonnées des commandes existantes. Les essais
locaux du harnais de clics se sont arrêtés au clic recherche avant l'attestation
finale ; validation de ce scénario à confirmer par la CI de la PR. Contrôle
d'inventaire local : 342 fichiers conformes. Aucun poids ou résultat de performance
modifié. Journaux et captures dans build/image21-studio du dépôt de départ.

Complément : CI du commit b3c5d550, 29 contrôles verts ; dans les journaux, les
30 captures de visibilité passent (aucune première lecture manquée) et les deux
historiques se terminent à zéro point du bas. Mais le test de clics sort à zéro
avant sa fin, à la recherche (même symptôme sur Mac local). Ne pas compter ce
premier résultat comme validation des clics. Pile obtenue au breakpoint exit :
swift_task_asyncMainDrainQueue termine le processus. Le harnais pilote désormais
sa boucle AppKit et termine explicitement après les assertions ; le lanceur CI
vérifie aussi sa ligne finale. Reproduction locale de l'ancien faux succès
(journal tronqué rejeté) puis exécution du binaire corrigé : contrôles physiques
de la zone du bouton, du champ de recherche et du pied de barre atteints,
3212 assertions terminées, aucune ignorée. Signature finale acceptée sur ce
journal. Preuves : experience-debug.log, experience-check-retry.log et
experience-lifecycle.log dans le dossier de validation. Ce complément ne change
aucun code de Studio. Vérification macOS distante suivie sur la PR 186.

### IMAGE21-M5-QMM-01 · 22 novembre 2026 · préenregistré avant prototype

Point de départ Studio 326265f11bae, MLX 0.32.4, M5 24 Gio, modèle local Qwen-Image-2.1, 33 shards, 224 projections. IMAGE21-STUDIO-M5 a validé les sorties du QMM scalaire par groupe de 32 lignes, pas mesuré de variante. Q27P-02/04 appliquaient le partage sur des projections de modèles texte. Nouveau cas : 1024 lignes image à 512 px, checkpoint MCG 3/4 bits. Tester sur la branche locale séparée codex/image21-denoiser-kernels. A = worker original figé (build/image21-kernel-study/ref), B = kernel partagé existant : tuile 64×32×16, quatre SIMD, charger/décoder une fois pour quatre blocs de lignes, conserver A pour moins de 128 lignes. Cache Python des kernels dimensionné pour les signatures de ce modèle. Aucun raccourci dans le scheduler. Examiner aussi décodage en matrice temporaire + GEMM, Hadamard fusionné, cache de texte et calcul approximatif inter-étapes ; consigner lesquels sont déjà actifs et les compromis.
Avant vitesse : NumPy indépendant 3/4/5 bits, queues autour du seuil et de 256, oracle relatif L2 < 0,004 ; comparaison exacte de la projection A/B avec vrais poids et parité de l’image/états sur le worker, graine 987406473, prompt constant, 512×512, pilote 2 étapes. Tester court et queue partielle. Après qualification, une chauffe A/B, puis ABBA à 4 étapes en processus successifs sur le M5, un modèle GPU à la fois, relever durées murales, débruitage et pic RSS (time -l). Confirmer aussi l'image en 40 étapes si gain ; comparaison au témoin de même prompt. Ne pas extrapoler aux autres tailles/puces. Preuves build/image21-kernel-study. Journaliser toute divergence/interruption. Pas de publication.

QMM-01 qualification réussie. 27 matrices synthétiques (9 nombres de lignes × 3 largeurs de code) et 6 rejets ; 21 tenseurs du bloc 0 sur poids réels, sur 35, 129 et 1024 lignes, identiques au bit. Deux sorties finies du débruiteur de forme (1,1024,64) identiques au bit, PNG décodés identiques entre les deux workers à deux étapes. Chauffes effectuées, passage à la série ABBA sans instrumentation. Logs oracle.log, real-projections.log, Apilot.log et Bpilot.log.

### IMAGE21-M5-QMM-02 · préenregistré avant prototype
Sur le nouveau cas image, tester deux variantes de B sans changement de checkpoint : C partage 4 fenêtres de profondeur par barrière (_qmm_tensor_window_kernel.metal, STEP_TILES=4, BM64 BN32) ; D tuile BM32 BN64 dans le kernel partagé B. Références Q27P-04/07b (autres poids, 256 lignes). Comparaison des sorties complètes finies au bit sur poids réels 3 et 4 bits à 129 et 1024 lignes puis micro des projections représentatives à 1024 lignes, 1 chauffe et trois tours BCD/DCB/BCD avec entrées renouvelées, mx.eval, mêmes précisions. Noter contrôle de forme et d'écart, moyenne pondérée par fréquences du manifeste. Confirmer sur le worker les variantes prometteuses avant de les retenir ; mémoire, fidélité et dérive séparées. Pas de GPU en concurrence avec QMM-01.

QMM-01 ABBA 4 étapes : A 22,36 et 24,21 s murales, B 16,93 et 19,30 s ; 4 PNG identiques. Maximum RSS respectif 8,37/9,18 et 8,44/8,54 Go, empreinte processus maximale 18,53–18,64 Go. Confirmation longue prévue. QMM-02 micro terminé : 6 formes/fréquences du manifeste, 129 et 1024 lignes, B/C/D identiques à la référence dans les 36 comparaisons. Somme des médianes pondérées B 1978,4, C 1927,2, D 2001,0 ms (projection seule). D pénalise notamment la sortie MLP à 4 bits ; sa grille a bien été ajustée à BN64. C potentiel modeste et variable ; qualification des états et pixels du worker C, puis crible CBBC à 4 étapes avant choix pour 40 étapes. Tous les shaders utilisent BK16. Aucune attribution de ces microtemps au délai du modèle.

### IMAGE21-M5-QMM-03 · préenregistré avant prototype
ExLlamaV3 16a49792, modules/quant/exl3.py, bascule les longues séquences vers reconstruction + GEMM. Tester un poids temporaire FP16 dans la base Hadamard (pas de cache permanent des 224 matrices, pas de modification du disque), puis mx.matmul sur Apple M5 ; coût brut maximal 96 Mio par projection réelle. Nouveau cas : checkpoint image trellis MCG, 1024 lignes. Prototype hors production. Valider d'abord la reconstruction sur la matrice de référence NumPy du test historique, puis A/E sur les six formes 3/4 bits du modèle, 129 et 1024 lignes, forme/valeurs finies et mots différents, L2 relatif. Rejet de l'activation par défaut si divergence avec A ; ne pas lancer de comparaison de vitesse modèle sur échec. Si bit-exact, ensuite mesurer en incluant la reconstruction. Hypothèse des temporaires de graphe à vérifier avant modèle. Exécuter après QMM-02 sans concurrence GPU.

QMM-02 CBBC : C 16,23/18,78 s, B 17,54/18,82 s murales ; débruitage C 2,22/2,55 contre B 2,31/2,69 s/étape (4 étapes). Même PNG que A, états du pilote identiques. Le petit écart C/B reste incertain ; confirmation longue pour C et B face à A. QMM-03 : 98304 poids FP16 reconstruits égaux au bit à NumPy. Sur les projections réelles, 8/12 sorties égales, mais K=12288 diverge sur les deux débits (L2 relatif maximal 0,000191). Pas d'activation globale. L'audit localise l'écart après le produit (mêmes poids, chemin GEMM différent). Révision QMM-03b avant micro : limiter l'essai aux quatre formes K=4096 qualifiées, sur 1024 lignes ; comparer C et E en incluant le décodage du temporaire à chaque appel hors graphe, avec 1 chauffe, trois tours alternés ; ne pas retenir de reconstruction globale persistante dans le graphe compilé. Si E est plus lent ou exige plus de mémoire sans contrepartie nette, garder le candidat compact.

QMM-03b : les microtemps des formes K4096 montrent un gain modeste et variable (C/E, médianes en ms : 3 bits 7,61/7,80 et 12,11/11,87 ; 4 bits 3,96/3,65 et 12,04/11,26). Une matrice dense demande 32 à 96 Mio supplémentaires par appel ; ces petits écarts ne justifient pas de matérialiser les poids constants dans le graphe compilé. Non intégré, pas de débit image revendiqué. QMM-01/02 confirmation longue : chemin C intégré provisoirement dans la copie locale du worker distribué, mêmes shaders/grilles, nom de kernel distinct. Oracle physique enrichi (comparaison bit à bit par tranches courtes), pilote sur les ressources empaquetées, puis 40 étapes F (C distribué), A, B, même graine et prompt publiés. Comparer aux pixels historiques comme contrôle supplémentaire ; mesurer l’empreinte macOS en plus du RSS. Toute dérive majeure limite l'attribution d'un petit gain F/B.

QMM-02 extension de correction préenregistrée : hors chronométrage comparatif, vérifier les deux autres résolutions proposées par Studio (768 et 1024) sur le worker final empaqueté contre A. Un pas complet par configuration, deuxième prompt et graine 371, hash de la sortie finie du débruiteur et égalité des pixels de taille exacte. Exécuter séquentiellement après les 40 étapes ; ne conclure à aucun débit soutenu de ces deux pilotes. En cas d'échec à une résolution, conserver la trace et restreindre le chemin s'il y a une divergence.

IMAGE21-M5-QKV-AUDIT avant lecture des poids : vérifier hors GPU, sans changer le code, si les échelles/signes d'entrée (suh) sont identiques entre Q,K,V et entre proj/gate sur chacun des 32 blocs. Une rotation pourrait être commune seulement si ces vecteurs FP16 sont identiques ; dimensions et nombre de comparaisons contrôlés. Ne pas inférer de gain de débit de l'inventaire. Source : packing des projections MFLUX et Diffusers.

QKV-AUDIT clos : 128/128 paires différentes au bit (Q/K, Q/V, K/V, proj/gate sur 32 blocs, chacune 4096 valeurs finies). Une fusion de dispatch reste possible avec des rotations propres à chaque projection. Le partage d’une activation déjà tournée serait incorrect sur ce modèle. Données input-scales.json. QMM-02 contrôle de dérive supplémentaire préenregistré : répéter le worker final à 40 étapes après A et B, avant les pilotes de résolution. Comparer ses pixels et ses durées aux autres runs, relever les intervalles et les conditions d'alimentation ; ne pas attribuer tout effet d'ordre au kernel.

QMM-01/02 série longue initiale terminée : F40 113.28 s, A40 249.71 s, B40 156.98 s du lancement à la sortie, même PNG 512 × 512 que la référence historique (SHA-256 7b018ca8fc9418ba2d6659cc6909a0d013dde0baaa12558fdb9fd710c1cd87cd). Répétition finale engagée pour contrôler la dérive. Contrôles locaux : oracle final 27 cas numériques (dont 15 comparaisons exactes par tranches), 6 entrées invalides ; contrôle de l’inventaire sur 342 fichiers, 6 tests de cet inventaire, ruff, scripts de paquet et ressources comparées octet pour octet. py_compile système 3.9 n’a pas pu écrire son cache ; relance réussie avec Python 3.12 de production. CrossHair absent.

Extension résolution, premier essai interrompu : A (code original) à 768 px/1 étape a produit au moins une valeur non finie avant le décodage VAE. Preuve A-768-one-step-failed.log. Dans le LinearScheduler MFLUX épinglé, pour une seule étape sigma=1, le rééchelonnage terminal calcule 0/0. Le test a bien refusé l'état ; pas de parité déclarée pour 1 étape. Protocole corrigé avant relance : enregistrer la valeur du scheduler stock à 1 et 2 étapes sur CPU, puis même deuxième prompt et même graine avec 2 étapes à 768 et 1024. Comparer les deux états et les pixels de chaque paire. Pas de modification du scheduler dans l'optimisation.

QMM-01/02 **validé sur le M5, code local**. 512×512/40 étapes, ordre F A B F : 113,28 / 249,71 / 156,98 / 133,75 s murales ; débruitage du témoin 5,94 s/étape, variante retenue 2,47 puis 3,08. Réduction moyenne du délai 50,5 % (2 candidats, 1 témoin ; répétition candidate 20,47 s plus lente). Maximum RSS A 8,12 Go, F 8,45/8,36 Go ; empreinte pic macOS A 18,57 Go, F 18,57/18,56 Go. Le surcroît RSS est réel sur ces runs ; pas de promesse d'économie mémoire. Forme 768/1024 testée à deux étapes sur deuxième prompt/graine, deux sorties du débruiteur finies et pixels RGB identiques pour chaque paire. Un seul GPU, macOS 27.3 26C5047e, M5 24 Gio, MLX 0.32.4, MFLUX d39c9639. Le problème hérité à une étape est reproduit indépendamment dans le scheduler. QMM-03/03b clos, reconstruction non intégrée. QKV-AUDIT clos. Pas d'essai en cours, pas de publication. Vérification symbolique non exécutée (python -m crosshair check : module absent). La branche locale distincte conserve le défaut window pour au moins 128 lignes et le chemin court historique. Scripts d'empaquetage, oracle et contrôle CI de ressources adaptés. Aucun remplacement d’app.
[Rapport, sources et résultats structurés](../../../docs/measurements/image21-m5-20261122/README.md).

Instrumented two-step runs (original to candidate) measured 768 px: 8.47 to 8.56 s/step, 1024 px: 27.21 to 31.38 s/step. These runs synchronize each denoiser result to the CPU for hashing, with one pass per arm. The 1,024 px candidate was slower in that check.
