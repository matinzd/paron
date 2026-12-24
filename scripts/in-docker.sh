#!/bin/sh
# Run a command inside a throwaway copy of this tree in the Linux container.
#
# The tree is copied in with `docker cp` rather than bind-mounted: a bind mount
# has served stale pages to `make`, which produced contradictory results.
#
#   scripts/in-docker.sh make test
#   IMAGE=paron-linux:latest PLATFORM=linux/arm64 scripts/in-docker.sh bash
set -e

IMAGE=${IMAGE:-paron-linux:latest}
PLATFORM=${PLATFORM:-linux/arm64}

if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
    echo "Building $IMAGE (one time)..." >&2
    docker build --platform "$PLATFORM" -f docker/Dockerfile.linux-build -t "$IMAGE" .
fi

cid=$(docker run -d --platform "$PLATFORM" "$IMAGE" sleep 3600)
trap 'docker rm -f "$cid" >/dev/null 2>&1 || true' EXIT INT TERM

docker cp -q . "$cid":/ws
# Host build products are useless (and misleading) inside the container: a
# paron compiled for macOS, objects from another architecture, stale fixture
# binaries. Strip them so everything the command builds is built there.
docker exec "$cid" sh -c 'cd /ws && rm -rf target fixtures/*/.build .sdk-prepared' >/dev/null 2>&1 || true
# In a git worktree `.git` is a file naming a path on the host, and every git
# command run under it fails.
docker exec "$cid" sh -c 'cd /ws && if [ -f .git ]; then rm .git; fi'

# A shell needs what is typed.
[ -t 0 ] && tty=-it
docker exec ${tty:-} -e "TERM=${TERM:-xterm}" "$cid" sh -c "cd /ws && $*"

# Anything the command asked for is copied back.
if [ -n "$COPY_BACK" ]; then
    mkdir -p build
    for path in $COPY_BACK; do
        docker cp -q "$cid":/ws/"$path" "build/$(basename "$path")"
    done
fi
