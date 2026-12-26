# Qualité du contexte et expérience PHOTON sur M5

Deux expériences locales répondent à deux questions différentes. Le filtre documentaire réduit le travail de Qwen4 et améliore les réponses sur les cas étudiés. Le modèle PHOTON expérimental permet de tester une hiérarchie apprise et d'observer ses erreurs de reconstruction. Aucun état de ce modèle ne passe dans Qwen4.

[Commandes et exemple de génération](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/benchmarks/README.md) · [Étude initiale](../README.md) · [Journal](../../../research/2026-12-13/qwen4-photon-et-selection.md)

## Qwen4 EXL3, réponses exactes et vitesse

Le [sélecteur](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/benchmarks/prompt_selection.py) indexe les mots rares, accepte les identifiants courts mixtes, suit deux liens au maximum et protège certaines corrections adjacentes et les en-têtes de tableaux. Le gabarit court rappelle de respecter le format demandé. Le texte de la question reste intact. Le modèle répond sans post-traitement autre que la suppression des espaces extérieurs.

| Questions | Complet historique | Ancien filtre | Nouveau filtre |
|---|---:|---:|---:|
| 14 cas initiaux | 13/14 | 12/14 | 14/14 |
| 8 cas difficiles ajoutés avant correction | 7/8 | 2/8 | 8/8 |

Ces 22 cas ont servi au développement. Les sept replis conservent le document entier et utilisent le nouveau gabarit. On ne peut pas attribuer toute l'amélioration à l'index. Les 22 témoins complets proviennent des [dix premiers cas](../quality-c.json), des [quatre documents](../holdout.json) et des [huit cas difficiles](old.json). Leurs requêtes ont été vérifiées par SHA-256. Les [22 réponses du candidat](q1.json) correspondent aux prompts du code final.

**Contrôle hors réglage.** [Quatre documents distincts](comparison.json) donnent 2/4 réponses strictement exactes avec le texte entier comme avec le nouveau filtre. L'absence de titres de colonnes a néanmoins fait choisir 0 au lieu de 3584. Après correction générale des tableaux, [la question corrigée](tables.json) donne 3584. Une cinquième question inédite demandait 3.11 sans décoration. Le filtre a renvoyé la valeur en gras, le témoin une phrase coupée. Sur ces cinq questions, le code final obtient donc 3/5 réponses strictes, dont une après correction sur le cas concerné. Ni RULER ni LongBench n'ont été exécutés.

### Même modèle résident, ancien filtre contre nouveau filtre

Trellis 2.0.65, Mia-AiLab/Qwen4-35B-A3B-EXL3-v2-12GB, M5 24 Gio sur batterie, sans cache de prompt, MTP ou réflexion. Même décodage glouton, 24 tokens maximum. Une chauffe par version puis BAAB ABBA. A utilise le filtre initial, B le filtre final. Quatre mesures par mode, sorties et empreintes des tokens identiques. La comparaison concerne le temps au premier texte visible, sélection et transport inclus, modèle déjà chargé et document déjà lu. [Mesures brutes](tables.json).

| Document | Tokens A → B | Médiane A → B | Préparation client A → B |
|---|---:|---:|---:|
| Registre de 480 lots | 82 → 85 | 307,2 → 309,3 ms | 0,96 → 0,62 ms |
| README du dépôt | 202 → 205 | 495,9 → 495,5 ms | 1,45 → 0,78 ms |

Ces différences de moins de 1 % ne démontrent pas un gain de vitesse. L'empreinte maximale du processus partagé ne permet pas de comparer les pics des deux versions. Les chiffres précédents face aux textes complets restent des mesures historiques.

## PHOTON, modèle conditionnel appris sur quatre symboles

Le [prototype MLX](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/benchmarks/photon_mlx.py) met en œuvre les opérations des équations 3 à 13 du [papier de Fujitsu](https://arxiv.org/html/2512.20687v2). Deux projections apprises concatènent quatre positions chacune, puis un Transformer causal par niveau contextualise les blocs. On passe de 16 symboles à 4 vecteurs, puis à 1 vecteur global. Chaque convertisseur produit quatre vecteurs de conditionnement. Les décodeurs locaux décalés ne voient que les positions antérieures. Les prédictions au sein d'un bloc de quatre symboles restent autorégressives.

HierGen recalcule la hiérarchie depuis le texte généré. RecGen réutilise le niveau intermédiaire reconstruit, applique la projection supérieure et met à jour son seul cache KV global. Un vecteur de frontière de taille fixe est aussi conservé. Réduire le nombre de positions par seize ne signifie pas que la RAM du processus est divisée par seize. Aucun débit ou gain mémoire de ce prototype n'est revendiqué.

**Adaptations.** Le modèle a 448 132 paramètres, une largeur de 96 et quatre têtes par couche. Il reçoit un bloc initial complet, sans démarrage à vide ni tokenizer. Sa tâche consiste à recopier en génération libre une clé aléatoire de 16 symboles tirés parmi quatre valeurs. Ni corpus linguistique ni distillation de Qwen4. La projection linéaire du convertisseur joue le rôle d'une expansion à partir d'une seule position. L'entraînement conditionnel diffère de celui des auteurs.

| Étape | Résultat et décision |
|---|---|
| [L1](photon/result.json) | L'entropie croisée reste proche de ln 4 et aucun bloc n'est exact. La distance cosinus presque nulle cache un effondrement des représentations. |
| [L2](photon-l2/result.json) | Embeddings gelés, cibles du terme cosinus déconnectées du gradient, coefficient 0,1. Sur les 128 clés de validation, RecGen réussit 125 blocs sur 128 au premier passage, puis 0 et 0. |
| [L3](photon-l3/result.json) | Supervision de trois blocs successifs avec deux mises à jour récursives et maintien de deux prédictions par réencodage. Sur la même validation, RecGen réussit 128, 127 et 127 blocs. HierGen réussit les trois séries de 128. |

L2 utilise 96 000 clés distinctes, 1 500 lots de 64 exemples avec AdamW à 0,0005. L3 repart des poids L2 et réutilise les mille premiers lots avec AdamW à 0,00015. L'effet des mises à jour supplémentaires et celui du nouvel objectif ne sont pas isolés. Le [checkpoint L3](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/docs/measurements/prompt-selection-20261213/revision/photon-l3/model.safetensors) a été rechargé pour évaluation.

### Dérive sur des clés inédites

[Contrôle indépendant](heldout.json) après gel des poids, 128 nouvelles clés sans chevauchement avec les 96 000 clés d'entraînement et les 128 de validation. NumPy, graine 12391, tirages int32 de 16 symboles dans [0,4[, rejet des doublons. Chaque cellule donne le nombre de blocs de 16 symboles **entièrement corrects** sur 128 à cette position, sans réinjection des vraies réponses.

| Version | Bloc 1 | Bloc 2 | Bloc 3 | Bloc 4 | Bloc 5 | Bloc 6 |
|---|---:|---:|---:|---:|---:|---:|
| L2, réencodage | 125 | 124 | 0 | 0 | 0 | 0 |
| L2, RecGen | 125 | 0 | 0 | 0 | 0 | 0 |
| L3, réencodage | 128 | 128 | 128 | 128 | 128 | 93 |
| L3, RecGen | 128 | 128 | 128 | 125 | 64 | 11 |

La fidélité baisse quand la génération dépasse les trois blocs supervisés. Ces résultats montrent une capacité de copie sur ce petit vocabulaire. Ils ne mesurent ni la compréhension d'un document, ni la qualité d'un modèle de langue, ni la compatibilité des poids Qwen4 avec PHOTON.
