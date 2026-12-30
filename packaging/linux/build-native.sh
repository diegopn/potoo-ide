#!/usr/bin/env bash
set -euo pipefail
format=${1:?Usage: build-native.sh deb|rpm}
[[ "$format" == deb || "$format" == rpm ]] || { echo "Unsupported format" >&2; exit 1; }
version="$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["package"]["version"])')"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Unsupported version: $version" >&2; exit 1; }
arch="$(uname -m)"
root="$PWD"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
out="$PWD/target/packages/linux"
mkdir -p "$out"
if [[ -z "${POTOO_NATIVE_BINARY:-}" ]]; then
    cargo build --locked --release
fi
binary=${POTOO_NATIVE_BINARY:-target/release/potoo-ide}
test -x "$binary"
packaging/linux/stage-app.sh "$work/root/usr" "$binary"
repository=0
if [[ -n "${POTOO_REPOSITORY_KEY:-}" ]]; then
    packaging/linux/stage-repository.sh "$format" "$work/root" "$POTOO_REPOSITORY_KEY"
    repository=1
fi
case "$arch" in
    x86_64) deb_arch=amd64 ;;
    aarch64) deb_arch=arm64 ;;
    *) echo "Unsupported architecture: $arch" >&2; exit 1 ;;
esac
package="$out/Potoo-IDE-$version-linux-$arch.$format"
if [[ "$format" == deb ]]; then
    mkdir -p "$work/debian" "$work/root/DEBIAN"
    printf 'Source: potoo-ide\nSection: devel\nPriority: optional\nMaintainer: Diego Pereira do Nascimento <dpn833@gmail.com>\n\nPackage: potoo-ide\nArchitecture: any\nDescription: Learn programming with algorithms\n' > "$work/debian/control"
    dependencies="$(cd "$work" && dpkg-shlibdeps -O -e"$root/target/release/potoo-ide" | sed -n 's/^shlibs:Depends=//p')"
    [[ -n "$dependencies" ]] || { echo "No shared library dependencies found" >&2; exit 1; }
    summary="$(python3 packaging/linux/sync-metadata.py --summary)"
    description="$(python3 packaging/linux/sync-metadata.py --description | sed 's/^/ /; s/^ $/ ./')"
    cat > "$work/root/DEBIAN/control" <<CONTROL
Package: potoo-ide
Version: $version
Architecture: $deb_arch
Section: devel
Priority: optional
Maintainer: Diego Pereira do Nascimento <dpn833@gmail.com>
Depends: $dependencies, libgtk-4-1 (>= 4.20), libgtksourceview-5-0, gstreamer1.0-plugins-base, gstreamer1.0-plugins-good, gstreamer1.0-libav
Description: $summary
$description
CONTROL
    if ((repository)); then
        printf '/etc/apt/sources.list.d/potoo-ide.sources\n/etc/apt/keyrings/potoo-ide.asc\n' > "$work/root/DEBIAN/conffiles"
    fi
    dpkg-deb --root-owner-group --build "$work/root" "$package"
    dpkg-deb --info "$package" >/dev/null
    dpkg-deb --contents "$package" | grep 'usr/bin/potoo-ide' >/dev/null
else
    mkdir -p "$work/rpm"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
    rpmbuild -bb packaging/linux/potoo-ide.spec \
        --define "_topdir $work/rpm" --define "potoo_version $version" \
        --define "potoo_stage $work/root" --define "potoo_repository $repository" --define "_rpmformat 4"
    mapfile -t packages < <(find "$work/rpm/RPMS" -name '*.rpm' -type f)
    [[ ${#packages[@]} == 1 ]] || { echo "Expected one RPM" >&2; exit 1; }
    cp "${packages[0]}" "$package"
    rpm -qpl "$package" | grep '/usr/bin/potoo-ide' >/dev/null
fi
test -s "$package"
