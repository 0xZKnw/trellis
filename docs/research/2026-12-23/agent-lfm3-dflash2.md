# Agent et DFlash2 LFM3 — 2026-12-23

## AGENT-DF2-308 — validé pour le parcours Agent 8 bpw, installé localement

**Question.** Peut-on activer et désactiver DFlash2 depuis le mode Agent de
Trellis 3.0.8, sans changer de modèle ni relancer le serveur entre les tours ?

### Avant la validation du portage

- Antécédent : LFM3-DF2-20261221, parcours DF2-15-PI du 21 décembre,
  dans la copie de développement `mix-stq1_0`. Nouveau contexte : la version
  3.0.8 (`662983e7`, moteur 3.0.5) a intégré Blood pour le 5 bpw mais le
  serveur Agent force le moteur natif. Reproduction sur l'application livrée :
  `python3 build/lfm3-dflash2/agent-check.py "/Applications/Trellis Desktop.app" http`
  échoue sur `KeyError: 'lfm3_dflash'` dans les capacités.
- Porter la prise en charge native existante et son réglage par requête.
  Aucun réglage expérimental supplémentaire à activer, aucun benchmark.
- Mac M5, MLX 0.32.2, LFM3-1.7B-EXL3-8bpw-818e13a9, draft local
  LFM3-1.7B-DFlash2-2e542886. Alimentation et débit non mesurés.
- Vérifications prévues : tests Rust, Kani sur les bornes, test physique
  LFM3 des logits et états contre la cible séquentielle, puis `agent-check.py`
  (Pi, HTTP : contexte 4096, seed 411, 24 tokens, comparaison exacte du texte
  sans draft / largeurs 15 et 7 / sans draft ; 0 et 16 refusés) et
  `packaged_lfm3_dflash_agent_switches_width_between_turns` sur l'application
  locale. Contrôler une génération effective avec propositions non nulles.
  Fichiers de validation dans `build/agent-dflash2/`.

### Résultats — 2026-12-23

- Témoin : le test Agent corrigé échoue avec le binaire installé
  `ceedfaf1dd51bc9e5945f1094308fdf3a6e8b262fcad637702eda038e424f823`
  à la lecture des capacités (`agent-before.log`). Premier assemblage :
  compilation moteur lancée avant la présence du module DFlash2, puis deux
  accès au mauvais champ dans les tests Rune (`native.log`, `rune.log`).
  Le test de clic échouait à 820 × 600, interrupteur hors champ
  (`rune2.log`). Carte déplacée avant l'échantillonnage pour LFM3.
- `cargo test --release --locked` dans Rune : 391 réussis, 37 ignorés,
  clics à 820 et 1280 points inclus (`rune3.log`). `cargo test --locked
  --no-default-features --features mlx,chat --lib --bin mlxl3-rs --
  --test-threads=1` : 1010 + 129 réussis, 602 + 21 ignorés (`native2.log`).
  Format et Clippy strict OK. Inventaires MLX et environnement à jour.
- Kani 0.68.0 : `kani --harness agent_model_controls
  apps/MLXL3Rune/src/model_controls.rs`, deux booléens et largeur i64,
  217 contrôles et 16 couvertures. `cargo kani --lib --no-default-features
  --harness …` : `lfm3_dflash_width_never_overruns` (trois usize),
  `lfm3_dflash_pair_budget`, `lfm3_dflash_{mask,path}_bounds` (16 éléments,
  déroulage 18), `lfm3_verify_groups_cover_each_row`. 12 couvertures atteintes,
  11 contrôles internes à Rust/Kani inatteignables, aucun échec. Voir
  `agent-kani.log`, `width-kani.log` et `paths-kani.log`. L'inventaire général
  `cargo kani --lib --no-default-features list --format json` plante dans
  `intrinsics.rs:243`, avec et sans `-Z stubbing` après correction de l'ordre
  des options (`manifest*.log`). Il reste non vérifié. Ces vérifications
  bornées ne couvrent ni MLX ni Metal.
