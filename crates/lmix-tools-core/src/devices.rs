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

/// PipeWire's names of the places in a room, with GStreamer's bits for them.
/// PulseAudio knows no more, and takes no channel beyond six without one.
const PLACES: [(&str, u32); MAX_CHANNELS] = [
    ("FL", 0),
    ("FR", 1),
    ("FC", 2),
    ("LFE", 3),
    ("RL", 4),
    ("RR", 5),
    ("FLC", 6),
    ("FRC", 7),
    ("RC", 8),
    ("SL", 10),
    ("SR", 11),
    ("TFL", 12),
    ("TFR", 13),
    ("TFC", 14),
    ("TC", 15),
    ("TRL", 16),
    ("TRR", 17),
    ("TRC", 20),
];
const MAX_CHANNELS: usize = 18;
/// Of a device that does not say.
const STEREO: usize = 2;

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
    pub caps: gst::Caps,
    /// For each channel to send, which of those that arrive it is.
    pub order: Vec<usize>,
}

/// Sorted: PipeWire and its PulseAudio side list them in their own order,
/// and `names` and `find` must agree on which of two comes first.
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
    let mut devices: Vec<_> = devices
        .filter(|device| !device.has_classes("Network"))
        .collect();
    devices.sort_by_cached_key(both_names);
    devices
}

fn both_names(device: &gst::Device) -> (String, Option<String>) {
    (device.display_name().to_string(), node_name(device))
}

/// Each once, though PipeWire and its PulseAudio side both list them. The
/// second of two with one name goes by its `node.name`.
pub fn names(way: Way) -> Vec<String> {
    let mut devices: Vec<_> = list(way).iter().map(both_names).collect();
    devices.dedup();

    let mut names = Vec::new();
    for (name, node) in devices {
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

/// The place of each channel; an empty name where it has none.
fn places(device: &gst::Device) -> Vec<String> {
    let places = property(device, NODE_PLACES).unwrap_or_default();
    let places = places.split(|c: char| !c.is_alphanumeric());
    let mut places: Vec<_> = places
        .filter(|place| !place.is_empty())
        .map(str::to_owned)
        .collect();

    let count = property(device, NODE_CHANNELS).and_then(|count| count.parse().ok());
    if let Some(count) = count {
        places.resize(count, String::new());
    }
    if places.is_empty() {
        places.resize(STEREO, String::new());
    }
    places
}

/// How the first `asked` channels are taken, or all. GStreamer orders them
/// by place, so what arrives may have to be put in order:
///
/// ```text
///  device: FL FR RL RR FC LFE   arrives: FL FR FC LFE RL RR   order: 0 1 4 5 2 3
/// ```
fn layout(places: &[String], asked: Option<i32>) -> Result<(gst::Caps, Vec<usize>), Error> {
    let has = places.len();
    let count = asked.map_or(Some(has), |asked| usize::try_from(asked).ok());
    let count = count.filter(|count| (1..=has).contains(count));
    let count = count.ok_or_else(|| Error::Setting(format!("The input has {has} channels")))?;
    if count > MAX_CHANNELS {
        let text = format!("The input has {has} channels: ask for {MAX_CHANNELS} at most");
        return Err(Error::Setting(text));
    }

    let bits = place_bits(&places[..count])?;
    let before = |bit: &u32| bits.iter().filter(|other| *other < bit).count();
    let order = bits.iter().map(before).collect();
    let mask: u64 = bits.iter().map(|bit| 1 << bit).sum();
    let caps = gst::Caps::builder("audio/x-raw")
        .field("channels", count as i32)
        .field("channel-mask", gst::Bitmask::new(mask))
        .build();
    Ok((caps, order))
}

/// The bits to ask for, one per channel. WirePlumber goes through the
/// device's channels in turn (`score_ports` in its si-standard-link): one
/// with a place gets that place, one with a number the first that is free.
/// So a number before a place would take what is another's.
fn place_bits(places: &[String]) -> Result<Vec<u32>, Error> {
    let bit = |place: &String| Some(PLACES.iter().find(|(name, _)| name == place)?.1);
    let mut bits: Vec<u32> = places.iter().map_while(bit).collect();
    let rest = &places[bits.len()..];
    let numbered = |place: &String| {
        place.is_empty() || place == "UNK" || place.starts_with("AUX") || places.len() == 1
    };
    if !rest.iter().all(numbered) {
        let text = "The input mixes channels with and without a place, and PipeWire \
                    would swap them. Its profile \"Pro Audio\" has numbers only";
        return Err(Error::Setting(text.to_owned()));
    }

    let free = PLACES.iter().map(|(_, bit)| *bit);
    let free: Vec<_> = free.filter(|bit| !bits.contains(bit)).collect();
    bits.extend(free.into_iter().take(rest.len()));
    Ok(bits)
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
    let (caps, order) = layout(&places(&device), count)?;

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
        return Ok(Input {
            element,
            caps,
            order,
        });
    }
    let element = device.create_element(None)?;
    Ok(Input {
        element,
        caps,
        order,
    })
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
