//! Pictures into a QML item, through OpenGL and without a copy.

use gstreamer as gst;
use gstreamer::prelude::*;
use lmix_tools_core::Error;
use std::ffi::c_void;

/// A `GstGLQt6VideoItem` in some window.
pub struct Screen {
    item: *mut c_void,
}

impl Screen {
    /// # Safety
    /// `item` is a `GstGLQt6VideoItem` that outlives this and every
    /// pipeline with its sink.
    pub unsafe fn new(item: *mut c_void) -> Self {
        Self { item }
    }

    pub fn is(&self, item: *mut c_void) -> bool {
        self.item == item
    }

    /// `glupload ─ glcolorconvert ─ qml6glsink`
    pub fn sink(&self) -> Result<gst::Element, Error> {
        let make = |name: &str| {
            let made = gst::ElementFactory::make(name).build();
            made.map_err(|_| Error::Engine(format!("GStreamer has no element \"{name}\"")))
        };
        let bin = gst::Bin::new();
        let (upload, convert) = (make("glupload")?, make("glcolorconvert")?);
        let sink = make("qml6glsink")?;
        // A source without a picture must not hold up the sound.
        sink.set_property("async", false);
        sink.set_property("widget", self.item as gst::glib::Pointer);

        bin.add_many([&upload, &convert, &sink])?;
        gst::Element::link_many([&upload, &convert, &sink])?;
        let first = upload.static_pad("sink").expect("it takes a stream");
        bin.add_pad(&gst::GhostPad::with_target(&first)?)?;
        Ok(bin.upcast())
    }
}
