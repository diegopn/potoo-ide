#!/usr/bin/env python3
"""Keep the Snap Store summary and description aligned with AppStream."""
import argparse
import json
from pathlib import Path
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parents[2]
component = ET.parse(root / "data/io.github.diegopn.potooide.metainfo.xml").getroot()
description = []
for element in component.find("description"):
    if element.tag == "p" and not element.attrib:
        description.append(element.text.strip())
    elif element.tag == "ul":
        description.append("\n".join(
            "- " + item.text.strip() for item in element if not item.attrib
        ))
metadata = (
    "summary: " + json.dumps(component.findtext("summary"), ensure_ascii=False) + "\n"
    "description: |\n"
    + "\n".join("  " + line if line else "" for line in "\n\n".join(description).splitlines())
    + "\n"
)
parser = argparse.ArgumentParser()
parser.add_argument("--check", action="store_true")
parser.add_argument("--description", action="store_true")
parser.add_argument("--summary", action="store_true")
args = parser.parse_args()
if args.summary:
    print(component.findtext("summary"))
    raise SystemExit
plain = "\n\n".join(description)
if args.description:
    print(plain)
    raise SystemExit

def update_block(path, start, end, content):
    original = path.read_text()
    before, rest = original.split(start, 1)
    _, after = rest.split(end, 1)
    updated = before + start + content + end + after
    if args.check:
        if original != updated:
            raise SystemExit(f"{path.relative_to(root)} differs from AppStream; run sync-metadata.py")
    else:
        path.write_text(updated)

update_block(root / "snap/snapcraft.yaml", "# BEGIN APPSTREAM METADATA\n",
             "# END APPSTREAM METADATA", metadata)
update_block(root / "packaging/linux/potoo-ide.spec", "# BEGIN APPSTREAM DESCRIPTION\n",
             "# END APPSTREAM DESCRIPTION", plain + "\n")
urls = {element.get("type"): element.text for element in component.findall("url")}
values = {
    "PotooName": component.findtext("name"),
    "PotooSummary": component.findtext("summary"),
    "PotooHomepage": urls["homepage"],
    "PotooIssues": urls["bugtracker"],
    "PotooRepository": urls["vcs-browser"],
}
include = "".join(f'#define {key} {json.dumps(value, ensure_ascii=False)}\n'
                  for key, value in values.items())
path = root / "packaging/windows/potoo-metadata.iss"
if args.check:
    if not path.exists() or path.read_text() != include:
        raise SystemExit("Windows metadata differs from AppStream; run sync-metadata.py")
else:
    path.write_text(include)

if args.check:
    snap = (root / "snap/snapcraft.yaml").read_text()
    spec = (root / "packaging/linux/potoo-ide.spec").read_text()
    for key, kind in (("source-code", "vcs-browser"), ("issues", "bugtracker"),
                      ("contact", "contact"), ("donation", "donation")):
        if f"{key}: {urls[kind]}\n" not in snap:
            raise SystemExit(f"Snap {key} differs from AppStream")
    if f"  - {urls['homepage']}\n" not in snap or f"  - {urls['help']}\n" not in snap:
        raise SystemExit("Snap website links differ from AppStream")
    if f"Summary:        {component.findtext('summary')}\n" not in spec:
        raise SystemExit("RPM summary differs from AppStream")
    if f"URL:            {urls['homepage']}\n" not in spec:
        raise SystemExit("RPM URL differs from AppStream")
    icon = f"data/icons/hicolor/scalable/apps/{component.findtext('id')}.svg"
    if f"icon: {icon}\n" not in snap or not (root / icon).is_file():
        raise SystemExit("Package icon differs from AppStream ID")
