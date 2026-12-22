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
const OUTPUTS: &str = "Audio/Sink";

fn list(way: Way) -> Vec<gst::Device> {
    let class = match way {
        Way::Input => "Audio/Source",
        Way::Output => OUTPUTS,
    };
    let monitor = gst::DeviceMonitor::new();
    let _ = monitor.add_filter(Some(class), None);
    let devices = monitor.devices().into_iter();
    // NDI and OMT sources give sound too, but are no part of this machine.
    devices
        .filter(|device| !device.has_classes("Network"))
        .collect()
}

/// Each once, though PipeWire and its PulseAudio side both list them.
pub fn names(way: Way) -> Vec<String> {
    let mut names = Vec::new();
    for device in list(way) {
        let name = device.display_name().to_string();
        if !names.contains(&name) {
            names.push(name);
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

/// The source of an input. An output of PipeWire's works too: what is
/// played there.
pub fn input(name: &str) -> Result<gst::Element, Error> {
    let device = find(Way::Input, name).or_else(|| find(Way::Output, name));
    let device =
        device.ok_or_else(|| Error::Setting(format!("There is no sound input \"{name}\"")))?;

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
        stay(&source);
        return Ok(source);
    }
    Ok(device.create_element(None)?)
}

/// The sink of an output.
pub fn output(name: &str) -> Result<gst::Element, Error> {
    let device = find(Way::Output, name)
        .ok_or_else(|| Error::Setting(format!("There is no sound output \"{name}\"")))?;

    // `pipewiresink` (1.0 and 1.6) drops sound under load, and can wait for
    // a graph that waits for it. PipeWire's PulseAudio side does neither.
    if let (Some(node), Ok(sink)) = (node_name(&device), make("pulsesink")) {
        sink.set_property("device", node);
        stay(&sink);
        return Ok(sink);
    }
    Ok(device.create_element(None)?)
}

/// PipeWire moves a stream whose device goes to another one: a microphone
/// nobody chose would be on air. It ends with an error instead.
fn stay(element: &gst::Element) {
    const STREAM: &str = "stream-properties";
    if element.find_property(STREAM).is_none() {
        return;
    }

    let mut properties = gst::Structure::new_empty("props");
    for name in ["node.dont-reconnect", "node.dont-fallback"] {
        properties.set(name, "true");
    }
    element.set_property(STREAM, properties);
}
