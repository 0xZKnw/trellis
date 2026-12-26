# Résultats détaillés par charge

Le [rapport de campagne](MORNING_REPORT.md) résume les décisions. Chaque nom de modèle mène aux observations JSONL avec le SHA-256 du moteur, les options et les empreintes des réponses. Le [protocole](REPRODUCE.md) donne les commandes. Le [journal](EXPERIMENTS.md) conserve les essais interrompus ou écartés.

## Lecture des tableaux

- M5, 24 Gio partagés, exécution locale. Secteur pour les comparaisons retenues. Température zéro, graine 42, pas de réutilisation de préfixe pour ces requêtes de texte. Les tours de chauffe sont exclus.
- Médianes des valeurs absolues. Chaque variation est la médiane des variations calculées **à l’intérieur de chaque paire**, d’où un écart possible avec le rapport des médianes. Même modèle, prompt, contexte, largeur, arrêt, flux et sortie dans chaque paire retenue. Aucune variation n’est calculée entre deux charges distinctes.
- E / S donne les jetons effectivement reçus et générés. Le préremplissage et le décodage sont en jetons/s. TTFT est le premier jeton selon le moteur. Flux est le premier fragment reçu côté client, qui peut encore appartenir au raisonnement. Durée et p95 désignent la requête hors démarrage, en ms comme TTFT et Flux. Le p95 utilise le rang supérieur. Ici les petits effectifs le ramènent au maximum observé, sans portée statistique supplémentaire.
- Pic est l’empreinte maximale du processus mesurée en Mio. Lu désigne la médiane des lectures du processus pendant la requête, en Mio. Δ swap est la hausse maximale du swap système par rapport au début de la requête, également en Mio. Les autres processus peuvent y contribuer. Le trafic physique du SSD et l’énergie ne sont pas mesurés.

## Changements retenus

Cinq paires par ligne. Les deux lignes de Muse testent des changements successifs à des longueurs différentes. Leurs pourcentages ne se multiplient pas. Les étiquettes avant et après désignent les deux moteurs de chaque expérience. Les 30 paires texte concordent sur la signature de jetons, la réponse, le flux et la cause d’arrêt.

| Expérience | SHA moteur avant → après | Préf. | Déc. | TTFT | Durée |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Muse 3 bpw · N43](data/muse/muse-paired.jsonl) | `4de1a118` → `b4ee7624` | 39,61 % | 79,42 % | -28,38 % | -39,03 % |
| [Muse 3 bpw · N82](data/muse/mbqmm3-pairs.jsonl) | `6048a47c` → `12892bde` | 205,50 % | -1,39 % | -67,26 % | -29,86 % |
| [Qwen4 v3 12GB · MTP1](data/qwen4/qbt-slim-56-q4.jsonl) | `7e63099c` → `ad6589ef` | -1,16 % | 32,13 % | 1,11 % | -16,78 % |
| [Qwen4 v3 12GB · MTP1 · compte](data/qwen4/qbt-slim-56-q4.jsonl) | `7e63099c` → `ad6589ef` | 2,06 % | 28,19 % | -2,23 % | -20,87 % |
| [Cyber-Frost v2 12GB · MTP3](data/qwen4/qbt-slim-56-cyb.jsonl) | `7e63099c` → `ad6589ef` | -0,06 % | 27,44 % | 0,08 % | -15,17 % |
| [Cyber-Frost v2 12GB · MTP3 · compte](data/qwen4/qbt-slim-56-cyb.jsonl) | `7e63099c` → `ad6589ef` | -0,30 % | 16,33 % | 0,31 % | -13,07 % |

