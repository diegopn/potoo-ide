#!/usr/bin/env bash

set -euo pipefail

output_file="${GITHUB_OUTPUT:-/dev/null}"
github_env="${GITHUB_ENV:-}"
gnupg_home="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/potoo-flatpak-gnupg"
private_key_path="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/potoo-flatpak-signing-key.asc"
public_key_path="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/potoo-flatpak-signing-public-key.asc"
key_base64="${LINUX_FLATPAK_GPG_PRIVATE_KEY_BASE64:-}"

cleanup_on_exit() {
    local status=$?
    rm -f "$private_key_path"
    if ((status != 0)); then
        GNUPGHOME="$gnupg_home" gpgconf --kill gpg-agent >/dev/null 2>&1 || true
        rm -rf "$gnupg_home"
    fi
}
trap cleanup_on_exit EXIT

if [[ -z "$key_base64" || -z "${EXPECTED_LINUX_GPG_FINGERPRINT:-}" ]]; then
    echo "Linux signing key and expected fingerprint are required." >&2
    exit 1
fi

rm -rf "$gnupg_home"
mkdir -m 700 -p "$gnupg_home"
printf '%s' "$key_base64" | base64 --decode > "$private_key_path"
chmod 600 "$private_key_path"
GNUPGHOME="$gnupg_home" gpg --batch --import "$private_key_path" >/dev/null
rm -f "$private_key_path"

fingerprint="$(GNUPGHOME="$gnupg_home" gpg --batch --with-colons --list-secret-keys |
    awk -F: '$1 == "fpr" { print $10; exit }')"
if [[ -z "$fingerprint" ]]; then
    echo "The Linux Flatpak signing key has no usable secret key." >&2
    exit 1
fi

expected="$(printf '%s' "$EXPECTED_LINUX_GPG_FINGERPRINT" | tr '[:lower:]' '[:upper:]' | tr -d '[:space:]')"
if [[ ! "$expected" =~ ^[A-F0-9]{40}$ || "$fingerprint" != "$expected" ]]; then
    echo "Linux signing fingerprint does not match the configured identity." >&2
    exit 1
fi

capabilities="$(GNUPGHOME="$gnupg_home" gpg --batch --with-colons --list-secret-keys "$fingerprint" |
    awk -F: '$1 == "sec" { print $12; exit }')"
if [[ "$capabilities" != *s* ]]; then
    echo "The Linux Flatpak signing key cannot create signatures." >&2
    exit 1
fi

GNUPGHOME="$gnupg_home" gpg --batch --armor --export "$fingerprint" > "$public_key_path"
if [[ ! -s "$public_key_path" ]]; then
    echo "The public key could not be exported from the Linux Flatpak signing key." >&2
    exit 1
fi

if [[ -n "$github_env" ]]; then
    {
        printf 'POTOO_FLATPAK_GPG_HOME=%s\n' "$gnupg_home"
        printf 'POTOO_FLATPAK_GPG_PUBLIC_KEY=%s\n' "$public_key_path"
        printf 'POTOO_FLATPAK_GPG_FINGERPRINT=%s\n' "$fingerprint"
        printf 'POTOO_FLATPAK_GPG_SIGNED=true\n'
    } >> "$github_env"
fi
printf 'signed=true\nfingerprint=%s\n' "$fingerprint" >> "$output_file"
echo "Linux Flatpak signing key is ready (fingerprint: $fingerprint)."
