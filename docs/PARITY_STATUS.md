# Trellis Desktop — parité fonctionnelle sur Mac

## Version 3.1.3, build 150

Le [bilan M5](research/2026-12-27/resultats-m5.md) détaille les comparaisons
de génération, de cache et de scores avec la version 3.1.2. La [qualification
des paquets 3.1.3](research/2026-12-27/desktop-engine-313.md) vérifie séparément
le moteur signé, les deux images et la mise à jour. Les scores contrôlés
portent sur quatre modèles et des préfixes déterminés.

## Version 3.1.0, build 147

Le [guide de migration](MIGRATION.md) décrit la mise à jour depuis la 3.0.9
et l’installation sur Mac Apple Silicon à partir de macOS 15. Les mesures
sur modèles réels ci-dessous concernent les builds de développement 0.1.0.
Elles ne mesurent pas les performances du DMG 3.1.0.

## Build 8, reprise des outils

Le [complément au bilan](research/2026-12-26/nightshift/MORNING_REPORT.md#build-8-du-26-décembre-2026)
couvre la reprise après une erreur locale, les appels tronqués et la limite
de huit étapes par défaut. Le modèle reçoit chaque résultat dans l’ordre.
La [vue compacte](desktop/workbench/agent-recovery.png) montre le diagnostic
sur la ligne de l’outil et la réponse finale au-dessous.

## Build 7, qualification du 26 décembre 2026

Le [bilan de migration](research/2026-12-26/nightshift/MORNING_REPORT.md)
couvre le candidat Blood `acc44107` intégré à Trellis `9b6afcc0`.
Il documente l’import de profils Rust, les réponses et appels d’outils sur
cinq modèles locaux, Muse avec DFlash2 et TensorOps, le test HTTP de
30 minutes et les contrôles du paquet signé localement. Les
[mesures par modèle](research/2026-12-26/nightshift/RESULTS.md)
précisent les cas où les sorties ou les performances diffèrent.

Le périmètre reste celui des familles disponibles sur ce Mac. Une fenêtre
configurée à 1 048 576 positions ne constitue pas un essai à cette longueur.
Les chiffres et empreintes de l’audit initial ci-dessous correspondent au
build 3.

## Audit initial du build 3


**Périmètre** — Bureau macOS Apple Silicon, moteur Metal, ligne de commande et API des familles communes. Les modèles absents restent hors périmètre. Windows, CUDA et les formats QTIP, GLQ, EXLR8 et FITQ suivent les exclusions de l’audit initial.

La base Blood est `b6b4a97769772fbb3d5bf1488a6a6ea170ab5db7`. La référence de code est [Trellis Rust à bc0dff5b](https://github.com/0xZKnw/trellis/tree/bc0dff5bab2745eb86b1b15cdc264600f15041ba). Les essais directs utilisent le moteur Rust 3.0.6 de Trellis Desktop 3.0.9 installé. Les résultats décrivent les configurations essayées sur un M5 de 24 Go. Les essais avec accélération comparent deux modes de Blood. Ils répondent à une question distincte de la comparaison numérique avec Rust.

## Couverture fonctionnelle

**13 parcours sur 13 couverts dans la grille de l’audit macOS.** Elle comprend les neuf lignes ci-dessous, les trois familles d’accélération et Quantization Studio. Chaque lot vaut un point quand le parcours principal est implémenté et testé, un demi-point quand une étape centrale manque et zéro quand il est absent. Le build 2 comptait dix lots complets et trois partiels, soit 11,5/13. Le build 3 apporte les tests natifs du bureau, la relance réelle après mise à jour et la conversion locale en Blood.

Cette grille mesure la présence des parcours et les contrôles décrits ici. Une couverture de 100 % sur cette grille laisse subsister des écarts numériques, des différences de performances possibles et des cas non testés, détaillés plus bas.

## Parcours vérifiés

| Domaine | Changement et contrôle |
|---|---|
| API OpenAI et JSON | Validation de la requête puis de la sortie complète avant diffusion. Sur LFM3 8 bpw, le schéma valide donne 200, le schéma manquant ou avec `$ref` donne 400, une réponse tronquée ou incompatible avec `oneOf` donne 502. Le flux interrompu à un jeton émet une erreur sans fragment de contenu invalide. |
| Compatibilité | Le deuxième tour Ollama avec objet d’arguments, les documents texte Anthropic et les requêtes OpenAI avec `reasoning_content` ou `preserve_thinking` passent en HTTP réel. Les tests CPU couvrent le découpage du raisonnement en flux, les images intercalées, les outils et la file des embeddings. Les appels forcés par nom restent refusés comme dans Rust. |
| Serveur | Essais réels sur `127.0.0.1` et `::1`. Une écoute réseau exige une clé et reste en HTTP clair. Le bureau démarre en local par défaut. Les deux commandes `serve` conservent le PID et l’entrée standard. Les quatre tests de fermeture par SIGTERM couvrent le démarrage et le service actif. Préférer `--api-key-stdin`, la clé passée dans les arguments étant visible dans la liste des processus. |
| Registre et CLI | Enregistrement, inspection, liste et retrait avec contrôle du chemin entre processus. Un dossier vide ou inexistant est refusé. Conversation réelle via alias avec Paris puis Lisbonne, sans effacement des poids. Gestion MCP, Hub et inspection des accélérateurs depuis le paquet. |
| Hub | Recherche et détails sur dépôt public, variantes, branches, révisions et reprise après redémarrage. Le téléchargement du draft LFM3 exige `--install DIR`. La reprise des deux fichiers locaux complets en `.part` a validé 677 605 735 octets, les SHA-256 et les tenseurs avant installation dans un dossier temporaire. Une destination existante a été refusée. Aucun téléchargement de poids pour cette campagne. |
| Agent et projets | Souvenirs dans le prompt, import de dossiers et PDF, cinq extraits au maximum avec sources, conservation des brouillons et des médias, migration et relais en mode Plan. Les branches ne reprennent pas les autorisations. Lecture des ressources des skills à la demande et capture HTML locale après autorisation. |
| Agent Studio | Diff par fichier, édition, restauration, branche privée et application à la source après confirmation. Les tests vérifient la sauvegarde, le refus après modification externe et le contenu du ZIP produit par `ditto`, y compris quand un fichier a disparu du projet. |
| Bureau et Lab | Comparaison avec un seul modèle, réglages par modèle, calibration manuelle et automatique, palette, sélection de fichiers, dépôt et copie SVG. Cinq onglets et quatre filtres testés. Rendus hors écran en français et anglais, clair et sombre, 820 × 600 et 1 440 × 780. |
| Mises à jour | Reprise, taille, somme, signature, installation et relance. LaunchServices a ouvert une application de test signée et isolée pour trois parcours. Mise à jour de 0.1.0 vers 0.2.0, remplacement du moteur par le paquet 0.2.1, puis restauration et relance de 0.1.0 après absence de confirmation pendant 60 s. |

### Interactions macOS du build 3

[Les essais natifs](../desktop/packaging/check_native.py) exercent le dépôt de deux PDF sur un presse-papiers privé, l’extraction PDFKit, la sélection dans un éditeur UTF-8, les annulations et les limites de taille. Le panneau de fichiers reçoit une réponse programmée. Une fenêtre hors écran fait avancer l’animation WebKit et vérifie saisie, clics, captures successives, diagnostic, fichier manquant et annulation. Le compositeur couvre les sélections entre lignes et les doubles et triples clics.

[Les tests audio](../desktop/packaging/check_audio.m) passent sous ASan et UBSan avec des doublures pour les 16 couples d’autorisations, la révocation, l’annulation et l’expiration. Une autorisation tardive ne relance plus un micro annulé. La transcription reste sur l’appareil et sa réponse est rattachée à la conversation d’origine. Le binaire de test n’appelle aucun micro réel.

[Le test de mise à jour](../desktop/packaging/check_updater_launch.py) vérifie que le remplacement ne suit pas une substitution par lien symbolique et que le binaire du moteur installé correspond au binaire signé. L’application de test utilise son propre identifiant et un dossier jetable. Aucune application existante n’a été remplacée.

## Inférence et accélération

**Mise à jour du 26 décembre.** Le [contrôle sur des tours plus longs](research/2026-12-26/nightshift/EXPERIMENTS.md) a trouvé une divergence au 123e jeton sur du code avec LFM3 5 bpw. Le vérificateur DFlash2 reproduit désormais l'ordre de sommation des projections fusionnées du décodage unitaire. Les quatre cas par modèle aux largeurs 1, 2, 3, 6, 7, 8, 14 et 15 passent sur les deux précisions (64 comparaisons de texte, empreinte des ID, longueur et arrêt). Les lots de 2 à 7 et leurs continuations après rejet passent aussi le test des logits complets sur les deux checkpoints. Ces cas ne garantissent pas la couverture de tous les prompts par la présélection Q4. Un cas de texte de 523 jetons avec Qwen4 MTP1 diverge encore du témoin à 128 jetons de sortie.

Sur le paquet signé du build 2, **50 comparaisons sur 50 ont donné le même texte**, pour 64 générations dont 14 témoins sans accélération. Aucune mesure de vitesse n’en est déduite.

Les tests de [check_acceleration.py](../tools/inference/check_acceleration.py) utilisent une graine de 42, `top_p=1`, une pénalité de répétition de 1 et un contexte de 2 048 jetons. Chaque cas compare le texte complet renvoyé dans `assistant_context` avec la génération sans spéculation. Il vérifie aussi que le moteur a réellement émis des propositions.

| Modèles | Réglages | Résultat |
|---|---|---|
| LFM3 1.7B EXL3 5 et 8 bpw | Trois prompts par modèle, températures 0 et 0,55, 75 jetons maximum, DFlash2 désactivé puis largeurs 6, 7, 8, 14 et 15 | 30 comparaisons identiques. Une désactivation du draft reste effective si la requête omet le réglage. |
| Qwen4 35B et Cyber-Frost 35B | Deux prompts par modèle, températures 0 et 0,6, 16 jetons maximum, MTP désactivé puis profondeurs 1, 2 et 3 | 12 comparaisons identiques. L’image, le JSON contraint et `logit_bias` utilisent le décodage ordinaire. |
| Mistral 5 Nano turboderp et WynnD QAD | Deux prompts gloutons et trois échantillonnés par modèle, 16 ou 64 jetons maximum, MTP désactivé puis profondeurs 1 et 2 | [20 comparaisons identiques](research/2026-12-26/nightshift/data/nano/nano-coupled.txt) avec le chemin autorégressif Blood. MTP expérimental sur demande dans les 2 048 premières positions. Le sampling requiert aussi `MLXL3_NEMO_MTP_COUPLED=1`. |

Sur les deux LFM3, Qwen4 et Cyber-Frost, le compteur de jetons réutilisés donne successivement **0, 13, 0, 0, 0** à froid, en prolongement, après changement de conversation, après désactivation puis à la divergence. Sur Qwen4 avec image, le prolongement identique réutilise **95 jetons**. Une image différente de même taille invalide le cache. Le premier jeton concorde avec le calcul sans cache.

Le test de profondeur 3 a révélé une erreur de restauration de l’historique de convolution de Qwen4 après rejet d’une proposition. Metal stockait 24 576 valeurs par instantané. Le moteur en avançait de 32 768 à la lecture. Le correctif aligne la taille et le décalage sur le format Metal. La régression CPU vérifie chaque élément pour toutes les longueurs retenues aux profondeurs 3, 2 et 1. La séquence GPU qui produisait des espaces supplémentaires à température 0,6 passe après correction.

**Mise à jour du 26 décembre, Qwen4 et Cyber-Frost.** Le [nouveau test de vérification MTP](../engine/src/models/qwen4/q4_verify_tests.blood) compare les 248 320 scores, les états récurrents, les clés et valeurs engagées et une continuation en décodage classique. Les neuf combinaisons de longueur et de préfixe retenu passent sur les deux modèles. Qwen4 a aussi passé une reprise traversant le seuil de sélection clairsemée. Les [18 comparaisons du pont](research/2026-12-26/nightshift/data/qwen4/qwen-acceleration.txt) aux profondeurs 1 à 3 incluent maintenant une réponse de 128 jetons. Ces comparaisons portent sur les deux modes du moteur Blood. Les différences avec Rust mesurées plus bas restent à distinguer de ce résultat.

## Quantization Studio

La conversion locale [BF16 vers EXL3 MCG](CLI.md#native-exl3-conversion) utilise le moteur Blood fourni, Metal et Accelerate. Elle fonctionne hors ligne sans Trellis Rust, Python ni MLX. Le bureau et les commandes `trellis quantize` et `lfm3_blood quantize` partagent le même moteur. Le parcours du bureau inspecte la source, décharge le modèle actif, suit l’avancement, valide l’export et l’ajoute au registre. L’écriture finale refuse d’écraser une destination apparue en cours de traitement.

La source acceptée est LFM3 1.7B dense BF16 avec un seul `model.safetensors` et une tête liée aux embeddings. Les matrices utilisent de 2 à 8 bits. Les débits fractionnaires comparent les deux débits entiers voisins sur les activations capturées. Les modules exclus et la table d’embeddings restent en F16. Les convertisseurs propres aux familles absentes de Blood restent hors périmètre.

### Conversion complète

Les deux conversions ont utilisé la même source, les mêmes réglages de calibration WikiText-2 (128 lignes, séquences de 128 jetons) et le même texte de validation séparé. La perplexité et la divergence KL portent sur seulement 43 prédictions. Elles permettent de contrôler le fonctionnement sans établir la qualité générale. Les durées proviennent d’une exécution par configuration.

| Convertisseur | Matrices | Poids quantifiés | Durée | Dossier en octets | PPL source | PPL EXL3 | KL source vers EXL3 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Trellis Rust, référence externe | 142 | 5 bpw | 13 min 52 s | 1 462 342 788 | 21,6365 | 21,8273 | 0,02640 |
| Trellis Blood, moteur signé du build 3 | 142 | 5 bpw | 17 min 02 s | 1 462 146 503 | 21,6408 | 22,8776 | 0,02462 |

**Les deux conversions indépendantes ne sont pas identiques.** Le format des 712 tenseurs concorde pour les noms, les dimensions et les types. Les 144 tenseurs F16 non quantifiés, les 142 marqueurs MCG et les 284 vecteurs d’échelle concordent octet par octet. Chacun des 142 tableaux de codes compressés diffère. Au total, 208 197 353 mots de 16 bits sur 458 096 640 sont identiques (45,45 %). Un mot regroupe plusieurs codes. Ce taux ne mesure pas la qualité du texte. Sur le court extrait, la perplexité après conversion est plus élevée avec Blood et la divergence KL est plus faible.

Le test de Quantization Studio a parcouru l’inspection, la conversion avec le moteur signé, la validation puis l’enregistrement des 142 matrices dans un registre isolé. Le [test du bureau](../tools/desktop_smoke/run_desktop_smoke.py) a découvert cet export, reçu « Lisbonne » en flux, sauvegardé la conversation, repris avec « Paris » et relu les deux réponses. Le serveur local a renvoyé le même contenu par JSON et SSE. Les 15 comparaisons supplémentaires avec DFlash2 aux largeurs 6, 7, 8, 14 et 15 reproduisent le texte des trois générations témoins. Le cache a réutilisé 0, 13, 0, 0 et 0 jetons sur les cinq cas.

Sur un deuxième essai, seules les projections `k_proj` des couches 2 et 4 ont été quantifiées. Le planificateur leur a alloué respectivement 4 et 5 bits, soit **4,5 bits** en moyenne sur ces deux projections. Les 140 autres sont restées en F16. Le moteur a rechargé le résultat. Le registre corrigé affiche bien deux modules pour un seul fichier de poids.

### Vérification du codec

Sur une matrice réelle de 2 048 × 2 048 (`model.layers.0.conv.out_proj` à 5 bits) avec 128 lignes d’activations synthétiques communes, les 2 637 824 octets de poids compressés et d’échelles produits par Blood correspondent exactement à ceux de `mlxl3-convert` à la révision `8defdde5494e`. La comparaison est faite séparément en TF32 sur M5 et en FP32 sur le chemin de repli. Les 14 essais sur matrices synthétiques de 256 × 256 concordent également, de 2 à 8 bits dans les deux modes. L’erreur RMS de sortie sur la matrice réelle est de 0,00675529, identique au calcul de contrôle NumPy.

### Hugging Face

Le chemin distant utilise la commande `hf`. L’inspection publique de `LiquidAI/LFM3-1.7B` a identifié la révision `f72dfe953f534820b0cbbbff63b003fd2d43ced5` et le fichier de poids de 3 457 635 448 octets. La conversion a utilisé les poids déjà en cache. Les tests de téléchargement et de publication avec doublures couvrent la révision épinglée, une somme incorrecte, le refus d’une cible non vide ou de visibilité incompatible et la confirmation de publication privée. Aucun téléversement réel.

### Comparaison directe des sorties numériques

[check_lfm3.py](../tools/inference/models/check_lfm3.py) compare les 128 000 logits de la dernière position pour quatre préfixes imposés par modèle. Les seuils existants sont KL ≤ 0,01, écart absolu maximal ≤ 0,5 et erreur quadratique moyenne sous racine ≤ 0,1. Les seize cas passent. Dans chaque cas, les deux moteurs lisent le même fichier. Les quatre cas de chaque export Blood utilisent le moteur du build 3. Les valeurs suivantes sont les maxima observés.

| Modèle | Premier jeton identique | Cinq premiers dans le même ordre | KL | Écart absolu | Erreur RMS |
|---|---:|---:|---:|---:|---:|
| LFM3 5 bpw converti par Blood | 4/4 | 4/4 | 0,0000383499 | 0,0607157 | 0,0130366 |
| LFM3 mixte, deux projections à 4 et 5 bits | 4/4 | 4/4 | 0,0000194736 | 0,0394797 | 0,0134092 |
| LFM3 5 bpw converti par Rust | 4/4 | 4/4 | 0,0000788548 | 0,056612 | 0,00903346 |
| LFM3 8 bpw installé | 4/4 | 2/4 | 0,000127012 | 0,0941501 | 0,01552 |

[compare_moe.py](../tools/inference/models/compare_moe.py) vérifie séparément une question en français. Les deux exports Nano reproduisent les dix identifiants Rust, fin de séquence comprise. Sur Qwen4 et Cyber-Frost, les 248 320 logits sont finis et le premier choix est le même (8482). Ce contrôle MoE exige le même premier choix. Il n’impose pas les seuils de LFM3.

| Modèle | Recouvrement des cinq premiers | KL | Écart absolu maximal | Erreur RMS |
|---|---:|---:|---:|---:|
| Qwen4 | 4/5 | 0,00000819 | 1,43506 | 0,30286 |
| Cyber-Frost | 5/5 | 0,00002546 | 0,23438 | 0,03508 |

Qwen4 présente donc encore un écart numérique mesurable avec Rust malgré le même premier choix. Cette mesure sur un préfixe ne suffit pas à conclure à l’identité des réponses sur une conversation.

## Reproduction et limites

Voir les [commandes de construction](BUILD_AND_LICENSES.md), les [exemples CLI](../README.md), les [tests de conversion du bureau](../desktop/README.md#native-conversion-checks) et le [serveur](../server/README.md). La CI déclare les vérifications sur les pull requests et sur les envois vers `main`.

- **732 tests Blood réussis** au total, dont 245 moteur en mode release, 410 bureau avec `--guard` et 77 serveur. Les contrôles activés par variables d’environnement pour le matériel et les poids réels ont aussi été lancés séparément sur les chemins décrits. Les suites bureau et serveur passent sous ASan, ainsi que les tests ciblés du moteur. UBSan et l’analyse statique Clang ont couvert les adaptateurs natifs ciblés. Les 48 tests Python des outils et les 6 tests de packaging passent.
- [La vérification CBMC](../tools/proofs/verify_qconvert_codec.sh) valide 295 obligations bornées et atteint 15 objectifs de couverture sur 15. Elle couvre les tailles et accès de l’adaptateur Accelerate pour des largeurs multiples de 128 jusqu’à 8 192 et 2 à 8 192 lignes, ainsi que les calculs d’adresses extraits du shader pour 2 à 8 bits. BLAS et LAPACK sont simulés. Le calcul numérique des bibliothèques et l’ordonnancement Metal restent hors preuve.
- Les tests incluent 6 125 cas de répartition des bits, les 65 536 encodages BF16, le codebook complet, 49 152 signes de la référence NumPy, 672 découpages de flux de raisonnement et 64 comparaisons d’entiers JSON. Les tests et les vérifications bornées ne constituent pas une preuve générale.
- `actionlint`, ShellCheck, Ruff, mypy et `git diff --check` passent. La copie de `llm_api` avec son correctif concorde avec l’amont épinglé. Le lint Blood signale encore des avertissements et conseils. Le SDK macOS 27 signale la dépréciation d’un appel audio existant.
- Le DMG a passé `shasum` et `hdiutil verify`, puis a été monté en lecture seule. La signature ad hoc de l’application est valide. Les trois exécutables et les données de calibration correspondent au paquet local. L’audit Mach-O compte 30 dépendances système sur les trois exécutables. Les tests du registre et de la CLI de conversion passent depuis le volume monté. SHA-256 du DMG du build 3 `51d251bff29c0fccd90eb7dfbb0bc206121868dcbabb577b77cc12dba7b881b8`.
- Les essais hors écran n’exercent pas les gestes physiques dans Finder, les dialogues système réels ou le matériel audio. Le test du presse-papiers utilise une doublure locale.
- Les essais ne couvrent pas les fenêtres de contexte maximales, la qualité de toutes les sorties ni la vitesse. Muse, les embeddings, le SVG et Qwen-Image Turbo n’ont pas fait l’objet d’une nouvelle campagne GPU complète. Les résultats chiffrés proviennent des essais locaux sur le M5.

## Contrôles complémentaires du 26 décembre

Sur le M5 avec Blood 0.0.23, le chemin CLS de LFM2.5 conserve le checkpoint BF16 et arrondit les projections en FP16 comme Trellis. Dans la [comparaison bilingue](research/2026-12-26/nightshift/data/embeddings/bilingual-full23.jsonl), le cosinus minimal face à Rust est de 0,999993827 sur 192 vecteurs. Les 256 premiers résultats et rangs de la cible concordent, avec 252 réponses correctes de chaque côté. Les vecteurs ne sont pas identiques bit à bit. Les lots courts de quatre et huit textes sont plus rapides que Rust. Les longs restent plus lents. Le [journal N75 et N76](research/2026-12-26/nightshift/EXPERIMENTS.md) précise les essais et les limites.
