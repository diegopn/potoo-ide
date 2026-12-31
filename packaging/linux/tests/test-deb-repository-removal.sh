#!/usr/bin/env bash
set -euo pipefail

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root="$work/system"
mkdir -p "$root/var/lib/dpkg"
touch "$root/var/lib/dpkg/status"
printf 'test public key\n' > "$work/key.asc"

stage="$work/script-test"
packaging/linux/stage-repository.sh deb "$stage" "$work/key.asc"
source_file="$stage/etc/apt/sources.list.d/potoo-ide.sources"
key_file="$stage/etc/apt/keyrings/potoo-ide.asc"
DPKG_ROOT="$stage" sh "$stage/DEBIAN/postrm" upgrade
test -s "$source_file"
test -s "$key_file"
DPKG_ROOT="$stage" sh "$stage/DEBIAN/postrm" remove
test ! -e "$source_file"
test ! -e "$key_file"
DPKG_ROOT="$stage" sh "$stage/DEBIAN/postinst" configure
test -s "$source_file"
test -s "$key_file"
DPKG_ROOT="$stage" sh "$stage/DEBIAN/postrm" purge
test ! -e "$source_file"
test ! -e "$key_file"

if (( $(id -u) != 0 )); then
    echo "Maintainer scripts passed. Run as root for the isolated dpkg lifecycle test."
    exit 0
fi

for version in 1.0.0 1.0.1; do
    stage="$work/package-$version"
    packaging/linux/stage-repository.sh deb "$stage" "$work/key.asc"
    cat > "$stage/DEBIAN/control" <<CONTROL
Package: potoo-ide
Version: $version
Architecture: all
Maintainer: Package test <test@example.invalid>
Description: Repository lifecycle test
CONTROL
    dpkg-deb --root-owner-group --build "$stage" "$work/$version.deb" >/dev/null
done

install_package() {
    DPKG_ROOT="$root" dpkg --root="$root" --log="$work/dpkg.log" --force-script-chrootless "$@" >/dev/null
}
source_file="$root/etc/apt/sources.list.d/potoo-ide.sources"
key_file="$root/etc/apt/keyrings/potoo-ide.asc"

install_package --install "$work/1.0.0.deb"
test -s "$source_file"
test -s "$key_file"
install_package --install "$work/1.0.1.deb"
test -s "$source_file"
test -s "$key_file"
install_package --remove potoo-ide
test ! -e "$source_file"
test ! -e "$key_file"
install_package --install "$work/1.0.1.deb"
test -s "$source_file"
test -s "$key_file"
install_package --purge potoo-ide
test ! -e "$source_file"
test ! -e "$key_file"
