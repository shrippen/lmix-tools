//! GStreamer plugin for Open Media Transport (OMT). lmix-tools and lmix
//! load it at runtime (LASTENHEFT §6.3); neither links it.
//!
//! `omtsrc` receives a source, `omtsink` sends one, and the device provider
//! lists the sources on the network. All three need libomt at runtime.

mod formats;
mod omt;
mod omtsink;
mod omtsrc;
mod provider;
mod quality;
mod timeline;

use gstreamer as gst;
use gstreamer::glib;

fn plugin_init(plugin: &gst::Plugin) -> Result<(), glib::BoolError> {
    omtsrc::register(plugin)?;
    omtsink::register(plugin)?;
    provider::register(plugin)
}

gst::plugin_define!(
    omt,
    env!("CARGO_PKG_DESCRIPTION"),
    plugin_init,
    concat!(env!("CARGO_PKG_VERSION"), "-", env!("COMMIT_ID")),
    "MIT/X11",
    env!("CARGO_PKG_NAME"),
    env!("CARGO_PKG_NAME"),
    env!("CARGO_PKG_REPOSITORY"),
    env!("BUILD_REL_DATE")
);
