# Journal expérimental du 26 décembre 2026

Chaque chapitre indique le point de départ, le critère mesuré et la décision. Les révisions indiquées sont celles qui ont fourni les exécutables. Pour un candidat testé avant son commit, son empreinte et la révision retenue permettent de le retrouver. Sauf mention contraire, les essais utilisent [l’environnement de référence](PLAN.md).

File initiale par priorité

1. Mesurer les temps côté processus, client et GPU, séparer génération ordinaire, spéculation, modèle chaud et cache.
2. Examiner les principaux coûts des projections, de la tête de sortie, du préremplissage et des experts qui apparaissent dans ces profils.
3. Vérifier la réutilisation et l’exactitude après rejet, puis la résistance de l’API et du bureau aux entrées incomplètes, à la concurrence et aux interruptions.

### N00 — Reconstituer la référence sur un répertoire neuf

**Référence retenue** · `41377d7` · 02 h 17–02 h 23 CET. Le dernier build de parité était-il reproductible avec les révisions épinglées et les poids présents ? Archive Git propre, dépendances vérifiées, `make -C desktop bundle` en 16,00 s puis contrôle de la signature ad hoc et des trois exécutables. Sans cache de verdict, Blood a compté 245 tests moteur release, 410 tests bureau avec gardes mémoire et 77 tests serveur en mode figé. Au moins 14 de ces 732 fonctions ont une sortie anticipée conditionnée par des variables de test matériel absentes (10 moteur et 4 bureau). Ce total ne représente donc pas 732 validations de matériel. Les 48 tests Python des outils et les 6 tests de packaging passent, ainsi que les contrats interprocessus du registre, de la fermeture du serveur et de la conversion sur fixture BF16.

Le [rejeu sur GPU](reference-acceleration.jsonl) de `tools/check_acceleration.py` a comparé 64 réponses, soit 14 témoins et 50 décodages accélérés, contexte 2 048, graine 42. Même texte dans 30/30 comparaisons LFM3 (5 et 8 bpw), 12/12 Qwen4 et Cyber-Frost, 8/8 Nano. Ces essais vérifient le texte, pas toutes les trajectoires numériques. Les quatre séries de cache ont donné 0, 13, 0, 0, 0 jetons. Pression maximale de niveau 2, swap observé de 2 423 à 3 069 Mio. Aucune durée retenue pour le débit.

**Correction de procédure.** Lancer une vérification figée après le seul `pkg fetch` échoue car Blood ne dispose pas encore d’une version acceptée. Sur deux archives neuves, l’échec est reproduit. `make -C desktop check` initialise les deux magasins, après quoi la vérification figée du serveur passe. Le guide de compilation donne désormais cet ordre.

### N01 — Référence du pont texte et détection des écarts longs

**Instrumentation retenue, deux anomalies ouvertes** · moteur `41377d7` · 02 h 24–02 h 34 CET. Le test court prédit-il le comportement d'un tour de 128 jetons ? [66 observations](baseline.jsonl) sur quatre checkpoints, dont 12 échauffements, 12 premiers tours et 42 mesures chaudes sans cache. [Commandes et définitions](REPRODUCE.md). Séries de reconnaissance, deux paires AB/BA sur LFM3 et un passage AB sur chaque MoE. Pics d'empreinte processus, tous modes confondus, 3 033 Mio sur LFM3 5 bpw, 3 557 sur 8 bpw, 11 999 sur Qwen4 et 13 166 sur Nano. Pression au plus 2, plus forte hausse de swap par processus 244 Mio.

- Sur 512 jetons de texte puis 128 générés en glouton, LFM3 5 bpw affiche en médiane 94,18 jetons/s en AR et 116,06 avec DFlash2 de largeur 3. À 8 bpw, 62,78 et 97,07. Les empreintes sont identiques dans chaque paire.
- Sur le code de 516 jetons, les deux paires à 5 bpw divergent. Le contrôle strict rejette la série. Un troisième essai ciblé sur le script final reproduit le même écart. À 8 bpw les cas testés concordent. Les entrées de 4 096 jetons et le comptage à température 0,6 concordent aux deux précisions.
- Sur Qwen4 35B-A3B, MTP1 diverge sur le texte de 523 jetons à froid comme à chaud. Sur Nano turboderp les deux cas concordent. Le MTP est plus lent que le décodage ordinaire sur chacun des cinq cas MoE de cette sonde.

Quatre tests Python dont un processus de test réel sans poids, contrôle des compteurs, de l'ordre et des paires incomplètes. Ruff et mypy passent. CrossHair confirme les bornes et la définition du rang p95 pour n entier positif. Le calcul du rang est aussi vérifié jusqu'à 10 000. Ces propriétés ne couvrent ni les mesures système ni les calculs GPU.

Prochaines vérifications prioritaires — ordre de réduction du vérificateur LFM3, état des couches de Qwen4 après rejet, coût par projection et par synchronisation.
