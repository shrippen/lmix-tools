# lmix tools

Linux tools for NDI and OMT: monitor, test patterns, screen capture,
virtual camera, discovery, analysis, audio bridge, recorder, converter,
scopes and web viewer. One code base, two programs: `lmix-tools` with a
window, `lmix-toolsd` as a service and on the command line.

Sibling of [lmix](https://github.com/shrippen/lmix), the live mixer and
show controller; both share the GStreamer elements and parts of the UI.

Status: skeleton, no tool yet. Requirements: `docs/LASTENHEFT.md`.

Build (Rust, GStreamer 1.24 or newer; Qt 6 for the window):

    cargo build                 # everything without Qt
    cargo build -p lmix-tools   # the window

NDI® is a registered trademark of Vizrt NDI AB. lmix tools loads the NDI
runtime when it is installed and ships no part of it.

License: MIT.
