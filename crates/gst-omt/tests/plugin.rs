//! The built plugin file, loaded the way lmix and lmix-tools load it.

use gstreamer as gst;
use std::path::PathBuf;

/// `libgstomt.so` lies beside the test's own folder: `target/<profile>/deps/..`.
fn plugin_file() -> PathBuf {
    let test = std::env::current_exe().expect("path of the test");
    let profile = test.ancestors().nth(2).expect("target/<profile>");
    profile.join("libgstomt.so")
}

#[test]
fn gstreamer_loads_the_plugin() {
    gst::init().unwrap();

    let plugin = gst::Plugin::load_file(plugin_file()).expect("load the plugin");

    assert_eq!(plugin.plugin_name(), "omt");
    assert_eq!(plugin.license(), "MIT/X11");
}
