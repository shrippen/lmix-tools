#!/usr/bin/env bash
# Builds the official OMT library from source, as there are no Linux
# binaries of it:
#
#   scripts/build-libomt.sh <folder>
#
#   libomt.so   C interface to libomtnet, compiled ahead of time by .NET
#   libvmx.so   the codec, loaded by libomt.so
#
# All three are MIT (Open Media Transport Contributors). For x86-64.
#
# Needs git, clang and the .NET 10 SDK (Ubuntu: clang dotnet-sdk-10.0
# zlib1g-dev). OMT_LIBRARY_PATH=<folder> then tells gst-omt where they are.
set -euo pipefail

ORIGIN=https://github.com/openmediatransport
LIBOMT=b573b0d51243bd94034036a1486932a74a9a5243
LIBOMTNET=27aa7ee00ec7cf237a83911c7f9a13e260941e0f
LIBVMX=31724bb96530325a989bc157c8e07538d6f1c4db

if [ $# -ne 1 ]; then
    echo "usage: scripts/build-libomt.sh <folder>" >&2
    exit 2
fi
mkdir -p "$1"
out=$(realpath "$1")

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

fetch() {
    git init -q "$work/$1"
    git -C "$work/$1" fetch -q --depth 1 "$ORIGIN/$1" "$2"
    git -C "$work/$1" checkout -q FETCH_HEAD
}

fetch libomt "$LIBOMT"
fetch libomtnet "$LIBOMTNET" # libomt looks for it next to itself
fetch libvmx "$LIBVMX"

# Upstream's flags. The soname is ours: libomt asks for "libvmx" by name,
# and gst-omt loads it from its folder before.
(
    cd "$work/libvmx/src"
    clang++ -O3 -std=c++17 -fdeclspec -fPIC -mlzcnt -mavx2 -mbmi -shared \
        -Wl,-soname,libvmx.so \
        vmxcodec_x86.cpp vmxcodec_avx2.cpp vmxcodec.cpp -o "$out/libvmx.so"
)

export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
dotnet build "$work/libomtnet/libomtnet.csproj" -c Release -f netstandard2.0 -v quiet
dotnet publish "$work/libomt/libomt.sln" -r linux-x64 -c Release -v quiet
cp "$work/libomt/bin/Release/net10.0/linux-x64/native/libomt.so" "$out/"
