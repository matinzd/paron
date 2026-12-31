#!/bin/sh
# Run a command inside a throwaway copy of this tree in the Linux container.
#
# The tree is copied in with `docker cp` rather than bind-mounted: a bind mount
# has served stale pages to `make`, which produced contradictory results.
# The copy has what `git add -A` would take: also files that are changed or new, and nothing that
# git ignores, such as `target`, which is for another system.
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
trap 'rm -rf "$tmp"; [ -z "$cid" ] || docker rm -f "$cid" >/dev/null 2>&1 || true' EXIT INT TERM

# The index and the new objects are in the temporary folder, so the repository stays as it is.
path_in_git() { git rev-parse --path-format=absolute --git-path "$1"; }
mkdir "$tmp/objects"
# With `-p`, because git compares the time of the index with the ones of the files.
cp -p "$(path_in_git index)" "$tmp/index"
(
    GIT_ALTERNATE_OBJECT_DIRECTORIES=$(path_in_git objects)
    export GIT_ALTERNATE_OBJECT_DIRECTORIES
    export GIT_OBJECT_DIRECTORY="$tmp/objects" GIT_INDEX_FILE="$tmp/index"
    git -c advice.addEmbeddedRepo=false add -A
    git archive --prefix=ws/ -o "$tmp/ws.tar" "$(git write-tree)"
)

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
