# Trellis 3.1.2 sur Mac M5 · bilan du 27 décembre 2026

Ce bilan concerne les essais sur la base de la version 3.1.2 et le paquet local de fin de campagne. La [qualification de la version 3.1.3](desktop-engine-313.md) identifie les fichiers de diffusion et les vérifications faites après le changement de version.

**Le préfill progresse sur les quatre familles. Les gains de décodage les plus élevés apparaissent quand le brouillon prédit plusieurs tokens de suite.** Pour un texte difficile à prédire, l’acceptation baisse et l’assistant peut coûter du temps. La capacité, les poids et la longueur de sortie sont maintenus à l’identique dans chaque comparaison. Le travail porte entièrement sur Blood et Metal natif. Qwen4 est la version normale.

| Modèle | Préfill de référence → paquet, t/s | Décodage de référence → paquet, t/s | Réglage conseillé sur ce Mac |
|---|---:|---:|---|
| LFM3 v2, 5 bpw | 2 185 → 2 829, +29,5 % sur 512 tokens en AR | 167 → 215, +29 % sur code à largeur 4 | DFlash2 ×3 en usage mixte, ×4 pour le code répétitif |
| Qwen4 35B-A3B v3, 12 GB | 283 → 349, +23,5 % sur 523 tokens en MTP ×1 | 38,5 → 41,6, +8 % en MTP ×1 sur texte | MTP ×1 en conversation, ×3 pour le code. L’adaptation réduit le nombre de propositions en tirage quand le taux d’acceptation baisse. |
| Mistral 5 Nano 95B-A7B, 2,12 bpw | 86 → 110, +28 % sur 324 tokens en MTP ×2 | 21,9 → 25,6 sur le même code. 9,2 → 21,9 sur un récit dont l’ancienne vérification ralentissait la génération. | MTP ×2 pour le texte prévisible et court. Conserver le cache du mode ordinaire sur les longues conversations Pi avec outils. |
| Muse Glimmer 1.5 30B, 3 bpw | 138 → 193, +39,6 % sur 650 tokens en AR | 7,35 → 21,24 sur une fonction, 7,28 → 15,41 sur une réponse en français | Assistant Muse ×7 pour le texte échantillonné, ×15 en glouton |

Le décodage Muse ci-dessus compare les deux modes du **même moteur empaqueté**, avec et sans assistant. Les autres comparaisons du tableau opposent la référence et le paquet à mode identique. Pour Nano, 9,2 t/s décrit l’ancien MTP ×2 sur un récit, pas le décodage ordinaire. Le premier token du second tour de Nano arrive en 0,85 s au lieu de 12,57 s sur le scénario qui réutilise 896 tokens. Ce dernier contrôle a été effectué sur la première composition B.

Le moteur en mode ordinaire de LFM3 et de Muse conserve presque le même débit de sortie. L’application réduit les rendus et limite l’écart mesuré avec le terminal à quelques pour cent en moyenne sur les tours chauds, dans l’essai hors écran décrit plus bas. Les mesures ne portent pas sur la consommation électrique.

## Comment utiliser la version locale

Ouvrir `desktop/dist/Trellis Desktop.app` dans le worktree `mix-stq1_0-m5-20261227`. Dans les réglages des modèles, sélectionner l’assistant compatible pour LFM3 ou Muse. Pour Qwen4 et Nano, utiliser la tête MTP intégrée. Les préférences déjà enregistrées sont conservées. Aucun poids n’a été ajouté au paquet. Les différentes familles ne prennent pas toutes en charge les mêmes combinaisons. Voir le [guide du bureau](../../../desktop/README.md) et les [options CLI](../../CLI.md).

Trois versions ont été comparées. **A** est le moteur Blood de départ. **B** est l’assemblage intermédiaire de F1, qualifié en F2 et F3. **C** est le moteur de l’application locale signée, incluant les dernières modifications de classement, MTP et modèles auxiliaires. Le [journal détaillé](blood-m5.md) conserve les hypothèses, les résultats négatifs et les commandes. Les sources de référence sont regroupées dans la section sur les choix d’intégration.

## Résultats sur l’exécutable de l’app

Comparaison A → C via le bridge du moteur signé, sans coût graphique. Deux paires d’ordres opposés par charge, avec chauffe sur secteur, Apple M5 24 Go, macOS 27.2. Le tableau donne les médianes de chaque version et les variations médianes appariées. Unités en tokens par seconde, millisecondes et Mio d’empreinte physique du processus. Le TTFT est le délai avant le premier token. Le tour entier exclut le chargement du modèle. La pression de niveau 2 est signalée par †. Les bornes de dispersion figurent en fin de rapport.

AR désigne le décodage sans assistant. Les modes indiqués par une flèche changent de stratégie entre A et C. Température 0,65 en tirage LFM3 et Qwen4, 0,7 sur Muse avec assistant. Les autres lignes sont en glouton. Top-k 40, top-p 1, pénalités neutres et graine 42. Contexte 2 048, sauf LFM3 AR à 8 192. Une tête compacte locale identique est fournie au MTP de Qwen4.

### LFM3

| Mode | Cas, entrée / sortie | Préfill (t/s) | Décodage (t/s) | TTFT (ms) | Tour (ms) | Pic (Mio) |
|---|---|---:|---:|---:|---:|---:|
| [AR](data/f6-l-ar.jsonl) | texte 512/128 | 2184,5 → 2828,6 (+29,5 %) | 100,2 → 100,5 (+0,2 %) | 235 → 182 | 1502 → 1446 | 2434 → 2402 |
| [AR](data/f6-l-ar.jsonl) | texte 4096/12 | 1978,3 → 2484,0 (+25,6 %) | 77,8 → 80,3 (+3,3 %) | 2075 → 1654 | 2217 → 1791 | 2434 → 2402 |
| [DFlash2 ×4](data/f6-l-d4.jsonl) | texte 512/128 | 2031,3 → 2582,2 (+27,1 %) | 90,3 → 115,6 (+28,0 %) | 253 → 199 | 1659 → 1297 | 2896 → 2866 |
| [DFlash2 ×4](data/f6-l-d4.jsonl) | code 516/128 | 1953,6 → 2442,3 (+25,0 %) | 167,0 → 215,4 (+29,0 %) | 265 → 212 | 1025 → 801 | 2896 → 2866 |
| [AR → DFlash2 ×3](data/f6-l-s3.jsonl) | récit 33/96 | 1247,2 → 1185,8 (−4,9 %) | 77,6 → 86,1 (+10,9 %) | 27 → 28 | 1251 → 1131 | 2288 → 2866 |
| [AR → DFlash2 ×3](data/f6-l-s3.jsonl) | code 516/128 | 2080,0 → 2429,5 (+16,8 %) | 76,6 → 163,9 (+113,9 %) | 249 → 213 | 1906 → 988 | 2290 → 2866 |

### Qwen4

