# Muse Glimmer dans Trellis Blood sur M5 — 26 décembre 2026

## Périmètre et références

La [PR Rust 329](https://github.com/0xZKnw/trellis/pull/329) et sa [suite 330](https://github.com/0xZKnw/trellis/pull/330) ajoutent Muse après `bc0dff5b`. Leur référence figée est `ed21c13e`, en particulier les [essais du 24](https://github.com/0xZKnw/trellis/blob/ed21c13e31546cdfaa95108e7a849a26aa9dfe99/docs/research/2026-12-24/muse-glimmer-support-et-optimisations.md) et [du 25](https://github.com/0xZKnw/trellis/blob/ed21c13e31546cdfaa95108e7a849a26aa9dfe99/docs/research/2026-12-25/muse-glimmer-optimisations-lossless.md). Les mesures de la PR sur « Hello » à 64 jetons sont des repères externes, pas des mesures de cette campagne. Son chemin spéculatif est glouton. Les résultats N22 et N43 de [Blood](nightshift/EXPERIMENTS.md) couvrent le tampon circulaire et les lectures EXL3 AR. Le profil de N43 situe l'essentiel du temps dans les projections.

Base Blood `99c3560`, compilateur 0.0.23 en release, Apple M5 24 Gio sur secteur, macOS 27.2. Cible locale [Honkware 3,0 bpw](https://huggingface.co/Honkware/Muse-Glimmer-1.5-30B-exl3-3.0bpw) à `43024710`. Seul ajout de poids pour cette demande, le petit [assistant 3,0 bpw](https://huggingface.co/Honkware/Muse-Glimmer-1.5-30B-assistant-exl3-3.0bpw) à `0bf84e09`, 1 387 982 328 octets, SHA-256 `395c4c6dc18fe7479229feb2d334fdc090fc468135c1b012ca84d86458487c2f`. Tous les essais suivent le [protocole d'isolation](nightshift/PLAN.md), stockage de test indépendant, un seul modèle cible à la fois.

## MB-01 — capacité et mémoire

- Les deux configurations annoncent 1 048 576 positions. La réservation globale au démarrage demanderait 13 Gio rien que pour les couches globales en FP16. Hypothèse à vérifier sur la base de N22 et de MUSE-RAM-12, une réservation progressive des 13 couches globales et un anneau pour les 39 couches locales conservent les résultats à coût proportionnel aux données utilisées.
- Vérifier les bornes, le refus explicite des positions hors plage et des budgets impossibles, la croissance sans alias et les retours arrière autour des fins de fenêtre et au-delà de 32 768. Tester les indices de fin de capacité sur données synthétiques, puis le chargement à capacité maximale avec une requête réelle courte. Mesurer séparément la longueur effectivement calculée et l'empreinte, sans promettre de remplir 1 Mio sur 24 Gio. Tester une poursuite, une annulation et la récupération.

## MB-02 — projections TensorOps et lots

- MUSE-FRAC-QMM-03 et MUSE-QMM-SMALL-08/13 utilisent des lots sur les mêmes matrices Mul1, y compris les débits demi-entiers. Hypothèse, réutiliser les lectures sur M lignes et éviter les attentes entre lignes pour le préremplissage et la vérification. Mesurer compilation et exécution séparément.
- Vérifier les formes réelles, les queues, les lignes 1 à 16, les tailles de préremplissage et le repli. Comparer les sorties finies aux projections actuelles et à une référence indépendante. Pour split-K à huit groupes, contrôler la dérive (repères PR 1,64e-4 en L2 relatif et 0,0039 en valeur absolue sur ses fixtures). Garder un chemin de repli. Contrôler aussi les logits, le KV à entrées communes et les décisions gloutonnes avant de retenir un changement numérique.

## MB-03 — DFlash2 avec validation par la cible

- MUSE-DFLASH2-04/06/09 permettent une proposition par bloc de 16 et une vérification par la cible des jetons jusqu'au premier désaccord. Capturer les états après les couches 1, 13, 25, 37, 49. N'engager que le préfixe validé dans les caches. Vérifier les limites de budget, le premier désaccord, les refus tardifs, l'acceptation totale, les arrêts, l'annulation, la réinitialisation et le chemin sans assistant. Ne pas changer le tirage à température positive.
- Utiliser les tests Blood ciblés, puis `lfm3_blood bridge MODEL --context-length N [--dflash2 DIR]` et vérifier chaque requête face à AR. Comparer les hachages des jetons et le texte du flux. Isoler « Hello » 64 jetons et une matrice de prompts de la PR, puis un contexte plus long. Mesurer acceptations, vérifications, erreurs, premier jeton, préremplissage, décodage utile et temps total. Échauffement hors série puis trois paires alternées pour le pilote et cinq pour la confirmation si comparable. Si un exécutable Rust de la PR peut être compilé dans un dossier jetable, reproduire le même protocole. Documenter les écarts de format et de révision.

Les décisions et journaux expurgés seront liés ici à chaque étape.
