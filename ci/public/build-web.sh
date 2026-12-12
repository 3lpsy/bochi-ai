#!/bin/sh
set -eu
profile=wasm-release
default_out=dist
fetch_rum=1
if [ "${1:-}" = --preview ]; then
    profile=wasm-preview
    default_out=dist-preview
    fetch_rum=0
    shift
fi
export npm_config_registry="${npm_config_registry:-https://registry.npmjs.org/}"
target=${CARGO_TARGET_DIR:-target}
out=${BOCHI_WEB_OUT:-$default_out}
bindgen_version=$(wasm-bindgen --version)
[ "$bindgen_version" = 'wasm-bindgen 0.2.125' ] || { echo 'Install wasm-bindgen-cli 0.2.125.' >&2; exit 2; }
[ "$#" -gt 0 ] || set -- cargo
"$@" build --locked --profile "$profile" --target wasm32-unknown-unknown -p bochi-ai-webui-app
mkdir -p "$out/licenses"
cp routes/catalog/OPENAI-LICENSE.txt "$out/licenses/"
wasm-bindgen --target web --no-typescript --out-name webui --out-dir "$out" "$target/wasm32-unknown-unknown/$profile/bochi-ai-webui-app.wasm"
cp -R webui/app/assets/. "$out/"
if [ "$fetch_rum" -eq 1 ]; then
    RUM_SDK_CACHE=${RUM_SDK_CACHE:-"$target/rum-sdk"} sh webui/rum/fetch-rum-sdk.sh webui/rum/rum-sdk.toml "$out/vendor"
fi