| Mode | Cas, entrée / sortie | Préfill (t/s) | Décodage (t/s) | TTFT (ms) | Tour (ms) | Pic (Mio) |
|---|---|---:|---:|---:|---:|---:|
| [MTP ×1](data/f6-q-m1.jsonl) | texte 523/64 | 282,6 → 348,9 (+23,5 %) | 38,5 → 41,6 (+8,0 %) | 1856 → 1504 | 3493 → 3020 | 11906 → 11872 |
| [MTP ×1](data/f6-q-m1.jsonl) | code 1319/32 | 271,8 → 334,3 (+23,0 %) | 44,9 → 48,6 (+8,2 %) | 4858 → 3951 | 5549 → 4589 | 11906 → 11873 |
| [AR → MTP ×3](data/f6-q-s3.jsonl) | récit 48/96 | 261,5 → 296,7 (+13,4 %) | 36,4 → 38,3 (+5,2 %) | 188 → 166 | 2799 → 2649 | 11174 → 11872 |
| [AR → MTP ×3](data/f6-q-s3.jsonl) | Python 39/96 | 229,2 → 262,5 (+14,5 %) | 36,6 → 44,9 (+22,9 %) | 175 → 153 | 2772 → 2267 | 11174 → 11872 |
| [AR → MTP ×3](data/f6-q-s3.jsonl) | code 527/128 | 316,5 → 348,8 (+10,2 %) | 36,1 → 56,9 (+57,5 %) | 1670 → 1515 | 5185 → 3747 | 11174 → 11873 |

### Mistral Nano

| Mode | Cas, entrée / sortie | Préfill (t/s) | Décodage (t/s) | TTFT (ms) | Tour (ms) | Pic (Mio) |
|---|---|---:|---:|---:|---:|---:|
| [MTP ×2](data/f6-n-m2.jsonl) | texte 204/64 | 65,4 → 79,2 (+21,1 %) | 11,2 → 22,8 (+103,8 %) | 3120 → 2577 | 8762 → 5345 | 13019 → 13034 |
| [MTP ×2](data/f6-n-m2.jsonl) | code 324/64 | 86,0 → 110,1 (+28,0 %) | 21,9 → 25,6 (+17,1 %) | 3769 → 2944 | 6651 → 5405 | 13019 → 13034 |
| [MTP ×2](data/f6-n-m2.jsonl) | récit 39/64 | 54,5 → 63,5 (+16,7 %) | 9,2 → 21,9 (+138,9 %) | 718 → 615 | 7577 → 3487 | 13019 → 13035 |

### Muse

| Mode | Cas, entrée / sortie | Préfill (t/s) | Décodage (t/s) | TTFT (ms) | Tour (ms) | Pic (Mio) |
|---|---|---:|---:|---:|---:|---:|
| [AR](data/f6-m-ar.jsonl) | texte 650/32 | 138,4 → 193,3 (+39,6 %) | 7,3 → 7,4 (+0,3 %) | 4696 → 3363 | 8918 → 7571 | 10275 → 10257 |
| [AR → DFlash2 ×7](data/f6-m-s7.jsonl) | texte 412/64 | 140,1 → 197,5 (+40,9 %) | 7,5 → 28,5 (+278,6 %) | 2941 → 2087 | 11301 → 4295 | 10275 → 11675 |
| [AR → DFlash2 ×7](data/f6-m-s7.jsonl) | code 658/64 | 138,4 → 194,8 (+40,8 %) | 7,5 → 28,3 (+276,9 %) | 4754 → 3378 | 13152 → 5606 | 10275 → 11675 |

### Contrôles sur le paquet C

Les [scores en CLI](data/logits.txt) sont identiques à A sur les sorties de 128 000, 248 320, 262 144 et 202 048 scores respectivement pour LFM3, Qwen4, Nano et Muse. Les tests de générations avec modèles réels couvrent [36 cas et le cache LFM3](data/pack-lfm-accel.txt), [12 cas et le cache Qwen4](data/pack-q-accel.txt) et [15 cas Nano](data/packaged-auto.txt). Pour Muse, le [test de conversation du paquet](data/f6-real-muse.jsonl) contrôle les deux modes à température 0,7. Les 342 tokens de réponse sont identiques. Chaque ligne ici correspond à un seul passage par mode, pression 1.

| Requête Muse | Sortie | Décodage sans assistant → ×7 | Durée sans assistant → ×7 |
|---|---:|---:|---:|
| Code | 101 | 7,35 → 21,24 t/s | 14,55 → 5,64 s |
| Français | 70 | 7,28 → 15,41 t/s | 10,43 → 5,42 s |
| Suite en français, 182 tokens réutilisés | 171 | 7,20 → 13,01 t/s | 23,88 → 13,33 s |

Les trois contrôles complémentaires sur C donnent les mêmes fichiers et pixels pour [le SVG, y compris après annulation](data/f6-svg.jsonl) et [l’image 512 × 512](data/f6-image.jsonl), ainsi que les mêmes vecteurs et classements du [corpus bilingue](data/f6-bilingual.jsonl).

## Changements retenus après la première comparaison

La composition C reprend B plus le classement Metal P1b, la gestion Q7b des propositions de Qwen4 et les trois optimisations des modèles complémentaires. Entre les versions des sondes de l’app, D6 précise le statut d’un moteur qui s’arrête. Le détail des fichiers figure dans [l’inventaire F6](data/f6-sources.txt).

### Qwen4 et les propositions peu fiables

Avec le MTP, le premier token vérifié met à jour la tête, les autres utilisent une zone temporaire déjà réservée. Cette organisation supprime jusqu’à trois copies bloquantes par cycle. Sur le cas de code long mesuré en Q7a, on passe de 141 à 114 commandes pour les mêmes 20 884 dispatches. En mode échantillonné, le plafond passe à une proposition si moins de 75 % des emplacements proposés ont été acceptés après au moins quatre blocs. Les compteurs repartent à zéro à la requête suivante. La recherche d’une suite déjà présente dans le prompt reste disponible.

- [À profondeur 3 et capacité 2 048](data/q7-three.jsonl), le récit passe de 32,24 à 38,44 t/s et Python de 42,08 à 45,02 t/s. [À profondeur 2](data/q7-two.jsonl), les écarts appariés atteignent respectivement +12,27 % et +7,24 %. Ces comparaisons opposent B au prototype Q7b à profondeur identique.
- [À capacité 8 192](data/q7-long-s.jsonl), le code passe de 36,61 t/s en AR à 56,77 en MTP ×3. Le récit reste plus rapide en AR, 36,64 contre 35,16 t/s. Les sorties sont comparées à capacité identique. Un changement de capacité modifie le chemin numérique et a effectivement modifié le texte d’un récit dans les deux versions.
- [Oracles des cycles](data/q7-cycles.txt). L’état validé du tronc, les clés et valeurs de la tête, les scores, les tirages et la continuation ont été contrôlés après acceptations et refus, y compris au franchissement de groupes de quatre. Le registre de test final couvre 56 lignes de 248 320 scores à capacité 8 192.

### Coût du classement des tokens

Le chemin top-k trie d’abord dans des registres SIMD, puis combine les listes par rang. Les égalités de score donnent priorité au plus petit identifiant. Le [microbenchmark](data/p1-micro.txt) pour 40 résultats sur 128 000 scores LFM3 passe de 181 à 105 µs. Sur 202 048 scores Muse, il passe de 244 à 145 µs.

[Sur LFM3 ×3](data/p1b-d3.jsonl), le gain en génération est de 2,96 à 3,12 % selon le cas. [En AR](data/p1b-ar.jsonl), les résultats sont dispersés. [Sur Muse ×7](data/p1b-d7.jsonl), les variations de −0,69 et −0,55 % restent indécises sous pression mémoire. Les pénalités qui exigent un calcul sur le vocabulaire entier conservent le chemin de référence. Ces chiffres comparent les composants à B et ne s’ajoutent pas aux gains de C.

## Modèles complémentaires

