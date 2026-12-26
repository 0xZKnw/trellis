# Rejouer les mesures de la campagne

## Moteur texte

Utiliser le Mac décrit dans [le plan](PLAN.md) sur secteur, sans compilation ou seconde charge GPU. La [procédure de compilation](../../../../README.md) fournit le binaire release. Les fichiers de mesure sont créés en mode exclusif. Laisser le verrou par défaut, commun aux outils de qualification. Ne jamais purger le cache disque ni injecter le profil utilisateur. Chaque bras de chaque paire est un processus distinct sous profil temporaire. Un même processus traite la série de cas dans l'ordre indiqué, avec `reuse_prompt_cache=false` et un identifiant de conversation distinct pour chaque requête.

Chaque processus possède ses propres répertoires de modèles et de brouillons. Par défaut, la projection MTP de Qwen4 est absente au lancement. Pour un départ avec cache, ajouter `--compact-head "$ENTRY"` à la commande Qwen4. Utiliser le chemin physique d’un seul répertoire dont le nom est la clé SHA-256 et qui contient `draft_head_q4.safetensors`, `draft_head_q4.json` et `projection.sha256`. Le pilote contrôle l’intégrité avant lancement et copie les fichiers pour chaque processus. Le champ `compact_head` atteste de l’entrée fournie. Un contrôle du moteur reste nécessaire pour confirmer qu’il l’a acceptée. Ne pas mélanger deux clés, deux projections ou un chargement à froid et un cache prérempli. Les mesures antérieures à N56 ne renseignent pas ce champ.

Fournir dans `ENGINE`, `LFM`, `DRAFT`, `QWEN` et `NANO` les chemins du moteur et des répertoires des modèles. Les noms complets de chaque checkpoint figurent dans [baseline.jsonl](data/reference/baseline.jsonl). Rejouer la première commande avec LFM3 5 puis 8 bpw et un nom de sortie neuf. Les valeurs de `--case` désignent le corpus, le nombre de mots de remplissage, le plafond de sortie et la température. Lire les vrais comptes dans `in`, `evaluated` et `out`.

```sh
python3 -B tools/inference/bench_trellis.py --model "$LFM" --draft "$DRAFT" \
  --variant base 0 "$ENGINE" --variant draft3 3 "$ENGINE" \
  --cold --context-length 8192 --pairs 2 --output lfm.jsonl \
  --case text:454:128:0 --case code:453:128:0 \
  --case count:0:128:0.6 --case text:4038:32:0
python3 -B tools/inference/bench_trellis.py --model "$QWEN" \
  --variant base 0 "$ENGINE" --variant mtp1 1 "$ENGINE" \
  --cold --context-length 8192 --pairs 1 --output qwen.jsonl \
  --case text:454:128:0 --case code:0:128:0 --case count:0:128:0.6
python3 -B tools/inference/bench_trellis.py --model "$NANO" \
  --variant base 0 "$ENGINE" --variant mtp1 1 "$ENGINE" \
  --cold --context-length 8192 --pairs 1 --output nano.jsonl \
  --case text:454:128:0 --case code:0:128:0
python3 -B tools/inference/bench_pairs.py lfm.jsonl base draft3 --strict
```

Le contrôle strict doit échouer sur le cas code de LFM3 5 bpw et le cas texte de Qwen4 de la référence. Utiliser `--model NOM_COMPLET` pour filtrer un registre mixte, `--phase cold` pour la première requête, `--warm-shapes` pour préchauffer chaque longueur (important pour Rust). Réserver le nom de variante `rust` au programme original `mlxl3`, avec `MLXL3_LFM3_BACKEND=rust`. L’absence de compteurs ou d'empreintes comparables interdit de conclure à un gain. Pour les comparaisons entre versions, conserver la même largeur pour les deux exécutables. L'alternance AB/BA s'applique aux paires successives. Les premières sondes de la référence servent au diagnostic. La confirmation d'une optimisation importante se fait sur au moins cinq paires.

