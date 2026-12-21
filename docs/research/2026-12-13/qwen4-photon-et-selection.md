# Qwen4 · sélection de passages, préremplissage mixte et PHOTON — 2026-12-13

[Journal du mois](../2026-12.md) · [Recherches](../README.md) · [Mesures](../../measurements/prompt-selection-20261213/README.md)

Les essais ci-dessous ont été menés sur une copie locale modifiée de la révision
`7e4cbf879baec926b95f556956c433491c157bcd`, non publiée. Ils sont consignés à
partir des rapports et journaux archivés dans
[docs/measurements/prompt-selection-20261213](../../measurements/prompt-selection-20261213/README.md).
Aucune nouvelle inférence, aucun téléchargement de modèle et aucune publication
n'ont été effectués lors de la préparation de cette fiche.

### QWEN4-DOCSEL-20261213 — prometteur sur cas structurés, pas de gain général établi

- **Question et hypothèse.** Réduire le texte envoyé avant la tokenisation Qwen4
  pour accélérer les recherches d'identifiants dans des documents structurés,
  sans modifier les poids EXL3, le cache KV ou les calculs du moteur. La sélection
  extractive reste expérimentale et peut retirer une information ou changer le
  format de réponse.
- **Changement.** Bancs Python `prompt_selection.py`, `context_passages.py`,
  `context_probe.py`, `eval_prompt_selection.py`, `context_long.py`,
  `context_quality.py`, `context_matrix.py`, `context_register.py`. Le client
  optionnel `ask --structured` active le sélecteur structuré ; il n'est pas le
  comportement par défaut de l'application. Sans `--full` ni `--structured`, le
  banc utilise le sélecteur lexical.
- **Conditions.** Mac M5 24 Gio, Trellis 2.0.65, Qwen4-35B-A3B EXL3 v2 12 Go
  (`Mia-AiLab`), génération gloutonne, température 0, top-k 1, pénalité 1,
  sans réflexion, sans MTP et sans réutilisation de préfixe. Scores stricts
  après retrait des espaces extérieurs ; pas de juge LLM.
- **Résultats de développement.** Sur 14 cas ciblés, le sélecteur final obtient
  14/14 contre 12/14 pour l'ancien filtre et 13/14 pour le texte complet ; sur
  huit cas difficiles ajoutés avant correction, 8/8 contre 2/8 et 7/8. Ces
  petits jeux ont servi au réglage. Sur 50 registres synthétiques de 900 lignes,
  la sélection réussit 50/50 et les dix paires intégrales comparées donnent
  l'égalité de réponse avec un premier texte moyen de 29,664 s contre 0,454 s
  (rapport des sommes 65,33×). Ce chiffre ne généralise ni la qualité ni le
  temps à d'autres documents.
- **Qualité sur documents longs et questions publiques.** Sur 100 questions de
  136k à 181k tokens, la variante ajustée obtient 98/100 sur le jeu de réglage,
  mais 27/30 seulement sur une série supplémentaire (90 %). Sur LongBench v2
  au-delà de 131k tokens, le sélecteur structuré corrigé obtient 316/320 sur
  des recherches contrôlées et 86/204 sur les questions publiques servies
  (42,2 %, contre 32,8 % sans document) ; la couverture reste partielle et les
  réponses ne démontrent pas une fidélité sans perte. Dans la comparaison
  intégrale contre sélection sur 22 QCM publics jusqu'à 16k tokens, le texte
  intégral obtient 11/22 et la sélection 4/22. La qualification ultérieure
  conserve 15 des 19 succès de l'intégral sur 39 questions (78,9 %) et perd
  quatre réponses. Les extraits plus nombreux peuvent aussi augmenter le temps
  au premier texte (médiane 1,39 → 2,14 s sur 21 questions communes).
- **Décision et limites.** Conserver le banc et les résultats négatifs, garder
  le mode expérimental et non activé par défaut. Pour les questions de
  compréhension de documents qui tiennent dans le contexte, privilégier le texte
  intégral. Aucun gain général de latence, de qualité, de débit ni de RAM n'est
  établi. L'expérience ne mesure ni RULER, ni LongBench complet, ni une
  conversation longue.
- **Intégration.** Prototype Python local uniquement ; moteur, poids et
  application installée inchangés.
- **Preuves.** [Étude initiale](../../measurements/prompt-selection-20261213/README.md),
  [révision PHOTON et filtre](../../measurements/prompt-selection-20261213/revision/README.md),
  [cible 98 %](../../measurements/prompt-selection-20261213/target98/README.md),
  [contexte long](../../measurements/prompt-selection-20261213/long-quality/README.md),
  [comparaison intégrale](../../measurements/prompt-selection-20261213/long-quality/full-comparison/README.md),
  [sélecteurs AA/AB](../../measurements/prompt-selection-20261213/long-quality/quality-ab/README.md),
  [corrections Y](../../measurements/prompt-selection-20261213/long-quality/quality-y/README.md).

### QWEN4-HFP5-20261213 — import vérifié, fidélité de bout en bout non démontrée

- **Objet.** Convertir uniquement l'adaptateur HFP5 tiers `nefon-v3` pour Qwen4
  vers SafeTensors à l'aide de `benchmarks/import_photon_hfp.py`, sans modifier
  le checkpoint EXL3 ni installer l'adaptateur dans le moteur.
- **Contrôles.** Les 207 tenseurs et l'empreinte du fichier source ont été
  vérifiés ; des sondes MLX sur huit positions puis 16 nouveaux blocs ont mesuré
  le regroupement et la correction des clés/valeurs. Les erreurs relatives L2
  restent importantes (0,52 à 0,62 après correction sur les sorties testées) et
  la calibration réduit certaines erreurs brutes sans sélectionner une variante
  pour la génération. Aucun logit final, aucun cache complet et aucune continuité
  de génération ne sont validés.
