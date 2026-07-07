CLI_NAME  := mump2p
CARGO     ?= cargo

.PHONY: all build release run test lint fmt clean

all: lint test build

build:
	$(CARGO) build

release:
	$(CARGO) build --release

run:
	$(CARGO) run --

test:
	$(CARGO) test

lint:
	$(CARGO) clippy --all-targets -- -D warnings

fmt:
	$(CARGO) fmt

clean:
	$(CARGO) clean
