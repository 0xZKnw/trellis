# Trellis Blood desktop — Blood app, isolated LFM3 engine, HTTP server, macOS bundle.
#
# Targets (all paths are relative to this desktop/ directory):
#   all      alias for bundle
#   build    blood build trellis.main --release into dist/.build/trellis
#   engine   python3 ../tools/build/build_lfm3.py --output dist/.build/lfm3_blood
#   server   blood build trellis_server.main --release (from ../server)
#            into dist/.build/trellis-server
#   bundle   stage, ad-hoc sign, otool-audit and atomically publish
#            dist/Trellis Blood.app (Contents/MacOS/trellis + lfm3_blood
#            + trellis-server, Trellis icon/fonts, independent bundle identifier)
#   audit    otool dependency audit of the existing dist/Trellis Blood.app
#   check    CPU-only Blood typecheck of app/ and ../server/app
#   test     CPU-only headless Blood tests of app/ and ../server/app,
#            plus the Python bundle unit tests
#   clean    remove generated desktop artifacts only
#
# There is deliberately no install target: nothing is copied to /Applications
# or anywhere outside desktop/dist.

SHELL := /bin/bash
.SHELLFLAGS := -eu -o pipefail -c

BLOOD ?= $(HOME)/.blood/bin/blood
PYTHON ?= python3
OTOOL ?= otool

ROOT := $(abspath $(dir $(lastword $(MAKEFILE_LIST))))
DIST_DIR := $(ROOT)/dist
APP_BUNDLE := $(DIST_DIR)/Trellis Blood.app
BUILD_DIR := $(DIST_DIR)/.build
APP_BINARY := $(BUILD_DIR)/trellis
ENGINE_BINARY := $(BUILD_DIR)/lfm3_blood
SERVER_DIR := $(abspath $(ROOT)/../server)
SERVER_BINARY := $(BUILD_DIR)/trellis-server

# Read-only local sources of the existing Trellis Desktop app (icon + fonts).
TRELLIS_RESOURCES ?= $(abspath $(ROOT)/../../mix-stq1_0/apps/MLXL3Studio/Resources)

.PHONY: all build engine server bundle audit check test clean

all: bundle

# Blood compiles the workspace member app/ (package name "trellis", entry
# "trellis.main") from its manifest. The binary is written to an isolated path
# under dist/.build, then renamed into place; app/ and the repo root are not
# used as output locations.
build:
	@test -x "$(BLOOD)" || { echo "missing Blood executable: $(BLOOD)" >&2; exit 1; }
	@mkdir -p "$(BUILD_DIR)"
	@set -e; tmp="$(APP_BINARY).tmp.$$$$"; trap 'rm -f "$$tmp"' EXIT; \
	cd "$(ROOT)"; "$(BLOOD)" build trellis.main --release -o "$$tmp"; \
	chmod 755 "$$tmp"; mv -f "$$tmp" "$(APP_BINARY)"

# The engine is built by the repository's staging script with an explicit,
# isolated output path (never ../lfm3_blood), then renamed into place.
engine:
	@test -f "$(ROOT)/../tools/build/build_lfm3.py" || { echo "missing ../tools/build/build_lfm3.py" >&2; exit 1; }
	@test -x "$(BLOOD)" || { echo "missing Blood executable: $(BLOOD)" >&2; exit 1; }
	@mkdir -p "$(BUILD_DIR)"
	@set -e; tmp="$(ENGINE_BINARY).tmp.$$$$"; trap 'rm -f "$$tmp"' EXIT; \
	cd "$(ROOT)"; "$(PYTHON)" ../tools/build/build_lfm3.py --blood "$(BLOOD)" --output "$$tmp"; \
	chmod 755 "$$tmp"; mv -f "$$tmp" "$(ENGINE_BINARY)"

# Same isolated-output approach as the app: run Blood from the ../server
# workspace (package trellis_server, entry trellis_server.main), write to a
# temporary file under dist/.build, then rename to dist/.build/trellis-server.
server:
	@test -f "$(SERVER_DIR)/app/package.blood" || { echo "missing ../server workspace: $(SERVER_DIR)" >&2; exit 1; }
	@test -x "$(BLOOD)" || { echo "missing Blood executable: $(BLOOD)" >&2; exit 1; }
	@mkdir -p "$(BUILD_DIR)"
	@set -e; tmp="$(SERVER_BINARY).tmp.$$$$"; trap 'rm -f "$$tmp"' EXIT; \
	cd "$(SERVER_DIR)"; "$(BLOOD)" build trellis_server.main --release -o "$$tmp"; \
	chmod 755 "$$tmp"; mv -f "$$tmp" "$(SERVER_BINARY)"

bundle: build engine server
	@test -d "$(TRELLIS_RESOURCES)" || { echo "missing local Trellis resources: $(TRELLIS_RESOURCES)" >&2; exit 1; }
	PYTHON="$(PYTHON)" OTOOL="$(OTOOL)" "$(ROOT)/packaging/bundle_mac.sh" \
		"$(APP_BINARY)" "$(ENGINE_BINARY)" "$(SERVER_BINARY)" "$(TRELLIS_RESOURCES)" "$(APP_BUNDLE)"

# Static audit of an already built bundle; does not rebuild or run the app.
audit:
	@test -d "$(APP_BUNDLE)" || { echo "missing $(APP_BUNDLE); run 'make bundle' first" >&2; exit 1; }
	$(PYTHON) "$(ROOT)/packaging/audit_macho.py" --otool "$(OTOOL)" "$(APP_BUNDLE)"

# CPU-only checks: no window, GPU access, model inference or bundle build.
check:
	cd "$(ROOT)" && $(BLOOD) check app
	cd "$(SERVER_DIR)" && $(BLOOD) check app

test:
	cd "$(ROOT)" && $(BLOOD) test app/
	cd "$(SERVER_DIR)" && $(BLOOD) test app/
	$(PYTHON) -B -m unittest discover -s packaging

clean:
	rm -rf "$(DIST_DIR)" "$(ROOT)/.blood" "$(ROOT)/app/.blood"
