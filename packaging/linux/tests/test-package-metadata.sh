#!/usr/bin/env bash
set -euo pipefail
python3 packaging/linux/sync-metadata.py --check
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
printf '#!/bin/sh\nexit 0\n' > "$work/program"
packaging/linux/stage-app.sh "$work/usr" "$work/program"
test -x "$work/usr/bin/potoo-ide"
test -s "$work/usr/share/metainfo/io.github.diegopn.potooide.metainfo.xml"
test -s "$work/usr/share/icons/hicolor/scalable/apps/io.github.diegopn.potooide.svg"
test -s "$work/usr/share/potoo-ide/fonts/InterVariable.ttf"
python3 - <<'PY'
from pathlib import Path
import struct
import xml.etree.ElementTree as ET

component = ET.parse("data/io.github.diegopn.potooide.metainfo.xml").getroot()
for image in component.findall("./screenshots/screenshot/image"):
    path = Path("data/screenshots") / image.text.rsplit("/", 1)[-1]
    with path.open("rb") as stream:
        header = stream.read(24)
    assert header[:8] == b"\x89PNG\r\n\x1a\n", path
    assert struct.unpack(">II", header[16:24]) == (
        int(image.get("width")), int(image.get("height"))
    ), path
PY
