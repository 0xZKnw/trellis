# Qwen3.6 — 2026-11-15

[Journal du mois](../2026-11.md) · [Recherches](../README.md)

### Q36-GPU-ATTRIBUTION-P8-20261115 — VALIDÉ (diagnostic, oracle exact) : levier 3, attribution du temps GPU decode par bloc

- But : chiffrer où vont les ≈17,1 ms GPU par token AR, dont ≈7 ms hors lecture de poids (RESEARCH-…-AR-BUBBLE-SOURCE). Raison nouvelle : la répartition par famille n'a jamais été mesurée sur le binaire actuel.
- Outil : un test ignoré, test-only, `qwen35::tests::q36_decode_block_timeline` (aucun code de production modifié). Il rejoue un pas AR à partir des fonctions réelles en le découpant en blocs, avec une évaluation synchrone et des horodatages hôte `CLOCK_UPTIME_RAW` après chaque bloc :
  - `embed` ;
  - GDN : `gdn_in` (norme + projections qkv/z/b/a), `gdn_recurrence` (`prepare_qkv` fusionné + `step_with_gates`), `gdn_out` (norme + swiglu + out_proj) ;
  - attention : `attn_mixer` (norme + `Attention::forward` complet) ;
  - MoE : `moe_router` (post-norme + gate + softmax + top-k), `moe_experts` (8 experts routés), `moe_shared` (expert partagé + gate + résidus) ;
  - `head` (norme finale + tête K6).

  Les CB enregistrés par la dylib P4 (`build/cbtime/libcb_timing.dylib`, `22c83ffa…`) sont attribués au bloc dont l'intervalle hôte contient leur commit. Le temps d'un bloc est l'union GPU de ses CB.
- Oracle avant tout chiffre : à chaque pas, les logits (248 320) et les 80 états du chemin découpé doivent être identiques bit à bit au `model.forward` réel (snapshot/restore, replay GDN actif côté référence). Sinon, aucun chiffre n'est retenu.
- Protocole : prompt de 23 tokens, 2 pas de chauffe exclus, puis 16 pas mesurés. Deux processus (relance indépendante), un seul modèle GPU, aucun build ni prouveur en parallèle.
- Résultats attendus : ms/token par bloc, puis l'écart au plancher de bande passante par famille, à partir des octets de poids par token déjà relevés (gdn_in 368,4 MiB, head 364,2, experts routés ≈295,7, gdn_out 120,4, QKV 90,3, partagé 60,6, o_proj 40,1, routeur 40,0 ; 153 GB/s). Comparer la somme à l'union GPU réelle par token (P4/P5) et expliquer l'écart.
- Limites connues d'avance :
  - l'évaluation synchrone supprime le recouvrement entre blocs et ajoute des frontières de CB ; c'est une attribution, pas un temps de production ;
  - le replay GDN n'est pas utilisé dans le chemin découpé (mêmes kernels, coût CPU différent, non mesuré ici).
