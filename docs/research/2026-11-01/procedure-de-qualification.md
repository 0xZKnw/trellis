# Procédure de qualification — 2026-11-01

[Journal du mois](../2026-11.md) · [Recherches](../README.md)

## Procédure courante — conserver les petits gains et mesurer leur composition — 1 novembre 2026

Révision demandée explicitement par Justin le 1 novembre : assouplir la décision
de conservation. Elle remplace prospectivement l'obligation de qualifier un
gain modèle isolé pour chaque petit candidat ; elle ne transforme pas un ancien
résultat bruité en gain confirmé et ne supprime aucune preuve historique.

- **Aucun gain minimum individuel.** Un changement simple, correct sur son
  périmètre, à coût mémoire borné et au mécanisme plausible peut être conservé
  pour composition même si le micro est petit ou indécis. Noter séparément
  qualité, performance et intégration ; statut **prometteur conservé** autorisé.
- **Le bruit n'est pas un veto.** Consigner moyenne, dispersion, ordre et tous
  les échantillons. Un passage négatif ou une dérive ne déclenche pas de retrait.
  Ne pas transformer une incertitude en garantie d'absence de régression.
- **Une validation par petit ensemble**, typiquement 2–4 changements compatibles,
  avec liste/version fixe : qualité de chacun puis de leur composition,
  comparaison de l'ensemble à une référence fixe sur le vrai moteur. Pas de
  campagne modèle complète obligatoire par micro-optimisation ; aucune somme
  de pourcentages, aucun gain global attribué d'office à chaque membre.
  Chaque option reste isolable ; les flags lus au chargement sont comparés
  dans des processus propres, sans basculer l'environnement d'un modèle vivant.
  Inclure la RAM cumulée et les interactions d'allocations/états dans la qualification.
- **Pilote borné et décision pratique.** Préenregistrer modes/prompts affectés,
  warmup, ordre A/C/C/A (ou équivalent équilibré), longueur et budget de runs.
  Sans autre contrat, une perte de débit répétée supérieure à 2 % par mode ou
  une hausse répétée du TTFT supérieure à 2 % déclenche un examen ciblé avant
  activation de ce mode ; 2 % est un seuil d'investigation, pas une perte
  automatiquement acceptable ni une preuve statistique. Une perte plus petite
  mais cohérente avec le mécanisme mérite aussi examen. Un cas isolé ne suffit
  pas. Une seule série de confirmation planifiée après audit si ambiguïté ;
  ensuite conserver comme indécis ou isoler le coût, sans relancer jusqu'au vert.
- **Activer selon la portée mesurée.** Un ensemble correct dont le pilote
  montre un bénéfice cohérent et aucune régression pratique identifiée peut
  être retenu sans exiger une p-value par membre. Si le bruit empêche la décision,
  garder le code expérimental disponible pour le prochain ensemble pertinent,
  sans annoncer un boost établi. Une régression reproduite appelle un audit,
  une ablation ciblée ou un réglage par mode. Pas de produit cartésien systématique.
- **Vérifications proportionnées.** Oracles du composant avant son micro ;
  logits/états, erreurs et vrai bridge/CLI des chemins affectés avant le pilote
  modèle. Réutiliser les preuves inchangées, refaire les contrôles affectés et
  la suite pertinente finale. Capture Xcode seulement si elle répond à une
  incertitude utile ; ce n'est pas une condition générale pour garder un candidat.
- Les contrats numériques, le budget experts de 3 Gio et les gardes mémoire
  restent applicables. Pour la campagne actuelle, le plafond utilisateur de
  32 Mio de nouveaux Swapout reste cumulatif depuis l'ancre originale F02.
  Cette révision ne change ni l'ancre, ni les seuils de ressources, ni les
  autorisations de publication ou de remplacement de l'app.

### Étapes de qualification (PR61 reprise, décision de conservation révisée)

