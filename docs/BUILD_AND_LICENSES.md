# Build, Dependencies & Third-Party Licenses — Trellis Blood

## Versions épinglées

- **Produit** : Trellis Blood `0.1.0` (`com.0xzknw.trellis-blood`, indépendant de `Trellis Desktop.app`)
- **Compilateur** : Blood `0.0.23` (`~/.blood/toolchains/v0.0.23/blood`)
- **Plateforme** : macOS Apple Silicon (minimum déclaré `LSMinimumSystemVersion = 13.0`; M5 / 24 Go recommandé pour les modèles MoE et Qwen-Image-2.1 Turbo)
- **Exécution** — Le moteur, le serveur et l’interface utilisent Blood, Metal et les frameworks système macOS. Le convertisseur local utilise Blood, Metal et Accelerate. Les opérations distantes de Quantization Studio utilisent la commande `hf` installée séparément.

## Dépendances de build (hors runtime)

| Composant | Emplacement attendu | Usage |
| --- | --- | --- |
| Blood `0.0.23` | `~/.blood/bin/blood` | Compilation `lfm3_blood`, `trellis-server`, `trellis` |
| Paquets Blood frères | Révisions dans [blood-deps.lock](../tools/build/blood-deps.lock) | Onze bibliothèques moteur et l’amont du serveur |
| `llm_api` patché | `server/vendor/llm_api/` (`server/vendor/llm_api-upstream.sha256` + `server/vendor/llm_api-local.patch`) | Parseur/sérialiseur OpenAI vérifié par SHA-256 (`make -C server verify-vendor`) |
| Python + `pathops` / `fonttools` | `desktop/dist/font-tools/bin/python` | Génération build-time des polices d'icônes SF/UI (`settings_fonts.py`, `test_icon_coverage.py`) |
| Ressources visuelles locales | `TRELLIS_RESOURCES` (défaut `../mix-stq1_0/apps/MLXL3Studio/Resources`) | Icône et polices copiées au bundling uniquement |
| Calibration hors ligne | `../mix-stq1_0/native/calibration` | Corpus WikiText-2 et notice copiés dans le paquet |

## Commandes reproductibles

```bash
# Sur une copie neuve, sans remplacer de dépôt existant
~/.blood/bin/blood toolchain install 0.0.23
bash tools/build/checkout_blood.sh .. all
python3 -m venv desktop/dist/font-tools
desktop/dist/font-tools/bin/python -m pip install fonttools==4.69.1 skia-pathops==0.9.2
# Le premier chargement crée les reçus de provenance dans le cache utilisateur.
(cd desktop && ~/.blood/bin/blood pkg fetch)
(cd server && ~/.blood/bin/blood pkg fetch)
git diff --exit-code -- desktop/package.lock server/package.lock

# Tests CPU. Initialiser les magasins Blood avant la vérification figée.
python3 tools/build/build_lfm3.py --test
make -C desktop check
make -C server check test verify-vendor
(cd desktop && BLOOD_NO_VERDICT_CACHE=1 ~/.blood/bin/blood test app/)
python3 -B -m unittest discover -s desktop/packaging

# Build & bundle audité
PYTHON="$PWD/desktop/dist/font-tools/bin/python" make -C desktop bundle
make -C desktop audit
codesign --verify --deep --strict "desktop/dist/Trellis Blood.app"

# DMG signé (ad-hoc par défaut, ou Developer ID via SIGN_IDENTITY) + SHA-256
SIGN_IDENTITY="-" bash desktop/packaging/build_dmg.sh "desktop/dist/Trellis Blood.app" 0.1.0 3 "desktop/dist"
```

## Contrôles supplémentaires

```bash
bin="$PWD/desktop/dist/Trellis Blood.app/Contents/MacOS"
python3 -B tools/cli/test_quantize_cli.py "$bin/lfm3_blood" "$bin/trellis"
python3 -B desktop/packaging/check_updater_launch.py "$bin/lfm3_blood"
LFM3_GPU_LOCK="$TMPDIR/trellis-tests.lock" python3 -B desktop/packaging/check_native.py
# Sur un Mac avec Metal disponible, sans autre charge GPU
TB_QC_METAL=1 BLOOD_NO_VERDICT_CACHE=1 python3 -B tools/build/build_lfm3.py --test
```

## Licences tierces embarquées dans `.app/Contents/Resources/`

- `calibration/NOTICE` accompagne le corpus WikiText-2 de Salesforce, extrait repris sans modification depuis Trellis et distribué sous CC BY-SA 3.0.
- `EXL3-NOTICE.md` (depuis `../blood-exl3/exl3/NOTICE.md`)
- `Sampling-Metal-LICENSE` (depuis `engine/sampling_metal/LICENSE`)
- `LLM-API-LICENSE` (depuis `server/vendor/llm_api/LICENSE`)

## Checklist de release (sans publication automatique)

1. `git status` propre et CI verte (`.github/workflows/ci.yml`).
2. Tests moteur, serveur, bureau, packaging et contrats des exécutables signés réussis. Voir le [bilan de parité](PARITY_STATUS.md).
3. `audit_macho.py` OK (dépendances système uniquement, zéro runtime interdit).
4. `codesign --verify --deep --strict` OK (signer avec Developer ID + notariser pour distribution publique).
5. Générer le DMG + `.sha256` avec `desktop/packaging/build_dmg.sh`.
6. Vérifier installation neuve, ouverture depuis Finder sans env shell, migration depuis un snapshot jetable et rollback.
7. Ne jamais écraser `/Applications/Trellis Desktop.app`.
