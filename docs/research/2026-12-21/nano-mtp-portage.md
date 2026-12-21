# Nano · portage MTP sur le moteur courant — 21 décembre 2026

## NEMOCHONK-20261221-75 — qualité validée sur les entrées, débit non mesuré

**Question.** Les contrôles de [69](../2026-12-20/nano-mtp1-hybride.md),
[70](../2026-12-20/nano-verification-qad.md), [71](nano-mtp2-relectures.md)
et [73–74](nano-partage-k2.md) passent-ils après portage sur `main` ?

### Avant l’essai

- **75a**. Base `433b40d5ff75b21ee8244dfbfa72452d37b060bf`, branche
  `feat/nano-qad-mtp2` dans `build/nano75/pr`. Conserver l’arbre de départ
  et ses changements concurrents. Importer uniquement les mécanismes
  qualifiés : cache hybride et réduction de 69f, fenêtre de trois positions
  NT1 de 70d2, avec ou sans réutilisation et partage K2 de 71b/73b3.
  Exclure les sondes, les alternatives de cache et la variante 72b, qui
  partitionne les produits autrement. Ne pas appliquer le delta `base69f`.
- Le moteur courant réserve le contexte de 327 680 tokens. Maintenir cette
  réserve, le repli classique au-delà de 2 048 tokens, les gardes de 12 Go
  et la charge des lectures temporaires. Borner les capacités hybrides au
  budget par couche restant après la réserve spéculative. Préserver les
  réglages existants et le choix explicite de la profondeur dans le bridge.
  Activer uniquement avec `MLXL3_NEMO_MTP_HEAD=bundled` et
  `MLXL3_NEMO_MTP_WINDOW=hybrid|mtp2|mtp2-k2` pour SC 2.12 sur M5.
- **75b**. Vérifier les chemins et l’inventaire d’environnement. Cargo
  `--locked --offline`, `fmt`, Clippy strict et tests `--no-default-features
  --features chat` puis `--release --features mlx,chat` (lib, binaire,
  tests CLI et `trellis`), LTO désactivé, 16 unités, MLX 0.32.2, cible
  26.2. Kani `--lib --no-default-features`, préfixe et budgets puis
  `nemochonk::`. Couvrir refus, EOS, limites, admission, permutation et
  activation invalide, vérifier la sensibilité à une mutation. Aucune
  preuve formelle du GPU. CI Rust, Kani et inventaire à contrôler sur la
  tête exacte de la PR demandée.
- **75c**. M5 24 Gio, macOS 27.2, batterie ≥25 % économie désactivée ou
  secteur, contrôles isolés sous verrou et limites de 70d2. WynnD SC
  2,12 bpw QAD `40f865717ce39936684c4bd5489d67441ef16908`, inventaire
  `7175be8f…`. Vérifier les trois nouveaux modes et le défaut de la tête
  intégrée : 89 positions et leurs 262 144 logits finis par position,
  états aux frontières confirmées et plans bit à bit, réduction, CLI et
  bridge. Reprendre les cinq oracles de 74 (26→64, 42→209, 44→68,
  52→100, 60→154), ID, texte, arrêts, requêtes refusées et profondeur.
  Journaux et empreintes sous `build/nano75/`. Aucun débit du portage
  déduit de ces contrôles. Publication limitée à la branche et à la PR,
  sans fusion ni installation. Étude de la prose après ouverture de la PR.

### Résultats

- **75a — code local**. Import sélectif `build/nano75/import.py`, sans
  les sondes ni la simulation de cache. Les deux modes MTP2 réutilisent
  les poids de la troisième position ; seul `mtp2-k2` partage les produits.
  La limite de la couche borne chaque part après le partage 40–96,
  avec un minimum de 72 disponibles au chargement ; réserve au chargement
  de 512 Mio par ligne spéculative. Le compteur de propositions tient
  compte du second candidat seulement quand le premier est confirmé.
- **75b — en cours**. `cargo` absent du PATH initial ; reprise par
  `zsh build/nano75/check.zsh` avec `$HOME/.cargo/bin`, Rust 1.98.1.
  Format et Clippy strict natif tous targets réussis (`clippy1.log`,
  avertissement de compatibilité future de `block 0.1.6`).
  `kani nemo_verified_prefix` (0.68.0 / CBMC 6.11.0) : 43 obligations,
  cinq couvertures satisfaites, deux candidats et budget symboliques
  (`prefix.log`). Suites et GPU à qualifier.
