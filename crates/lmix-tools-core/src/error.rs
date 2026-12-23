use gstreamer as gst;
use gstreamer::glib;
use gstreamer::prelude::*;
use lmix_netsource::Missing;
use std::fmt;

/// Why a tool does not run, for the user to read.
#[derive(Debug)]
pub enum Error {
    /// A protocol cannot be used here.
    Missing(Missing),
    /// A setting nobody can work with.
    Setting(String),
    /// GStreamer's own words.
    Engine(String),
}

impl Error {
    pub(crate) fn from_message(message: &gst::Message) -> Self {
        let gst::MessageView::Error(error) = message.view() else {
            unreachable!("only errors are asked for");
        };
        let source = message.src().map(|source| source.name().to_string());
        Self::Engine(format!("{}: {}", source.unwrap_or_default(), error.error()))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(missing) => write!(f, "{}: {missing}", missing.protocol()),
            Self::Setting(text) | Self::Engine(text) => f.write_str(text),
        }
    }
}

impl std::error::Error for Error {}

impl From<Missing> for Error {
    fn from(missing: Missing) -> Self {
        Self::Missing(missing)
    }
}

impl From<glib::BoolError> for Error {
    fn from(error: glib::BoolError) -> Self {
        Self::Engine(error.message.to_string())
    }
}
