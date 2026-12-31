#!/usr/bin/env bash
set -euo pipefail

build_dir="$(realpath "${1:?Usage: test-installed-flatpak.sh <finished-build-directory>}")"
work_dir="$(mktemp -d)"
export GNUPGHOME="$work_dir/keys" FLATPAK_USER_DIR="$work_dir/user"
mkdir -m 700 "$GNUPGHOME"
cleanup() {
    gpgconf --kill gpg-agent >/dev/null 2>&1 || true
    if [[ -n "${server_pid:-}" ]]; then kill "$server_pid" 2>/dev/null || true; fi
    rm -rf "$work_dir"
}
trap cleanup EXIT

gpg --batch --passphrase '' --quick-generate-key 'Package test <package-test@example.invalid>' ed25519 sign 1d >/dev/null 2>&1
gpg --batch --passphrase '' --quick-generate-key 'Other test <other-test@example.invalid>' ed25519 sign 1d >/dev/null 2>&1
key="$(gpg --batch --with-colons --list-keys package-test | awk -F: '$1=="fpr"{print $10;exit}')"
other="$(gpg --batch --with-colons --list-keys other-test | awk -F: '$1=="fpr"{print $10;exit}')"
gpg --batch --armor --export "$key" > "$work_dir/key.asc"
gpg --batch --armor --export "$other" > "$work_dir/other.asc"
flatpak build-export --gpg-sign="$key" --gpg-homedir="$GNUPGHOME" "$work_dir/repo" "$build_dir" stable
flatpak build-bundle --arch="$(uname -m)" --gpg-sign="$key" --gpg-homedir="$GNUPGHOME" \
    --gpg-keys="$work_dir/key.asc" "$work_dir/repo" "$work_dir/test.flatpak" io.github.diegopn.potooide stable
if flatpak --user install --assumeyes --noninteractive --no-deps --bundle \
    --gpg-file="$work_dir/other.asc" "$work_dir/test.flatpak" >/dev/null 2>&1; then
    echo "An incorrect signing key was accepted." >&2
    exit 1
fi
flatpak --user install --assumeyes --noninteractive --no-deps --bundle \
    --gpg-file="$work_dir/key.asc" "$work_dir/test.flatpak"

python3 - "$work_dir/port" <<'PY' &
import http.server
import sys

class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b"network-ok")

server = http.server.HTTPServer(("127.0.0.1", 0), Handler)
with open(sys.argv[1], "w") as output:
    output.write(str(server.server_port))
server.handle_request()
PY
server_pid=$!
for attempt in $(seq 1 100); do
    [[ -s "$work_dir/port" ]] && break
    sleep 0.1
done
port="$(cat "$work_dir/port")"
flatpak run --command=bash io.github.diegopn.potooide -c \
    'exec 3<>/dev/tcp/127.0.0.1/$1; printf "GET / HTTP/1.0\r\nHost: localhost\r\n\r\n" >&3; cat <&3' \
    _ "$port" > "$work_dir/response"
grep -q network-ok "$work_dir/response"
printf 'Installed bytes: '
flatpak --user info --show-size io.github.diegopn.potooide
stat -c 'Bundle bytes: %s' "$work_dir/test.flatpak"
echo "PASS: expected key accepted, incorrect key rejected, sandbox network available."
