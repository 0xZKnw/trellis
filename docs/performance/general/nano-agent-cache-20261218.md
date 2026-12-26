# Nano 95B : réutilisation du préfixe en mode Agent

## Débit réellement observé dans Desktop

**La cible de 20 tok/s reste ouverte pour les tours longs avec outils.** Les huit tours Nano Agent enregistrés dans le Lab local vont de 13,51 à 19,19 tok/s, avec une médiane de 17,27. Tous utilisent l’horloge du moteur. Les deux tours avec outils donnent 13,99 tok/s pour 1 101 sorties sur le moteur 3.0.0 et **16,59 tok/s pour 2 822 sorties sur le moteur 3.0.1**. Le moteur 3.0.1 géré par Desktop a la même empreinte que la référence A ci-dessous. Les six autres tours ont produit 16 à 117 tokens sans outil, avec des réglages différents. Ces données ne permettent pas d’isoler la cause de l’écart. Ni le test à température zéro ni le rejeu limité à 192 tokens ne mesurent un tour comparable à celui de la capture.

## Lecture de la capture

Les 61,4 % correspondent à 67 968 tokens repris sur 110 716 entrées **cumulées**. Les 44 361 tokens de contexte décrivent seulement le dernier appel avec sa sortie. Le moteur a traité 42 748 entrées et produit 2 822 tokens en tout. [Rune calcule le débit](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/apps/MLXL3Rune/src/pi.rs#L624) en excluant le premier token de chaque appel. À 16,59 tok/s, un intervalle prend 60,28 ms. L’objectif de 20 tok/s demande 50 ms.

Si le contexte part à froid et croît uniquement par ajout, même en réutilisant toutes les sorties, il reste au moins 44 361 − 2 822 = 41 539 entrées inédites à traiter. Dans cette hypothèse, il reste au plus 1 209 entrées à économiser, soit 1,09 point de cache. C’est une estimation conditionnelle : les compteurs seuls ne permettent pas de reconstituer les préfixes exacts. La lecture de fichiers apporte de nouvelles données qui doivent entrer dans le calcul.

## Différences entre le test Agent et la fenêtre

**Mise à jour du 19 décembre — Desktop Rune, essai 59.** La description qui suit concerne l’ancienne boucle de sauvegarde. Les résultats en fenêtre et les limites du correctif sont consignés dans [Nano en fenêtre et en chat direct](nano-desktop-20261219.md).

Le test Agent de l’essai 55c lance pi, le serveur local et le moteur. Il lit les événements et appelle `State::apply` et `pi_tick` dans une boucle sans fenêtre. Il ne rend pas les messages et n’exécute pas la boucle [`poll`](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/apps/MLXL3Rune/src/main.rs#L2367) de Desktop. Dans la fenêtre, chaque fragment affiché marque l’historique comme modifié. À partir d’une seconde après la première modification, `poll` appelle `save_now` sur le fil de l’interface.

[`store::save`](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/apps/MLXL3Rune/src/store.rs#L319) valide l’espace de travail, sérialise l’ensemble, calcule l’empreinte et remplace le fichier si son contenu a changé. La sauvegarde comprend une synchronisation du fichier temporaire avant son renommage. Pour un historique de 19,6 Mo, une écriture complète par seconde de flux continu représenterait environ 1,18 Go de données logiques par minute. La fréquence effective dépend de l’arrivée des fragments et des réveils de la fenêtre. La quantité réellement écrite sur le SSD n’est pas connue. Le moteur tourne dans un processus distinct : une pause du fil de l’interface ne se traduit pas automatiquement par la même durée de pause du décodage.

## Deux changements indépendants

- Le bridge conserve le dernier bloc complet et, quand le préremplissage passe par la frontière de 2 048 tokens en contexte long, un second point de reprise. Le modèle compare les identifiants du préfixe complet et le mode d’attention. Il choisit le point le plus long qui correspond. Une divergence dans les 2 048 premiers tokens invalide les deux. Les blocs incomplets, la fin du prompt et la génération sont recalculés. Le cache reste local au modèle en mémoire.
- Avec `MLXL3_NEMO_PIPELINE=warm`, le décodeur groupé à 32 places reprend jusqu’à 32 paires de poids déjà chargées par couche routée en fin de préremplissage. Les poids sont transmis par référence aux buffers MLX dans la limite du budget de la couche, puis libérés avec la requête. Le profil utilise les lectures concurrentes de [l’essai 53](nano-agent-ar-20261218.md). Le réglage automatique reste inchangé.

## Mesures sur M5, 24 Gio, secteur

MLX 0.32.2, Nano 95B A7B Preview EXL3 MCG 2,045 bits, révision Henk0o `9ae5d759dc913e1477eb2f6b006c8bad473cc962`. Budget moteur 12 Go, contexte 131 072, DSA FP8, sans MTP. Référence A : moteur 3.0.1 `04cf650e8105`, réglages par défaut. W : moteur local `90b2768f5b5d` modifié, `MLXL3_NEMO_DECODE=32`, `MLXL3_NEMO_PIPELINE=warm`, `MLXL3_NEMO_DENSE=both`, `MLXL3_NEMO_GDP=1`, `MLXL3_NEMO_EXPERT_ROTATIONS=1`.

### Agent avec lecture et modification d’un fichier jetable

Un passage du [test d’intégration de Rune](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/apps/MLXL3Rune/src/pi_tests.rs#L666) avec pi de Desktop 3.0.4, température zéro. Le dernier tour désactive la réflexion. Le contrôle historique est la configuration concurrente de l’essai 54. Les textes, réflexions et résultats attendus des outils concordent. Les durées de deux sessions séparées ne suffisent pas à attribuer un gain au profil.

| Tour | Entrées cumulées du tour | Reprises contrôle → W | Sorties | W, tok/s |
|---|---:|---:|---:|---:|
| Premier message | 5 605 | 0 → 0 | 206 | 21,49 |
| Suite | 5 823 | 5 504 → 5 504 | 260 | 22,08 |
| Lecture | 12 292 | 11 776 → 11 776 | 102 | 20,59 |
| Modification | 12 630 | 12 288 → 12 288 | 215 | 20,42 |
| Changement d’effort | 5 864 | 0 → 2 048 | 1 | — |

La réutilisation passe de **70,04 % à 74,89 %**. Le gain vient entièrement du changement d’effort. Le débit agrégé de W est de **21,25 tok/s** sur 777 intervalles. Le dernier tour n’a qu’une sortie et aucun intervalle. Les cinq tours durent 102,10 s au total. La session initiale comportait 13 appels d’outils et un contexte bien plus long.

### Rejeu court sur le bridge

Ordre A, W, W, A. Après une chauffe de 3 772 entrées et 48 sorties par processus, trois appels de 3 927 entrées et 96 sorties, dont 3 712 puis 3 840 et 3 840 tokens repris. Température 1, graine 37, effort high, min-p 0,005, top-k 0, top-p et répétition 1. Les fragments et fins concordent. Les deux moteurs dépassent déjà 20 tok/s. L’écart de débit et la différence de durée sont trop faibles pour conclure à une accélération.

| Mesure hors chauffe | A | W |
|---|---:|---:|
| Débit agrégé, 6 appels (tok/s) | 21,420 | 21,565 |
| Durée moyenne des trois appels (s) | 19,396 | 19,337 |
| Pic processus, chauffe comprise (Go) | 6,625 | 6,955 |
| Pic MLX, chauffe comprise (Go) | 6,010 | 6,130 |

Les pics processus et MLX se recouvrent. Les mesures comparent deux configurations complètes. Elles ne séparent pas le coût de l’instantané, les lectures concurrentes et l’amorçage du cache des experts.

### Rejeu à 42 529 tokens d’entrée

Après la même chauffe, le résultat d’outil de l’essai 53 est précédé de 25 393 tokens de code Rust du dépôt. Chaque processus reçoit trois fois cette entrée. Le premier appel long traite 38 817 nouveaux tokens. Les deux suivants en traitent seulement 33 chacun. Les trois sorties s’arrêtent à la limite de 192 tokens pendant la réflexion, avant une réponse finale. Le texte, les phases, les compteurs d’entrée et de sortie et les motifs d’arrêt concordent sur les six appels longs.

| Mesure | A | W |
|---|---:|---:|
| Décodage avec 3 712 tokens repris (tok/s) | 22,03 | 21,63 |
| Décodage avec 42 496 tokens repris (tok/s) | 22,31 / 22,29 | 21,91 / 21,88 |
| Débit agrégé sur 573 intervalles (tok/s) | 22,21 | 21,81 |
| Temps avant le premier token, première lecture (s) | 235,03 | 234,17 |
| Temps avant le premier token, répétitions (s) | 1,25 / 1,25 | 1,29 / 1,28 |
| Pic processus / pic MLX (Go) | 6,918 / 6,350 | 7,254 / 6,474 |

Un processus par réglage, A puis W. Le moteur de référence dépasse déjà 20 tok/s ici. W est légèrement plus lent sur les trois décodages et demande environ 336 Mo de plus au pic du processus. Le premier appel long dure 243,73 s avec A et 243,03 s avec W, dont plus de 96 % avant le premier token. Les répétitions bénéficient du dernier point de reprise qui existait déjà. On ne peut pas attribuer leur faible latence au nouveau point de secours. Ce diagnostic ne reproduit ni les 13 outils ni la génération complète de la capture.

## Contrôles et reproductibilité

Le test de branche du bridge passe de 0 à 2 048 tokens repris sur 2 326, avec la même réponse à froid, à l’identique et après modification. Le contrôle numérique distinct sur 2 320 entrées compare les bits de 262 144 logits, de 32 états GDP et de huit pages DSA décodées de 2 304 × 640 éléments. Le test du décodeur compare 64 vecteurs complets de logits finis. Les tests à d’autres longueurs portent sur les flux émis.

Le [journal, essai 55](../../research/2026-12-18/nano-agent-et-prefixe-partage.md#nemochonk-20261218-55--nano-en-agent-préfixe-partagé-et-cible-réelle-de-20-toks) conserve les commandes, les essais en échec et les limites de vérification. Les empreintes et données privées restent locales dans `build/nano55/` (`identity`, `conditions`, `run.sh`, `W.agent`, `pilot.in`, `{A1,W1,W2,A2}.{out,err,json}`, `long.in`, `{A,W}.{long,checked}`). Aucune installation ni publication.