| Modèle, mode et phase | n | Contexte | E / S | Préf. | Déc. | TTFT | Flux | Durée | p95 | Pic | Lu | Δ swap |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [Muse 3 bpw · N43 avant](data/muse/muse-paired.jsonl) | 5 | 2048 | 508 / 128 | 31,00 | 3,86 | 16387,7 | 16387,9 | 49258,2 | 50112,5 | 10227 | 3,7 | 0,0 |
| [Muse 3 bpw · N43 après](data/muse/muse-paired.jsonl) | 5 | 2048 | 508 / 128 | 43,25 | 6,93 | 11745,4 | 11745,5 | 30055,3 | 30507,0 | 10226 | 3,7 | 0,0 |
| [Muse 3 bpw · N82 avant](data/muse/mbqmm3-pairs.jsonl) | 5 | 1048576 | 642 / 128 | 44,29 | 7,18 | 14496,7 | 14496,8 | 32134,2 | 33041,1 | 10274 | 2,1 | 0,0 |
| [Muse 3 bpw · N82 après](data/muse/mbqmm3-pairs.jsonl) | 5 | 1048576 | 642 / 128 | 136,12 | 7,12 | 4716,6 | 4716,7 | 22571,7 | 23880,3 | 10271 | 2,1 | 0,0 |
| [Qwen4 v3 12GB · MTP1 avant](data/qwen4/qbt-slim-56-q4.jsonl) | 5 | 2048 | 523 / 128 | 276,37 | 28,02 | 1900,9 | 1901,0 | 6461,6 | 6504,9 | 11888 | 71,7 | 290,8 |
| [Qwen4 v3 12GB · MTP1 après](data/qwen4/qbt-slim-56-q4.jsonl) | 5 | 2048 | 523 / 128 | 273,57 | 37,21 | 1922,0 | 1922,1 | 5325,5 | 5405,6 | 11888 | 71,6 | 562,1 |
| [Qwen4 v3 12GB · MTP1 · compte avant](data/qwen4/qbt-slim-56-q4.jsonl) | 5 | 2048 | 43 / 128 | 200,53 | 34,87 | 219,9 | 220,0 | 3865,9 | 3880,4 | 11888 | 37,0 | 290,8 |
| [Qwen4 v3 12GB · MTP1 · compte après](data/qwen4/qbt-slim-56-q4.jsonl) | 5 | 2048 | 43 / 128 | 206,32 | 45,32 | 214,3 | 214,4 | 3016,9 | 3296,4 | 11888 | 37,0 | 562,1 |
| [Cyber-Frost v2 12GB · MTP3 avant](data/qwen4/qbt-slim-56-cyb.jsonl) | 5 | 2048 | 523 / 128 | 271,07 | 26,42 | 1937,8 | 1937,9 | 6695,5 | 7252,5 | 11895 | 74,5 | 11,4 |
| [Cyber-Frost v2 12GB · MTP3 après](data/qwen4/qbt-slim-56-cyb.jsonl) | 5 | 2048 | 523 / 128 | 274,95 | 32,75 | 1910,7 | 1910,9 | 5770,0 | 5792,4 | 11894 | 74,5 | 397,3 |
| [Cyber-Frost v2 12GB · MTP3 · compte avant](data/qwen4/qbt-slim-56-cyb.jsonl) | 5 | 2048 | 43 / 128 | 206,46 | 42,33 | 213,5 | 213,6 | 3214,1 | 3294,8 | 11895 | 25,2 | 11,4 |
| [Cyber-Frost v2 12GB · MTP3 · compte après](data/qwen4/qbt-slim-56-cyb.jsonl) | 5 | 2048 | 43 / 128 | 206,92 | 50,53 | 212,7 | 212,7 | 2725,8 | 2808,8 | 11894 | 25,2 | 397,3 |

## Référence avant correction et contrôles complémentaires

Lignes « initial » du paquet `41377d7`, moteur `293e8514` sur secteur selon le journal. Ce premier banc n’enregistrait pas l’alimentation ligne par ligne. « Froid » désigne la première requête dans un nouveau processus après chargement du modèle. La mémoire cache du système de fichiers n’est pas purgée. Les lignes « chaud » suivent un premier tour. Les chiffres initiaux Qwen4 MTP1 ne sont pas un gain exploitable, car le texte diverge de l’AR sur cette version. N02 et N06 expliquent les corrections de LFM3 et de Qwen4. Ni la longueur ni le contexte ne sont ajustés ici pour rendre deux expériences comparables.

