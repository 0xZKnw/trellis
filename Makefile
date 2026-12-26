BLOOD ?= $(shell command -v blood 2>/dev/null || echo $(HOME)/.blood/bin/blood)
PYTHON ?= python3
DECODER ?= build/bin/trellis_decoder
LFM3_BIN ?= build/bin/lfm3_blood
REFERENCE := engine/reference
MODEL ?= $(REFERENCE)/fixtures/tiny.safetensors
BINARY ?= $(LFM3_BIN)
MODEL_DIR ?= ../mix-stq1_0/models/LFM3-1.7B-EXL3-5bpw
GPU_LOCK ?= $(shell if [ -f ../mix-stq1_0/build/lfm3-dflash2/gpu.lock ]; then printf '%s\n' ../mix-stq1_0/build/lfm3-dflash2/gpu.lock; else printf '%s/blood-gpu.lock\n' "$${TMPDIR:-/tmp}"; fi)

UPSTREAM_SAFETENSORS ?= ../blood-safetensors/safetensors
UPSTREAM_TENSOR ?= ../blood-tensor/tensor
UPSTREAM_NN ?= ../blood-nn/nn
UPSTREAM_SAMPLING ?= ../blood-sampling/sampling

STAGE := .stage
STAGE_OWNER := $(STAGE)/.owner

.PHONY: all stage lfm3 test-lfm3 test verify verify-libs verify-bridge verify-dflash clean

all: $(DECODER)

# Blood resolves workspace members from folders below the workspace root.
# Stage copies into a dedicated ignored scratch workspace owned by this Makefile.
stage:
	@test -f "$(UPSTREAM_SAFETENSORS)/package.blood" || { echo "missing upstream: $(UPSTREAM_SAFETENSORS)" >&2; exit 1; }
	@test -f "$(UPSTREAM_TENSOR)/package.blood" || { echo "missing upstream: $(UPSTREAM_TENSOR)" >&2; exit 1; }
	@test -f "$(UPSTREAM_NN)/package.blood" || { echo "missing upstream: $(UPSTREAM_NN)" >&2; exit 1; }
	@test -f "$(UPSTREAM_SAMPLING)/package.blood" || { echo "missing upstream: $(UPSTREAM_SAMPLING)" >&2; exit 1; }
	@if [ -e "$(STAGE)" ] && [ ! -f "$(STAGE_OWNER)" ] && [ -n "$$(ls -A "$(STAGE)" 2>/dev/null)" ]; then \
		echo "refusing to reuse unowned scratch directory: $(STAGE)" >&2; exit 1; \
	fi
	@if [ -f "$(STAGE_OWNER)" ]; then rm -rf "$(STAGE)"; fi
	@mkdir -p "$(STAGE)/runtime" "$(STAGE)/safetensors" "$(STAGE)/tensor" "$(STAGE)/nn" "$(STAGE)/sampling"
	@printf 'trellis-blood staging scratch\n' > "$(STAGE_OWNER)"
	@cp -R "$(REFERENCE)/runtime/." "$(STAGE)/runtime/"
	@cp -R "$(UPSTREAM_SAFETENSORS)/." "$(STAGE)/safetensors/"
	@cp -R "$(UPSTREAM_TENSOR)/." "$(STAGE)/tensor/"
	@cp -R "$(UPSTREAM_NN)/." "$(STAGE)/nn/"
	@cp -R "$(UPSTREAM_SAMPLING)/." "$(STAGE)/sampling/"
	@cp "$(REFERENCE)/workspace.blood" "$(STAGE)/workspace.blood"

$(DECODER): stage
	@mkdir -p "$(dir $(DECODER))"
	cd "$(STAGE)" && $(BLOOD) build trellis.main --release -o "$(abspath $(DECODER))"

# Stage LFM3 with local sibling packages in a fresh temporary workspace, then
# remove that workspace whether the build succeeds or fails.
lfm3:
	$(PYTHON) tools/build/build_lfm3.py --blood "$(BLOOD)" --output "$(abspath $(LFM3_BIN))"

test-lfm3:
	$(PYTHON) tools/build/build_lfm3.py --blood "$(BLOOD)" --test

test: $(DECODER)
	$(PYTHON) "$(REFERENCE)/runtime/verify_fixture.py" "$(abspath $(DECODER))" "$(MODEL)" "$(REFERENCE)/fixtures/reference.json"
	$(PYTHON) -B tools/reference/crosscheck.py "$(abspath $(DECODER))"

verify: test test-lfm3 verify-libs

verify-libs:
	BLOOD="$(BLOOD)" GPU_LOCK="$(GPU_LOCK)" $(PYTHON) tools/build/verify_packages.py

verify-bridge:
	$(PYTHON) tools/inference/bridge/check_bridge.py "$(BINARY)" "$(MODEL_DIR)" "$(GPU_LOCK)"

verify-dflash:
	@test -n "$(DRAFT_DIR)" || { echo "set DRAFT_DIR to the local DFlash2 checkpoint"; exit 1; }
	$(PYTHON) tools/inference/bridge/check_dflash.py "$(BINARY)" "$(MODEL_DIR)" "$(GPU_LOCK)" "$(DRAFT_DIR)"

clean:
	@if [ -f "$(STAGE_OWNER)" ]; then rm -rf "$(STAGE)"; fi
	@rm -f "$(DECODER)" "$(LFM3_BIN)"
