BLOOD ?= $(HOME)/.blood/bin/blood
BIN ?= build/trellis-server
UPSTREAM_LLM_API ?= ../../blood-llm-api/llm_api

.PHONY: check lint test test-frozen verify-vendor sync-vendor build build-release clean

check:
	$(BLOOD) load .
	$(BLOOD) check --frozen

lint:
	$(BLOOD) lint app

test:
	$(BLOOD) test

test-frozen:
	$(BLOOD) test --frozen

# The upstream parser is pinned: vendor/llm_api-local.patch extends its request
# fields for the three text APIs. Stage and verify before replacing anything.
verify-vendor sync-vendor:
	@set -eu; tmp=$$(mktemp -d); trap 'rm -rf "$$tmp"' EXIT; \
	mkdir "$$tmp/llm_api"; \
	for file in llm_api.blood llm_api_tests.blood package.blood; do \
		cp "$(UPSTREAM_LLM_API)/$$file" "$$tmp/llm_api/$$file"; \
	done; \
	(cd "$$tmp" && shasum -a 256 -c -) < vendor/llm_api-upstream.sha256; \
	patch -s -d "$$tmp" -p1 < vendor/llm_api-local.patch; \
	for file in llm_api.blood llm_api_tests.blood package.blood; do \
		if [ "$@" = sync-vendor ]; then cp "$$tmp/llm_api/$$file" "vendor/llm_api/$$file"; \
		else cmp "$$tmp/llm_api/$$file" "vendor/llm_api/$$file"; fi; \
	done

build:
	mkdir -p "$(dir $(BIN))"
	$(BLOOD) build trellis_server.main -o "$(BIN)"

build-release:
	mkdir -p "$(dir $(BIN))"
	$(BLOOD) build trellis_server.main --release -o "$(BIN)"

clean:
	rm -rf build
