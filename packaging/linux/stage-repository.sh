#!/usr/bin/env bash
set -euo pipefail
format=${1:?Usage: stage-repository.sh deb|rpm ROOT PUBLIC_KEY}
root=${2:?Missing package root}
key=${3:?Missing public key}
test -s "$key"
case "$format" in
    deb)
        install -Dm644 "$key" "$root/etc/apt/keyrings/potoo-ide.asc"
        install -Dm644 packaging/linux/repository/potoo-ide.sources "$root/etc/apt/sources.list.d/potoo-ide.sources"
        install -Dm644 "$key" "$root/usr/share/potoo-ide/apt/potoo-ide.asc"
        install -Dm644 packaging/linux/repository/potoo-ide.sources "$root/usr/share/potoo-ide/apt/potoo-ide.sources"
        install -Dm755 packaging/linux/repository/deb-postinst "$root/DEBIAN/postinst"
        install -Dm755 packaging/linux/repository/deb-postrm "$root/DEBIAN/postrm"
        printf '/etc/apt/sources.list.d/potoo-ide.sources\n/etc/apt/keyrings/potoo-ide.asc\n' > "$root/DEBIAN/conffiles"
        ;;
    rpm)
        install -Dm644 "$key" "$root/etc/pki/rpm-gpg/RPM-GPG-KEY-potoo-ide"
        install -Dm644 packaging/linux/repository/potoo-ide.repo "$root/etc/yum.repos.d/potoo-ide.repo"
        ;;
    *) echo "Unsupported format: $format" >&2; exit 1 ;;
esac
