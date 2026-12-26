# LFM2.5 350M sur Mac M5, 13 décembre 2026

**Décision.** Le prototype accélère le premier token, mais oublie des informations que le modèle original sait retrouver. Il ne justifie pas un portage à Qwen4 35B. Seule la variante V3 est proposée comme expérience reproductible. Les poids d'origine, Qwen4 et l'application installée sont intacts.

## Ce qui a été construit

Le [programme local](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/benchmarks/lfm_photon.py) charge directement le [modèle génératif de LiquidAI](https://huggingface.co/LiquidAI/LFM2.5-350M-MLX-4bit/tree/f6cb4e006bb7a2d8a6afa14ec0a53e0586f65a5b) quantifié en MLX 4 bits par groupes de 64. La recherche HF n'a pas trouvé de variante EXL3 adaptée. Le modèle reste gelé. Un [fichier SafeTensors](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/docs/measurements/prompt-selection-20261213/lfm-photon/attempt3/hierarchy.safetensors) et son [manifeste](attempt3/result.json) ajoutent six tenseurs FP32 entraînés, soit 10 240 paramètres et 41 427 octets. Les deux fichiers et le modèle original sont nécessaires.

Le [papier PHOTON](https://arxiv.org/html/2512.20687v2) motive l'aller-retour entre représentations détaillées et compactes. [Fujitsu décrit aussi des conversions](https://global.fujitsu/en-global/pr/news/2026/12/04-02). Je n'ai trouvé aucune procédure publique compatible avec ce LFM quantifié. Cette adaptation expérimentale concerne uniquement la lecture du prompt. Elle utilise des projections diagonales apprises par canal dans les couches du modèle, sans sélection de texte en V3. Elle conserve le décodage autorégressif de LFM. Elle ne reproduit ni RecGen ni la génération parallèle par blocs de PHOTON.

- Les couches 0 à 2 lisent tout, les couches 3 à 5 reçoivent une ligne pour deux dans la partie centrale, les couches 6 à 12 une pour quatre. La couche 13 repasse à une pour deux, les couches 14 et 15 reçoivent toutes les lignes. La reconstruction combine la représentation locale et la variation du parent disponible causalement.
- Pour 1 024 tokens ou plus, les 32 premières positions et les 512 à 515 dernières gardent leur résolution. Pour 256 à 512 tokens, la fin en garde 64 à 67. Entre les deux, sa taille augmente progressivement. Sous 256, aucune compression. Limite de forme de 128 000 tokens, aucune validation à cette taille.
- V1 comprimait avant la première attention. [Premier essai interrompu](attempt1/result.json) sur une différence de projection de sortie. Le [diagnostic](diag.txt) a montré que la projection d'une seule position et celle du lot entier ont des arrondis différents. Les mesures comparent désormais deux projections de même forme. [V1 recalculée](attempt2/result.json) puis [V2](version2.py.txt) qui conserve la première attention et apprend sur davantage de fenêtres. V3 utilise les poids de V2 et allonge la fin détaillée à l'inférence. [V4](v4.py.txt) protège en plus jusqu'à 128 tokens autour d'une correspondance avec la question. Son plan dépend de la question complète, uniquement en génération.

## Résultats

Mac M5 24 Go sur secteur, MLX 0.32.2 et mlx-lm 0.32.0, Python 3.12. Révision locale modifiée basée sur 7e4cbf879baec926b95f556956c433491c157bcd. Les [sources figées de V3](version3.py.txt) ont servi aux mesures. La CLI ajoute des contrôles de types et normalise le chemin du modèle. [Rejeu sur 3 229 tokens](recheck.log) avec 65 536 logits identiques. Les chronos V3 et V4 utilisent un plafond de 384 Mio pour le recyclage des allocations MLX des deux bras. Cette limite ne plafonne pas le cache du modèle.

[Calibration](train3.log) en 55,30 s d'apprentissage et 58,38 s pour le processus local hors téléchargement. Pic actif MLX de 1,159 Go et empreinte maximale du processus de 1,570 Go. Adam à 0,005 sur 384 fenêtres de 512 tokens, graine 731, fenêtres potentiellement chevauchantes. Perte interne sur huit fenêtres de validation de 4,309 à 3,433. Ce nombre mesure l'écart des états normalisés et des distributions de sortie, sans évaluer les réponses.

| Test de lecture | Original | V3 | V4 |
|---|---:|---:|---:|
| LongBench v2, 16 questions | 3/16 | 2/16 | 2/16 |
| Codes de registre | 2/24 | 1/24 | 2/24 |
| Couleurs | 12/12 | 5/12 | 10/12 |
| Objets, nouvelle série | 5/12 | 0/12 | 0/12 |
| Capitales avec distracteurs de la série couleurs | 7/12 | 6/12 | 6/12 |
| Capitales avec distracteurs de la série objets | 7/12 | 6/12 | 7/12 |

Comparaison stricte de la réponse décodée et nettoyée aux extrémités, maximum de 12 tokens, arrêt à EOS, greedy. [Couleurs V3](simple.json), [V4](simple4.json), [objets V3](objects3.json), [V4](objects4.json). Même en acceptant le mot attendu dans une phrase, les objets passent de 7/12 à 1/12 dans les deux variantes. [Comptage secondaire](words.txt). La bonne phrase a gardé sa résolution originale sur 9/12 recherches d'objets en V4, sans garantir le rappel. [Audit](audit4.txt).

LongBench v2 est un extrait de développement de 16 questions à quatre choix avec document complet, 11 067 à 18 228 tokens LFM. Les réponses de V3 sont toutes A. Les 14 réponses identiques avec l'original incluent 12 erreurs communes. Ce résultat n'est pas une estimation fiable de la qualité générale. Les 24 registres séparés font 701 à 5 405 tokens.

| Médianes des 16 documents, série V3 | Original | V3 |
|---|---:|---:|
| Préremplissage synchronisé | 1,507 s | 0,821 s |
| Premier identifiant lu | 1,507 s | 0,821 s |
| Décodage ultérieur, longueur variable | 8,35 ms | 4,86 ms |
| Temps total du passage modèle | 1,517 s | 0,829 s |
| Taille logique des caches | 380,7 Mo | 213,5 Mo |
| Pic actif MLX | 3,084 Go | 2,639 Go |

[Mesures V3](qa3.json) et [calcul](stats3.txt). Le ratio médian apparié du premier token est de 1,83. Chronométrage depuis les identifiants déjà encodés, modèle chargé, jusqu'à la lecture du premier argmax, sans chargement, tokenisation ni rendu. Les longueurs des réponses varient et ne permettent pas de conclure sur le débit de décodage. Une chauffe, ordre alterné, une répétition du premier témoin court et long en inversant l'ordre. Dérive de 2,2 à 3,7 % sur le témoin long et de 4,1 à 11,5 % sur le court. [Empreinte maximale](qa3.log) du processus commun aux deux bras de 4,957 Go. La différence de taille des caches ne mesure pas une économie totale de RAM. [V4](stats4.txt) obtient 1,82 en médiane appariée sur sa propre série. Les [temps V1](stats1.txt) souffrent d'une dérive extrême et sont écartés.

[Sur 32 autres fenêtres](extra.json) de 1 024 tokens avec BOS et 32 prédictions finales chacune, V3 retrouve 710 des 1 024 premiers choix de la base. NLL moyenne de 7,348 à 7,782 et divergence KL de 0,321 nat. C'est une mesure de fidélité locale sur une autre tranche du cinquième texte, distincte du [réglage de la fin](ends.json). Les prédictions voisines sont corrélées. Aucun score de 98 % n'est établi.

## Reproduction depuis la racine du dépôt

Avec l'environnement MLX activé et la CLI hf disponible, réutiliser le téléchargement mis en cache et tester l'adaptateur fourni.

```sh
REV=f6cb4e006bb7a2d8a6afa14ec0a53e0586f65a5b
MODEL="$(hf download LiquidAI/LFM2.5-350M-MLX-4bit config.json generation_config.json model.safetensors model.safetensors.index.json chat_template.jinja tokenizer.json tokenizer_config.json --revision "$REV" --quiet)"
LAB=docs/measurements/prompt-selection-20261213/lfm-photon
WORK="$(mktemp -d)"
printf '%s\n' 'What is the capital of France? One word.' > "$WORK/short"
python -m benchmarks.lfm_photon "$MODEL" "$LAB/attempt3" --ask "$WORK/short"
```

La commande courte vérifie le repli. Utiliser un fichier de plus de 256 tokens avec la même option pour activer la hiérarchie. La CLI génère au plus 32 tokens. Pour recalibrer, utiliser un nouveau dossier et six textes distincts contenant au moins 512 tokens chacun. Les quatre premiers servent à l'apprentissage et les deux derniers à la validation. Le chargeur retient les 100 000 premiers caractères par fichier. Les six sources de cette expérience sont référencées dans [corpus.txt](corpus.txt), sans redistribution du dataset.

```sh
LONG="$LAB/../long-quality"
AC="$LONG/modes-ac"
DATA="$(hf download zai-org/LongBench-v2 data.json --repo-type dataset --revision 2b48e494f2c7a2f0af81aae178e05c7e1dde0fe9 --quiet)"
export PYTHONPATH="$WORK:$PWD"
cp "$LONG/blind/census.py.txt" "$WORK/census.py"
python "$LAB/corpus.py.txt" "$WORK" "$DATA" "$LONG/blind/census.json"
python -m benchmarks.lfm_photon "$MODEL" "$WORK/new" --calibrate "$WORK"/sample[1-6].txt
cp "$LAB/version1.py.txt" "$WORK/v1.py"
cp "$LAB/language.py.txt" "$WORK/language.py"
python "$LAB/extra.py.txt" "$MODEL" "$LAB" "$WORK" "$WORK/extra.json"
```

Pour rejouer les paires V3 avec les poids fournis, définir QWEN_DIR comme le répertoire local du tokenizer de référence utilisé pour le recensement. Il sert à vérifier l'identité de la sélection, aucun poids Qwen4 n'est chargé. Les scripts refusent de remplacer leurs sorties.

```sh
cp "$AC/modes2.py.txt" "$WORK/modes.py"
cp "$AC/extend.py.txt" "$WORK/extend.py"
cp "$LAB/eval3.py.txt" "$WORK/eval_lfm.py"
python "$LAB/simple.py.txt" "$MODEL" "$LAB/attempt3" "$WORK/simple.json"
python "$LAB/objects3.py.txt" "$MODEL" "$LAB/attempt3" "$WORK/objects3.json"
python "$WORK/eval_lfm.py" "$MODEL" "$LAB/attempt3" "$WORK/qa3.json" "$DATA" "$LONG" --qwen "$QWEN_DIR"
python "$LAB/stats.py.txt" "$WORK/qa3.json"
```

Les contrôles de [continuation V3](continuation.txt) et de [rejeu V4 à découpage fixé](check4.log) portent sur un cas chacun. Les huit rechargements de l'adaptateur ont rendu des logits identiques avant et après sauvegarde. Ces contrôles ne prouvent ni l'équivalence au modèle original ni la fidélité sur d'autres tailles. Détails et décisions dans [la fiche de recherche LFM](../../../research/2026-12-13/lfm2-5-photon-hierarchique.md).

## Vérification locale

- `python -m pytest -q tests/test_lfm_photon.py` a exécuté six tests, y compris toutes les longueurs de 256 à 128 000, une perturbation des positions futures pour deux niveaux, les frontières et le refus de fichiers non valides. Une conversion échouée reste marquée en échec et son répertoire est protégé contre l'écrasement.
- `uvx --python 3.12 --from crosshair-tool==0.0.101 crosshair check benchmarks.lfm_photon.middle --report_all --per_condition_timeout=10` vérifie les cinq propriétés arithmétiques de la taille centrale pour les entrées entières symboliques. [Journal complet](crosshair.log) avec les trois propriétés de bornage de V4 et onze des scripts de mesure Qwen4. Cette vérification exclut les tenseurs, le GPU et la génération.
- `uvx --python 3.12 mypy --python-executable .venv/bin/python --follow-imports=silent --explicit-package-bases --check-untyped-defs benchmarks/lfm_photon.py tests/test_lfm_photon.py` a réussi après [correction des types](mypy.log). Exécuter avec un environnement où MLX est installé.
- [Comparaison des versions](recheck.py.txt) avec le fichier version3.py.txt copié sous v3.py dans WORK, le script eval_lfm.py ci-dessus et le prompt de 3 229 tokens issu de `list(simple.task_list())[13][1]` dans [simple.py.txt](simple.py.txt). [Résultat](recheck.log).
