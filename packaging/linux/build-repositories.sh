#!/usr/bin/env bash
set -euo pipefail
assets=${1:?Usage: build-repositories.sh ASSETS NEW_SITE VERSION}
site=${2:?Missing site directory}
version=${3:?Missing version}
: "${POTOO_FLATPAK_GPG_HOME:?}" "${POTOO_FLATPAK_GPG_FINGERPRINT:?}" "${POTOO_FLATPAK_GPG_PUBLIC_KEY:?}"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Invalid version" >&2; exit 1; }
[[ "$POTOO_FLATPAK_GPG_FINGERPRINT" =~ ^[A-F0-9]{40}$ ]] || { echo "Invalid fingerprint" >&2; exit 1; }
export GNUPGHOME="$POTOO_FLATPAK_GPG_HOME"
verify_signature() {
    local status
    status=$(gpg --batch --status-fd 1 --verify "$@")
    printf '%s\n' "$status" | awk -v expected="$POTOO_FLATPAK_GPG_FINGERPRINT" \
        '$2 == "VALIDSIG" && ($3 == expected || $NF == expected) {valid=1} END {exit !valid}'
}
mkdir "$site"
mkdir -p "$site/apt/pool/main/p/potoo-ide"
install -m644 "$POTOO_FLATPAK_GPG_PUBLIC_KEY" "$site/potoo-ide-signing-key.asc"

for arch in x86_64 aarch64; do
    case "$arch" in
        x86_64) deb_arch=amd64 ;;
        aarch64) deb_arch=arm64 ;;
    esac
    deb="$assets/Potoo-IDE-$version-linux-$arch.deb"
    rpm="$assets/Potoo-IDE-$version-linux-$arch.rpm"
    for package in "$deb" "$rpm"; do
        verify_signature "$package.asc" "$package"
    done
    [[ "$(dpkg-deb -f "$deb" Package)" == potoo-ide ]]
    [[ "$(dpkg-deb -f "$deb" Version)" == "$version" ]]
    [[ "$(dpkg-deb -f "$deb" Architecture)" == "$deb_arch" ]]
    cp "$deb" "$site/apt/pool/main/p/potoo-ide/potoo-ide_${version}_${deb_arch}.deb"

    packaging/linux/verify-rpm.sh "$rpm" "$POTOO_FLATPAK_GPG_PUBLIC_KEY" "$POTOO_FLATPAK_GPG_FINGERPRINT"
    mapfile -t fields < <(rpm -qp --nosignature --qf '%{NAME}\n%{VERSION}\n%{RELEASE}\n%{ARCH}\n' "$rpm")
    [[ ${#fields[@]} == 4 && "${fields[0]}" == potoo-ide && "${fields[1]}" == "$version" &&
       "${fields[2]}" == 1.fc44 && "${fields[3]}" == "$arch" ]]
    directory="$site/rpm/fedora/44/$arch"
    mkdir -p "$directory"
    cp "$rpm" "$directory/potoo-ide-$version-${fields[2]}.$arch.rpm"
    createrepo_c "$directory"
    gpg --batch --yes --armor --local-user "$POTOO_FLATPAK_GPG_FINGERPRINT" --detach-sign \
        --output "$directory/repodata/repomd.xml.asc" "$directory/repodata/repomd.xml"
    verify_signature "$directory/repodata/repomd.xml.asc" "$directory/repodata/repomd.xml"
done

cd "$site/apt"
for arch in amd64 arm64; do
    directory="dists/ubuntu-26.04/main/binary-$arch"
    mkdir -p "$directory"
    dpkg-scanpackages --arch "$arch" pool /dev/null > "$directory/Packages"
    test -s "$directory/Packages"
    gzip -n -c "$directory/Packages" > "$directory/Packages.gz"
done
cd dists/ubuntu-26.04
release=$(mktemp ../../.release-XXXXXX)
trap 'rm -f "$release"' EXIT
apt-ftparchive -o APT::FTPArchive::Release::Origin="Potoo IDE" \
    -o APT::FTPArchive::Release::Label="Potoo IDE" \
    -o APT::FTPArchive::Release::Suite=ubuntu-26.04 \
    -o APT::FTPArchive::Release::Codename=ubuntu-26.04 \
    -o APT::FTPArchive::Release::Architectures="amd64 arm64" \
    -o APT::FTPArchive::Release::Components=main release . > "$release"
chmod 644 "$release"
mv "$release" Release
trap - EXIT
gpg --batch --yes --local-user "$POTOO_FLATPAK_GPG_FINGERPRINT" --clearsign --output InRelease Release
gpg --batch --yes --armor --local-user "$POTOO_FLATPAK_GPG_FINGERPRINT" --detach-sign --output Release.gpg Release
verify_signature Release.gpg Release
verify_signature InRelease
