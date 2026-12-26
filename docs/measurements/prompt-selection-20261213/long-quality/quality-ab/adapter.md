# Import de l’adaptateur Qwen4 HFP5 sur Mac

**Le fichier converti contient les paramètres supplémentaires d’un adaptateur.** Le checkpoint EXL3, le tokenizer et l’application restent intacts. Le moteur installé ne sait pas charger cet adaptateur comme un modèle autonome. La conversion peut être reproduite sans télécharger un autre Qwen4.

## Ce qui a été vérifié

Le [papier PHOTON de Fujitsu](https://arxiv.org/html/2512.20687v2) décrit des représentations entraînées, une hiérarchie encodeur-décodeur et un objectif de reconstruction. Le mécanisme de génération récursive intervient après le préremplissage. [Fujitsu a annoncé le 4 décembre](https://global.fujitsu/en-global/pr/news/2026/12/04-02) une conversion sur Laguna S 2.1 et Inkling 2 Small et des gains de débit en parallèle. Aucune procédure publique pour ces poids EXL3 n’a été identifiée dans ces sources.

La [reconstruction Shino](https://github.com/kiyo2010/Fujitsu-Kozuchi-PHOTON-Rebuilt-Ver/) cible GGUF. Le [projet tiers Nefon](https://github.com/catonooka/nefon/blob/main/nefon/README.md) fournit en revanche un [adaptateur préentraîné pour Qwen4 Heretic EXL3 4 bpw](https://huggingface.co/catonooka/Qwen4-35B-A3B-Heretic-EXL3-4bpw-HyperFold). C'est cette adaptation indépendante qui est évaluée ici. Son environnement d’origine est CUDA. Références de format et de calcul, [en-tête](https://github.com/catonooka/nefon/blob/main/nefon/include/photon_adapter.cuh) et [chargement et regroupement](https://github.com/catonooka/nefon/blob/main/nefon/csrc/photon/post_l2_chunker.cu). Blobs lus `4d0bf3a855555abfacb04cfcc3b101c261ba449d` et `c8ac06674c5de31168bfc0e3c7d3cc936ec04afa`.

## Conversion locale

Depuis le dépôt, dans l’environnement Python du projet, définir `MODEL` vers le dossier du Qwen4 EXL3 local. L’importeur prend uniquement en charge le fichier identifié par son empreinte et refuse d’écraser une sortie existante. Il vérifie la géométrie disponible dans la configuration du modèle et la présence des clés EXL3 dans l’index. Il ne valide ni le contenu de tous les shards ni la compatibilité des distributions d’activations.

```sh
REPO=catonooka/Qwen4-35B-A3B-Heretic-EXL3-4bpw-HyperFold
HFP=$(hf download "$REPO" photon_qwen4_adapter_v3.hfp --revision a5a555ec71afb17b0f0f57f43500e401bb113672 | tail -1 | sed 's/^path=//')
OUT=$(mktemp -d)
python -m benchmarks.import_photon_hfp "$MODEL" "$HFP" "$OUT/nefon-v3.safetensors"
```

[Importeur](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/benchmarks/import_photon_hfp.py). Fichier source HFP5 v2, 117 909 628 octets. L’importeur relit les 207 tenseurs du SafeTensors, vérifie leurs formes et types, puis recompose l’empreinte du fichier source à partir des 44 octets d’en-tête et des tenseurs dans l’ordre du format. Le SHA-256 obtenu est identique à celui [publié](https://huggingface.co/catonooka/Qwen4-35B-A3B-Heretic-EXL3-4bpw-HyperFold). [Empreintes locales](hfp.sha256) et [inspection des paramètres](hfp.txt). Les matrices de pondération et de raffinement du regroupement sont nulles dans cette version. Les réseaux de correction des couches d’attention contiennent des poids non nuls.

## Contrôle numérique sur M5

Le modèle local Mia-AiLab 35B A3B EXL3 v2 12GB diffère du modèle de distillation. Le chemin du dépôt est `Qwen4Moe`. Les couches d’indices 0, 1, 2 s’exécutent à pleine résolution, avec injection des n-grammes. La CLI installée renvoie une liste d’états vide pour ce type de modèle. Ce cas a été détecté et exclu. Des tests Rust ajoutés uniquement à une copie de travail ont capturé le résultat des trois premières couches sur huit identifiants imposés. Aucun changement de code Rust dans le moteur livré.

- [Capture](capture.txt) d’un bloc réel, forme 8 × 4 × 2 048, et [calcul MLX](pool.py.txt). Les 207 tenseurs ont été chargés. Chaque position combine quatre flux pour le chemin de correction. La branche comprimée groupe huit positions en une, en conservant les quatre flux et en ajustant leur énergie. Par rapport à un oracle NumPy FP64, [erreur maximale](pool.txt) de 1,10 × 10⁻⁴ sur la sortie secondaire FP16 et 8,42 × 10⁻⁸ sur la sortie regroupée FP32. Limites absolue et relative 10⁻³ et 10⁻⁵ respectivement.
- [Projection K et V de la première attention](qsa-build.txt) avec les vraies matrices EXL3 sur les huit positions puis la position regroupée. [Correcteur en MLX](qsa.py.txt) avec convolution causale, variation locale, normalisation et MLP. Dans le premier bloc, le prédécesseur pour l’interpolation est le bloc lui-même. L’erreur relative L2 du calcul de correction face à la référence FP64 vaut 0,000378, sous la limite 0,005. Ceci vérifie le calcul et ne mesure pas sa capacité à restaurer les signaux perdus.

| Écart relatif L2 face aux huit positions originales | Bloc répété | Bloc et correction |
|---|---:|---:|
| Clés brutes | 0,728 | 1,535 |
| Clés après normalisation RMS par tête sans gain appris | 0,764 | 0,523 |
| Valeurs | 0,731 | 0,625 |

[Mesures brutes](qsa.txt) et [contrôle de direction](qsa-unit.txt). Les erreurs restent importantes. L’effet sur les clés dépend de la normalisation. Il manque la validation des clés finales après gain et RoPE, des index, des transitions récurrentes GDN, du cache, des logits et de la génération. Ni accélération ni fidélité de bout en bout n’ont été démontrées pour cet adaptateur.

## Reproduire les sondes

Les tests s'exécutent séparément avec un GPU Apple. Partir de la racine du dépôt, avec `MODEL`, `OUT` et le fichier converti du bloc précédent. Les données intermédiaires sont temporaires. Kani 0.68 a contrôlé les seuls prédicats de taille des sondes sur des entiers non signés, [capture](kani.txt) et [projections](kani-qsa.txt). Aucun résultat Kani ne porte sur Metal.

```sh
A="$PWD/docs/measurements/prompt-selection-20261213/long-quality/quality-ab"
export MLXL3_MLX_ROOT="$PWD/.venv/lib/python3.12/site-packages/mlx"
export MLXL3_QWEN4_TEST_MODEL="$MODEL"
export AB_OUTPUT="$OUT/post-l2.f32" AB_COARSE="$OUT/coarse.f32" AB_KV="$OUT/kv.f32"
cp -R native Cargo.toml Cargo.lock build.rs "$OUT/"
for f in docs/measurements/flash-ar10-20261105/plan-final.json docs/measurements/flash-next-ssd-impl/opt-43-mtp-route-head/drafts-speed/residual-norm-counterexample.json tests/fixtures/qwen4-chat-template.jinja; do
    mkdir -p "$OUT/$(dirname "$f")"
    cp "$f" "$OUT/$f"
done
for stem in hfp_capture hfp_qsa; do
    cp "$A/$stem.rs.txt" "$OUT/native/src/qwen4_moe/$stem.rs"
    echo "include!(\"$stem.rs\");" >> "$OUT/native/src/qwen4_moe/tests.rs"
done
cp "$A/pool.py.txt" "$OUT/pool.py"
cp "$A/qsa.py.txt" "$OUT/qsa.py"
(cd "$OUT" && cargo test --locked --lib --features mlx,chat capture_hfp_block -- --ignored --test-threads=1)
python "$OUT/pool.py" "$AB_OUTPUT" "$OUT/nefon-v3.safetensors"
python "$OUT/qsa.py" "$OUT"
(cd "$OUT" && cargo test --locked --lib --features mlx,chat compare_hfp_qsa -- --ignored --test-threads=1)
python "$OUT/qsa.py" "$OUT"
```

Les 8 identifiants de test sont `760, 6105, 45366, 11140, 279, 30687, 23839, 494`. La comparaison des clés normalisées divise chaque tête de 256 valeurs par la racine de sa moyenne quadratique augmentée de 10⁻⁶ avant de mesurer l'erreur relative. Elle n'inclut ni la pondération apprise ni la rotation. Les deux tests GPU de ces sondes sont les seuls de la copie qui ont été exécutés. La première compilation de la copie a échoué faute des trois fixtures, incluses dans les commandes ci-dessus. L'importeur, les scripts archivés et les empreintes sont fournis, les poids restent disponibles dans le cache local et dans le dossier de travail uniquement.

## Vérification sur 16 nouveaux blocs

Deux coefficients, un par projection, ont été ajustés par moindres carrés bornés sur les huit positions du premier bloc, puis [gelés](gain.json) avant l'essai sur les [128 tokens suivants d'un nouveau texte](sample.txt). L'essai traite la convolution et l’interpolation causale entre blocs. [Script](transfer.py.txt), [mesures](transfer.txt), [capture](hfp_capture4.rs.txt), [projections](hfp_qsa4.rs.txt).

| Erreur L2 relative | Interpolation | Adaptateur tiers | Résidu recalibré |
|---|---:|---:|---:|
| K brut | 0,716 | 1,233 | 0,652 |
| K après RMS par tête sans pondération | 0,727 | 0,556 | 0,619 |
| V brut | 0,770 | 0,612 | 0,580 |

La calibration réduit les erreurs brutes mais dégrade la direction des clés et valeurs par rapport à l'adaptateur sans modification. Ce test ne permet pas de choisir une variante pour la génération.

Pour reproduire après le premier bloc, copier `transfer.py.txt` sous `$OUT/transfer.py`. Exécuter `python "$OUT/transfer.py" "$OUT" calibrate`, puis créer le dossier `$OUT/new`. Remplacer les deux fichiers Rust de test dans la copie par les versions suffixées 4, aux mêmes chemins. Pointer les trois variables de sortie AB vers les mêmes noms sous `$OUT/new`. Relancer les étapes Cargo avec les filtres `capture_hfp_long_block` et `compare_hfp_long_qsa`. Entre les deux, exécuter `python "$OUT/transfer.py" "$OUT" prepare`. Après la seconde, exécuter `python "$OUT/transfer.py" "$OUT" evaluate`.

## Durées mesurées

Sur secteur après les tests, les [trois conversions de l'adaptateur local](timing.txt) ont duré 0,39, 0,33 et 0,32 s, téléchargement exclu. Une [lecture SHA-256 distincte](pass.txt) des deux shards de poids et de la table des n-grammes a pris 7,73 s pour 23 203 519 867 octets. Cache système non vidé. Une dizaine de secondes est un ordre de grandeur pour la vérification de ces fichiers suivie de l'emballage d'un adaptateur déjà prêt. Ces mesures ne couvrent ni un apprentissage ni une transformation du réseau EXL3 en architecture de Fujitsu.
