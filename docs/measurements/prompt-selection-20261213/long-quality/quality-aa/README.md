# LongBench v2 · Couverture des options du QCM

Sur le lot où la précision était tombée à **18,2 %**, elle remonte à **45,5 %**. Sur les 17 nouvelles questions, les trois modes font **47,1 %**. L'amélioration du premier lot ne se confirme donc pas sur le second. Le coût augmente face à l'ancienne sélection.

| Lot | Ancienne sélection | Nouvelle sélection | Qwen4 intégral |
|---|---:|---:|---:|
| Développement, 10 176–15 817 tokens | 4/22 | 10/22 | 11/22 |
| Validation, 16 178–17 828 tokens | 8/17 | 8/17 | 8/17 |
| Ensemble descriptif | 12/39 (30,8 %) | 18/39 (46,2 %) | 19/39 (48,7 %) |
| Plusieurs documents | 2/16 | 6/16 | 6/16 |
| Un document | 9/21 | 11/21 | 12/21 |
| Apprentissage en contexte | 1/2 | 1/2 | 1/2 |

Sur le premier lot, six des sept pertes face à l'intégral sont récupérées, une réponse auparavant juste est perdue et une erreur commune est corrigée. Sur le second lot, trois réponses de l'ancien sélecteur sont corrigées et trois sont perdues. Sur ce lot, le score sur un document baisse de 7/12 à 5/12.

Au total, la nouvelle sélection conserve **15 des 19 succès** de l'intégral (78,9 %), en perd quatre et corrige trois erreurs. L'ancienne en conservait 10. Les trois modes échouent sur les mêmes 15 questions. Le rapport 18/19 entre les scores bruts surestimerait donc la fidélité. Pour une réponse qui exige l'examen de toutes les preuves, privilégier le document entier quand il tient dans le contexte.

## Délais et tailles

| Médiane | Ancienne sélection | Nouvelle sélection | Qwen4 intégral |
|---|---:|---:|---:|
| Premier texte, développement | 1,608 s | 3,472 s | 25,128 s |
| Premier texte, validation | 1,555 s | 3,792 s | 32,705 s |
| Entrée réelle, validation | 813 tokens | 2 403 tokens | 17 215 tokens |
| Préremplissage, validation | 1,552 s | 3,787 s | 32,696 s |
| TTFT moteur, validation | 1,553 s | 3,789 s | 32,705 s |
| Décodage, validation | 0,033 s | 0,033 s | 0,037 s |
| Durée client totale, validation | 1,593 s | 3,824 s | 32,742 s |

Sur la validation, la somme des délais jusqu'au premier texte passe de 566,95 s en intégral à 63,73 s avec la nouvelle sélection, soit un facteur de **8,90×**. Sur le développement, ce rapport est de 7,22×. Les réponses diffèrent selon le mode. Aucune exclusion, réponse invalide, réutilisation de cache ou substitution du document entier. Le plus grand prompt de la nouvelle sélection comporte 3 245 tokens après mise en forme du chat. [Statistiques et transitions](stats.txt).

## Sélection testée

Dans le client Python local `--structured`, [le sélecteur](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/benchmarks/context_passages.py) conserve les quatre meilleurs passages disponibles. Il cherche aussi un passage pour chaque proposition avec des mots qui la distinguent des autres. Il garde jusqu'à 416 caractères supplémentaires de chaque côté des passages, fusionne les chevauchements et les restitue dans l'ordre du texte. Il n'utilise ni la réponse de référence ni les catégories du jeu. Les passages restent des citations de la source.

Cette extension concerne les sources de 12 000 à 100 000 caractères avec 2 à 8 options reconnues. Les autres entrées gardent le comportement précédent, y compris les très grands documents. Les 16 prompts de recherche structurée [Z2](../full-comparison/README.md) ont gardé leur empreinte. Il n'y a pas eu de nouvelle inférence sur ces 16 cas. Le prototype surnommé « Photon » sélectionne du texte en amont de Qwen4. Il ne modifie ni les poids, ni le cache KV, ni l'application installée.

## Protocole

