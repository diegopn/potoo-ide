#!/usr/bin/env bash

set -euo pipefail

keychain_path="${POTOO_KEYCHAIN_PATH:-${RUNNER_TEMP:-${TMPDIR:-/tmp}}/potoo-signing.keychain-db}"
api_key_path="${POTOO_NOTARY_API_KEY_PATH:-${RUNNER_TEMP:-${TMPDIR:-/tmp}}/potoo-notary-api-key.p8}"

security delete-keychain "$keychain_path" >/dev/null 2>&1 || true
rm -f "$api_key_path"
