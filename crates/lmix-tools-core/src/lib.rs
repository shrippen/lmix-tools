//! The tools without a user interface: their pipelines (LASTENHEFT §6.3).
//! Both programs, `lmix-toolsd` and `lmix-tools`, build on it.

use gstreamer as gst;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engine_starts() {
        assert!(start_engine().unwrap().starts_with("GStreamer 1."));
    }
}
