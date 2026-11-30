#!/usr/bin/env bash

set -euo pipefail
shopt -s nullglob

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
work_dir="$(mktemp -d)"
trap 'rm -rf "$work_dir"' EXIT

prefix="$work_dir/macports"
frameworks_dir="$work_dir/Potoo IDE.app/Contents/Frameworks"
macos_dir="$work_dir/Potoo IDE.app/Contents/MacOS"
plugin="$work_dir/Potoo IDE.app/Contents/Resources/lib/gstreamer-1.0/libgstaasink.dylib"
dependency="$prefix/lib/libgstbase-1.0.dylib"
mkdir -p "$work_dir/bin" "$prefix/lib" "$frameworks_dir" "$macos_dir" "$(dirname "$plugin")"
touch "$plugin" "$dependency"

cat > "$work_dir/bin/otool" <<'EOF'
#!/usr/bin/env bash
if [[ "$1" != "-L" ]]; then
    exit 2
fi

path="$2"
printf '%s:\n' "$path"
case "$path" in
    */libgstaasink.dylib)
        printf '    @rpath/libgstaasink.dylib (compatibility version 1.0.0, current version 1.0.0)\n'
        printf '    @rpath/libgstbase-1.0.dylib (compatibility version 1.0.0, current version 1.0.0)\n'
        printf '    /usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1.0.0)\n'
        ;;
    */libgstbase-1.0.dylib)
        printf '    @rpath/libgstbase-1.0.dylib (compatibility version 1.0.0, current version 1.0.0)\n'
        printf '    /usr/lib/libSystem.B.dylib (compatibility version 1.0.0, current version 1.0.0)\n'
        ;;
esac
EOF

cat > "$work_dir/bin/install_name_tool" <<'EOF'
#!/usr/bin/env bash
exit 0
EOF
chmod +x "$work_dir/bin/otool" "$work_dir/bin/install_name_tool"

runtime_functions="$(sed -n '/^is_system_dependency() {/,/^create_info_plist() {/p' \
    "$repo_root/packaging/macos/stage-runtime.sh" | sed '$d')"
if [[ -z "$runtime_functions" ]]; then
    echo "Could not load the runtime dependency functions." >&2
    exit 1
fi
eval "$runtime_functions"

PATH="$work_dir/bin:$PATH"
bundle_dependency_closure "$plugin"

if [[ ! -f "$frameworks_dir/libgstbase-1.0.dylib" ]]; then
    echo "The external GStreamer dependency was not copied into Frameworks." >&2
    exit 1
fi

echo "PASS: dylib identity is ignored while external dependencies are bundled."
