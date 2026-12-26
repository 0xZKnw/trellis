# Sélection de passages avant le préremplissage

Le prototype local s'utilise avec [la commande `ask`](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/benchmarks/README.md#experimental-document-selection-for-qwen4). Il convient surtout aux recherches d'identifiants dans des documents structurés. Il peut perdre des informations et changer le format de la réponse. Il reste expérimental et ne s'applique à aucune conversation par défaut.

Le [papier PHOTON](https://arxiv.org/abs/2512.20687) décrit un modèle hiérarchique entraîné. Ici, on fait de la [sélection extractive](https://arxiv.org/abs/2407.08892) avant la tokenisation. Le modèle lit moins de texte. On ne modifie ni les poids EXL3, ni les calculs, ni le cache KV, et l'on ne suppose aucune égalité des logits entre entrées différentes.

## Qualité

Chaque ligne désigne une question posée deux fois, en alternant l'ordre, avec le document complet puis avec sélection ou inversement. On compare la réponse entière après retrait des espaces extérieurs, sur un budget identique de 24 tokens. Les oracles proviennent des registres générés à graine fixe ou des fichiers du dépôt. Les deux premières colonnes numériques comptent les tokens du prompt rendu par le moteur.

| Question | Complet | Sélection | Réponse observée |
|---|---:|---:|---|
| Code en début de registre | 2 339 | 80 | 19485 |
| Code au milieu | 2 339 | 82 | 42354 |
| Code en fin | 2 339 | 80 | 71677 |
| Deux codes dans l'ordre inverse | 2 352 | 116 | 68164/72047 |
| Code absent | 2 343 | 2 343 | ABSENT, repli |
| Nombre total de lots | 2 330 | 2 330 | Repli, les deux ajoutent du gras à 120 |
| Renvoi Quartz → Saphir | 2 322 | 86 | 78123 seul en complet, phrase avec 78123 en sélection |
| Paraphrase sur les pompiers | 2 344 | 2 344 | 94123, repli |
| Capitale française et distracteur | 2 332 | 2 332 | 31298, repli |
| Port du serveur dans le README | 6 068 | 202 | 8000 |
| Taille d'une archive | 1 996 | 1 996 | 66827147, repli |
| Build Desktop | 5 296 | 5 296 | 23, repli |
| Nombre de tests sur images | 1 194 | 1 194 | 12, repli |
| Version de fancy-regex | 941 | 337 | 0.17 |

[Première tentative](quality.json) avec sélection plus agressive, 6/10 au lieu de 9/10. Elle a notamment caché la ligne Paris. Après correction sur ces dix exemples, [8/10 contre 9/10](quality-c.json). Les [quatre questions supplémentaires](holdout.json) après gel du sélecteur donnent 4/4 des deux côtés avec trois replis. Total descriptif de **12/14 contre 13/14**, dont **6/7 contre 7/7** sur les documents réellement raccourcis. Le seul écart restant entre modes porte sur le format du renvoi. Les réponses aux sept replis ont les mêmes empreintes de tokens. Ces petits jeux ciblés ne mesurent pas la qualité générale, le résumé, la conversation, RULER ou LongBench.

## Registre synthétique, processus indépendants

Après le [diagnostic](profile.json), [pilote ABBA](pilot.json) sur 480 lots. Chaque processus charge le modèle et répond à une question sur douze lots avant la mesure. Même réponse 25234 et mêmes cinq tokens générés à chaque fois. Les temps commencent après chargement du modèle et lecture du document. La première sortie client inclut la sélection, la construction du message et le transport. Les pics portent sur la durée de vie du moteur, chauffe comprise. Le client Python est exclu des compteurs mémoire. Un Go vaut 10⁹ octets.

| Mesure | Complet A | Sélection B |
|---|---:|---:|
| Tokens évalués | 9 179 | 82 |
| Premier texte client, deux essais (s) | 14,396 et 15,851 | 0,686 et 0,320 |
| TTFT moteur médian (s) | 15,123 | 0,501 |
| Préremplissage médian (s) | 15,119 | 0,501 |
| Décodage médian (s) | 0,155 | 0,136 |
| Durée client médiane (s) | 15,279 | 0,638 |
| Pic d'allocations MLX médian (Go) | 11,555 | 10,663 |
| Pic d'empreinte processus médian (Go) | 12,274 | 11,553 |

La préparation client avec sélection prend 1,09 ms en médiane. Le pic d'empreinte baisse de 721 Mo (5,87 %). Le rapport de 30,1 entre les temps médians au premier texte est très sensible aux deux mesures courtes, qui varient du simple au double. Le débit de préremplissage en tokens par seconde est plus faible sur le prompt court. Le gain vient de la réduction de la charge.

## README, moteur résident

[Résultats bruts](resident.json) pour la question sur le port du serveur dans le README. Les dix réponses donnent 8000, quatre tokens et la même empreinte de sortie `9fecb9be7bf4fa1d`. Les deux chauffes sont exclues des médianes.

| Mesure | Complet A | Sélection B |
|---|---:|---:|
| Tokens évalués | 6 068 | 202 |
| Premier texte client, min–max (s) | 9,137–9,828 | 0,505–0,524 |
| Premier texte client médian (s) | 9,360 | 0,522 |
| TTFT moteur médian (s) | 9,359 | 0,520 |
| Préremplissage médian (s) | 9,356 | 0,519 |
| Décodage médian (s) | 0,118 | 0,108 |
| Durée client médiane (s) | 9,478 | 0,630 |

Pour ce contrôle, le pilote a appelé `connect` une fois et `Client.ask` sur le cas `readme` de `questions()` dans [le banc](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/benchmarks/eval_prompt_selection.py). Chauffe AB, puis BAAB et ABBA, avec `full=True` pour A, `False` pour B, budget 24 et délai 120 s. Préparation B médiane 1,48 ms incluse. Les pics mémoire d'un même processus sont cumulatifs. Le chiffre de 721 Mo du registre ne s'applique donc pas à ce scénario.

## Conditions et portée

- Mac M5, 24 Gio, macOS 27.2, batterie, économie désactivée. Swap système de 3 717 à 3 701 Mio pendant le pilote, puis 3 685 à 3 669 Mio en résident. Pas de second moteur détecté au démarrage. Conditions thermiques non contrôlées.
- Trellis 2.0.65 installé, `runtime-info` indiquant `03b3c6fb2aac-dirty`, MLX/chat release, SHA-256 `ff1e8a73455151a073af1fc04f3c2934bd20ff175acf8c87f1e8954fb0ca8b9f`. Mia-AiLab/Qwen4-35B-A3B-EXL3-v2-12GB à `9dbd905998147feb5f9ffb3bb1f794cbd6d842a1`.
- Python 3.12.16, sources locales sur `7e4cbf879baec926b95f556956c433491c157bcd`. Sélecteur SHA-256 `cd9e7836b0b9e258db0deae041c080b84a83b0d65fcfd8463818669bdfa789b7`. README testé SHA-256 `32f7a0997f922239759cfe3c0488627bddfd7a72bf16d7e00b659930ae880e63`. Commandes et historique dans [la fiche de recherche Qwen4](../../research/2026-12-13/qwen4-photon-et-selection.md).
- Génération gloutonne, température 0, top-k 1, pénalité 1, réflexion et MTP désactivés, `reuse_prompt_cache=false`, `MLXL3_QWEN4_PREFIX_STORE=0`. Aucun token de prompt repris du cache. Les résultats ne prédisent pas le gain avec un préfixe déjà en cache.
