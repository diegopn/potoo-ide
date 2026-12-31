#!/usr/bin/env python3
"""Synchronize the Snap Store listing with the shared application metadata."""

import base64
import hashlib
import json
import os
from pathlib import Path
import re
import sys
import urllib.error
import urllib.parse
import urllib.request
import uuid

ROOT = Path(__file__).resolve().parents[2]
CATALOG = ROOT / "packaging/stores/listings.json"
API = "https://dashboard.snapcraft.io/dev/api"
PUBLIC_INFO = "https://api.snapcraft.io/v2/snaps/info/"


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def authorization(credentials):
    from pymacaroons import Macaroon
    from pymacaroons.exceptions import MacaroonException

    try:
        data = json.loads(base64.b64decode(credentials.strip(), validate=True))
        values = data["v"]
        root, discharge = values["r"], values["d"]
        if data["t"] != "u1-macaroon" or not all(
            isinstance(value, str) and re.fullmatch(r"[A-Za-z0-9_=-]+", value)
            for value in (root, discharge)
        ):
            raise ValueError
        bound = Macaroon.deserialize(root).prepare_for_request(
            Macaroon.deserialize(discharge)
        ).serialize()
        return f"Macaroon root={root}, discharge={bound}"
    except (ValueError, KeyError, TypeError, MacaroonException):
        raise ValueError("Expected credentials from snapcraft export-login") from None


def request(url, method="GET", data=None, headers=None):
    req = urllib.request.Request(url, data=data, headers=headers or {}, method=method)
    try:
        with urllib.request.build_opener(NoRedirect).open(req, timeout=60) as response:
            return response.read()
    except urllib.error.HTTPError as error:
        raise RuntimeError(f"Snap Store request failed with HTTP {error.code}") from None
    except (urllib.error.URLError, TimeoutError):
        raise RuntimeError("Snap Store request failed") from None


def multipart(assets):
    boundary = "potoo-" + uuid.uuid4().hex
    info = []
    parts = []
    for index, (kind, filename, content) in enumerate(assets):
        if not re.fullmatch(r"[A-Za-z0-9_.-]+", filename):
            raise ValueError("Invalid listing asset filename")
        key = f"asset{index}"
        info.append({"key": key, "type": kind, "filename": filename,
                     "hash": hashlib.sha256(content).hexdigest()})
        parts.append((f'--{boundary}\r\nContent-Disposition: form-data; name="{key}"; '
                      f'filename="{filename}"\r\nContent-Type: application/octet-stream\r\n\r\n').encode()
                     + content + b"\r\n")
    parts.insert(0, (f'--{boundary}\r\nContent-Disposition: form-data; name="info"\r\n\r\n'
                     + json.dumps(info) + "\r\n").encode())
    return b"".join(parts) + f"--{boundary}--\r\n".encode(), f"multipart/form-data; boundary={boundary}"


def sync(catalog, auth, send=request):
    headers = {"Authorization": auth, "Accept": "application/json"}

    def api(path, method="GET", body=None, content_type="application/json"):
        response = send(API + path, method, body, {**headers, "Content-Type": content_type})
        return json.loads(response) if method == "GET" and response else None

    name = "potoo-ide"
    info = json.loads(send(PUBLIC_INFO + name, headers={"Snap-Device-Series": "16"}))
    if (not isinstance(info, dict) or info.get("name") != name
            or not re.fullmatch(r"[A-Za-z0-9]+", info.get("snap-id", ""))):
        raise ValueError("Snap Store did not identify the expected snap")
    base = "/snaps/" + info["snap-id"]
    english = catalog["locales"]["en-us"]
    desired = {"title": catalog["name"], "summary": english["summary"],
               "description": english["description"], "keywords": english["keywords"][:7]}
    current = api(base + "/metadata")
    assets = api(base + "/binary-metadata")
    screenshots = [s for s in assets if s["type"] == "screenshot"]
    images = [("screenshot", Path(shot["path"]).name, (ROOT / shot["path"]).read_bytes())
              for shot in catalog["screenshots"]]
    hashes = [hashlib.sha256(content).hexdigest() for _, _, content in images]
    if [s["hash"] for s in screenshots] != hashes:
        preserved = []
        for asset in assets:
            if asset["type"] == "screenshot":
                continue
            url = urllib.parse.urlsplit(asset["url"])
            if url.scheme != "https" or not (url.hostname or "").endswith(".snapcraft.io"):
                raise ValueError("Cannot safely preserve an existing Snap Store asset")
            content = send(asset["url"])
            if hashlib.sha256(content).hexdigest() != asset["hash"]:
                raise ValueError("Existing Snap Store asset hash does not match")
            preserved.append((asset["type"], asset["filename"], content))
        body, content_type = multipart(preserved + images)
        api(base + "/binary-metadata", "PUT", body, content_type)
    if any(current.get(key) != value for key, value in desired.items()):
        api(base + "/metadata", "PUT", json.dumps(desired, ensure_ascii=False).encode())


def main():
    auth = authorization(os.environ.get("SNAPCRAFT_STORE_CREDENTIALS", ""))
    sync(json.loads(CATALOG.read_text()), auth)
    print("Snap Store listing synchronized.")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, RuntimeError, OSError) as error:
        sys.exit(str(error))
