# Qualité sur documents longs avec identifiants structurés

Mesures du 13 décembre 2026. M5 24 Gio sur secteur, Trellis 2.0.65, modèle Mia-AiLab Qwen4-35B-A3B EXL3 v2 12GB de la [campagne précédente](../README.md). Décodage glouton sans réflexion, plafond de 24 tokens, pas de réutilisation de cache, MTP désactivé. La longueur indiquée est celle du document lu avant sélection. Seuls les extraits sont transmis au modèle. Aucune réécriture des réponses. Le score exige l’égalité exacte après retrait des espaces extérieurs.

## Défauts reproduits

Les cinq erreurs de la version U2 ont été vérifiées par empreinte. Trois valeurs correctes portaient des marqueurs de gras. Les deux autres réponses donnaient sept dossiers pour six. Une sonde de sélection a aussi mis en évidence des variantes de casse omises, des corrections distantes citant seulement un identifiant secondaire et des preuves perdues après trois renvois.

[Premier essai](development.json). V1 produit 109 réponses correctes sur 130. La règle trop large reconnaît arm64 comme une clé fréquente et provoque 20 replis. Une réponse arrondit une taille à 70 000 000. L’échec reste dans le rapport. [Empreintes V1](v1.sha256).

[Second essai](development-b.json). V1b demande les chiffres exacts sans arrondi pour les comparaisons d’empreintes avec une consigne numérique explicite. Pour remonter les liens, l’identifiant initial doit comporter au moins trois chiffres. Les comptages utilisent des lignes numérotées. Les seules suppressions de doublons explicites concernent les lignes strictement identiques dans les questions sur des éléments distincts. Sur les 130 cas de développement, V1b obtient 130/130 contre 125/130 pour U2. Le rapport combine 90 réponses U2 et 20 réponses V1 à prompts identiques contrôlés, et 20 nouvelles générations. Il s’agit du jeu qui a servi au réglage. [Empreintes V1b](v1b.sha256).

## Protocole sur questions inédites

La série emploie les 118 notes Desktop du dépôt à la révision 7e4cbf879. Dix questions comparent les tailles de véritables DMG désignés par leurs empreintes. Cinquante questions portent sur des enregistrements synthétiques insérés en différents endroits dans ces notes. Les données sont générées avec la graine 131075. Ces tâches ne mesurent pas la capacité à résumer un document ou à maintenir une conversation sur toute sa longueur.

Les deux modes utilisent le même binaire. Les entrées identiques au sein d’une paire sont exécutées une seule fois après contrôle de l’empreinte du prompt. L’ordre alterne entre les modes pour les autres cas. Les replis sur le document intégral et dépassements de 4 096 tokens avant enveloppe de chat sont comptés comme non servis. Le délai au premier texte inclut la sélection et la communication avec le bridge, hors chargement du modèle et lecture du document. La présence des preuves ne suffit pas à garantir une réponse correcte. Les gains sont comparés au sélecteur U2, sans référence intégrale.

## Résultats avant regroupement des événements

[Mesures sur Desktop](fresh.json), sources de 170 365 à 170 725 tokens. V1b conserve les 32 succès d’U2. Les preuves attendues sont présentes dans les 60 extraits V1b. Les dix cas avec trois renvois et les dix corrections trouvent aussi leurs preuves avec U2. Ces vingt paires ont produit le même texte d’entrée dans les deux modes.

| Type de demande | U2 | V1b |
|---|---:|---:|
| Comparer deux DMG | 9/10 | 10/10 |
| Compter 9 à 18 dossiers | 0/10 servis | 10/10 |
| Compter des dossiers distincts | 3/10, deux replis | 10/10 |
| Trois renvois | 10/10 | 10/10 |
| Corrections par renvoi | 10/10 | 10/10 |
| Dossiers encore actifs | 0/10 | 5/10 |
| **Résultat strict** | **32/60** | **55/60** |

Sur les 28 paires exécutées séparément dans les deux modes, le délai moyen passe de 0,790 à 0,820 s. La préparation passe de 4,67 à 13,18 ms. Ce relevé unique par requête ne démontre pas une accélération. Douze cas U2 auraient exigé un contexte complet et n’ont pas été envoyés à Qwen. Ils sont conservés dans le dénominateur, sans inventer leur temps ni leur réponse.

## Regroupement des événements

Pour le décompte d’identifiants actifs ou inactifs, V3 reconnaît un ensemble limité de formulations explicites en français et en anglais. Le premier événement doit rattacher le dossier au groupe demandé. Les événements sont regroupés par identifiant, l’ordre au sein de chaque dossier est conservé et les dossiers sont classés d’après le dernier état. Les textes sources restent visibles. Le modèle reçoit ainsi des listes numérotées déjà classées. Ce prétraitement déterministe fait une partie du raisonnement. La génération n’est donc pas une mesure de la capacité de Qwen à inférer seul les changements d’état. Les lignes non reconnues, les dates explicites ou une appartenance ambiguë empêchent ce classement. Les limites de la sélection initiale continuent à s’appliquer.

