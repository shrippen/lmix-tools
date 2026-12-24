# lmix tools

Linux tools for NDI and OMT, for live productions. One code base, two programs: `lmix-tools`
with a window, `lmix-toolsd` as a service and on the command line.

- Monitor (window)
- Test patterns with tone
- Audio bridge between sound devices and network sources
- Source list and discovery servers
- `doctor`: checks whether the machine is ready
- OMT elements for GStreamer (`omtsrc`, `omtsink`)

Sibling of [lmix](https://github.com/shrippen/lmix), the live mixer and
show controller; both share the GStreamer elements and parts of the UI.

Requirements and planned tools: [`docs/LASTENHEFT.md`](docs/LASTENHEFT.md).

Build (Rust, GStreamer 1.24 or newer; Qt 6 for the window):

    cargo build                 # everything without Qt
    cargo build -p lmix-tools   # the window

Sources on the network, and the discovery servers of this user (shared with
every NDI and OMT program):

    lmix-toolsd sources
    lmix-toolsd discovery --ndi 10.0.0.1,10.0.0.2 --omt 10.0.0.3:6399

Is this machine ready? Checks runtime, libraries, network, ports and firewall,
says how to fix each problem and changes nothing. Exit code 1 if OMT cannot be
used at all (library, Avahi, IPv6, network, mDNS); closed or taken sender ports
are reported, but receiving works:

    lmix-toolsd doctor

Where only root reads the firewall's rules, keep your discovery server and
libraries in sight, which plain `sudo` loses:
`sudo --preserve-env=OMT_LIBRARY_PATH,NDI_RUNTIME_DIR_V6,GST_PLUGIN_PATH OMT_STORAGE_PATH=$HOME/.OMT lmix-toolsd doctor`.

The monitor shows a source with sound, levels, tally and guides. Keys: F full
screen, M mute, I values, Esc back. Options are kept per `--name`:

    lmix-tools --source "STUDIO (Camera 1)" --protocol omt --fullscreen one
    lmix-tools --name second --address 10.0.0.5:6400 --protocol omt

It needs Qt 6 and GStreamer's `qml6glsink` (gst-plugin-qml6).

A test picture and tone, on the command line or as a service
(`packaging/systemd/lmix-tools-pattern@.service`), whose YAML file takes the
same options (whatever has a `#` in quotes: `pattern: "#ff8000"`):

    lmix-toolsd pattern --name Stage --pattern motion --size 1280x720 --fps 59.94
    lmix-toolsd pattern --help

Sound between this machine and the network: a microphone, or what an output
plays, becomes a source; channels 1 and 2 of a source play on an output. A
device that goes ends the bridge, a source that goes is waited for. Only
without `--output` the sound moves on with the system's choice. Channels stay
as they are, unmixed: all of the input's or its first ones, at most 18. An
interface whose channels PipeWire would swap is refused; its profile "Pro
Audio" works.

    lmix-toolsd audio devices     # of two with one name, the second by its node.name
    lmix-toolsd audio send --input "USB Audio" --name Talkback --channels 1 --gain 6
    lmix-toolsd audio play --source "STUDIO (Camera 1)" --output "Headphones"

NDI needs its runtime (`libndi.so.6`, from NDI's SDK for Linux) and
GStreamer's plugin for it, which `scripts/build-gst-ndi.sh` builds.

OMT needs the official library, MIT, of which there are no Linux binaries:

    scripts/build-libomt.sh ~/.local/lib/omt     # clang, .NET 10 SDK, zlib
    export OMT_LIBRARY_PATH=~/.local/lib/omt GST_PLUGIN_PATH=$PWD/target/debug
    gst-launch-1.0 omtsink name=out omt-name=Test videotestsrc is-live=true ! out.video
    gst-launch-1.0 omtsrc address="$(hostname | tr a-z A-Z) (Test)" ! videoconvert ! autovideosink

It needs the Avahi service (`avahi-daemon`) and a kernel with IPv6. Its log:
`GST_DEBUG=omt:4`.

NDI® is a registered trademark of Vizrt NDI AB. lmix tools loads the NDI
runtime when it is installed and ships no part of it.

Checks as in CI: `scripts/check.sh core|omt|sound|ui|window` (what each needs is listed in the
script).

License: [MIT](LICENSE).