| Modèle, mode et phase | n | Contexte | E / S | Préf. | Déc. | TTFT | Flux | Durée | p95 | Pic | Lu | Δ swap |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [LFM3 v2 5 bpw · AR initial froid](data/reference/baseline.jsonl) | 2 | 8192 | 512 / 128 | 2023,66 | 93,09 | 253,4 | 253,6 | 1617,9 | 1625,5 | 2367 | 0,0 | 0,0 |
| [LFM3 v2 5 bpw · AR initial chaud](data/reference/baseline.jsonl) | 2 | 8192 | 512 / 128 | 2083,10 | 94,18 | 246,2 | 246,3 | 1594,8 | 1595,1 | 2367 | 0,0 | 0,0 |
| [LFM3 v2 5 bpw · DFlash2 ×3 initial froid](data/reference/baseline.jsonl) | 2 | 8192 | 512 / 128 | 1836,25 | 116,77 | 279,3 | 279,4 | 1367,4 | 1383,8 | 3032 | 0,0 | 0,0 |
| [LFM3 v2 5 bpw · DFlash2 ×3 initial chaud](data/reference/baseline.jsonl) | 2 | 8192 | 512 / 128 | 1941,12 | 116,06 | 264,2 | 264,3 | 1358,7 | 1375,7 | 3032 | 0,0 | 0,0 |
| [LFM3 8 bpw · AR initial froid](data/reference/baseline.jsonl) | 2 | 8192 | 512 / 128 | 1909,05 | 62,94 | 268,6 | 268,7 | 2286,6 | 2306,6 | 2891 | 0,0 | 0,0 |
| [LFM3 8 bpw · AR initial chaud](data/reference/baseline.jsonl) | 2 | 8192 | 512 / 128 | 2071,61 | 62,78 | 247,6 | 247,6 | 2271,0 | 2288,9 | 2891 | 0,0 | 0,0 |
| [LFM3 8 bpw · DFlash2 ×3 initial froid](data/reference/baseline.jsonl) | 2 | 8192 | 512 / 128 | 1738,65 | 98,01 | 294,9 | 295,0 | 1590,9 | 1602,1 | 3557 | 0,0 | 0,0 |
| [LFM3 8 bpw · DFlash2 ×3 initial chaud](data/reference/baseline.jsonl) | 2 | 8192 | 512 / 128 | 1877,01 | 97,07 | 273,2 | 273,3 | 1581,7 | 1591,6 | 3557 | 0,0 | 0,0 |
| [Qwen4 v3 12GB · AR initial froid](data/reference/baseline.jsonl) | 1 | 8192 | 523 / 128 | 179,09 | 34,46 | 2926,4 | 2926,5 | 6612,0 | 6612,0 | 11243 | 71,4 | 244,0 |
| [Qwen4 v3 12GB · AR initial chaud](data/reference/baseline.jsonl) | 1 | 8192 | 523 / 128 | 280,40 | 35,98 | 1867,0 | 1867,1 | 5396,5 | 5396,5 | 11243 | 11,3 | 244,0 |
| [Qwen4 v3 12GB · MTP1 initial froid](data/reference/baseline.jsonl) | 1 | 8192 | 523 / 128 | 186,71 | 22,21 | 2804,7 | 2804,8 | 8521,7 | 8521,7 | 11999 | 81,8 | 0,0 |
| [Qwen4 v3 12GB · MTP1 initial chaud](data/reference/baseline.jsonl) | 1 | 8192 | 523 / 128 | 252,29 | 22,16 | 2075,9 | 2076,0 | 7807,9 | 7807,9 | 11999 | 75,7 | 0,0 |
| [Nano turboderp 2,12 bpw · AR initial froid](data/reference/baseline.jsonl) | 1 | 8192 | 514 / 128 | 57,72 | 22,91 | 8906,0 | 8906,5 | 14449,7 | 14449,7 | 13058 | 15277,3 | 0,3 |
| [Nano turboderp 2,12 bpw · AR initial chaud](data/reference/baseline.jsonl) | 1 | 8192 | 514 / 128 | 100,75 | 23,84 | 5103,4 | 5103,5 | 10431,2 | 10431,2 | 13059 | 5031,9 | 0,3 |
| [Nano turboderp 2,12 bpw · MTP1 initial froid](data/reference/baseline.jsonl) | 1 | 8192 | 514 / 128 | 71,88 | 13,14 | 7152,2 | 7153,5 | 16816,5 | 16816,5 | 13165 | 16346,8 | 0,0 |
| [Nano turboderp 2,12 bpw · MTP1 initial chaud](data/reference/baseline.jsonl) | 1 | 8192 | 514 / 128 | 96,97 | 13,64 | 5302,5 | 5302,6 | 14615,8 | 14615,8 | 13166 | 6446,6 | 0,0 |

