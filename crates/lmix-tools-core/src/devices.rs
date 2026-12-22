//! The sound devices of this machine, by their names. PipeWire's virtual
//! ones are among them.

use crate::{make, Error};
use gstreamer as gst;
use gstreamer::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Input,
    Output,
}

/// PipeWire's own name of a device, e.g. `alsa_output.usb-…`.
const NODE_NAME: &str = "node.name";
const NODE_CLASS: &str = "media.class";
/// Its channels: their number, or else their places, `[ FL FR ]` or `FL,FR`.
const NODE_CHANNELS: &str = "audio.channels";
const NODE_PLACES: &str = "audio.position";
const PREFERRED: &str = "is-default";
const OUTPUTS: &str = "Audio/Sink";

/// PipeWire's PulseAudio side takes that many, and two if it does not know.
pub const MAX_CHANNELS: i32 = 18;
const STEREO: i32 = 2;

/// What becomes of the sound when its device goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnLoss {
    /// It ends with an error.
    End,
    /// It moves to the device the system then prefers.
    Move,
}

/// Where sound comes from.
pub struct Input {
    pub element: gst::Element,
    /// Its channels, each as it is.
    pub caps: gst::Caps,
}

fn list(way: Way) -> Vec<gst::Device> {
    let class = match way {
        Way::Input => "Audio/Source",
        Way::Output => OUTPUTS,
    };
    let monitor = gst::DeviceMonitor::new();
    let _ = monitor.add_filter(Some(class), None);
    // Only a started one learns which the system prefers.
    let _ = monitor.start();
    let devices = monitor.devices().into_iter();
    monitor.stop();
    // NDI and OMT sources give sound too, but are no part of this machine.
    devices
        .filter(|device| !device.has_classes("Network"))
        .collect()
}

/// Each once, though PipeWire and its PulseAudio side both list them. The
/// second of two with one name goes by its `node.name`.
pub fn names(way: Way) -> Vec<String> {
    let mut seen = Vec::new();
    let mut names = Vec::new();
    for device in list(way) {
        let name = device.display_name().to_string();
        let node = node_name(&device);
        let this = (name.clone(), node.clone());
        if seen.contains(&this) {
            continue;
        }
        seen.push(this);

        match node {
            Some(node) if names.contains(&name) => names.push(node),
            _ => names.push(name),
        }
    }
    names
}

fn property(device: &gst::Device, name: &str) -> Option<String> {
    device.properties()?.get(name).ok()
}

fn node_name(device: &gst::Device) -> Option<String> {
    property(device, NODE_NAME)
}

fn find(way: Way, name: &str) -> Option<gst::Device> {
    list(way)
        .into_iter()
        .find(|device| device.display_name() == name || node_name(device).as_deref() == Some(name))
}

fn preferred(way: Way) -> Option<gst::Device> {
    list(way).into_iter().find(|device| {
        let properties = device.properties();
        properties.is_some_and(|all| all.get(PREFERRED) == Ok(true))
    })
}

fn channels(device: &gst::Device) -> i32 {
    if let Some(count) = property(device, NODE_CHANNELS).and_then(|count| count.parse().ok()) {
        return count;
    }
    let Some(places) = property(device, NODE_PLACES) else {
        return STEREO;
    };
    let places = places.split(|c: char| !c.is_alphanumeric());
    places.filter(|place| !place.is_empty()).count() as i32
}

/// Caps' fields for channels that are neither mixed nor left out.
/// PulseAudio takes no more than six without a place for each: these are
/// the first it knows of GStreamer's.
pub fn separate(channels: i32) -> Result<String, Error> {
    const UNKNOWN: [u32; 3] = [9, 18, 19];
    if !(1..=MAX_CHANNELS).contains(&channels) {
        let text = format!("{channels} channels: 1 to {MAX_CHANNELS} can be sent");
        return Err(Error::Setting(text));
    }
    let places = (0..).filter(|place| !UNKNOWN.contains(place));
    let mask: u64 = places.take(channels as usize).map(|place| 1 << place).sum();
    Ok(format!(
        "channels={channels},channel-mask=(bitmask){mask:#x}"
    ))
}

/// The source of an input, or of the one the system prefers. An output of
/// PipeWire's works too: what is played there. It gives the first
/// `count` channels, or all; it ends with its device.
pub fn input(name: Option<&str>, count: Option<i32>) -> Result<Input, Error> {
    let device = match name {
        Some(name) => find(Way::Input, name).or_else(|| find(Way::Output, name)),
        None => preferred(Way::Input),
    };
    let device = device.ok_or_else(|| {
        Error::Setting(match name {
            Some(name) => format!("There is no sound input \"{name}\""),
            None => "The system prefers no sound input: name one".to_owned(),
        })
    })?;
    let count = separate(count.unwrap_or_else(|| channels(&device)))?;
    let caps = format!("audio/x-raw,{count}");
    let caps = caps.parse().expect("caps of ours");

    // PipeWire's PulseAudio side: its own plugin (1.0) takes a virtual input
    // for an output, and `pipewiresrc` (1.6) now and then loses a third of
    // the sound for good.
    if let (Some(node), Ok(source)) = (node_name(&device), make("pulsesrc")) {
        let played = property(&device, NODE_CLASS).as_deref() == Some(OUTPUTS);
        let name = if played {
            format!("{node}.monitor")
        } else {
            node
        };
        source.set_property("device", name);
        set_stream(&source, &[&STAY[..], &["stream.dont-remix"]].concat());
        let element = source;
        return Ok(Input { element, caps });
    }
    let element = device.create_element(None)?;
    Ok(Input { element, caps })
}

/// The sink of an output.
pub fn output(name: &str, on_loss: OnLoss) -> Result<gst::Element, Error> {
    let device = find(Way::Output, name)
        .ok_or_else(|| Error::Setting(format!("There is no sound output \"{name}\"")))?;

    // `pipewiresink` (1.0 and 1.6) drops sound under load, and can wait for
    // a graph that waits for it. PipeWire's PulseAudio side does neither.
    if let (Some(node), Ok(sink)) = (node_name(&device), make("pulsesink")) {
        sink.set_property("device", node);
        if on_loss == OnLoss::End {
            set_stream(&sink, &STAY);
        }
        return Ok(sink);
    }
    Ok(device.create_element(None)?)
}

/// PipeWire moves a stream whose device goes to another one: a microphone
/// nobody chose would be on air. With these it ends with an error instead.
const STAY: [&str; 2] = ["node.dont-reconnect", "node.dont-fallback"];

fn set_stream(element: &gst::Element, names: &[&str]) {
    let mut properties = gst::Structure::new_empty("props");
    for name in names {
        properties.set(*name, "true");
    }
    element.set_property("stream-properties", properties);
}
