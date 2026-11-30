#!/usr/bin/env bash

set -euo pipefail

app_bundle="${1:?Usage: sign-app.sh <app-bundle>}"
identity="${POTOO_CODESIGN_IDENTITY:?Apple signing identity is not prepared.}"
keychain_path="${POTOO_KEYCHAIN_PATH:?Apple signing keychain is not prepared.}"

if [[ ! -d "$app_bundle" ]]; then
    echo "Application bundle not found: $app_bundle" >&2
    exit 1
fi

sign_code() {
    local path="$1"
    codesign --force --timestamp --options runtime \
        --sign "$identity" --keychain "$keychain_path" "$path"
}

while IFS= read -r -d '' binary; do
    if file -b "$binary" | grep -q 'Mach-O'; then
        sign_code "$binary"
    fi
done < <(find "$app_bundle/Contents" -type f -print0)

while IFS= read -r -d '' code_bundle; do
    sign_code "$code_bundle"
done < <(
    find "$app_bundle/Contents" -depth -type d \
        \( -name '*.framework' -o -name '*.bundle' -o -name '*.xpc' -o -name '*.appex' \) -print0
)

sign_code "$app_bundle"
codesign --verify --deep --strict --verbose=2 "$app_bundle"
