"""Submit the signed, versioned Windows installers to Microsoft Store."""

import json
import os
from pathlib import Path
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

API = "https://api.store.microsoft.com"
ROOT = Path(__file__).resolve().parents[2]


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def request(url, method="GET", data=None, headers=None):
    req = urllib.request.Request(url, data=data, headers=headers or {}, method=method)
    try:
        with urllib.request.build_opener(NoRedirect).open(req, timeout=60) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        raise RuntimeError(f"Store request failed with HTTP {error.code}") from None
    except (urllib.error.URLError, TimeoutError, ValueError):
        raise RuntimeError("Store request failed or returned invalid JSON") from None


def required(name):
    value = os.environ.get(name, "").strip()
    if not value:
        raise ValueError(f"Missing {name}")
    return value


def upload_asset(asset, content):
    url = urllib.parse.urlsplit(asset["primaryAssetUploadUrl"])
    if (asset.get("httpMethod") != "PUT" or url.scheme != "https"
            or not (url.hostname or "").endswith(".blob.core.windows.net")
            or url.username or url.password or url.port not in (None, 443)):
        raise ValueError("Invalid Store asset upload target")
    headers = {key: value for key, value in asset.get("httpHeaders", {}).items() if value}
    headers.setdefault("Content-Type", "image/png")
    headers.setdefault("x-ms-blob-type", "BlockBlob")
    req = urllib.request.Request(url.geturl(), data=content, headers=headers, method="PUT")
    try:
        with urllib.request.build_opener(NoRedirect).open(req, timeout=60):
            pass
    except urllib.error.HTTPError as error:
        raise RuntimeError(f"Store asset upload failed with HTTP {error.code}") from None
    except (urllib.error.URLError, TimeoutError):
        raise RuntimeError("Store asset upload failed") from None


def sync_listings(call, base, catalog, upload=upload_asset):
    locales = catalog["locales"]
    listings = call("GET", base + "/metadata/listings")["listings"]
    if {listing["language"].lower() for listing in listings} != set(locales):
        raise ValueError("Create exactly the shared listing languages in Partner Center first")
    query = urllib.parse.urlencode({"languages": ",".join(locales)})
    assets = call("GET", base + "/listings/assets?" + query)["listingAssets"]
    logos = {}
    for item in assets:
        language = item["language"].lower()
        logos[language] = [{"id": logo["id"], "assetUrl": logo["assetUrl"]}
                           for logo in item.get("storeLogos", [])]
    if any(not logos.get(language) for language in locales):
        raise ValueError("Add Store logos for each listing language in Partner Center first")
    images = [(ROOT / shot["path"]).read_bytes() for shot in catalog["screenshots"]]
    if not 1 <= len(images) <= 10:
        raise ValueError("Invalid Store screenshot count")
    for language, listing in locales.items():
        call("PATCH", base + "/metadata", {"listings": {
            "language": language, "description": listing["description"],
            "shortDescription": listing["summary"], "searchTerms": listing["keywords"][:7],
        }})
        result = call("POST", base + "/listings/assets/create", {
            "language": language, "createAssetRequest": {"Screenshot": len(images), "Logo": 0},
        })["listingAssets"]
        screenshots = result["screenshots"]
        if result["language"].lower() != language or len(screenshots) != len(images):
            raise ValueError("Store returned unexpected screenshot uploads")
        for asset, content in zip(screenshots, images):
            upload(asset, content)
        call("PUT", base + "/listings/assets/commit", {"listingAssets": {
            "language": language, "storeLogos": logos[language],
            "screenshots": [{"id": asset["id"], "assetUrl": asset["primaryAssetUploadUrl"]}
                            for asset in screenshots],
        }})