- **75b, suite**. `kani nemochonk::` : 27/27, 192/192 couvertures,
  36 vérifications internes inatteignables (arithmétique, décalages et
  offsets de types de taille nulle), aucune couverture manquante. Bornes
  de 10 experts et de deux blocs pour le harnais de réduction, sans preuve
  de Metal ni de l’ordonnancement. `cpu1.log` 923 réussis / 24 ignorés
  (lib, binaire, CLI Nano), `cpuclippy.log` OK. Dans la copie jetable `mut`,
  ne pas décompter la première place a fait échouer le test du préfixe
  (2 contre 1, `mutation.log`, copie restaurée). Suite CPU complète lancée
  sur le bon code. `qual.py test` et recherche CrossHair sur `counts.py`
  (trois postconditions, 6 s par condition, `uvx --offline --from
  crosshair-tool crosshair check`) sans contre-exemple.
- **75b validé localement** : `cpu test` 1 028 réussis / 27 ignorés
  (`cpufull.log`, hors doublons des processus enfants) ; natif release
  `test --lib --bin mlxl3-rs --test nemochonk_cli` 1 106 / 589
  (`native1.log`). `cargo fmt --check` et inventaire d’environnement OK.
  Inventaire MLX : 10 fichiers Nano concernés ; durées de planification
  Kani estimées à partir de la compilation de 4,54 s + temps par preuve.
  Tests Python initiaux 4/94 réussis/ignorés (`pyci.log`, `prlimit`
  Linux absent). CI de la PR à vérifier.
- **75c lancé** `.venv/bin/python -I -u build/nano75/qual.py qual1
  mtp2-k2 mtp2 hybrid default`, `qual1.log`, `qual1/*/status.json`.
  SHA-256 `engine` (`mlxl3-rs`)
  `fa346534c5944693f7fa4f652c2c691e88afb39664f80f64053dbe890b0f1636`,
  tests `a4f4bf6284e4bb3c42181035e846df6216ad3468e0e33739adbc93ab501c99b4`,
  intégration `76e2e8ff44850b0d9d8152762a16fe42eb18b8a5577d73c78567e46fa033bd00`,
  `trellis` `afbc2a61704d07ae983be6aeee482a87e20aac86acdb02621f57bf3daa758836`.
- `8761bf0cb2f8d5f40283eed4e1bc25e7206d1035` fige les sources portées.
  Inventaire MLX 384 fichiers, `pyci2.log` : 10 tests réussis, deux
  sous-tests, 94 ignorés Linux ; six contrôles purs des obligations,
  durées et partitions appelés aussi directement par `runpy`, tous réussis.
  `test_runner.py -v` : deux tests du pilote réussis (mutations ID,
  octets, EOS, liste vide, préfixes ; erreur, silence, timeout et
  réponse invalide). `invalid.py` : contrôles négatifs de chargement
  sans tête et avec fenêtre inconnue, sous le même verrou.
- Premier contrôle `qual1/mtp2-k2-scores` : 150 lignes K2, 41 fenêtres
  triples dont 24/13/4 avec 0/1/2 propositions acceptées, 1 148 appels,
  23 670 banques, 6 274/6 274 prélectures utiles, capacité maximale
  de 76 au lieu des 96 du prototype. Qualification complète en cours.
- **75c terminé** : `qual1.log` `a9c0480f…`, `qual1/status.json`
  `1cd8c5a1…` : 33/33 processus réussis. Quatre parcours de 89 positions
  × 262 144 logits finis identiques bit à bit à la référence individuelle,
  états vérifiés aux frontières engagées, plans et réduction contrôlés ;
  quatre tests bridge (récupération après erreur), 16 requêtes bridge
  supplémentaires dont huit replis ; 20/20 CLI identiques aux oracles
  classiques 68d et 69g en ID, octets et arrêts. Les deux modes MTP2 ont
  les mêmes préfixes, 74 bonus pour 135 fenêtres sur le récit, contre
  60/149 à profondeur 1 (EOS compris). `invalid1` : les deux réglages
  invalides ont échoué avant émission, comme attendu. Batterie 48→43 %,
  économie désactivée. Pics CLI processus 7 880 137 256, MLX
  7 571 860 228 octets. Ces tests de correction ne mesurent aucun gain.
  Les défauts de la référence française décrits dans [74](nano-partage-k2.md)
  subsistent. Pas de test à 300k, ni de preuve de la génération complète.
- **Intégration** : branche `feat/nano-qad-mtp2` poussée pour revue,
  modes expérimentaux, aucune fusion, installation ou release. L’index
  et les cinq fiches locales 69–74 ont été inclus avec les sources ;
  les modèles, journaux bruts et archives privées restent locaux.
