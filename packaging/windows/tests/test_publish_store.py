import importlib.util
from pathlib import Path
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


if __name__ == "__main__":
    unittest.main()
