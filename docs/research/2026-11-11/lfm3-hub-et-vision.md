# LFM3 · Hub et vision — 2026-11-11

[Journal du mois](../2026-11.md) · [Recherches](../README.md)

### HUB-LFM3-2026-11-11 — aperçu LFM3 et recommandations — préenregistré

- Demande : corriger le faux statut non pris en charge pour LFM3 et recommander
  le LFM3 de base ainsi que Heretic NX. Base isolée `e4b5ff4e` depuis GitHub,
  sans intégrer les nombreux changements locaux de l'ancien checkout.
- Reproduction : moteur publié 2.0.4/ead60d03, `hub details` marque `lfm3`
  unsupported pour toutes les variantes du dépôt de base et pour Heretic NX,
  alors que 104 forwards, 499 tokens et le chat natif Heretic passent.
- Hypothèse : allowlist obsolète dans `hub::model_preview`; ajouter les deux
  identifiants réellement pris en charge (`lfm3`, `lfm3_vl`). Aucun calcul
  d'inférence ni estimation mémoire inventée. Régression sur les deux familles,
  contexte conservé, inconnus toujours refusés; tentative Kani réelle.
- Recommandations : dépôts EXL3 publics personnels de base et Heretic, SHA
  immuables, sélectionner explicitement `8bpw` (ne pas ouvrir la première
  variante 4.49 du dépôt de base sous une étiquette 8 bits).
- Vérification : test rouge puis correctif, fixture CLI/Swift, variantes
  préférées présentes/absentes et cache, tests Rust CPU/chat et Swift,
  fmt/Clippy, build, parcours Hub réel et rendu des six cartes. Aucun benchmark,
  merge, release ni remplacement de l'application installé demandé.

HUB-LFM3 verification progress: red regression reproduced `lfm3` unsupported,
then all 13 Hub tests passed. Full Rust CPU/chat suite passed, Clippy strict
and CPU/chat CLI build passed. Swift's default macOS27.2 SDK failed on the
preexisting SwiftUI StateMacro plugin; the repository's documented SDK26.5
override builds successfully, and the full Desktop checks are running.

The first Kani harness through serde_json allocation plus symbolic u16
context exceeded the practical six-minute budget (roughly 5.5 GiB CBMC);
interrupted, no proof claimed. Keep its log at ../mlxl3-hub-kani.log. Extract
the unchanged production support predicate and verify the actual classifier
directly for both symbolic family selectors and near-name rejection, with
four reachable covers and unwind20. JSON parsing/context preservation remain
regression-tested; this proof does not claim the entire JSON path or GPU.

### VISION-DESKTOP-2026-11-11 — images LFM3-VL — préenregistré

- Extension explicite de la demande : joindre des images dans le chat LFM3-VL.
  Le moteur/bridge accepte déjà `images` et annonce `images_supported`; le
  Desktop n'importe que PDF/texte et ne décode/transmet pas cette capacité.
- Réutiliser cette voie, sans changer les kernels : images PNG/JPEG/WebP
  contrôlées par ImageIO, octets préservés, limites d'import bornées et
  annoncées, aperçu, encodage `images` sur les messages utilisateur, historique
  autonome et refus clair sur un modèle texte ou un ancien moteur.
- Vérifier import invalide/trop gros, mélange documents/images, doublons,
  ancien historique, conservation après suppression du fichier, changement
  de modèle, échange via le vrai pipe Swift et moteur VL physique si modèle
  disponible. Les documents de bibliothèque restent textuels.
- La première suite Desktop est arrêtée avant validation finale : le SDK27.2
  manque le plugin StateMacro; le SDK26.5 documenté compile. Une fixture déjà
  présente sur main a une fermeture raw-string sans `#` dans
  issue163-runtime-contract-check.swift, qui bloque la suite après les tests
  MTP rendus. Réparer ce caractère pour terminer les contrôles pertinents.
- La preuve Kani directe du prédicat utilisé en production réussit : 33
  checks, quatre couvertures, 0,19s, unwind20 et deux booléens symboliques
  (texte/vision, nom exact/nom voisin invalide). L'ancien essai JSON reste
  interrompu/non prouvé. Pas de preuve Swift/Metal revendiquée.

- Extension de livraison autorisée ensuite : publier Desktop v2.0.0-beta.11
  (build42) et moteur engine-v2.0.5-beta.1. Construire depuis la source isolée
  figée, embarquer exactement le nouveau moteur, vérifier le DMG et l'archive,
  publier en prerelease sans remplacer l'application installée ni fusionner
  les travaux concurrents. Aucun gain de vitesse demandé ou revendiqué.
