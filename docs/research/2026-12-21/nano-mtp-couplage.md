# Nano · échantillonnage du bridge avec MTP

## NEMOCHONK-20261221-78c — portage 78c4

Le [portage 75](nano-mtp-portage.md) au commit
`00434eada532d8c22687efd0b3445cf8e70a570f` sert de témoin classique.
Hypothèse : si le bridge ne tire qu'à la position courante, le rejet
d'une proposition ne consomme aucun tirage supplémentaire. La paire ou
le trio calcule les logits à l'avance. Seul le préfixe confirmé est
publié dans le cache. `MLXL3_NEMO_MTP_COUPLED=1` requiert la tête
`bundled` et la fenêtre `hybrid` ou `mtp2-k2`. Option expérimentale
désactivée par défaut. Repli classique au-delà de 2 048 tokens, limite
de contexte de 327 680 tokens et budgets mémoire inchangés.

### Contrôles physiques 78c2

M5 24 Gio sur secteur, macOS 27.2, MLX 0.32.2, Rust 1.98.1.
WynnD/NemoChonk-Nano-95B-A7B-Preview-exl3-2.12bpw-QAD en lecture seule,
révision `40f865717ce39936684c4bd5489d67441ef16908`. Traces locales
sous `build/nano78/` ; empreintes SHA-256 abrégées. Témoin
`../nano75/engine fa346534…`, `coupled-engine b0c52da9…`,
`coupled-test b38fccce…`, `coupled-cli 76e2e8ff…`.

- `couple1/trace1/status.json 27051163…` puis arrêt sur charge CPU.
  Reprise sous garde assouplie pour le service multimédia, uniquement
  pour la correction : `quality.py couple2 resume scores cli edge fr story
  search`, `couple2/trace2/status.json d962cc7f…`.
- `coupled_matches_target` : 26 tokens d'entrée, graine 42, 64 décisions
  gloutonnes, 64 à T=1 et 32 avec pénalités **par profondeur**. À chaque
  décision, 262 144 logits finis identiques bit à bit, mêmes IDs et état
  aléatoire. Comparaison des 144 tableaux d'état après 117 et 108 pas
  simples ou fenêtres complètes. Trois interruptions ou erreurs injectées
  par profondeur, sans tirage anticipé.
- `couple2/status.json 022d0883…` : 38/38 comparaisons du bridge conformes
  (octets, longueurs, arrêts, taille KV), deux tests de scores, deux
  intégrations `chat` et deux CLI directs réussis. Le protocole public
  n'expose ni le générateur ni les IDs bruts. Le contexte maximal et
  l'ensemble des graines restent hors de cette validation.

### Débit 78c3 — non concluant

`speed.py speed1 fr`, `speed1/summary.json a39b4640…`, garde stricte,
38→64 tokens. Une chauffe par mode puis A H T A T H A, A classique,
H `hybrid`, T `mtp2-k2`, deux requêtes par processus. Les 20 réponses
sont conformes. Médianes A/H/T en tok/s : 22,741/22,929/21,009 en
glouton et 22,501/22,227/18,254 à T=1. Dérive du témoin échantillonné
−12,08 %. Le récit a été interrompu pendant le passage T (`speed2.log
a99b8f45…`). Aucun gain établi, seuil de 30 tok/s manqué.

### Portage 78c4 — contrôles locaux

Comparer les sources à `coupled-src.tgz 54cc70bf…` sur la même base
avant de reprendre les résultats physiques. Sur 36 fichiers Rust et
Metal, 30 identiques et six avec uniquement des retraits de sondes de
test ou de preuve sans rapport avec le couplage. Chemins de production
identiques. Aucune nouvelle mesure GPU lors du portage.

- `cargo test --locked --no-default-features --features chat --lib --bins` :
  840 + 83 + 83 réussites, 21 + 3 + 3 ignorés (`ship-cpu.log c330ff06…`).
  `cargo fmt --all -- --check` et Clippy strict `--release --features
  mlx,chat --lib --bins --tests` réussis (`ship-clippy.log 3a86549d…`).
- `cargo kani --lib --no-default-features --harness nano_causal_choices`
  (`ship-kani.log 7036fe2d…`) : budget et propositions symboliques,
  trois choix, déroulage 5. Zéro échec sur 273 obligations, un décalage
  inaccessible dans `fmt::Arguments`, 6/6 couvertures. Vérifie les indices
  éligibles et la publication unique du préfixe confirmé pour une fenêtre
  terminée. La preuve bornée ne couvre ni MLX ni le générateur aléatoire.
  Le test CPU détecte la mutation qui avance après refus (`cursor-mutant.log`).
- `pytest -q tests/test_kani_ci.py tests/test_env_inventory.py` :
  4 réussites, 94 tests Linux ignorés localement. Sept contrôles purs
  d'inventaire et de répartition Kani exécutés séparément avec succès.
