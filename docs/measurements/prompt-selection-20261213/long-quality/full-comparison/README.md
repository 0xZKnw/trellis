# Qwen4 intégral et sélection « Photon » sur les mêmes questions

13 décembre 2026. **Pour les questions de compréhension de documents, garder le texte intégral quand il tient dans le contexte.** Sur 22 QCM, le sélecteur conserve seulement 4 des 11 bonnes réponses de l'intégral. Sur les 16 recherches structurées, il en conserve 9 sur 10 et corrige 6 erreurs. Le filtre reste expérimental.

## Z1 · Documents publics complets, 10 176 à 15 817 tokens source

[Mesures par question](public.json) et [statistiques détaillées](public.txt). Aucun repli, aucune réponse invalide. Chaque réponse tient en un token.

| Mesure | Intégral | Sélection |
|---|---:|---:|
| Réponses strictement exactes | 11/22 (50,0 %) | 4/22 (18,2 %) |
| Questions sur plusieurs documents | 4/12 | 1/12 |
| Questions sur un document | 6/9 | 2/9 |
| Apprentissage en contexte | 1/1 | 1/1 |
| Tokens réellement évalués, médiane | 13 555 | 818,5 |
| Préremplissage médian | 25,120 s | 1,605 s |
| TTFT moteur médian | 25,128 s | 1,606 s |
| Premier texte client médian | 25,128 s | 1,608 s |
| Durée client totale médiane | 25,162 s | 1,643 s |

Les deux modes répondent juste 4 fois. L'intégral seul répond juste 7 fois. La sélection seule ne répond jamais juste. Les deux modes échouent 11 fois. Il y a 10 réponses identiques, dont 6 fausses. **Conservation des succès de l'intégral de 36,4 %**. Cet échantillon ne démontre pas une fidélité proche de 98 %. Six des sept pertes ont C pour réponse attendue. La distribution des lettres est déséquilibrée et le jeu comporte surtout des questions multi-documents.

Le temps cumulé avant premier texte passe de 573,93 à 35,40 s, soit **16,21×**. La médiane des rapports individuels vaut 15,52×. Le rapport des sommes est de 16,96× quand l'intégral passe en premier et de 15,52× dans l'ordre inverse. Sur les quatre cas où les deux modes sont justes, il vaut 17,61×. Ce dernier chiffre ne porte que sur quatre questions.

## Z2 · Recherches structurées, 2 799 à 3 755 tokens source

[Mesures par question](controls.json) et [statistiques détaillées](controls.txt). Aucun repli. La sélection gagne les deux recherches d'identifiant, les deux chaînes de renvois et les deux comptages. Elle perd une rectification distante où le modèle répond avec le montant initial. Les neuf autres réponses sont justes des deux côtés.

| Mesure | Intégral | Sélection |
|---|---:|---:|
| Réponses strictement exactes | 10/16 (62,5 %) | 15/16 (93,75 %) |
| Paires avec les deux variantes exactes | 5/8 | 7/8 |
| Tokens réellement évalués, médiane | 3 362 | 169,5 |
| Préremplissage médian | 5,525 s | 0,474 s |
| TTFT moteur médian | 5,527 s | 0,475 s |
| Premier texte client médian | 5,528 s | 0,476 s |
| Durée client totale médiane | 5,687 s | 0,620 s |

Rapport des temps cumulés avant premier texte de **11,28×**, médiane des rapports individuels de 11,57×. Cette série ne contient que huit paires et ne mesure pas la compréhension générale.

## Z3 · Mémoire du moteur sur un document de 13 325 tokens

[Mesures isolées](isolated.json) et [compteurs](isolated.txt). Quatre processus indépendants après une chauffe identique, ordre intégral, sélection, sélection, intégral. Douzième source publique par longueur, choisie avant sa génération. Chaque mode reproduit ses empreintes de prompt, sa réponse et ses tokens de Z1. Les deux modes échouent sur la question. Ces répétitions ne font pas partie du score.

| Moyenne de deux passages | Intégral | Sélection |
|---|---:|---:|
| Tokens effectivement évalués | 13 613 | 853 |
| Premier texte client | 26,08 s | 1,63 s |
| Pic mémoire du processus moteur | 11,39 Gio | 11,11 Gio |
| Empreinte du processus après génération | 10,53 Gio | 10,32 Gio |
| Pic d'allocation MLX | 10,72 Gio | 10,43 Gio |

Économie moyenne au pic du moteur d'environ **283 Mio (2,4 %)**. Le client Python et le reste du système sont exclus. Les pics MLX et processus sont deux compteurs distincts et ne s'additionnent pas. Cette observation sur un seul document ne permet pas de prédire une économie à d'autres longueurs.

## Méthode et limites

