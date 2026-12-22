//! The built plugin file, loaded the way lmix and lmix-tools load it.

use gstreamer as gst;
use std::path::PathBuf;

/// Cargo puts `libgstomt.so` into `target/<profile>/`, the test somewhere
/// below it.
fn plugin_file() -> PathBuf {
    let test = std::env::current_exe().expect("path of the test");
    test.ancestors()
        .map(|folder| folder.join("libgstomt.so"))
        .find(|file| file.exists())
        .expect("libgstomt.so above the test: run `cargo build` first")
}

#[test]
fn gstreamer_loads_the_plugin() {
    gst::init().unwrap();

    let plugin = gst::Plugin::load_file(plugin_file()).expect("load the plugin");

    assert_eq!(plugin.plugin_name(), "omt");
    assert_eq!(plugin.license(), "MIT/X11");
}
