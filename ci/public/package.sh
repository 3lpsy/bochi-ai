#!/bin/sh
set -eu
target=${CARGO_TARGET_DIR:-target}
server="$target/release/bochi-ai-server"
[ "$(uname -s)" = Linux ] && [ -x "$server" ] || {
    echo 'Build the native Linux server first.' >&2
    exit 2
}
work=$(mktemp -d "$target/bochi-package.XXXXXX")
trap 'rm -rf "$work"' EXIT
name="bochi-ai-linux-$(uname -m)"
mkdir -p "$work/$name/bin" "$work/$name/dist" "$work/$name/licenses"
cp "$server" "$work/$name/bin/"
[ "$#" -gt 0 ] || set -- just public-ui-build
BOCHI_WEB_OUT="$work/$name/dist" "$@"
cp README.md config.example.toml "$work/$name/"
cp routes/catalog/OPENAI-LICENSE.txt "$work/$name/licenses/"
tar -C "$work" --sort=name --owner=0 --group=0 --numeric-owner --mtime=@0 -czf "$work/$name.tar.gz" "$name"
mv "$work/$name.tar.gz" "$target/$name.tar.gz"
(cd "$target" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
printf '%s\n' "$target/$name.tar.gz"