- Base Git locale modifiée `7e4cbf879baec926b95f556956c433491c157bcd`. Mac M5 24 Gio branché, macOS 27.2, Trellis 2.0.65, Mia-AiLab Qwen4-35B-A3B EXL3 v2 12GB. Python 3.12.16 et tokenizers 0.23.1. [Empreintes gelées](frozen.sha256).
- Le mode intégral reçoit tout le document. Le mode « Photon » de cette étude est le sélecteur Python local `--structured` de [l'expérience Y](../quality-y/README.md). Il choisit des extraits et peut réordonner les renvois ou présenter une liste de membres. Les poids et l'architecture de Qwen4 sont identiques dans les deux modes. Cette comparaison ne teste pas le modèle PHOTON natif.
- Les 22 QCM sont **toutes** les questions de [LongBench v2](https://huggingface.co/datasets/zai-org/LongBench-v2/tree/2b48e494f2c7a2f0af81aae178e05c7e1dde0fe9) dont la source fait au plus 16 000 tokens avec ce tokenizer. Aucun document tronqué. Question, en-tête, options et consigne de sortie identiques. Une seule lettre de A à D acceptée. Longueurs mesurées directement sur les sources, puis vérifiées avec les compteurs d'entrée réels du moteur après enveloppe de chat. Sous-ensemble local inédit pour le sélecteur, distinct des 205 questions longues de Y. Ce petit échantillon ne constitue pas un score officiel et ne permet pas une extrapolation aux contextes de plusieurs millions de tokens.
- Les 16 cas contrôlés forment 8 paires de documents qui diffèrent sur une ligne. Nouvelles valeurs et nouveaux emplacements dans des fenêtres de 12 000 caractères de code Rust du dépôt, graine 2718281. Gabarits de développement déjà connus. Les indices utiles ont été retrouvés dans les 16 prompts courts. Même question utilisateur et en-tête. Pour les deux comptages, le mode structuré ajoute la consigne de compter la liste finale qu'il a créée. Ce test inclut donc une aide au raisonnement en plus de la réduction du texte.
- Un seul processus par série de qualité avec une petite chauffe de contrôle, ordre des deux modes inversé à chaque nouvelle question, une passe par mode et par cas. Aucun préfixe réutilisé. Décodage glouton, température 0, top-k 1, pénalité 1, réflexion et MTP désactivés, maximum de 24 tokens générés, 150 s par appel. Score strict après retrait des espaces extérieurs. Le TTFT client commence avant la préparation du prompt et s'arrête au premier fragment de texte visible, hors lecture du fichier, audit des tailles et chargement du modèle. Le facteur global divise les sommes des délais sur les mêmes questions. Il est descriptif lorsque les réponses changent.

## Reproduction

À la racine du dépôt, renseigner `BIN` et `MODEL` avec les chemins absolus du moteur et du checkpoint. La machine doit être sur secteur pour la comparaison mémoire. Les scripts sont archivés comme texte. Les données publiques sont lues localement et ne sont pas redistribuées.

```sh
D=docs/measurements/prompt-selection-20261213/long-quality
A="$D/full-comparison"
Z="$D/blind"
P=$(mktemp -d)
OUT=$(mktemp -d)
for src in "$A"/*.py.txt "$Z/census.py.txt" "$Z/paired.py.txt" "$D/quality-y/recheck.py.txt"; do
    cp "$src" "$P/$(basename "$src" .txt)"
done
export PYTHONPATH="$P:$PWD" MLXL3_QWEN4_PREFIX_STORE=0
DATA=$(hf download zai-org/LongBench-v2 data.json --repo-type dataset --revision 2b48e494f2c7a2f0af81aae178e05c7e1dde0fe9)
for k in public controls; do
    python "$P/duel.py" "$k" "$BIN" "$MODEL" "$OUT/$k.json" "$DATA" "$Z/census.json"
done
python "$P/isolated.py" "$BIN" "$MODEL" "$OUT/isolated.json" "$DATA" "$Z/census.json" "$OUT/public.json"
for k in public controls isolated; do
    python "$P/results.py" "$OUT" "$BIN" "$MODEL" "$DATA" "$Z/census.json" "$k"
done
python -m pytest -q "$P/test_duel.py"
```

Pour auditer uniquement les mesures existantes, sauter les commandes d'inférence et remplacer `OUT` par `A` dans la dernière boucle.

## Vérification

Les trois synthèses ont été reproduites à l'octet depuis les scripts archivés, après ajout de deux annotations de type locales dans le script mémoire et un test. Les [cinq postconditions](crosshair.txt) examinées par CrossHair concernent la plage 1–16 000 sur des entiers non négatifs et la classification des quatre transitions de succès. Elles n'établissent aucune preuve sur la qualité ou MLX. 109 tests ciblés réussis, dont 26 pour le banc. Les 26 repassent dans l'archive, y compris les mutations de résultats, les timeouts, les interruptions et les rapports incomplets. Aucun changement de production. Alimentation secteur pendant les 38 paires et le contrôle de mémoire. Batterie de 20 à 29 %, swap système de 1 892 à 1 794 Mio. Un seul modèle chargé à la fois.
