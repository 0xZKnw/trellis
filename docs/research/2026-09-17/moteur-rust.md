# Moteur Rust — 2026-09-17

[Journal du mois](../2026-09.md) · [Recherches](../README.md)

### OPT-2026-09-17-RUST-PERF-27 — Ling : profil MoE après routeur parallèle — en cours

- Hypothèse de diagnostic : PERF-26 a retiré ~4,9 ms/token du routage sur le
  test de 84/128 tokens, mais le decode reste ~13,3 ms/token. Réexécuter le
  profil MoE de la couche 8 pour vérifier que le routage n'est plus le seul
  coût dominant avant tout nouveau changement. Même test GPU ignoré que
  PERF-24, cinq répétitions, temps après la première compilation ; barrières
  `eval()` artificielles, donc **microprofil non comparable au débit chat**.
- Baseline : PERF-24 route **0,553–0,560 ms**, experts **0,274–0,279 ms**,
  MLP partagé **0,194–0,205 ms** (avant PERF-26). Candidat : PERF-26,
  binaire `cargo test --release --locked --features mlx` avec le même
  checkpoint 4 bpw/M5. Aucune modification du code et pas de publication.
- Statut : **en cours**, mesure/log brut à conserver dans
  `build/ling-perf-27-moe-profile.log`.
- Profil effectué : routes des répétitions chaudes 0,365 / 0,365 / 0,659 /
  0,414 ms ; un pic scheduler/JIT à 0,659. Expert EXL3 ~0,285–0,335 ms
  hors pic, MLP partagé ~0,203–0,218 ms hors pic. La baisse de route contre
  ~0,55 ms de PERF-24 concorde avec le gain end-to-end PERF-26, sans en être
  une mesure équivalente. Le routeur reste coûteux et le scan top-k mono-thread
  pourrait encore être réduit ; les projections experts/partagées sont aussi
  une limite. Preuve brute `build/ling-perf-27-moe-profile.log`.
- **Diagnostic terminé**, aucune modification moteur, aucun push/app installée.

### OPT-2026-09-17-RUST-PERF-28 — Ling : top-k MoE par réductions SIMD — en cours

- Hypothèse : PERF-26 parallélise l'initialisation des 128 candidats mais
  laisse au thread 0 huit scans de 128 experts. Une réduction `simd_max` par
  groupe de 32 avec bris d'égalité par plus petit index, puis un scan de
  quatre groupes, doit préserver exactement l'ordre de sélection tout en
  réduisant le travail sériel. Garder sigmoid, matmul, normalisation et
  tous les buffers persistants inchangés. Applicable au seul routeur 128
  experts Ling ; fallback générique inchangé.
- Baseline : PERF-26, binaire actuel à archiver, 84/128 trois tours A/B/A,
  **75,128 tok/s decode**, prefill **586,09 tok/s**, TTFT **143,56 ms** ;
  hash forcé des logits+états `9715bf...10b74a8c`, neuf hashes greedy
  identiques. Vérifier test GPU routeur multi-lignes, hash forcé puis A/B/A.
  Si sortie non identique ou gain non reproductible, revenir à PERF-26.
  Conditions M5/MLX 0.32.2, alimentation/thermique non contrôlées ; preuves
  prévues `build/ling-perf-28-*`.
- Statut : **en cours**, code local, aucun push ni installation GUI.
- Test GPU routeur multi-lignes sur M5 **réussi** avec réduction SIMD ; sortie
  exacte face aux quatre appels mono-ligne du même candidat. Il faut encore
  comparer modèle entier à PERF-26 et mesurer A/B/A avant d'accepter.
- Modèle entier `forward --tokens 1,2 --states` SHA256 **identique** à
  PERF-26 (`9715bf...10b74a8c`). Premier bridge candidat 84/128, trois
  tours : **77,205 tok/s decode**, **591,51 tok/s prefill**, TTFT
  **142,57 ms**, même hash greedy. Face au PERF-26 historique 75,128 tok/s,
  le +2,8 % decode n'est **pas encore attribuable** sans A/B/A. Le fichier
  `build/ling-perf-26-bin` copié avant le test est invalide pour le bridge
  (sans feature `chat`, écrasé par `cargo test`) ; reconstruire explicitement
  ce binaire de contrôle, ne pas prétendre l'avoir mesuré.
- A/B/A après reconstruction correcte du binaire PERF-26, trois tours chauds
  chacun : A **76,629 tok/s decode**, **591,40 tok/s prefill**, TTFT
  **143,11 ms** ; candidat SIMD B **77,002 tok/s decode**, **590,33 tok/s
  prefill**, TTFT **142,56 ms** ; A2 **77,556 tok/s decode**, **586,82 tok/s
  prefill**, TTFT **143,36 ms**. Tous les hashes greedy identiques. Le
  candidat est entre A et A2 : **aucun gain reproductible**, le +2,8 %
  précédent venait des conditions. Preuves
  `build/ling-perf-28-control-{a,b,a2}.json`.