- `lfm3_v6_verify_and_prefetch_bounds` : 98 contrôles et 4 couvertures
  supplémentaires réussis (`prefetch-kani.log`). Sur le M5, les trois tests
  ignorés sélectionnés séparément avec `--ignored --test-threads=1` et
  `MLXL3_LFM3_MODEL` / `MLXL3_LFM3_DFLASH2` ont réussi : comparaison des
  logits et du cache au calcul séquentiel, interruptions et pénalités
  (`physical.log`). `validate.py build/rust-runtime/mlxl3 sample` : contexte
  4096, température 0,85, graines 411 et 412, 64 tokens par sortie. À largeur
  15, 20/561 puis 25/496 tokens acceptés/proposés, mêmes empreintes par
  paire avec et sans draft (`sampled.log`). Ces compteurs viennent du bridge ;
  le transport HTTP ne publie que l'usage des tokens.
- `scripts/build-engine.sh` (MLX 0.32.2, cible macOS 26.2), puis
  `MLXL3_RUNE_REUSE_RUNTIME=1 scripts/build-rune-app.sh` avec `MLXL3_LFM3_BLOOD`
  pointant sur le binaire précédent : Trellis 3.0.8 (144), moteur 3.0.5,
  commit `662983e736107085772df72703a58e4c764170a5` modifié localement.
  SHA-256 du moteur `dca9d82244f657fa353a9e89b7228917d0130a11ba91d4387e422af93e2160d6`,
  de Rune `aac0a9a8cfe4cc1dbf8d382de83ef13f432ffe9d45096dddb8bfd74939b032c8`.
  Blood inchangé (`d3b39f822d842bc127e6133db692c48630d35021398101edbb9aa57d5a8d30fd`).
- Paquet : `agent-check.py` a confirmé le transfert Pi de la largeur 15
  et l'égalité du texte HTTP aux quatre étapes prévues, erreurs 400 pour
  0 et 16 (`http.log`). Le test Agent réel sans outils a renvoyé Paris,
  Rome, Madrid avec le même port et des largeurs 15, 7, puis champ absent
  (`agent-after.log`). Rendus `compact-final.png` et `large-final.png`.
- Installation locale après vérification de l'archive de sauvegarde et
  échange atomique. Signature ad hoc vérifiée par `codesign --verify --deep
  --strict`, empreintes vérifiées dans `/Applications/Trellis Desktop.app`.

### Contrôle après installation

Répéter une fois le test Agent physique ci-dessus avec `MLXL3_TEST_DESKTOP_APP`
pointant vers `/Applications/Trellis Desktop.app` et `MLXL3_TEST_CHECKPOINT`
vers le même 8 bpw. Vérifier que les fichiers réellement installés permettent
la bascule, puis relancer l'application et vérifier le processus macOS.

**Résultat.** 1 test physique réussi sur l'installation, même port pour
Paris (15), Rome (7) et Madrid (désactivé), voir `agent-installed.log`.
Application relancée, `NSRunningApplication` confirme le chemin et la fin du
lancement (PID 51260). La fenêtre de l'utilisateur n'a pas été pilotée :
les clics ont été testés dans les scènes Rune. Sauvegarde ZIP vérifiée
dans `~/Documents/MLXL3 Backups/`.

**Décision.** Conserver la correction locale, sans publication. Qualité :
égalité bit à bit des logits finis de forme `[1, 1, 128000]` et des états
KV/conv pour les cas physiques comparés. Activation et largeur mémorisées
par modèle ; outil et MCP désactivés pour le test Pi. Le 5 bpw Blood n'a
pas fait l'objet d'une nouvelle génération physique. Performances non
mesurées. Les preuves et journaux de build sont dans la copie temporaire
d'intégration, sans changement du dépôt `Documents/mix-stq1_0`.

## AGENT-DF2-308-Q5 — validé sur M5 et installé localement, 23 décembre

La capture et les arguments du processus Agent identifient le modèle
`LFM3-1.7B-EXL3-v2-5bpw-64b0bbd9`. C'est un autre checkpoint que le
8 bpw ci-dessus. Antécédent Q5-DF12 du 22 décembre, fiche `lfm3-dflash2.md`
du 21 dans `mix-stq1_0`. Le bridge natif de cette version exige le drapeau
`MLXL3_LFM3_Q5_DFLASH2=1` sur M5 pour annoncer le draft. Hypothèse :
activer cette détection uniquement pour le serveur Agent, en respectant
une valeur explicitement héritée, suffit pour rendre le bouton accessible
sans activer le draft avant le choix de l'utilisateur. Conserver intacts le
moteur `dca9d822…`, le draft local, Blood, le modèle et les autres modes.

