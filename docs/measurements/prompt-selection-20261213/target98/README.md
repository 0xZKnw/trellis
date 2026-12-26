# Cible de 98 % de qualité et premier texte 25 fois plus rapide

Expériences locales du 13 décembre 2026 sur M5, 24 Gio. [Protocole antérieur](../revision/README.md) et [empreintes des sources](sources.sha256). Les mesures du bridge portent sur le modèle Mia-AiLab Qwen4-35B-A3B EXL3 v2 12GB, avec le moteur Trellis 2.0.65. Le démonstrateur PHOTON utilise ses propres poids.

## Lecture des chiffres

Une réponse est correcte uniquement si son texte, après retrait des espaces extérieurs, correspond à l’oracle. La conservation mesure la part des réponses initialement correctes qui restent correctes. Une erreur corrigée ne compense donc pas une réponse perdue. Pas de juge LLM. Ce test porte sur des réponses brèves et vérifiables.

Le délai utilisateur commence avant la préparation de la requête et se termine au premier fragment de texte non vide. La colonne moteur correspond au TTFT du bridge. Le gain agrégé est le rapport des sommes sur les mêmes questions, replis inclus. Les chargements initiaux et la chauffe sont séparés. Les pics cumulés d’un processus ne permettent pas de mesurer une économie de RAM par requête. Le swap inclut les autres applications.

## Reproduction du parcours Qwen

Depuis la racine, dans l’environnement Python du projet, en indiquant le binaire et les répertoires des deux modèles locaux. Utiliser des noms de sortie libres. Les deux commandes sont séquentielles.

```sh
export MLXL3_QWEN4_PREFIX_STORE=0
python -m benchmarks.context_matrix "$BIN" "$EMB" "$MODEL" matrix.json
python -m benchmarks.context_register "$BIN" "$MODEL" registers.json
```

Chaque mesure utilise une requête sans réutilisation de préfixe, sans réflexion ni MTP, température 0, top-k 1, pénalité 1, plafond de 24 tokens. Les deux entrées utilisent la même consigne. Les différences de longueur de sortie observées sont conservées. Les rapports donnent le texte, les empreintes des prompts et des tokens, les temps de préremplissage, de décodage et de bout en bout, ainsi que les compteurs mémoire du bridge.

## Registre de 128k

[Rapport incomplet](long.json). Les 6 895 lignes sont produites avec `register(6895)`, graine 137. Réponse attendue aux trois identifiants 0083, 3407 et 6812 obtenue exactement avec 152 tokens d’entrée. Préparation 9,46 ms, moteur 0,921 s, premier texte 0,931 s, réponse complète 1,411 s. Le passage intégral a dépassé la limite de 900 s. Sa longueur exacte dans le bridge, sa réponse, le gain de temps et la différence de mémoire restent inconnus. Le Mac est passé sur secteur en cours de mesure. Le swap système est passé de 2 877 à 5 135 Mio.

## Questions mixtes, première série

[50 questions et réponses](matrix.json), seed 98125. Les documents se partagent certains gabarits et valeurs. Six questions utilisent les notes de version 2.0.61 et 2.0.63. Le reste est synthétique. Un seul calcul de génération par prompt identique à l’intérieur d’une question. Chaque mode paie son temps de préparation. L’ordre de passage tourne. Pas de réutilisation entre questions.

| Mode | Exactes | Succès initiaux conservés | Replis | Tokens moyens | Délai moyen estimé | Rapport |
|---|---:|---:|---:|---:|---:|---:|
| Intégral | 42/50 | 42/42 | — | 1 153 | 2,001 s | 1× |
| Sélection lexicale Q4 | 46/50 | 41/42 | 20 | 525 | 1,067 s | 1,88× |
| Trois lignes par similarité | 31/50 | 31/42 | 0 | 147 | 0,547 s | 3,66× |
| Hybride avec deux lignes récentes | 41/50 | 39/42 | 4 | 255 | 0,724 s | 2,77× |

Les durées estimées additionnent les temps réellement mesurés en deux processus successifs. Le modèle d’embeddings LFM2.5-Embedding-350M a été déchargé avant d’ouvrir Qwen4. Les temps incluent l’encodage des requêtes qui l’utilisent et la relecture d’un index local temporaire. Ajouter 5,401 s pour construire les 14 index de la méthode sémantique, 0,969 s pour ceux sollicités par l’hybride, une fois pour toute la série. Le système peut servir les lectures depuis son cache disque. Le coût d’échange de modèles et la RAM d’une cohabitation des deux modèles ne sont pas mesurés.

La similarité retrouve les dix lieux décrits dans une autre langue, mais échoue aux huit triplets et aux six liens. L’hybride réussit les huit triplets, mais choisit quatre fois le même distracteur final sur les liens. Le sélecteur lexical suit les six liens. Il ajoute deux fois les identifiants avant les valeurs, sort du format et atteint le plafond. La réponse entourée de backticks à la question sur tokenizer.json compte comme fausse pour tous les modes.

## Registres longs

[50 registres distincts de 900 lignes](registers.json), graine 251298. La sélection Q4, sans embeddings, réussit 50/50 questions. Dix par famille sont réparties entre recherche simple, trois valeurs, lien indirect, rectification tardive et deux valeurs. Aucun repli. Délai client moyen de la sélection sur les 50 demandes, 0,394 s.

