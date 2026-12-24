# Trellis Desktop — contrat des modules Blood

`app/state.blood` définit les types communs. Namespace `trellis`. Référence
`../../mix-stq1_0/apps/MLXL3Rune/src` en lecture seule. Exemples API : `../../blood-obsidian/app`.
Utiliser `~/.blood/bin/blood` 0.0.22 (ou `~/.blood/toolchains/v0.0.22/blood`). Aucune fenêtre, aucun accès GPU, aucune
inférence même de test. Chaque contributeur teste son module dans une copie
temporaire isolée avec `state.blood` et les signatures manquantes si nécessaire.
Ne pas modifier les fichiers des autres. Pas de dépendance applicative hors Blood et Metal.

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

Pages `agent/settings/models/lab/projects/activity/server`. Popup `""/search/recent/mode/model/more/tools`.
Mode unique `agent` (le popup `mode` ne propose que Agent et Agent avec édition). Look `estampe/graphite/aurora/minimal`. `Set` emploie les
noms exacts de Prefs, booléens `true/false`, flottants et entiers décimaux.
`Edit` et `Search` transmettent le texte complet. `active=-1` pour l'accueil.
Les index sont ceux des vecteurs non filtrés. En génération le dernier tour
est un assistant éventuellement vide. `status` est une ligne transitoire, `error`
une erreur lisible. Les chemins de modèles sont absolus. Ne pas simuler de résultat.
Contexte : `effective_context(s)` est la longueur demandée (`--context-length`) ;
`negotiated_context_limit(s)` lit `context_limit`/`model_context_limit` du `ready`
et retombe à 2 048 seulement si le pont ne les annonce pas. `context_prompt_budget(s)`
réserve la génération et borne prompt, historique et transcript d’outils ;
`draft_limit_bytes(s)` adapte brouillon et pièces jointes (64 Kio à 1 Mio).
