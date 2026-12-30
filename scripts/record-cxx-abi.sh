#!/bin/sh
# Record how Apple's clang names the functions in fixtures/CxxAbi and passes their arguments, on a
# Mac with Xcode. A test compares what the clang of this computer makes with the option of Paron.
set -eu
cd "$(dirname "$0")/../fixtures/CxxAbi"
xcrun clang++ -std=c++20 -target arm64-apple-ios15.0 -S -emit-llvm -Xclang -no-enable-noundef-analysis \
    -isysroot / Functions.cpp -o - | grep -E '^(declare|define) ' >Functions.txt
