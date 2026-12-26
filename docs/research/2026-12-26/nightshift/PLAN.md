# Trellis Blood sur Apple M5, campagne du 26 décembre 2026

Début à 02 h 17 CET, Europe/Paris. Premier bilan prévu vers 10 h, avec prolongation si une piste mesurable ou une validation le mérite. Réserver les 45 dernières minutes à la consolidation. La référence immuable est `41377d7f3ff416d80a9a3a7a5ac5255a00acba98`, au bout de 59 commits de parité. La [CI de référence](https://github.com/0xZKnw/trellis-blood/actions/runs/51876051634) a réussi. Le [bilan initial](../../../PARITY_STATUS.md) décrit les limites numériques. Aucun ticket ouvert ou fermé trouvé sur le dépôt au démarrage.

## Environnement et limites

- Apple M5, 10 cœurs CPU dont 4 performance, 24 Gio unifiés, macOS 27.2 (26B123), SDK 27.2 des Command Line Tools, Clang 21.0.0, Blood 0.0.22 (`609f4152`). Secteur, économie d’énergie désactivée. Au départ 160 Gio libres, 2 535 Mio de swap utilisés, pression normale. `pmset -g therm` ne signale aucun avertissement et ne mesure pas de température.
- Build release, [révisions des bibliothèques](../../../../tools/build/blood-deps.lock) vérifiées. Moteur signé ad hoc de référence SHA-256 `293e851443c5b83d0a29a3b5726ea26b39d75274dfe59d7991e71ecb4a95973c`. Référence Rust installée `mlxl3` 3.0.6, Trellis Desktop 3.0.9. Forcer `MLXL3_LFM3_BACKEND=rust` pour éviter toute délégation au moteur Blood. Les divergences de génération ou de cache entre produits sont à signaler séparément des mesures appariées entre versions Blood.
- Un seul travail GPU sous verrou. Profils et registres temporaires, réseau de test sur la boucle locale uniquement. Ne jamais dépasser le budget en répliquant tous les experts d’un MoE. Arrêter un essai à pression critique ou si le swap progresse de 3 Gio, retrouver une pression normale avant le suivant. Pas de purge, de téléchargement de poids ni de changement système. Les sondes physiques et RSS ne s’additionnent pas avec les allocations Metal sur mémoire unifiée.
- Mesurer démarrage, prefill sur jetons effectivement calculés, premier texte, décodage utile et temps mur séparément. Distinguer processus neuf, requête chaude sans cache et continuation du même propriétaire. Le cache disque du système reste intact. Inclure les débits uniquement sur des paires comparables. Échauffement hors série, ordre AB puis BA, trois paires exploratoires, au moins cinq pour la confirmation des gains importants. Conserver les valeurs individuelles et les revers. Les latences p95 sur petits échantillons restent descriptives.

## Modèles locaux repérés

| Famille | Chemins à qualifier |
|---|---|
| LFM3 1.7B EXL3 v2 5 et 8 bpw | AR, DFlash2 BF16, tirages et décodage glouton, contexte long, cache |
| Qwen4 35B-A3B v3 et Cyber-Frost v2 12GB | AR, MTP de profondeur 1–3, cache, image, outils |
| NemoChonk Nano 95B A7B turboderp et WynnD QAD 2,12 bpw | AR, chemin SSD, DSA et MTP glouton expérimental de profondeur 1–2 |
| Muse-Glimmer 1.5 30B 3 bpw | Fenêtre glissante, couches globales, outils, conversation et cache |
| LFM2.5 Embedding 350M | Lots et recherche, similarité des vecteurs |
| Unlimited-SVG 8 bpw et Qwen-Image 2.1 Turbo 4 bits | Pipeline local, rendu reproductible, temps et annulation |

## Ordre de travail

1. **P0** — Compilation propre, tests, inventaire de l’existant dans le journal d’optimisation et les sources Rust, comparaison de référence, profil des coûts par famille. Écarter les pistes déjà réfutées sans fait nouveau, dont le mapping de tous les experts, le noyau Nano divergent et les tuiles non concluantes.
2. **P0** — Isoler puis mesurer les principales attentes CPU/GPU, les projections répétées et les transferts. Vérifier les jetons, les logits aux entrées communes et le retour arrière avant de chronométrer. Conserver uniquement les améliorations reproductibles.
3. **P0/P1** — Comparer spéculation et AR, auditer le tirage, l’appartenance des préfixes et les budgets KV. Augmenter progressivement le contexte selon la mémoire et vérifier la récupération d’informations.
4. **P0/P1** — Reproduire les pannes de saisie, d’arrêt et de reprise à travers le bureau, le serveur, la CLI et les outils. Éprouver les clients concurrents, les entrées invalides et les annulations. Vérifier les correctifs sur des fichiers et processus de test.
5. **P1/P2** — Qualifier les autres familles et leurs chemins réels, lancer un essai d’endurance borné, reconstruire le paquet final, contrôler les CI et publier le bilan reproductible dans ce dossier.

Les [expériences](EXPERIMENTS.md) évoluent au fil des profils. Les journaux détaillés et les binaires locaux restent sous `.bench/nightshift-20261226/`. Seules les mesures filtrées sur entrées synthétiques sont versionnées.

Le [volet Muse](../muse-blood.md) ajouté à la demande du 26 décembre utilise un seul assistant EXL3 de 1,39 Go dans un dossier de test séparé. Les autres poids restent ceux de la campagne initiale.
