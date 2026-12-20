# Intégration des PR — 2026-11-05

[Journal du mois](../2026-11.md) · [Recherches](../README.md)

## Intégration PR74 / PR139 / PR141 — 2026-11-05

Fusion de toutes les PR explicitement demandée, PR74 comprise. Ses réglages d’épinglage, largeur, taille du texte et activation MTP par modèle sont réunis avec les projets/mode agent, le suivi du streaming, l’aperçu HTML et les capacités MTP/DFlash actuels. Les réglages ordinaires d’échantillonnage restent distincts des requêtes spéculatives greedy. L’éditeur de code terminé reçoit aussi la taille de texte choisie. Les nouveaux contrôles Desktop utilisent le superviseur borné déjà présent.

Le build Swift par défaut échoue sur le plugin SwiftUIMacros du SDK27.2 ; la commande prévue par le dépôt `swift build --package-path apps/MLXL3Studio --build-system native --sdk /Library/Developer/CommandLineTools/SDKs/MacOSX26.5.sdk` passe en40,11s. Les deux entrées réelles `--check-chat-timeline` et `--check-mcp-preferences` passent. Le harnais existant `desktop-experience-check.swift`, raccordé à StudioModel réel et au moteur factice isolé, passe35assertions ; attente/processus bornés90s et groupe nettoyé. Inventaire283fichiers, syntaxe zsh/Python et contrôles de diff passent. La suite Desktop complète, la validation visuelle et les preuves ne sont pas relancées.

Révision du contrôle shaders PR139 : l’échec `xcrun metal` sous CommandLineTools est conservé ci-dessous. L’outil existe dans Xcode ; `DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer xcrun -sdk macosx metal -c native/shaders/exl3.metal -DMLXL3_DEVICE_RESIDENT_ROUTE=1 -DMLXL3_AR33_CODEWORD_TABLE=1 -DMLXL3_AR20_TESTS=1 -DMLXL3_AR30_COOPERATIVE=0` passe. Les avertissements de variables inutilisées des kernels sont conservés ; ceci est une compilation, aucune parité numérique ni gain de composition. Aucun benchmark, modèle réel, release ou remplacement d’app installé.

## Intégration PR139 / PR141 — 2026-11-05

Fusion globale demandée, sans nouvel essai d’optimisation. Les options expérimentales CODEWORD_TABLE/CACHED_CAPS de PR139 restent désactivées par défaut ; les pipelines device-resident de PR141 et tous les champs de diagnostic sont conservés. Les macros Metal des deux chemins sont réunies ; les nouvelles PSO indirectes conservent leur chargeur d’origine. Le premier contrôle Rust a détecté l’import homonyme ComputePipelineState ; l’alias propriétaire CachedPipeline est conservé et l’import brut redondant retiré.

`cargo fmt`, inventaire (283 fichiers), puis `MACOSX_DEPLOYMENT_TARGET=26.2 cargo check --locked --no-default-features --features direct-metal,chat --all-targets` passent (4,09 s pour la relance). La compilation Metal combinée a été tentée avec les deux macros à 1 : `xcrun` ne trouve pas l’outil `metal`, exit72, donc les shaders combinés restent non vérifiés. Aucun test, preuve, benchmark ni contrôle physique relancé ; les qualifications antérieures restent attachées à leurs binaires et ne qualifient pas cette composition. Intégration source dans PR139, aucune app remplacée.


## Intégration des PR127–137 — 2026-11-05

Fusion demandée par l’utilisateur, sans nouvelle campagne d’optimisation. La pile Flash de PR129 et le dispatch Qwen de PR128 sont réunis : les quatre appels greedy GPU du bridge/CLI délèguent à Flash ; Qwen conserve son parcours existant et reste inéligible à ce chemin Flash. Le chargement DFlash conserve son accès explicite `flash_mut`. Les historiques du journal sont conservés ; le rapport SSD de PR127 remplace son brouillon antérieur.

Contrôles d’intégration uniquement : `cargo fmt`, `python3 scripts/check_native_coverage.py` (278 fichiers), puis `MACOSX_DEPLOYMENT_TARGET=26.2 cargo check --locked --no-default-features --features direct-metal,chat --all-targets` réussit en 10,51 s. Avertissement hérité de compatibilité future `block 0.1.6`. Aucun test, preuve Kani, benchmark ou contrôle numérique GPU relancé ; les mesures antérieures restent attachées à leurs sources/binaires d’origine. État : intégration source locale, fusion finale PR129 à effectuer, aucune app installée remplacée.
