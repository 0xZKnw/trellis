# Desktop 3.1.1 · vérification du bridge LFM3

## REL311-CACHE — validé pour le préfixe, suite interrompue

**Question.** Le second tour d'un échange avec LFM3 peut-il reprendre le préfixe lorsque le client le demande explicitement ?

### Avant le contrôle complémentaire

Le contrôle de livraison initial de `a18f71b4ac79def1d4a9949f9a2299a58e5b775e` s'est arrêté sur le deuxième tour de `tools/inference/bridge/check_bridge.py`. Le moteur a répondu Lisbonne puis Paris, mais a rapporté zéro jeton repris. Le client de test envoyait un identifiant sans activer la réutilisation. La [documentation](../../CLI.md) exige les deux champs. Le chemin `lfm3_cache_owner` appelle `nb_cache_owner`, qui renvoie un propriétaire vide en l'absence de l'option. Ces fonctions sont identiques dans les tags 3.1.0 et le candidat 3.1.1. Le [contrôle N00](../2026-12-26/nightshift/EXPERIMENTS.md) portait sur des binaires antérieurs.

- Hypothèse à vérifier sur l'artefact livré, sans modifier le moteur ni ses réglages par défaut. Activer `reuse_prompt_cache` explicitement dans les deux requêtes liées, garder un échange isolé, puis demander une relecture froide. Conserver les assertions et toutes les autres entrées.
- Mac M5 24 Go sur secteur, macOS 27.2, Blood 0.0.24, SDK 27.2, dépendances de `tools/build/blood-deps.lock`. Même moteur signé `lfm3_blood` du DMG natif, SHA-256 `816567d5b8a865b6a43194ca581ab9a30f484be5bf47989727f18ee0dc9433a9`. LFM3 1.7B EXL3 v2 5 bpw, dépôt `0xzknw/LFM3-1.7B-EXL3-v2-5bpw`, révision `f763832a544c7f1b7631d5ddbeb664f604419f55`.
- Une exécution à froid par protocole, processus et profil isolés, contexte 2 048, température 0, limite 96 jetons par tour, DFlash2 désactivé. Exiger une reprise strictement positive, un compteur nul sur l'échange isolé et la relecture froide, la même réponse à chaud et à froid. Contrôler ensuite les erreurs, annulations et tirages déterministes prévus par le script. Aucune mesure de vitesse ou de gain.
- Commande : `python3 -B check_bridge.py "$bin/lfm3_blood" "$model" "$(python3 tools/build/gpu_lock.py)"`. Traces locales hors Git sous `.bench/release-3.1.1/`, `bridge.log` pour l'échec initial et `bridge-explicit.log` pour le contrôle avec option. Aucun remplacement de l'application installée.

### Résultats — 2026-12-27

Le premier tour a évalué les 27 jetons, puis le deuxième a repris 35 des 53 jetons. Réponse identique à la relecture froide (« La capitale de la France est Paris. »). La requête isolée a repris zéro jeton. Entrées invalides, annulation pendant le préremplissage et la génération, reprise à froid et arrêt sur le texte ont réussi. Le contrôle a ensuite refusé la phase `thinking` du tour Agent. Le test complet reste en échec à cette étape. Seul le client jetable sous `.bench` a été adapté. Aucune parité des logits déduite, vitesse et mémoire non mesurées.

## REL311-AGENT — validé pour le cas structuré, ancien contrôle incompatible

### Avant le contrôle complémentaire

Le script de contrôle précédent exige un flux `answer` seul et attend le rejet de `tools`. Les sources des deux versions acceptent pourtant `thinking` et les appels structurés (voir `engine/src/bridge/session.blood`). Rejouer le même client explicite contre le binaire 3.1.0 publié, SHA-256 `14273885cbed25df05c97f064a3606503b139a95a9baa6396110048a8bd48b99`, pour distinguer l'écart historique d'une régression. Vérifier ensuite une requête structurée `read` sur 3.1.0 puis sur 3.1.1 en processus frais, même modèle, contexte, verrou, profil isolé et température que REL311-CACHE, limite 128. Une requête par binaire, outil simulé sans exécution, exiger un seul appel `read` avec `path=a.txt`, identifiant concordant, fin `tool_calls` et compteurs valides. Garder les deux diagnostics antérieurs. Aucune mesure de performance.

### Résultats — 2026-12-27

Le binaire 3.1.0 publié reproduit les mêmes compteurs, réponses, contrôles d'annulation et le même arrêt sur `thinking` (`bridge-previous.log`). Le test structuré a été réalisé séparément.

Les deux moteurs ont émis un seul appel `read` avec `{"path":"a.txt"}` et 17 jetons générés pour la requête « Use the read tool to read a.txt. Make one call with path a.txt. ». Le test local `python3 -B structured.py "$lock" "$model" "$old" "$new"` utilise `check_bridge.Bridge`, `tool_choice=required`, un paramètre `path` obligatoire et un délai de 60 s. Trace locale `structured.log`. Aucun fichier lu par un outil. Vérification limitée au format et aux champs de l'appel. Le contrôle historique complet ne passe pas, les étapes postérieures à son arrêt restent non vérifiées sur ces poids. Ni le moteur ni le script historique du dépôt n'ont été modifiés pour cette vérification de livraison. Performances et parité des logits non mesurées.

## REL311-CHECK — validé pour le parcours LFM3 testé

### Avant le correctif du contrôle

