#!/usr/bin/env bash

set -euo pipefail

gnupg_home="${POTOO_FLATPAK_GPG_HOME:-${RUNNER_TEMP:-${TMPDIR:-/tmp}}/potoo-flatpak-gnupg}"
private_key_path="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/potoo-flatpak-signing-key.asc"
public_key_path="${POTOO_FLATPAK_GPG_PUBLIC_KEY:-${RUNNER_TEMP:-${TMPDIR:-/tmp}}/potoo-flatpak-signing-public-key.asc}"

GNUPGHOME="$gnupg_home" gpgconf --kill gpg-agent >/dev/null 2>&1 || true
rm -rf "$gnupg_home"
rm -f "$private_key_path" "$public_key_path"