Le parcours de diffusion n’émet pas de tokens de texte. On y mesure le temps par image et la qualité des intermédiaires. Pour SVG, le débit est le nombre de tokens du document divisé par la durée de décodage. Pour les embeddings, les durées couvrent l’aller-retour avec le moteur déjà chargé.

| Parcours et référence | Mesure locale avant → après | Ce qui a été comparé |
|---|---|---|
| [Unlimited-SVG EXL3 8 bpw](data/s2a-pairs.jsonl), A → S2a | Même icône de 210 tokens, deuxième lancement 10,29 → 8,14 s, décodage 45,35 → 70,49 t/s | [18 lignes](data/svg-checks.txt) et 12 couches, 2 327 040 scores et 268 001 280 octets de cache actif, fichier et pixels. Deux passages par variante, départ et relance. |
| [Qwen-Image 2.1 Turbo 4 bits](data/i1a-pairs.jsonl), B → I1a | 512 × 512, 8 étapes, 24,39 → 23,58 s en moyenne. Étapes 2 à 8 en 16,56 → 15,73 s | 1 048 576 valeurs exactes de prédiction du bruit et de latent sur le contrôle par étape. Quatre PNG et rendus BGRA identiques, deux paires. |
| [LFM2.5 Embedding 350M](data/e1a-pairs.jsonl), B → E1a | 1, 4 et 8 textes longs en 34,67 → 31,90 ms, 141,33 → 127,35 ms et 245,44 → 223,21 ms | 4 paires, 76 réponses identiques, [192 vecteurs bilingues et 256 décisions](data/e1a-bilingual-r1.jsonl). Écarts sur textes courts trop faibles pour conclure. |

Le routeur SVG conserve l’ordre des additions et réutilise les clés et valeurs des requêtes CLIP voisines. Le décodeur attend le GPU lorsqu’une décision du CPU en dépend. Les traces montrent 5 961 → 3 122 commandes pour les mêmes 288 490 dispatches. Le débruiteur traite les blocs K128 avec quatre groupes SIMD. Les embeddings partagent les données des deux têtes d’attention qui lisent les mêmes clés et valeurs. Les trois mesures ont atteint au plus le niveau de pression 1. La taille du corpus ne permet pas de généraliser les gains à toutes les images ou longueurs.

## Mesures détaillées sur le premier assemblage A → B

