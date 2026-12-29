#!/usr/bin/env bash
set -euo pipefail
prefix=${1:?Usage: stage-app.sh PREFIX EXECUTABLE}
binary=${2:?Usage: stage-app.sh PREFIX EXECUTABLE}
id=io.github.diegopn.potooide
install -Dm755 "$binary" "$prefix/bin/potoo-ide"
install -Dm644 "data/$id.desktop" "$prefix/share/applications/$id.desktop"
install -Dm644 "data/$id.metainfo.xml" "$prefix/share/metainfo/$id.metainfo.xml"
install -Dm644 "data/icons/hicolor/scalable/apps/$id.svg" "$prefix/share/icons/hicolor/scalable/apps/$id.svg"
for icon in data/icons/hicolor/scalable/actions/*.svg; do
    install -Dm644 "$icon" "$prefix/share/icons/hicolor/scalable/actions/${icon##*/}"
done
for font in data/fonts/*; do
    install -Dm644 "$font" "$prefix/share/potoo-ide/fonts/${font##*/}"
done
install -Dm644 LICENSE "$prefix/share/licenses/potoo-ide/LICENSE"