Contrôles en processus chauds distincts. « N02 » correspond au vérificateur de projections corrigé, « N77 » aux témoins AR sous Blood 0.0.23. Les mesures Nano proviennent du témoin de N49. Le comparatif AR Qwen4 utilise du code, avec 64 jetons générés. Les contrôles sont donnés en valeurs absolues. Pour les deux versions de LFM3, les deux modes N02 doivent produire la même signature pour chaque entrée.

| Modèle, mode et phase | n | Contexte | E / S | Préf. | Déc. | TTFT | Flux | Durée | p95 | Pic | Lu | Δ swap |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [LFM3 v2 5 bpw · AR · N02 texte](data/lfm3/ordered-0.jsonl) | 3 | 8192 | 512 / 128 | 2143,88 | 97,48 | 239,2 | 239,3 | 1542,1 | 1551,9 | 2367 | 0,0 | 0,0 |
| [LFM3 v2 5 bpw · DFlash2 ×3 · N02 texte](data/lfm3/ordered-3.jsonl) | 3 | 8192 | 512 / 128 | 2002,80 | 118,10 | 256,0 | 256,1 | 1331,4 | 1333,0 | 3033 | 0,0 | 0,0 |
| [LFM3 v2 5 bpw · AR · N02 code](data/lfm3/ordered-0.jsonl) | 3 | 8192 | 516 / 128 | 2059,14 | 97,41 | 251,0 | 251,1 | 1554,8 | 1567,5 | 2367 | 0,0 | 0,0 |
| [LFM3 v2 5 bpw · DFlash2 ×3 · N02 code](data/lfm3/ordered-3.jsonl) | 3 | 8192 | 516 / 128 | 1932,35 | 184,99 | 267,4 | 267,5 | 954,1 | 957,6 | 3033 | 0,0 | 0,0 |
| [LFM3 v2 5 bpw · AR · N77](data/lfm3/lshar-5-23.jsonl) | 3 | 8192 | 512 / 128 | 2084,63 | 96,35 | 246,1 | 246,2 | 1566,7 | 1618,7 | 2388 | 0,0 | 0,0 |
| [LFM3 8 bpw · AR · N02 texte](data/lfm3/ordered-0.jsonl) | 3 | 8192 | 512 / 128 | 2119,95 | 66,11 | 241,9 | 242,0 | 2162,8 | 2165,3 | 2891 | 0,0 | 0,0 |
| [LFM3 8 bpw · DFlash2 ×3 · N02 texte](data/lfm3/ordered-3.jsonl) | 3 | 8192 | 512 / 128 | 1977,25 | 97,94 | 259,3 | 259,4 | 1556,3 | 1562,0 | 3557 | 0,0 | 0,0 |
| [LFM3 8 bpw · AR · N02 code](data/lfm3/ordered-0.jsonl) | 3 | 8192 | 516 / 128 | 2016,92 | 66,15 | 256,2 | 256,3 | 2176,0 | 2185,4 | 2892 | 0,0 | 0,0 |
| [LFM3 8 bpw · DFlash2 ×3 · N02 code](data/lfm3/ordered-3.jsonl) | 3 | 8192 | 516 / 128 | 1889,09 | 149,80 | 273,5 | 273,6 | 1121,4 | 1127,4 | 3557 | 0,0 | 0,0 |
| [LFM3 8 bpw · AR · N77](data/lfm3/lshar-8-23.jsonl) | 3 | 8192 | 512 / 128 | 2033,30 | 64,36 | 252,2 | 252,3 | 2225,5 | 2286,9 | 2912 | 0,0 | 0,0 |
| [Nano 2,12 bpw · turboderp AR](data/nano/nano-k2.jsonl) | 3 | 2048 | 514 / 32 | 83,69 | 22,62 | 6143,6 | 6143,7 | 7514,4 | 7768,4 | 12891 | 9378,9 | 0,0 |
| [Nano 2,12 bpw · WynnD QAD AR](data/nano/nano-k2.jsonl) | 3 | 2048 | 514 / 32 | 83,34 | 22,52 | 6169,0 | 6169,1 | 7545,5 | 8179,3 | 12875 | 9346,6 | 0,0 |
| [Qwen4 v3 12GB · AR code](data/qwen4/qbt-ar-ctrl.jsonl) | 2 | 2048 | 527 / 64 | 288,18 | 34,72 | 1838,1 | 1838,2 | 3652,8 | 3723,5 | 11145 | 49,8 | 0,0 |

