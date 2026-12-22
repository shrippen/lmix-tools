//! `omtsrc` receives an OMT source.
//!
//! ```text
//!  Receiver ─► video thread ─► pad "video" (UYVY, or BGRA with alpha)
//!           └► audio thread ─► pad "audio" (F32, interleaved)
//! ```
//!
//! A pad appears with its first frame, as only then its format is known. A
//! source that goes away ends nothing: the element waits and goes on when
//! it is back.

mod imp;
mod line;
mod stream;

use gstreamer as gst;
use gstreamer::glib;
use gstreamer::prelude::*;

glib::wrapper! {
    pub struct OmtSrc(ObjectSubclass<imp::OmtSrc>) @extends gst::Element, gst::Object;
}

pub fn register(plugin: &gst::Plugin) -> Result<(), glib::BoolError> {
    gst::Element::register(
        Some(plugin),
        "omtsrc",
        gst::Rank::NONE,
        OmtSrc::static_type(),
    )
}
