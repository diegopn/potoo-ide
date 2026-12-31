#!/usr/bin/env python3
"""Read the shared store listings from the application's AppStream metadata."""

import json
from pathlib import Path
from urllib.parse import urlsplit
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
APPSTREAM = ROOT / "data/io.github.diegopn.potooide.metainfo.xml"
OUTPUT = ROOT / "packaging/stores/listings.json"
MARKDOWN = ROOT / "packaging/stores/LISTINGS.md"
LANG = "{http://www.w3.org/XML/1998/namespace}lang"
LOCALES = {
    "en-us": "", "pt-br": "pt", "es-es": "es", "ar-sa": "ar",
    "de-de": "de", "el-gr": "el", "fr-fr": "fr", "ru-ru": "ru",
}
LANGUAGE_NAMES = {
    "en-us": "English", "pt-br": "Português (Brasil)", "es-es": "Español",
    "ar-sa": "العربية", "de-de": "Deutsch", "el-gr": "Ελληνικά",
    "fr-fr": "Français", "ru-ru": "Русский",
}


def localized(elements, language):
    matches = [element.text.strip() for element in elements if element.get(LANG, "") == language]
    if len(matches) != 1 or not matches[0]:
        raise ValueError(f"Expected one nonempty {language or 'English'} translation")
    return matches[0]


def read_listings():
    component = ET.parse(APPSTREAM).getroot()
    description = component.find("description")
    listings = {}
    for locale, language in LOCALES.items():
        paragraphs = []
        pending = []
        for element in description:
            if element.tag == "p":
                pending.append(element)
                if len(pending) == len(LOCALES):
                    paragraphs.append(localized(pending, language))
                    pending = []
            elif element.tag == "ul" and not pending:
                items = list(element)
                if len(items) % len(LOCALES):
                    raise ValueError("Incomplete description list translations")
                paragraphs.append("\n".join(
                    "- " + localized(items[i:i + len(LOCALES)], language)
                    for i in range(0, len(items), len(LOCALES))
                ))
            else:
                raise ValueError("Unsupported description structure")
        if pending:
            raise ValueError("Incomplete description translations")
        keywords = [item.text.strip() for item in component.findall("./keywords/keyword")
                    if item.get(LANG, "") == language]
        if len(keywords) < 7 or len(set(keywords)) != len(keywords):
            raise ValueError(f"Expected at least seven distinct keywords for {locale}")
        listings[locale] = {
            "summary": localized(component.findall("summary"), language),
            "description": "\n\n".join(paragraphs),
            "keywords": keywords,
        }
    screenshots = []
    for shot in component.findall("./screenshots/screenshot"):
        url = shot.findtext("image")
        name = Path(urlsplit(url).path).name
        path = Path("data/screenshots") / name
        if not (ROOT / path).is_file() or name in {Path(s["path"]).name for s in screenshots}:
            raise ValueError(f"Missing or duplicate screenshot: {name}")
        screenshots.append({"path": path.as_posix(), "url": url, "captions": {
            locale: localized(shot.findall("caption"), language)
            for locale, language in LOCALES.items()
        }})
    if not 1 <= len(screenshots) <= 5 or component.find("./screenshots/screenshot").get("type") != "default":
        raise ValueError("Expected one to five screenshots, with the default first")
    return {"name": component.findtext("name"), "locales": listings, "screenshots": screenshots}


def render_json(listings):
    return json.dumps(listings, ensure_ascii=False, indent=2) + "\n"


def render_markdown(listings):
    sections = ["# Potoo IDE store listings", "Generated from AppStream. Edit the source metadata to update these listings."]
    for locale, name in LANGUAGE_NAMES.items():
        entry = listings["locales"][locale]
        sections.extend([
            f"## {name}", f"**{entry['summary']}**", entry["description"],
            " · ".join(entry["keywords"]),
            "\n".join(f"- [{shot['captions'][locale]}](../../{shot['path']})"
                      for shot in listings["screenshots"]),
        ])
    return "\n\n".join(sections) + "\n"
