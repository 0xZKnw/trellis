# Mistral 5 Nano : décodage et MTP1 sur WynnD QAD 2,12 bpw

**Le seuil de 30 tok/s n’est pas confirmé.** Sur `lower_bound`, MTP1 accepte les 34 propositions et atteint 28,33 tok/s en médiane avec le cache adaptatif. Sur le récit, 89 refus sur 149 fenêtres annulent l’avantage des bonus. Le décodage classique reste le réglage par défaut. La [tête intégrée](../../modeles/nemochonk.md#mtp1-intégré-à-sc-212-bpw-expérimental-moteur-local) est expérimentale. Les variantes LRU à capacité fixe et W‑TinyLFU servent aux essais.

Essai local du 20 décembre 2026 sur M5, 24 Gio, macOS 27.2, MLX 0.32.2. Le modèle est [WynnD QAD, révision `40f86571…`](https://huggingface.co/WynnD/NemoChonk-Nano-95B-A7B-Preview-exl3-2.12bpw-QAD/tree/40f865717ce39936684c4bd5489d67441ef16908). Les [résultats sur turboderp](nano-sc-mtp1-20261220.md) concernent un autre jeu de poids.

## Ce qui change dans les fichiers

Les quatre fichiers de poids installés occupent 28 283 668 550 octets. Leurs SHA-256 correspondent à la révision indiquée. La configuration, le tokenizer, l’index et le manifeste de quantification sont identiques à ceux de [turboderp `df4cf9ec…`](https://huggingface.co/turboderp/NemoChonk-Nano-95B-A7B-Preview-exl3/tree/df4cf9ec9e3922fc3b4ec87c92054971679649f3). L’ordre des tenseurs dans les fichiers diffère. L’inventaire 68c2 compare les 121 680 tenseurs par nom, aux positions propres à chaque fichier, après vérification des formes, des types et des bornes.

- Les 4 148 tenseurs `mtp.*` sont identiques octet par octet. Les 29 198 tenseurs `trellis` hors tête le sont aussi.
- Les données de 28 949 tenseurs `suh`, 28 572 `svh`, 150 `weight` et 2 `write_logit` ont changé. Une même tête de prédiction peut recevoir des états différents et la cible peut choisir d’autres tokens.
- Dans les 28 couches routées, chacun des 512 experts possède deux plages de données. Les deux matrices occupent 1 572 864 octets contigus et leurs quatre vecteurs d’échelles 19 456 octets. Les deux marqueurs `mul1` sont rangés à part. Aucun des 14 336 experts n’a la disposition entrelacée utilisée par le lecteur rapide de turboderp.

Le lecteur local valide les deux plages et conserve le codebook MUL1. Il attend la fin de toutes les lectures avant d’admettre les nouveaux experts dans le cache. Une erreur de lecture invalide le lot entier. Le modèle installé reste en lecture seule.

## Références de contenu

Avec les poids WynnD, les quatre réponses du moteur publié 3.0.4 indiquent zéro couche servie par le lecteur groupé et zéro projection dense préparée. La sonde antérieure au correctif refuse de lancer MTP1 avec le message `bundled MTP requires automatic SC decode on M5 with 24 GiB or more`. La même machine exécute MTP1 sur les poids entrelacés.

Les consignes sont celles des essais [67s](nano-sc-mtp1-20261220.md#lecture-des-réponses) et [67j](nano-sc-mtp1-20261220.md#fonctions-python-complètes). Le récit WynnD compte 209 tokens avant EOS pour 42 en entrée. La boulangère trouve bien la lettre, retrouve sa famille et rouvre la boulangerie. La réponse comporte trois paragraphes au lieu des deux demandés. Elle n’explique pas comment la boulangère pouvait ignorer qu’elle avait une fille.

L’explication de l’arc-en-ciel (26 → 318, limite 768) respecte les trois paragraphes demandés. Elle décrit la réfraction, la dispersion et la réflexion interne. La faute « elles la déviant » figure déjà dans la réponse du moteur publié. Ses 64 premiers tokens correspondent au préfixe utilisé pour le contrôle numérique.

La recherche binaire (44 → 68) et la fusion d’intervalles (52 → 100) se terminent toutes deux par EOS. Après inspection des définitions et vérification de leurs empreintes, les tests ont porté sur les fichiers générés par WynnD :

- `lower_bound` donne le même indice que `bisect_left` dans 882 cas : listes triées de 0 à 4 éléments de −2 à 2, cible de −3 à 3.
- `merge_intervals` donne l’union attendue dans 3 616 cas : listes de 0 à 3 tuples d’entiers de −2 à 2, comparées à une grille de demi-entiers. Les entrées restent inchangées. Avec des listes comme paires, la réponse ne garantit pas les tuples demandés : `[[0, 1], [2, 3]]` donne `[[0, 1], (2, 3)]`.

## Vérification de MTP1

Sur le préfixe de l’arc-en-ciel, le calcul individuel et chacune des trois politiques de cache de la sonde produisent les mêmes 262 144 logits finis, bit à bit, à chacune des 89 positions. Les états récurrents et les historiques d’attention sont comparés aux frontières des paires validées et après les refus. Les neuf projections de la tête et un routage de dix experts ont aussi été comparés directement aux projections individuelles. Les 16 réponses CLI (préfixe, récit et deux fonctions, quatre modes) reproduisent les identifiants, les octets et la décision d’arrêt du moteur publié. Pour chaque politique, le bridge a traité quatre requêtes dans un même processus : MTP1, profondeur 2, budget trop grand, puis MTP1. Il a repris le décodage classique pour les deux requêtes centrales et rendu les quatre fois la même réponse sur Paris.

| Réponse complète | Accords / propositions | Bonus émis | Tours de décodage classique → MTP1 | Budget par tour à 30 tok/s |
|---|---:|---:|---:|---:|
| Récit | 60 / 149 | 59 | 208 → 149 | 46,53 ms |
| `lower_bound` | 34 / 34 | 33 | 67 → 34 | 65,69 ms |
| `merge_intervals` | 48 / 53 | 47 | 99 → 52 | 63,46 ms |

Le récit et la recherche binaire se terminent par un bonus qui prédit EOS. La fusion d’intervalles a une dernière décision après sa 52ᵉ fenêtre. Dans les trois cas, compter les accords à la place des bonus émis surestime d’un token le travail économisé.

## Lectures d’experts

Les compteurs ci-dessous couvrent le décodage de la première à la dernière émission. Les deux colonnes de droite comptent des sous-ensembles des demandes de F. Une demande rejetée porte sur la seconde position d’une paire que la cible a refusée.

| Réponse | Classique | MTP1 adaptatif F | LRU 72 | W‑TinyLFU 72 | F : rejetées | F : EOS anticipé |
|---|---:|---:|---:|---:|---:|---:|
| Récit | 12 644 | 18 631 | 16 165 | 14 671 | 5 865 | 122 |
| `lower_bound` | 5 599 | 5 705 | 5 362 | 6 049 | 0 | 106 |
| `merge_intervals` | 7 181 | 7 604 | 7 427 | 8 212 | 423 | 0 |

Sur le récit, les 5 865 paires d’experts demandées par les 89 positions refusées représentent 9,34 Go de données logiques. Après déduction des refus et de la dernière position qui prédit EOS, F retrouve exactement les 12 644 défauts du classique. Ce contrôle vaut aussi pour les deux fonctions. À capacité égale, W‑TinyLFU réduit les demandes de 1 494 paires par rapport à LRU sur le récit, mais en ajoute 687 et 785 sur les fonctions.

## Profil du récit

Sur cette réponse, **le classique reste le plus rapide en médiane**. Les 59 bonus réduisent le nombre de tours de 28 %, mais un tour de F prend 61,56 ms contre 42,18 ms en classique. Il faudrait descendre à 58,88 ms pour égaler la médiane classique, puis à 46,53 ms pour atteindre 30 tok/s. Les plages de débit se recouvrent et la dérive atteint 6,18 % sur LRU. Cette série ne démontre aucun avantage stable de MTP1 en prose.

| Mode | Décodage médian (tok/s) | Six passages (tok/s) | Dérive | Processus médian (s) |
|---|---:|---|---:|---:|
| Classique | 23,708 | 24,662 · 20,575 · 23,497 · 23,308 · 23,918 · 24,070 | +1,79 % | 12,534 |
| MTP1 F | 22,676 | 21,461 · 22,673 · 22,981 · 20,735 · 22,679 · 23,861 | +0,03 % | 12,745 |
| MTP1 LRU 72 | 21,853 | 19,110 · 21,749 · 21,957 · 23,093 · 21,497 · 23,827 | +6,18 % | 13,203 |
| MTP1 W‑TinyLFU 72 | 23,078 | 20,822 · 23,089 · 23,066 · 23,569 · 21,485 · 23,563 | +2,15 % | 12,693 |

### Coût des refus et du cache

Sur F, la sonde mesure 60,97 ms par paire acceptée et 61,57 ms par paire refusée. La seconde ligne est déjà calculée au moment du refus. Les 89 refus représentent environ 5,48 s des intervalles mesurés. Une partie de ce temps sert à produire le token de la cible qu’il fallait de toute façon émettre.

| Mode | Tour (ms) | Proposition (ms) | Corps (ms) | Attente de la première lecture (ms) | Gestion du cache (ms) | Décompressions durant le décodage |
|---|---:|---:|---:|---:|---:|---:|
| Classique | 42,18 | — | 35,94 | 9,68 | 0,31 | 568 |
| MTP1 F | 61,56 | 2,40 | 51,50 | 15,09 | 0,52 | 61 287 |
| MTP1 LRU 72 | 63,88 | 2,59 | 53,49 | 15,76 | 0,36 | 232 122 |
| MTP1 W‑TinyLFU 72 | 60,49 | 2,55 | 50,41 | 12,45 | 0,37 | 276 819 |

Les temps de lecture et de cache sont déjà inclus dans le corps ou la décision. Les valeurs sont des médianes par tour, sauf les décompressions qui sont des médianes par réponse, arrondies à l’unité. Le travail propre à W‑TinyLFU représente 0,24 ms par tour. Sur ce récit, la politique réduit les lectures et le temps d’attente face à LRU. Le surcoût direct de gestion du cache est trop faible pour expliquer l’écart au classique. Les décompressions sont plus nombreuses dans les trois modes MTP1 ; la sonde ne permet pas de leur attribuer une durée.

Le maximum observé atteint 7,441 Go pour le processus et 7,122 Go pour les allocations MLX. Un passage LRU signale 262 144 octets de swap entrant au maximum. Batterie : 46 → 39 %.

## Profil des fonctions Python

Sur `lower_bound`, les 34 propositions sont correctes. La vérification en deux positions ramène la génération de 67 à 34 tours. La médiane de MTP1 adaptatif est de **28,33 tok/s**. Aucun des 24 passages mesurés n’atteint 30 tok/s. La dérive du classique et celle de W‑TinyLFU empêchent de chiffrer un gain stable.

| Mode | Décodage médian (tok/s) | Six passages (tok/s) | Dérive | Processus médian (s) |
|---|---:|---|---:|---:|
| Classique | 21,028 | 20,694 · 18,760 · 16,323 · 21,731 · 21,361 · 21,790 | +15,84 % | 7,031 |
| MTP1 F | 28,326 | 26,514 · 22,775 · 28,580 · 28,589 · 28,199 · 28,453 | +7,31 % | 6,182 |
| MTP1 LRU 72 | 28,114 | 28,134 · 29,668 · 21,314 · 28,093 · 27,766 · 29,201 | −0,15 % | 6,339 |
| MTP1 W‑TinyLFU 72 | 27,942 | 20,277 · 23,737 · 27,855 · 28,029 · 28,272 · 28,747 | +19,10 % | 6,322 |

W‑TinyLFU prend directement 0,55 ms par tour sur 70,53 ms. Même en supprimant ce coût, il resterait environ 4,3 ms à économiser pour atteindre les 65,69 ms par tour nécessaires. Avec 687 demandes supplémentaires, l’attente médiane de la première lecture est pourtant inférieure à celle de LRU (24,57 contre 27,50 ms). Le nombre de défauts ne suffit pas à prévoir le temps d’attente : des lectures se font en parallèle et le système peut déjà avoir les données en mémoire. La sonde relève 61 095 décompressions médianes contre 17 692 avec LRU. Maximum sur les quatre modes : 7,736 Go processus, 7,445 Go MLX, aucun swap entrant. Batterie : 32 → 28 %.

Sur `merge_intervals`, la batterie est passée sous la limite de 25 % après les quatre chauffes et 15 passages valides sur 24. Un passage LRU a atteint 30,506 tok/s. La série est incomplète ; elle ne permet pas de classer les politiques. Les compteurs de lectures proviennent du contrôle de contenu terminé avant cette série.

## Pourquoi W‑TinyLFU perd sur le code

L’essai 68g enregistre les sélections des 28 couches, y compris les secondes positions proposées puis refusées. Le rejeu reproduit les experts manquants et les évictions de W‑TinyLFU dans l’ordre, ainsi que les totaux de hits et de défauts par phase des deux politiques. Chaque couche dispose de 72 places. Le prototype W‑TinyLFU en réserve 12 aux nouveaux venus et 48 aux experts protégés. En sortant de la fenêtre d’entrée, un expert doit avoir été utilisé **strictement plus souvent** que le plus ancien expert en probation pour prendre sa place. Les compteurs sont divisés par deux toutes les 72 positions confirmées.

Sur `lower_bound`, une couche traite dix experts par position. Sa fenêtre d’entrée de douze places peut donc se renouveler très vite. W‑TinyLFU conserve en moyenne 20,1 experts dont le dernier emploi remonte au prompt, contre 8,2 pour LRU. Le compromis apparaît en isolant les demandes satisfaites par une seule politique sur les positions émises :

| Tâche | Résidents datant du prompt, W / LRU | Hits propres à W, dont retour après >12 positions | Hits propres à LRU, dont retour en ≤12 positions |
|---|---:|---:|---:|
| Récit | 10,3 / 5,5 | 2 874 dont 2 513 | 1 888 dont 1 111 |
| `lower_bound` | 20,1 / 8,2 | 1 109 dont 1 003 | 1 810 dont 1 483 |
| `merge_intervals` | 13,8 / 5,8 | 1 577 dont 1 361 | 2 304 dont 1 752 |

W‑TinyLFU retrouve mieux les experts qui reviennent tard. Sur ces deux fonctions, LRU évite davantage de relectures rapprochées. Le récit présente le compromis inverse. Les totaux ci-dessous incluent aussi les lectures des positions refusées et des positions qui prédisent EOS pendant les intervalles chronométrés.

| Rejeu : défauts de cache | Récit | `lower_bound` | `merge_intervals` |
|---|---:|---:|---:|
| LRU par couche | 16 165 | 5 362 | 7 427 |
| W‑TinyLFU initial | 14 671 | 6 049 | 8 212 |
| Accepter aussi les égalités | 14 673 | 5 968 | 7 975 |
| Toujours admettre en probation | 14 690 | 5 682 | 7 593 |
| Diviser les fréquences par deux toutes les 16 positions | 14 621 | 5 744 | 7 845 |
| Toutes les 32 positions | 14 611 | 5 873 | 7 981 |
| Limiter le segment protégé à 24 places | 14 520 | 5 965 | 8 111 |
| Fenêtre de 24, segment protégé de 38 | 14 865 | 5 859 | 8 076 |
| Fenêtre de 36, segment protégé de 26 | 15 057 | 5 673 | 7 962 |
| Effacer uniquement les fréquences à la fin du prompt | **14 259** | 5 626 | 7 625 |
| Effacement + fenêtre de 24 | 14 666 | 5 459 | 7 421 |
| Idem avec égalités admises | 14 671 | 5 453 | 7 371 |
| Effacement + fenêtre de 36 | 14 998 | 5 391 | 7 280 |
| Idem avec égalités admises | 14 957 | **5 296** | 7 310 |

Chaque ligne modifie le réglage initial sauf combinaison explicite. L’effacement laisse les experts et l’ordre des files en place. Il réduit les défauts sur les trois textes ; à lui seul, il laisse encore LRU devant sur le code. Les compteurs du moteur adaptatif F suivent une autre règle : tous les huit pas, la capacité dépend du nombre d’experts réutilisés ; tous les seize pas, les fréquences sont divisées par deux ([`pipeline.rs`](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/native/src/nemochonk/pipeline.rs#L118-L150)).

## Maya et Strata

Lecture des sources à révisions fixes (68h), sans exécution des moteurs tiers. Le choix du moteur compte : les chemins Metal, CUDA et hybrides n’ont ni les mêmes poids ni les mêmes coûts de transfert.

**Maya v1.2.33, `dce6cdc8…`.** Pour Nano, le [moteur GPU](https://github.com/mw00/project-maya/blob/dce6cdc8f0edbfd2caaf15b43bb9ac2ab5343f40/src/nemochonk/gpu/nc_gpu_backend.cu#L20939-L21028) peut initialiser les experts résidents depuis un [profil persistant](https://github.com/mw00/project-maya/blob/dce6cdc8f0edbfd2caaf15b43bb9ac2ab5343f40/src/nemochonk/gpu/nc_gpu_backend.cu#L25942-L26078). Les [promotions hybrides](https://github.com/mw00/project-maya/blob/dce6cdc8f0edbfd2caaf15b43bb9ac2ab5343f40/src/nemochonk/gpu/nc_gpu_backend.cu#L22297-L22303) dépendent du mode, notamment de la reproductibilité et de la répartition CPU/GPU. Quand elles sont actives :

- [À chaque examen d’une couche](https://github.com/mw00/project-maya/blob/dce6cdc8f0edbfd2caaf15b43bb9ac2ab5343f40/src/nemochonk/gpu/nc_gpu_backend.cu#L37243-L37314), le score devient `⌊7 × score / 8⌋ + 4 × usages`. Avec au moins 90 % de hits en VRAM, aucun échange. Sinon, le taux de défauts module les seuils de promotion et le nombre d’échanges.
- [À partir de 16 lignes](https://github.com/mw00/project-maya/blob/dce6cdc8f0edbfd2caaf15b43bb9ac2ab5343f40/src/nemochonk/gpu/nc_gpu_backend.cu#L37473-L37511), Maya examine toutes les couches. Sous ce seuil, elle en visite au plus une éligible par appel, avec quatre échanges au maximum. Cette distinction par taille ne sépare pas nos fenêtres de prompt et de décodage, toutes deux limitées à deux positions.
- La [politique de proposition adaptative](https://github.com/mw00/project-maya/blob/dce6cdc8f0edbfd2caaf15b43bb9ac2ab5343f40/src/nemochonk/nc_draft.cpp#L800-L825) peut aussi suspendre MTP si la profondeur minimale est nulle et si les coûts et accords observés rendent la spéculation défavorable. Pour notre récit, éviter un tour spéculatif peu rentable mérite un essai distinct.

Chez Maya, c’est le chemin **GLM Metal** qui [amorce un cache à partir d’un classement](https://github.com/mw00/project-maya/blob/dce6cdc8f0edbfd2caaf15b43bb9ac2ab5343f40/src/metal/glm_metal_load.cpp#L466-L490), [regroupe les couches par formats et dimensions](https://github.com/mw00/project-maya/blob/dce6cdc8f0edbfd2caaf15b43bb9ac2ab5343f40/src/metal/expert_pool.cpp#L206-L246), puis [choisit le moins récemment utilisé parmi les emplacements disponibles](https://github.com/mw00/project-maya/blob/dce6cdc8f0edbfd2caaf15b43bb9ac2ab5343f40/src/metal/expert_pool.cpp#L374-L422).

**Strata, `1503ce9f…`.** Le [pack NemoChonk Metal](https://github.com/Niko1221/Strata/blob/1503ce9f3b2b175c7b1feb74c1f2dd5cf58656e2/engine/src/nemochonk/pack/metal/nc_engine.mm#L135-L147) mappe la section 4 dans un tampon partagé [lu directement par les noyaux](https://github.com/Niko1221/Strata/blob/1503ce9f3b2b175c7b1feb74c1f2dd5cf58656e2/engine/src/nemochonk/pack/metal/nc_engine.mm#L725-L744). Le mappage ne garantit pas la présence physique de toutes les pages en RAM.

- Le moteur Metal générique, lui, [répartit les emplacements par classes de taille](https://github.com/Niko1221/Strata/blob/1503ce9f3b2b175c7b1feb74c1f2dd5cf58656e2/engine/metal/src/engine/stream.cpp#L415-L461). Il [exclut les lectures en cours et les poids récemment remis au GPU](https://github.com/Niko1221/Strata/blob/1503ce9f3b2b175c7b1feb74c1f2dd5cf58656e2/engine/metal/src/engine/stream.cpp#L293-L308) du choix de la victime. Pour [les lots de plus de huit lignes](https://github.com/Niko1221/Strata/blob/1503ce9f3b2b175c7b1feb74c1f2dd5cf58656e2/engine/metal/src/engine/stream.cpp#L727-L851), les nouveaux experts du prompt restent en queue de LRU pour ménager les résidents du décodage.
- En CUDA, [NCX en mode pool](https://github.com/Niko1221/Strata/blob/1503ce9f3b2b175c7b1feb74c1f2dd5cf58656e2/engine/src/nemochonk/ncx/ncx_main.cu#L1833-L1915) utilise des places temporaires pour les gros lots. Jusqu’à huit lignes, il peut admettre les manquants dans la partie persistante. L’option `NCX_POOL_HEAT` peut laisser un candidat moins fréquent ou à égalité dans la zone temporaire si elle a de la place. Le [choix LRU](https://github.com/Niko1221/Strata/blob/1503ce9f3b2b175c7b1feb74c1f2dd5cf58656e2/engine/src/nemochonk/ncx/ncx_main.cu#L1641-L1657) privilégie une place de taille exacte.

### Transposition aux traces WynnD

Les 28 couches ont la même taille de paire. Les essais 68i à 68i3 simulent donc le partage des places entre couches sous une règle LRU. Un expert reste identifié par **sa couche et son numéro**. Un défaut correspond à une paire qu’il faudrait charger. Les textes, le routage et les refus restent figés.

1. **Profil initial.** L’essai 68i classe les experts par nombre d’usages confirmés sur les deux autres textes. Dans le cache global, remplir 2 016 places évite 236, 382 et 381 défauts au prompt respectivement et ne change aucun total de décodage. Pour ces requêtes isolées, cette initialisation ajoute donc des lectures. Un serveur qui conserve son cache entre requêtes pourrait amortir ce coût différemment.
2. **Ordre des admissions.** Avec deux positions traitées immédiatement par couche, on compte 14 338 / 5 289 / 6 997 défauts à 2 016 places. Or [`Pair::commit`](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/native/src/nemochonk/window.rs#L120-L131) attend la décision de la cible. Les essais suivants respectent l’ordre des événements : première position engagée et seconde préparée dans chaque couche, puis toutes les secondes engagées ou abandonnées. Les références en attente sont conservées même si leur emplacement est réutilisé.
3. **Budget.** Les pics comptent les paires distinctes dans le cache et en attente, y compris au prompt. Les vérifications de 68i3 comparent l’union des références au décompte incrémental à chaque engagement. Le tableau donne les défauts de décodage, puis les pics de paires dans le même ordre.

| Organisation LRU | Récit | `lower_bound` | `merge_intervals` | Pics de paires |
|---|---:|---:|---:|---:|
| 28 × 72 | 16 165 | 5 362 | 7 427 | 2 144 / 2 160 / 2 157 |
| 2 × 1 008 | 15 049 | 5 315 | 7 081 | 2 149 / 2 169 / 2 163 |
| 1 × 2 016 | 14 239 | 5 214 | 6 911 | 2 158 / 2 172 / 2 168 |
| **1 × 2 000** | **14 366** | **5 267** | **6 948** | **2 142 / 2 156 / 2 153** |
| 1 × 1 992 | 14 464 | 5 291 | 6 962 | 2 134 / 2 148 / 2 146 |
| 1 × 1 984 | 14 558 | 5 296 | 6 983 | 2 126 / 2 140 / 2 139 |
| 1 × 1 736 | 16 750 | 5 825 | 8 124 | 1 882 / 1 894 / 1 903 |

À 2 000 places, la moyenne par couche varie de 31,4 à 160,5 sur le récit. Cette souplesse réduit les défauts de **11,13 %, 1,77 % et 6,45 %** par rapport aux 72 places fixes, avec des pics légèrement inférieurs. Retirer au cache les 280 places du pire cas théorique (28 × 10) inverse le résultat sur les trois traces.

**Limite d’intégration.** Pour 117, 102 et 158 demandes, un expert présent lors de la préparation a été évincé avant l’engagement. Le [contrat actuel](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/native/src/nemochonk/grouped.rs#L892-L905) exige une liste de manquants inchangée. Un cache partagé devrait conserver ces références jusqu’à la décision et gérer les lectures en vol. Le rejeu ignore les allocations temporaires, les contraintes de synchronisation GPU, le trafic SSD et les décompressions. Il ne valide ni une limite de RAM générale ni un débit. L’écart sur `lower_bound` représente seulement 95 paires en 34 tours, même avec 100 % d’accords.

## Vérification du moteur sans sonde

Le binaire `trellis` de 68f3 (`77992efaf2d05344bce45b45a42af4128bc05b8ff863fbd41ede5f30112f608a`) reproduit sur les quatre réponses complètes les identifiants, les octets et EOS du moteur publié 3.0.4, en classique et en MTP1. Sur l’arc-en-ciel, MTP1 accepte 102 propositions sur 217. Le bridge donne la réponse attendue à cinq requêtes, dont deux avec repli. Deux contrôles CLI classiques ont été revérifiés après des interruptions dues à des compilations concurrentes ; les six autres et les deux sessions bridge ont été menés à terme dans 68f5. Aucune vitesse n’est déduite de ces tests.

Six tests physiques ciblés passent sur WynnD et deux sur turboderp. Kani vérifie les contrats CPU de géométrie et de bornes des plages ; CBMC contrôle le prédicat C++ de validation des destinations. Les tests de lecture sous sanitizers couvrent également la troncature et l’abandon d’un lot. Ces contrôles ne prouvent pas la correction générale du GPU ni de l’ordonnancement concurrent.

## Comment lire les mesures

La référence de contenu est le moteur 3.0.4 publié, en décodage glouton sur WynnD. La comparaison de vitesse utilise un même exécutable instrumenté pour les quatre modes. Le classique et MTP1 F ont un cache adaptatif. Les prototypes MTP1 L et O emploient chacun 72 places par couche, avec respectivement LRU et W‑TinyLFU. Comparer L et O permet d’examiner l’effet de la politique à capacité égale. F et O diffèrent aussi par leur capacité. Les trois modes MTP1 utilisent `compact-io`, avec une proposition sur 40 960 tokens et une vérification sur 262 144.

Chaque réponse est produite dans un nouveau processus sur batterie, économie d’énergie désactivée. Pour chaque tâche : une chauffe par mode, puis six passages par mode dans les ordres `AFLO`, `OLFA`, `FOAL`, `LAOF`, `ALFO`, `OFLA` (A désigne le classique). La dérive compare la médiane des trois derniers passages aux trois premiers. La sonde relève les compteurs mémoire à chaque émission. Les débits décrivent cette expérience et ne prédisent pas directement les performances d’une application installée.

Le débit de décodage couvre les intervalles entre la première et la dernière émission. Un bonus qui produit le signal de fin (EOS) n’ajoute aucun intervalle. Pour `n` tokens émis en `r` tours après la première émission, le budget moyen par tour à 30 tok/s est de `1000 × (n − 1) / (30 × r)` ms. La durée du processus inclut le chargement, le prompt et la décision d’arrêt.

Une paire manquante désigne les deux matrices d’un expert et leurs échelles. Les paires demandées par une deuxième position refusée ne sont pas admises dans le cache. Leur volume logique se calcule à raison de 1 592 320 octets par paire. Le cache de fichiers et le recouvrement des lectures avec les calculs empêchent d’en déduire un trafic SSD ou un coût temporel. Les compteurs de décompression concernent le processus. Les durées de la sonde sont prises sur l’hôte ; le temps d’attente d’un lecteur peut recouvrir du travail GPU.

Commandes, empreintes et échecs : [journal 68](../../research/2026-12-20/nano-mtp1-qad-et-cache.md#nemochonk-20261220-68--diagnostic-de-mtp1-et-du-cache-sur-la-prose). L’inventaire et les pilotes sont dans `build/nano67/`, les réponses et leurs statistiques dans `build/nano65/qad68*/`.
