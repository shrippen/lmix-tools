//! Where sound comes out: the system's outputs by their names.

use crate::{make, Error};
use gstreamer as gst;
use gstreamer::prelude::*;

/// What the sink holds, instead of GStreamer's 200 ms: the picture waits
/// for the sound.
const BUFFER_US: i64 = 40_000;
const PERIOD_US: i64 = 10_000;

fn devices() -> gst::glib::List<gst::Device> {
    let monitor = gst::DeviceMonitor::new();
    let _ = monitor.add_filter(Some("Audio/Sink"), None);
    monitor.devices()
}

/// The outputs of this machine.
pub fn outputs() -> Vec<String> {
    let devices = devices();
    devices
        .iter()
        .map(|device| device.display_name().to_string())
        .collect()
}

/// The sink of an output; `None` for the one the system prefers. That one
/// also takes over for an output that is gone, as the picture goes on.
pub fn sink(output: Option<&str>) -> Result<gst::Element, Error> {
    let devices = output.map(|_| devices()).unwrap_or_default();
    let device = devices
        .iter()
        .find(|device| Some(device.display_name().as_str()) == output);

    match device {
        Some(device) => Ok(device.create_element(None)?),
        None => make("autoaudiosink"),
    }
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

/// A row for each side, with a share of each channel.
fn first_two(channels: i32) -> gst::Array {
    let side = |heard: i32| {
        let heard = heard.min(channels - 1);
        gst::Array::new((0..channels).map(|channel| if channel == heard { 1f32 } else { 0.0 }))
    };
    gst::Array::new([side(0), side(1)])
}

/// Shortens the buffer of whatever sink the pipeline ends in; an
/// `autoaudiosink` picks it later.
pub fn hurry(pipeline: &gst::Pipeline) {
    pipeline.connect_deep_element_added(|_, _, element| {
        let has = |name| element.find_property(name).is_some();
        if has("buffer-time") && has("latency-time") {
            element.set_property("buffer-time", BUFFER_US);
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
