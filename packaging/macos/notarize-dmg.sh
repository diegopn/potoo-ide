#!/usr/bin/env bash

set -euo pipefail

dmg_path="${1:?Usage: notarize-dmg.sh <disk-image>}"
identity="${POTOO_CODESIGN_IDENTITY:?Apple signing identity is not prepared.}"
keychain_path="${POTOO_KEYCHAIN_PATH:?Apple signing keychain is not prepared.}"
api_key_path="${POTOO_NOTARY_API_KEY_PATH:?Apple notarization key is not prepared.}"

if [[ ! -f "$dmg_path" ]]; then
    echo "Disk image not found: $dmg_path" >&2
    exit 1
fi

codesign --force --timestamp --sign "$identity" --keychain "$keychain_path" "$dmg_path"
submission="$(xcrun notarytool submit "$dmg_path" \
    --key "$api_key_path" \
    --key-id "$POTOO_NOTARY_API_KEY_ID" \
    --issuer "$POTOO_NOTARY_API_ISSUER_ID" \
    --wait --output-format json)"
printf '%s\n' "$submission"

status="$(printf '%s' "$submission" | python3 -c 'import json, sys; print(json.load(sys.stdin)["status"])')"
if [[ "$status" != "Accepted" ]]; then
    echo "Apple notarization did not complete successfully: $status" >&2
    exit 1
fi

xcrun stapler staple "$dmg_path"
xcrun stapler validate "$dmg_path"
codesign --verify --verbose=2 "$dmg_path"