- Décision : **rejeté**. Revenir à la sélection PERF-26 plus simple, laisser
  le journal/preuves négatifs ; ne pas installer/publier PERF-28. RAM processus
  non mesurée ; mémoire `peak_memory_gb` du bridge n'est que poids résidents.

### OPT-2026-09-17-RUST-PERF-29 — Ling : normalisation des scores dans le routeur — en cours

- Hypothèse : après sélection des huit experts, `scores.sum` puis `div` et
  `scalar_mul` passent par MLX et créent des opérations GPU additionnelles
  à chaque couche MoE. Normaliser les scores FP32 dans le thread 0 du kernel
  de sélection pourrait économiser ces dispatchs, sans changer les experts,
  poids ou sampling. Risque connu : ordre de réduction FP32 différent de MLX
  donc perte de parité ; **rejet immédiat si hash forcé diverge**, même si la
  réponse greedy semble identique.
- Baseline : PERF-26, binaire `build/ling-perf-26-bin` reconstruit avec chat,
  **76,63–77,56 tok/s** decode dans A/B/A récent, hash forcé
  `9715bf...10b74a8c`. Vérifier d'abord test GPU routeur et modèle entier
  `forward --tokens 1,2 --states`; benchmark A/B/A seulement si exacte.
  M5/MLX 0.32.2 ; conditions thermiques non contrôlées. Preuves prévues
  `build/ling-perf-29-*`.
- Statut : **en cours**, code local, aucun push/app installée.
- Test GPU routeur multi-lignes réussi ; `forward --tokens 1,2 --states`
  SHA256 **exactement identique** à PERF-26 (`9715bf...10b74a8c`). L'ordre
  de réduction de huit scores dans ce cas retrouve donc la même sortie
  complète ; cela ne démontre pas tous les contextes/routes. Passer au
  benchmark A/B/A 84/128 avant décision. Preuves
  `build/ling-perf-29-router-test.log`, `build/ling-perf-29-forced.jsonl`.
- A/B/A, trois tours chauds chacun, même hash greedy : A **78,308 tok/s
  decode**, **596,93 tok/s prefill**, TTFT **140,97 ms** ; candidat B
  **78,280 tok/s decode**, **582,52 tok/s prefill**, TTFT **144,44 ms** ; A2
  **76,291 tok/s decode**, **594,26 tok/s prefill**, TTFT **141,66 ms**.
  Aucun gain decode reproductible, préfill ~2 % plus bas dans ce test.
  Preuves `build/ling-perf-29-{control-a,candidate,control-a2}.json`.
- Décision : **rejeté** malgré parité exacte sur deux tokens. Les opérations
  MLX séparées peuvent être masquées/fusionnées par le graphe ; la
  normalisation dans le kernel n'accélère pas le bridge. Revenir à PERF-26,
  ne pas publier/installer PERF-29.

### OPT-2026-09-17-RUST-PERF-30 — Ling : gate qualité du prefill de chat — en cours

- Hypothèse : les tests PERF-23 montrent un gain batch important mais une
  divergence greedy sur une demande de code. Le chat de production doit donc
  utiliser le chemin sériel de référence tant que cette fidélité n'est pas
  qualifiée, en conservant `forward --batch` explicite pour le diagnostic.
  Le routeur PERF-26, indépendant, reste actif et strictement paritaire.
- Changement minimal : `NativeChatModel::forward_many` dispatch Ling vers
  `forward_many_serial`; `Forward --batch` appelle directement
  `Ling::forward_tokens`. Aucun autre modèle, format, sampler ou poids
  modifié. Baseline qualité : binaire PERF-19 sériel et hash forcé
  `9715bf...10b74a8c`. Mesurer le chat normal 84/128 avec trois répétitions
  et comparer hash/température connue ; puis smoke test explicite `--batch`
  pour s'assurer que le prototype reste accessible. Preuves
  `build/ling-perf-30-*`. Préfill 500 tok/s **non revendiqué** pour le chat
  sûr ; TTFT/RAM mesurés séparément.
- Statut : **en cours**, code local, pas d'app installée ni publication.
- Revalidation physique M5 du 19 septembre : arrays MLX, codec Metal,
  Gated DeltaNet mono-token et batched, et routeur groupé mono/batch passent.
  Le test diagnostic Ling 25 tokens confirme en revanche la divergence connue
  du préfill batched (logits max abs **0,314**, état max abs **0,486**) ; ce
  chemin reste donc réservé à `forward --batch` et n'est pas utilisé par le
  chat/GUI. Le chemin de production sériel, comparé sur huit tokens à MLX-LM,
  conserve le même top-1 à chaque étape, avec max abs **0,3114** et KL max
  **0,002234**. Le vérificateur a été corrigé pour appliquer à Ling la borne
  numérique déjà utilisée pour les modèles non bit-exacts, au lieu d'exiger
  à tort une égalité FP16 bit-à-bit. Aucun débit n'a été remesuré dans cette
  revalidation.
- **Validé et intégré pour publication sur `main`** : gate sériel actif dans
  le chat/GUI, prototype batch explicitement hors chemin normal. L'app locale
  et une release ne sont pas modifiées par ce push.
