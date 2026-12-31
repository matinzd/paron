#!/bin/sh
# Compare the results of builds with real-apps/expected.tsv. Each other result is an error: then the
# list has to change.
#
#   scripts/check-real-apps.sh <Linux or Mac> <file with lines of name, `builds` or `stops`, seconds, and the error>
set -eu

awk -F '\t' -v on="$1" '
    FNR == NR {
        if ($0 ~ /^#/) next
        expected[$1] = $2 == "stops on Linux" ? (on == "Linux" ? "stops" : "builds") : $2
        part[$1] = $4
        next
    }
    { count[$2]++ }
    !($1 in expected) { print "error: " $1 " " $2 ", and real-apps/expected.tsv does not have it"; changed = 1; next }
    $2 != expected[$1] {
        print "error: " $1 " " $2 ", but real-apps/expected.tsv says that it " expected[$1]; changed = 1; next
    }
    $2 == "stops" && !index($4, part[$1]) {
        print "error: " $1 " stops with another error than \"" part[$1] "\""; changed = 1
    }
    END { print count["builds"] + 0 " of " FNR " build"; exit changed }
' "$(dirname "$0")/../real-apps/expected.tsv" "$2"
