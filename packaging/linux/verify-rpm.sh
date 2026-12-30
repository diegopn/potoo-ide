#!/usr/bin/env bash
set -euo pipefail
package=${1:?Usage: verify-rpm.sh PACKAGE PUBLIC_KEY FINGERPRINT}
key=${2:?Missing public key}
expected=${3:?Missing fingerprint}
[[ "$expected" =~ ^[A-F0-9]{40}$ ]] || { echo "Invalid fingerprint" >&2; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -m 700 "$work/gnupg" "$work/rpmdb"
actual=$(gpg --homedir "$work/gnupg" --batch --with-colons --show-keys "$key" |
    awk -F: '$1 == "pub" {keys++} $1 == "fpr" && !fingerprint {fingerprint=$10} END {if (keys == 1) print fingerprint}')
[[ "$actual" == "$expected" ]] || { echo "Unexpected RPM signing key" >&2; exit 1; }
rpmkeys --dbpath "$work/rpmdb" --import "$key"
result=$(LC_ALL=C rpmkeys --dbpath "$work/rpmdb" --checksig --verbose "$package")
printf '%s\n' "$result" | grep -Ei 'signature.*: OK' >/dev/null || {
    echo "RPM has no verified signature: $package" >&2
    exit 1
}
