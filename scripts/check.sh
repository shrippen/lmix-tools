#!/usr/bin/env bash
# What CI checks, to run by hand as well:
#
#   scripts/check.sh core   structure limits; format, lints and tests of
#                           everything without Qt
#   scripts/check.sh omt    everything that needs the real libomt; itself needs
#                           Avahi and IPv6, and what build-libomt.sh needs
#                           unless OMT_LIBRARY_PATH names a built one
#   scripts/check.sh sound  the audio bridge between devices without hardware;
#                           needs what omt needs, PipeWire, its PulseAudio side
#                           and WirePlumber
#   scripts/check.sh ui     lints and tests of the window (needs Qt 6)
#   scripts/check.sh window the window with a source, on a screen nobody sees;
#                           needs what omt and ui need, Xvfb, openbox, xdotool
#                           and xrandr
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

with_omt() {
    local folder=${OMT_LIBRARY_PATH:-$PWD/target/omt}
    if [ ! -e "$folder/libomt.so" ]; then
        scripts/build-libomt.sh "$folder"
    fi
    export OMT_LIBRARY_PATH=$folder
    # The tools load the plugin's file, and test programs lie elsewhere.
    cargo build --locked -p gst-omt
    export GST_PLUGIN_PATH=${CARGO_TARGET_DIR:-$PWD/target}/debug
}

omt() {
    with_omt
    cargo test --locked -p gst-omt --test loop -- --ignored
    cargo test --locked -p lmix-netsource --test both -- --ignored
    cargo test --locked -p lmix-tools-core --test patterns --test monitor -- --ignored
    cargo test --locked -p lmix-toolsd --test cli -- --ignored
}

sound() {
    with_omt
    scripts/with-pipewire.sh \
        cargo test --locked -p lmix-tools-core --test bridge -- --ignored --test-threads=1
}

ui() {
    cargo clippy --locked -p lmix-tools --all-targets -- -D warnings
    cargo test --locked -p lmix-tools
}

window() {
    with_omt
    cargo build --locked -p lmix-tools
    export LMIX_TOOLS_PROGRAM=$GST_PLUGIN_PATH/lmix-tools LIBGL_ALWAYS_SOFTWARE=1
    # Full screen is the window manager's work. Xvfb 26 calls every screen
    # 1280x1024.
    xvfb-run -a -s "-screen 0 1280x1024x24" sh -c '
        openbox &
        cargo test --locked -p lmix-tools window_tests -- --ignored --test-threads=1
        result=$?
        kill $!
        exit $result'
}

case "${1:-}" in
    core) core ;;
    omt) omt ;;
    sound) sound ;;
    ui) ui ;;
    window) window ;;
    *) echo "usage: scripts/check.sh core|omt|sound|ui|window" >&2; exit 2 ;;
esac
