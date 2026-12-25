#!/usr/bin/env bash
# Build an iOS target on Linux with Swift Build as the engine. See docs/SWIFT_BUILD.md.
#
#   scripts/swift-build-trial.sh <project or workspace> <target> <iphonesimulator or iphoneos> [SETTING=value...]
#
# SWIFT_BUILD      the folder that has swbuild, ../lib/paron/swift-build from the folder of paron if not set
# PLATFORMS        the folder that has iPhoneSimulator.platform and iPhoneOS.platform
# PARON            the paron to use, target/release/paron if not set
# OUT              the folder for everything this writes
# XCODE_VERSION    what the app says it was made with, as DTXcode and DTXcodeBuild: "2720 27B52"
set -euo pipefail

container=$(realpath "$1") target=$2 sdk=$3
shift 3
: "${PLATFORMS:?}"
if [ -n "${PARON_SKIP_SCRIPTS+set}" ]; then
    echo "PARON_SKIP_SCRIPTS is set, but Swift Build runs the scripts of a project" >&2
    exit 1
fi
root=$(cd "$(dirname "$0")/.." && pwd)
paron=$(realpath "${PARON:-$root/target/release/paron}")
SWIFT_BUILD=$(realpath "${SWIFT_BUILD:-$(dirname "$paron")/../lib/paron/swift-build}")
out=$(realpath -m "${OUT:-$root/build/swift-build/$target}")
"$paron" tools "$out/tools"

platform=iPhoneOS triple=arm64-apple-ios17.0
[ "$sdk" = iphonesimulator ] && platform=iPhoneSimulator triple=$triple-simulator
clang -target "$triple" -isysroot "$PLATFORMS/$platform.platform/Developer/SDKs/$platform.sdk" \
    -c "$root/crates/paron/src/swift/availability.c" -o "$out/availability-$sdk.o"

"$paron" pif "$container" --packages "$out/SourcePackages" > "$out/project.pif"
python3 - "$out" "$target" "$sdk" "${XCODE_VERSION:-}" "$@" <<'PY'
import glob, json, os, shlex, sys

out, target, sdk, xcode, *settings = sys.argv[1:]
objects = json.load(open(f"{out}/project.pif"))

# What Paron gives the Swift compiler on Linux: see docs/SWIFT.md.
caches = os.environ.get("XDG_CACHE_HOME") or os.path.expanduser("~/.cache")
# A name with a dot is of one that is not finished.
made = [it for it in glob.glob(f"{glob.escape(caches)}/paron/swift/*/resources") if "." not in it.split("/")[-2]]
swift = max(made, key=os.path.getmtime, default=None)
if swift is None:
    sys.exit("build an app with Swift with Paron first: it prepares the macros and the resources")
macros = " ".join(f"-load-plugin-library {shlex.quote(it)}" for it in sorted(glob.glob(f"{glob.escape(swift)}/../*.so")))
table = {
    "ARCHS": "arm64",
    "ONLY_ACTIVE_ARCH": "YES",
    "CODE_SIGNING_ALLOWED": "NO",
    "OTHER_LDFLAGS": "$(inherited) " + shlex.quote(f"{out}/availability-{sdk}.o"),
    "SWIFT_RESOURCE_DIR": swift,
    "OTHER_SWIFT_FLAGS": f"$(inherited) {macros} -Xfrontend -enable-cross-import-overlays",
    "TOOLCHAINS": "paron.tools $(inherited)",
    # This needs sandbox-exec, which only a Mac has.
    "DISABLE_TASK_SANDBOXING": "YES",
    # Nothing takes the place of these tools yet.
    "LM_SKIP_METADATA_EXTRACTION": "YES",
    "GENERATE_INTERMEDIATE_TEXT_BASED_STUBS": "NO",
    "ASSETCATALOG_COMPILER_GENERATE_ASSET_SYMBOLS": "NO",
}
if xcode:
    table["XCODE_VERSION_ACTUAL"], table["XCODE_PRODUCT_BUILD_VERSION"] = xcode.split()
table.update(setting.split("=", 1) for setting in settings)
parameters = {
    "action": "build",
    "configurationName": "Debug",
    "activeArchitecture": "arm64",
    "activeRunDestination": {
        "platform": sdk,
        "sdk": sdk,
        "targetArchitecture": "arm64",
        "supportedArchitectures": ["arm64"],
        "disableOnlyActiveArch": False,
    },
    "overrides": {"commandLine": {"table": table}},
}
targets = (item["contents"] for item in objects if item["type"] == "target")
guids = [it["guid"] for it in targets if it["name"] == target]
if len(guids) != 1:
    sys.exit(f"there are {len(guids)} targets with the name {target}")
guid = guids[0]
request = {
    "parameters": parameters,
    "configuredTargets": [{"guid": guid, "parameters": parameters}],
    "useParallelTargets": True,
    # As the schemes of Xcode do, unless they are told not to.
    "useImplicitDependencies": True,
    "dependencyScope": "workspace",
    "useDryRun": False,
    "continueBuildingAfterErrors": False,
    "hideShellScriptEnvironment": True,
    "showNonLoggedProgress": True,
    "buildCommand": {"command": "build", "style": "buildOnly", "skipDependencies": False},
    "enableIndexBuildArena": False,
    "useLegacyBuildLocations": False,
}
json.dump(request, open(f"{out}/request.json", "w"))
PY

# The libraries that Swift Build runs with, wherever the toolchain is.
libraries=$(swiftc -print-target-info | python3 -c 'import json, sys; print(":".join(json.load(sys.stdin)["paths"]["runtimeLibraryPaths"]))')

code=0
# clang looks for the linker in COMPILER_PATH before the folder that it is in.
LD_LIBRARY_PATH=$libraries${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH} \
EXTERNAL_TOOLCHAINS_DIR=$out/tools COMPILER_PATH=$out/tools/Paron.xctoolchain/usr/bin \
XCODE_EXTRA_PLATFORM_FOLDERS=$PLATFORMS "$SWIFT_BUILD/swbuild" build "$out/project.pif" \
    --target "$target" --derivedDataPath "$out" --buildRequestFile "$out/request.json" \
    > "$out/log.jsonl" 2>&1 || code=$?
python3 - "$out/log.jsonl" <<'PY'
import json, sys

seen = set()
for line in open(sys.argv[1], errors="replace"):
    event = {}
    if line.startswith("{"):
        event = json.loads(line)
    elif line.startswith("error"):
        event = {"kind": "error", "message": line.strip()}
    if event.get("kind") in ("error", "warning"):
        text = f"{event['kind']}: {event.get('location', {}).get('path', '')} {event['message']}"
        if text not in seen:
            print(text)
        seen.add(text)
PY
[ "$code" = 0 ] && echo "products: $out/Products/Debug-$sdk"
exit "$code"