## Rendement des cycles spéculatifs

Sur les séries chaudes retenues, sommes des compteurs et débits calculés sur l’ensemble de la série. L’acceptation donne les propositions acceptées divisées par celles soumises. Le coût par bloc inclut tout le temps de décodage, y compris les corrections et les fins de tour. Le rendement représente les sorties après le premier jeton divisées par le nombre de blocs, y compris d’éventuels jetons produits en fin de séquence hors du bloc. Il ne faut pas l’interpréter comme un nombre de propositions acceptées.

| Série | Acceptées / proposées | Acceptation | Blocs | Sorties / bloc | ms / bloc |
| --- | ---: | ---: | ---: | ---: | ---: |
| [LFM3 v2 5 bpw · DFlash2 ×3 · N02 texte](data/lfm3/ordered-3.jsonl) | 180 / 597 | 30,15 % | 201 | 1,90 | 16,05 |
| [LFM3 v2 5 bpw · DFlash2 ×3 · N02 code](data/lfm3/ordered-3.jsonl) | 252 / 378 | 66,67 % | 126 | 3,02 | 16,37 |
| [LFM3 8 bpw · DFlash2 ×3 · N02 texte](data/lfm3/ordered-3.jsonl) | 189 / 567 | 33,33 % | 192 | 1,98 | 20,26 |
| [LFM3 8 bpw · DFlash2 ×3 · N02 code](data/lfm3/ordered-3.jsonl) | 255 / 372 | 68,55 % | 126 | 3,02 | 20,21 |
| [Qwen4 v3 12GB · MTP1 avant](data/qwen4/qbt-slim-56-q4.jsonl) | 245 / 385 | 63,64 % | 385 | 1,65 | 58,65 |
| [Qwen4 v3 12GB · MTP1 après](data/qwen4/qbt-slim-56-q4.jsonl) | 245 / 385 | 63,64 % | 385 | 1,65 | 44,11 |
| [Qwen4 v3 12GB · MTP1 · compte avant](data/qwen4/qbt-slim-56-q4.jsonl) | 310 / 325 | 95,38 % | 325 | 1,95 | 56,02 |
| [Qwen4 v3 12GB · MTP1 · compte après](data/qwen4/qbt-slim-56-q4.jsonl) | 310 / 325 | 95,38 % | 325 | 1,95 | 43,66 |
| [Cyber-Frost v2 12GB · MTP3 avant](data/qwen4/qbt-slim-56-cyb.jsonl) | 270 / 460 | 58,70 % | 360 | 1,76 | 67,74 |
| [Cyber-Frost v2 12GB · MTP3 après](data/qwen4/qbt-slim-56-cyb.jsonl) | 270 / 460 | 58,70 % | 360 | 1,76 | 53,13 |
| [Cyber-Frost v2 12GB · MTP3 · compte avant](data/qwen4/qbt-slim-56-cyb.jsonl) | 435 / 445 | 97,75 % | 200 | 3,17 | 74,76 |
| [Cyber-Frost v2 12GB · MTP3 · compte après](data/qwen4/qbt-slim-56-cyb.jsonl) | 435 / 445 | 97,75 % | 200 | 3,17 | 63,43 |

## Démarrage

Mesure de chargement côté processus en ms, séparée du temps de requête. Chaque processus est compté une seule fois. Mémoire au chargement et lectures de démarrage en Mio. L’ordre alterné entre variantes limite le biais de cache disque sans garantir une lecture à froid du support.