- Données : `docs/measurements/q36-gpu-attribution-p8-20261115/`. État : **en cours**, avant code.
- État au 15 novembre : **bloqué/interrompu avant mesure**. Le test `q36_decode_block_timeline` est écrit et compile (clippy mlx,chat et CPU OK ; binaire `build/p8/physical`, `1d3816b4…`), avec le script `analyze_timeline.py`. Rien n'a été exécuté sur GPU : oracle bit à bit et attribution **non mesurés**.
- Reprise (15 novembre, demande de l'utilisateur) : exécution prévue après P6, deux processus indépendants (`run1`, `run2`) de `build/p8/physical` avec la dylib CB, puis `analyze_timeline.py`.
- P8 premier lancement (archivé dans `first-launch-no-dylib/`) :
  - **oracle exact sur les deux processus** : `timeline exact: 18 steps, 3996 rows` ; logits, états et offset identiques au `model.forward` à chaque pas, test ok ;
  - **aucun CB enregistré** : pas de `cb.bin`, pas de ligne `cb_timing: hooked`. Cause : `/usr/bin/timeout`, protégé par SIP, retire `DYLD_INSERT_LIBRARIES` ;
  - l'analyse a échoué (`FileNotFoundError`), `p8_status=1`. Aucun chiffre d'attribution.
- Correctif : `p8.sh` lance le test sans `/usr/bin/timeout`, avec une borne de 900 s gérée en zsh. Il exige aussi la ligne `cb_timing: hooked` et un `cb.bin` non vide. Relance prévue après `p7-cb.sh`. Même binaire, même protocole.
- **P8 résultats** (`p8.log` `p8_status=0`, `analysis.json`, `analysis.log`, `run1/` et `run2/` ; batterie, `power.txt`) :
  - Contrôles : dylib chargée dans les deux processus (`cb_timing: hooked AGXG17GFamilyCommandBuffer`, 13 196 / 13 201 commits, 0 écriture courte) ; oracle exact `timeline exact: 18 steps, 3996 rows`, test ok. 6 372 CB attribués aux blocs (≈354 par pas) ; le reste correspond au `forward` de référence, au prefill et aux transitions, hors blocs.
  - Temps GPU par token, moyenne sur 16 pas (run1 / run2) ; le plancher est le nombre d'octets de poids/état ÷ 153 GB/s :

  | Bloc | ms/token | Plancher ms | Excès ms | GB/s effectifs | CB/token |
  |---|---|---|---|---|---|
  | `moe_experts` (8 routés) | 3,811 / 3,826 | 2,027 | 1,78 / 1,80 | 81 | 80 |
  | `gdn_in` (norme + qkv/z/b/a) | 3,822 / 3,871 | 2,525 | 1,30 / 1,35 | 100–101 | 120 |
  | `moe_shared` (+ gate + résidus) | 1,630 / 1,645 | 0,415 | 1,22 / 1,23 | 39 | 40 |
  | `gdn_out` (norme + swiglu + out) | 1,649 / 1,647 | 0,825 | 0,82 | 77 | 30 |
  | `attn_mixer` (10 couches) | 1,545 / 1,572 | 0,894 | 0,65 / 0,68 | 87–89 | 10 |
  | `moe_router` | 0,777 / 0,761 | 0,274 | 0,50 / 0,49 | 54–55 | 40 |
  | `head` | 2,975 / 2,968 | 2,496 | 0,48 / 0,47 | 128–129 | 2 |
  | `gdn_recurrence` | 0,792 / 0,833 | 0,822 | ≈0 | 151–159 | 30 |
  | `embed` | 0,002 | 0 | — | — | 2 |
  | **Total** | **17,00 / 17,13** | **10,28** | **≈6,7** | | |

  - Lecture :
    - Le découpage synchrone coûte environ 1 ms : 17,0 ms ici contre ≈16,0 ms d'union GPU en production (P7, k=4, seconde moitié). Sur ≈6,7 ms d'excès au-dessus du plancher, au moins ≈5,7 ms sont donc réels.
    - La récurrence GDN est au plancher de bande passante : rien à gagner hors réduction de précision de l'état (hors périmètre).
    - Les gisements se classent ainsi : experts routés (≈1,8 ms, 81 GB/s), in-proj GDN (≈1,3 ms), expert partagé (≈1,2 ms à 39 GB/s, coût fixe ≈30 µs par couche pour ≈1,5 MiB), out-proj GDN (≈0,8 ms), attention (≈0,65 ms), routeur (≈0,5 ms), tête (≈0,5 ms).
    - Les blocs à faible volume (partagé, routeur) sont dominés par un coût fixe par couche, et le découpage gonfle surtout ceux-là. Leur excès est donc un majorant.
  - Pistes déjà documentées qui touchent ces blocs, à relire avant tout nouvel essai : fusion d'épilogue T1 (Q36-T1-…-P2, non concluant), fusion shared/route Turbo/TensorFold (ligne ≈328), chaîne T1 `rms → H128 → QMV → reduce → copy → H128` (ligne ≈10016). Aucun nouvel essai lancé ici.
  - Limites : attribution en évaluation synchrone, pas un temps de production ; replay GDN non utilisé dans le chemin découpé ; planchers estimés (la récurrence dépasse légèrement 153 GB/s, l'estimation de bande passante est donc approximative) ; batterie ; un seul prompt de 23 tokens et contexte court.
  - **État P8 : validé comme diagnostic** (oracle exact, deux processus concordants à ±1 %). Test ignoré, test-only, non commité.
