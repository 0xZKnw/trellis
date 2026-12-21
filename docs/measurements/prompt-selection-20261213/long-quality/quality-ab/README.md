# Qwen4 EXL3 sur M5 · Comparaison des sélecteurs et import HFP5

Deux chemins distincts sont évalués. Le premier envoie des extraits de texte au moteur installé et permet de noter les réponses finales. Le second [convertit un adaptateur HFP5 en SafeTensors et teste le calcul sur des états réels](adapter.md). Aucun score de QCM de cette page n'utilise l'adaptateur HFP5.

## Validation indépendante

Sur les [39 nouvelles questions](holdout.json) de 18 098 à 25 722 tokens, le sélecteur AA obtient 22/39 (56,4 %) et AB7 **23/39 (59,0 %)**. Une réponse corrigée, aucune perdue. Seuls 17 prompts ont changé. Leurs entrées passent de 38 043 à 36 899 tokens cumulés. Les 22 autres ont exactement les mêmes empreintes et les mêmes réponses. Les 78 passages ont été exécutés et contrôlés. Aucun repli, cache ou résultat invalide. Ce lot n'a pas été rejoué en intégral.

La médiane client jusqu'au premier texte passe de 3,333 à 3,246 s. Les durées cumulées passent de 127,41 à 125,04 s. Le rapport est de 1,059 dans un ordre et 0,973 dans l’autre. Les témoins identiques fluctuent déjà de 1,09 s au total. **Pas d’accélération établie.** Sur les 78 cas qui mélangent développement et validation, AA passe de 40 réponses correctes à 41 avec AB7. Ce petit écart ne démontre pas une amélioration générale. [Détails par série](stats.txt).

## Développement

Les 39 questions de [la série AA](../quality-aa/README.md), de 10 176 à 17 828 tokens source, sont toutes considérées ici comme données de développement. Qwen4 intégral a répondu correctement à 19 de ces questions. La colonne « conservées » compte combien de ces 19 réponses justes le mode testé retrouve. Les temps sont descriptifs, le texte généré pouvant changer. Une empreinte identique permet de reprendre une réponse antérieure en développement.