À la demande de correction, intégrer les options de cache testées dans REL311-CACHE, séparer les événements `thinking` du texte visible et remplacer le rejet systématique de `tools` par les deux contrôles du protocole actuel (un appel `read` exact, une politique invalide). Garder aussi les anciennes requêtes rendues et leurs vérifications, les tirages et annulations. Mêmes binaire 3.1.1, entrée, limites, machine et verrou que ci-dessus. Lancer les tests unitaires avec des flux invalides puis une exécution de `make verify-bridge BINARY="$bin/lfm3_blood" MODEL_DIR="$model"` dans un profil temporaire, exiger un succès complet. Ni modification du moteur, ni recherche de gain. Conserver les étapes et erreurs de ce correctif dans cette fiche.

Les quatre nouveaux tests détectent l'ancien client. La première suite corrigée a révélé une hypothèse de fixture sur la longueur de contexte (2 048 contre 262 144 après import de DFlash). La fixture reprend la limite du validateur chargé. Le processus physique autonome garde 2 048.

Les 5 tests unitaires passent. Sur M5, le client corrigé lit les deux canaux et valide le premier appel rendu en 45 jetons, puis refuse le résultat d’outil sans texte visible (`repaired-v1.log`). Ne pas accepter les jetons de réflexion comme réponse.

Le client construit à la main un prompt qui s'arrête sur le rôle assistant. Le gabarit `chat_template.jinja` du modèle (lignes 273–279) et `format_chat` ferment le bloc de réflexion en mode sans raisonnement, y compris pour l'historique. Contrôle révisé : appliquer ce contrat aux prompts rendus de ce scénario, conserver les budgets 128 et 64, les vérifications de flux, l'appel, le résultat et les échantillons. Même exécution complète sur le binaire 3.1.1, trace `repaired-v2.log`. Le moteur et les paramètres par défaut du produit restent inchangés.

### Résultats — 2026-12-27

Sur le binaire du paquet, le contrôle complet révisé passe (`repaired-v2.log`). Tour 1 : 27 jetons de prompt, 9 générés. Tour 2 : 53 jetons, dont 35 repris, réponse identique à froid. Isolation, entrées invalides, annulation préremplissage et génération, récupération et texte d'arrêt validés. Appel rendu 134 + 17 jetons, reprise avec le résultat 156 + 4, appel structuré `read` et refus du choix invalide validés. Deux tirages identiques par réglage (température 0,2, graine 1729, 16 jetons maximum, top-k 80 puis 0). Intégration : correctif du contrôle Python, aucun changement des exécutables livrés. Aucune conclusion de vitesse ni de parité numérique globale.

## REL311-BOUNDARY — validé pour le parcours LFM3 testé

### Avant le contrôle complémentaire

Relecture de REL311-CHECK : `Model.prepare` exige une extension exacte de l'historique résident. Une requête différente entre les deux tours peut annuler le cache à elle seule. Réchauffer la question initiale puis rejouer son extension exacte avec un autre propriétaire, et refaire cette paire avec le même propriétaire mais l'option désactivée. Dans les deux cas, exiger zéro jeton repris et la même réponse qu'à chaud. Isoler la fermeture de réflexion dans le scénario de test du bridge pour ne pas modifier le gabarit d'entrée du script DFlash. Une exécution complète, mêmes commande, binaire, environnement, budgets et contrôles que REL311-CHECK, journal local `bridge-final.log`. Aucun benchmark.

### Résultats — 2026-12-27

Contrôle complet réussi sur le moteur signé. Après reconstitution de la même première réponse, les deux variantes indépendantes (`other-owner` et `no-prefix`) reprennent zéro jeton et produisent le même texte que la variante avec 35 jetons repris. Les contrôles d'annulation, d'appel rendu, de résultat, d'appel structuré, d'erreur de politique et de graine fixe passent. Cinq tests unitaires du dossier réussissent, zéro ignoré. Le correctif concerne uniquement le client de vérification. Pas de modification des exécutables, de mesure de performance ni d'assertion de parité numérique globale.

**Contrôle final du client — prévu.** Après typage des compteurs et des deux tubes du sous-processus pour mypy, reprendre le seul contrôle d'intégration concerné avec le même protocole REL311-BOUNDARY, sans changer l'artefact. Vérifier également les contrats symboliques Python du client. Journaux `bridge-typed.log` et `symbolic/typed.log`.

**Contrôle final du client — résultat physique.** Les cinq tests et le parcours M5 passent à nouveau, mêmes valeurs ci-dessus. `mypy --check-untyped-defs` ne relève aucune erreur. Le lint Ruff ciblé passe. Le profil global signale les quatre diagnostics préexistants sur le shebang, les deux `preexec_fn` et la durée de vie du fichier temporaire.

**Contrats du client.** CrossHair 0.0.118, Python 3.12.16, `crosshair check --analysis_kind PEP316 --report_all --per_condition_timeout 15 --per_path_timeout 1.5 core_contracts.py bounded_stream.py` sur les fonctions du dépôt depuis le répertoire local `.bench/release-3.1.1/symbolic/`. Quatre contrats confirmés dans ces limites, dont le flux synthétique réflexion puis réponse de 1 à 64 caractères. Recherche sans borne de longueur non confirmée en 6 s. Exploration finie séparée de 168 combinaisons de champs de delta et de 4 096 couples (option, budget 1 à 2 048). Rejet des mutations d'activation et de fuite de réflexion. Les sous-processus et le GPU ne sont pas modélisés.
