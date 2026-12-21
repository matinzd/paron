# xcp — build iOS apps on Linux.
#
#   make            build the tool
#   make test       the test suite
#   make ios-app    build the fixture app against Apple's SDK (needs IPHONEOS_SDK)
#   make docker-test / docker-shell
#                   run the suite or a shell inside the Linux container

MAKEFLAGS += --no-print-directory

.PHONY: all xcp test ios-app ios-assets-app ios-swift-app run-hello-deps docker-test docker-shell clean

all: xcp

xcp:
	cargo build --release -p xcp

test:
	cargo test

# ---- iOS: build an app bundle against Apple's SDK ----
#
# The SDK is never bundled: point IPHONEOS_SDK at an iPhoneOS.sdk from an Xcode
# installation, and the stubs are prepared for the available linker.
IOS_SDK ?= $(IPHONEOS_SDK)

ios-app: xcp
	@test -n "$(IOS_SDK)" || (echo "set IPHONEOS_SDK to an iPhoneOS.sdk directory" && exit 2)
	./target/release/xcp sdk prepare --sdk "$(IOS_SDK)" --out .sdk-prepared
	./target/release/xcp xcodebuild \
	    -project fixtures/HelloIOSObjC/HelloIOSObjC.xcodeproj \
	    -target HelloIOSObjC -sdk iphoneos --sdk-root .sdk-prepared build
	@echo "app: fixtures/HelloIOSObjC/.build/HelloIOSObjC/HelloIOSObjC.app"

# An app whose picture comes from an asset catalogue: xcp cannot compile one, so
# the image sets ship as loose files that `imageNamed:` finds.
ios-assets-app: xcp
	@test -n "$(IOS_SDK)" || (echo "set IPHONEOS_SDK to an iPhoneOS.sdk directory" && exit 2)
	./target/release/xcp sdk prepare --sdk "$(IOS_SDK)" --out .sdk-prepared
	./target/release/xcp xcodebuild \
	    -project fixtures/HelloAssets/HelloAssets.xcodeproj \
	    -target HelloAssets -sdk iphoneos --sdk-root .sdk-prepared build
	@echo "app: fixtures/HelloAssets/.build/HelloAssets/HelloAssets.app"

# The Swift app needs a toolchain that can read the SDK's Swift modules — the
# same Swift version the SDK was built with — plus that toolchain's Swift
# resources from Xcode. Both are selected by the environment:
#   PATH=/path/to/swift-6.4.2/usr/bin:$PATH SWIFT_RESOURCE_DIR=<Xcode>/.../usr/lib/swift
ios-swift-app: xcp
	@test -n "$(IOS_SDK)" || (echo "set IPHONEOS_SDK to an iPhoneOS.sdk directory" && exit 2)
	@test -n "$(SWIFT_RESOURCE_DIR)" || (echo "set SWIFT_RESOURCE_DIR to the Swift toolchain's usr/lib/swift" && exit 2)
	./target/release/xcp sdk prepare --sdk "$(IOS_SDK)" --out .sdk-prepared
	./target/release/xcp xcodebuild \
	    -project fixtures/HelloiOS/HelloiOS.xcodeproj \
	    -target HelloiOS -sdk iphoneos --sdk-root .sdk-prepared build
	@echo "app: fixtures/HelloiOS/.build/HelloiOS/HelloiOS.app"

# ---- Docker ----

DOCKER_IMAGE ?= xcp-linux:latest

# A target with a static-library dependency.
run-hello-deps: xcp
	./target/release/xcp xcodebuild \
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
