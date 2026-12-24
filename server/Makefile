BLOOD ?= $(HOME)/.blood/bin/blood
BIN ?= build/trellis-server
UPSTREAM_LLM_API ?= ../../blood-llm-api/llm_api

.PHONY: check lint test test-frozen verify-vendor sync-vendor build build-release clean

check:
	$(BLOOD) check --frozen

lint:
	$(BLOOD) lint app

test:
	$(BLOOD) test

test-frozen:
	$(BLOOD) test --frozen

verify-vendor:
	@test -f "$(UPSTREAM_LLM_API)/llm_api.blood" || { echo "missing upstream: $(UPSTREAM_LLM_API)" >&2; exit 1; }
	cmp -s llm_api/llm_api.blood "$(UPSTREAM_LLM_API)/llm_api.blood"
	cmp -s llm_api/llm_api_tests.blood "$(UPSTREAM_LLM_API)/llm_api_tests.blood"
	cmp -s llm_api/package.blood "$(UPSTREAM_LLM_API)/package.blood"

sync-vendor:
	@test -f "$(UPSTREAM_LLM_API)/llm_api.blood" || { echo "missing upstream: $(UPSTREAM_LLM_API)" >&2; exit 1; }
	cp "$(UPSTREAM_LLM_API)/llm_api.blood" llm_api/llm_api.blood
	cp "$(UPSTREAM_LLM_API)/llm_api_tests.blood" llm_api/llm_api_tests.blood
	cp "$(UPSTREAM_LLM_API)/package.blood" llm_api/package.blood

build:
	mkdir -p "$(dir $(BIN))"
	$(BLOOD) build trellis_server.main -o "$(BIN)"

build-release:
	mkdir -p "$(dir $(BIN))"
	$(BLOOD) build trellis_server.main --release -o "$(BIN)"

clean:
	rm -rf build
