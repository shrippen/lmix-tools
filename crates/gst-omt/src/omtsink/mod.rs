//! `omtsink` sends picture and sound as one OMT source.
//!
//! ```text
//!  omtsink (bin, holds the Sender)
//!   ├─ sink pad "video" ──► stream sink ─┐
//!   └─ sink pad "audio" ──► stream sink ─┴─► Sender ──► network
//! ```
//!
//! Each stream sink is a basesink, so it keeps the pipeline's time; both
//! frames of one moment leave at that moment.

mod imp;
mod stream;

use gstreamer as gst;
use gstreamer::glib;
use gstreamer::prelude::*;

glib::wrapper! {
    pub struct OmtSink(ObjectSubclass<imp::OmtSink>)
        @extends gst::Bin, gst::Element, gst::Object;
}

pub fn register(plugin: &gst::Plugin) -> Result<(), glib::BoolError> {
    gst::Element::register(
        Some(plugin),
        "omtsink",
        gst::Rank::NONE,
        OmtSink::static_type(),
    )
}
