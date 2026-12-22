#!/usr/bin/env bash
# What CI checks, to run by hand as well:
#
#   scripts/check.sh core   structure limits; format, lints and tests of
#                           everything without Qt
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

ui() {
    cargo clippy --locked -p lmix-tools --all-targets -- -D warnings
    cargo test --locked -p lmix-tools
}

case "${1:-}" in
    core) core ;;
    ui) ui ;;
    *) echo "usage: scripts/check.sh core|ui" >&2; exit 2 ;;
esac
