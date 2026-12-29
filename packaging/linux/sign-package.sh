#!/usr/bin/env bash
set -euo pipefail
package=${1:?Usage: sign-package.sh PACKAGE}
: "${POTOO_FLATPAK_GPG_HOME:?}" "${POTOO_FLATPAK_GPG_FINGERPRINT:?}"
test -s "$package"
gpg --homedir "$POTOO_FLATPAK_GPG_HOME" --batch --yes --armor \
    --local-user "$POTOO_FLATPAK_GPG_FINGERPRINT" --output "$package.asc" --detach-sign "$package"
status="$(gpg --homedir "$POTOO_FLATPAK_GPG_HOME" --batch --status-fd 1 --verify "$package.asc" "$package")"
printf '%s\n' "$status" | awk -v expected="$POTOO_FLATPAK_GPG_FINGERPRINT" '
    $2 == "VALIDSIG" && ($3 == expected || $NF == expected) { valid = 1 }
    END { exit !valid }
' || { echo "Unexpected package signing identity" >&2; exit 1; }