| Variante | Processus | Durée | p95 | Empreinte médiane | Lu |
| --- | ---: | ---: | ---: | ---: | ---: |
| [LFM3 v2 5 bpw · AR initial froid](data/reference/baseline.jsonl) | 2 | 263,5 | 265,0 | 2108,5 | 0,0 |
| [LFM3 v2 5 bpw · DFlash2 ×3 initial froid](data/reference/baseline.jsonl) | 2 | 377,0 | 396,5 | 2673,5 | 323,3 |
| [LFM3 8 bpw · AR initial froid](data/reference/baseline.jsonl) | 2 | 430,5 | 556,7 | 2633,0 | 1209,2 |
| [LFM3 8 bpw · DFlash2 ×3 initial froid](data/reference/baseline.jsonl) | 2 | 416,9 | 422,9 | 3198,0 | 0,0 |
| [Qwen4 v3 12GB · AR initial froid](data/reference/baseline.jsonl) | 1 | 2768,3 | 2768,3 | 11012,1 | 10857,4 |
| [Qwen4 v3 12GB · MTP1 initial froid](data/reference/baseline.jsonl) | 1 | 2288,5 | 2288,5 | 11550,6 | 11348,8 |
| [Nano turboderp 2,12 bpw · AR initial froid](data/reference/baseline.jsonl) | 1 | 784,9 | 784,9 | 3489,6 | 3295,2 |
| [Nano turboderp 2,12 bpw · MTP1 initial froid](data/reference/baseline.jsonl) | 1 | 823,9 | 823,9 | 3570,6 | 3364,1 |
| [Muse 3 bpw · N43 avant](data/muse/muse-paired.jsonl) | 5 | 1894,6 | 2123,9 | 10185,5 | 10009,8 |
| [Muse 3 bpw · N43 après](data/muse/muse-paired.jsonl) | 5 | 1903,5 | 1908,6 | 10185,7 | 10010,0 |
| [Muse 3 bpw · N82 avant](data/muse/mbqmm3-pairs.jsonl) | 5 | 1895,6 | 1920,4 | 10237,0 | 10008,8 |
| [Muse 3 bpw · N82 après](data/muse/mbqmm3-pairs.jsonl) | 5 | 1870,6 | 2293,5 | 10237,3 | 10008,8 |
| [Qwen4 v3 12GB · MTP1 avant](data/qwen4/qbt-slim-56-q4.jsonl) | 5 | 2728,7 | 3781,9 | 11617,5 | 11340,9 |
| [Qwen4 v3 12GB · MTP1 après](data/qwen4/qbt-slim-56-q4.jsonl) | 5 | 2742,0 | 3352,5 | 11618,1 | 11339,7 |
| [Cyber-Frost v2 12GB · MTP3 avant](data/qwen4/qbt-slim-56-cyb.jsonl) | 5 | 2749,2 | 2773,9 | 11623,7 | 11357,8 |
| [Cyber-Frost v2 12GB · MTP3 après](data/qwen4/qbt-slim-56-cyb.jsonl) | 5 | 2727,6 | 2879,4 | 11623,6 | 11358,1 |
| [LFM3 v2 5 bpw · AR · N77](data/lfm3/lshar-5-23.jsonl) | 3 | 334,7 | 918,2 | 2129,6 | 0,0 |
| [LFM3 8 bpw · AR · N77](data/lfm3/lshar-8-23.jsonl) | 3 | 328,5 | 571,2 | 2654,1 | 0,0 |
| [Nano 2,12 bpw · turboderp AR](data/nano/nano-k2.jsonl) | 3 | 691,0 | 703,4 | 3294,4 | 3268,5 |
| [Nano 2,12 bpw · WynnD QAD AR](data/nano/nano-k2.jsonl) | 3 | 732,5 | 742,7 | 3279,5 | 3182,4 |

## LFM2.5 Embedding 350M

Modèle commun `f35ae2c9`, contexte 512 par texte, sortie de 1 024 dimensions, CPU hôte et accélération Metal sur M5. Cinq paires sur secteur, ordre alterné. Les jetons sont les cumuls du lot. Les colonnes de temps et de ressources suivent les mêmes conventions. Les variations ici comparent le temps de Blood à celui de Rust, à données identiques. Les lignes courtes et longues concernent le même mode de calcul. Le générateur de texte ne participe pas à ces mesures.

| Lot | Jetons | Rust, ms | Blood, ms | Variation | p95 Blood | Pic Blood | Lu Blood | Δ swap Blood | Cosinus min. |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [Court ×1 à froid](data/embeddings/e23-rust-5.jsonl) | 15 | 46,9 | 10,3 | -79,15 % | 11,5 | 784 | 0,0 | 0,0 | 0,999998775 |
| [Court ×1 à chaud](data/embeddings/e23-rust-5.jsonl) | 15 | 6,9 | 8,1 | 16,05 % | 9,6 | 1069 | 0,0 | 0,0 | 0,999998775 |
| [Court ×4 à chaud](data/embeddings/e23-rust-5.jsonl) | 65 | 28,6 | 11,0 | -62,00 % | 11,7 | 1069 | 0,0 | 0,0 | 0,999998447 |
| [Court ×8 à chaud](data/embeddings/e23-rust-5.jsonl) | 116 | 54,3 | 14,0 | -74,93 % | 14,5 | 1069 | 0,0 | 0,0 | 0,999997922 |
| [Long ×1 à chaud](data/embeddings/e23-rust-5.jsonl) | 295 | 18,8 | 36,8 | 95,52 % | 39,9 | 1069 | 0,0 | 0,0 | 0,999998998 |
| [Long ×4 à chaud](data/embeddings/e23-rust-5.jsonl) | 1265 | 81,8 | 150,4 | 83,77 % | 164,6 | 1069 | 0,0 | 0,0 | 0,999998733 |
| [Long ×8 à chaud](data/embeddings/e23-rust-5.jsonl) | 2236 | 145,9 | 260,0 | 78,92 % | 263,5 | 1069 | 0,0 | 0,0 | 0,999998583 |

