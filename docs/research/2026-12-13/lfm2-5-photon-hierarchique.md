# LFM2.5 · lecture hiérarchique PHOTON — 2026-12-13

[Journal du mois](../2026-12.md) · [Recherches](../README.md) · [Mesures](../../measurements/prompt-selection-20261213/lfm-photon/README.md)

Ces essais ont été réalisés sur une copie locale modifiée de la révision
`7e4cbf879baec926b95f556956c433491c157bcd`. Ils portent sur LFM2.5 350M, pas
sur Qwen4, et ne transfèrent aucun poids vers Qwen4. Les rapports et journaux
sont archivés sous
[docs/measurements/prompt-selection-20261213/lfm-photon](../../measurements/prompt-selection-20261213/lfm-photon/README.md).
Aucune nouvelle inférence ni mesure GPU n'a été effectuée pour cette fiche.

### LFM-PHOTON-20261213 — accélère le premier passage mais perd de la qualité

- **Question et hypothèse.** Tester une lecture hiérarchique inspirée de PHOTON
  sur le modèle génératif LFM2.5 350M MLX 4 bits (révision
  `f6cb4e006bb7a2d8a6afa14ec0a53e0586f65a5b`), sans modifier le modèle de base.
  Les projections diagonales apprises par canal réduisent la résolution de
  certaines couches du prompt ; la génération autarégessive LFM reste
  séquentielle, sans RecGen ni décodage parallèle PHOTON.
- **Changement.** `benchmarks/lfm_photon.py` et l'adaptateur V3 archivé
  (`attempt3/hierarchy.safetensors`, six tenseurs FP32, 10 240 paramètres,
  41 427 octets). V1/V2/V4 sont des variantes exploratoires ; V3 est la seule
  proposée comme expérience reproductible.
- **Résultats qualité.** Sur LongBench v2 (16 questions), l'original obtient
  3/16, V3 et V4 2/16. Sur les codes de registre, 2/24 contre 1/24 (V3) et 2/24
  (V4). Sur les couleurs, 12/12 contre 5/12 (V3) et 10/12 (V4). Sur les objets,
  5/12 contre 0/12 dans les deux variantes ; même en acceptant le mot attendu
  dans une phrase, 7/12 devient 1/12. Sur les capitales avec distracteurs,
  7/12 contre 6/12 ou 7/12 selon la série. Les 24 registres font 701 à 5 405
  tokens et les 16 questions LongBench 11 067 à 18 228 tokens ; ces petits
  échantillons ne donnent pas une estimation fiable de la qualité générale.
- **Performance mesurée.** Sur 16 documents de la série V3, médiane de
  préremplissage 1,507 s → 0,821 s, premier identifiant lu 1,507 s → 0,821 s
  (rapport médian apparié 1,83×), taille logique des caches 380,7 → 213,5 Mo,
  pic actif MLX 3,084 → 2,639 Go. Le décodage ultérieur n'est pas comparé en
  débit à cause des longueurs variables. La dérive des témoins est de 2,2 à
  3,7 % sur le long et de 4,1 à 11,5 % sur le court. V4 obtient 1,82× sur sa
  propre série. Ces chiffres ne mesurent pas une économie de RAM totale ni une
  accélération applicative.
- **Fidélité locale.** Sur 32 fenêtres de 1 024 tokens, V3 retrouve 710 des
  1 024 premiers choix de la base ; NLL moyen 7,348 → 7,782 et divergence KL
  0,321 nat. Ce n'est pas une équivalence au modèle original.
- **Décision et intégration.** Rejeter le portage à Qwen4 35B : le gain de
  préremplissage ne compense pas les pertes de qualité. Conserver V3 comme
  expérience reproductible avec LFM de base et adaptateur ; l'application
  installée, les poids d'origine et Qwen4 restent intacts.
- **Preuves.** [Rapport LFM](../../measurements/prompt-selection-20261213/lfm-photon/README.md),
  [mesures V3](../../measurements/prompt-selection-20261213/lfm-photon/qa3.json),
  [mesures V4](../../measurements/prompt-selection-20261213/lfm-photon/qa4.json),
  [fidélité](../../measurements/prompt-selection-20261213/lfm-photon/extra.json).

### LFM-HIER-20261213 — variantes N1/N2 hybrides, qualité insuffisante

- **Question et changement.** Convertir LFM2.5 350M en deux modèles autonomes
  modifiant les quatre dernières couches, sans lire l'ancien adaptateur :
  N1 (projections denses de paires, attention à résolution réduite) et N2
  (mémoire hiérarchique avec blocs locaux de 128 tokens). Le moteur Python
  `benchmarks/lfm_hierarchical.py` définit les deux graphes ; le format est
  spécifique à l'expérience et n'est pas chargeable par Desktop ou mlx-lm.
- **Résultats qualité.** Sur 1 024 prédictions, N1 reproduit 333 premiers choix
  de LFM et N2 550. NLL 7,348 (LFM), 7,439 (N1), 8,138 (N2) ; KL par rapport à
  LFM 2,083 (N1) et 0,722 (N2). Couleurs 12/12 → 1/12 (N1) et 9/12 (N2) ;
  objets 5/12 → 0/12 et 0/12 ; capitales sur deux distracteurs 14/24 → 7/24 et
  13/24. Sur les questions longues, N2 obtient 11/16 en recherche directe
  (LFM 7/16), 8/16 en dernière révision (LFM 2/16), 0/16 en lien et paire
  ordonnée, et 3/16 sur l'extrait LongBench v2 (comme LFM, avec 12 erreurs
  communes sur 15 réponses identiques). N2 améliore certaines tâches mais
  reste insuffisant et coûteux ; N1 n'a pas été testé sur cette extension.
- **Décision et intégration.** Conserver les deux variantes comme expériences
  locales et negatives ; ne pas les présenter comme un portage PHOTON complet
  ni comme une fonctionnalité livrée. Aucun RecGen ni décodeur parallèle,
  aucune compatibilité Desktop, aucune publication.
- **Preuves.** [Conversion et limites](../../measurements/prompt-selection-20261213/lfm-photon/native/README.md),
  [configuration N1](../../measurements/prompt-selection-20261213/lfm-photon/native/config.json),
  [configuration N2](../../measurements/prompt-selection-20261213/lfm-photon/native/config2.json),
  [mesures N2](../../measurements/prompt-selection-20261213/lfm-photon/native/qa2.json),
  [extension](../../measurements/prompt-selection-20261213/lfm-photon/native/extended.json).

### Vérification lors de la préparation de la PR

- Worktree isolé depuis `origin/main`
  (`8b56ada7346436c244369a0923487c4f42a9f50f`). Les tests LFM
  `tests/test_lfm_photon.py` et `tests/test_lfm_hierarchical.py` font partie
  des **134 tests Python ciblés réussis** avec le banc Qwen4 ; détail de la
  commande dans la [fiche Qwen4](qwen4-photon-et-selection.md).
- Les vérifications historiques CrossHair/mypy et les journaux de conversion
  sont archivés dans [lfm-photon](../../measurements/prompt-selection-20261213/lfm-photon/README.md) ;
  ils n'ont pas été rejoués sur un modèle MLX physique lors de cette préparation.