- [LongBench v2, révision figée](https://huggingface.co/datasets/zai-org/LongBench-v2/tree/2b48e494f2c7a2f0af81aae178e05c7e1dde0fe9), toutes les questions jusqu'à 18 000 tokens de source selon le tokenizer du modèle. Chaque mode part du même document complet. Options, consigne, en-tête et paramètres de génération identiques. Une seule lettre de A à D acceptée après retrait des espaces extérieurs. Une sortie non conforme vaut zéro.
- [Développement](dev.json) sur les 22 questions déjà examinées de [Z1](../full-comparison/public.json), d'au plus 16 000 tokens. Une nouvelle inférence par question, avec reprise des témoins antérieurs par empreinte exacte. Comparaisons de temps entre sessions.
- [Validation](unseen.json) sur les 17 questions suivantes par longueur, sans ajustement après le [gel du sélecteur](final.sha256). Les trois modes sont mesurés dans la même session, en décalant l'ordre d'un cran à chaque question. Pour l'ancien mode, `full=true` dans les statistiques signifie que le client reçoit directement les extraits calculés par la version précédente. Le pilote ajoute le coût de cette sélection au temps client. Le nombre de tokens et l'empreinte du prompt permettent de distinguer ce mode de celui qui reçoit la source entière.
- Mac M5 24 Gio, macOS 27.2, Trellis 2.0.65, modèle Mia-AiLab Qwen4-35B-A3B EXL3 v2 12GB, Python 3.12.16 et tokenizers 0.23.1. Base locale modifiée `7e4cbf879baec926b95f556956c433491c157bcd`. Même moteur et même tokenizer que Z. Décodage glouton, température 0, top-k 1, pénalité 1, sans réflexion, MTP ni réutilisation de préfixe. Chauffe avant la série, plafond de 24 tokens générés, 150 s par appel.
- Le premier texte est chronométré côté client depuis le début de la préparation, hors lecture du fichier, audit des données et chargement du modèle. Les rapports de temps divisent les sommes sur les mêmes questions. Une seule génération par mode et par cas. Les pics cumulés du processus partagé ne mesurent pas la mémoire isolée de chaque méthode. Ces scores locaux ne couvrent ni les 503 questions ni les contextes géants.

## Reproduction et audit

Depuis la racine du dépôt avec l'environnement Python du projet, définir `BIN` et `MODEL` comme dans Z, et `DATA` vers le fichier local `data.json` de la révision indiquée. Le script contrôle ses empreintes. Pour relire les résultats existants, exécuter le premier bloc uniquement.

```sh
D=docs/measurements/prompt-selection-20261213/long-quality
AA="$D/quality-aa"
A="$D/full-comparison"
Z="$D/blind"
P=$(mktemp -d)
for src in "$AA"/*.py.txt "$A/duel.py.txt" "$Z/census.py.txt" "$Z/paired.py.txt" "$D/quality-y/recheck.py.txt"; do
    cp "$src" "$P/$(basename "$src" .txt)"
done
export PYTHONPATH="$P:$PWD" MLXL3_QWEN4_PREFIX_STORE=0
python "$P/report_aa.py" "$AA" "$BIN" "$MODEL" "$DATA" "$Z/census.json" "$A"
python -m pytest -q "$P/test_aa.py"
```

Pour refaire les générations dans un répertoire vide, utiliser ensuite les commandes suivantes.

```sh
OUT=$(mktemp -d)
python "$P/evaluate_aa.py" "$BIN" "$MODEL" "$DATA" "$Z/census.json" "$A" "$OUT/dev.json"
python "$P/evaluate_aa.py" "$BIN" "$MODEL" "$DATA" "$Z/census.json" "$A" "$OUT/unseen.json" --unseen
python "$P/report_aa.py" "$OUT" "$BIN" "$MODEL" "$DATA" "$Z/census.json" "$A"
```

## Vérifications locales

- [Deux défauts reproduits](red.txt) sur l'ancien sélecteur. Les tests exercent les options concurrentes, une correction juste après une coupure, les seuils de longueur, les permutations et 60 unions de fenêtres tirées avec une graine fixe.
- `python -m pytest -q tests/test_{context_long,context_matrix,prompt_selection}.py "$P/test_aa.py"` a réussi 111 tests, dont 19 sur le pilote et le contrôle des rapports. Les 66 tests des deux fichiers de tests ajustés pour le typage et le style ont été rejoués avec succès. La synthèse a été reproduite à l'octet.
- [CrossHair 0.0.101](crosshair.txt) confirme 17 postconditions dans le contrôle de CI local. Les deux nouvelles concernent `widen`. Pour tout intervalle entier non vide inclus dans le texte, la fenêtre étendue reste dans le texte, contient l'intervalle et ajoute au plus 832 caractères. Cela ne prouve ni le classement des passages ni la qualité du modèle.
- Ruff, mypy, compileall, actionlint et `git diff --check` réussis. `scripts/check-python-tools.sh` réussi, 153 tests passés et 94 ignorés. `scripts/check-e2e.sh --pytest-only` avec quatre workers et sans la vérification Metal générale, 2 961 tests passés, 492 sous-tests passés, 146 ignorés et 10 avertissements. Des tests nécessitent notamment Linux, torch ou des modèles dédiés. Ces suites se recouvrent. La CI distante n'a pas testé ces changements locaux.