Réglages communs de `qualify_stock.request` pour ces cas synthétiques, graine 42, top-k 40, top-p 1, min-p 0, pénalité de répétition 1, autres pénalités nulles, effort de raisonnement demandé `none`. Le moteur peut imposer son propre gabarit. La température 0,6 sert uniquement au comptage. Le préchauffage séparé est conservé dans le fichier, exclu des calculs.

- `load_ms` mesure la création du processus jusqu'à `ready`. `cold` désigne la première requête d'un nouveau processus. macOS peut conserver les pages du modèle et les bibliothèques Metal.
- `first_ms` mesure le premier delta de texte non vide vu par le client et `wall_ms` la réponse complète. `ttft_ms`, `prefill_tps` et `decode_tps` proviennent du moteur. `answer_sha` et `stream_sha` sont des SHA-256. `token_hash` est l'empreinte du moteur, vérifiée en plus du texte et du motif d'arrêt.
- `phys_mib` et `process_peak_mib` utilisent `proc_pid_rusage` v4 (empreinte physique instantanée puis maximum sur la vie du processus). `rss_peak_mib` est échantillonné pendant la requête. `read_mib` est le delta du compteur d'octets disque imputés par macOS, distinct du volume logique de poids lus. Le pic de swap et la pression sont ceux du système depuis le lancement. L'utilisation GPU avant lancement est la dernière valeur fournie par le pilote, qui peut encore refléter la charge précédente.
- Les p95 utilisent le rang supérieur. La variation est la médiane des variations individuelles appariées. L'outil l'omet si une paire diffère ou si le dénominateur est nul. Aucun filtrage d'une valeur lente. Un registre interrompu ou un changement d'alimentation invalide la série entière.

## Ordre de réduction EXL3

Les fichiers `ordered-0.jsonl` et `ordered-3.jsonl` viennent chacun de deux séries, une par quantification LFM3. Employer des copies neuves du paquet de référence, y placer le moteur à tester, signer ce moteur et le paquet avec `codesign --force --sign -`, contrôler avec `codesign --verify --deep --strict`. Les autres fichiers de la copie restent identiques. Les deux variables d'exécutables ci-dessous désignent chacune le chemin `Contents/MacOS/lfm3_blood` dans le paquet correspondant. Aucun processus du bureau ne tourne pendant ces essais.

```sh
for w in 3 0; do
  python3 -B tools/inference/bench_trellis.py --model "$LFM" --draft "$DRAFT" \
    --variant prior "$w" "$REFERENCE" --variant ordered "$w" "$CANDIDATE" \
    --context-length 8192 --pairs 3 --output "ordered-$w.jsonl" \
    --case text:454:128:0 --case code:453:128:0 --case count:0:128:0.6
  python3 -B tools/inference/bench_pairs.py "ordered-$w.jsonl" prior ordered
done
python3 -B tools/inference/check_acceleration.py --draft "$DRAFT" --engine "$CANDIDATE" "$LFM"
TB_LFM3_CHECKPOINT="$LFM" TB_LFM3_DRAFT="$DRAFT" BLOOD_NO_VERDICT_CACHE=1 \
  python3 -B tools/build/build_lfm3.py --test
sh tools/proofs/verify_dflash_projection.sh
```

La commande Blood effectue le contrôle matériel uniquement si les deux répertoires sont fournis, et échoue s'il en manque un seul. Réserver le GPU pendant le test. Le script de vérification des adresses utilise CBMC 6.11.0 dans le PATH ou la variable `CBMC`, indépendamment du GPU.

## Profils Metal sur M5

Pour la [cartographie N03](PROFILES.md), construire le diagnostic dans une copie temporaire du moteur à la révision du profil. Le script inclut une sonde au moment de la compilation. L’exécutable produit est réservé à ces mesures. Aucun changement de la bibliothèque de production ne sert à le sélectionner. Dans `ENGINE`, fournir la version sans instrumentation du même moteur.

