# Build, Dependencies & Third-Party Licenses — Trellis Blood

## Versions épinglées

- **Produit** : Trellis Blood `0.1.0` (`com.0xzknw.trellis-blood`, indépendant de `Trellis Desktop.app`)
- **Compilateur** : Blood `0.0.22` (`~/.blood/toolchains/v0.0.22/blood`)
- **Plateforme** : macOS Apple Silicon (minimum déclaré `LSMinimumSystemVersion = 13.0`; M5 / 24 Go recommandé pour les modèles MoE et Qwen-Image-2.1 Turbo)
- **Runtime** : **100 % Blood + Metal + frameworks système macOS** (`AppKit`, `Foundation`, `WebKit`, `QuartzCore`, `UserNotifications`, `Carbon`, `Speech`, `AVFoundation`, `PDFKit`, `Vision`, `Metal`). Aucun Python, MLX, Rust, Rune, Pi, Electron ou Node au runtime.

## Dépendances de build (hors runtime)

| Composant | Emplacement attendu | Usage |
| --- | --- | --- |
| Blood `0.0.22` | `~/.blood/bin/blood` | Compilation `lfm3_blood`, `trellis-server`, `trellis` |
| Paquets Blood frères | `../blood-safetensors`, `../blood-tensor`, `../blood-nn`, `../blood-sampling`, `../blood-exl3` | Dépendances de compilation (`tools/build_lfm3.py`, `Makefile`) |
| `llm_api` patché | `server/llm_api/` (`server/llm_api-upstream.sha256` + `server/llm_api-local.patch`) | Parseur/sérialiseur OpenAI vérifié par SHA-256 (`make -C server verify-vendor`) |
| Python + `pathops` / `fonttools` | `desktop/dist/font-tools/bin/python` | Génération build-time des polices d'icônes SF/UI (`settings_fonts.py`, `test_icon_coverage.py`) |
| Ressources visuelles locales | `TRELLIS_RESOURCES` (défaut `../mix-stq1_0/apps/MLXL3Studio/Resources`) | Icône et polices copiées au bundling uniquement |

## Commandes reproductibles

```bash
# Tests CPU
python3 tools/build_lfm3.py --test
make -C server check test
make -C desktop check
(cd desktop && BLOOD_NO_VERDICT_CACHE=1 ~/.blood/bin/blood test app/)
python3 -B -m unittest discover -s desktop/packaging

# Build & bundle audité
PYTHON="$PWD/desktop/dist/font-tools/bin/python" make -C desktop bundle
make -C desktop audit
codesign --verify --deep --strict "desktop/dist/Trellis Blood.app"

# DMG signé (ad-hoc par défaut, ou Developer ID via SIGN_IDENTITY) + SHA-256
SIGN_IDENTITY="-" desktop/packaging/build_dmg.sh "desktop/dist/Trellis Blood.app" 0.1.0 1 "desktop/dist"
```

## Licences tierces embarquées dans `.app/Contents/Resources/`

- `EXL3-NOTICE.md` (depuis `../blood-exl3/exl3/NOTICE.md`)
- `Sampling-Metal-LICENSE` (depuis `sampling_metal/LICENSE`)
- `server/llm_api/LICENSE` (MIT/licence amont de `blood-llm-api`)

## Checklist de release (sans publication automatique)

1. `git status` propre et CI verte (`.github/workflows/ci.yml`).
2. `lfm3` (`211/211`), `server` (`63/63`), `desktop/app` (`360/360`), `packaging` (`6/6`).
3. `audit_macho.py` OK (dépendances système uniquement, zéro runtime interdit).
4. `codesign --verify --deep --strict` OK (signer avec Developer ID + notariser pour distribution publique).
5. Générer le DMG + `.sha256` avec `desktop/packaging/build_dmg.sh`.
6. Vérifier installation neuve, ouverture depuis Finder sans env shell, migration depuis un snapshot jetable et rollback.
7. Ne jamais écraser `/Applications/Trellis Desktop.app`.
