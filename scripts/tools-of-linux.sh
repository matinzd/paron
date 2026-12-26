# Let Paron build on a Mac as on Linux, for the tests and scripts/compare-with-xcode.sh. Read it into
# the shell, because it changes only variables:
#
#   . scripts/tools-of-linux.sh
#
# It needs the Swift Build of scripts/build-swift-build.sh in target/lib/paron, or in the folder that
# PARON_SWIFT_BUILD names. The compiler and the SDK are the ones of Xcode. The other tools are the
# ones of LLVM: from Homebrew, and the linker from Rust.

# The linker of Apple's Swift comes after the one of Rust: it takes no app for the simulator.
rust=$(rustc --print sysroot)/lib/rustlib/aarch64-apple-darwin/bin/gcc-ld
swift=$(dirname "$(xcrun --find swiftc)")
llvm=$(brew --prefix)/opt
export PATH="$rust:$swift:$PATH:$llvm/llvm/bin:$llvm/llvm@20/bin"
export PARON_SWIFT_BUILD="${PARON_SWIFT_BUILD:-$PWD/target/lib/paron/swift-build}"
# Also when the Xcode that is chosen is not the one in /Applications/Xcode.app.
IPHONEOS_SDK=$(xcrun --sdk iphoneos --show-sdk-path)
IPHONESIMULATOR_SDK=$(xcrun --sdk iphonesimulator --show-sdk-path)
export IPHONEOS_SDK IPHONESIMULATOR_SDK
