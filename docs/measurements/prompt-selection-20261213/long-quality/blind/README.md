# Qualité du sélecteur sur 525 cas longs, 13 décembre 2026

**Le [24/24 de W2](../quality-w/README.md) ne se généralise pas.** Sur 205 questions publiques couvrant 184 sources, seules 21 entrent dans le budget accéléré et 8 obtiennent la réponse stricte. Les 184 autres questions restent sans évaluation du modèle. Sur 320 cas contrôlés, 296 entrent dans le budget et 201 sont exacts. Ces deux expériences ont des objectifs distincts. Aucune ne valide 98 % de qualité générale, une compression sans perte ou une accélération de 25×.

## Questions publiques

| Source en tokens Qwen4 | Questions | Retour à la source entière | Extrait trop long | Servies | Exactes avec extrait | Exactes sans document |
|---|---:|---:|---:|---:|---:|---:|
| [131 072 à 260 000](public.json) | 105 | 88 | 2 | 15 | 6/15 | 3/15 |
| [Plus de 260 000](extension.json) | 100 | 92 | 2 | 6 | 2/6 | 2/6 |
| Ensemble | 205 | 180 | 4 | 21 | 8/21 | 5/21 |
| Dont plus de 1 048 576 | 33 | 31 | 0 | 2 | 0/2 | 0/2 |

Le mode accéléré couvre **10,2 %** des demandes et réussit **38,1 %** de celles couvertes. Il livre donc 8 réponses strictement exactes dans le budget sur 205 demandes. Les deux conditions réussissent ensemble 3 fois, les extraits seuls 5 fois, le contrôle seul 2 fois et les deux échouent 11 fois. Au-delà de 260 000 tokens, les deux succès portent exactement sur les mêmes questions dans les deux conditions. La plus longue source examinée fait 4 523 227 tokens, la plus longue donnant lieu à une génération sur extraits 3 278 528.

Les sorties hors format représentent 6/21 réponses avec extraits et 10/21 sans source. Avec la tolérance au gras, le score passe à 9/21 contre 8/21. Aussi peu de questions servies et l'effet du format rendent toute conclusion sur l'apport du document fragile. [Inventaire complet](census.json) et [ventilation par domaine](summary.txt).

## Paires contrôlées

[320 sources de 167 536 à 205 659 tokens](paired.json). Chaque famille comporte 20 paires. La colonne « gras admis » inclut aussi les réponses strictes.

| Famille | Servies sur 40 | Strictes | Gras admis | Paires strictes sur 20 |
|---|---:|---:|---:|---:|
| Identifiant | 40 | 23 | 40 | 11 |
| Chaîne de 2 à 7 renvois | 40 | 12 | 23 | 2 |
| Rectification proche | 40 | 39 | 40 | 19 |
| Rectification distante | 40 | 26 | 28 | 11 |
| Paraphrase sans identifiant | 16 | 16 | 16 | 8 |
| Comptage avec changement de statut | 40 | 23 | 24 | 5 |
| Code | 40 | 37 | 40 | 18 |
| Tableau | 40 | 25 | 40 | 10 |
| Total | 296/320 | 201/296 | 251/296 | 84/160 |

- **Couverture de 92,5 %**, exactitude conditionnelle de 67,9 % en strict et 84,8 % avec gras. Le sélecteur préserve les fragments attendus sur les 296 cas servis et distingue les documents des 148 paires servies. Seules 84 de ces paires sont réussies en strict et 115 avec gras. La présence littérale des indices ne prouve ni leur compréhension ni la préservation de tout le contexte.
- Les 24 replis concernent les paraphrases. Les réponses exactes parmi les cas servis sont au nombre de 121/148 en français et 80/148 en anglais, puis 132 et 119 avec gras admis. Les gabarits et valeurs diffèrent entre les langues.
- Sur les 64 contrôles fournis avec les seules lignes pertinentes, 49 réponses sont strictement exactes, 56 avec le gras. Sur les 60 cas comparables servis des deux côtés, les extraits automatiques obtiennent 41/60 contre 46/60 avec les lignes de référence. Les deux échouent 8 fois en strict. Les erreurs peuvent aussi tenir au modèle, au format, aux formulations et à la limite de sortie.
- Diagnostic exploratoire des corrections distantes après relecture des 40 prompts. Les deux montants sont bien présents. Les 20 cas avec un nom de concession commun réussissent. Parmi les 20 allusions implicites à une concession fluviale, 6 répondent exactement, 2 donnent le bon tarif en gras, 9 gardent le montant initial et 3 additionnent les prix. Cette formulation peut être ambiguë.

