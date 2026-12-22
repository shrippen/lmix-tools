//! The tools without a user interface: their pipelines (LASTENHEFT §6.3).
//! Both programs, `lmix-toolsd` and `lmix-tools`, build on it.

pub mod bridge;
pub mod devices;
pub mod doctor;
mod error;
mod input;
pub mod monitor;
mod output;
pub mod patterns;
mod speaker;
mod tool;

pub use error::Error;
pub use tool::Tool;

use gstreamer as gst;
use gstreamer::prelude::*;
use std::path::PathBuf;

const OMT_PLUGIN: &str = "omt";
const OMT_FILE: &str = "libgstomt.so";
/// From the folder of the program to the plugin: beside it as built by
/// Cargo, or as installed below the same prefix.
const OMT_FOLDERS: [&str; 2] = [".", "../lib/lmix-tools"];

/// Starts GStreamer, with our OMT plugin, and says which one runs, e.g.
/// `GStreamer 1.24.2`.
pub fn start_engine() -> Result<String, gst::glib::Error> {
    gst::init()?;
    load_omt();
    Ok(gst::version_string().to_string())
}

/// Without the plugin everything else goes on; the source list says so.
fn load_omt() {
    if gst::Registry::get().find_plugin(OMT_PLUGIN).is_some() {
        return;
    }

    let file = OMT_FOLDERS
        .iter()
        .filter_map(|folder| Some(program_folder()?.join(folder).join(OMT_FILE)))
        .find(|file| file.exists());
    let plugin = file.and_then(|file| gst::Plugin::load_file(file).ok());
    if let Some(plugin) = plugin {
        // Loading alone does not list it.
        let _ = gst::Registry::get().add_plugin(&plugin);
    }
}

fn program_folder() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_owned())
}

fn make(element: &str) -> Result<gst::Element, Error> {
    let made = gst::ElementFactory::make(element).build();
    made.map_err(|_| Error::Engine(format!("GStreamer has no element \"{element}\"")))
}

/// Adds the elements and links them in their order.
fn link(pipeline: &gst::Pipeline, elements: &[&gst::Element]) -> Result<(), Error> {
    pipeline.add_many(elements)?;
    gst::Element::link_many(elements)?;
    Ok(())
}

/// Adds the elements to a running pipeline, linked in their order after `pad`.
fn attach(
    pipeline: &gst::Pipeline,
    pad: &gst::Pad,
    elements: &[&gst::Element],
) -> Result<(), Error> {
    link(pipeline, elements)?;
    for element in elements.iter().rev() {
        element.sync_state_with_parent()?;
    }
    let first = elements[0].static_pad("sink").expect("it takes a stream");
    pad.link(&first)
        .map_err(|error| Error::Engine(error.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engine_starts() {
        assert!(start_engine().unwrap().starts_with("GStreamer 1."));
    }
}
