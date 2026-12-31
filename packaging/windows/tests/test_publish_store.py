import importlib.util
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import textwrap
import unittest

spec = importlib.util.spec_from_file_location(
    "publish_store", Path(__file__).resolve().parents[1] / "publish_store.py"
)
store = importlib.util.module_from_spec(spec)
spec.loader.exec_module(store)


def packages():
    return [
        {
            "packageId": arch,
            "packageType": "exe",
            "architectures": [arch],
            "packageUrl": f"https://github.com/diegopn/potoo-ide/releases/download/v1.0.0/Potoo-IDE-1.0.0-windows-{suffix}-setup.exe",
        }
        for arch, suffix in [("X64", "x64"), ("Arm64", "arm64")]
    ]


class StoreTests(unittest.TestCase):
    def test_workflow_requires_configured_store_product(self):
        workflow = (Path(__file__).resolve().parents[3] /
                    ".github/workflows/release-installers.yml").read_text()
        job = workflow.split("\n  publish-microsoft-store:\n", 1)[1].split(
            "\n  notify-flatpark:", 1
        )[0]
        condition = re.search(r"^    if: (.+)$", job, re.MULTILINE)
        self.assertIsNotNone(condition)
        self.assertIn("vars.MICROSOFT_STORE_PRODUCT_ID != ''", condition[1])
        self.assertIn("needs.publish.result == 'success'", condition[1])

    @unittest.skipUnless(shutil.which("bash"), "Bash is required")
    def test_workflow_skips_submission_without_store_credentials(self):
        workflow = (Path(__file__).resolve().parents[3] /
                    ".github/workflows/release-installers.yml").read_text()
        step = workflow.split("      - name: Check Microsoft Store credentials\n", 1)[1]
        step, submit = step.split("      - name: Submit signed Windows installers\n", 1)
        self.assertIn("if: steps.store.outputs.enabled == 'true'", submit)
        script = textwrap.dedent(step.split("        run: |\n", 1)[1])
        names = ("STORE_TENANT_ID", "STORE_CLIENT_ID", "STORE_CLIENT_SECRET", "STORE_SELLER_ID")
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "output"
            for missing in (*names, None):
                env = {"PATH": os.environ["PATH"], "GITHUB_OUTPUT": str(output)}
                env.update({name: "test-value" for name in names if name != missing})
                output.write_text("")
                result = subprocess.run(["bash", "-c", script], env=env, text=True,
                                        capture_output=True, check=True)
                self.assertEqual(output.read_text().strip(),
                                 "enabled=false" if missing else "enabled=true")
                self.assertNotIn("test-value", result.stdout + result.stderr)

    def test_submits_both_architectures_after_validation(self):
        calls = []

        def call(method, path, body=None):
            calls.append((method, path, body))
            if path.endswith("/status"):
                return {"isReady": True, "publishingStatus": "INPROGRESS"}
            if path.endswith("/packages"):
                return {"packages": packages()}
            if path.endswith("/submit"):
                return {"submissionId": "123"}
            return {}

        store.publish(call, "product", "diegopn/potoo-ide", "v1.1.0", sleep=lambda _: None)
        patches = [body for method, _, body in calls if method == "PATCH"]
        self.assertEqual(len(patches), 2)
        self.assertTrue(patches[0]["packageUrl"].endswith("v1.1.0/Potoo-IDE-1.1.0-windows-x64-setup.exe"))
        self.assertTrue(patches[1]["packageUrl"].endswith("v1.1.0/Potoo-IDE-1.1.0-windows-arm64-setup.exe"))
        self.assertIn("/VERYSILENT", patches[0]["installerParameters"])
        self.assertEqual(patches[0]["genericDocUrl"],
                         "https://github.com/diegopn/potoo-ide/blob/v1.1.0/packaging/windows/installer-exit-codes.md")
        self.assertLess(
            next(i for i, (_, path, _) in enumerate(calls) if path.endswith("/commit")),
            next(i for i, (_, path, _) in enumerate(calls) if path.endswith("/submit")),
        )

    def test_rejects_wrong_repository_and_missing_architecture(self):
        with self.assertRaises(ValueError):
            store.package_updates(packages(), "other/repo", "v1.1.0")
        with self.assertRaises(ValueError):
            store.package_updates(packages()[:1], "diegopn/potoo-ide", "v1.1.0")
        with self.assertRaises(ValueError):
            store.package_updates(packages(), "diegopn/potoo-ide", "v0.9.0")

    def test_active_submission_prevents_changes(self):
        calls = []

        def call(method, path, body=None):
            calls.append(method)
            return {"isReady": True, "ongoingSubmissionId": "123"}

        with self.assertRaises(RuntimeError):
            store.publish(call, "product", "diegopn/potoo-ide", "v1.1.0")
        self.assertEqual(calls, ["GET"])

    def test_shared_listings_preserve_logos_and_upload_the_same_screenshots(self):
        root = Path(__file__).resolve().parents[3]
        catalog = json.loads((root / "packaging/stores/listings.json").read_text())
        calls, uploads = [], []

        def call(method, path, body=None):
            calls.append((method, path, body))
            if path.endswith("/metadata/listings"):
                return {"listings": [{"language": lang} for lang in catalog["locales"]]}
            if "/listings/assets?" in path:
                return {"listingAssets": [
                    {"language": lang, "storeLogos": [{"id": lang, "assetUrl": "https://example.org/logo"}]}
                    for lang in catalog["locales"]
                ]}
            if path.endswith("/assets/create"):
                return {"listingAssets": {"language": body["language"], "screenshots": [
                    {"id": str(i), "primaryAssetUploadUrl": f"https://example.blob.core.windows.net/{i}"}
                    for i in range(body["createAssetRequest"]["Screenshot"])
                ]}}
            return {}

        store.sync_listings(call, "/product", catalog,
                            lambda asset, content: uploads.append(hashlib.sha256(content).hexdigest()))
        expected = [hashlib.sha256((root / shot["path"]).read_bytes()).hexdigest()
                    for shot in catalog["screenshots"]]
        self.assertEqual(uploads, expected * len(catalog["locales"]))
        patches = [body["listings"] for method, path, body in calls
                   if method == "PATCH" and path.endswith("/metadata")]
        for listing in patches:
            source = catalog["locales"][listing["language"]]
            self.assertEqual(listing["description"], source["description"])
            self.assertEqual(listing["shortDescription"], source["summary"])
            self.assertEqual(listing["searchTerms"], source["keywords"][:7])
        commits = [body["listingAssets"] for method, path, body in calls
                   if method == "PUT" and path.endswith("/assets/commit")]
        self.assertEqual(len(commits), len(catalog["locales"]))
        for commit in commits:
            self.assertEqual(commit["storeLogos"][0]["id"], commit["language"])
            self.assertEqual(len(commit["screenshots"]), len(expected))

    def test_missing_listing_languages_prevent_changes(self):
        calls = []

        def call(method, path, body=None):
            calls.append(method)
            return {"listings": [{"language": "en-us"}]}

        with self.assertRaises(ValueError):
            store.sync_listings(call, "/product", {"locales": {"en-us": {}, "pt-br": {}}})
        self.assertEqual(calls, ["GET"])

    def test_asset_upload_rejects_untrusted_targets(self):
        for url in ("http://example.blob.core.windows.net/image",
                    "https://example.blob.core.windows.net.evil.org/image"):
            with self.assertRaises(ValueError):
                store.upload_asset({"httpMethod": "PUT", "primaryAssetUploadUrl": url}, b"")


if __name__ == "__main__":
    unittest.main()
