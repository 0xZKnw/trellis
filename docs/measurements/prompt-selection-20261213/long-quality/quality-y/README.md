# Qualité du sélecteur après correction, 13 décembre 2026

**Les 98 % sont atteints sur les cas structurés de développement uniquement.** Le sélecteur Python optionnel `--structured` réussit 316/320 recherches contrôlées et 86/204 questions publiques servies. Ces deux chiffres mesurent des tâches différentes. Le contexte complet n'a pas été évalué à ces longueurs. [État avant correction](../blind/README.md).

## LongBench v2, ensemble local à partir de 131 072 tokens

Les 205 mêmes questions de [LongBench v2](https://huggingface.co/datasets/zai-org/LongBench-v2/tree/2b48e494f2c7a2f0af81aae178e05c7e1dde0fe9) portent sur 184 sources de 131 076 à 4 523 227 tokens. Le sélecteur CPU lit la source entière. Qwen4 reçoit uniquement les passages sélectionnés. Les réponses et le contrôle sans document sont dans [public.json](public.json), les comparaisons dans [public.txt](public.txt). Ce protocole local ne donne pas un score officiel.

| Longueur source | Ancienne version, exactes / servies | Nouvelle version, exactes / servies | Contrôle sans document de la nouvelle version |
|---|---:|---:|---:|
| 131 072 à 260 000 | 6/15 | 42/105 | 29/105 |
| Plus de 260 000 | 2/6 | 44/99 | 38/99 |
| Total | 8/21 | 86/204 | 67/204 |
| Dont plus de 1 048 576 | 0/2 | 15/33 | 13/33 |

- **Couverture de 10,2 à 99,5 %**. Un seul dépassement de budget, avec 4 824 tokens avant enveloppe. 74 réponses justes parmi les 183 nouvelles demandes servies. Sur les 21 questions communes, 8 puis 12 réponses strictes, 6 gains et 2 pertes. Le changement de consigne a aussi amélioré le format. L'apport du classement seul n'est pas isolé.
- **Exactitude de 42,2 % contre 32,8 % sans document** sur les 204 mêmes questions, même consigne et mêmes choix. Les deux conditions sont justes ensemble 41 fois. Les extraits font gagner 45 réponses et perdre 26. Les deux conditions échouent 92 fois. Les 408 sorties respectent le format lettre seule. Dans les 13 cas où une seule option apparaît intégralement dans les passages, le modèle la choisit 8 fois alors qu'elle n'est correcte que 5 fois. [Diagnostic](diagnose.txt).
- Le premier texte médian client atteint 1,994 s, avec une préparation médiane de 26 ms et un préremplissage médian de 1,942 s. TTFT moteur médian 1,944 s. Durée totale médiane 2,030 s. 960 tokens médians évalués. Sur les 21 mêmes questions, le premier texte médian **augmente de 1,39 à 2,14 s**. Les nouveaux extraits coûtent du préremplissage. Le pic cumulé du processus moteur atteint 11,38 Gio hors client Python.
- Les QCM ont été exécutés avec la version Y2b. La préparation des 204 prompts servis a été rejouée sur la version finale après les essais suivants. Les empreintes et le diagnostic sont identiques. Le score reste celui des générations Y2b.

| Domaine | Avec extraits | Sans document |
|---|---:|---:|
| Code | 19/35 | 14/35 |
| Apprentissage en contexte | 23/45 | 15/45 |
| Données structurées longues | 11/29 | 4/29 |
| Plusieurs documents | **8/40** | **13/40** |
| Document unique | 25/55 | 21/55 |

Pour les questions portant sur plusieurs documents, le classement peut écarter des indices complémentaires. Une variante privilégiant les expressions de la question et la diversité des termes sur les options longues a modifié 60 prompts servis. Elle a corrigé deux réponses et en a dégradé cinq. Résultat de 83/204 et 7/40 sur plusieurs documents. Variante Y6 écartée. [Comparaison](choices.txt), [traces](choices.json), [cas synthétique qui reste en défaut](known-limit.py.txt).

## Contrôles supplémentaires

Le premier contrôle après gel a obtenu 29/32 sur [des formulations inédites](transfer.json), dont trois confusions entre les chiffres d'une clé et la valeur assignée. Un libellé devant l'affectation terminale d'une chaîne simple porte le résultat à **30/32**. Ces exemples ont dès lors participé au développement. Les [24 cas précédents](fresh.json) restent à 24/24. La version retenue obtient 11/12 sur une autre série de chaînes et [12/12](last.json) sur une dernière série. Petits échantillons synthétiques, gabarits partagés.

Les [relectures Y5](chains.json) comparent les empreintes à Y2b. Les 40 chaînes modifiées du jeu de 320 ont été régénérées. Les 280 autres sorties sont réutilisées sur identité de prompt. Le même contrôle couvre les 24 et les 32 cas supplémentaires. [Synthèse finale des chaînes](chains.txt). Une consigne alternative Y7 a corrigé un cas de transfert, mais perdu quatre réponses du jeu de 320. Elle a été écartée. [Détail Y7](finalchain.txt), [traces](finalchain.json). La dernière série de 12 a été testée sur les deux versions sans ajustement supplémentaire.

## Détection d'une information modifiée sur les 160 paires de X2

[Sorties strictes](paired.json) et [comparaison avec X2](paired.txt). Ces exemples ont servi à comprendre les échecs et à développer le correctif. Ils ne constituent pas une estimation indépendante de la qualité générale.

| Famille | Exactes X | Exactes Y | Paires entièrement réussies Y |
|---|---:|---:|---:|
| Identifiant | 23/40 | 38/40 | 18/20 |
| Renvois | 12/40 | 40/40 | 20/20 |
| Rectification proche | 39/40 | 40/40 | 20/20 |
| Rectification distante | 26/40 | 38/40 | 18/20 |
| Paraphrase | 16/16 servies, 24 replis | 40/40 | 20/20 |
| Comptage | 23/40 | 40/40 | 20/20 |
| Code | 37/40 | 40/40 | 20/20 |
| Tableau | 25/40 | 40/40 | 20/20 |
| Ensemble | 201/296 servies | 316/320 | 156/160 |

- Les 320 sources, questions et oracles sont identiques à X2 par empreinte ou comparaison directe. Le texte effectivement envoyé change avec le sélecteur. Les fragments attendus sont conservés dans les 320 entrées préparées, sans collision entre variantes. Les 201 succès initiaux restent justes. 91 corrections sur les 296 questions communes et 24 nouvelles réponses exactes portent le score strict à 98,75 %. Les deux variantes sont justes dans 97,5 % des paires.
- Échecs stricts sur quatre questions. Deux réponses contiennent la bonne valeur avec du texte en plus ou une mise en gras. Deux autres reprennent le prix initial de la concession fluviale malgré le tarif final dans les extraits.
- Les renvois explicites sans branche sont présentés dans l'ordre du chemin. Les événements d'adhésion et de départ reconnus donnent une liste des membres actuels, en conservant les lignes d'origine. Le prétraitement fait ainsi une partie du travail de raisonnement. Les réponses aux consignes explicites de chiffres ou de lettre seule sont demandées en texte brut. Aucune correction de la réponse renvoyée par le modèle.
- Au premier texte sur les 296 cas communs, médiane client de 0,4938 s en X et 0,4969 s en Y. L'écart est négligeable. Sur les 320 cas de Y, premier texte médian 0,503 s, maximum 2,439 s, préparation médiane 26 ms, 160 tokens médians réellement évalués, préremplissage médian 0,476 s, TTFT moteur médian 0,477 s, durée client médiane 0,652 s.

## Protocole

Révision de base locale modifiée `7e4cbf879baec926b95f556956c433491c157bcd`. Mac M5 24 Gio sur batterie, Trellis 2.0.65, Qwen4-35B-A3B EXL3 v2 12GB. Un seul modèle à la fois, chauffe, pas de réutilisation de préfixe, réflexion et MTP désactivés, température 0, top-k 1, pénalité 1, 24 tokens de sortie au maximum. Chaque score compare directement le texte après retrait des espaces extérieurs à la référence. Dans les fichiers de synthèse, la colonne « bold » est un contrôle secondaire acceptant aussi la valeur seule en gras, exclu du score principal. Les délais client incluent sélection et bridge, hors lecture des sources, contrôle des longueurs et chargement du modèle. Pas de passage intégral de référence, donc aucun facteur de vitesse ou gain de mémoire démontré. Une passe par entrée ne suffit pas pour isoler un faible écart de latence.

Le client Python expérimental `ask --structured` applique les changements. Aucun nouveau poids, réglage global du moteur ou déploiement Desktop. Pour les questions à choix, le sélecteur recherche les termes des options et de la question dans des blocs de 384 caractères avec recouvrement. Il favorise les termes de la question et les mots rares à l'échelle du document. Il sélectionne au plus quatre extraits disjoints de 736 caractères maximum chacun, puis les remet dans l'ordre de la source. Une recherche ponctuelle sans identifiant peut aussi employer ce classement en cas de repli du filtre par lignes. Ce classement lexical peut manquer une négation, une exception ou un synonyme, surtout lorsque plusieurs sources sont nécessaires.

Le premier audit avant inférence a détecté une phrase dont le point final manquait sur deux variantes. Le correctif prolonge chaque bord de 96 caractères au maximum pour rejoindre une fin de ligne proche. Les deux variantes sont passées sur la version finale avec le même oracle littéral. Le pilote d'évaluation compte les replis et les textes au-delà de 4 096 tokens avant enveloppe comme non servis. Le client CLI lui-même n'impose pas ce plafond.

## Vérification

Les mesures ont été réalisées sur batterie, de 42 % à 18 %, sans inférence parallèle, compilation ou preuve en concurrence. Le swap système est passé de 2 544 à 2 533 Mio entre les deux relevés de début et fin. Les 15 contrats scalaires contrôlés par [CrossHair](crosshair.txt) comprennent le débordement des bords et la taille maximale de 544 caractères du bloc avant extension, pour une position valide et une longueur entière positive. Cette recherche symbolique ne prouve ni la pertinence des extraits ni le fonctionnement du GPU.

## Reproduction et contrôle des données

Utiliser Python 3.12.16 avec tokenizers 0.23.1 depuis la racine du dépôt. Les versions de corpus, du tokenizer et du binaire sont [celles de X](../blind/README.md). [Empreintes du code mesuré](final.sha256). Les sources publiques restent dans le cache local. Les scripts sont archivés sous forme de texte. Les entrées X sont réutilisées pour leurs identifiants, empreintes, tailles et oracles, jamais pour prédire la réponse.

Avec `BIN` et `MODEL` pointant sur le binaire et le checkpoint locaux, voici les commandes de reproduction. Créer un dossier de sortie neuf. Une exécution partielle, un écart d'empreinte ou une sortie invalide du bridge ne constitue pas un résultat achevé.

```sh
D=docs/measurements/prompt-selection-20261213/long-quality
Z="$D/blind"
Y="$D/quality-y"
P=$(mktemp -d)
OUT=$(mktemp -d)
for src in "$Z/census.py.txt" "$Z/paired.py.txt" "$Y"/*.py.txt; do
    cp "$src" "$P/$(basename "$src" .txt)"
done
cp "$D/quality-w/verify.py.txt" "$P/wverify.py"
export PYTHONPATH="$P:$PWD" MLXL3_QWEN4_PREFIX_STORE=0
DATA=$(hf download zai-org/LongBench-v2 data.json --repo-type dataset --revision 2b48e494f2c7a2f0af81aae178e05c7e1dde0fe9)
python "$P/recheck.py" "$BIN" "$MODEL" "$OUT/paired.json" "$Z"
python "$P/recheck.py" "$BIN" "$MODEL" "$OUT/public.json" "$Z" --dataset "$DATA" --census "$Z/census.json"
python "$P/transfer.py" "$BIN" "$MODEL" "$OUT/transfer.json"
python "$P/wverify.py" "$BIN" "$MODEL" "$OUT/fresh.json"
python "$P/last.py" "$BIN" "$MODEL" "$OUT/last.json"
```

Audit sans nouvelle génération, après préparation de `P`, `Z`, `Y` et `DATA`. Utiliser `OUT` à la place de `Y` pour contrôler de nouvelles mesures.

```sh
python "$P/compare.py" "$Z" "$Y" paired
python "$P/compare.py" "$Z" "$Y" public
python "$P/diagnose.py" "$Z" "$Y" "$DATA"
python -m pytest -q "$P/test_campaign.py"
```

Les commandes ci-dessus mesurent directement le code actuel. Pour auditer les relectures historiques, exécuter `python "$P/summary.py" "$Y" chains`, puis la même commande avec `choices` et enfin `python "$P/validate_final.py" "$Y"`. Les fichiers [Y2](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/docs/measurements/prompt-selection-20261213/long-quality/quality-y/y2.diff), [Y6](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/docs/measurements/prompt-selection-20261213/long-quality/quality-y/y6.diff) et [Y7](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/docs/measurements/prompt-selection-20261213/long-quality/quality-y/y7.diff) décrivent les écarts de chaque expérience au code final, à appliquer séparément dans une copie jetable. Y2 emploie la version antérieure de `context_probe.py`. Y5 a été testé avec le classement Y6 dans `context_passages.py`, qui ne change que les questions avec options longues. Le classement livré est celui de Y2. Les séries Y5 ne comportent aucune question à options. Y7 modifie seulement `context_probe.py`.

Pour reconstruire la campagne par étapes, partir de la sortie Y2 des quatre premières commandes d'inférence, puis avec Y6 lancer `python "$P/replay.py" "$BIN" "$MODEL" "$OUT" "$OUT/chains.json"` et la même commande avec la sortie `choices.json` et les options `--dataset "$DATA" --census "$Z/census.json"`. Pour Y7 lancer `python "$P/finalchain.py" "$BIN" "$MODEL" "$OUT" "$OUT/finalchain.json"`. Les traces JSON et empreintes des mesures sont locales. Aucun document du jeu public n'est redistribué.

### Résultats des contrôles finaux

Les 400 requêtes contrôlées et les 204 QCM servis ont été préparés de nouveau sur les sources finales. Toutes les empreintes coïncident avec les requêtes mesurées. Les 26 entrées du fichier de sommes de contrôle sont vérifiées. 90 tests ciblés réussis, dont les erreurs de rapport et de budget, les cycles, les frontières de fenêtre et le client CLI. Ruff, mypy, compileall, actionlint et git diff --check réussis. scripts/check-python-tools.sh a réussi avec 153 tests passés et 94 ignorés. scripts/check-e2e.sh --pytest-only a réussi avec 2 952 tests passés, 146 ignorés, 492 sous-tests passés et 10 avertissements Modal. Les tests ignorés dépendent notamment de Torch, de Linux, de modèles ou d'auxiliaires absents. Aucune CI distante sur le code local.
