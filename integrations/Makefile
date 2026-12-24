BLOOD ?= $(shell command -v blood 2>/dev/null || echo $(HOME)/.blood/bin/blood)

.PHONY: all fetch test build run clean

all: test build

# One-time online setup: fetch the pinned commits and accept the current sources.
fetch:
	cd mcp-discovery && $(BLOOD) pkg fetch && $(BLOOD) check
	cd hnsw-retrieval && $(BLOOD) pkg fetch && $(BLOOD) check

# Offline after `make fetch`: --frozen uses the accepted checkout and lockfiles.
test:
	cd mcp-discovery && $(BLOOD) test --frozen
	cd hnsw-retrieval && $(BLOOD) test --frozen

build:
	cd mcp-discovery && $(BLOOD) build mcp_discovery.main --release --frozen -o mcp_discovery
	cd hnsw-retrieval && $(BLOOD) build hnsw_retrieval.main --release --frozen -o hnsw_retrieval

run: build
	./mcp-discovery/mcp_discovery
	./hnsw-retrieval/hnsw_retrieval

clean:
	rm -f mcp-discovery/mcp_discovery hnsw-retrieval/hnsw_retrieval
