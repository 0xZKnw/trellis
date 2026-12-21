# Corrections des quatre défauts de sélection sur contexte long

Le 13 décembre 2026, sur M5 24 Gio sur batterie avec Trellis 2.0.65 et Qwen4-35B-A3B EXL3 v2 12GB. Le mode optionnel `ask --structured` applique ces traitements au document avant de le transmettre au bridge. Le moteur, les poids et l’application installée restent inchangés.

## Vérification des sept cas signalés

Le [diagnostic initial](../quality-v3/audit.json) comparait les requêtes préparées sans appeler le modèle. Le [contrôle après correction](audit.json) vérifie les empreintes des sept mêmes documents. Les sept réponses produites sont strictement exactes. Les deux paires de requêtes auparavant indiscernables ont désormais des empreintes distinctes.

| Défaut | Comportement vérifié |
|---|---|
| Rectification sans identifiant | « Ce dossier » sur la ligne suivante hérite du sujet reconnu. Les deux documents donnent respectivement 2 et 1. |
| Quatre renvois | Le sélecteur parcourt les lignes reliées jusqu’à épuisement des clés, sans revisiter les cycles. Les valeurs 47281 et 91643 sont récupérées. |
| Demande « au départ » | Le premier état explicite de chaque dossier est retenu. Réponse 2, malgré une désactivation ultérieure. |
| Passage de 32 à 33 dossiers | Pour 33 dossiers, la requête préparée passe de 170 999 tokens à 320 avant enveloppe de chat. Le moteur évalue 343 tokens et donne 33 en 0,879 s au premier texte. |

## Contrôle après gel du sélecteur

[24 questions supplémentaires](fresh.json), six par famille. Les faits synthétiques sont répartis dans les 118 notes Desktop du dépôt, graine 34130. Les documents font de 170 442 à 172 604 tokens selon le tokenizer du checkpoint, avant enveloppe et question. Les documents sont sélectionnés côté CPU. Le moteur reçoit 150 à 1 322 tokens après sélection et enveloppe.

| Famille | Exactes | Premier texte moyen |
|---|---:|---:|
| Rectifications locales en français et anglais | 6/6 | 0,691 s |
| De 4 à 16 renvois | 6/6 | 0,610 s |
| État initial après deux retraits | 6/6 | 0,705 s |
| Groupes de 31 à 112 dossiers | 6/6 | 1,685 s |

**24/24 sans repli.** Premier texte moyen 0,923 s, médiane 0,709 s. Les six grands comptages dépassent une seconde, jusqu’à 2,321 s. Une passe par cas après chauffe, sans réutilisation de cache, température 0, top-k 1, réflexion et MTP désactivés, 24 tokens de sortie au maximum. Le délai inclut la sélection et le bridge, hors chargement du modèle et lecture des documents. Le score compare le texte après retrait des espaces extérieurs, sans réparation. Les requêtes intégrales et dépassements de 4 096 tokens avant enveloppe auraient été enregistrés comme non servis. Aucun temps intégral mesuré, aucun facteur d’accélération déduit.

## Portée

Les expressions de reprise prises en charge se trouvent immédiatement après l’enregistrement concerné. Le premier état désigne la première mention de chaque identifiant, dans l’ordre du document. Pour une période intermédiaire reconnue ou un événement ambigu, les lignes liées restent disponibles sans imposer l’état final. Une mention implicite distante ou une formulation non reconnue peut encore échapper à la sélection. Un identifiant partagé par beaucoup de lignes peut donner un extrait long.

Le sélecteur classe les statuts déterministes et numérote les identifiants. Au-delà de 32 lignes il omet le détail des événements des listes classées. Cela facilite le décompte. L’expérience mesure la chaîne entière sur des exemples construits, pas un taux général de fidélité de Qwen4 ou de PHOTON. Les 250 prompts des séries V4 sont identiques par empreinte avant et après correction. Ce contrôle ne constitue pas une nouvelle génération sur ces 250 cas.

## Reproduction

[Script archivé](verify.py.txt), [empreintes de mesure](w1.sha256), [empreintes finales](final.sha256). Python 3.12.16 et tokenizers 0.23.1. La seule modification au pilote après mesure précise le type de la liste de résultats. Les 31 sources, prompts et oracles ont été vérifiés à nouveau. Lancer depuis la racine à notes Desktop inchangées (base 7e4cbf879), en renseignant le binaire et le dossier du modèle et en choisissant des sorties libres.

```sh
export MLXL3_QWEN4_PREFIX_STORE=0
D=docs/measurements/prompt-selection-20261213/long-quality
PYTHONPATH=. python "$D/quality-w/verify.py.txt" "$BIN" "$MODEL" audit.json --audit "$D/quality-v3/audit.json"
PYTHONPATH=. python "$D/quality-w/verify.py.txt" "$BIN" "$MODEL" fresh.json
```