| Variante | Justes sur 39 | Conservées sur 19 | Entrée médiane en tokens | Premier texte médian |
|---|---:|---:|---:|---:|
| [AA, version de départ](../quality-aa/README.md) | 18 | 15 | 2 205 | 3,547 s |
| [AB1, marges aux fins de phrases](ab1.json) | 15 | 9 | 1 443 | 2,391 s |
| [AB2, pondération par région](ab2.json) | 13 | 9 | 1 413 | 2,267 s |
| [AB3, région et amorce du document](ab3.json) | 11 | 9 | 1 493 | 2,424 s |
| [C2, deux passages par similarité](c2.json) | 14 | 10 | 1 759 | 2,906 s |
| [AB5, marges plus larges](ab5.json) | 15 | 13 | 2 014 | 3,149 s |
| [AB6, marges adaptées au type d'indice](ab6.json) | 15 | 13 | 1 879 | 2,968 s |
| [AB7, jonction de lignes](ab7.json) | 18 | 16 | 2 205 | 3,531 s |
| [AB8a, sujet répété puis AB7](ab8a.json) | 16 | 14 | 2 226 | 3,469 s |
| [AB8b, sujet répété puis AB6](ab8b.json) | 14 | 11 | 1 890 | 2,944 s |
| [AB9, récupération des valeurs manquantes](ab9.json) | 18 | 16 | 2 205 | 3,531 s |

Les gains de délai importants s’accompagnent de pertes de réponses. La jonction de lignes AB7 conserve un succès de plus de l'intégral, mais perd une réponse que la sélection initiale réussissait seule. Elle n'a changé que neuf prompts. Sur ce lot, la différence de 17 ms entre les médianes de délai ne suffit pas à conclure. L’ajout de nombres omis AB9 change trois prompts supplémentaires sans gain d’exactitude. Le choix de tester AB7 sur le lot réservé est antérieur à la lecture des réponses de ce lot.

## Pistes étudiées

- Les variantes AB1 à AB6 visent à éviter de couper des phrases et de séparer une décision de sa rectification. Les [travaux sur les dépendances coupées](https://arxiv.org/abs/2608.04569) décrivent ce risque. AB2 agrège les termes de la question dans des régions de 4 puis 16 blocs de 384 caractères. Le score de chaque bloc reçoit le soutien des deux régions parentes. Les 80 caractères de recouvrement ne contribuent pas aux résumés, car ils peuvent provenir d'une autre section. Sur l’exemple synthétique, ce changement permet de départager deux homonymes. Le score de compréhension reste inférieur à AA.
- Le principe de la représentation à plusieurs échelles est inspiré de [PHOTON](https://arxiv.org/html/2512.20687v2) et de la [recherche hiérarchique RAPTOR](https://arxiv.org/abs/2401.18059). La variante C2 construit [une table séparée](c2-index.txt) à partir des 248 320 embeddings BF16 de Qwen4. Projection PCA sur 128 composantes calculée sur 8 192 lignes du vocabulaire, normalisation et stockage FP16 par lots de 2 048. Les scores de similarité aux trois résolutions choisissent deux passages supplémentaires. Cette compression porte sur l'index de recherche. Qwen4 reçoit du texte verbatim. Le coût de [conversion locale](convert.txt) est de 3,28 s et 1,49 Go de pic RSS, pages mappées incluses. [Contrôles](c1-check.txt) sur les 63 570 288 octets produits. La vérification et le chargement coûtent 0,633 s une fois en début de session, en plus de la préparation par requête de 20,8 ms en médiane. Cette variante reste dans l'archive expérimentale.
- AB7 remplace certains retours de ligne isolés par des espaces dans la prose des extraits. AB8 explore l’effet de la position de la question, également étudié dans [LongLLMLingua](https://arxiv.org/abs/2310.06839). AB9 utilise les nombres des propositions, sans accès à la bonne réponse. Les modalités et les résultats des contrôles négatifs sont consignés dans [la fiche de recherche Qwen4](../../../../research/2026-12-13/qwen4-photon-et-selection.md).

## Protocole

Même Mac M5 24 Gio branché, macOS 27.2, Trellis 2.0.65 et Mia-AiLab Qwen4-35B-A3B EXL3 v2 12GB que AA. Base locale modifiée `7e4cbf879baec926b95f556956c433491c157bcd`. Python 3.12.16 et tokenizers 0.23.1. [LongBench v2 figé](https://huggingface.co/datasets/zai-org/LongBench-v2/tree/2b48e494f2c7a2f0af81aae178e05c7e1dde0fe9). Température 0, top-k 1, pénalité 1, réflexion, MTP et cache de préfixe désactivés. Chauffe, 24 tokens générés au maximum, délai de 150 s par appel, réponse exacte d'une lettre parmi A à D. Le délai jusqu'au premier texte inclut la sélection. Il ne comprend pas l'audit des sources, la lecture du fichier ou le chargement du modèle. La mémoire des variantes textuelles n'est pas mesurée en isolation.

## Audit et reproduction des comparaisons

Définir `BIN`, `MODEL`, `DATA` vers le binaire, le modèle et le fichier local `data.json` de la révision indiquée. Depuis la racine du dépôt, ces commandes relisent les mesures sans inférence. Les fichiers sources des différentes variantes portent le nom du lot suivi de `.py.txt`. Les fichiers SHA pointent vers les chemins de travail au moment du gel.

```sh
D=docs/measurements/prompt-selection-20261213/long-quality
AB="$D/quality-ab"
AA="$D/quality-aa"
A="$D/full-comparison"
Z="$D/blind"
P=$(mktemp -d)
for src in "$AB"/{run_ab,run8,report_ab,recheck_ab,previous,test_ab}.py.txt "$AA"/{evaluate_aa,original}.py.txt "$A/duel.py.txt" "$Z/census.py.txt" "$Z/paired.py.txt" "$D/quality-y/recheck.py.txt"; do
    cp "$src" "$P/$(basename "$src" .txt)"
done
mkdir "$P/benchmarks"
cp benchmarks/*.py "$P/benchmarks/"
touch "$P/benchmarks/__init__.py"
cp "$AB/holdout.py.txt" "$P/benchmarks/context_passages.py"
cp "$AB/ab-probe.txt" "$P/benchmarks/context_probe.py"
cp "$AB/ab-client.txt" "$P/benchmarks/eval_prompt_selection.py"
export PYTHONPATH="$P:$PWD" MLXL3_QWEN4_PREFIX_STORE=0
python "$P/report_ab.py" "$AB" ab1 ab2 ab3 c2 ab5 ab6 ab7 ab8a ab8b ab9 holdout
python -m pytest -q "$P/test_ab.py"
```

Le pilote travaille depuis la racine du dépôt pour contrôler les empreintes des sources. Pour recalculer la validation avec le sélecteur gelé dans une copie temporaire, exécuter ensuite ces commandes avec des chemins absolus pour les trois entrées.

```sh
BASE="$PWD"
AB="$BASE/$AB"
AA="$BASE/$AA"
A="$BASE/$A"
Z="$BASE/$Z"
(cd "$P" && python recheck_ab.py "$AB" "$BIN" "$MODEL" "$DATA" "$Z/census.json" "$AA")
```

Pour refaire les générations des 39 paires, utiliser un nouveau fichier de sortie et garder la machine branchée.

```sh
(cd "$P" && python run_ab.py "$BIN" "$MODEL" "$DATA" "$Z/census.json" "$A" "$AA" "$P/replay.json" --unseen)
```

## Contrôles locaux

106 tests ciblés réussis, dont quatre sur l’importeur et neuf contrôles du banc. Suite Python générale de 2 966 tests réussis, 492 sous-tests réussis, 146 ignorés et 10 avertissements. Vérification générale Metal exclue, les quatre sondes de calcul réelles ont été exécutées séparément. Scripts d’outillage, 153 réussis et 94 ignorés. Certains tests nécessitent notamment torch ou Linux. Ruff, mypy sur les quatre fichiers d’implémentation et de test modifiés, compileall, actionlint et contrôle des espaces du diff réussis. [CrossHair](crosshair.txt) a confirmé huit postconditions de bornes sur les intervalles et les octets. Ces résultats ne prouvent pas la qualité du modèle. La CI distante n'a pas exécuté les modifications locales.

## Ordres de grandeur pour la conversion demandée

Sur les 39 références intégrales, [589 575 tokens en 1 140,49 s](estimate.txt) donnent 517 tokens/s de préremplissage. Si une transformation demande la distillation de nouveaux modules, le seul passage du modèle de référence sur 10 millions de tokens en lots comparables représente environ 5 h 22. Une charge hypothétique équivalente à quatre passages prendrait 21 h 30 pour 10 millions de tokens, ou environ 9 jours pour 100 millions. Le facteur quatre illustre la sensibilité au budget. Il ne provient pas d'une recette publiée. Le nombre de tokens nécessaires, le temps d’optimisation et la quantification EXL3 finale des nouveaux modules ne sont pas connus. Aucune de ces valeurs ne mesure une conversion native de Qwen4.
