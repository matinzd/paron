#!/bin/bash
# Build the apps of others in the folder real-apps on Linux, and say which ones changed.
#
#   scripts/build-real-apps.sh <folder for the results> [<name>...]
#
# This runs the scripts of these projects, and of all their packages. So each app gets a container of
# its own, without a folder or a key of this computer. Use a Docker that has nothing else in it, and
# name it in DOCKER_CONTEXT. docs/SWIFT_BUILD.md says how to make one, with the SDK in the volume
# `sdk`.
#
# The folder gets the logs and the app of each name, and `results.tsv`. real-apps/expected.tsv says
# which apps build. It is an error when one of these does not build, and also when another one does:
# then the list has to change.
set -eu

: "${DOCKER_CONTEXT:?the Docker for the apps, such as colima-paron-apps}"
export DOCKER_CONTEXT
mkdir -p "${1:?usage: scripts/build-real-apps.sh <folder for the results> [<name>...]}"
out=$(cd "$1" && pwd)
shift
cd "$(dirname "$0")/.."
# shellcheck disable=SC2046 # One argument for each app.
[ $# -gt 0 ] || set -- $(grep -v '^#' real-apps/expected.tsv | cut -f1)

docker volume inspect sdk >/dev/null
[ -n "${PARON_IMAGE:-}" ] || docker build -q -f docker/Dockerfile.linux-build -t paron-linux . >/dev/null
docker build -q -f real-apps/Dockerfile --build-arg PARON="${PARON_IMAGE:-paron-linux}" \
    --build-arg SWIFT_BUILD="$(sed -n 's/^version=//p' scripts/build-swift-build.sh)" \
    -t paron-real-apps . >/dev/null

container=paron-real-app
trap 'docker rm -f $container >/dev/null 2>&1 || true' EXIT
trap 'exit 1' INT TERM
echo "Paron ${PARON_IMAGE:-$(git describe --always --dirty)}" | tee "$out/paron.txt"
: >"$out/results.tsv"
for name in "$@"; do
    docker rm -f $container >/dev/null 2>&1 || true
    # They send files to accounts of the authors.
    docker run -d --init --name $container --memory 7g --memory-swap 7g --pids-limit 4096 \
        --add-host upload.bugsnag.com:127.0.0.1 \
        --add-host firebasecrashlyticssymbols.googleapis.com:127.0.0.1 \
        -v sdk:/root/.local/share/paron:ro -v modules:/root/.cache/paron \
        paron-real-apps sleep infinity >/dev/null
    free() { docker exec $container df --output=avail -m / | tail -n 1; }
    # The modules of the SDK, which the next build makes again. They grow with each app.
    [ "$(free)" -gt 12000 ] || docker exec $container rm -rf /root/.cache/paron/swift-build/modules
    if [ "$(free)" -lt 7000 ]; then
        echo "error: only $(free) MB are free for $name" >&2
        exit 1
    fi
    docker exec $container mkdir -p /paron
    COPYFILE_DISABLE=1 tar -cf - real-apps scripts/build-real-app.sh | docker exec -i $container tar -xf - -C /paron
    start=$(date +%s)
    # When this stops, the container goes, and with it each process that a script left.
    error=$(docker exec $container timeout -k 20 6000 /paron/scripts/build-real-app.sh "$name" /out 2>&1 </dev/null) &&
        result=builds || result=stops
    rm -rf "${out:?}/$name"
    docker cp -q $container:/out "$out/$name" || mkdir -p "$out/$name"
    ! grep -qa 'No space left on device' "$out/$name"/*.log || {
        echo "error: the disk was full at $name" >&2
        exit 1
    }
    error=$(echo "$error" | tail -n 1 | tr '\t' ' ' | cut -c1-300)
    printf '%s\t%s\t%s\t%s\n' "$name" "$result" $(($(date +%s) - start)) "$error" | tee -a "$out/results.tsv"
done

awk -F '\t' '
    FNR == NR { if ($0 !~ /^#/) expected[$1] = $2; next }
    { count[$2]++ }
    $1 in expected && $2 != expected[$1] {
        print "error: " $1 " " $2 ", but real-apps/expected.tsv says that it " expected[$1]; changed = 1
    }
    !($1 in expected) { print "new: " $1 " " $2 }
    END { print count["builds"] + 0 " of " FNR " build"; exit changed }
' real-apps/expected.tsv "$out/results.tsv"
