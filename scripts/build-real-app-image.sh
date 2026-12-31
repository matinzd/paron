#!/bin/bash
# Make a disk with Linux, Paron and the tools of the real apps, for scripts/build-real-app-in-linux.sh. It
# has no SDK of Apple.
#
#   scripts/build-real-app-image.sh <folder for the files disk and kernel>
#
# This runs on Linux with Docker, on a computer with arm64.
set -eu

mkdir -p "$1"
out=$(cd "$1" && pwd)
cd "$(dirname "$0")/.."
docker build -q -f docker/Dockerfile.linux-build -t paron-linux . >/dev/null
docker build -q -f docker/Dockerfile.linux-build --target tools -t paron-linux-tools . >/dev/null
docker build -q -f real-apps/Dockerfile \
    --build-arg SWIFT_BUILD="$(sed -n 's/^version=//p' scripts/build-swift-build.sh)" -t paron-real-apps . >/dev/null
docker rm -f real-app >/dev/null 2>&1 || true
trap 'docker rm -f real-app >/dev/null' EXIT
# The variables of an image are not in its files.
docker run --name real-app paron-real-apps sh -euc '
    apt-get update -q >/dev/null
    apt-get install -y -q --no-install-recommends iproute2 >/dev/null
    export -p >/environment'
# mke2fs reads a tar since 1.47.1. The disk takes only the space that is used.
docker export real-app | docker run --rm -i -v "$out:/out" -e LC_ALL=C.UTF-8 ubuntu:26.04 sh -euc '
    apt-get update -q >/dev/null
    apt-get install -y -q --no-install-recommends binutils ca-certificates curl libarchive13t64 zstd >/dev/null
    mke2fs -q -t ext4 -d - /out/disk 40G
    # Qemu starts only a kernel that is not packed. This one is a program with a packed one in it.
    curl -fsSL -o packed https://cloud-images.ubuntu.com/releases/26.04/release/unpacked/ubuntu-26.04-server-cloudimg-arm64-vmlinuz-generic
    objcopy -O binary --only-section=.linux packed inner
    # Its head has the place and the size: https://docs.kernel.org/admin-guide/efi-stub.html
    start=$(od -An -t u4 -j 8 -N 4 inner) size=$(od -An -t u4 -j 12 -N 4 inner)
    tail -c "+$((start + 1))" inner | head -c "$((size))" | zstd -dq >/out/kernel'
