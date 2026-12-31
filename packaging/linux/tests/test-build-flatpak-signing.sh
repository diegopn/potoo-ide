#!/usr/bin/env bash

set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
work_dir="$(mktemp -d)"
trap 'rm -rf "$work_dir"' EXIT

mkdir -p "$work_dir/bin" "$work_dir/gnupg" "$work_dir/repo/packaging/linux"
cp "$repo_root/packaging/linux/build-flatpak.sh" "$work_dir/repo/packaging/linux/"
cp "$repo_root/Cargo.toml" "$work_dir/repo/"
cp "$repo_root/io.github.diegopn.potooide.json" "$work_dir/repo/"
cat > "$work_dir/bin/flatpak-builder" <<'EOF'
#!/usr/bin/env bash
printf '%s\n' "$@" > "$TEST_LOG_DIR/flatpak-builder.args"
for argument in "$@"; do
    if [[ "$argument" == --repo=* ]]; then
        mkdir -p "$(dirname "${argument#--repo=}")"
    fi
done
EOF

cat > "$work_dir/bin/flatpak" <<'EOF'
#!/usr/bin/env bash
if [[ "$1" != "build-bundle" ]]; then
    echo "Unexpected Flatpak command: $*" >&2
    exit 2
fi
printf '%s\n' "$@" > "$TEST_LOG_DIR/flatpak.args"
for argument in "$@"; do
    if [[ "$argument" == *.flatpak ]]; then
        printf 'bundle' > "$argument"
    fi
done
EOF
chmod +x "$work_dir/bin/flatpak-builder" "$work_dir/bin/flatpak"

export PATH="$work_dir/bin:$PATH"
export TEST_LOG_DIR="$work_dir"
export FLATPAK_ARCH=x86_64
export POTOO_FLATPAK_GPG_SIGNED=true
export POTOO_FLATPAK_GPG_FINGERPRINT=0123456789ABCDEF0123456789ABCDEF01234567
export POTOO_FLATPAK_GPG_HOME="$work_dir/gnupg"
export POTOO_FLATPAK_GPG_PUBLIC_KEY="$work_dir/public-key.asc"

bash "$work_dir/repo/packaging/linux/build-flatpak.sh"

grep -Fxq -- "--gpg-sign=$POTOO_FLATPAK_GPG_FINGERPRINT" "$work_dir/flatpak-builder.args" || {
    echo "flatpak-builder did not receive the GPG signing key." >&2
    exit 1
}
grep -Fxq -- "--gpg-homedir=$POTOO_FLATPAK_GPG_HOME" "$work_dir/flatpak-builder.args" || {
    echo "flatpak-builder did not receive the GPG home directory." >&2
    exit 1
}
grep -Fxq -- "--gpg-sign=$POTOO_FLATPAK_GPG_FINGERPRINT" "$work_dir/flatpak.args" || {
    echo "flatpak build-bundle did not receive the GPG signing key." >&2
    exit 1
}

echo "PASS: Flatpak repository commit and bundle receive the signing key."
