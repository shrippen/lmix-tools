#!/usr/bin/env bash
# Runs a command with a PipeWire of its own, without any hardware:
#   scripts/with-pipewire.sh cargo test …
#
#   Null Output (sink, `null-output`)   Null Input (source, `null-input`)
#
# Works with WirePlumber 0.4 and 0.5; only its routing runs, no monitors.
set -euo pipefail

if [ -z "${WITH_PIPEWIRE_BUS:-}" ]; then
    exec env WITH_PIPEWIRE_BUS=own dbus-run-session -- "$0" "$@"
fi

XDG_RUNTIME_DIR=$(mktemp -d)
export XDG_RUNTIME_DIR
trap 'kill $(jobs -p) 2>/dev/null || true; wait; rm -rf "$XDG_RUNTIME_DIR"' EXIT

wait_for() {
    for _ in $(seq 50); do
        if "$@" >/dev/null 2>&1; then return; fi
        sleep 0.2
    done
    echo "waited in vain: $*" >&2
    cat "$XDG_RUNTIME_DIR"/*.log >&2
    exit 1
}

null_device() {
    pw-cli create-node adapter "{ factory.name=support.null-audio-sink
        node.name=$1 node.description=\"$2\" media.class=$3
        object.linger=true audio.position=[FL FR] }" >/dev/null
}

pipewire >"$XDG_RUNTIME_DIR/pipewire.log" 2>&1 &
wait_for pw-cli info 0

if wireplumber --help | grep -q -- --profile; then
    routing=(--profile policy)
else
    routing=(--config-file policy.conf)
fi
# 0.4 has the system's choice of devices with the monitors only. Nothing of
# the user's is read or written.
mkdir -p "$XDG_RUNTIME_DIR/wireplumber/policy.lua.d"
cat >"$XDG_RUNTIME_DIR/wireplumber/policy.lua.d/80-choice.lua" <<'EOF'
load_module("metadata")
load_module("default-nodes", {})
EOF
XDG_CONFIG_HOME=$XDG_RUNTIME_DIR XDG_STATE_HOME=$XDG_RUNTIME_DIR \
    wireplumber "${routing[@]}" >"$XDG_RUNTIME_DIR/wireplumber.log" 2>&1 &
wait_for eval 'pw-cli ls Client | grep -q "application.name = \"WirePlumber"'

pipewire-pulse >"$XDG_RUNTIME_DIR/pulse.log" 2>&1 &
wait_for test -S "$XDG_RUNTIME_DIR/pulse/native"

null_device null-output "Null Output" Audio/Sink
null_device null-input "Null Input" Audio/Source/Virtual
wait_for eval 'pw-cli ls Node | grep -q null-input'

"$@"