```sh
probe=$(mktemp -d)
python3 -B tools/inference/bench_metal.py build "$probe/profile"
python3 -B tools/inference/bench_metal.py "$probe/profile" "$LFM" \
  --reference "$ENGINE" --case text:454:12:0 \
  --output "$probe/ar.jsonl" --raw "$probe/ar"
python3 -B tools/inference/bench_metal.py "$probe/profile" "$LFM" \
  --reference "$ENGINE" --case text:454:25:0 --width 3 --draft "$DRAFT" \
  --output "$probe/df.jsonl" --raw "$probe/df"
python3 -B tools/inference/bench_metal.py "$probe/profile" "$QWEN" \
  --reference "$ENGINE" --case text:64:14:0 --width 1 --detail-mtp \
  --output "$probe/mtp.jsonl" --raw "$probe/mtp"
```

Rejouer les deux premières charges aux deux précisions. Pour les autres profils en AR, reprendre la première invocation avec `text:64:8:0` pour Qwen4 et Cyber-Frost, `text:34:8:0` pour chaque Nano et `text:0:8:0` pour Muse. Contexte 2 048, seed 42, température nulle, préfixe désactivé et échauffement distinct de trois jetons. Chaque sonde démarre un processus neuf et vérifie l’empreinte des ID, le texte final et diffusé, l’arrêt, le nombre de jetons et l’absence de cache. Le diagnostic MTP active des synchronisations supplémentaires de décomposition du vérificateur.

La première passe chronomètre la préparation, l’attente et les commandes Metal. La seconde rétablit les liaisons et sépare les changements de pipeline en passes horodatées. Un nom peut ainsi couvrir plusieurs dispatchs consécutifs du même pipeline. Le GPU peut recouvrir des passes et le découpage ajoute un coût. Les timestamps servent à orienter une expérimentation. Utiliser uniquement des moteurs sans sonde pour la comparaison des performances. La séparation au premier texte peut inclure plusieurs jetons au début de la réponse. Les fichiers `--raw` locaux filtrent les lignes hors instrumentation.

## Fermeture des encodeurs

Les contrôles hôtes de la [CI](../../../../.github/workflows/ci.yml) n’ont besoin d’aucun GPU. Pour exercer les deux erreurs et toutes les reprises sur un vrai appareil, exécuter `TB_METAL_RECOVERY=1 BLOOD_NO_VERDICT_CACHE=1 python3 -B tools/build/build_lfm3.py --test` sans autre charge Metal. Le profil de coût compare les deux cas gloutons de N01 en trois paires, une fois avec les deux moteurs en AR, une autre avec les deux en DFlash2 de largeur 3.

## Indexeur Qwen4

`sh tools/proofs/verify_qwen_tail.sh` exécute le test scalaire sur le code d’indexation extrait du Metal. `sh tools/proofs/verify_qwen_tail.sh --cbmc` ajoute les contrôles symboliques des indices et de la couverture. La variable `CBMC` permet d’indiquer le vérificateur. Le test M5 sans poids s’exécute avec la commande `TB_METAL_RECOVERY=1` de la section précédente.

## Scores et reprise Qwen4

Choisir un seul modèle à la fois, sans autre client GPU. Dans `CYBER` indiquer le chemin Cyber-Frost. Utiliser le pont de production et le moteur de test compilés depuis la même révision. La variable `TB_QWEN4_SPARSE` ajoute une vérification qui atteint la sélection des blocs à partir de la position 2 051.

```sh
TB_QWEN4_CHECKPOINT="$QWEN" TB_QWEN4_SPARSE=1 BLOOD_NO_VERDICT_CACHE=1 \
  python3 -B tools/build/build_lfm3.py --test
TB_QWEN4_CHECKPOINT="$CYBER" TB_QWEN4_SHORT=1 BLOOD_NO_VERDICT_CACHE=1 \
  python3 -B tools/build/build_lfm3.py --test
python3 -B tools/inference/check_acceleration.py --engine "$ENGINE" "$QWEN" "$CYBER"
```

Pour isoler le test sur un espace de compilation préparé par `build_lfm3.stage_workspace`, employer `blood test lfm3 -k 'Qwen MTP full logits' --release --timeout 220 --show-output` avec les mêmes variables. C’est le mode utilisé pour la qualification des scores.

