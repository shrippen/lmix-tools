#!/usr/bin/env bash
# Builds GStreamer's NDI plugin (gst-plugins-rs, MPL-2.0), which neither
# Arch nor Ubuntu packages:
#
#   scripts/build-gst-ndi.sh <folder>
#
# GST_PLUGIN_PATH=<folder> then tells GStreamer where it is. It holds no
# part of NDI: the runtime (libndi.so.6) comes with NDI's own SDK.
set -euo pipefail

VERSION=0.15.4
SHA256=d31649d4056f9aa3a7b2ddfc81ef2dc3156a214f50361e88226d2ebdf2e6a415

if [ $# -ne 1 ]; then
    echo "usage: scripts/build-gst-ndi.sh <folder>" >&2
    exit 2
fi
mkdir -p "$1"
out=$(realpath "$1")

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

curl -fsSL "https://static.crates.io/crates/gst-plugin-ndi/gst-plugin-ndi-$VERSION.crate" -o "$work/ndi.crate"
echo "$SHA256  $work/ndi.crate" | sha256sum --check --quiet
tar -xzf "$work/ndi.crate" -C "$work"

cd "$work/gst-plugin-ndi-$VERSION"
CARGO_TARGET_DIR="$work/target" cargo build --release --locked
cp "$work/target/release/libgstndi.so" "$out/"