- Le modèle VL8 a été téléchargé une fois après inventaire des caches ; SHA
  22e6da660378840af9e5d2aaadec96d66018870cfedef8b9509427658c632457
  vérifié. Pas de nouvelle quantification. Les contrôles physiques attendent
  la fin des compilations/proveurs pour éviter la contention.

- Python complet : 2760 passés, 156 ignorés (GPU, Torch absent, Linux),
  123 sous-tests, 10 avertissements, 259,62s. Inventaire MLX :314fichiers conforme.
- Images : 56 contrôles passent (PNG/JPEG/WebP réels, MIME des octets,
  GIF/invalide/tronqué/64M pixels/8Mio, pipe Swift, ancien moteur, changement
  de modèle, historique autonome, neuvième image sur plusieurs tours).
  Le premier harnais tentait de modifier un setter privé : remplacé par
  l'importeur public. Le test tronqué révèle une mauvaise catégorie d'erreur
  (dimensions absentes confondues avec trop grandes), corrigée puis retestée.
- Les 251 contrôles workspace/recommandations passent. Les suites Desktop
  sont continuées depuis le premier échec, sans répéter les contrôles déjà
  réussis. Un autre ancien harnais crée un NSTextView sans fenêtre/undoManager
  puis exige Undo ; rattacher la fixture à une fenêtre invisible et vérifier
  l'inscription d'une vraie édition. Aucun code d'éditeur modifié.
- Revue ciblée demandée ensuite, suivie d'une fusion si conforme : suivre
  import→draft/historique→encodage→capacité moteur et les variantes épinglées.
  Aucun blocage produit supplémentaire identifié à ce stade ; attendre les
  vérifications restantes avant fusion et publication.

### VISION-UI-COPY-2026-11-11 — extension utilisateur avant publication

- Afficher l'image dans le message et le brouillon au lieu de la seule
  pastille photo/nom. Conserver le ratio, l'aperçu complet au clic, le retrait
  et le nom accessible. Utiliser SwiftUI/AppKit existants, sans dépendance.
- Nettoyer les slogans dans modèles, accueil Agent, apparence et profils,
  avec des libellés FR/EN concrets. Garder logo, thèmes, navigation et les
  explications nécessaires (erreurs, permissions, coût mémoire).
- Direction : application macOS pour modèles locaux, identité MLXL3 actuelle,
  énergie1/rythme1/mouvement1. Motif conservé : vrai logo et titres sérif.
  L'image est le point visuel utile, aucun décor nouveau. Vérifier pixels
  rouges réellement rendus, deux largeurs, brouillon/historique et captures.
  Revoir ces changements avant la fusion autorisée et les deux releases.

- Itérations de densité demandées : suppression des libellés permanents
  Prêt sur Metal/Joindre/Envoyer/Nouvelle ligne, menu + pour fichiers/outils,
  sélecteur modèle déplacé près de la saisie (partagé avec Server/Lab), micro
  et envoi sur une seule barre. Miniature brouillon96×72, message240×180,
  ratio conservé. Références primaires : aide Claude get-started, sources
  pingdotgg/t3code ChatComposer/ComposerAttachmentStrip/CompactControlsMenu.
  Fenêtre Codex refusée par CUA ; aucune tentative de contournement.
- Dernier rendu : 58 contrôles images passent, deux largeurs680/1040.
  L'ancien oracle RGB absolu échoue malgré une image rouge visible : le
  profil ICC convertit le rouge en RGB≈.944/.293/.178 ; vérifier sa dominance
  rouge après décodage PNG/sRGB, sans changer l'image. Captures initiales
  translucides et échecs gardés ; fenêtre hors écran + fond réel corrigent
  le harnais. Aucun problème de pixels caché par une simple taille non nulle.
- Desktop agrégé par continuation : suite principale jusqu'aux Studios
  réussie ; 2240 contrôles responsiveness et suites bridge/rendu/transport
  réussis. Studios39tests Python puis58contrôles Swift passent, sandbox25 et
  protocole29 ; workspace44contrôles passent. Fixtures main réparées : raw
  string, undoManager absent, comparaison de chemin canonique fork et attente
  bornée de coloration asynchrone. Aucun code d'éditeur/AgentStore modifié.