- **Décision.** Conserver l'importeur et ses tests comme outil d'étude ;
  ne pas présenter l'adaptateur comme un modèle autonome ou une fonctionnalité
  livrée. Le moteur installé ne charge pas les paramètres convertis.
- **Preuves.** [Import et sondes](../../measurements/prompt-selection-20261213/long-quality/quality-ab/adapter.md).

### QWEN4-MIXED-20261213 — préremplissage mixte exploratoire, non raccordé

- **Question et changement.** Tester un préremplissage Qwen4 à résolution mixte
  (AC2/AC4/AC5) en omettant ou regroupant des tuiles de 64 tokens après les
  premières couches, puis comparer au texte complet sur un extrait LongBench v2
  de 39 questions et des contrôles synthétiques. Les sources expérimentales sont
  `native/src/qwen4_photon.rs` et `native/src/qwen4_moe/photon.rs`.
- **Résultats archivés (développement).** Sur l'extrait de 39 questions, le
  complet obtient 19/39. AC2 Ultra obtient 21/39 en conservant 19/19 succès du
  témoin (médiane 23,74 s contre 26,61 s) ; AC2 Balanced 17/19 conservés ;
  AC2 Fast 15/19 ; AC4 Balanced 15/19 ; AC4 Fast 13/19 malgré 20/39 justes.
  Les gains de réponses masquent donc des pertes. AC5 Balanced n'a pas été
  mesuré en qualité ni en vitesse. Les temps varient entre sessions et aucune
  équivalence numérique complète ni aucun gain sans perte ne sont établis.
- **Limites de source.** Les binaires historiques provenaient d'un arbre local
  modifié dont les sources complètes n'ont pas toutes été retrouvées. Dans
  l'archive, `native/src/qwen4_moe/photon.rs` correspond aux manifestes AC4 et
  Balanced (`06402d3d…`), alors que `native/src/qwen4_photon.rs` correspond au
  manifeste Balanced (`7129b6e9…`) et non au planificateur AC4 mesuré
  (`c7a15c62…`). Les deux fichiers ne sont déclarés ni dans `lib.rs` ni dans
  `qwen4_moe.rs` : ils ne sont pas compilés par le moteur et ne constituent pas
  une option de CLI.
- **Décision et intégration.** Conserver les sources et mesures comme archive
  expérimentale non raccordée ; ne pas les présenter comme une fonctionnalité
  livrée ni comme une optimisation validée. Application installée inchangée.
- **Preuves.** [Mesures AC et manifestes](../../measurements/prompt-selection-20261213/long-quality/modes-ac/README.md),
  [rapport AC2](../../measurements/prompt-selection-20261213/long-quality/modes-ac/pilot.json),
  [extension AC4](../../measurements/prompt-selection-20261213/long-quality/modes-ac/extension.json),
  [résumé accéléré](../../measurements/prompt-selection-20261213/long-quality/modes-ac/accelerated/summary.json).

### QWEN4-PHOTON-MLX-20261213 — démonstrateur de copie, pas une conversion Qwen4

- **Objet.** Prototype MLX `benchmarks/photon_mlx.py` inspiré des équations 3 à
  13 du papier PHOTON, entraîné sur une tâche synthétique de copie de clés de
  16 symboles (vocabulaire de 4 symboles), avec 448 132 paramètres et sans
  tokenizer ni distillation de Qwen4. Aucun état du modèle ne passe dans Qwen4.
- **Résultats.** L1 ne parvient à copier aucun bloc. L2, avec embeddings gelés,
  obtient 128/128 puis 0/0 blocs en mise à jour récursive sur la validation.
  L3, supervisé sur trois blocs, réussit 128/128/128 blocs en réencodage et
  conserve 125 puis 64 puis 11 blocs sur 128 en RecGen au-delà des trois blocs
  supervisés. Sur des clés inédites, la fidélité baisse après les blocs
  supervisés. Aucun gain de débit ou de RAM n'est mesuré et aucune compatibilité
  avec les poids Qwen4 n'est établie.
- **Décision et intégration.** Conserver comme démonstrateur pédagogique et
  banc reproductible ; ne pas l'annoncer comme un PHOTON Qwen4 ni comme une
  optimisation livrée. Aucun raccordement au moteur ou à l'application.
- **Preuves.** [Qualité et dérive du prototype](../../measurements/prompt-selection-20261213/revision/README.md),
  [poids et résultats L3](../../measurements/prompt-selection-20261213/revision/photon-l3/result.json),
  [rejeu CPU 128k](../../measurements/prompt-selection-20261213/target98/refresh.json).

### Vérification lors de la préparation de la PR

- Révision de travail isolée depuis `origin/main`
  (`8b56ada7346436c244369a0923487c4f42a9f50f`), sans reprendre les changements
  locaux hors périmètre.
- `PYTHONPATH="$PWD/src:$PWD" python -m pytest -q tests/test_context_long.py
  tests/test_context_matrix.py tests/test_import_photon_hfp.py
  tests/test_lfm_hierarchical.py tests/test_lfm_photon.py
  tests/test_photon_mlx.py tests/test_prompt_selection.py` : **134 tests
  réussis** dans le worktree isolé (22 décembre 2026).
- Contrôles historiques archivés : CrossHair, mypy, Ruff et logs GPU des
  campagnes sont présents dans les sous-dossiers de mesures ; ils n'ont pas été
  rejoués sur le GPU physique lors de cette préparation. Les modèles, binaires
  historiques et checkpoints ne sont pas fournis par le dépôt.