Le pilote relit les dix cas de statut du test Desktop et ajoute trente historiques inédits avec des retraits, des réactivations, des événements entrelacés et des groupes vides. Les historiques synthétiques sont écrits en français ou en anglais. Un oracle indépendant applique les événements dans leur ordre d’apparition pour calculer l’ensemble actif et vérifier les preuves. Les 180 requêtes non concernées des deux séries précédentes ont conservé exactement le même prompt.

[Rapport V3](states.json). Après classement en deux listes numérotées, les dix cas précédents passent de 5/10 à 10/10. Sur les trente historiques de la graine 34128, V1b répond correctement 1/30 fois sans classement, V3 25/30 fois avec classement. Le contrôle atypiquement faible de V1b se limite à cette tâche de suivi de statuts. V3 conserve la seule réussite de ce contrôle. Il reste trois erreurs de format avec un premier nombre juste et deux erreurs de décompte. Les deux modes ont reçu toutes les preuves. Premier texte moyen 0,813 s contre 0,778 s sur ces 30 cas. [Empreintes V3](v3.sha256).

La révision suivante conserve l’historique puis sépare une seule liste finale numérotée, limitée aux identifiants dans l’état demandé. Pour les questions qui exigent des chiffres seuls, elle rappelle le format. Elle n’écrit pas de total. Les numéros de ligne renseignent néanmoins sur la longueur de la liste. Elle ne s’applique qu’aux statuts reconnus et suppose que l’ordre du document est chronologique.

[Rapport V4](confirmation.json). Les quarante historiques qui ont servi aux réglages passent de 35/40 avec V3 à 40/40 avec V4. Les trente derniers cas proviennent de la graine 34129, sur des sources de 170 440 à 170 796 tokens. Les questions portent cette fois sur les dossiers actifs ou inactifs. Chaque mode reçoit les événements nécessaires et génère une réponse pour les trente cas. Les deux modes sont exécutés séparément sur ces trente questions.

| Mesure sur les 30 derniers cas | Liste chronologique V1b | Historique et liste finale V4 |
|---|---:|---:|
| Exactes | 6/30 | 29/30 |
| Dont français | 5/15 | 15/15 |
| Dont anglais | 1/15 | 14/15 |
| Succès du contrôle préservés | 6/6 | 6/6 |
| Tokens transmis au moteur en moyenne | 281,3 | 308,8 |
| Préparation moyenne | 20,5 ms | 21,6 ms |
| Premier texte moyen | 0,770 s | 0,800 s |
| Fin de réponse moyenne | 1,186 s | 0,836 s |

Le Mac est passé du secteur à la batterie au cours du test. Aucun gain stable de latence n’est établi. L’erreur de l’indice 69 concerne le groupe TZ8153. Quatre dossiers ont été désactivés et trois ont ensuite été réactivés. La liste finale des inactifs contient bien le seul dossier PT51470. Le modèle a répondu 3. Ce diagnostic ne prouve pas le mécanisme interne de l’erreur.

La dernière série obtient **96,7 %** sur ces cas synthétiques. Le score de 130/130 du jeu de réglage ne mesure pas la qualité hors de ce jeu. Les résultats des différentes séries ne sont pas cumulés. Le délai au premier texte ne mesure pas le traitement intégral par Qwen4 de 170k tokens. Aucun rapport d’accélération vis-à-vis du contexte complet n’est calculé ici.

## Reproduction

Utiliser Python 3.12.16 et le tokenizer 0.23.1 dans l’environnement du projet, le binaire et le dossier de modèle locaux, depuis la racine. Le rapport U2 doit correspondre au même modèle, au même tokenizer et au même binaire. Les sorties doivent utiliser des chemins libres. Les rapports historiques de V1 et V3 restent les traces des versions intermédiaires. Le code courant emploie la présentation finale V4.

```sh
export MLXL3_QWEN4_PREFIX_STORE=0
D=docs/measurements/prompt-selection-20261213/long-quality
python -m benchmarks.context_quality "$BIN" "$MODEL" development.json --replay "$D/probe.json"
python -m benchmarks.context_quality "$BIN" "$MODEL" desktop.json
python -m benchmarks.context_quality "$BIN" "$MODEL" confirmation.json --states "$D/quality-v3/states.json"
```

La commande de confirmation réutilise les réponses du contrôle V1b archivées pour les quarante premières questions après vérification des empreintes. Elle régénère les quarante réponses du candidat et exécute les deux modes sur les trente nouvelles questions. Le champ `control` de ce rapport représente toujours V1b, y compris pour les quarante premiers cas. Pour comparer à V3, lire `candidate` dans [states.json](states.json).

[Empreintes avant la dernière campagne](v4.sha256) et [après annotations de types](final.sha256). Les 250 prompts correspondant aux résultats retenus ont été recomposés et leurs empreintes comparées aux prompts exécutés. Ce contrôle ne rejoue pas le GPU. Les résultats sont locaux, le mode est uniquement disponible dans le banc Python avec `ask --structured`. Aucun changement à l’app installée.
