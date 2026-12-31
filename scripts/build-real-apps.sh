#!/bin/bash
# Build the apps of others in the folder real-apps on Linux, and say which ones changed.
#
#   scripts/build-real-apps.sh <folder for the results> [<name>...]
#
# This runs the scripts of these projects, and of all their packages. So each app gets a container of
# its own, without a folder or a key of this computer, and without a way to this computer or its
# network. Use a Docker that has nothing else in it, and name it in DOCKER_CONTEXT. docs/SWIFT_BUILD.md
# says how to make one, with the SDK in the volume `sdk`.
#
# The folder gets the logs and the app of each name, and `results.tsv`. real-apps/expected.tsv says
# which apps build, and with which error the others stop. Each other result is an error: then the list
# has to change.
set -eu

: "${DOCKER_CONTEXT:?the Docker for the apps, such as colima-paron-apps}"
export DOCKER_CONTEXT
mkdir -p "${1:?usage: scripts/build-real-apps.sh <folder for the results> [<name>...]}"
out=$(cd "$1" && pwd)
shift
cd "$(dirname "$0")/.."
# shellcheck disable=SC2046 # One argument for each app.
[ $# -gt 0 ] || set -- $(grep -v '^#' real-apps/expected.tsv | cut -f1)
for name in "$@"; do
    [ -f "real-apps/$name.sh" ] || {
        echo "error: there is no app $name in real-apps" >&2
        exit 1
    }
done

docker volume inspect sdk >/dev/null
[ -n "${PARON_IMAGE:-}" ] || docker build -q -f docker/Dockerfile.linux-build -t paron-linux . >/dev/null
docker build -q -f docker/Dockerfile.linux-build --target tools -t paron-linux-tools . >/dev/null
docker build -q -f real-apps/Dockerfile --build-arg PARON="${PARON_IMAGE:-paron-linux}" \
    --build-arg SWIFT_BUILD="$(sed -n 's/^version=//p' scripts/build-swift-build.sh)" \
    -t paron-real-apps . >/dev/null

# A virtual machine passes these addresses on to programs that listen only on this computer, and to the
# network at home. INPUT is for the machine of Docker itself. Only its servers for names are open.
network=paron-real-apps
docker network inspect $network >/dev/null 2>&1 ||
    docker network create -o com.docker.network.bridge.name=$network $network >/dev/null
docker run --rm --network host --cap-add NET_ADMIN paron-real-apps sh -euc '
    rule() { iptables -C "$@" 2>/dev/null || iptables -I "$@"; }
    rule INPUT -i "$0" -j REJECT
    for addresses in 10.0.0.0/8 100.64.0.0/10 169.254.0.0/16 172.16.0.0/12 192.168.0.0/16; do
        rule DOCKER-USER -i "$0" -d "$addresses" -j REJECT
    done
    for server in $(sed -n "s/^nameserver \([0-9.]*\)$/\1/p" /etc/resolv.conf); do
        for kind in udp tcp; do
            rule INPUT -i "$0" -d "$server" -p $kind --dport 53 -j ACCEPT
            rule DOCKER-USER -i "$0" -d "$server" -p $kind --dport 53 -j ACCEPT
        done
    done' $network

container=paron-real-app
trap 'docker rm -f $container >/dev/null 2>&1 || true' EXIT
trap 'exit 1' INT TERM
echo "Paron ${PARON_IMAGE:-$(git describe --always --dirty)}" | tee "$out/paron.txt"
: >"$out/results.tsv"
for name in "$@"; do
    docker rm -f $container >/dev/null 2>&1 || true
    # They send files to accounts of the authors.
    docker run -d --init --name $container --network $network --memory 7g --memory-swap 7g --pids-limit 4096 \
        --add-host upload.bugsnag.com:127.0.0.1 \
        --add-host firebasecrashlyticssymbols.googleapis.com:127.0.0.1 \
        -v sdk:/root/.local/share/paron:ro paron-real-apps sleep infinity >/dev/null
    free=$(docker exec $container df --output=avail -m / | tail -n 1)
    if [ "$free" -lt 12000 ]; then
        echo "error: only $free MB are free for $name" >&2
        exit 1
    fi
    docker exec $container mkdir -p /paron /out
    COPYFILE_DISABLE=1 tar -cf - real-apps scripts/build-real-app.sh | docker exec -i $container tar -xf - -C /paron
    start=$(date +%s)
    # When this stops, the container goes, and with it each process that a script left.
    error=$(docker exec $container timeout -k 20 6000 /paron/scripts/build-real-app.sh "$name" /out 2>&1 </dev/null) &&
        result=builds || result=stops
    seconds=$(($(date +%s) - start))
    [ $seconds -lt 6000 ] || error="it took too long"
    # An app can put a link in the place of a file. So read them there, and write plain files here.
    rm -rf "${out:?}/$name"
    mkdir "$out/$name"
    for file in prepare.log build.log app.tar; do
        docker exec $container timeout 300 head -c 4G "/out/$file" >"$out/$name/$file" 2>/dev/null ||
            rm "$out/$name/$file"
    done
    ! grep -qa 'No space left on device' "$out/$name"/*.log || {
        echo "error: the disk was full at $name" >&2
        exit 1
    }
    error=$(echo "$error" | tail -n 1 | tr '\t' ' ' | LC_ALL=C tr -d '\000-\010\013-\037\177' | cut -c1-300)
    printf '%s\t%s\t%s\t%s\n' "$name" "$result" $seconds "$error" | tee -a "$out/results.tsv"
done

awk -F '\t' '
    FNR == NR { if ($0 !~ /^#/) { expected[$1] = $2; part[$1] = $4 }; next }
    { count[$2]++ }
    !($1 in expected) { print "error: " $1 " " $2 ", and real-apps/expected.tsv does not have it"; changed = 1; next }
    $2 != expected[$1] {
        print "error: " $1 " " $2 ", but real-apps/expected.tsv says that it " expected[$1]; changed = 1; next
    }
    $2 == "stops" && !index($4, part[$1]) {
        print "error: " $1 " stops with another error than \"" part[$1] "\""; changed = 1
    }
    END { print count["builds"] + 0 " of " FNR " build"; exit changed }
' real-apps/expected.tsv "$out/results.tsv"
