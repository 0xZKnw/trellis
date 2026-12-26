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
