# Trellis Desktop — contrat des modules Blood

`app/state.blood` définit les types communs. Namespace `trellis`. Référence
[Rune archivée](https://github.com/0xZKnw/trellis/tree/bc0dff5bab2745eb86b1b15cdc264600f15041ba/apps/MLXL3Rune/src). Exemples API : `../../blood-obsidian/app`.
Utiliser `~/.blood/bin/blood` 0.0.24 (ou `~/.blood/toolchains/v0.0.24/blood`). Aucune fenêtre, aucun accès GPU, aucune
inférence même de test. Chaque contributeur teste son module dans une copie
temporaire isolée avec `state.blood` et les signatures manquantes si nécessaire.
Ne pas modifier les fichiers des autres. Le moteur est en Blood et Metal. L’aperçu HTML utilise le framework
système WebKit par une liaison native macOS. Les tests de fenêtre et de rendu
sont séparés de la suite CPU et nécessitent le verrou GPU.

`fn palette(s: App) -> Palette` fournit `canvas, sidebar, composer, ink, muted,
secondary, contrast, accent, on_accent, border, hover, active, live` (ui.Color).
`fn text_style(mut v: ui.View<Msg>, pt: f32, face: u8, color: ui.Color) -> ui.StyleId`
et `fn icon_button(mut v: ui.View<Msg>, key: str, symbol: str, size: f32, pt: f32, color: ui.Color, move msg: Msg)`.
`tr(s, fr, en)` et `has_task(s)` sont définies dans state. Les fonctions de dessin
`draw_sidebar`, `draw_toolbar`, `draw_home`, `draw_composer`, `draw_chat`, `draw_settings`,
`draw_models`, `draw_inspector`, `draw_popup` ont la signature `(s: App, mut v: ui.View<Msg>)`.
La colonne centrale contient toolbar, puis si la conversation est vide une zone Fill confiée à
draw_home qui **appelle** draw_composer, sinon draw_chat (Fill) puis draw_composer.
sidebar fixe à gauche, inspector à droite, popup en superposition.

Pages `agent/settings/models/lab/projects/activity/server`. Popup `""/search/recent/mode/model/more/tools/display/activity/remember/code-full`.
`CodeMode` sélectionne le bloc de la conversation qui possède la vue WebKit ;
`FullCode` agrandit la source ou son aperçu, Échap ferme la vue agrandie.
La vue native restitue le focus à Blood en cas de masquage ou de fermeture.
`ToggleStats` déplie les mesures d’une réponse indépendamment des autres ;
`turn_metrics` lit le JSON natif ou celui des anciennes conversations.
`Branch`, `EditTurn` et `Regenerate` préservent les échanges originaux.
Les tours hérités portent `inherited` et ne sont pas recomptés dans le Lab.
`Open { page: "activity" }` superpose Activité à la page courante ;
`activity-log` ouvre le journal détaillé. L’inspecteur ne change la limite
de contexte qu’à la validation du brouillon. `Startup` ouvre le modèle choisi
une seule fois au démarrage si la préférence est activée. `IdleWake` vérifie
de nouveau l’inactivité avant de fermer un moteur de conversation prêt.
L’application macOS lance Pi 1.8.0 pour chaque tour et conserve une session par tâche.
Le serveur privé écoute uniquement sur la boucle locale. Le répertoire de travail
est celui du projet ou le dossier privé `agent-workspaces/<id>/files`. La reprise des
conversations Rust conserve les messages et laisse les autorisations dans l’application d’origine.
Le mode par défaut est `agent`. Le popup `mode` propose **Agent** et
**Plan · prochain message sans outils** (one-shot `plan_draft`, consommé à l'envoi et porté par
`Turn.plan`), plus « Configurer les outils… » vers le popup `tools`. « Autoriser les modifications
du projet » (ex-« Agent avec édition ») est une option d'outils (`AgentEdits`), pas un mode.
`Turn.plan` est sérialisé dans le store natif et relu depuis `trellisPlan` des snapshots Rune ;
`Turn.interrupted` marque un tour arrêté et `Retry` sur un Plan interrompu repose `plan_draft` +
le brouillon de reprise. Un tour Plan omet `<tools>` et toute déclaration d'outils (LFM3, Qwen4,
Nano) ; le tour Agent suivant les réoffre. `EditTurn` restaure le texte et le `plan` du message
utilisateur édité. Réglages : 7 onglets (`general`, `appearance`, `models`, `conversations`,
`connections`, `privacy`, `updates`, état de session `settings_tab`), ~34 préférences dans `Prefs`
(apparence, notifications, démarrage, déchargement, MCP, souvenirs, canal de mise à jour) et
`set_pref`/`prefs_valid` stricts ; profils `battery`/`balanced`/`performance` via `app/lab/profiles.blood`
(contexte 4096/8192/32768 borné par `model_context_limit`, déchargement 1m/5m/15m, économie de
mémoire pour Battery). Souvenirs : `app/store/memories.blood` (normalisation 500 caractères/entrée, 64
entrées/4000 caractères, fichier `<store>.memories.json` atomique). Récupération : `app/store/recovery.blood`
(copies `.initial-v3`, `.backup`, `.before-restore`, fichier endommagé conservé `.damaged-*`).
Notifications : `app/macos/notify.blood` (client factice pour les tests ; livraison seulement en arrière-plan,
jamais annulée). Mises à jour : `app/updater/updater.blood` (releases GitHub, canal stable/beta, empreinte
SHA-256, badge `update_badge`). Look `estampe/graphite/aurora/minimal`. `Set` emploie les
noms exacts de Prefs pour les préférences (booléens `true/false`, flottants et entiers décimaux) ;
les clés d'action UI (`project_input`, `model_input`, `data_path`, `memory_input`, `memory_add`,
`memory_delete`, `appearance_reset`, `import_workspace`, `export_workspace`, …) restent réservées.
`Edit` et `Search` transmettent le texte complet. `active=-1` pour l'accueil.
Les index sont ceux des vecteurs non filtrés. En génération le dernier tour
est un assistant éventuellement vide. `status` est une ligne transitoire, `error`
une erreur lisible. Les chemins de modèles sont absolus. Ne pas simuler de résultat.
Contexte : `effective_context(s)` est la longueur demandée (`--context-length`) ;
`negotiated_context_limit(s)` lit `context_limit`/`model_context_limit` du `ready`
et retombe à 2 048 seulement si le pont ne les annonce pas. `context_prompt_budget(s)`
réserve la génération et borne prompt, historique et transcript d’outils ;
`draft_limit_bytes(s)` adapte brouillon et pièces jointes (64 Kio à 1 Mio).