Protocole : reproduire le défaut sur le test physique Agent du paquet
`aac0a9a8…` avec le 5 bpw, puis vérifier le même parcours sur la correction
(15, 7, désactivé ; même port, Pi sans outils). Vérifier sur le M5 les
logits et états face à l'exécution séquentielle du même 5 bpw et le
contrôle `df12_scope` de l'éligibilité. Vérifier la parité du texte HTTP
et les erreurs du protocole précédent sur le 5, avec T=0,20, k=80,
pénalité 1,05 de la capture. Contrôler le lancement Agent, la priorité
de l'environnement et l'interface Rune, réutiliser les contrôles du moteur
inchangé. Sauvegarder la version remplacée. Pas de mesure de performance.
Fichiers `build/agent-dflash2/q5-*`.

Témoin Q5 : échec sur les capacités au chargement (`q5-before.log`).
`cargo kani --lib --no-default-features --harness df12_scope` : 94 contrôles,
3 couvertures, aucune erreur (`q5-scope.log`). SHA-256 du modèle
`4a48f8e9ad0d58881cdca21c10d6d936b90c59c27ff3ce22ba3d82623dfa0987`,
draft `1270d95484a5bdc4c241007403c93e801882736e82ac27c4048f21749aea2ce8`.
Archive de la version 8 bpw vérifiée. Le second défaut ci-dessous impose de
reconstruire aussi le moteur ; pas de changement du calcul numérique.

## AGENT-DF2-308-TOOLS — lecture et écriture validées et installées localement, 23 décembre

Témoin réel LFM3 8 bpw, DFlash2 largeur 7, moteur `dca9d822…` : réponse
avec préambule puis bloc XML complet `write` pour `hello.py`, zéro tour
d'outil. Le test précédent lançait Pi sans outils et ne couvrait pas ce cas.
Le gabarit LFM3 autorise prose puis appels, le filtre générique exigeait
l'appel en début de réponse. Hypothèse : utiliser le traitement XML existant
après préambule pour LFM3 avec outils offerts, tant au fil des fragments
qu'au décodage final. Conserver les protections contre les blocs incomplets,
les exemples et les appels sans outils proposés. Ne pas rejouer le message
historique. Contrôles : cas déterministe dérivé de la capture, fragmentation,
réponse simple, cas négatifs, Kani sur la sélection et la coupure de flux,
tests et Clippy MLX + Rune. Modifier le test Agent physique pour utiliser Pi
avec ses outils ordinaires et vérifier dans un dossier jetable la création
d'un fichier Python à largeur 7 puis avec DFlash2 coupé. Recontrôler le 5
et le 8 sur le paquet final. Pas de benchmark.

Premiers résultats : `q5-physical.log`, 1/1 test M5 sélectionné par
`--ignored --test-threads=1 lfm3_dflash_logits_and_cache_match_serial`,
logits finis et 35 états KV/conv identiques bit à bit au 5 bpw séquentiel.
`q5-tools-kani.log` : sélection LFM3 booléenne avec et sans outils, état
de préparation, suffixe du marqueur sur 0 à 8 octets (déroulage 12) :
3 harnais et 6 couvertures réussis, 352 contrôles inatteignables dans
Rust/Kani. `q5-rune-kani.log` : 236 contrôles, 18 couvertures, dont la
présence ou l'absence de surcharge avec valeur témoin `0`. Clippy Rune OK.
Premier Clippy natif refusé sur deux tests de parité manuels
(`q5-tools-clippy.log`). Correction avec `is_multiple_of` ; autre cas
relevé à la revue : restituer les exemples cités jusque-là masqués par
le filtre. Refaire le build, Clippy, tests natifs et scénarios physiques
sur cette seconde version. Les cas de sélection Kani restent inchangés.

Rune : 392 réussis, 37 ignorés, dont le contrôle physique à sélectionner
explicitement. Première suite moteur : 1011 + 129 réussis, 602 + 21 ignorés.
Revue du contrat `AGENT-2026-12-05-PI-TOOLCALL-TIMEOUT` : un appel annoncé
avant validation peut se terminer avec des arguments vides. Compléter le
contrôle des exemples cités dès l'annonce du nom, vérifier l'absence
d'annonce dans le test négatif et refaire les contrôles du filtre et du
paquet. Conserver les signes de vie et le nom des vrais appels.

