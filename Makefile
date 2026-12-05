UI_MANIFEST := ui/Cargo.toml
READ_ONLY_PATHS := src/ src-tauri/ public/ index.html package.json pnpm-lock.yaml pnpm-workspace.yaml \
                   ':(glob)**/*.ts' ':(glob)**/*.tsx' ':(glob)**/*.mts' ':(glob)**/*.cts'

.DEFAULT_GOAL := help
.PHONY: help files check-scope dev build check test fmt fmt-check clippy precommit check-deps

help: ## list available targets
	@grep -E '^[a-zA-Z0-9_-]+:.*## ' $(MAKEFILE_LIST) | awk 'BEGIN{FS=":.*## "}{printf "  %-18s %s\n", $$1, $$2}'

files: ## list exact staged, unstaged and untracked paths
	git status --short --untracked-files=all

check-scope: ## reject changes to the read-only legacy UI and TypeScript files
	@changes=$$(git status --porcelain=v1 --no-renames --untracked-files=all -- $(READ_ONLY_PATHS)) || exit $$?; \
	if [ -n "$$changes" ]; then \
		printf '%s\n' 'The GPUI port cannot change the legacy UI or TypeScript files:' "$$changes" >&2; \
		exit 1; \
	fi

dev: ## run the gpuide binary from ui/Cargo.toml
	cargo run --locked --manifest-path "$(UI_MANIFEST)" --bin gpuide

build: ## build the native UI crate
	cargo build --locked --manifest-path "$(UI_MANIFEST)"

check: ## check all targets in the native UI crate
	cargo check --locked --manifest-path "$(UI_MANIFEST)" --all-targets

test: ## test the native UI crate
	cargo test --locked --manifest-path "$(UI_MANIFEST)"

fmt: ## format the native UI crate
	cargo fmt --manifest-path "$(UI_MANIFEST)"

fmt-check: ## verify formatting in the native UI crate
	cargo fmt --manifest-path "$(UI_MANIFEST)" --check

clippy: ## lint the native UI crate with warnings denied
	cargo clippy --locked --manifest-path "$(UI_MANIFEST)" --all-targets -- -D warnings

check-deps: ## audit Cargo dependencies using deny.toml
	cargo deny check

precommit: ## list changed paths and run the native UI checks in order
	@$(MAKE) --no-print-directory files
	@$(MAKE) --no-print-directory check-scope
	git diff --check
	git diff --cached --check
	@$(MAKE) --no-print-directory test
	@$(MAKE) --no-print-directory fmt-check
	@$(MAKE) --no-print-directory clippy
	@$(MAKE) --no-print-directory build
	@$(MAKE) --no-print-directory check
	@manifests=$$(git diff --cached --name-only --no-renames -- ':(glob)**/Cargo.toml' ':(glob)**/Cargo.lock' deny.toml) || exit $$?; \
	if [ -n "$$manifests" ]; then \
		$(MAKE) --no-print-directory check-deps; \
	fi