Le [corpus bilingue indépendant](data/embeddings/bilingual-full23.jsonl) donne 192 vecteurs, un cosinus minimal de 0,999993827 et les 256 mêmes décisions de classement que Rust. Les deux moteurs placent 252 réponses attendues en tête. Quatre requêtes sont donc en échec des deux côtés.

## Image et SVG

Qwen-Image 2.1 Turbo 4 bits, 512 × 512, huit étapes, graine 42, secteur. N71 mesure tout le processus, de son lancement à sa sortie. Cinq paires comprenant le premier passage et quatre relances. Pour Unlimited-SVG 8 bpw, le banc sur batterie vérifie une sortie déterministe de 210 jetons, l’annulation après 16 jetons et la reprise.

| Charge | n | Durée | p95 | Pic | Lu | Δ swap |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Image avant](data/media/img-attn-five.jsonl) | 5 | 42074,6 | 43621,6 | 3985 | 6324,5 | 0,0 |
| [Image avant · premier lancement](data/media/img-attn-five.jsonl) | 1 | 42074,6 | 42074,6 | 3985 | 6819,8 | 0,0 |
| [Image avant · relances](data/media/img-attn-five.jsonl) | 4 | 42195,9 | 43621,6 | 3981 | 6284,9 | 0,0 |
| [Image après](data/media/img-attn-five.jsonl) | 5 | 27724,3 | 29156,1 | 3984 | 7070,0 | 0,0 |
| [Image après · premier lancement](data/media/img-attn-five.jsonl) | 1 | 29156,1 | 29156,1 | 3984 | 8039,3 | 0,0 |
| [Image après · relances](data/media/img-attn-five.jsonl) | 4 | 27675,9 | 28178,9 | 3979 | 6871,5 | 0,0 |

Écart médian des paires sur la durée totale de l’image, -34,71 %. Le rapport entre les deux médianes donne -34,11 %. Les dix fichiers de cette série et les huit générations complètes du [pilote](data/media/img-attn-pilot.jsonl) concordent octet par octet.

| Charge | n | Durée | p95 | Pic | Lu | Δ swap |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [SVG référence · premier lancement](data/media/svg-paired.jsonl) | 1 | 11576,1 | 11576,1 | 4489 | 3906,1 | 0,0 |
| [SVG référence · relances](data/media/svg-paired.jsonl) | 3 | 10732,4 | 11030,2 | 4490 | 0,0 | 0,0 |
| [SVG référence · après annulation](data/media/svg-paired.jsonl) | 1 | 10589,2 | 10589,2 | 4490 | 0,0 | 0,0 |
| [SVG contrôle · premier lancement](data/media/svg-paired.jsonl) | 1 | 10729,3 | 10729,3 | 4489 | 0,0 | 0,0 |
| [SVG contrôle · relances](data/media/svg-paired.jsonl) | 3 | 10553,1 | 10730,3 | 4489 | 0,0 | 0,0 |
| [SVG contrôle · après annulation](data/media/svg-paired.jsonl) | 1 | 10664,9 | 10664,9 | 4489 | 1,1 | 0,0 |

Pour les réponses Muse DFlash2, les essais d’API réels et les limites matérielles, voir le [bilan](MORNING_REPORT.md), le [protocole Muse](../muse-blood.md) et le [journal de la campagne](EXPERIMENTS.md). Les mesures ci-dessus datent des révisions indiquées dans ces documents. Elles ne constituent pas une nouvelle campagne de débit sur le paquet de redistribution.
