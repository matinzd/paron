#!/bin/bash
# Write one page about all apps that scripts/try-real-app.sh tried.
#
#   scripts/report-real-apps.sh <folder with a folder for each app>
#
# The folder gets `real-apps.html`, with the first screens. The table goes to the standard output.
set -eu

cd "$1"
echo '| App | Paron | Minutes | Starts | The first screen and the one of Xcode |'
echo '|---|---|---|---|---|'
for folder in *; do
    [ -d "$folder" ] || continue
    if [ ! -f "$folder/result.tsv" ]; then
        echo "| $folder | no result | | | |"
        continue
    fi
    IFS=$'\t' read -r _ result _ error <"$folder/result.tsv"
    minutes=$(awk -F '\t' '{ print int($3 / 60) }' "$folder/result.tsv")
    starts=
    [ "$result" = stops ] || starts=no
    [ ! -f "$folder/starts" ] || starts=yes
    screen=
    [ ! -f "$folder/screen" ] || screen=\`$(tr '|`\n' '   ' <"$folder/screen")\`
    echo "| $folder | $result${error:+: \`${error//[\`|]/ }\`} | $minutes | $starts | $screen |"
done
{
    echo '<!doctype html><meta charset="utf-8"><title>Real apps</title>'
    echo '<style>body{font:14px system-ui;display:flex;flex-wrap:wrap;gap:16px}figure{margin:0}img{height:480px;border:1px solid #888}</style>'
    for picture in ./*/*.png; do
        [ -f "$picture" ] || continue
        echo "<figure><img alt='' src='data:image/png;base64,$(base64 -w 0 "$picture")'><figcaption>$(basename "$(dirname "$picture")") $(basename "$picture" .png)</figcaption></figure>"
    done
} >real-apps.html
