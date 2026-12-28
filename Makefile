# Paron: a cross-platform, Xcode-compatible build tool.
#
#   make            build the tool
#   make test       the test suite
#   make check      what CI gates on: formatting, lints, documentation, tests
#   make fmt        format the sources
#   make lint       clippy over every target, warnings as errors
#   make doc        build the documentation, warnings as errors
#   make coverage   write docs/COVERAGE.md: what Apple has, and what Paron covers
#   make coverage-record
#                   ask the installed Xcode again what Apple has (a Mac, a quarter of an hour)
#   make audit      known vulnerabilities in the dependency tree
#   make ios-app    build a fixture app against Apple's SDK, on Linux (needs IPHONEOS_SDK)
#   make docker-test / docker-shell
#                   run the suite or a shell inside the Linux container
#
# Conventions and the lint policy are in docs/RUST.md.

MAKEFLAGS += --no-print-directory

.PHONY: all paron test check fmt fmt-check lint doc coverage coverage-record audit ios-app \
	docker-test docker-shell clean

all: paron

paron:
	cargo build --release -p paron

# The tests write to temporary folders with fixed names. In `target`, two checkouts do not share them.
test: export TMPDIR = $(CURDIR)/target/test-tmp
test:
	@mkdir -p "$$TMPDIR"
	cargo test

check: fmt-check lint doc test

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt-check

# The workspace lint table turns off what this codebase deliberately does; see
# the comments next to each entry in the root Cargo.toml.
lint:
	cargo lint

doc:
	RUSTDOCFLAGS="-D warnings" cargo doc-check

coverage:
	cargo run -q --release -p inventory report

# After an update of Xcode, or to try more features. It starts ibtool and actool hundreds of
# times.
coverage-record:
	cargo run -q --release -p inventory record
	cargo run -q --release -p inventory types
	$(MAKE) coverage

audit:
	cargo audit

# ---- iOS: build an app bundle against Apple's SDK ----
#
# The SDK is never bundled: point IPHONEOS_SDK at an iPhoneOS.sdk from an Xcode
# installation, and the stubs are prepared for the linker. APP is the name of another
# folder in fixtures, such as HelloAssets, or HelloSwiftUI for an app in Swift.
# A Mac needs none of this: Xcode has its own SDK.
IOS_SDK ?= $(IPHONEOS_SDK)
APP ?= HelloIOSObjC

ios-app: paron
	@test -n "$(IOS_SDK)" || (echo "set IPHONEOS_SDK to an iPhoneOS.sdk directory" && exit 2)
	./target/release/paron sdk prepare --sdk "$(IOS_SDK)" --out .sdk-prepared
	./target/release/paron xcodebuild \
	    -project fixtures/$(APP)/$(APP).xcodeproj \
	    -target $(APP) -sdk iphoneos --sdk-root .sdk-prepared build
	@find fixtures/$(APP)/.build -name $(APP).app -type d -prune

# ---- Docker ----

DOCKER_IMAGE ?= paron-linux:latest

docker-test:
	IMAGE=$(DOCKER_IMAGE) scripts/in-docker.sh make test

docker-shell:
	IMAGE=$(DOCKER_IMAGE) scripts/in-docker.sh bash

clean:
	cargo clean
	rm -rf fixtures/*/.build .sdk-prepared build