## Coût du vérificateur Qwen4

Les données N00 à N06 ont été relevées sur secteur. Pour N10, utiliser trois bras dans une même série, tous sur batterie avec économie d’énergie désactivée. L’option `--power-source` vaut `AC` par défaut. Ne pas agréger plusieurs sources d’alimentation. `OLD` et `NEW` sont les moteurs empaquetés de `41377d7` et `a788215`.

```sh
python3 -B tools/inference/bench_trellis.py --model "$QWEN" --context-length 2048 \
  --variant prev 1 "$OLD" --variant exact 1 "$NEW" --variant ar 0 "$NEW" \
  --power-source Battery --case count:0:64:0 --case code:0:64:0 \
  --pairs 3 --output "$OUT/qwen-order-cost.jsonl"
```

## Vecteurs LFM2.5

```sh
python3 -B tools/inference/bench_media.py embed --model "$EMB" --power-source Battery \
  --variant baseline "$OLD" --variant candidate "$NEW" --context-length 512 \
  --pairs 3 --repeat 1 --pad 20 --cancel --output "$OUT/embeddings.jsonl"
python3 -B tools/inference/bench_media.py embed --model "$EMB" --power-source Battery \
  --variant rust "$RUST" --variant blood "$NEW" --context-length 512 \
  --pairs 1 --repeat 1 --pad 20 --diagnose --output "$OUT/embeddings-rust.jsonl"
```

Le premier moteur sert de référence pour chaque entrée. Un écart hors tolérance entre les deux moteurs fait échouer la seconde commande, même en mode diagnostic. Les empreintes restent dans le rapport sans les vecteurs ni les textes.

## Serveur local à deux clients

```sh
python3 -B tools/inference/stress_api.py --server "$SERVER" --requests 100 \
  --output "$OUT/http-fixture.jsonl"
python3 -B tools/inference/stress_api.py --server "$SERVER" --metal "$LFM" \
  --engine "$NEW" --requests 60 --tokens 32 --power-source Battery \
  --output "$OUT/http-metal.jsonl"
```

Le serveur écoute sur la boucle locale avec un secret jetable et des répertoires isolés. Sans modèle le pont est un processus de test, seul mode dans lequel le banc lui envoie SIGTERM pour vérifier la reprise. Ajouter `--seconds 1800` pour une mesure d’endurance et `--draft "$DRAFT"` pour le brouillon LFM. Les codes provoqués hors séquence et les échecs inattendus sont comptés séparément.

## SVG et image

```sh
python3 -B tools/inference/bench_media_generation.py svg --model "$SVG" --power-source Battery \
  --variant baseline "$OLD" --variant candidate "$NEW" --pairs 4 --cancel \
  --artifacts "$OUT/svg-artifacts" --output "$OUT/svg-paired.jsonl"
python3 -B tools/inference/bench_media_generation.py image --model "$IMAGE" --aux "$AUX" \
  --variant baseline "$OLD" --variant candidate "$NEW" --seed 42 \
  --pairs 4 --cancel --power-source Battery --timeout 540 \
  --artifacts "$OUT/image-artifacts" --output "$OUT/image-paired.jsonl"
```

Conserver localement les répertoires d’images. Le banc ne publie que des nombres et des empreintes. L’option `--cancel` exerce une interruption et une nouvelle génération sur le premier passage de chaque variante.

## Attention LFM2.5 sur une largeur SIMD

Sur un M5, exécuter `TB_EMBED_METAL=1 BLOOD_NO_VERDICT_CACHE=1 python3 -B tools/build/build_lfm3.py --test`. Le test compare la sortie BF16 complète du chemin historique et de la nouvelle voie pour trois séquences contiguës, de 1, 31 et 295 lignes. Pour reproduire le gain, reprendre la première invocation de la section vecteurs avec cinq paires et `--variant prior "$OLD" --variant cand "$NEW"` au lieu des deux bras initiaux. Pour N16, OLD est le moteur empaqueté de `a788215`, NEW celui du changement de N16. Les fichiers de mesure contiennent les SHA des exécutables. Vérifier également l’identité des empreintes de vecteur par cas. `CBMC=cbmc sh tools/proofs/verify_embed_attention.sh` contrôle les indices du noyau à partir des expressions Metal.

