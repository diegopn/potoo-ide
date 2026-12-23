#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
work_dir="$(mktemp -d)"
cleanup() {
    GNUPGHOME="$work_dir/key" gpgconf --kill gpg-agent >/dev/null 2>&1 || true
    GNUPGHOME="$work_dir/runner/potoo-flatpak-gnupg" gpgconf --kill gpg-agent >/dev/null 2>&1 || true
    rm -rf "$work_dir"
}
trap cleanup EXIT
mkdir -m 700 "$work_dir/key" "$work_dir/runner"
export GNUPGHOME="$work_dir/key"
gpg --batch --passphrase '' --quick-generate-key 'Release test <release-test@example.invalid>' ed25519 sign 1d >/dev/null 2>&1
fingerprint="$(gpg --batch --with-colons --list-secret-keys | awk -F: '$1 == "fpr" {print $10; exit}')"
export LINUX_FLATPAK_GPG_PRIVATE_KEY_BASE64
LINUX_FLATPAK_GPG_PRIVATE_KEY_BASE64="$(gpg --batch --armor --export-secret-keys "$fingerprint" | base64 -w0)"
export RUNNER_TEMP="$work_dir/runner" GITHUB_OUTPUT="$work_dir/output" GITHUB_ENV="$work_dir/environment"
export EXPECTED_LINUX_GPG_FINGERPRINT="$fingerprint"
script="$repo_root/packaging/linux/prepare-signing.sh"
if EXPECTED_LINUX_GPG_FINGERPRINT=0000000000000000000000000000000000000000 bash "$script" >/dev/null 2>&1; then
    echo "An incorrect fingerprint was accepted." >&2
    exit 1
fi
if LINUX_FLATPAK_GPG_PRIVATE_KEY_BASE64= bash "$script" >/dev/null 2>&1; then
    echo "A missing key was accepted." >&2
    exit 1
fi
bash "$script" >/dev/null
grep -Fxq "fingerprint=$fingerprint" "$GITHUB_OUTPUT"
printf 'test checksum\n' > "$work_dir/checksums"
GNUPGHOME="$RUNNER_TEMP/potoo-flatpak-gnupg" gpg --batch --armor --detach-sign --local-user "$fingerprint" --output "$work_dir/checksums.asc" "$work_dir/checksums"
mkdir -m 700 "$work_dir/verify"
GNUPGHOME="$work_dir/verify" gpg --batch --import "$RUNNER_TEMP/potoo-flatpak-signing-public-key.asc" >/dev/null 2>&1
GNUPGHOME="$work_dir/verify" gpg --batch --verify "$work_dir/checksums.asc" "$work_dir/checksums" >/dev/null 2>&1
GNUPGHOME="$work_dir/verify" gpgconf --kill gpg-agent >/dev/null 2>&1 || true
echo "PASS: missing and incorrect keys rejected; expected key signs and verifies."
