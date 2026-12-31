import os
from pathlib import Path
import subprocess
import tempfile
import textwrap
import unittest


WORKFLOW = (Path(__file__).resolve().parents[2] /
            ".github/workflows/release-installers.yml").read_text()
PLAN = textwrap.dedent(WORKFLOW.split("        id: plan\n", 1)[1]
                       .split("        run: |\n", 1)[1]
                       .split("      - name: Check Linux signing configuration", 1)[0])
SIGNING = textwrap.dedent(WORKFLOW.split("        id: signing\n", 1)[1]
                         .split("        run: |\n", 1)[1]
                         .split("\n  verify-linux-signing:", 1)[0])


class ReleasePlanTests(unittest.TestCase):
    def plan(self, version="0.5.0", event="push", ref="refs/heads/main",
             latest="v0.4.0", tag_exists=False, notify_flatpark=False):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "Cargo.toml").write_text(f'[package]\nversion = "{version}"\n')
            gh = root / "gh"
            gh.write_text('''#!/bin/sh
case "$2" in
  */releases/latest)
    if [ -n "$LATEST" ]; then echo "$LATEST"; else echo 'HTTP 404' >&2; exit 1; fi ;;
  */git/ref/tags/*)
    if [ "$TAG_EXISTS" = true ]; then echo '{}'; else echo 'HTTP 404' >&2; exit 1; fi ;;
  *) exit 1 ;;
esac
''')
            gh.chmod(0o755)
            output = root / "output"
            env = dict(os.environ, PATH=f"{root}:{os.environ['PATH']}",
                       GITHUB_EVENT_NAME=event, GITHUB_REF=ref,
                       GITHUB_REF_NAME=ref.rsplit("/", 1)[-1],
                       GITHUB_REPOSITORY="owner/repo", GITHUB_OUTPUT=str(output),
                       LATEST=latest, TAG_EXISTS=str(tag_exists).lower(),
                       NOTIFY_FLATPARK=str(notify_flatpark).lower())
            result = subprocess.run(["bash", "-c", PLAN], cwd=root, env=env,
                                    capture_output=True, text=True)
            return result, output.read_text() if output.exists() else ""

    def test_main_builds_only_a_new_version(self):
        result, output = self.plan()
        self.assertEqual((result.returncode, output), (0, "build=true\n"))
        result, output = self.plan(latest="v0.5.0")
        self.assertEqual((result.returncode, output), (0, "build=false\n"))

    def test_main_rejects_downgrades_and_existing_tags(self):
        for options in ({"latest": "v0.6.0"}, {"tag_exists": True}):
            result, output = self.plan(**options)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(output, "")

    def test_tag_must_match_and_develop_can_validate(self):
        result, output = self.plan(ref="refs/tags/v0.5.0")
        self.assertEqual((result.returncode, output), (0, "build=true\n"))
        result, output = self.plan(ref="refs/tags/v0.6.0")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(output, "")
        result, output = self.plan(event="workflow_dispatch", ref="refs/heads/develop")
        self.assertEqual((result.returncode, output), (0, "build=true\n"))

    def test_linux_repositories_do_not_depend_on_windows_or_stores(self):
        job = WORKFLOW.split("\n  publish-linux-repository:\n", 1)[1].split(
            "\n  publish-snap:", 1
        )[0]
        self.assertIn("needs: [release-plan, linux-native]", job)
        self.assertIn("packaging/linux/build-repositories.sh", job)
        self.assertIn("actions/deploy-pages@", job)
        self.assertIn("packaging/linux/prepare-signing.sh", job)

    def test_snap_publication_does_not_depend_on_windows(self):
        job = WORKFLOW.split("\n  publish-snap:\n", 1)[1].split(
            "\n  publish-snap-listing:", 1
        )[0]
        self.assertIn("needs: [release-plan, linux-snap]", job)
        self.assertIn("--verify", job)
        self.assertIn("snapcore/action-publish@", job)

    def test_windows_signing_is_optional_for_linux_release(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "output"
            env = dict(os.environ, GITHUB_EVENT_NAME="push", GITHUB_REF="refs/heads/main",
                       GITHUB_OUTPUT=str(output), WINDOWS_KEY="", WINDOWS_PASSWORD="",
                       WINDOWS_THUMBPRINT="")
            for configured in (False, True):
                if configured:
                    env.update(WINDOWS_KEY="key", WINDOWS_PASSWORD="password",
                               WINDOWS_THUMBPRINT="thumbprint")
                result = subprocess.run(["bash", "-c", SIGNING], env=env,
                                        capture_output=True, text=True)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(output.read_text(), f"enabled={str(configured).lower()}\n")
                output.unlink()
        assemble = WORKFLOW.split("\n  assemble:\n", 1)[1].split("\n  publish:\n", 1)[0]
        self.assertIn("needs.linux-native.result == 'success'", assemble)
        self.assertIn("needs.linux-snap.result == 'success'", assemble)
        self.assertIn('if [[ "$WINDOWS_SIGNED" == true ]]', assemble)
        self.assertIn('--verify "$package.asc" "$package"', assemble)
        store = WORKFLOW.split("\n  publish-microsoft-store:\n", 1)[1]
        self.assertIn("needs.publish.outputs.windows == 'true'", store)

    def test_flatpark_retry_does_not_rebuild_installers(self):
        result, output = self.plan(event="workflow_dispatch", notify_flatpark=True)
        self.assertEqual((result.returncode, output), (0, "build=false\n"))
        result, output = self.plan(event="workflow_dispatch", ref="refs/heads/develop",
                                   notify_flatpark=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(output, "")
        job = WORKFLOW.split("\n  notify-flatpark:\n", 1)[1]
        self.assertIn("always() && (needs.publish.result == 'success'", job)
        self.assertIn("inputs.notify_flatpark", job)
        self.assertIn("steps.release.outputs.tag", job)


if __name__ == "__main__":
    unittest.main()
