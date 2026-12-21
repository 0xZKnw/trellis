# Qualité de la sélection au-delà de 128k

M5 24 Gio sur secteur, Trellis 2.0.65, Mia-AiLab Qwen4-35B-A3B-EXL3-v2-12GB. Test local du 13 décembre 2026. Le tokenizer du checkpoint compte les tokens du document avant l’ajout de la question, sans troncature ni tokens spéciaux. Seuls les extraits passent ensuite au moteur. Le test mesure la capacité de la chaîne de sélection et de réponse à traiter des sources longues. Il ne valide pas 128k de KV chez Qwen, ni une architecture PHOTON native.

## Première série

[Rapport brut](quality.json) et [empreintes du banc initial](sources.sha256). 100 questions sur 71 documents distincts, de 136 796 à 181 028 tokens. 50 nouveaux registres de 7 200 ou 8 900 lignes, 30 questions sur un même agrégat de 85 notes de version réelles du moteur (180 926 tokens), 20 questions sur des copies de cet agrégat enrichies de faits synthétiques. Le score est un nombre de réponses exactes après retrait des espaces extérieurs. Le banc conserve la ponctuation, la casse et les erreurs de format. Pas de juge automatique ou de correction après génération.

Le sélecteur Q4 de [la série précédente](../target98/README.md) fournit **81 réponses strictes sur 100**. Il envoie 94 extraits au modèle, dont 84 contiennent toutes les preuves contrôlées. Le score sur les réponses produites est de 81/94, soit 86,2 %. Six replis sur le document complet sont enregistrés comme demandes non servies dans le budget comprimé. Ces six demandes ne sont jamais présentées comme des erreurs de génération.

Les trois comparaisons non exactes donnent le nombre attendu en gras Markdown. L’une poursuit avec une explication. Pour les dix recherches par commit, Q4 retient la puce source et omet celle qui suit avec la taille de l’archive. Les six groupes de plus de trois occurrences franchissent son seuil de rareté. Exemples et réponses détaillées dans les lignes 62, 68, 69, 70 à 79 et 90 à 99 du tableau JSON (indices à partir de zéro).

## Reproduction

Dans l’environnement Python du projet (Python 3.12.16, tokenizers 0.23.1), en renseignant le binaire et le dossier du checkpoint. Choisir deux fichiers de sortie qui n’existent pas. Utiliser le même état des notes du moteur que le commit 7e4cbf879. Les empreintes des documents et des requêtes sont conservées.

```sh
export MLXL3_QWEN4_PREFIX_STORE=0
python -m benchmarks.context_long "$BIN" "$MODEL" quality.json
python -m benchmarks.context_long "$BIN" "$MODEL" probe.json --baseline quality.json
```

Inférence gloutonne après chauffe, sans réflexion, MTP ni cache de prompt, plafond 24 tokens générés. Budget de 4 096 tokens pour la requête préparée avant enveloppe de chat. Les champs `source_tokens` et `selected_tokens` sont mesurés avec le tokenizer local. `result.prompt_tokens` correspond au nombre réellement évalué par le bridge avec l’enveloppe. Les temps sont descriptifs, hors chargement du modèle et du document. La validation préalable des données est séparée de la sélection chronométrée. Pour les 94 générations initiales, délai moyen au premier texte 0,726 s, médiane 0,445 s. Aucune estimation de gain sur le contexte intégral. Le [précédent essai intégral](../target98/long.json) s’était interrompu à 900 s.

## Variante expérimentale après inspection des erreurs

[Résultats détaillés](probe.json) et [empreintes de la variante](probe.sha256). La variante garde la puce voisine d’un identifiant hexadécimal court, isole les lignes des empreintes longues uniques à comparer et accepte jusqu’à huit lignes pour les comptages demandant un identifiant explicite. Elle ne modifie ni les consignes, ni le texte généré, ni les réponses attendues. Le moteur installé et le sélecteur par défaut sont inchangés.

| Type de question | Q4 initial | Variante sur les mêmes questions | Variante sur de nouvelles questions |
|---|---:|---:|---:|
| Registres synthétiques, cinq familles | 50/50 | 50/50 | — |
| Taille par empreinte SHA-256 | 10/10 | 10/10 | — |
| Comparaison de deux tailles | 7/10 | 9/10 | 8/10 |
| Taille par commit | 0/10 | 10/10 | 10/10 |
| Correction distante par ticket | 10/10 | 10/10 | — |
| Comptage | 4/10 | 9/10 | 9/10 |
| **Total strict** | **81/100** | **98/100** | **27/30** |

Sur les 100 questions d’adaptation, 75 réponses ont été reprises exactement à document, question, prompt et configuration identiques, et 25 ont été générées à nouveau. Le champ `reused` distingue les réponses reprises. La variante préserve 80 des 81 succès initiaux et en ajoute 18. Elle perd une comparaison à cause d’un formatage en gras (indice 61). L’autre erreur est 7 au lieu de 6 (indice 99). Aucun repli. Aucun rapport de vitesse calculé à partir de ce rejeu.

Sur les 30 questions supplémentaires, aucune réponse n’a été reprise. Les documents font de 180 926 à 181 062 tokens. Les questions changent, l’agrégat des notes et les types de tâches restent proches. Les 10 nouvelles paires d’archives utilisent de nouvelles combinaisons, certaines archives interviennent dans plusieurs questions. Les dix commits sont différents des dix initialement interrogés. Ces questions ciblent les trois familles affectées. Elles ne constituent pas une estimation de la qualité générale.

Les 30 extraits contiennent les preuves recherchées. Les tailles 69737588 et 69917214 sont rendues en gras (indices 104 et 108), et le modèle compte 7 dossiers au lieu de 6 (indice 127). Les deux erreurs de format restent dans le score. Le premier texte est arrivé en moyenne en 0,770 s, médiane 0,740 s, préparation incluse. Le moteur a reçu au plus 488 tokens sur cette série. Ces mesures ne couvrent ni la synthèse globale ni une conversation longue sans identifiant explicite.

## Limites de vérification

Le contrôle de présence recherche les lignes de registre, les empreintes des archives, les clés de commit et les phrases injectées, selon la question. La présence de ces indices ne garantit pas que le modèle les interprète correctement. Les tests emploient des questions courtes à réponse unique. Le taux de 98 % concerne le jeu ayant servi au réglage. Le contrôle ultérieur atteint 90 %. L’expérience ne permet pas de conclure à une compression sans perte.