Les deux versions tournent en release sur le même Apple M5, 24 Go, macOS 27.2, sur secteur. Le moteur A correspond à [5e4273a](https://github.com/0xZKnw/trellis/commit/5e4273ac9b8717257ea4550ffe69a818df7a9145). Le moteur B est la composition locale F1. [Références et dépendances](data/reference.txt), [empreintes des builds](data/builds.txt) et [état des sources du moteur](data/combo1-source.txt). Les chemins privés des outils de vérification ont été abrégés en `$HOME` et `$TMPDIR` dans les données texte.

- [Banc de production](../../../tools/inference/bench_trellis.py) en mode bridge, une instance à la fois, un échauffement par bras, ordres successifs AB et BA, seed 42. Aucune réutilisation de préfixe pour ces tableaux. Capacité de 2 048 tokens, sauf LFM3 en mode ordinaire à 8 192. Température nulle sauf Muse AR → ×7 à 0,7 et Nano AR → ×2 à 0,6. Top-k 40, top-p 1 et pénalités neutres. Même charge et même réglage de tirage dans chaque paire.
- 112 paires avec des signatures de génération identiques, sur les quatre familles. Les valeurs sont des médianes par bras. Les pourcentages sont les médianes des écarts au sein de chaque paire, ce qui explique les petits écarts avec le rapport des médianes. La dispersion figure à la fin de ce rapport. Les gains des composants ne s’additionnent pas.
- AR désigne le décodage ordinaire sans spéculation. DFlash2 utilise un assistant distinct. MTP utilise la tête intégrée au modèle. Une flèche dans la colonne du mode signale un changement explicite entre les deux bras. Les prompts avec remplissage synthétique peuvent favoriser la spéculation. Les résultats sur texte libre figurent à part.
- **TTFT** mesure le délai du moteur avant le premier token. **Tour** mesure le délai du client bridge, hors chargement du modèle. **Pic** désigne l’empreinte physique du processus d’inférence, distincte du RSS et des allocations de tampons Metal. Tous les débits sont exprimés en tokens par seconde.
- **†** signale un niveau de pression mémoire de 2 sur au moins un processus, échauffement compris. Ces chiffres sont indicatifs. [Deux paires supplémentaires sur Qwen4 MTP ×1](data/f2-q-m1r.jsonl) sans alerte avec [tête compacte contrôlée](data/f2-q-m1r-ready.txt) confirment les écarts. Le préfill passe de 282,9 à 350,9 t/s sur le texte et de 271,6 à 335,2 sur le code. Le décodage passe de 38,5 à 41,7 et de 44,8 à 48,8 t/s.

### LFM3

| Mode | Cas, entrée / sortie | Préfill (t/s) | Décodage (t/s) | TTFT (ms) | Tour (ms) | Pic (Mio) |
|---|---|---:|---:|---:|---:|---:|
| [AR](data/f2-l-ar.jsonl) | texte 512/128 | 2187,9 → 2835,9 (+29,6 %) | 101,2 → 100,9 (−0,3 %) | 235 → 181 | 1490 → 1440 | 2434 → 2432 |
| [AR](data/f2-l-ar.jsonl) | code 516/128 | 2112,1 → 2701,6 (+27,9 %) | 101,1 → 101,2 (+0,2 %) | 245 → 192 | 1502 → 1447 | 2434 → 2432 |
| [AR](data/f2-l-ar.jsonl) | texte 4096/12 | 1983,8 → 2501,4 (+26,1 %) | 80,6 → 80,6 (+0,0 %) | 2069 → 1642 | 2206 → 1779 | 2434 → 2432 |
| [DFlash2 ×3](data/f2-l-d3.jsonl) | texte 512/128 | 2034,4 → 2589,3 (+27,2 %) | 120,6 → 122,7 (+2,0 %) | 252 → 198 | 1306 → 1233 | 2896 → 2896 |
| [DFlash2 ×3](data/f2-l-d3.jsonl) | code 516/128 | 1962,8 → 2466,5 (+25,7 %) | 189,7 → 192,7 (+1,6 %) | 264 → 210 | 933 → 869 | 2896 → 2896 |
| [DFlash2 ×4](data/f2-l-d4.jsonl) | texte 512/128 | 2034,6 → 2589,5 (+27,3 %) | 90,3 → 116,0 (+28,5 %) | 252 → 198 | 1659 → 1293 | 2896 → 2896 |
| [DFlash2 ×4](data/f2-l-d4.jsonl) | code 516/128 | 1940,7 → 2431,8 (+25,3 %) | 167,0 → 215,3 (+28,9 %) | 267 → 213 | 1028 → 803 | 2896 → 2896 |

### Qwen4

| Mode | Cas, entrée / sortie | Préfill (t/s) | Décodage (t/s) | TTFT (ms) | Tour (ms) | Pic (Mio) |
|---|---|---:|---:|---:|---:|---:|
| [AR](data/f2-q-ar.jsonl) | texte 523/64 | 317,4 → 362,4 (+14,1 %) | 36,3 → 36,7 (+0,8 %) | 1653 → 1449 | 3389 → 3168 | 11173 → 11173 |
| [AR](data/f2-q-ar.jsonl) | code 1319/32 | 306,3 → 346,2 (+13,0 %) | 35,7 → 35,8 (+0,3 %) | 4312 → 3815 | 5180 → 4680 | 11173 → 11173 |
| [MTP ×1](data/f2-q-m1.jsonl) † | texte 523/64 | 282,2 → 349,5 (+23,8 %) | 38,6 → 41,7 (+8,0 %) | 1859 → 1501 | 3491 → 3015 | 11906 → 11905 |
| [MTP ×1](data/f2-q-m1.jsonl) † | code 1319/32 | 271,8 → 334,0 (+23,0 %) | 44,7 → 48,4 (+8,1 %) | 4859 → 3954 | 5552 → 4595 | 11907 → 11905 |
| [MTP ×2](data/f2-q-m2.jsonl) | texte 523/64 | 282,8 → 350,3 (+23,9 %) | 35,6 → 37,5 (+5,4 %) | 1854 → 1497 | 3623 → 3175 | 11906 → 11905 |
| [MTP ×2](data/f2-q-m2.jsonl) | code 1319/32 | 271,7 → 333,4 (+22,7 %) | 50,3 → 52,5 (+4,4 %) | 4860 → 3961 | 5476 → 4551 | 11906 → 11905 |

### Muse

| Mode | Cas, entrée / sortie | Préfill (t/s) | Décodage (t/s) | TTFT (ms) | Tour (ms) | Pic (Mio) |
|---|---|---:|---:|---:|---:|---:|
| [AR](data/f2-m-ar.jsonl) | texte 650/32 | 144,3 → 200,6 (+39,9 %) | 7,6 → 7,6 (+0,1 %) | 4506 → 3242 | 8611 → 7345 | 10275 → 10286 |
| [AR](data/f2-m-ar.jsonl) | code 1449/24 | 136,3 → 186,8 (+38,1 %) | 7,4 → 7,4 (+0,0 %) | 10628 → 7759 | 13725 → 10859 | 10276 → 10286 |
| [DFlash2 ×15](data/f2-m-d15.jsonl) † | texte 650/32 | 144,2 → 203,0 (+40,6 %) | 49,8 → 55,1 (+10,2 %) | 4508 → 3202 | 5133 → 3763 | 11679 → 11704 |
| [DFlash2 ×15](data/f2-m-d15.jsonl) † | code 1449/24 | 136,5 → 189,0 (+38,6 %) | 52,0 → 56,7 (+9,0 %) | 10617 → 7668 | 11060 → 8074 | 11679 → 11704 |
| [AR → DFlash2 ×7](data/f2-m-s7.jsonl) † | texte 412/64 | 142,9 → 201,0 (+40,7 %) | 7,6 → 28,6 (+276,9 %) | 2885 → 2050 | 11187 → 4252 | 10275 → 11704 |
| [AR → DFlash2 ×7](data/f2-m-s7.jsonl) † | code 658/64 | 141,4 → 198,2 (+40,1 %) | 7,5 → 28,3 (+275,5 %) | 4652 → 3320 | 13001 → 5544 | 10275 → 11704 |

### Mistral Nano

| Mode | Cas, entrée / sortie | Préfill (t/s) | Décodage (t/s) | TTFT (ms) | Tour (ms) | Pic (Mio) |
|---|---|---:|---:|---:|---:|---:|
| [AR](data/f2-n-ar.jsonl) | texte 124/16 | 57,0 → 66,7 (+17,4 %) | 24,0 → 23,8 (−0,8 %) | 2176 → 1861 | 2801 → 2491 | 12911 → 12927 |
| [AR](data/f2-n-ar.jsonl) | texte 514/32 | 99,0 → 127,3 (+28,2 %) | 23,9 → 24,2 (+1,1 %) | 5192 → 4040 | 6484 → 5318 | 12911 → 12927 |
| [MTP ×1](data/f2-n-m1.jsonl) | texte 204/64 | 65,3 → 80,0 (+22,6 %) | 13,5 → 23,0 (+70,7 %) | 3127 → 2552 | 7799 → 5289 | 13019 → 13035 |
| [MTP ×1](data/f2-n-m1.jsonl) | code 324/64 | 86,4 → 110,5 (+27,9 %) | 20,3 → 22,7 (+11,7 %) | 3754 → 2934 | 6854 → 5709 | 13019 → 13035 |
| [MTP ×1](data/f2-n-m1.jsonl) | suite 35/64 | 52,8 → 60,7 (+15,0 %) | 24,5 → 27,8 (+13,4 %) | 665 → 578 | 3232 → 2842 | 13019 → 13035 |
| [MTP ×1](data/f2-n-m1.jsonl) | récit 39/64 | 55,9 → 64,1 (+14,7 %) | 11,0 → 22,5 (+104,4 %) | 699 → 610 | 6422 → 3410 | 13019 → 13035 |
| [MTP ×2](data/f2-n-m2.jsonl) | texte 204/64 | 65,1 → 80,0 (+22,9 %) | 11,1 → 22,7 (+104,0 %) | 3135 → 2553 | 8800 → 5328 | 13019 → 13065 |
| [MTP ×2](data/f2-n-m2.jsonl) | code 324/64 | 85,8 → 110,0 (+28,3 %) | 21,7 → 25,3 (+16,5 %) | 3778 → 2948 | 6682 → 5445 | 13019 → 13065 |
| [MTP ×2](data/f2-n-m2.jsonl) | suite 35/64 | 50,9 → 60,9 (+20,3 %) | 28,2 → 33,0 (+16,9 %) | 689 → 576 | 2921 → 2486 | 13019 → 13065 |
| [MTP ×2](data/f2-n-m2.jsonl) | récit 39/64 | 55,3 → 65,0 (+17,9 %) | 9,1 → 21,8 (+138,6 %) | 707 → 601 | 7599 → 3488 | 13019 → 13065 |
| [AR → MTP ×2](data/f2-n-s2.jsonl) | texte 204/64 | 66,3 → 78,6 (+18,7 %) | 23,5 → 22,3 (−4,8 %) | 3081 → 2597 | 5766 → 5419 | 12911 → 13065 |
| [AR → MTP ×2](data/f2-n-s2.jsonl) | code 324/64 | 89,7 → 110,0 (+22,7 %) | 22,1 → 23,7 (+7,6 %) | 3614 → 2946 | 6471 → 5601 | 12911 → 13066 |
| [AR → MTP ×2](data/f2-n-s2.jsonl) | suite 35/64 | 54,7 → 60,9 (+11,4 %) | 24,8 → 32,9 (+32,8 %) | 642 → 576 | 3186 → 2493 | 12911 → 13066 |
| [AR → MTP ×2](data/f2-n-s2.jsonl) | récit 39/64 | 57,0 → 65,0 (+14,1 %) | 23,3 → 22,0 (−5,9 %) | 686 → 601 | 3385 → 3469 | 12911 → 13066 |

### Muse en conversation

Ces cas utilisent le candidat B avec et sans l’assistant ×7, à température 0,7. Le contexte négocié est de 1 048 576, les entrées sont courtes. Deux ordres inversés et six réponses par bras, avec 487 tokens identiques par série. Les valeurs sont indicatives, car le niveau de pression a atteint 2 dès l’échauffement avec l’assistant. Le banc a aussi vérifié le signal d’annulation du préfill et la réponse qui suit. La météo vérifie la génération d’un appel d’outil sur fixture. Aucun service météo n’a été interrogé. [Relevé de conversation et d’annulation](data/f1-muse-real.jsonl).

| Cas | Entrée / sortie | Décodage AR → ×7 (t/s) | Tour AR → ×7 (s) |
|---|---:|---:|---:|
| Réponse courte | 153/29 | 7,2 → 21,8 | 4,72 → 2,12 |
| Code | 184/101 | 7,4 → 21,7 | 14,48 → 5,53 |
| Français | 181/70 | 7,2 → 15,8 | 10,49 → 5,31 |
| Suite en français, 182 tokens réutilisés | 211/171 | 7,3 → 13,2 | 23,45 → 13,16 |
| Appel d’outil | 670/73 | 7,3 → 27,7 | 13,33 → 6,08 |
| Après annulation | 163/43 | 7,3 → 23,6 | 6,64 → 2,70 |

### Réglages pour un tirage à température 0,65

Ces comparaisons utilisent toujours le moteur B. Les 48 paires portent sur la sortie et l’arrêt à graine fixée. Les chiffres ci-dessous sont les moyennes des deux ordres, sans réutilisation de cache, après chauffe. Pour Qwen4, [la tête compacte](data/f2a-q-ready.txt) a été contrôlée à l’ouverture. Chaque case indique le débit de sortie en t/s et la durée totale du tour en secondes.

| [LFM3](data/f2a-l.jsonl) | AR | ×3 | ×4 | ×6 |
|---|---:|---:|---:|---:|
| Récit (96 tokens) | 76,9 · 1,26 s | 82,8 · 1,18 s | 81,8 · 1,19 s | 68,6 · 1,41 s |
| Python (96 tokens) | 75,6 · 1,27 s | 120,8 · 0,81 s | 120,2 · 0,81 s | 107,9 · 0,90 s |
| Décompte (96 tokens) | 76,3 · 1,26 s | 210,3 · 0,47 s | 253,8 · 0,39 s | 281,9 · 0,36 s |
| Code (128 tokens) | 73,8 · 1,92 s | 157,0 · 1,03 s | 168,9 · 0,97 s | 176,7 · 0,94 s |
| [Qwen4](data/f2a-q.jsonl) | AR | ×1 | ×2 | ×3 |
|---|---:|---:|---:|---:|
| Récit (96 tokens) | 36,1 · 2,79 s | 38,2 · 2,65 s | 33,8 · 2,98 s | 32,8 · 3,07 s |
| Python (96 tokens) | 36,5 · 2,75 s | 45,9 · 2,22 s | 42,6 · 2,38 s | 43,1 · 2,36 s |
| Décompte (96 tokens) | 36,5 · 2,76 s | 51,7 · 2,00 s | 54,1 · 1,92 s | 57,2 · 1,83 s |
| Code (128 tokens) | 36,1 · 4,99 s | 50,3 · 4,05 s | 54,2 · 3,87 s | 56,9 · 3,76 s |

## Ce que couvre la parité

L’objectif était de rester sous 0,01 de divergence KL par position, en privilégiant l’égalité exacte. Aucun changement de poids, de quantification, de contexte ou de longueur de sortie entre les bras d’une paire. La procédure compare des vecteurs non vides et finis. Une égalité bit à bit de l’ensemble des scores donne une KL nulle, quelle que soit la température positive. Une simple égalité de texte ne le garantit pas.

| Chemin vérifié | Observation sur ce Mac |
|---|---|
| LFM3 v2, 5 bpw | [28 lignes de 128 000 scores et 304 756 736 octets actifs](data/lfm-parity.txt) identiques. Contrôle distinct de 33 lignes après vérification. [36 générations et reprise](data/combo1-lfm-accel.txt) sur 9 largeurs dont 0. |
| Qwen4 35B-A3B v3, 12 GB | Parcours groupé et continuations, MTP sériel contre vérification par lots aux capacités 2 048 et 8 192. Capture de la tête, cache et scores après 653 et 2 050 entrées. [12 générations et reprise](data/combo1-q-accel.txt) aux profondeurs 0 à 3. Aucun essai d’inférence Cyber. |
| Mistral 5 Nano 95B-A7B, WynnD QAD 2,12 bpw | [148 instantanés](data/nano-parity.txt), 38 797 312 scores FP32 et 4 835 344 384 octets d’état comparés à la référence. Restauration après refus, reprise du cache, cas longs DSA, rejet d’un mauvais propriétaire. [15 générations](data/combo1-auto.txt) et [15 avec tirage MTP désactivé](data/combo1-off.txt). |
| Muse Glimmer 1.5 30B, 3 bpw | [260 lignes de 202 048 scores](data/combo1-r0-kl.jsonl), 52 532 480 valeurs FP32 identiques en vérification du tirage. KL maximale **0 dans les deux sens** à 1 et 0,7. [Contrôle de 137 lignes](data/muse-parity.txt) traversant la fenêtre 2 048 et l’anneau de 2 175 lignes, continuation forcée comprise. Les tailles de vérification 2 à 16 sont toutes exercées. |

Le [contrôle CLI](data/logits.txt) porte sur les entrées de 512, 523 ou 128 tokens selon la famille. Les suites de génération comparent également les empreintes des tokens, la longueur, la fin de génération et le contexte de réponse. Les essais dédiés contrôlent les états réellement utilisables, les limites des tampons et la continuation. Les valeurs sont des constats sur ces poids, ces séquences et cette puce. Aucune borne universelle n’est établie sur les autres prompts, quantifications ou GPU.

**Cas particulier de Muse.** Le [chemin glouton historique](data/ms0-r0-kl.jsonl) de vérification par TensorOps n’avait pas exactement les mêmes scores que la référence séquentielle. Les maxima à température 0,7 étaient de 0,00004834 en KL directe et 0,00004846 en sens inverse, avec un changement d’argmax sur une position synthétique. Il reste réservé au glouton. Le nouveau tirage utilise les réductions du modèle cible et ne consomme un tirage que par token retenu. Le test de la sonde gloutonne a d’abord échoué sur trois empreintes. La sonde lisait la mémoire après sa réutilisation par le draft. La lecture avant réutilisation et la vérification des votes du cycle complet rétablissent les 20 empreintes historiques, sans changement du moteur.

## Choix d’intégration

| Famille | Changements retenus et limites |
|---|---|
| LFM3 | Projections EXL3 MCG sur blocs K128, petits lots de vérification de taille réelle, lecture compacte de l’assistant. Correction des formes divisibles par 8 et pas par 16. Le modèle 5 bpw présent sur ce Mac ne suffisait pas à exposer cette erreur. Les tests de formes l’ont mise en évidence. |
| Qwen4 | Tuiles K2 des experts, TensorOps Mul1 K5, mélange des hyperconnexions de deux tokens, vérification à 2 et 3 lignes. Amorçage par lots du cache de la tête MTP sans calculer les sorties d’attention inutiles. Le profil de 523 entrées est passé de 30 756 à 9 100 dispatches sur le prototype Q6a. |
| Nano | Regroupement des routes avant découpage, fusion ReLU², état récurrent GDP, routeur, listes d’experts, cache de préfixe, validation MTP et restauration des lignes acceptées. L’adaptation peut cesser la spéculation durant le tour si moins de 75 % des emplacements ont servi après au moins quatre blocs. Le MTP reste désactivé par défaut. |
| Muse | Préfill de texte à 128, dépaquetage des paires et tuiles TensorOps adaptées aux tailles. Réutilisation des tampons temporaires. Vérification du tirage à 1–15 propositions, aide au réglage dans Desktop, commandes dans le [guide CLI](../../CLI.md). Images, JSON contraint et biais explicite restent en mode ordinaire. |
| Desktop et Pi | Minuterie commune, réveil sur les sorties du moteur et de Pi lorsque les canaux sont vides, conservation de la cadence pendant les rafales, attribution des statistiques au bon identifiant de réponse. Catalogue lu par flux et recherche de lignes UTF-8 accélérée dans le harnais. |

**Pistes écartées ou en réserve.** Les lectures directes de Q1 avaient les bons scores mais ralentissaient les cas mesurés. Q5 et G3 n’ont pas montré de bénéfice convaincant sur les modèles. Le prototype Nano à 160 emplacements abaissait le pic physique d’environ 2,7 Gio, au prix de lectures supplémentaires et d’un préfill inférieur. Les 224 emplacements sont conservés. Le lot Muse de 256 augmentait la mémoire sans avantage démontré. Les résultats négatifs et interrompus, leurs raisons et les contrôles de correction restent dans le [journal](blood-m5.md).

Les essais ont notamment été guidés par les [mesures Apple sur M5](https://machinelearning.apple.com/research/exploring-llms-mlx-m5), les [noyaux NAX de MLX](https://github.com/ml-explore/mlx/blob/main/mlx/backend/metal/kernels/steel/gemm/nax.h), les [options d’ExLlamaV3](https://github.com/turboderp-org/exllamav3/blob/master/doc/env_vars.md), les retours du projet et la [campagne Blood précédente](../2026-12-26/nightshift/). Les chiffres de ce rapport viennent des mesures locales.

## Desktop, Pi et terminal

La vraie app Blood, Pi 1.8.0, le serveur privé et le rendu Metal hors écran ont traité trois tours synthétiques. Un second processus a rejoué au terminal les requêtes JSON du moteur à l’identique. Deux passages par configuration, contexte 8 192. La limite de 128 tokens ne s’applique qu’au scénario de test. Chaque tour a conservé les mêmes réponses, la même fin, les mêmes longueurs et les mêmes reprises de cache dans les six exécutions. [Versions des sondes](data/f3-input.txt).

Les débits comparent l’interface finale et le terminal sur les tours 2 et 3, après chargement. Le nombre d’images compare deux versions de l’interface sur les trois tours. La version antérieure inclut déjà la minuterie commune et la correction des statistiques de Pi. Les deux utilisent le moteur B. Les moyennes portent sur deux passages. Le temps par tour inclut l’acheminement et le démarrage isolé de Pi côté app. Il ne faut pas attribuer tout cet écart à la vitesse de génération.

| Mode | Images avant → après | Sortie au tour 2, terminal → app (t/s) | Sortie au tour 3, terminal → app (t/s) | Surcoût du tour entier, 2 / 3 |
|---|---:|---:|---:|---:|
| [LFM3 ×3](data/f3-l-c-b1-t.json) | 195,0 → 132,0 (−32,3 %) | 129,97 → 131,65 (+1,3 %) | 174,53 → 170,08 (−2,6 %) | +214 / +233 ms |
| [Qwen4 AR](data/f3-q-c-b1-t.json) | 687,0 → 460,0 (−33,0 %) | 36,03 → 34,74 (−3,6 %) | 37,28 → 36,07 (−3,2 %) | +348 / +384 ms |
| [Muse ×7](data/f3-m-c-b1-t.json) † | 1541,5 → 432,0 (−72,0 %) | 10,30 → 10,14 (−1,5 %) | 17,06 → 16,70 (−2,1 %) | +410 / +388 ms |
| [Nano AR](data/f3-n-c-b1-t.json) | 1137,5 → 478,5 (−57,9 %) | 23,67 → 22,98 (−2,9 %) | 23,05 → 22,42 (−2,7 %) | +379 / +425 ms |

### Ressources de l’interface

Secondes CPU utilisateur et système rapportées par `time -lp` pour la commande, et pic physique rapporté pour Desktop. Ces valeurs ne mesurent ni l’empreinte cumulée de l’arbre de processus ni la consommation électrique du GPU. Le rendu hors écran ne permet pas de mesurer la composition du moniteur en usage réel.

| Détail des deux passages | Utilisateur (s) | Système (s) | Pic physique (Mio) | Délai moteur avant le premier token, tour 1 (s) |
|---|---:|---:|---:|---:|
| LFM3 ×3 · [1](data/f3-l-c-a1-t.json) [2](data/f3-l-c-b2-t.json) [direct](data/f3-l-c-b2-ref.json) [retour](data/f3-l-c-a2-t.json) | 0,97 → 0,95 | 0,43 → 0,36 | 150,1 → 150,5 | 0,35 → 0,35 |
| Qwen4 AR · [1](data/f3-q-c-a1-t.json) [2](data/f3-q-c-b2-t.json) [direct](data/f3-q-c-b2-ref.json) [retour](data/f3-q-c-a2-t.json) | 1,33 → 1,27 | 2,39 → 2,34 | 180,5 → 158,9 | 3,55 → 3,47 |
| Muse ×7 † · [1](data/f3-m-c-a1-t.json) [2](data/f3-m-c-b2-t.json) [direct](data/f3-m-c-b2-ref.json) [retour](data/f3-m-c-a2-t.json) | 1,40 → 1,19 | 2,44 → 2,40 | 149,4 → 149,9 | 8,64 → 8,47 |
| Nano AR · [1](data/f3-n-c-a1-t.json) [2](data/f3-n-c-b2-t.json) [direct](data/f3-n-c-b2-ref.json) [retour](data/f3-n-c-a2-t.json) | 2,88 → 2,65 | 7,46 → 7,14 | 174,5 → 161,6 | 12,78 → 12,41 |

### Réutilisation du préfixe Nano

Deux conversations de deux tours par bras, avec le même agent Pi et une capacité de 8 192. Au second tour, l’entrée contient 965 tokens, dont 896 déjà traités dans le préfixe conservé. La version antérieure recalculait les 965 tokens. Le moteur optimisé n’en recalcule que 69. Le débit de génération reste comparable à 23,11 et 23,29 t/s. Ces résultats dépendent de la présence du préfixe et ne décrivent pas une requête sans cache.

| Deuxième tour, 128 tokens de réponse | A | B |
|---|---:|---:|
| Préfill, durée | 12,569 s | 0,846 s |
| Premier token | 12,572 s | 0,848 s |
| Durée du tour | 18,068 s | 6,301 s |

L’annulation au token de préfill 928 est acquittée en 449 ms dans le scénario de reprise. Après annulation, le moteur réévalue l’entrée et rend les mêmes 128 tokens. [A aller](data/f3-n-control.json), [B avec annulation](data/f3-n-resume.json), [B retour](data/f3-n-resume2.json) et [A retour](data/f3-n-control2.json).

### Harnais, catalogue et compilation

Les [mesures CPU](data/b1-metrics.txt) portent sur des opérations réelles en release avec alternance ABBA après chauffe. La découverte des trois modèles passe de 29,90 à 8,51 ms. Dans le harnais, le temps médian de la recherche passe de 0,981 à 0,146 ms et celui de grep de 0,990 à 0,144 ms. La liste témoin varie de 1,200 à 1,243 ms. L’accélération de création des fichiers factices est réservée aux tests.

La [préparation des fichiers de compilation](data/b2-stage.txt) passe de 37,73 à 26,09 ms, avec les mêmes contenus et permissions. Le changement de date des copies évite un cas de disparition de fichiers temporaires. [Deux paires à chaud](data/b2-build.txt) donnent 3,25 et 3,19 s sur le build moteur entier. L’écart est trop faible pour établir un gain de compilation. Cette mesure B2 porte sur deux versions du script avec les mêmes sources moteur intermédiaires.

## Construction et vérifications du code de l’application

[Résultats de l’hôte](data/f4-host.txt), [mesures de départ](data/b0-host.txt), [recette du paquet](data/f5-host.txt), [empreintes](data/f5-build.txt) et [sections du moteur](data/f5-sections.txt). Le build local de l’application compte 125 Mio sur disque, avec Pi mais sans poids. Les cinq exécutables et modules Mach-O de l’application ont été contrôlés. Les 30 sections du moteur ont les mêmes tailles, adresses et contenus que celles du build de contrôle. Les signatures et l’UUID expliquent des différences au niveau des en-têtes et du fichier complet.

| Contrôle | Résultat et portée |
|---|---|
| Desktop, `blood test app/ --guard --frozen --slowest 20`, cache des verdicts désactivé | 687/687 en 36,33 s à chaud au départ, 693/693 en 23,02 s avant D6, **694/694 en 25,93 s** après D6. RSS maximal de la commande de tests 4,25 → 2,22 → 3,39 Go. Un passage chaud par version. Le dernier écart est de −28,6 % de temps et de −20,3 % de RSS. La dispersion interdit d’en déduire une baisse identique pour l’app ouverte. |
| Moteur et serveur | 375/375 en release et 107/107 sous garde. Aucun échec, refus ou saut du runner sur la dernière exécution. Les tests à condition matérielle peuvent rendre la main quand leur variable est absente. La matrice sur les modèles et les contrôles Metal explicites sont consignés séparément. |
| Python | 182/182 sur huit suites, puis 6/6 à nouveau sur le registre modifié de D6. Ruff sur neuf modules, compilation Python, mypy 2.5.0 en mode standard, actionlint, shellcheck, verrous Blood figés. Avec `--check-untyped-defs`, mypy a ensuite signalé quatre erreurs de typage dans les données d’un test. Après correction, les neuf fichiers ont passé le contrôle renforcé et les 92 tests d’inférence ont de nouveau réussi. |
| ASan et UBSan | 207 tests Desktop et 62 du serveur réussis avec chacun des deux outils. Six contrôles de propriété avec simulation des échecs du chargeur Qwen, shim Metal sous Clang avec cinq avertissements historiques de dépréciation d’API. |
| Preuves et recherche de contre-exemples | [37 harnais et domaines](../../../tools/proofs/README.md), 7 812 propriétés CBMC et 592 objectifs de couverture au passage complet, puis Desktop renforcé de trois propriétés et trois objectifs, tous vérifiés. CrossHair confirme 30 contrats. Z3 couvre 136 couples taille et indice. Les contrôles portent sur les expressions extraites, les contrats et les modèles C bornés. Blood 0.0.24 ne fournit pas de commande `prove`. Ils ne prouvent ni les lancements GPU, ni l’intégralité du programme, ni l’absence de course. |
| Paquet local | Signature ad hoc vérifiée avec `codesign --verify --deep --strict`. Test Pi et serveur privé 1/1, CLI des deux points d’entrée, conversion, démarrage et arrêt HTTP, 36 requêtes locales simulées en 18 paires sans échec, puis API Metal LFM3 avec assistant. Contrôles de capture et audio avec doublures, téléchargements locaux, rendu AppKit, PDFKit et WebKit hors écran. |

**Échecs corrigés.** Les contrôles de source des listes d’experts et du garde MQA cherchaient les expressions d’avant l’optimisation. Un des contrôles trouvait accidentellement le texte de l’autre test. Ils vérifient désormais le code utilisé. Un nouvel oracle Metal vérifie les deux caches à leur dernière ligne et les refus hors bornes. Il détecte une mutation d’une ligne. Sous ASan, un test a mis en évidence une course entre la fermeture du canal de sortie et la disponibilité du statut du processus. Le défaut a été reproduit en séparant les deux événements. Le prochain appel non bloquant précise maintenant le statut après la fin de l’enfant, sans écraser un diagnostic plus spécifique.

**État local à la clôture de F8, avant la préparation de 3.1.3.** Le répertoire isolé est sur la branche `perf/m5-20261227`, à partir de la révision Blood de Trellis 3.1.2. L’ancien checkout Rust et l’application installée sont restés intacts. La [CI du commit de départ](https://github.com/0xZKnw/trellis/actions/runs/52036221158) a abouti. À ce stade, les contrôles du paquet de développement étaient locaux, sans push, DMG, test de migration historique, envoi à Apple ni déploiement.


### Derniers contrôles et limites

Les 34 paires A → C de la campagne finale ont des signatures de sortie identiques, sous pression mémoire de niveau 1. La hausse maximale de swap observée est de 0,63 Mio. Les tests à deux paires par scénario donnent un ordre de grandeur sur ce Mac. Le contrôle interface contre terminal utilise B. La comparaison Pi avec le paquet C et la compilation parallèle envisagée n’ont pas été lancées à la fin de la campagne.

Le contrôle `blood --json lint` avec Blood 0.0.24 ne signale aucune erreur. Il retourne un échec sur les avertissements du bureau et du moteur. À sélection identique, le bureau a 1 570 avertissements avant et après, le serveur aucun, le moteur 230 puis 239. Les neuf avertissements supplémentaires concernent des assertions conditionnées par la présence d’un modèle ou d’un GPU. Deux méthodes d’appui aux tests sont également signalées comme sans appelant en production, tandis que deux anciens signalements de cette catégorie disparaissent. Les tests génériques ne remplacent donc pas les vérifications avec matériel et poids décrites plus haut. L’outil ne propose pas de commande de formatage autonome.

## Dispersion appariée A → C

Minimum et maximum des écarts appariés en %. Pour la durée du tour, une valeur négative correspond à un tour plus court. La pression est le maximum observé pendant la série, échauffement inclus.

| Modèle et mode | Cas | Paires | Préfill | Décodage | Durée | Pression |
|---|---|---:|---:|---:|---:|---:|
| LFM3 AR | texte 512/128 | 2 | +29,2 à +29,8 | −0,6 à +1,1 | −4,5 à −3,0 | 1 |
| LFM3 AR | texte 4096/12 | 2 | +25,5 à +25,6 | −0,2 à +6,8 | −19,4 à −19,1 | 1 |
| LFM3 DFlash2 ×4 | texte 512/128 | 2 | +26,5 à +27,8 | +27,4 à +28,6 | −22,1 à −21,4 | 1 |
| LFM3 DFlash2 ×4 | code 516/128 | 2 | +24,9 à +25,1 | +29,0 à +29,0 | −21,9 à −21,8 | 1 |
| LFM3 AR → DFlash2 ×3 | récit 33/96 | 2 | −5,4 à −4,5 | +10,4 à +11,5 | −10,0 à −9,1 | 1 |
| LFM3 AR → DFlash2 ×3 | code 516/128 | 2 | +16,3 à +17,3 | +113,6 à +114,1 | −48,2 à −48,1 | 1 |
| Qwen4 MTP ×1 | texte 523/64 | 2 | +23,3 à +23,6 | +7,7 à +8,3 | −13,6 à −13,5 | 1 |
| Qwen4 MTP ×1 | code 1319/32 | 2 | +22,9 à +23,0 | +8,2 à +8,3 | −17,3 à −17,3 | 1 |
| Qwen4 AR → MTP ×3 | récit 48/96 | 2 | +13,2 à +13,7 | +5,1 à +5,3 | −5,5 à −5,3 | 1 |
| Qwen4 AR → MTP ×3 | Python 39/96 | 2 | +14,3 à +14,7 | +22,7 à +23,0 | −18,3 à −18,2 | 1 |
| Qwen4 AR → MTP ×3 | code 527/128 | 2 | +10,0 à +10,5 | +57,4 à +57,6 | −27,8 à −27,7 | 1 |
| Mistral Nano MTP ×2 | texte 204/64 | 2 | +20,7 à +21,5 | +103,4 à +104,2 | −39,0 à −39,0 | 1 |
| Mistral Nano MTP ×2 | code 324/64 | 2 | +27,5 à +28,6 | +15,9 à +18,3 | −19,3 à −18,2 | 1 |
| Mistral Nano MTP ×2 | récit 39/64 | 2 | +16,1 à +17,2 | +137,4 à +140,3 | −54,3 à −53,7 | 1 |
| Muse AR | texte 650/32 | 2 | +39,0 à +40,3 | −0,2 à +0,8 | −15,5 à −14,7 | 1 |
| Muse AR → DFlash2 ×7 | texte 412/64 | 2 | +39,7 à +42,1 | +278,0 à +279,1 | −62,1 à −61,9 | 1 |
| Muse AR → DFlash2 ×7 | code 658/64 | 2 | +39,3 à +42,2 | +276,5 à +277,4 | −57,5 à −57,3 | 1 |

## Dispersion appariée A → B

Minimum et maximum des écarts appariés en %. Pour la durée du tour, une valeur négative correspond à un tour plus court. La pression est le maximum observé pendant la série, échauffement inclus.

| Modèle et mode | Cas | Paires | Préfill | Décodage | Durée | Pression |
|---|---|---:|---:|---:|---:|---:|
| LFM3 AR | texte 512/128 | 4 | +29,6 à +29,6 | −1,2 à +0,2 | −3,7 à −2,6 | 1 |
| LFM3 AR | code 516/128 | 4 | +26,8 à +28,1 | +0,1 à +2,5 | −5,5 à −3,5 | 1 |
| LFM3 AR | texte 4096/12 | 4 | +26,0 à +26,2 | −0,2 à +0,1 | −19,4 à −19,3 | 1 |
| LFM3 DFlash2 ×3 | texte 512/128 | 4 | +26,7 à +27,6 | +0,1 à +2,8 | −6,3 à −4,2 | 1 |
| LFM3 DFlash2 ×3 | code 516/128 | 4 | +25,6 à +26,0 | +1,5 à +1,9 | −7,2 à −6,8 | 1 |
| LFM3 DFlash2 ×4 | texte 512/128 | 4 | +27,0 à +27,4 | +28,1 à +28,8 | −22,2 à −21,9 | 1 |
| LFM3 DFlash2 ×4 | code 516/128 | 4 | +24,8 à +26,2 | +28,2 à +29,7 | −22,1 à −21,7 | 1 |
| Qwen4 AR | texte 523/64 | 4 | +14,1 à +14,4 | +0,3 à +1,9 | −6,9 à −6,4 | 1 |
| Qwen4 AR | code 1319/32 | 4 | +13,0 à +13,5 | −0,0 à +1,3 | −10,1 à −9,5 | 1 |
| Qwen4 MTP ×1 | texte 523/64 | 4 | +23,5 à +24,0 | +7,9 à +8,3 | −13,8 à −13,6 | 2 |
| Qwen4 MTP ×1 | code 1319/32 | 4 | +22,7 à +23,1 | +7,9 à +9,5 | −17,5 à −17,1 | 2 |
| Qwen4 MTP ×2 | texte 523/64 | 2 | +23,7 à +24,0 | +5,0 à +5,8 | −12,5 à −12,1 | 1 |
| Qwen4 MTP ×2 | code 1319/32 | 2 | +22,4 à +23,0 | +3,6 à +5,1 | −17,0 à −16,8 | 1 |
| Muse AR | texte 650/32 | 4 | +37,0 à +41,0 | +0,0 à +1,1 | −15,5 à −14,2 | 1 |
| Muse AR | code 1449/24 | 4 | +35,3 à +39,9 | −0,2 à +2,8 | −22,7 à −20,2 | 1 |
| Muse DFlash2 ×15 | texte 650/32 | 4 | +40,4 à +41,4 | +10,1 à +11,8 | −26,9 à −26,4 | 2 |
| Muse DFlash2 ×15 | code 1449/24 | 4 | +38,2 à +38,8 | +8,8 à +9,3 | −27,1 à −26,9 | 2 |
| Muse AR → DFlash2 ×7 | texte 412/64 | 4 | +40,5 à +40,8 | +276,8 à +278,0 | −62,1 à −62,0 | 2 |
| Muse AR → DFlash2 ×7 | code 658/64 | 4 | +39,9 à +40,5 | +275,4 à +276,0 | −57,5 à −57,3 | 2 |
| Mistral Nano AR | texte 124/16 | 4 | +16,1 à +20,4 | −2,1 à +0,1 | −12,9 à −10,3 | 1 |
| Mistral Nano AR | texte 514/32 | 4 | +27,6 à +29,4 | +1,0 à +1,5 | −18,4 à −17,5 | 1 |
| Mistral Nano MTP ×1 | texte 204/64 | 2 | +22,3 à +22,9 | +69,7 à +71,6 | −32,5 à −31,9 | 1 |
| Mistral Nano MTP ×1 | code 324/64 | 2 | +27,4 à +28,5 | +11,3 à +12,2 | −17,0 à −16,4 | 1 |
| Mistral Nano MTP ×1 | suite 35/64 | 2 | +14,5 à +15,5 | +13,2 à +13,6 | −12,3 à −11,9 | 1 |
| Mistral Nano MTP ×1 | récit 39/64 | 2 | +12,0 à +17,4 | +103,3 à +105,5 | −47,4 à −46,4 | 1 |
| Mistral Nano MTP ×2 | texte 204/64 | 4 | +22,3 à +23,2 | +103,1 à +105,2 | −39,7 à −39,2 | 1 |
| Mistral Nano MTP ×2 | code 324/64 | 4 | +27,8 à +28,5 | +15,8 à +17,4 | −18,9 à −18,5 | 1 |
| Mistral Nano MTP ×2 | suite 35/64 | 4 | +17,2 à +20,5 | +16,4 à +17,4 | −15,3 à −14,5 | 1 |
| Mistral Nano MTP ×2 | récit 39/64 | 4 | +16,8 à +19,1 | +137,4 à +140,1 | −54,3 à −53,9 | 1 |
| Mistral Nano AR → MTP ×2 | texte 204/64 | 2 | +17,6 à +19,7 | −5,9 à −3,8 | −7,0 à −5,1 | 1 |
| Mistral Nano AR → MTP ×2 | code 324/64 | 2 | +22,5 à +22,9 | +7,0 à +8,2 | −13,7 à −13,1 | 1 |
| Mistral Nano AR → MTP ×2 | suite 35/64 | 2 | +11,1 à +11,8 | +31,9 à +33,6 | −22,1 à −21,4 | 1 |
| Mistral Nano AR → MTP ×2 | récit 39/64 | 2 | +14,0 à +14,1 | −6,4 à −5,4 | +2,0 à +2,9 | 1 |
