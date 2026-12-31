#!/usr/bin/env python3
"""Keep package, store and README metadata aligned with AppStream."""
import argparse
import json
from html import escape
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "packaging/stores"))
from listings import LOCALES, MARKDOWN, OUTPUT, read_listings, render_json, render_markdown

component = ET.parse(root / "data/io.github.diegopn.potooide.metainfo.xml").getroot()
listings = read_listings()
english = listings["locales"]["en-us"]
plain = english["description"]
metadata = (
    "summary: " + json.dumps(english["summary"], ensure_ascii=False) + "\n"
    + "description: |\n"
    + "\n".join("  " + line if line else "" for line in plain.splitlines())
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

manifest = root / "Cargo.toml"
original = manifest.read_text()
updated, count = re.subn(r'(?m)^description = ".*"$',
                         "description = " + json.dumps(english["summary"], ensure_ascii=False),
                         original, count=1)
if count != 1:
    raise SystemExit("Cargo package description not found")
if args.check:
    if original != updated:
        raise SystemExit("Cargo description differs from AppStream; run sync-metadata.py")
else:
    manifest.write_text(updated)

update_block(root / "snap/snapcraft.yaml", "# BEGIN APPSTREAM METADATA\n",
             "# END APPSTREAM METADATA", metadata)
spec_path = root / "packaging/linux/potoo-ide.spec"
spec = spec_path.read_text()
updated_spec, count = re.subn(r"^Summary:.*$", "Summary:        " + english["summary"], spec,
                              count=1, flags=re.MULTILINE)
if count != 1:
    raise SystemExit("RPM summary field not found")
if args.check:
    if spec != updated_spec:
        raise SystemExit("RPM summary differs from AppStream")
else:
    spec_path.write_text(updated_spec)
update_block(root / "packaging/linux/potoo-ide.spec", "# BEGIN APPSTREAM DESCRIPTION\n",
             "# END APPSTREAM DESCRIPTION", plain + "\n")
desktop = [f"Name={listings['name']}"]
for locale, language in LOCALES.items():
    suffix = f"[{language}]" if language else ""
    entry = listings["locales"][locale]
    desktop.append(f"Comment{suffix}={entry['summary']}")
    desktop.append(f"Keywords{suffix}=" + ";".join(entry["keywords"]) + ";")
update_block(root / "data/io.github.diegopn.potooide.desktop", "# BEGIN APPSTREAM METADATA\n",
             "# END APPSTREAM METADATA", "\n".join(desktop) + "\n")

catalog_json = render_json(listings)
catalog_markdown = render_markdown(listings)
if args.check:
    if not OUTPUT.exists() or OUTPUT.read_text() != catalog_json:
        raise SystemExit("Store listings differ from AppStream; run sync-metadata.py")
    if not MARKDOWN.exists() or MARKDOWN.read_text() != catalog_markdown:
        raise SystemExit("Readable store listings differ from AppStream; run sync-metadata.py")
else:
    OUTPUT.write_text(catalog_json)
    MARKDOWN.write_text(catalog_markdown)

readme = root / "README.md"
summary = f'<p align="center">{escape(english["summary"])}</p>\n'
update_block(readme, "<!-- BEGIN STORE SUMMARY -->\n", "<!-- END STORE SUMMARY -->", summary)
gallery = "<details>\n<summary>Application screenshots</summary>\n\n"
for shot in listings["screenshots"]:
    caption = escape(shot["captions"]["en-us"], quote=True)
    gallery += f'<p><img src="{shot["path"]}" alt="{caption}" width="640"></p>\n'
    gallery += f"<p>{caption}</p>\n\n"
gallery += "</details>\n"
update_block(readme, "<!-- BEGIN STORE DESCRIPTION -->\n", "<!-- END STORE DESCRIPTION -->",
             plain + "\n\n" + gallery)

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
    if f"title: {listings['name']}\n" not in snap:
        raise SystemExit("Snap title differs from AppStream")
    if f"<h1 align=\"center\">{listings['name']}</h1>" not in readme.read_text():
        raise SystemExit("README title differs from AppStream")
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
