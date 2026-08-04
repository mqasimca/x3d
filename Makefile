CARGO ?= cargo

.PHONY: all build release test lint fmt fmt-check check clean

all: build

build:
	$(CARGO) build --workspace

release:
	$(CARGO) build --release --workspace

test:
	$(CARGO) test --workspace

lint:
	$(CARGO) clippy --workspace --all-targets -- -D warnings

fmt:
	$(CARGO) fmt

fmt-check:
	$(CARGO) fmt --check

check: fmt-check lint test

clean:
	$(CARGO) clean
