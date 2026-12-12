set shell := ["bash", "-euo", "pipefail", "-c"]
set positional-arguments

import? '.forgejo/forge-ci.just'

default:
    @just --list

[group('cargo')]
cargo-fmt:
    cargo fmt --all

[group('cargo')]
cargo-fmt-check:
    cargo fmt --all -- --check

[group('cargo')]
cargo-check:
    just _cargo check --workspace --locked

[group('cargo')]
cargo-clippy:
    just _cargo clippy --workspace --all-targets --locked -- -D warnings

[group('cargo')]
cargo-test *args:
    just _cargo test --workspace --locked "$@"

[group('cargo')]
cargo-build:
    just _cargo build --locked -p bochi-ai-server

[group('cargo')]
cargo-build-release:
    just _cargo build --release --locked -p bochi-ai-server

[group('cargo')]
cargo-ui-check:
    just _cargo clippy --locked --target wasm32-unknown-unknown -p bochi-ai-webui-app -- -D warnings

[group('cargo')]
cargo-ui-build:
    #!/bin/sh
    set -eu
    export npm_config_registry="${npm_config_registry:-${NPM_REGISTRY:?Set the npm mirror URL}}"
    if [ "${CARGO_NET_OFFLINE:-}" = true ]; then
        exec sh ci/public/build-web.sh cargo --offline
    fi
    exec sh ci/public/build-web.sh just _cargo

# Fast incremental web bundle into dist-preview/ for local previews and screenshot captures.
[group('cargo')]
cargo-ui-build-preview:
    #!/bin/sh
    set -eu
    if [ "${CARGO_NET_OFFLINE:-}" = true ]; then
        exec sh ci/public/build-web.sh --preview cargo --offline
    fi
    export DEPENDENCY_INDEX="${DEPENDENCY_INDEX:-${CARGO_REGISTRIES_CHILLED_PROXY_INDEX:-}}"
    if [ -n "$DEPENDENCY_INDEX" ]; then
        exec sh ci/public/build-web.sh --preview just _cargo
    fi
    exec sh ci/public/build-web.sh --preview cargo

[group('node')]
node-test-rum:
    node --test webui/rum/tests/*.test.mjs

# The design mocks use the shipped kit markup: no native selects, switches for settings.
[group('node')]
node-test-design:
    node --test ci/public/design.test.mjs

[group('cargo')]
cargo-package: cargo-build-release
    sh ci/public/package.sh just cargo-ui-build

[group('docker-cargo')]
docker-cargo-build:
    just _docker cargo-build

[group('docker-cargo')]
docker-cargo-build-release:
    just _docker cargo-build-release

[group('docker-cargo')]
docker-cargo-ui-check:
    just _docker cargo-ui-check

[group('docker-cargo')]
docker-cargo-ui-build:
    just _docker cargo-ui-build

[group('docker-cargo')]
docker-cargo-package:
    just _docker cargo-package

[group('docker-node')]
docker-node-test-rum:
    just _docker node-test-rum

[group('docker-node')]
docker-node-test-design:
    just _docker node-test-design

[group('public')]
public-build:
    cargo build --locked --release -p bochi-ai-server

[group('public')]
public-ui-build:
    sh ci/public/build-web.sh

[group('public')]
public-check:
    cargo check --workspace --locked
    cargo clippy --locked --target wasm32-unknown-unknown -p bochi-ai-webui-app -- -D warnings

[group('public')]
public-test *args:
    cargo test --workspace --locked "$@"
    just node-test-rum

[group('public')]
public-package: public-build
    sh ci/public/package.sh