## Temps mesurés sur les requêtes servies

| Série | Premier texte médian | Premier texte moyen | Préparation médiane | Préremplissage médian | TTFT moteur médian | Durée client médiane | Pic processus maximal |
|---|---:|---:|---:|---:|---:|---:|---:|
| X1, 15 requêtes | 1,391 s | 1,501 s | 20 ms | 1,360 s | 1,362 s | 1,428 s | 11,22 Gio |
| X3, 6 requêtes | 1,393 s | 2,206 s | 60 ms | 1,211 s | 1,213 s | 1,773 s | 11,17 Gio |
| X2, 296 requêtes | 0,494 s | 0,641 s | 27 ms | 0,463 s | 0,464 s | 0,633 s | 11,40 Gio |

Ces temps excluent les demandes non servies. Le premier texte sur les questions publiques va de 0,664 à 6,034 s. Le pic est cumulatif pour le processus du moteur, hors client Python. Le swap système passe de 1 619 Mio avant X1 à 2 776 Mio après X3. Batterie de 51 à 42 %. Les 402 générations hors chauffe incluent 317 requêtes sur extraits et 85 contrôles.

## Protocole et limites

Le score principal est l'égalité stricte après suppression des blancs extérieurs. Le budget de 4 096 tokens concerne le texte préparé, question incluse, avant l'enveloppe de chat. En cas de retour au document intégral ou de dépassement, aucune inférence accélérée n'est créditée. La couverture est la part de demandes servies dans ce budget. L'exactitude conditionnelle porte uniquement sur ces demandes. Un repli n'indique donc rien sur ce qu'aurait répondu Qwen4 en intégral.

