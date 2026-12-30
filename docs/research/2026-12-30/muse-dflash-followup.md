# Muse DFlash2 — priorités hautes après PR #335

Base : branche `perf/muse-dflash-lossless` au commit `69296eb6` (PR
[HENK0O/trellis#335](https://github.com/0xZKnw/trellis/pull/335), CI verte),
Blood 0.0.24, M5 24 Gio. Travail local sur une branche dédiée
`perf/muse-dflash-priority2`, sans toucher à la PR #335 avant qualification.
Même exigence : toutes les optimisations restent **strictement lossless**
(parité bit à bit avec l'AR et les sorties/decisions de référence).

## MDF2-1 — Fenêtres Mul1 et lots exacts `qmm8c` / `MoeProjectionBatch`

**Question.** Réduire le coût des fenêtres de décodage Mul1 dans le chemin
échantillonné exact (`coal_weights` de `qmm8c`/`qmv_coal16` et
`moe_fast_weights` de `MoeProjectionBatch`), qui reste dominant à largeur 7
et coûteux à largeur 15.

### Avant l'essai

- Antécédents : MDF-3a/b/c (PR #335) ont apporté le half brute
  `0x6400+sum`, le FMA `half2` groupé, `moe_stream_window` et `qmm16c`
  (R=16) pour `batch=9..16`. Profils antérieurs : la largeur 15 a gagné
  ~10,5 % ; la largeur 7 n'a pas montré de gain établi, et `qmm8c`/`k3`
  restent majoritaires. Audit : `coal_weights` charge deux paires de mots
  (4 LDG) pour deux fenêtres alors que les 2 fenêtres couvrent souvent les
  mêmes mots (`rate=8` : 2 mots uniques pour 32 voies ; `rate=5..7` :
  2 ou 3 mots selon la voie). Dans `moe_fast_weights<K>`, `p2` est chargé
  conditionnellement via `fw.third`, or pour K=2,3,4 (rates 4,6,8) la
  condition est toujours fausse mais reste dynamique.
- Hypothèse MDF2-1a : dans `coal_weights<Rate,true>` pour Rate 5..8,
  précalculer par voie les indices `prev,i1,next`, les décalages `s1,s2` et
  le booléen `same = (i2 == i1)` ; charger `A=w[prev]`, `B=w[i1]`, puis
  `C=w[next]` uniquement si `!same` ; construire `indow1=(A,B)>>s1` et
  `indow2=(same ? (A,B) : (B,C))>>s2`. Remplacer `moe_fast_weights<K>` pour
  K=2..4 par un chemin sans troisième mot (`p2=0`) et sans chargement
  conditionnel de `i2`.
- Portée : `engine/patches/exl3/kernels.blood` et
  `engine/src/shared/nano_projection_batch.blood` uniquement ; aucune
  modification des sommes, du codebook, des FMA `half2` ni des ordres
  d'accumulation.
- Validation : `TB_MUL1_PARITY=1` (24 combinaisons forme/rate/lot, sorties
  bit à bit contre projections une ligne) ; `muse_sample_tests` avec
  checkpoint et assistant (tirages/RNG/KV/continuations identiques à l'AR,
  largeurs 1,3,7,15) ; tests composants QMM/draft/ring/mul1 ; CLI 523 IDs
  SHA des 202 048 logits identique ; `verify_mul1.sh --cbmc` adapté aux
  nouvelles expressions (24 × 114 obligations minimum, 5/5 couvertures) ;
  mutation d'un indice/décalage rejetée.
- Mesure : profils étapes `bench_metal.py` avant/après (largeur 7 et 15,
  `text:340:24:0.7`) et paires AB/BA `bench_trellis.py` si fenêtre secteur /
  batterie stable ; comparer au binaire `.bench/bin/mdf6` (PR #335) et à
  `.bench/bin/base` (HEAD 7cb3a4d0). Conditions machine partagée notées.

### Résultats — 2026-12-30

- **Rejeté / non intégré (régression ou gain non établi).** Deux formes ont
  été implémentées et validées bit à bit : `coal_weights` avec fenêtres
  `Mul1Window` précalculées (2 mots uniques + 1 mot suivant, sélection
  `same`), et `moe_fast_weights<K>` sans troisième mot pour K=2..4. La
  variante conditionnelle `if (!mw.same) c0 = w[mw.next]` a passé les
  composants 21/21 avec `TB_MUL1_PARITY=1` (`mdf2a-components.txt`), le test
  échantillonné 1/1 (`mdf2a-sample.txt`) et la CLI 523 (`3d336b0b…5b70d9`,
  out identique). `verify_mul1.sh --cbmc` adapté passe 24 combinaisons × 130
  obligations, 5/5 couvertures après correction du harnais C pour éviter le
  débordement volontaire `0u - end` (premier passage : 2 échecs d'overflow
  seulement, dans le harnais).
- Une seconde forme sans chargement conditionnel (`c0 = w[mw.next]` chargé
  toujours, `pair2` prenant `b0` quand `same`) a d'abord échoué
  `mul1_parity_tests` (mauvaise chaîne basse quand `same` : `c0` au lieu de
  `b0`) ; corrigée en `(mw.same ? a0 : b0) | (mw.same ? b0 : c0)`, elle
  passe `mul1_parity_tests` 3/3 dans le worktree isolé.
- Performance modèle (M5 24 Gio, `bench_trellis.py`, sorties identiques
  `token_hash ff685bd7…`, `answer_sha deb64b64…`, batterie, `ext_load=0`) :
  - largeur 7, `text:340:64:0.7`, paires 2, conditionnelle (mdf2a vs mdf6) :
    mdf6 20,377/19,159 t/s contre mdf2a 19,319/19,711 t/s (moyennes 19,77
    contre 19,52 t/s) ;
  - largeur 7, forme sans branche isolée (mdf2a2 vs mdf6) : 22,073/19,778
    contre 20,671/20,232 t/s (20,93 contre 20,45 t/s) ;
  - largeur 15, même forme : 22,339/21,189 contre 21,665/21,446 t/s (21,76
    contre 21,56 t/s) ;
  - `moe_fast_weights` seul (`mdf2a-moe`, largeur 7) : 20,299/19,308 contre
    19,594/19,461 t/s (19,80 contre 19,53 t/s).
  Aucun gain reproductible ; léger ralentissement dans les fenêtres appariées.
  Conclusion : les lectures redondantes étaient déjà servies par le cache et
  les sélections/registres ajoutés coûtent plus que le LDG économisé. Code
  retiré du worktree (patch conservé dans `.bench/mdf2-1-rejected.patch`,
  hors suivi) ; aucune mesure AC ni validation de la variante sans branche en
  modèle complet. Preuves : `mdf2a-components.txt`, `mdf2a-sample.txt`,
  `mdf2a-verify-mul1-cbmc.txt` et `data/mdf2a*-p2.jsonl` sous
  `docs/research/2026-12-30/` (logs bruts de la variante sans branche dans
  `.bench/log/mdf2a2-*.log`).

## MDF2-3 — Attention GQA mutualisée (cible et draft)

**Question.** Dans `muse_attention`, seize têtes de requête relisent seize fois
le même KV (deux têtes KV) pour chaque position ; `md_attention` fait de même
avec quatre têtes par tête KV. Peut-on mutualiser les lectures KV entre têtes
d'un même groupe GQA sans modifier un seul bit des sorties ?

### Avant l'essai

- Contrainte : conserver strictement l'ordre de réduction actuel de
  `muse_attention` (huit groupes SIMD par `t = sg, sg+8, ...`, puis fusion
  `sg = 0..7` dans l'ordre) et de `md_attention`, ainsi que les arrondis F32
  et FP16 existants. Le changement ne doit modifier ni la quantification KV,
  ni la loi de tirage, ni les décisions de la cible.
- Changement proposé : regrouper plusieurs têtes de requête partageant une
  même tête KV dans un même threadgroup (cible : 4 têtes par groupe, grille
  `8 × rows` au lieu de `32 × rows` ; draft : 4 têtes par groupe, grille
  `1 × rows` au lieu de `4 × rows`), charger K et V une fois par `t`, calculer
  chaque tête avec la même boucle et les mêmes opérations, puis fusionner les
  partiels par tête dans le même ordre. Mémoire threadgroup : 4 × 4 Kio pour
  la cible.
- Validation : nouvel oracle Metal comparant l'ancien noyau inline et le
  nouveau bit à bit sur des entrées aléatoires, positions/anneau/global et
  toutes les têtes ; tests `muse_ring_tests`, `muse_draft_gpu_tests` et
  `muse_sample_tests` ; CLI 523 ; mesure du profil d'étapes et paires AB/BA
  sur contexte court et long. Aucune modification des noyaux QMM.
- Preuves : `.bench/log/mdf2-3-*.log`, profil JSON sous
  `docs/research/2026-12-30/data/`.

### Résultats — 2026-12-30

- **Conservé localement (cible seulement ; gain court contexte non visible,
  gain noyau et long contexte établis par sonde).** `muse_attention` traite
  maintenant 4 têtes de requête d'un même groupe GQA par threadgroup
  (`8 × rows` au lieu de `32 × rows`, 4 × 4 Kio de partiels + 256 octets) ;
  K/V sont chargés une fois par `t` et chaque tête conserve exactement la
  boucle `t = sg, sg+8, …` et la fusion `sg = 0..7` d'origine. Dispatch mis à
  jour dans `muse_model.blood`, `muse_ring_tests.blood` et
  `tools/inference/models/muse_gpu_tests.blood` ; ajout de l'oracle Metal
  bit-à-bit ancien noyau inline contre nouveau (17 cas, 32 têtes, anneau et
  global). Le harnais `muse_gpu_tests.blood` avait par ailleurs un test QK
  obsolète (buffer RoPE 5 non lié), corrigé en amont par `63115e6` ; après
  rebase sur `main`, la branche n'y ajoute que la grille attention `32 → 8`.
- Validation : composants 25/25 (`mdf2-3-4-components.txt`), dont le nouvel
  oracle attention ; `muse_sample_tests` 1/1 avec checkpoint + assistant
  (`mdf2-3-4-sample.txt`, tirages/KV/continuations identiques) ; CLI 523,
  SHA des 202 048 logits `3d336b0b…5b70d9` et sortie identiques
  (`mdf234-cli`), `verify_muse_ring.sh --cbmc` : 0/20 échec, 5/5
  couvertures (`mdf2-3-verify-ring-cbmc.txt`) ; `muse_gpu_tests.blood` 2/2 ;
  `ci_suite.py engine` 387 tests passés (`mdf234-ci-engine.txt`).
- Sonde GPU directe `.bench/probe/attn.swift` (4 couches, ABBA, mesures en ms
  par dispatch/layer, ancien/nouveau = gain) : sliding court r16
  0,301→0,211 ms (×1,350) ; sliding fenêtre pleine r16 0,732→0,608 ms
  (×1,233) ; global 2048 r16 0,732→0,610 ms (×1,201) ; global 8192 r4
  0,871→0,797 ms (×1,103) ; global 32768 r1 1,990→1,576 ms (×1,267) ;
  global 65536 r1 3,849→3,163 ms (×1,225). Log :
  `mdf2-3-attn-probe.txt`. C'est une mesure de noyau isolé, pas un débit
  modèle long contexte.
- Modèle court contexte (AC, `ext_load=0`, largeur 15, `text:340:64:0.7`,
  paires 2, attn vs mdf6) : débit 20,229/20,219 contre 20,593/20,126 t/s
  (moyenne 20,22 contre 20,36 t/s, écart dans le bruit) ; préfill inchangé
  dans le bruit ; sorties identiques (`token_hash ff685bd7…`,
  `answer_sha deb64b64…`, 5 blocs, 75 proposés, 59 acceptés). La part
  attention est faible à 340 tokens ; conserver pour le long contexte.
- Limite : `md_attention` du draft n'a pas été mutualisée (hors périmètre de
  cette passe) ; aucune mesure modèle long contexte (32k+) n'a été lancée.

## MDF2-4 — Draft : RoPE précalculée et ligne masque en cache

**Question.** Le draft recalcule la RoPE par tête et relit la ligne masque à
chaque couche ; le tableau RoPE précalculé par chunk a déjà été validé pour la
cible (MDF-6). Peut-on appliquer le même traitement au draft et réduire les
lectures redondantes sans modifier les propositions ni la sortie finale ?

### Avant l'essai

- Contrainte : propositions et sorties finales identiques bit à bit ; aucun
  changement des arrondis, de la quantification ou du masque.
- Changement proposé : table RoPE par chunk pour `md_qk` (mêmes expressions
  `pow`/`cos`/`sin` en F32), cache de la ligne masque déjà lue, déduplication
  des calculs `md_edges`/`md_embed` et réemploi des buffers sans mutation
  d'alias. Aucune modification de `md_top`/`md_pick` hors cache strictement
  équivalent.
- Validation : `muse_draft_gpu_tests`, `muse_draft_tests`,
  `muse_sample_tests` (largeurs 1,3,7,15, anneau), oracle bit à bit des
  propositions pour préfixes réels, CLI 523 et paires AB/BA.
- Preuves : `.bench/log/mdf2-4-*.log`.

### Résultats — 2026-12-30

- **Conservé localement (parité validée, gain vitesse non établi, mémoire
  réduite).** Implémenté : table `md_rope` float4 (512 entrées par chunk) lue
  par `md_qk` avec les mêmes expressions `precise::pow/cos/sin` ; cache de la
  ligne masque BF16 dans `MuseDraft` indexé par `(shard, file_off, byte_len)` ;
  `md_edges` calcule un contexte par `p` (16 tâches de 16 `c`) au lieu de deux
  tâches de 8 `c` ; suppression du buffer `out` (`-3,4 Mio`) au profit de
  `norm` en place et ajout de `rope` (`+64 Kio`, net `-3,33 Mio`).
  Ajout d'oracles Metal bit-à-bit RoPE draft, `md_edges` et `md_norm` en
  place.
- Validation : composants 25/25 (`mdf2-3-4-components.txt`), dont les
  nouveaux oracles ; `muse_sample_tests` 1/1 (`mdf2-3-4-sample.txt`, tirages,
  RNG et KV identiques à l'AR) ; CLI 523 identique
  (`3d336b0b…5b70d9`) ; `muse_gpu_tests.blood` 2/2 ;
  `verify_muse_draft.sh` CBMC : `VERIFICATION SUCCESSFUL`, 4/4 couvertures,
  mutation hors borne rejetée (`mdf2-4-verify-draft-cbmc.txt`) ;
  `ci_suite.py engine` 387 tests passés.
- Performance (AC, `ext_load=0`, largeur 15, `text:340:64:0.7`, paires 2
  puis 4, draft vs mdf6, sorties identiques `ff685bd7…`/`deb64b64…`) :
  - paires 2 : débit 20,637/20,377 contre 20,952/20,177 t/s (moyenne 20,51
    contre 20,56 t/s) ; préfill dans le bruit ;
  - paires 4 : ratios draft/mdf6 des débits 0,934, 1,011, 0,986, 1,004
    (médiane ≈ 0,995) avec forte dérive thermique descendante (le premier
    passage à 23,37 t/s est un outlier). Aucun gain modèle reproductible,
    cohérent avec des noyaux draft déjà très courts (`md_qk` ≈ 0,5 ms,
    `md_edges` ≈ 0,1 ms sur 2 blocs dans les profils antérieurs) ; le gain
    certain est mémoire/IO, pas le débit court contexte.
- Décision : conserver localement pour le gain mémoire borné et la
  suppression de calculs redondants ; ne pas annoncer de gain de vitesse.
  Preuves : `data/mdf2-4-draft-df15s-p{2,4}.jsonl`.

## MDF2-2 — Vérification gloutonne `muse_split` : cache de mots entre `k`

**Question.** Après le partage `j/j+1` de MDF-1a (4 paires de mots par voie
et par tuile K16), peut-on réduire encore les chargements de mots dans les
taux où les paires consécutives se chaînent (`a_next.x == a_cur.y`) ou
partagent la même paire (`rate=8` : 5 mots uniques pour 8 chargés ; `rate=7` :
idem pour 24 voies ; `rate=10` : 5 ou 6 mots ; `rate=5/6` : motifs par voie) ?

### Avant l'essai

- Hypothèse MDF2-2a : conserver le dernier mot bas chargé dans un registre et
  ne recharger le mot haut que lorsque `a.x != previous_y` (branche/prédicat
  par voie), avec conservation bit à bit des `ulong pair` et des deux
  décalages. À prototyper d'abord dans `.bench/probe/` en Swift/Metal avec
  paires ABBA contre `probe_pairload` (même banc que MDF-1m), puis seulement
  intégrer si le gain médian est significatif et reproductible.
- Piste alternative : spécialisation par taux et regroupement de 4 états
  (M4d) étendu au split8 ; ne pas modifier l'ordre des huit sommes ni les
  arrondis. Tout candidat doit passer l'oracle Metal étendu (`6656×128`,
  `6656×256`, `33280×128`, 9 taux), les tests modèle et `verify_muse_qmm.sh`
  CBMC.
- Mesure : microbench `.bench/probe` puis `bench_trellis.py` glouton ×15
  (`text:144:64:0`) en paires AB/BA, avant/après ; consigner batterie/AC.

### Résultats — 2026-12-30

- **Rejeté (toutes variantes plus lentes au probe, aucune intégration).**
  L'analyse exhaustive Python (`.bench/agents/split8/proof_split_cache.py`,
  sortie `.out`) confirme l'équivalence des motifs `D`/`C`/`F` pour les 9 taux
  et les 32 voies et les comptages par type (`rate 5..8` : 8→5 LDG/voie ;
  `rate 10` : 8→6 ; `rate 12` : pas de gain de créneaux).
- Probes Swift/Metal ABBA `.bench/probe/pair` (A = `muse_qmm_split8` actuel
  avec MDF-1a, 7 formes réelles, 6 tours × 8 répétitions) :
  - cache branché naïf `probe_cache` : A/B médian 0,897 (min 0,855, max
    0,948) ;
  - fenêtre contiguë + sélections `probe_window` : 0,854 (min 0,823, max
    0,949) ;
  - spécialisation par taux `probe_chain` : 0,837 (min 0,814, max 0,848) ;
  - chaîne rate 8 seule `probe_chain8` : 0,951 ; sur `draft_q`/`draft_fc`
    (rate 8) 0,978/0,992, chemins de repli aussi ralentis par le code
    ajouté ;
  - formulation recommandée sans branche par voie `probe_rec` : 0,808 (min
    0,768, max 0,829), y compris le repli rate 12 (lm_head 0,793).
  Dans tous les cas B est 5 à 25 % plus lent ; la réduction du nombre de LDG
  est annulée par les sélections, la sérialisation des dépendances entre `k`
  et la pression de registres. Aucune mesure modèle ni validation bit-à-bit
  GPU de ces variantes n'a été lancée puisqu'elles sont plus lentes.
  Logs : `.bench/log/mdf2-2-{cache,window,chain,chain8,rec}-probe1.txt`.
  Conclusion : conserver le `muse_split` actuel (MDF-1a).