def package_updates(packages, repository, tag):
    if not re.fullmatch(r"[\w.-]+/[\w.-]+", repository):
        raise ValueError("Invalid repository")
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag):
        raise ValueError("Invalid release tag")
    updates = {}
    for package in packages:
        architectures = package.get("architectures", [])
        if architectures not in (["X64"], ["Arm64"]):
            raise ValueError("Expected one X64 or Arm64 architecture per package")
        arch = architectures[0]
        package_id = package.get("packageId", "")
        if (arch in updates or not re.fullmatch(r"[A-Za-z0-9_-]+", package_id)
                or package.get("packageType", "").lower() != "exe"):
            raise ValueError("Invalid or duplicate Store package")
        suffix = "x64" if arch == "X64" else "arm64"
        old_url = package.get("packageUrl", "")
        prefix = f"https://github.com/{repository}/releases/download/"
        old = re.fullmatch(
            re.escape(prefix) + rf"v(\d+\.\d+\.\d+)/Potoo-IDE-\1-windows-{suffix}-setup\.exe",
            old_url,
        )
        if not old:
            raise ValueError("Existing Store package does not match this repository and architecture")
        if tuple(map(int, old[1].split("."))) > tuple(map(int, tag[1:].split("."))):
            raise ValueError("Refusing to replace a newer Store package")
        version = tag[1:]
        url = f"{prefix}{tag}/Potoo-IDE-{version}-windows-{suffix}-setup.exe"
        updates[arch] = (package_id, url)
    if set(updates) != {"X64", "Arm64"}:
        raise ValueError("The Store listing must contain both X64 and Arm64 EXE packages")
    return updates


def publish(call, product, repository, tag, sleep=time.sleep, catalog=None, upload=upload_asset):
    base = f"/submission/v1/product/{product}"
    status = call("GET", base + "/status")
    if status.get("ongoingSubmissionId") or not status.get("isReady"):
        raise RuntimeError("Store has an active submission or an unready draft")
    packages = call("GET", base + "/packages")["packages"]
    updates = package_updates(packages, repository, tag)
    if catalog is not None:
        sync_listings(call, base, catalog, upload)
    for package_id, url in updates.values():
        call("PATCH", base + "/packages/" + package_id, {
            "packageUrl": url,
            "isSilentInstall": False,
            "installerParameters": "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART",
            "genericDocUrl": f"https://github.com/{repository}/blob/{tag}/packaging/windows/installer-exit-codes.md",
        })
    call("POST", base + "/packages/commit")
    for _ in range(60):
        status = call("GET", base + "/status")
        if status.get("ongoingSubmissionId"):
            raise RuntimeError("Another Store submission is active")
        if status.get("isReady"):
            break
        sleep(10)
    else:
        raise RuntimeError("Store package validation timed out")
    result = call("POST", base + "/submit")
    submission = result.get("submissionId")
    if not submission or not re.fullmatch(r"[A-Za-z0-9_-]+", submission):
        raise RuntimeError("Store did not return a submission ID")
    print(f"Store submission {submission} created.", flush=True)
    status = call("GET", base + f"/submission/{submission}/status")
    if status.get("hasFailed") or status.get("publishingStatus") not in ("INPROGRESS", "PUBLISHED"):
        raise RuntimeError(f"Store submission {submission} failed")
    print(f"Store submission {submission} created. Status: {status.get('publishingStatus', 'UNKNOWN')}")


def main():
    product = str(uuid.UUID(required("STORE_PRODUCT_ID")))
    tenant = str(uuid.UUID(required("STORE_TENANT_ID")))
    client = str(uuid.UUID(required("STORE_CLIENT_ID")))
    secret = required("STORE_CLIENT_SECRET")
    seller = required("STORE_SELLER_ID")
    if not seller.isdigit():
        raise ValueError("Invalid Store seller ID")
    repository = required("GITHUB_REPOSITORY")
    tag = required("RELEASE_TAG")
    token = request(
        f"https://login.microsoftonline.com/{tenant}/oauth2/v2.0/token", "POST",
        urllib.parse.urlencode({
            "grant_type": "client_credentials", "client_id": client,
            "client_secret": secret, "scope": API + "/.default",
        }).encode(),
        {"Content-Type": "application/x-www-form-urlencoded"},
    )["access_token"]
    headers = {"Authorization": f"Bearer {token}", "X-Seller-Account-Id": seller,
               "Content-Type": "application/json"}

    def call(method, path, body=None):
        result = request(API + path, method, json.dumps(body).encode() if body is not None else None, headers)
        if not result.get("isSuccess"):
            codes = [error.get("code", "unknown") for error in result.get("errors", [])]
            raise RuntimeError(f"Store {method} failed: {codes}")
        return result["responseData"]

    catalog = json.loads((ROOT / "packaging/stores/listings.json").read_text())
    publish(call, product, repository, tag, catalog=catalog)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, RuntimeError, KeyError) as error:
        sys.exit(str(error))
