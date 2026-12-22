//! Where the monitor's sound comes out.

use crate::devices::{self, OnLoss};
use crate::{make, Error};
use gstreamer as gst;
use gstreamer::prelude::*;

const PERIOD_US: i64 = 10_000;

/// What the sink holds, instead of GStreamer's 200 ms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Buffer {
    /// The picture waits for the sound.
    Short,
    /// Sound alone: rides out a busy machine.
    Safe,
}

impl Buffer {
    fn microseconds(self) -> i64 {
        match self {
            Self::Short => 40_000,
            Self::Safe => 100_000,
        }
    }
}

/// The sink of an output; `None` for the one the system prefers. That one
/// also takes over for an output that is gone or does not open, as the
/// picture goes on.
pub fn sink(output: Option<&str>) -> Result<gst::Element, Error> {
    let chosen = output.and_then(|name| devices::output(name, OnLoss::Move).ok());
    match chosen.filter(opens) {
        Some(sink) => Ok(sink),
        None => make("autoaudiosink"),
    }
}

/// PipeWire lists an output even when its PulseAudio side, which plays it,
/// is not there.
fn opens(sink: &gst::Element) -> bool {
    let opened = sink.set_state(gst::State::Ready).is_ok();
    let _ = sink.set_state(gst::State::Null);
    opened
}

/// Has `convert` give the first two channels of what arrives at `pad`; a
/// single one goes to both sides. Beyond two, network sources number their
/// channels without a place in the room, and `audioconvert` alone then
/// refuses a stereo output.
pub fn hear_two(pad: &gst::Pad, convert: &gst::Element) {
    let convert = convert.downgrade();
    pad.add_probe(gst::PadProbeType::EVENT_DOWNSTREAM, move |_, info| {
        let caps = match info.event().map(|event| event.view()) {
            Some(gst::EventView::Caps(event)) => event.caps(),
            _ => return gst::PadProbeReturn::Ok,
        };
        let channels = caps
            .structure(0)
            .and_then(|caps| caps.get::<i32>("channels").ok());
        if let (Some(channels), Some(convert)) = (channels, convert.upgrade()) {
            convert.set_property("mix-matrix", first_two(channels));
        }
        gst::PadProbeReturn::Ok
    });
}

fn first_two(channels: i32) -> gst::Array {
    let channels = channels.max(1) as usize;
    pick(channels, &[0, 1.min(channels - 1)])
}

/// `audioconvert`'s matrix that gives some of `channels`: a row for each,
/// with its share of every one that arrives.
pub fn pick(channels: usize, picked: &[usize]) -> gst::Array {
    let row = |picked: usize| {
        gst::Array::new((0..channels).map(|channel| if channel == picked { 1f32 } else { 0.0 }))
    };
    gst::Array::new(picked.iter().map(|picked| row(*picked)))
}

/// `volume` can lift by this much.
pub const MAX_GAIN_DB: f64 = 20.0;

pub fn amplify(volume: &gst::Element, db: f64) {
    volume.set_property("volume", 10f64.powf(db.min(MAX_GAIN_DB) / 20.0));
}

/// Sets the buffer of whatever sink the pipeline ends in; an
/// `autoaudiosink` picks it later.
pub fn set_buffer(pipeline: &gst::Pipeline, buffer: Buffer) {
    pipeline.connect_deep_element_added(move |_, _, element| {
        let has = |name| element.find_property(name).is_some();
        if has("buffer-time") && has("latency-time") {
            element.set_property("buffer-time", buffer.microseconds());
            element.set_property("latency-time", PERIOD_US);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_its_output_the_sound_goes_to_the_systems() {
        crate::start_engine().unwrap();

        assert!(sink(Some("Unplugged")).is_ok());
    }
}