Ajout demandé par Justin : reprendre les vérifications de la
[PR61, tête a36ba507](https://github.com/0xZKnw/mlxl3/pull/61), y compris sa
procédure documentaire du 30 octobre. Cette reprise s'applique aux nouveaux
essais ; elle ne réécrit aucun résultat, seuil ou protocole historique et ne
fusionne pas les options de la PR. [AGENTS.md](../../../AGENTS.md) reste applicable.
[Correspondance des tests et limites locales](../../../docs/measurements/issue59-t01-20261031/pr61-staged-verification-audit.md).

| Étape | Vérifications requises | Décision |
| --- | --- | --- |
| **1. Exploration ciblée** | Préenregistrer hypothèse, antécédents/différence, sources/options, entrée de production et risque. Compiler la variante réelle ; petit oracle déterministe sur le chemin visé, formes/dtypes/nombre de valeurs/finitude, frontières et erreurs pertinentes. Sélection explicite non nulle. | Arrêter et consigner compilation refusée, contre-exemple ou invariant violé. Auditer l'adaptation avant rejet/retrait ; corriger un défaut concret et préenregistrer les contrôles affectés. Ce smoke ne qualifie aucun gain modèle. |
| **2. Conservation du candidat** | Format/lint/types/build réel, oracle indépendant du composant et frontières affectées, erreurs/reprise, vérification source applicable avec limites. Micro ciblé après qualité ; coût mémoire et complexité consignés. | Conserver les petits candidats plausibles, y compris indécis, pour composition. Audit avant rejet. Aucun gain modèle requis individuellement ni attribué au micro. |
| **3. Validation de l'ensemble avant activation/merge** | Code final : suite pertinente et composition, formes/modes affectés ; logits/états, KV/récurrence/acceptation/rollback et vrai bridge/CLI avant pilote modèle. Référence/ensemble alternés en release, MAIN/HOLD, mêmes checkpoint/draft/budgets/options ; dispersion et CI du SHA exact inspectées. | Décision pratique selon les règles ci-dessus, par portée mesurée. Régression : audit/ablation ciblée. Indécis : conserver expérimental. Aucun changement d'app, publication ou merge implicite. |

Pas de suite globale ou produit cartésien automatique à chaque édition : cibler
d'abord ce qui peut réfuter l'hypothèse, puis couvrir complètement le périmètre
retenu. Ne pas lancer de vitesse modèle après le seul oracle de kernel. Un
changement partagé AR/MTP/DFlash touche les trois chemins ; un texte identique
ne remplace pas les logits/états. Un contrôle CPU ou frontend croisé ne prouve
pas Metal. Un filtre hôte sans évaluation, tel T01-P, indique explicitement
**parité numérique non évaluée**, sans fabriquer de validation de valeurs.

Pour reprendre une preuve compatible, enregistrer commande/résultat, identité
source/binaire/dépendances, fixture/checkpoint, options, formes/dtypes/modes,
propriété et absence d'impact sur les appelants/composition. Identifier aussi les
preuves invalidées et contrôles restant à faire. Pas de réinstallation ou
répétition automatique d'un outil inchangé incompatible ; conserver diagnostic
et tentative applicable, statut non vérifié. Ni logs manquants, ni timeout, ni
sélection vide ne valent succès. Les outils lourds se préparent avant la mesure
GPU ; un seul modèle, aucune compilation/preuve/inférence concurrente, budgets
et gardes mémoire/thermiques préenregistrés, chauffe et conditions comparables.
Une pause ou exigence historique n'est pas une recette universelle pour un
contrôle CPU fonctionnel ; ne jamais neutraliser une garde du harnais choisi.

Reprise documentaire vérifiée contre la description et le diff PR61 épinglés ;
la lecture de fichier GitHub a renvoyé un contenu vide, **pas une source lue**.
Les cinq oracles PR61 sont distingués des adaptations/reçus M5 dans l'audit lié.
État historique au moment de cette revue : T17 conservé OFF ; T04 qualifié puis
archivé/retiré ; T18a restait à porter avec ses tests GCD/I/O/leases. Son portage
et sa conservation opt-in ultérieurs figurent dans ISSUE59-T18A-FINAL ci-dessous.
Aucune performance cloud attribuée au Mac,
aucun nouveau benchmark requis par ce seul ajout documentaire.