Seconde suite moteur : 1011 + 129 réussis, 602 + 21 ignorés ; Clippy
strict OK. Compilation release intermédiaire interrompue (E0599 : le
binaire attendait `preparing_name` durant l'édition alors que la bibliothèque
avait déjà été compilée, `q5-tools-engine2.log`). Nouvelle construction sur
sources stables. Harnais Kani du filtre confirmés (`q5-tools-kani-final.log`).
La surcharge explicite `MLXL3_LFM3_Q5_DFLASH2=0` est préservée par le test
de lancement réel du faux moteur (1/1).

Vérification complémentaire de la capture : envoyer uniquement la chaîne
de réponse concernée sur l'entrée standard d'un lecteur Rust local lié à
la bibliothèque native. Vérifier, sans appel d'outil ni écriture de code
généré, que toutes les coupures UTF-8 donnent un seul `write` avec le
chemin, l'indentation et le préambule attendus. Ne conserver que les
compteurs de contrôle, pas le contenu du message.

Résultat `q5-tools-capture.log` : 540 coupures testées sur la réponse
signalée. Le parseur générique seul renvoie zéro appel ; la chaîne LFM3
en restitue exactement un à chaque coupure, avec le préambule visible,
le bon chemin et le contenu du script (indentation comprise, hors blancs
de fin de paramètre). Le programme généré n'a pas été exécuté.

Sources finales : tests natifs MLX et chat 1011 + 129 réussis, 602 + 21
ignorés (`q5-tools-native3.log`), Clippy strict moteur et Rune, formatage,
inventaires MLX et environnement et `git diff --check` réussis. Les
contrôles physiques du paquet sont exécutés séparément des suites standard.

Paquet final : moteur `181423a21c31d1f717ff420b6f02443501a6c5f70eec5f5345e2f5ffcf02538c`,
Rune `2da8548fd1f877e2dedd7f549b93c5232e3e06b012e22beef7d5b6dc3c8876c3`,
Blood inchangé, signature locale valide. Premiers tests `q{5,8}-agent-tools.log` :
les deux modèles lisent le témoin et écrivent `hello.py` exactement à
largeur 7. Sans draft, `write` aboutit mais le modèle annonce `another.py`
au lieu de `autre.py` : erreur de chemin sur les deux tests, fichier attendu
absent. Reprendre les trois tours séquentiels à l'identique avec le dernier
chemin cité explicitement comme littéral à préserver, vérifier le même
nom et le même contenu sur disque. Changement limité à l'invite du test ;
pas de réécriture automatique des noms demandés ou générés dans l'app.

**Résultats finaux.** `agent-check.py` adapté en mémoire au 5 bpw avec
`MLXL3_LFM3_Q5_DFLASH2=1`, T=0,20, k=80, pénalité 1,05, graine 411,
contexte 4096 : texte identique, 24 tokens, pour désactivé → 15 → 7 →
désactivé ; 0 et 16 refusés (`q5-http.log`). `cargo test --release --locked
pi::tests::packaged_lfm3_dflash_agent_switches_width_between_turns --
--exact --ignored --nocapture` dans Rune sur le paquet préparé dans
`/Applications`, avec `MLXL3_TEST_DESKTOP_APP` et `MLXL3_TEST_CHECKPOINT`
pour chaque modèle, outils Pi par défaut : 1/1 par modèle, même port
pendant les trois tours de chaque test, lecture du témoin à largeur 15,
création réelle de `hello.py` à largeur 7 puis `autre.py` sans DFlash2,
contenus exacts vérifiés sur disque, aucune balise brute. Voir
`q8-agent-tools2.log` et `q5-agent-tools2.log`. Le test conserve le nom
littéral explicite ; il ne garantit pas que le modèle respectera tous les
noms ou choisira toujours un outil. Les autres outils et serveurs MCP
n'ont pas été testés physiquement. Pas de mesure de débit.

**Décision.** Paquet échangé atomiquement après sauvegarde ZIP vérifiée
(`Documents/MLXL3 Backups`, avant DFlash2 Agent 5 bpw). Signature ad hoc
et correspondance octet par octet des trois exécutables contrôlées dans
`/Applications/Trellis Desktop.app`. Lancement macOS terminé, PID 61078,
serveur 61090 et bridge natif 61091 sur le 5 bpw de la capture, détection
Q5 présente dans les deux processus. Aucun changement de l'historique
par le test, aucune publication. Les contrôles formels restent limités aux
harnais décrits ; l'inventaire Kani général reste bloqué comme ci-dessus.
