# Paron: build iOS apps from Xcode projects, on Linux and macOS.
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
#   make ios-app    build the fixture app against Apple's SDK (needs IPHONEOS_SDK)
#   make docker-test / docker-shell
#                   run the suite or a shell inside the Linux container
#
# Conventions and the lint policy are in docs/RUST.md.

MAKEFLAGS += --no-print-directory

.PHONY: all paron test check fmt fmt-check lint doc coverage coverage-record audit ios-app ios-assets-app \
	ios-swift-app run-hello-deps docker-test docker-shell clean

all: paron

paron:
	cargo build --release -p paron

test:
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

# After an update of Xcode, or to try more features. It starts ibtool, actool and
# xcodebuild hundreds of times.
coverage-record:
	cargo run -q --release -p inventory record
	cargo run -q --release -p inventory record-arguments
	$(MAKE) coverage

audit:
	cargo audit

# ---- iOS: build an app bundle against Apple's SDK ----
#
# The SDK is never bundled: point IPHONEOS_SDK at an iPhoneOS.sdk from an Xcode
# installation, and the stubs are prepared for the available linker.
IOS_SDK ?= $(IPHONEOS_SDK)

ios-app: paron
	@test -n "$(IOS_SDK)" || (echo "set IPHONEOS_SDK to an iPhoneOS.sdk directory" && exit 2)
	./target/release/paron sdk prepare --sdk "$(IOS_SDK)" --out .sdk-prepared
	./target/release/paron xcodebuild \
	    -project fixtures/HelloIOSObjC/HelloIOSObjC.xcodeproj \
	    -target HelloIOSObjC -sdk iphoneos --sdk-root .sdk-prepared build
	@find fixtures/HelloIOSObjC/.build -name HelloIOSObjC.app -type d -prune

# An app whose picture and icon come from an asset catalogue, which Paron compiles
# into `Assets.car`.
ios-assets-app: paron
	@test -n "$(IOS_SDK)" || (echo "set IPHONEOS_SDK to an iPhoneOS.sdk directory" && exit 2)
	./target/release/paron sdk prepare --sdk "$(IOS_SDK)" --out .sdk-prepared
	./target/release/paron xcodebuild \
	    -project fixtures/HelloAssets/HelloAssets.xcodeproj \
	    -target HelloAssets -sdk iphoneos --sdk-root .sdk-prepared build
	@find fixtures/HelloAssets/.build -name HelloAssets.app -type d -prune

# The Swift app needs a toolchain of the SDK's own version — Apple's or an
# open-source build of it, either works:
#   PATH=$(dirname "$(xcrun -f swiftc)"):$PATH make ios-swift-app
ios-swift-app: paron
	@test -n "$(IOS_SDK)" || (echo "set IPHONEOS_SDK to an iPhoneOS.sdk directory" && exit 2)
	./target/release/paron sdk prepare --sdk "$(IOS_SDK)" --out .sdk-prepared
	./target/release/paron xcodebuild \
	    -project fixtures/HelloiOS/HelloiOS.xcodeproj \
	    -target HelloiOS -sdk iphoneos --sdk-root .sdk-prepared build
	@find fixtures/HelloiOS/.build -name HelloiOS.app -type d -prune

# ---- Docker ----

DOCKER_IMAGE ?= paron-linux:latest

# A target with a static-library dependency.
run-hello-deps: paron
	./target/release/paron xcodebuild \
	    -project fixtures/HelloDeps/HelloDeps.xcodeproj \
	    -target HelloDeps -configuration Debug build
	./fixtures/HelloDeps/.build/HelloDeps/HelloDeps

docker-test:
	IMAGE=$(DOCKER_IMAGE) scripts/in-docker.sh make test

docker-shell:
	IMAGE=$(DOCKER_IMAGE) scripts/in-docker.sh bash

clean:
	cargo clean
	rm -rf fixtures/*/.build .sdk-prepared build