- **X1 et X3.** [LongBench v2](https://huggingface.co/datasets/zai-org/LongBench-v2/tree/2b48e494f2c7a2f0af81aae178e05c7e1dde0fe9), protocole local. Les 503 contextes ont été comptés avec le tokenizer Qwen4 sans troncature. Les 298 questions sous 131 072 tokens sont exclues, y compris deux entre 128 000 et 131 071. X1 est la tranche fixée avant mesure. X3 étend ensuite le test à toutes les questions au-dessus de 260 000. Le sélecteur Python voit toute la source, y compris les 33 qui dépassent la fenêtre déclarée de 1 048 576. Le modèle ne reçoit que les extraits. Il ne s'agit pas d'une inférence à quatre millions de tokens.
- Les options du QCM font partie de la question. Pour chaque entrée servie, un contrôle pose la même question au modèle avec le même en-tête et la mention `[No document supplied.]`. L'ordre est alterné selon la parité de l'indice dans chaque série, avant exclusions. Une lettre majuscule A, B, C ou D est requise. Les sorties non conformes sont comptées fausses et conservées sous forme d'empreinte. Une réponse correcte est possible sans lecture. Les résultats ne mesurent ni un score officiel ni une dégradation par rapport au contexte intégral.
- **X2.** Graine 202612137. 160 paires de sources construites, 20 par famille, moitié français, moitié anglais. Bruit de 665 000 caractères pris dans les sources Rust suivies de `native/src` à la révision indiquée. La même question est posée sur deux documents qui diffèrent sur une ligne et dont la réponse change. Réussir une paire exige les deux valeurs exactes. Les positions et valeurs varient, les gabarits se répètent. Le contrôle aux indices 0, 5, 10 et 15 de chaque famille donne à Qwen4 les lignes pertinentes d'origine, sans bruit. Ce contrôle aide à distinguer sélection et génération. Les variantes d'une paire ne sont pas des observations indépendantes.
- **X4.** Après avoir observé des chiffres mis en gras, seconde lecture limitée à une réponse entièrement entourée de deux astérisques de chaque côté. Le score strict reste la référence. Pour les QCM, comparaison du SHA-256 de la lettre attendue en gras à l'empreinte de la sortie invalide. Aucune lettre ou valeur extraite d'une phrase. Le reste des erreurs peut encore inclure des écarts de format.
- Un seul processus d'inférence à la fois sur Mac M5 24 Gio sur batterie. Trellis 2.0.65, Qwen4-35B-A3B EXL3 v2 12GB, sélection Python `--structured` figée avant le test. Même contrôle de chauffe par processus. Une génération par requête distincte dans chaque paire, température 0, top-k 1, pénalité 1, réflexion et MTP désactivés, 24 tokens de sortie au maximum, aucun token de préfixe réutilisé. Limite de 120 s par appel au bridge. Le premier texte est chronométré côté client, sélection et bridge inclus, après chargement du modèle et lecture des sources. Les temps sont descriptifs. Aucun passage intégral de référence à ces longueurs, donc aucun facteur d'accélération ou gain de RAM établi.

## Reproduction

Base locale modifiée `7e4cbf879baec926b95f556956c433491c157bcd`. Vérifier les [empreintes figées](frozen.sha256) du sélecteur, du client, du binaire et du tokenizer. Python 3.12.16, tokenizers 0.23.1. Les scripts sont archivés comme texte. Le pilote de X1 diffère de celui de X2 par la syntaxe du contrôle d'unicité des identifiants. Le pilote X3 change la plage d'inclusion, vérifie les 100 entrées et borne aussi les contrôles sans document avant envoi. Utiliser un dossier temporaire vide par campagne. Définir `BIN` et `MODEL` comme chemins absolus vers le binaire et le dossier du checkpoint.

```sh
D=docs/measurements/prompt-selection-20261213/long-quality/blind
P=$(mktemp -d)
for source in "$D"/*.py.txt; do cp "$source" "$P/$(basename "$source" .txt)"; done
export PYTHONPATH="$P:$PWD" MLXL3_QWEN4_PREFIX_STORE=0
DATA=$(hf download zai-org/LongBench-v2 data.json --repo-type dataset --revision 2b48e494f2c7a2f0af81aae178e05c7e1dde0fe9)
python "$P/census.py" "$DATA" "$MODEL" "$P/census.json"
python "$P/stress.py" "$BIN" "$MODEL" "$P/public.json" --dataset "$DATA" --census "$P/census.json"
python "$P/stress.py" "$BIN" "$MODEL" "$P/paired.json"
python "$P/extension.py" "$BIN" "$MODEL" "$P/extension.json" --dataset "$DATA" --census "$P/census.json"
python "$P/audit.py" "$P" "$DATA"
```

Pour auditer uniquement les résultats archivés, exécuter `python "$P/audit.py" "$D" "$DATA"` après copie des scripts et récupération du jeu, sans modèle. Les décomptes de tokens archivés sont réutilisés pour cet audit. Les sources publiques ne sont pas redistribuées.

## Contrôles de l'archive

Les fichiers `.diff` permettent de reconstruire les [scripts mesurés](measured.sha256) depuis les copies annotées. Appliquer par exemple `patch -o "$P/stress-x1.py" "$P/stress.py" < "$D/stress-x1.diff"`. Pour les autres, retirer le suffixe `.txt` en copiant chaque fichier puis appliquer le diff de même nom s'il existe. Les sept fichiers d'origine ont été reconstruits à l'identique. La copie annotée de l'audit redonne le [même résumé](summary.txt) octet par octet.

97 tests ciblés réussis, dont 23 du banc, vérification des seuils, des empreintes, des rapports interrompus, des entrées invalides et de la notation. Les 23 tests repassent après annotations. Ruff, mypy, compileall, actionlint et git diff --check réussis. [CrossHair](crosshair.log.txt) confirme cinq postconditions des fonctions scalaires sur les tailles entières non négatives et le choix de repli, seuils 131 072, 260 000 et budget 1 à 4 096. Cette vérification ne porte pas sur le modèle, le GPU ni la pertinence des extraits. Aucun changement de production ou de CI.
