#!/usr/bin/env bash
# Copies Kante's QML module (RULES.md, GUI rule) into the window's program,
# which carries it in its resources. Never edit the copy: change Kante and
# run this again.
#
#   scripts/sync-kante.sh          from ../Kante
#   KANTE=<checkout> scripts/sync-kante.sh
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
kante=${KANTE:-$here/../Kante}
copy=$here/crates/lmix-tools/qml/Kante

if [ ! -f "$kante/qml/Kante/qmldir" ]; then
    echo "Kante not found at $kante (set KANTE)" >&2
    exit 1
fi
rm -rf "$copy"
mkdir -p "$copy"
cp -r "$kante/qml/Kante/." "$copy/"
cp "$kante/LICENSE" "$copy/"
git -C "$kante" rev-parse --short HEAD > "$copy/VERSION"
echo "Kante $(cat "$copy/VERSION")"