## Anneau de Muse

`sh tools/proofs/verify_muse_ring.sh` exécute les contrôles d’adresses. L’option `--cbmc` ajoute la vérification symbolique. `TB_METAL_RECOVERY=1 BLOOD_NO_VERDICT_CACHE=1 python3 -B tools/build/build_lfm3.py --test` exécute entre autres le test des noyaux QK et attention sur GPU. Dans un espace préparé on peut cibler `blood test lfm3 -k 'Muse sliding' --release` avec le même environnement.

## Projections Mul1 de Muse

Sur M5, MUSE désigne le répertoire du modèle local Muse-Glimmer 1.5 30B 3 bpw. Pour la comparaison isolée, compiler les deux applications depuis `bab47d3`, en appliquant uniquement la différence de `patches/exl3/{kernels,exl3}.blood` de N43 au candidat. Les commandes `blood test` se lancent dans le workspace préparé par `tools/build/build_lfm3.py` avec les tests de N43 copiés dans les deux versions. Les empreintes dépendent des poids, du matériel et de la pile Metal. Comparer les deux fichiers sur la même machine.

```sh
sh tools/proofs/verify_mul1.sh
sh tools/proofs/verify_mul1.sh --cbmc
TB_MUL1_PARITY=1 BLOOD_NO_VERDICT_CACHE=1 \
  blood test lfm3 -k 'Mul1 coalesced' --release
TB_MUSE_PROJECTION_CHECKPOINT="$MUSE" BLOOD_NO_VERDICT_CACHE=1 \
  blood test lfm3 -k 'Muse fixed rows' --release --timeout 360 --show-output \
  > "$OUT/muse-rows.log" 2>&1
grep '^muse-v1' "$OUT/muse-rows.log" > "$OUT/muse-rows.txt"
```

Depuis la racine du dépôt, sur secteur, avec deux exécutables signés dans leurs applications respectives.

```sh
python3 -B tools/inference/bench_trellis.py --model "$MUSE" --context-length 2048 \
  --variant prior 0 "$BEFORE" --variant cand 0 "$AFTER" --pairs 5 \
  --case text:320:128:0 --power-source AC --output "$OUT/muse-paired.jsonl"
```

Pour les contrôles avec les mêmes binaires, remplacer le modèle et la charge par LFM3 v2 5 ou 8 bpw avec `text:454:128:0`, Qwen4 avec `text:64:32:0` ou Nano avec `text:0:24:0`. L’exploration utilise trois paires, la confirmation en inverse l’ordre initial sur cinq paires.

## Inventaire des sources

Depuis la racine du dépôt, renseigner `RUST_REPO` avec le chemin du dépôt Git de référence et `BLOOD_REV` avec le commit à mesurer. La lecture par objet Git évite de changer de branche et fonctionne avec un dépôt nu. Python 3.9 ou ultérieur suffit.

```sh
python3 -B -m unittest discover -s tools/metrics
python3 -B tools/metrics/count_sources.py --repo . --rev "$BLOOD_REV" --files > blood.json
python3 -B tools/metrics/count_sources.py --repo "$RUST_REPO" --rev bc0dff5bab2745eb86b1b15cdc264600f15041ba --files > rust.json
```

`categories.maintained` dénombre les lignes physiques, non vides et octets par langage. `maintained_sections` ventile le même total par composant. Les lignes internes des chaînes de shaders sont déduites du langage hôte et affectées à Metal. La classification lexicale sépare notamment les tests et preuves, les dépendances, les correctifs locaux, les données générées, le moteur Blood embarqué côté Rust et le client Windows. Les versions Rust incluent les sources natives des applications Rune et Studio. Les scripts, les modèles et les dépôts tiers voisins sont hors du total. Les commentaires et les blancs font partie du nombre de lignes physiques. Cette métrique ne mesure ni le travail d’un auteur ni les instructions effectivement exécutées.

