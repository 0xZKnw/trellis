# Conversion autonome de LFM2.5 350M sur M5

Le convertisseur produit deux modèles chargeables séparément. Chaque dossier contient un fichier complet de poids, une configuration, le tokenizer et le gabarit de dialogue. Le fichier report.json documente l'apprentissage et n'est pas nécessaire pour générer. Le [moteur Python](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/benchmarks/lfm_hierarchical.py) définit les deux graphes. Il faut ce moteur et les dépendances MLX du dépôt. Le format est spécifique à cette expérience. Il ne fonctionne pas directement dans Desktop ou dans le chargeur générique de mlx-lm.

La base est [LiquidAI/LFM2.5-350M-MLX-4bit](https://huggingface.co/LiquidAI/LFM2.5-350M-MLX-4bit/tree/f6cb4e006bb7a2d8a6afa14ec0a53e0586f65a5b). Elle combine des convolutions et de l'attention. Les deux sorties reprennent les douze premières couches et modifient les quatre dernières. Les matrices linéaires reprises restent quantifiées en 4 bits par groupes de 64. Les nouvelles projections sont en FP32. Les deux variantes modifient aussi quatre poids de normalisation et deux noyaux de convolution préexistants. Aucun fichier de l'ancien adaptateur n'est lu par la conversion ou par le moteur.

**N1** est la variante la plus proche de la hiérarchie du [papier PHOTON](https://arxiv.org/html/2512.20687v2). Une projection dense de deux états concaténés crée un parent. Les couches 12 et 13 lisent ces paires. Une seconde projection alimente l'attention de la couche 14 à raison d'une position pour quatre tokens. Deux projections par phase reconstruisent les variations de contexte, ajoutées aux états locaux. Le premier enfant n'a accès qu'au parent précédent. Le réseau conserve un enfant en attente par niveau et poursuit la génération sur ces mêmes horloges. Le réseau feed-forward de 14 et la couche 15 tournent à résolution complète. [Configuration](config.json) et [rapport](report.json).

**N2** garde les calculs locaux détaillés et apprend une mémoire hiérarchique. Les deux dernières attentions lisent le bloc causal courant de 128 tokens et le préfixe compact. À chaque frontière, le modèle encode les états normalisés par paires au niveau 12, puis par paires de paires au niveau 14. Les clés des résumés portent la position originale de fin de groupe. Les quatre premières attentions conservent le contexte entier. N2 améliore plusieurs tâches par rapport à N1, mais sa boucle par blocs coûte du temps. [Configuration](config2.json) et [rapport](report2.json).

Il s'agit de deux architectures hybrides inspirées de PHOTON. Elles génèrent toujours les tokens successivement, sans RecGen, sans le décodeur parallèle complet du papier et sans garantie de fidélité. Le LFM en EXL3 et les grands modèles sont hors périmètre.

## Utilisation

Depuis la racine du dépôt avec l'environnement virtuel activé. Les deux modèles déjà produits sont locaux dans build/, hors Git. Tester le second sans charger la base avec la commande suivante.

```sh
WORK="$(mktemp -d)"
printf '%s\n' 'What is the capital of France? One word.' > "$WORK/question.txt"
N1=build/LFM2.5-350M-Hierarchical-MLX
N2=build/LFM2.5-350M-Hierarchical-Local-MLX
HF_HUB_OFFLINE=1 python -m benchmarks.lfm_hierarchical ask "$N2" "$WORK/question.txt" --limit 32
```

Pour recréer les sorties, utiliser les [instructions du corpus](../README.md#reproduction-depuis-la-racine-du-dépôt) jusqu'à la création de sample1.txt à sample6.txt, sans lancer l'ancien calibrage. MODEL désigne le répertoire du checkpoint LiquidAI. Les quatre premiers textes servent à la distillation et les deux derniers à la validation. Le code retient leurs 100 000 premiers caractères. Chaque sortie requiert un répertoire neuf.

```sh
python -m benchmarks.lfm_hierarchical convert "$MODEL" "$WORK/N1" "$WORK"/sample[1-6].txt
python -m benchmarks.lfm_hierarchical convert --local "$MODEL" "$WORK/N2" "$WORK"/sample[1-6].txt
```

Les deux conversions utilisent 256 fenêtres de 512 tokens, potentiellement chevauchantes, graine 731. Adam à 0,000003 minimise la distance entre états normalisés et la divergence KL sur 16 distributions par fenêtre. Meilleure étape sur huit fenêtres de validation parmi les points espacés de 64 mises à jour. [Échec du premier taux](train-failed.json) et [erreur de promotion de type au rejeu](train-c.json) conservés. [N1](train-d.log) a pris 24,74 s et [N2](train2.log) 30,98 s sur les premières conversions complètes, hors téléchargement. Pics d'empreinte processus de 1,74 Go environ chacun. L'alimentation et la charge graphique ont changé entre les essais. Poids seuls de 221,8 Mo à l'origine, 255,4 Mo pour N1 et 247,0 Mo pour N2.

## Qualité mesurée

| Test | LFM | N1 | N2 |
|---|---:|---:|---:|
| Même premier choix que LFM sur 1 024 prédictions | référence | 333 | 550 |
| NLL en nats, plus bas est préférable | 7,348 | 7,439 | 8,138 |
| Divergence KL par rapport à LFM | 0 | 2,083 | 0,722 |
| Couleurs | 12/12 | 1/12 | 9/12 |
| Objets | 5/12 | 0/12 | 0/12 |
| Capitales sur les deux types de distracteurs | 14/24 | 7/24 | 13/24 |

[Mesures N1](qa.json), [N2](qa2.json) et [script](quality.py.txt). Les 32 fenêtres de 1 024 tokens sont les mêmes que dans extra.json de la précédente expérience, sur une portion non utilisée pour l'apprentissage. Elles ne constituent plus un jeu aveugle. Les tâches de génération utilisent la correspondance exacte après retrait des espaces périphériques, en génération gloutonne jusqu'à EOS ou 12 tokens. Le score de fidélité des prédictions ne mesure pas directement le taux de bonnes réponses.

| Questions longues, 16 par type | LFM | N2 | Succès de LFM conservés |
|---|---:|---:|---:|
| Recherche directe | 7 | 11 | 7/7 |
| Lien entre deux faits | 0 | 0 | aucun succès de référence |
| Dernière révision | 2 | 8 | 2/2 |
| Paire ordonnée | 0 | 0 | aucun succès de référence |
| Extrait de LongBench v2 | 3 | 3 | 3/3 |

[Résultats détaillés](extended.json) et [script](extended.py.txt). Les quatre premières catégories reprennent une idée des captures d'AJ, avec des données et consignes propres à cette expérience. Les premiers cas de 115 à 125 tokens restaient dans le bloc local. Les résultats du tableau utilisent 160 distracteurs supplémentaires pour atteindre 1 875 à 1 885 tokens. Les mêmes 16 documents servent pour les quatre catégories. Aucune équivalence avec les 256 cas de la capture. Les 16 questions LongBench font 11 067 à 18 228 tokens et utilisent les mêmes prompts que qa3.json. Les modèles produisent 15 réponses identiques dont 12 erreurs communes. N1 n'a pas été testé sur cette extension.
