#!/usr/bin/env bash
set -euo pipefail
work=$(mktemp -d)
cleanup() {
    GNUPGHOME="$work/gnupg" gpgconf --kill gpg-agent >/dev/null 2>&1 || true
    rm -rf "$work"
}
trap cleanup EXIT
mkdir -m 700 "$work/gnupg"
mkdir "$work/assets"
export GNUPGHOME="$work/gnupg"
gpg --batch --passphrase '' --quick-generate-key 'Repository test <test@example.invalid>' rsa2048 sign 1d >/dev/null 2>&1
export POTOO_FLATPAK_GPG_HOME="$GNUPGHOME"
POTOO_FLATPAK_GPG_FINGERPRINT=$(gpg --batch --with-colons --list-secret-keys | awk -F: '$1 == "fpr" {print $10; exit}')
export POTOO_FLATPAK_GPG_FINGERPRINT
export POTOO_FLATPAK_GPG_PUBLIC_KEY="$work/key.asc"
gpg --batch --armor --export "$POTOO_FLATPAK_GPG_FINGERPRINT" > "$POTOO_FLATPAK_GPG_PUBLIC_KEY"
version=1.2.3

for arch in x86_64 aarch64; do
    case "$arch" in
        x86_64) deb_arch=amd64 ;;
        aarch64) deb_arch=arm64 ;;
    esac
    root="$work/deb-$arch"
    mkdir -p "$root/DEBIAN"
    packaging/linux/stage-repository.sh deb "$root" "$POTOO_FLATPAK_GPG_PUBLIC_KEY"
    cmp "$POTOO_FLATPAK_GPG_PUBLIC_KEY" "$root/etc/apt/keyrings/potoo-ide.asc"
    grep -Fxq 'Signed-By: /etc/apt/keyrings/potoo-ide.asc' "$root/etc/apt/sources.list.d/potoo-ide.sources"
    cat > "$root/DEBIAN/control" <<CONTROL
Package: potoo-ide
Version: $version
Architecture: $deb_arch
Maintainer: Repository test <test@example.invalid>
Description: Repository test
CONTROL
    dpkg-deb --root-owner-group --build "$root" "$work/assets/Potoo-IDE-$version-linux-$arch.deb" >/dev/null

    root="$work/rpm-stage-$arch"
    packaging/linux/stage-repository.sh rpm "$root" "$POTOO_FLATPAK_GPG_PUBLIC_KEY"
    cmp "$POTOO_FLATPAK_GPG_PUBLIC_KEY" "$root/etc/pki/rpm-gpg/RPM-GPG-KEY-potoo-ide"
    grep -Fxq 'repo_gpgcheck=1' "$root/etc/yum.repos.d/potoo-ide.repo"
    top="$work/rpm-$arch"
    mkdir -p "$top"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
    cat > "$top/SPECS/test.spec" <<SPEC
Name: potoo-ide
Version: $version
Release: 1.fc44
Summary: Repository test
License: GPL-3.0-or-later
%description
Repository test
%install
mkdir -p %{buildroot}
cp -a $root/. %{buildroot}/
%files
%config(noreplace) /etc/yum.repos.d/potoo-ide.repo
/etc/pki/rpm-gpg/RPM-GPG-KEY-potoo-ide
SPEC
    rpmbuild -bb "$top/SPECS/test.spec" --target "$arch" --define "_topdir $top" >/dev/null
    package=$(find "$top/RPMS" -name '*.rpm' -type f -print -quit)
    test -n "$package"
    cp "$package" "$work/assets/Potoo-IDE-$version-linux-$arch.rpm"
    for format in deb rpm; do
        packaging/linux/sign-package.sh "$work/assets/Potoo-IDE-$version-linux-$arch.$format"
    done
done

packaging/linux/build-repositories.sh "$work/assets" "$work/site" "$version"
python3 - "$work/site/apt/dists/ubuntu-26.04" <<'PY'
import hashlib
from pathlib import Path
import sys

root = Path(sys.argv[1])
entries = {}
in_sha256 = False
for line in (root / "Release").read_text().splitlines():
    if not line.startswith(" "):
        in_sha256 = line == "SHA256:"
    elif in_sha256:
        digest, size, name = line.split()
        entries[name] = (digest, int(size))
assert "Release" not in entries
for arch in ("amd64", "arm64"):
    for filename in ("Packages", "Packages.gz"):
        name = f"main/binary-{arch}/{filename}"
        data = (root / name).read_bytes()
        assert entries[name] == (hashlib.sha256(data).hexdigest(), len(data)), name
PY
for arch in amd64 arm64; do
    grep -Fxq "Architecture: $arch" "$work/site/apt/dists/ubuntu-26.04/main/binary-$arch/Packages"
done
for arch in x86_64 aarch64; do
    test -s "$work/site/rpm/fedora/44/$arch/repodata/repomd.xml.asc"
done
rpm="$work/assets/Potoo-IDE-$version-linux-x86_64.rpm"
if packaging/linux/verify-rpm.sh "$rpm" "$POTOO_FLATPAK_GPG_PUBLIC_KEY" 0000000000000000000000000000000000000000 >/dev/null 2>&1; then
    echo "An incorrect fingerprint was accepted." >&2
    exit 1
fi
printf 'altered' >> "$work/assets/Potoo-IDE-$version-linux-x86_64.deb"
if packaging/linux/build-repositories.sh "$work/assets" "$work/tampered-site" "$version" >/dev/null 2>&1; then
    echo "An altered package was accepted." >&2
    exit 1
fi
echo "PASS: signed repositories, package origins and tamper checks."
