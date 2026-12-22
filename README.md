# lmix tools

Linux tools for NDI and OMT: monitor, test patterns, screen capture,
virtual camera, discovery, analysis, audio bridge, recorder, converter,
scopes and web viewer. One code base, two programs: `lmix-tools` with a
window, `lmix-toolsd` as a service and on the command line.

Sibling of [lmix](https://github.com/shrippen/lmix), the live mixer and
show controller; both share the GStreamer elements and parts of the UI.

Status: no tool yet; the OMT elements for GStreamer work. Requirements: `docs/LASTENHEFT.md`.

Build (Rust, GStreamer 1.24 or newer; Qt 6 for the window):

    cargo build                 # everything without Qt
    cargo build -p lmix-tools   # the window

OMT needs the official library, MIT, of which there are no Linux binaries:

    scripts/build-libomt.sh ~/.local/lib/omt     # clang, .NET 10 SDK, zlib
    export OMT_LIBRARY_PATH=~/.local/lib/omt GST_PLUGIN_PATH=$PWD/target/debug
    gst-launch-1.0 omtsink name=out omt-name=Test videotestsrc is-live=true ! out.video
    gst-launch-1.0 omtsrc address="$(hostname | tr a-z A-Z) (Test)" ! videoconvert ! autovideosink

It needs the Avahi service (`avahi-daemon`) and a kernel with IPv6. Its log:
`GST_DEBUG=omt:4`.

NDI® is a registered trademark of Vizrt NDI AB. lmix tools loads the NDI
runtime when it is installed and ships no part of it.

License: MIT.