## Vérification par quatre lignes de Qwen4

Construire le moteur de référence `ea365b2` et le candidat N60 dans deux bundles distincts, à l’identique sauf le moteur. Renseigner `PRIOR`, `CAND`, `QWEN`, `CYBER` et les deux dossiers de projections exactes produits en profils isolés par Rust. Pour rejouer le test matériel synthétique, fournir `TB_QWEN4_CHECKPOINT=1` au test filtré `blood test lfm3 -k 'Qwen MTP small projections' --release` dans le paquet temporaire. Réserver le GPU pendant ces contrôles.

```sh
sh tools/proofs/verify_qwen_bt4.sh --cbmc
python3 -B tools/inference/check_acceleration.py --engine "$CAND" "$QWEN" "$CYBER"
for name in q4 cyb; do
  if [ "$name" = q4 ]; then
    model="$QWEN"; head="$QWEN_ENTRY"; depth=1
  else
    model="$CYBER"; head="$CYBER_ENTRY"; depth=3
  fi
  python3 -B tools/inference/bench_trellis.py --model "$model" --compact-head "$head" \
    --variant prior "$depth" "$PRIOR" --variant cand "$depth" "$CAND" \
    --context-length 2048 --power-source AC --pairs 5 --output "qbt-$name.jsonl" \
    --case text:454:128:0 --case count:0:128:0
  python3 -B tools/inference/bench_pairs.py "qbt-$name.jsonl" prior cand --strict
done
```

## Matrice Muse en usage réel

Le chemin `$MUSE` désigne la cible 3 bpw et `$MUSE_DRAFT` son assistant distinct. Construire la référence Rust de la PR 330 en release à `ed21c13e31546cdfaa95108e7a849a26aa9dfe99` avec les fonctionnalités `mlx,chat`. Une version installée antérieure à cette PR ne suffit pas. Préparer les deux exécutables, choisir le même verrou que les autres essais, lancer une seule commande à la fois sur secteur.

```sh
PYTHONPATH=tools/inference python3 -B -m unittest test_bench_muse
PYTHONPATH=tools/inference crosshair check --analysis_kind=asserts --report_all tools/proofs/muse_bench_laws.py
python3 -B tools/inference/bench_muse.py \
  --rust "$RUST_MUSE" --rust-rev ed21c13e31546cdfaa95108e7a849a26aa9dfe99 \
  --blood "$ENGINE" --blood-rev "$(git rev-parse HEAD)" --model "$MUSE" \
  --draft "$MUSE_DRAFT" --lock "$GPU_LOCK" --power-source AC --tokens 256 --warmup \
  --arms all --pairs 1 --case hello-xhigh --case hello-low --case code \
  --case fr --case weather --case cancel --output "$OUT/muse-pilot.jsonl"
```

Utiliser le SHA des sources de l’exécutable s’il diffère du commit courant. Refaire la comparaison des assistants avec `--arms dflash --pairs 5` et un autre fichier. Tester `--case doc127` à part, d’abord avec `--arms rust-ar` puis avec `--arms blood`. La référence de la PR en DFlash2 s’interrompt à la vérification de ce document. Un fichier sans ligne finale `finished` est une tentative incomplète. Le statut de chaque réponse, la présence du texte attendu, le flux et les empreintes des jetons doivent être contrôlés avant la vitesse. Le cas xhigh à 64 tokens peut ne produire que de la réflexion. Conserver cette absence de réponse visible dans le bilan.

## Endurance HTTP avec le moteur Metal

Utiliser un dossier de mesures neuf sur secteur. Définir `SERVER` et `ENGINE` sur les exécutables signés du même paquet et `LFM` sur le modèle v2 à 5 bpw. Le banc tient lui-même le verrou. La durée est un minimum, car la boucle termine chaque cycle de douze requêtes et attend la disponibilité du serveur avant de le fermer.

