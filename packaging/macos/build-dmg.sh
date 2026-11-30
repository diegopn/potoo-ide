#!/usr/bin/env bash

set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$repo_root/Cargo.toml" | head -n1)"
arch="${MACOS_ARCH:-$(uname -m)}"
case "$arch" in
    x86_64) arch_label="Intel" ;;
    arm64|aarch64)
        arch="arm64"
        arch_label="Apple Silicon"
        ;;
    *)
        echo "Unsupported macOS architecture: $arch (expected x86_64 or arm64)." >&2
        exit 1
        ;;
esac
package_root="$repo_root/target/packages/macos-${arch}"
app_bundle="$package_root/stage/Potoo IDE.app"
dmg_root="$package_root/dmg"
dmg_path="$package_root/Potoo-IDE-${version}-macos-${arch}.dmg"

if [[ "${POTOO_SKIP_STAGING:-false}" != "true" ]]; then
    "$repo_root/packaging/macos/stage-runtime.sh"
fi

if [[ ! -d "$app_bundle" ]]; then
    echo "Application bundle not found: $app_bundle" >&2
    exit 1
fi

rm -rf "$dmg_root"
mkdir -p "$dmg_root"
cp -R "$app_bundle" "$dmg_root/"
cp "$repo_root/LICENSE" "$dmg_root/LICENSE.txt"
if [[ "${POTOO_MACOS_SIGNED:-false}" == "true" ]]; then
    install_security_note="This release build is signed with Apple Developer ID and notarized."
else
    install_security_note="This build is not signed or notarized. macOS may ask you to confirm the first launch in System Settings > Privacy & Security."
fi

cat > "$dmg_root/Install Potoo IDE.txt" <<EOF
Drag Potoo IDE.app to the Applications folder.

This build targets ${arch_label} Macs. ${install_security_note}
EOF
ln -s /Applications "$dmg_root/Applications"
rm -f "$dmg_path"

hdiutil create \
    -volname "Potoo IDE" \
    -srcfolder "$dmg_root" \
    -format UDZO \
    "$dmg_path"

echo "Built macOS installer: $dmg_path"
