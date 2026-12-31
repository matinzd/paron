#!/bin/sh
# Run a command inside a throwaway copy of this tree in the Linux container.
#
# The tree is copied in with `docker cp` rather than bind-mounted: a bind mount
# has served stale pages to `make`, which produced contradictory results.
# The copy has what `git add -A` would take: also files that are changed or new, and nothing that
# `.gitignore` names, such as `target`, which is for another system, or other worktrees.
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

cid=
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"; [ -z "$cid" ] || docker rm -f "$cid" >/dev/null 2>&1' EXIT INT TERM

# An index of its own leaves the one of the user alone.
tree=$(
    export GIT_INDEX_FILE="$tmp/index"
    git read-tree HEAD
    git add -A
    git write-tree
)
git archive --prefix=ws/ -o "$tmp/ws.tar" "$tree"

cid=$(docker run -d --platform "$PLATFORM" "$IMAGE" sleep 3600)
docker cp -q - "$cid":/ <"$tmp/ws.tar"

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
