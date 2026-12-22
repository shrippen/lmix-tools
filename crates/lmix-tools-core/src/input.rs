//! Receiving an NDI or OMT source: the start of every pipeline that shows
//! or plays one.

use crate::{link, make, Error};
use gstreamer as gst;
use gstreamer::prelude::*;
use lmix_netsource::{Protocol, Source};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Media {
    Video,
    Audio,
}

/// What to ask the source for: which picture beside the sound, or none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Stream {
    #[default]
    Full,
    /// Small and light on the network.
    Proxy,
    /// Sound alone.
    Sound,
}

/// `bandwidth` of `ndisrc`: NDI's own numbers.
const NDI_LOWEST: i32 = 0;
const NDI_SOUND: i32 = 10;
/// NDI waits for a lost source by itself. `ndisrc` would end the stream.
const NDI_PATIENCE_MS: u32 = u32::MAX;

/// Adds the receiver to `pipeline`. `attach` links each stream once it is
/// there, on a thread of the source.
///
/// ```text
///  omtsrc ──────────────┬─ video
///                       └─ audio
///  ndisrc ─ ndisrcdemux ┬─ video
///                       └─ audio
/// ```
pub fn add(
    pipeline: &gst::Pipeline,
    source: &Source,
    stream: Stream,
    attach: impl Fn(&gst::Pipeline, Media, &gst::Pad) -> Result<(), Error> + Send + Sync + 'static,
) -> Result<gst::Element, Error> {
    source.protocol.check()?;
    let receiver = source.receiver()?;

    let splitter = match source.protocol {
        Protocol::Omt => {
            receiver.set_property("preview", stream == Stream::Proxy);
            if stream == Stream::Sound {
                receiver.set_property_from_str("media", "audio");
            }
            pipeline.add(&receiver)?;
            receiver.clone()
        }
        Protocol::Ndi => {
            match stream {
                Stream::Full => {}
                Stream::Proxy => receiver.set_property("bandwidth", NDI_LOWEST),
                Stream::Sound => receiver.set_property("bandwidth", NDI_SOUND),
            }
            receiver.set_property("timeout", NDI_PATIENCE_MS);
            receiver.set_property("connect-timeout", NDI_PATIENCE_MS);
            let demux = make("ndisrcdemux")?;
            link(pipeline, &[&receiver, &demux])?;
            demux
        }
    };

    let weak = pipeline.downgrade();
    splitter.connect_pad_added(move |splitter, pad| {
        let media = match pad.name().as_str() {
            "video" => Media::Video,
            "audio" => Media::Audio,
            _ => return,
        };
        let Some(pipeline) = weak.upgrade() else {
            return;
        };
        if let Err(error) = attach(&pipeline, media, pad) {
            gst::element_error!(splitter, gst::CoreError::Negotiation, ("{error}"));
        }
    });
    Ok(receiver)
}
