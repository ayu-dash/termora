#!/bin/sh
set -eu

repo_root=$(CDPATH= cd "$(dirname "$0")/.." && pwd)
tmp_dir=$(mktemp -d)
trap 'rm -rf "$tmp_dir"' EXIT HUP INT TERM
home_dir="$tmp_dir/home with spaces"
data_dir="$tmp_dir/data with spaces"
asset_dir="$tmp_dir/assets"
mkdir -p "$tmp_dir/bin" "$home_dir/.config/termora" "$asset_dir/package"
printf 'preserve this config\n' > "$home_dir/.config/termora/config.toml"
cat > "$asset_dir/package/termora" <<'SH'
#!/bin/sh
printf 'termora binary works\n'
SH
chmod +x "$asset_dir/package/termora"
tar -czf "$asset_dir/termora-linux-x86_64.tar.gz" -C "$asset_dir/package" termora
(cd "$asset_dir" && sha256sum termora-linux-x86_64.tar.gz > SHA256SUMS)

cat > "$tmp_dir/bin/curl" <<'SH'
#!/bin/sh
set -eu
output=
url=
while [ "$#" -gt 0 ]; do
    case "$1" in
        -o|--output) output=$2; shift 2 ;;
        --retry|-H|--header) shift 2 ;;
        -*) shift ;;
        *) url=$1; shift ;;
    esac
done
printf '%s\n' "$url" >> "$CURL_URLS"
case "$url" in
    */termora-linux-x86_64.tar.gz) cp "$INSTALL_TEST_ASSETS/termora-linux-x86_64.tar.gz" "$output" ;;
    */SHA256SUMS) cp "$INSTALL_TEST_ASSETS/SHA256SUMS" "$output" ;;
    *) printf 'unexpected download URL: %s\n' "$url" >&2; exit 1 ;;
esac
SH
cat > "$tmp_dir/bin/cargo" <<'SH'
#!/bin/sh
printf 'installer must not invoke Cargo\n' >&2
exit 90
SH
cat > "$tmp_dir/bin/pkg-config" <<'SH'
#!/bin/sh
printf 'installer must not require GTK4 development files\n' >&2
exit 91
SH
chmod +x "$tmp_dir/bin/curl" "$tmp_dir/bin/cargo" "$tmp_dir/bin/pkg-config"

HOME="$home_dir" \
XDG_DATA_HOME="$data_dir" \
PATH="$tmp_dir/bin:$PATH" \
CURL_URLS="$tmp_dir/curl-urls" \
INSTALL_TEST_ASSETS="$asset_dir" \
sh "$repo_root/install.sh"

test -x "$home_dir/.local/bin/termora"
test "$("$home_dir/.local/bin/termora")" = 'termora binary works'
grep -Fxq 'https://github.com/ayu-dash/termora/releases/latest/download/termora-linux-x86_64.tar.gz' \
    "$tmp_dir/curl-urls"
grep -Fxq 'https://github.com/ayu-dash/termora/releases/latest/download/SHA256SUMS' \
    "$tmp_dir/curl-urls"
grep -Fq "Exec=\"$home_dir/.local/bin/termora\" --gui" \
    "$data_dir/applications/termora.desktop"
test "$(cat "$home_dir/.config/termora/config.toml")" = 'preserve this config'

printf '#!/bin/sh\nprintf "old termora binary\\n"\n' > "$home_dir/.local/bin/termora"
chmod +x "$home_dir/.local/bin/termora"
printf 'corrupted archive\n' > "$asset_dir/termora-linux-x86_64.tar.gz"
if HOME="$home_dir" \
    XDG_DATA_HOME="$data_dir" \
    PATH="$tmp_dir/bin:$PATH" \
    CURL_URLS="$tmp_dir/curl-urls" \
    INSTALL_TEST_ASSETS="$asset_dir" \
    sh "$repo_root/install.sh" > "$tmp_dir/checksum-error.log" 2>&1; then
    printf 'installer unexpectedly accepted a checksum mismatch\n' >&2
    exit 1
fi
grep -Fq 'FAILED' "$tmp_dir/checksum-error.log"
test "$("$home_dir/.local/bin/termora")" = 'old termora binary'