Le premier et le sixième registre de chaque famille étaient prévus pour la comparaison intégrale, en alternant l’ordre d’exécution. Les deux modes réussissent 10/10 avec les mêmes empreintes des tokens générés. Les durées suivantes sont les moyennes **des dix paires uniquement**, modèle chargé sur secteur.

| Mesure | Intégral | Sélection Q4 |
|---|---:|---:|
| Tokens envoyés | 17 170,4 | 110,2 |
| Tokens générés | 8,6 | 8,6 |
| Premier texte, préparation incluse | 29,664 s | 0,454 s |
| TTFT moteur | 29,664 s | 0,453 s |
| Préremplissage | 29,655 s | 0,452 s |
| Décodage | 0,268 s | 0,247 s |
| Fin de réponse côté client | 29,932 s | 0,701 s |
| Mémoire MLX active après requête | 10,698 Go | 10,361 Go |
| Empreinte du processus après requête | 11,380 Go | 10,910 Go |

Le rapport des premiers textes est de 65,33× sur les sommes (296,640 s / 4,541 s). Chaque paire se situe entre 30,96× et 90,44×. Médianes des temps de chaque bras, 29,326 s et 0,400 s. La sélection a pris 1,27 ms en moyenne. L’essentiel du gain vient du préremplissage. L’écart d’empreinte de 470 Mo porte sur des relevés de fin de requête dans un même processus et dépend de son historique. Aucune mesure directe du KV seul.

Une série synthétique parfaite ne garantit pas 98 % sur des données nouvelles. Même en supposant 50 essais indépendants de même probabilité, la borne inférieure exacte unilatérale à 95 % après 50 succès vaut seulement 0,05^(1/50), soit 94,2 %. Ici, les cinq gabarits rendent l’hypothèse d’indépendance fragile. Il manque aussi les réponses intégrales de 40 questions pour étendre la comparaison appariée.

## Questions mixtes, seconde série

[Contrôle de la règle adaptée](holdout.json) avec `--holdout`, [révision du banc](holdout-source.sha256), graine 251299. La règle a été choisie après la première série. Les valeurs, l’ordre des lignes, les dix lieux et les notes de version changent. Les gabarits de questions sont proches. Les deux séries ne constituent donc pas une comparaison appariée entre variantes.

La règle conserve les documents à sections Markdown et les questions globales en entier. Elle privilégie les identifiants et les renvois explicites. Elle ajoute deux lignes de fin pour les requêtes à plusieurs numéros et utilise la similarité quand la sélection lexicale échoue. Elle n’a pas accès à la réponse attendue.

| Mesure | Intégral | Règle adaptée |
|---|---:|---:|
| Réponses exactes | 46/50 | 48/50 |
| Succès initiaux conservés | 46/46 | 46/46 |
| Tokens moyens | 1 106,6 | 285,1 |
| Premier texte estimé | 1,905 s | 0,705 s |

Dix replis, dont les six questions portant sur les notes de version 2.0.62 et 2.0.64. Temps cumulés 95,263 s et 35,267 s (2,70×). Ajouter 0,404 s de construction pour l’index effectivement consulté. Le comptage de cinq dossiers urgents échoue dans les deux modes. Sur le contrat A405, la réponse attendue est 49483 et la sélection obtient 6396. La conservation atteint 100 % sur cette série, mais la qualité absolue s’arrête à 96 %.

## Réencodage du prototype PHOTON

[Poids L3](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/docs/measurements/prompt-selection-20261213/revision/photon-l3/model.safetensors), [résultats détaillés](refresh.json). MLX sur CPU. Le modèle reçoit un bloc de 16 symboles parmi quatre symboles possibles et doit le répéter six fois. Les 256 clés inédites sont distinctes des clés d’entraînement et de validation, ainsi que du contrôle précédent. Le premier bloc produit est identique dans les sept variantes. Après le premier bloc, seuls les symboles et états prédits sont réutilisés.

| Mise à jour du contexte | Séquences de 96 symboles entièrement exactes |
|---|---:|
| HierGen, préfixe réencodé après chaque bloc | 178/256 |
| RecGen seul | 12/256 |
| Préfixe réencodé tous les 2, 3 ou 4 blocs | 24, 19 ou 27 sur 256 |
| Réessai si la probabilité maximale d’un symbole descend sous 0,95 | 165/256 |
| Tous les trois blocs, repartir du dernier bloc généré seul | 256/256 |

Le dernier réglage réinitialise le contexte et les positions après trois copies. La tâche rend le dernier bloc suffisant. Sur un autre texte, ce choix pourrait effacer un fait ancien. Il s’agit d’un test de génération sur un petit alphabet, sans mesure de vitesse. Aucun de ces réglages n’explique les gains du registre Qwen4.

[Contrôle de compatibilité](conversion.json). L’index Qwen4 comprend 128 018 clés, avec une largeur de 2 048 sur 40 couches. Les deux projections 96×384 de L3 et le reste de son schéma n’ont pas de correspondance directe. Une conversion complète avec apprentissage n’a pas été réalisée.

[Script du contrôle CPU](refresh.py.txt) et [sonde 128k](long.py.txt) archivés tels qu’exécutés. [Empreintes finales](final.sha256) après annotations de types et contrôles, résultat CPU reproduit octet pour octet. Exemple de relecture depuis la racine dans un nouveau dossier de sortie.

```sh
D=docs/measurements/prompt-selection-20261213
OUT=$(mktemp -d)
PYTHONPATH=. python "$D/target98/refresh.py.txt" "$D/revision" "$OUT"
cmp "$OUT/refresh.json" "$D/target98/refresh.json"
```
