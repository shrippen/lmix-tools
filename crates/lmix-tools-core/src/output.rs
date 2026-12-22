//! Sending as NDI, OMT or both: the end of every pipeline that makes a
//! source.

use crate::{link, make, Error};
use gstreamer as gst;
use gstreamer::prelude::*;
use lmix_netsource::Protocol;

/// Adds the senders to `pipeline`; all announce `name`. `video` and `audio`
/// each feed all of them.
///
/// ```text
///  video ─ tee ┬─ queue ─ omtsink.video
///              └─ queue ─ ndisinkcombiner.video ─ ndisink
///  audio ─ tee ┬─ queue ─ omtsink.audio
///              └─ queue ─ ndisinkcombiner.audio
/// ```
pub fn add(
    pipeline: &gst::Pipeline,
    protocols: &[Protocol],
    name: &str,
    video: &gst::Element,
    audio: &gst::Element,
) -> Result<(), Error> {
    let video_tee = make("tee")?;
    let audio_tee = make("tee")?;
    pipeline.add_many([&video_tee, &audio_tee])?;
    video.link(&video_tee)?;
    audio.link(&audio_tee)?;

    for protocol in protocols {
        protocol.check()?;
        let sender = sender(pipeline, *protocol, name)?;

        for (tee, pad) in [(&video_tee, "video"), (&audio_tee, "audio")] {
            let queue = make("queue")?;
            pipeline.add(&queue)?;
            tee.link(&queue)?;
            queue.link_pads(Some("src"), &sender, Some(pad))?;
        }
    }
    Ok(())
}

/// The element with the pads `video` and `audio`.
fn sender(pipeline: &gst::Pipeline, protocol: Protocol, name: &str) -> Result<gst::Element, Error> {
    match protocol {
        Protocol::Omt => {
            let sink = make("omtsink")?;
            sink.set_property("omt-name", name);
            pipeline.add(&sink)?;
            Ok(sink)
        }
        Protocol::Ndi => {
            let combiner = make("ndisinkcombiner")?;
            let sink = make("ndisink")?;
            sink.set_property("ndi-name", name);
            link(pipeline, &[&combiner, &sink])?;
            Ok(combiner)
        }
    }
}

/// The protocols to send with when none is asked for: all that work here.
pub fn available() -> Result<Vec<Protocol>, Error> {
    let working: Vec<_> = Protocol::ALL
        .into_iter()
        .filter(|protocol| protocol.check().is_ok())
        .collect();
    if working.is_empty() {
        // OMT is the one that can be had without a licence.
        Protocol::Omt.check()?;
    }
    Ok(working)
}
