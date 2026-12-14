#!/bin/sh
set -eu

fail() {
    printf 'termora installer: %s\n' "$1" >&2
    exit 1
}

[ "$(uname -s)" = Linux ] || fail "this installer supports Linux only"
[ "$(uname -m)" = x86_64 ] || fail "this installer supports x86_64 only"
[ -n "${HOME:-}" ] || fail "HOME is not set"

for command_name in curl tar sha256sum install grep mktemp sed chmod mv; do
    command -v "$command_name" >/dev/null 2>&1 ||
        fail "required command not found: $command_name"
done

asset_name=termora-linux-x86_64.tar.gz
release_url=https://github.com/ayu-dash/termora/releases/latest/download
install_dir="$HOME/.local/bin"
data_dir=${XDG_DATA_HOME:-"$HOME/.local/share"}
case "$data_dir" in
    /*) ;;
    *) data_dir="$HOME/.local/share" ;;
esac
applications_dir="$data_dir/applications"
tmp_dir=$(mktemp -d "${TMPDIR:-/tmp}/termora-install.XXXXXX") ||
    fail "could not create a temporary directory"
cleanup() {
    rm -rf "$tmp_dir"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

curl -fsSL --retry 3 -o "$tmp_dir/$asset_name" "$release_url/$asset_name" ||
    fail "could not download the Termora release asset"
curl -fsSL --retry 3 -o "$tmp_dir/SHA256SUMS" "$release_url/SHA256SUMS" ||
    fail "could not download the Termora checksums"

(
    cd "$tmp_dir"
    grep -F "  $asset_name" SHA256SUMS | sha256sum -c -
) || fail "Termora release checksum verification failed"

archive_entries=$(tar -tzf "$tmp_dir/$asset_name") ||
    fail "could not inspect the Termora release archive"
[ "$archive_entries" = termora ] ||
    fail "unexpected contents in the Termora release archive"
tar -xzf "$tmp_dir/$asset_name" -C "$tmp_dir" ||
    fail "could not extract the Termora release binary"
[ -f "$tmp_dir/termora" ] && [ ! -L "$tmp_dir/termora" ] && [ -x "$tmp_dir/termora" ] ||
    fail "the downloaded Termora binary is missing or not executable"

mkdir -p "$install_dir" "$applications_dir"
install -m 755 "$tmp_dir/termora" "$install_dir/termora"

desktop_exec=$(printf '%s' "$install_dir/termora" | sed 's/\\/\\\\/g; s/"/\\"/g; s/%/%%/g')
desktop_file="$applications_dir/termora.desktop"
desktop_tmp="$desktop_file.tmp.$$"
trap 'cleanup; rm -f "$desktop_tmp"' EXIT
{
    printf '%s\n' \
        '[Desktop Entry]' \
        'Type=Application' \
        'Name=Termora' \
        'Comment=Terminal emulator' \
        "Exec=\"$desktop_exec\" --gui" \
        'Terminal=false' \
        'Categories=System;TerminalEmulator;'
} > "$desktop_tmp"
chmod 644 "$desktop_tmp"
mv -f "$desktop_tmp" "$desktop_file"
trap cleanup EXIT

printf 'Installed termora to %s\n' "$install_dir/termora"
printf 'Installed desktop launcher to %s\n' "$desktop_file"
case ":${PATH:-}:" in
    *":$install_dir:"*) ;;
    *) printf 'Add %s to PATH to run termora by name.\n' "$install_dir" ;;
esac
