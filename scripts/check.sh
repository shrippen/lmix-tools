#!/usr/bin/env bash
# What CI checks, to run by hand as well:
#
#   scripts/check.sh core   structure limits; format, lints and tests of
#                           everything without Qt
#   scripts/check.sh omt    everything that needs the real libomt; itself needs
#                           Avahi and IPv6, and what build-libomt.sh needs
#                           unless OMT_LIBRARY_PATH names a built one
#   scripts/check.sh ui     lints and tests of the window (needs Qt 6)
set -euo pipefail
cd "$(dirname "$0")/.."

core() {
    pipx run tools/structure-check.py
    cargo fmt --all --check
    cargo clippy --locked --all-targets -- -D warnings
    # The plugin's file (cdylib) is no test target; its test loads it.
    cargo build --locked
    cargo test --locked
}

omt() {
    local folder=${OMT_LIBRARY_PATH:-$PWD/target/omt}
    if [ ! -e "$folder/libomt.so" ]; then
        scripts/build-libomt.sh "$folder"
    fi
    export OMT_LIBRARY_PATH=$folder
    # The tools load the plugin's file, and test programs lie elsewhere.
    cargo build --locked
    export GST_PLUGIN_PATH=${CARGO_TARGET_DIR:-$PWD/target}/debug
    cargo test --locked -p gst-omt --test loop -- --ignored
    cargo test --locked -p lmix-netsource --test both -- --ignored
    cargo test --locked -p lmix-tools-core --test patterns -- --ignored
    cargo test --locked -p lmix-toolsd --test cli -- --ignored
}

ui() {
    cargo clippy --locked -p lmix-tools --all-targets -- -D warnings
    cargo test --locked -p lmix-tools
}

case "${1:-}" in
    core) core ;;
    omt) omt ;;
    ui) ui ;;
    *) echo "usage: scripts/check.sh core|omt|ui" >&2; exit 2 ;;
esac
