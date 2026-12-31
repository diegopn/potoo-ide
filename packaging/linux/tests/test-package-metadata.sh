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
import re
import struct
import tomllib
import xml.etree.ElementTree as ET

component = ET.parse("data/io.github.diegopn.potooide.metainfo.xml").getroot()
manifest = tomllib.loads(Path("Cargo.toml").read_text())["package"]
lock = tomllib.loads(Path("Cargo.lock").read_text())
versions = [package["version"] for package in lock["package"] if package["name"] == manifest["name"]]
assert versions == [manifest["version"]], versions
assert component.find("./releases/release").get("version") == manifest["version"]
installer = Path("packaging/windows/PotooIDE.iss").read_text()
assert re.search(r'#define AppVersion "' + re.escape(manifest["version"]) + r'"', installer)
snap = Path("snap/snapcraft.yaml").read_text()
application = Path("src/main.rs").read_text()
app_id = re.search(r'\.application_id\("([^"]+)"\)', application).group(1)
slots = snap.split("\nslots:\n", 1)[1].split("\napps:\n", 1)[0]
slot = re.search(
    r"^  (dbus-[\w-]+):\n    interface: dbus\n    bus: session\n    name: "
    + re.escape(app_id) + r"$", slots, re.MULTILINE
)
assert slot, "Snap must declare the GTK application ID on the session bus"
app = snap.split("\napps:\n", 1)[1].split("\nparts:\n", 1)[0]
assert re.search(r"^    slots: \[" + re.escape(slot.group(1)) + r"\]$", app, re.MULTILINE), \
    "Snap application must use its D-Bus slot"
for image in component.findall("./screenshots/screenshot/image"):
    path = Path("data/screenshots") / image.text.rsplit("/", 1)[-1]
    with path.open("rb") as stream:
        header = stream.read(24)
    assert header[:8] == b"\x89PNG\r\n\x1a\n", path
    assert struct.unpack(">II", header[16:24]) == (
        int(image.get("width")), int(image.get("height"))
    ), path
PY
