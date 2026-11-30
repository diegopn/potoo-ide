#!/usr/bin/env bash

set -euo pipefail

output_file="${GITHUB_OUTPUT:-/dev/null}"
keychain_path="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/potoo-signing.keychain-db"
certificate_path="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/potoo-developer-id.p12"
api_key_path="${RUNNER_TEMP:-${TMPDIR:-/tmp}}/potoo-notary-api-key.p8"
keychain_created=false

cleanup_on_failure() {
    local status=$?
    rm -f "$certificate_path"
    if ((status != 0)); then
        rm -f "$api_key_path"
        if [[ "$keychain_created" == true ]]; then
            security delete-keychain "$keychain_path" >/dev/null 2>&1 || true
        fi
    fi
}
trap cleanup_on_failure EXIT

required_secrets=(
    APPLE_DEVELOPER_ID_P12_BASE64
    APPLE_DEVELOPER_ID_P12_PASSWORD
    APPLE_TEAM_ID
    APPLE_NOTARY_API_KEY_ID
    APPLE_NOTARY_API_ISSUER_ID
    APPLE_NOTARY_API_PRIVATE_KEY_BASE64
)
provided=0
missing=()
for name in "${required_secrets[@]}"; do
    if [[ -n "${!name:-}" ]]; then
        ((provided += 1))
    else
        missing+=("$name")
    fi
done

if ((provided == 0)); then
    if [[ "${POTOO_SIGNING_REQUIRED:-false}" == "true" ]]; then
        echo "Signed artifacts were requested, but Apple signing secrets are not configured." >&2
        exit 1
    fi
    printf 'signed=false\nnotarized=false\n' >> "$output_file"
    echo "Apple signing credentials are not configured; building an unsigned DMG."
    exit 0
fi

if ((${#missing[@]} > 0)); then
    printf 'Missing Apple signing secrets: %s\n' "${missing[*]}" >&2
    exit 1
fi

mkdir -p "$(dirname "$keychain_path")"
rm -f "$certificate_path" "$api_key_path"
security delete-keychain "$keychain_path" >/dev/null 2>&1 || true

printf '%s' "$APPLE_DEVELOPER_ID_P12_BASE64" | base64 -D > "$certificate_path"
printf '%s' "$APPLE_NOTARY_API_PRIVATE_KEY_BASE64" | base64 -D > "$api_key_path"
chmod 600 "$certificate_path" "$api_key_path"

keychain_password="$(openssl rand -hex 24)"
security create-keychain -p "$keychain_password" "$keychain_path"
keychain_created=true
security set-keychain-settings -lut 21600 "$keychain_path"
security unlock-keychain -p "$keychain_password" "$keychain_path"
security import "$certificate_path" -k "$keychain_path" \
    -P "$APPLE_DEVELOPER_ID_P12_PASSWORD" -T /usr/bin/codesign
security set-key-partition-list \
    -S apple-tool:,apple:,codesign: -s -k "$keychain_password" "$keychain_path" >/dev/null
rm -f "$certificate_path"

identity="$(security find-identity -v -p codesigning "$keychain_path" |
    awk -F '"' -v team="($APPLE_TEAM_ID)" \
        'index($2, "Developer ID Application:") == 1 && index($2, team) > 0 { print $2; exit }')"
if [[ -z "$identity" ]]; then
    echo "The imported keychain has no Developer ID Application identity for APPLE_TEAM_ID." >&2
    exit 1
fi

if [[ -n "${GITHUB_ENV:-}" ]]; then
    echo "::add-mask::$keychain_password"
    {
        printf 'POTOO_KEYCHAIN_PATH=%s\n' "$keychain_path"
        printf 'POTOO_KEYCHAIN_PASSWORD=%s\n' "$keychain_password"
        printf 'POTOO_CODESIGN_IDENTITY=%s\n' "$identity"
        printf 'POTOO_NOTARY_API_KEY_PATH=%s\n' "$api_key_path"
        printf 'POTOO_NOTARY_API_KEY_ID=%s\n' "$APPLE_NOTARY_API_KEY_ID"
        printf 'POTOO_NOTARY_API_ISSUER_ID=%s\n' "$APPLE_NOTARY_API_ISSUER_ID"
    } >> "$GITHUB_ENV"
fi
printf 'signed=true\nnotarized=true\n' >> "$output_file"