```sh
python3 -B tools/inference/stress_api.py \
  --server "$SERVER" --metal "$LFM" --engine "$ENGINE" \
  --cache-check --requests 144 --tokens 32 --seconds 1800 --power-source AC \
  --output "$OUT/http-soak-30min.jsonl"
```

Le client alterne flux et réponse complète pour deux connexions et les trois routes. Comparer les signatures, les comptes de jetons et la cause d’arrêt. Le contrôle distinct de réutilisation exige une reprise pour le même propriétaire, puis zéro jeton repris lors d’un changement. Observer les échantillons sous charge, les ressources après chauffe, le nombre de processus survivants et le code de sortie. Les temps de cette épreuve de stabilité ne servent pas à classer les moteurs.

## Bureau, réflexion et lecture d’un projet jetable

Depuis la racine, après compilation du paquet et récupération des dépendances de `desktop`, définir `MODEL` comme chemin absolu du modèle. Pour LFM3 ou Muse avec assistant, définir aussi `ASSISTANT` sur le brouillon compatible. Sinon, le laisser vide. Utiliser une nouvelle invocation par modèle et vérifier au préalable la disponibilité de la machine. Le [test du bureau](../../../../desktop/app/engine/agent_live_tests.blood) s’exécute dans un profil de test. L’environnement ci-dessous isole en plus les fichiers auxiliaires du compilateur.

```sh
export TB_REASONING_ENGINE="$PWD/desktop/dist/Trellis Blood.app/Contents/MacOS/lfm3_blood"
export TB_REASONING_MODEL="${MODEL:?absolute checkpoint path required}"
export TB_REASONING_DRAFT="${ASSISTANT:-}"
export BLOOD="$(command -v blood)"
"$BLOOD" --version
PYTHONPATH=tools/build python3 -B - <<'PY'
import os, subprocess, tempfile
from pathlib import Path
from gpu_lock import default_lock_path
from verify_packages import gpu_lock
with tempfile.TemporaryDirectory() as home, gpu_lock(default_lock_path()):
    cache = os.environ.get("BLOOD_CACHE_DIR", str(Path.home() / ".cache/blood"))
    env = {k: os.environ[k] for k in ("PATH", "TB_REASONING_MODEL", "TB_REASONING_ENGINE", "TB_REASONING_DRAFT")}
    env.update(HOME=home, CFFIXED_USER_HOME=home, USER="probe", TMPDIR=home+"/",
               LANG="en_US.UTF-8", XDG_CACHE_HOME=home+"/.cache", BLOOD_CACHE_DIR=cache,
               BLOOD_DB=home+"/db", BLOOD_NO_VERDICT_CACHE="1",
               TB_QWEN_RAM_BUDGET_MIB="10240")
    subprocess.run([os.environ["BLOOD"], "test", "app/engine/agent_live_tests.blood",
                    "-k", "Desktop live:", "--release", "--timeout", "780",
                    "--show-output"], env=env, cwd="desktop", timeout=850, check=True)
PY
```

Utiliser le compilateur 0.0.23. La campagne ajoute un garde local de pression mémoire et de variation du swap autour de ce processus. Celui-ci n’est pas requis pour les tests CPU et n’est pas inclus dans la commande ci-dessus. Ne pas lancer un essai d’inférence en parallèle de l’application active sur le même GPU. Le test vérifie les canaux, le contenu attendu, le transcript de l’outil et le fichier final. Il ne valide pas les performances.

Les scènes de démonstration utilisent le moteur de rendu de l’application et des messages de test, sans historique réel. Pour reproduire la [bulle compacte](../../../desktop/workbench/thinking.png) ou la [version développée](../../../desktop/workbench/thinking-open.png), utiliser le GPU libre, en série.

```sh
for scene in workbench-new workbench-thinking workbench-thinking-open workbench-answer
do
  "desktop/dist/Trellis Blood.app/Contents/MacOS/trellis" \
    --scene "$scene" --frames 3 --wide --headless-render "$PWD/$scene.png"
done
```
