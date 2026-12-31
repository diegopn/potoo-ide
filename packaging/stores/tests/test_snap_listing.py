import base64
from email import policy
from email.parser import BytesParser
import hashlib
import json
from pathlib import Path
import sys
import unittest

from pymacaroons import Macaroon

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import publish_snap_listing as snap


class SnapListingTests(unittest.TestCase):
    def test_authorization_binds_the_discharge_to_the_root(self):
        root = Macaroon(location="store", identifier="root", key="root-key")
        discharge = Macaroon(location="login", identifier="discharge", key="discharge-key")
        credentials = base64.b64encode(json.dumps({
            "t": "u1-macaroon", "v": {"r": root.serialize(), "d": discharge.serialize()},
        }).encode()).decode()
        header = snap.authorization(credentials)
        self.assertEqual(header, f"Macaroon root={root.serialize()}, "
                         f"discharge={root.prepare_for_request(discharge).serialize()}")
        self.assertNotIn(f"discharge={discharge.serialize()}", header)
        for invalid in ("", "invalid", base64.b64encode(b'{"t":"other"}').decode()):
            with self.assertRaises(ValueError):
                snap.authorization(invalid)

    def test_sync_preserves_icon_and_uses_shared_text_and_images(self):
        catalog = json.loads(snap.CATALOG.read_text())
        icon = b"existing icon"
        calls = []

        def send(url, method="GET", data=None, headers=None):
            calls.append((url, method, data, headers))
            if url == "https://assets.snapcraft.io/icon.png":
                self.assertIsNone(headers)
                return icon
            if url == "https://api.snapcraft.io/v2/snaps/info/potoo-ide":
                self.assertEqual(headers, {"Snap-Device-Series": "16"})
                return json.dumps({"name": "potoo-ide", "snap-id": "abc123"}).encode()
            if url.endswith("/binary-metadata") and method == "GET":
                return json.dumps([{"type": "icon", "filename": "icon.png",
                                    "url": "https://assets.snapcraft.io/icon.png",
                                    "hash": hashlib.sha256(icon).hexdigest()}]).encode()
            if url.endswith("/metadata") and method == "GET":
                return b"{}"
            return b""

        snap.sync(catalog, "test-auth", send)
        metadata = next(data for url, method, data, _ in calls
                        if url.endswith("/metadata") and method == "PUT")
        text = json.loads(metadata)
        self.assertEqual(text["title"], catalog["name"])
        self.assertEqual(text["description"], catalog["locales"]["en-us"]["description"])
        _, _, body, headers = next(call for call in calls
                                   if call[0].endswith("/binary-metadata") and call[1] == "PUT")
        message = BytesParser(policy=policy.default).parsebytes(
            ("Content-Type: " + headers["Content-Type"] + "\r\n\r\n").encode() + body
        )
        parts = {part.get_param("name", header="content-disposition"): part.get_payload(decode=True)
                 for part in message.iter_parts()}
        info = json.loads(parts["info"])
        self.assertIsInstance(info, list)
        self.assertEqual([asset["type"] for asset in info], ["icon"] + ["screenshot"] * 5)
        self.assertEqual(parts[info[0]["key"]], icon)
        for asset, shot in zip(info[1:], catalog["screenshots"]):
            self.assertEqual(parts[asset["key"]], (snap.ROOT / shot["path"]).read_bytes())

    def test_changed_existing_asset_is_never_overwritten(self):
        calls = []

        def send(url, method="GET", data=None, headers=None):
            calls.append(method)
            if url == "https://api.snapcraft.io/v2/snaps/info/potoo-ide":
                return b'{"name":"potoo-ide","snap-id":"abc123"}'
            if url.endswith("/binary-metadata"):
                return b'[{"type":"icon","filename":"icon.png","url":"https://assets.snapcraft.io/icon.png","hash":"wrong"}]'
            if url.endswith("/metadata"):
                return b"{}"
            return b"changed"

        with self.assertRaises(ValueError):
            snap.sync(json.loads(snap.CATALOG.read_text()), "test-auth", send)
        self.assertTrue(all(method == "GET" for method in calls))


if __name__ == "__main__":
    unittest.main()
