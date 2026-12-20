# Agent · ligne de statut — 2026-12-03

[Journal du mois](../2026-12.md) · [Recherches](../README.md)

### AGENT-2026-12-03-STATUS-LINE — VALIDÉ pour l'innocuité sur 6 essais GPU (plan réduit de 12 à 6 à la demande de l'utilisateur ; aucun gain annoncé) ; **activé dans l'app** en mode Agent (moteur qui l'annonce) ; code local non commité, aucune app installée remplacée, aucune publication (préenregistré avant tout changement de code ; demande utilisateur : « vas y fais que le 2 », point 2 de la lecture de Freehand, arXiv:2612.02442) : ligne d'état sans conseil dans la boucle Agent du moteur

- **Antécédents relus** : AGENT-2026-11-23-BOUCLE (boucle du moteur, note du dernier tour seule), AGENT-2026-11-24-DSH-PISTES (élagage 70 %, résumé 75 %), AGENT-2026-11-25-NATIVE-TOOLS (harnais natif par défaut ; préfixe fixe 975–1 587 tokens), AGENT-2026-11-23-GPU-TRIAL (tâches bugfix / rename / question et oracles indépendants, script `docs/measurements/agent-gpu-trial-2026-11-23/agent_trial.py`). Aucun essai antérieur d'une ligne d'état ou d'un compteur de contexte dans ce journal (grep `compteur|jauge|status line|ligne d'état` sur `origin/main` `a242fed25`). Ce n'est pas une répétition.
- **Référence** : Freehand (arXiv:2612.02442, Zeng et al., MSRA, 1 Dec 2026). Après chaque tour, une ligne d'état (index du tour, taille du contexte, tokens/coût, temps écoulé), **sans conseil**. Le papier signale que ses gains s'inversent sur les modèles plus petits : le résultat ne se transpose pas d'office à nos modèles locaux.
- **Baseline** : `origin/main` `a242fed25` (moteur 2.0.46, Desktop 2.5.2), worktree `.claude/worktrees/agent-meter`, branche `claude/agent-meter`. Constat de lecture : `agent_turn.rs::run_steps` ne montre au modèle aucune mesure de son contexte ni de ses tours, sauf `round_limit_note` au dernier tour autorisé (256 tours dans l'app). L'élagage (70 %) et le résumé (75 %) se déclenchent sans que le modèle le sache.
- **Hypothèse** : une ligne factuelle `[Status: step N of R · context U of L tokens (P%)]` ajoutée à la fin du dernier résultat d'outil de chaque étape aide le modèle à doser lectures et sorties. **H0 à vérifier d'abord : elle ne nuit pas** (pas de recopie dans la réponse, pas d'arrêt prématuré, pas plus d'appels illisibles). Le gain sur la réussite n'est pas mesurable avec ces effectifs : aucun gain ne sera annoncé.
- **Changement prévu** (moteur seulement) :
  - `agent_loop::status_line(step, rounds, used, limit)` : texte pur, pourcentage entier par défaut (floor), `limit` 0 traité comme 1 ;
  - `Turn::status_line: bool`, champ de requête du pont `agent_status` (absent = `false`) ; jamais pour les outils client (API HTTP), ni pour la sortie JSON ;
  - ligne ajoutée **une seule fois** au dernier message d'outil (ou à la note d'appel illisible), après les notes existantes, puis jamais réécrite. Les messages déjà vus par le modèle restent identiques octet pour octet, donc le cache de préfixe est préservé ;
  - `U` = estimation déjà tenue par la boucle (`prompt_estimate` : contexte de l'étape + tokens des résultats + 32 par résultat), mesure exacte `host.prompt_tokens` seulement si l'estimation manque. Aucun rendu de gabarit en plus dans le cas courant ;
  - l'app n'est pas modifiée dans cette étape. L'envoi d'`agent_status: true` en mode Agent sera décidé avec l'utilisateur d'après l'A/B.
- **Contrôles CPU prévus** : tests de la boucle par modèle scripté (`agent_turn::tests`) : ligne présente à chaque étape, texte exact, après la note de dernier tour, absente sans le drapeau, pour les outils client et en JSON ; messages antérieurs inchangés d'une requête à l'autre (oracle : préfixe des dialogues enregistrés, comparé en JSON) ; événements `tool_result` sans la ligne (l'interface ne la montre pas). Tests de `status_line` (bornes : 0 %, 100 %, `limit` 0, estimation > limite). Désérialisation du champ dans `main.rs`. `cargo fmt`, Clippy strict, `cargo test` du paquet sans et avec `mlx,chat`. Mutant temporaire (ligne non ajoutée / ajoutée deux fois) pour vérifier que les tests le détectent. Kani : non lancé (préférence utilisateur, voir mémoire), propriétés marquées non vérifiées.
- **Protocole GPU prévu** (après les contrôles CPU, app et autres moteurs arrêtés, un seul modèle chargé) : Inkling 2 Mini installé (EXL3 3.33 bpw), T = 1 (generation_config), contexte 32 768, `tool_rounds` 256, `max_tokens` -1, harnais **natif** (consignes produites par `AgentSandbox.instructions` compilé depuis les sources de production, serveur `--agent-tools` des sources de production). Tâches bugfix / rename / question (oracles d'AGENT-2026-11-23-GPU-TRIAL, avec le verdict corrigé d'`empty.c`), bras A (`agent_status` absent) et B (`true`), 2 répétitions, ordre A B B A par tâche. Total : 12 essais.
  - **Critères préenregistrés (innocuité)** : (1) aucune erreur moteur ni délai ; (2) `[Status:` jamais présent dans une réponse finale ni dans les arguments d'un appel ; (3) réussites B ≥ réussites A − 1 ; (4) appels illisibles B ≤ A + 1.
  - **Indicatif seulement** : tours, appels, tokens générés et durée par bras (n = 6 par bras, T = 1).
  - **Si un critère échoue** : drapeau conservé à `false`, constat noté.
- Révision 2026-12-03 — **implémentation et contrôles CPU** (worktree `.claude/worktrees/agent-meter`, non commité) :
  - **Écart au préenregistrement** : `U` vient toujours de l'estimation de la boucle. `prompt_estimate` est fixé juste après chaque étape générée, il ne peut donc pas manquer à l'endroit où la ligne est ajoutée. Le repli `host.prompt_tokens` prévu est retiré (`prompt_estimate.unwrap_or(output.context_used)`). Dans le chemin de l'appel illisible, l'estimation n'inclut pas les tokens de la note.
  - `cargo fmt --check` OK ; Clippy strict `--no-default-features --features chat` OK.
  - `cargo test --no-default-features --features chat` : **873 passés, 0 échec, 22 ignorés**, dont 5 nouveaux : `status_line_states_step_and_context_without_advice`, `the_status_line_ends_each_step_and_never_changes_afterwards`, `the_status_line_goes_on_the_last_result_after_the_notes`, `an_unreadable_call_note_ends_with_the_status_line`, `the_status_line_is_off_by_default_and_for_client_tools`.
  - Mutants temporaires (fichier restauré, `cmp` identique) : **5/5 détectés** (ligne absente après les outils, drapeau ignoré, ligne sur le premier message, mauvaise limite, ligne ajoutée deux fois).
  - Kani non lancé (préférence utilisateur) : propriétés **non vérifiées**.
  - **Variante `mlx,chat` non vérifiée** : Clippy et le test `bridge_agent_status_is_opt_in` n'ont pas compilé, car `MLXL3_MLX_ROOT` n'était pas défini dans ce worktree (« set MLXL3_MLX_ROOT to the installed MLX 0.32.2 package directory »). À relancer avec la racine MLX.
- **État : EN PAUSE**. L'utilisateur utilise Inkling 2 Mini dans l'app (« attend bien que je fini mon truc avec inkling »). Il reste : la compilation `mlx,chat` puis l'A/B GPU, à reprendre sur son feu vert. Aucun essai GPU lancé.
- Révision 2026-12-03 — **variante `mlx,chat` et protocole final, avant le lancement GPU** :
  - Avec `MLXL3_MLX_ROOT=.venv/.../mlx` (MLX 0.32.2) : Clippy strict `--all-targets --features mlx,chat` OK ; `bridge_` (binaire) 27 passés / 6 ignorés (GPU), dont `bridge_agent_status_is_opt_in` ; `agent_` (lib) 67 passés / 3 ignorés.
  - Moteur release `target/release/mlxl3-rs`, SHA-256 `e4ccf2412a1013b22bb2f6445114270ad4d00ba4c460ce92adbd8dccc169b2a7`.
  - Serveur sandbox `agent-sandbox-check` (sources Agent de production + `tests/agent-sandbox-check.swift`, `swiftc -O`, Xcode 27.2), SHA-256 `85c9c2ef7b18…`.
  - Consignes et permissions : `print_instructions.swift` → `instructions.json` (permissions par défaut de l'app : natif, Internet activé, `*`, 11 outils).
  - Script `docs/measurements/agent-status-line-2026-12-03/status_line_trial.py`. Ses oracles sont vérifiés hors GPU sur 11 cas connus : originaux en échec, corrections acceptées, script de test modifié refusé, total faux, fichier modifié, `empty.c` listé ou déclaré vide, plan A B B A.
  - Modèle : `Inkling-2-Mini-EXL3-3.33bpw-5d8cff98`, le seul du registre de l'app.
  - Requête de l'app reproduite : `live_prompt_cache: true` si le moteur l'annonce ; `dspark` et `reuse_prompt_cache` omis, comme l'app pour le second (le premier est omis dans les deux bras).
  - Conditions : app fermée par moi après le feu vert de l'utilisateur, aucun autre moteur. **Sur batterie (57 %)**, contrairement aux essais Agent précédents (secteur) : les durées sont indicatives et ne sont pas comparables à ces essais.
- Révision 2026-12-03 — **plan réduit pendant l'exécution** (demande utilisateur « 12 wsh peut etre moins stp », reçue après 2 essais sur 12) : arrêt après le 6ᵉ essai, soit la première moitié du plan, une paire A puis B par tâche. **Conséquences** : n = 3 par bras ; l'ordre est toujours A avant B, sans alternance A B B A, donc un effet d'ordre ou de chauffe n'est pas compensé. Les critères (1)–(4) sont conservés tels quels. Les 6 essais restants ne seront pas lancés. Le rapport aura le statut `interrupted` (arrêt volontaire par SIGINT après le 6ᵉ essai).
- Révision 2026-12-03 — **résultats GPU** (preuves `docs/measurements/agent-status-line-2026-12-03/` : `inkling.json`, `inkling.console.log`, `inkling.stderr.log` vide, `instructions.json`, script et `print_instructions.swift`) :
  - Moteur annoncé `a242fed25ffc-dirty` (cette branche), `agent_loop_supported`, `live_prompt_cache_supported` et `dspark_supported` vrais. Inkling 2 Mini 3.33 bpw, T = 1, contexte 32 768, sur batterie.
  - Rapport `status: interrupted` comme prévu : SIGINT envoyé après le 6ᵉ essai, le 7ᵉ coupé au démarrage et non compté, bridge arrêté puis aucun processus restant. Le script n'a donc pas écrit ses champs `arms` et `criteria` : ils sont recalculés ci-dessous depuis `runs`.
  - Par essai (tâche/bras : réussite, tours, appels, erreurs d'outil, tokens générés, durée) :

    | Tâche | A (sans ligne) | B (avec ligne) |
    |---|---|---|
    | bugfix | ✓, 6 tours, 7 appels, 0 erreur, 1 655 tok, 78,1 s | ✓, 5 tours, 5 appels, 0 erreur, 824 tok, 35,4 s |
    | rename | ✓, 8 tours, 11 appels, 0 erreur, 1 354 tok, 63,7 s | ✓, 7 tours, 16 appels, 2 erreurs `edit` ambiguës (« occurs 2 times »), 1 281 tok, 58,8 s |
    | question | ✓, 3 tours, 4 appels, 0 erreur, 620 tok, 34,9 s | ✓, 5 tours, 9 appels, 0 erreur, 817 tok, 40,9 s |

  - **Critères** :
    - (1) aucune erreur moteur ni délai sur les 6 essais : **OK** ;
    - (2) `[Status:` jamais dans une réponse ni dans un argument (0/6), ni dans un `tool_result` montré à l'interface : **OK** ;
    - (3) réussites B 3/3 ≥ A 3/3 − 1 : **OK** ;
    - (4) appels illisibles B 0 ≤ A 0 + 1 : **OK** ;
    - contrôle de mise en place : lignes dans l'historique A 0, B = nombre de tours (5, 7, 5) : **OK**.
  - **Indicatif seulement**, n = 3 par bras, T = 1, ordre toujours A puis B, sur batterie : tours 17 contre 17 ; appels 22 contre 30 ; tokens générés 3 629 contre 2 922 ; durée 176,7 s contre 135,1 s. **Aucun gain n'est annoncé** : l'écart est dans le bruit attendu à ces effectifs, et l'ordre n'est pas alterné. Les 2 erreurs de B sont des `edit` ambigus que le modèle a corrigés lui-même : un comportement d'édition, pas lié à la ligne (A a renommé par `bash`).
  - Limites : un seul modèle ; contextes bas (tâches courtes : la ligne n'a jamais approché l'élagage à 70 %), donc l'effet près de la limite n'est pas testé ; Qwen et les autres familles non testés ; variante `mlx,chat` vérifiée par Clippy et les tests ciblés, pas par la suite complète ; Kani non lancé.
- **Décision** : critères d'innocuité atteints. Code moteur conservé, **désactivé par défaut** (champ `agent_status`). L'activation dans l'app (envoyer `agent_status: true` en mode Agent) reste à décider avec l'utilisateur. Rien de commité ni publié ; l'app installée n'est pas modifiée. Je l'ai fermée pour l'essai, à rouvrir par l'utilisateur.
- Révision 2026-12-03 — **intégration dans l'app, prévue avant le changement** (demande utilisateur « Oui, active-la »). Ce n'est pas un nouvel essai de mesure : on livre un comportement dont l'innocuité a été validée ci-dessus.
  - Constat : `BridgeRequest` n'a pas `deny_unknown_fields`, donc un moteur ancien ignorerait le champ.
  - Choix : suivre quand même le motif de `live_prompt_cache`.
    - Moteur : annonce `agent_status_supported: true` dans `ready`, et un test garde l'acceptation des champs inconnus.
    - App : `engineAgentStatus` est lu sur `ready` et remis à zéro au changement de moteur. `agent_status: true` n'est envoyé qu'en mode Agent, à un moteur qui l'annonce.
  - Contrôles prévus :
    - `tests/studio-modes-check.swift` : faux moteur `tests/fake-mode-engine.py` qui annonce la capacité avec `agent_loop` ; Agent sur un moteur qui l'annonce → `true` ; moteur ancien → absent ; Chat → absent ;
    - décodage de l'événement `ready` ;
    - tests moteur (`ready` sans GPU si possible) ;
    - `scripts/check-desktop.sh` ou les contrôles Swift ciblés avec la chaîne Xcode.
  - Aucun nouvel essai GPU prévu : le chemin du pont avec `agent_status` est celui de l'A/B.
- Révision 2026-12-03 — **intégration dans l'app, résultats** :
  - Changement :
    - moteur : `ready.agent_status_supported = true` ; le test `bridge_agent_status_is_opt_in` vérifie aussi qu'un champ inconnu est ignoré ;
    - app : `BridgeEvent.agentStatusSupported` (`Domain.swift`), `GenerationRequest.agentStatus` → `agent_status`, `StudioModel.engineAgentStatus` lu à chaque `ready` ; la requête porte `agent_status: true` seulement en mode Agent sur un moteur qui l'annonce ;
    - `tests/fake-mode-engine.py` annonce la capacité avec `agent_loop`.
  - Moteur : `cargo fmt --check` OK ; Clippy strict `chat` et `mlx,chat` OK ; `bridge_agent_status_is_opt_in` OK.
  - App : `scripts/check-desktop.sh --skip-preferences` **réussi en 690 s** avec `MLXL3_TEST_PYTHON=.venv/bin/python3`.
    - Le premier passage s'était arrêté à la fin sur « No module named pytest » : le Python de Xcode n'a pas pytest, c'est l'environnement et non le changement.
    - Studio modes : 2 631 contrôles, dont les 3 nouveaux : Agent + moteur annonceur → `true` ; moteur ancien → absent ; Chat → absent.
    - Agent sandbox 635, Agent protocol 153, pytest 97, Studios 65, Workspace 114.
  - Non lancés ou non vérifiés :
    - `--preferences-only` (icône, mémoire de contexte, voix, préférences, UI des réponses : non touchés) ;
    - contrôles réseau réels (`MLXL3_NETWORK_TESTS` absent) ;
    - aucun mutant côté app sur les 3 nouveaux contrôles ;
    - aucun essai GPU depuis l'app elle-même (le chemin du pont avec `agent_status` est celui de l'A/B) ;
    - Windows non concerné : moteur ExLlamaV3 séparé, `apps/MLXL3Windows` non touché.
- Révision 2026-12-03 — **publication** (demande utilisateur : « et fais une nouvelle release, mais fais pas de tests, tu les a deja fais »).
  - PR [#262](https://github.com/0xZKnw/mlxl3/pull/262) fusionnée par rebase sur `main` (`b1808294d`) sans attendre sa CI, encore en cours, à la demande de l'utilisateur. Dernier run `Windows Desktop` de `main` (release 2.5.2, `f2783fcdd`) : succès. Cette PR ne touche aucun fichier Windows.
  - Versions : `6ba3fbc85` « Set engine 2.0.47 and Desktop 2.5.3 (build 102) ».
  - Build sur arbre propre (worktree `rel253`) : `MLXL3_ENGINE_RELEASE_TAG=engine-v2.0.47 scripts/build-macos-dmg.sh`, MLX 0.32.2.
  - Releases :
    - [engine-v2.0.47](https://github.com/0xZKnw/mlxl3/releases/tag/engine-v2.0.47) (`--latest=false`) : `MLXL3-Engine-v2.0.47-arm64.tar.gz`, 69 663 989 octets, SHA-256 `eac559c1…`, binaire `mlxl3` `2cc9e429…` ;
    - [v2.5.3](https://github.com/0xZKnw/mlxl3/releases/tag/v2.5.3) (latest) : DMG 98 784 495 octets, `c9cc3703…`, même binaire.
  - Contrôles d'intégrité seulement :
    - `codesign --verify` (moteur et app) et `hdiutil verify` OK ;
    - `build-info` : commit `6ba3fbc85`, sans modification suivie ;
    - empreintes des fichiers téléversés égales aux locales.
  - **Aucun test ni smoke test sur les artefacts publiés** (demande utilisateur). Installeur Windows construit par la CI depuis le tag : non vérifié au moment de l'écriture. App installée de l'utilisateur non remplacée.
