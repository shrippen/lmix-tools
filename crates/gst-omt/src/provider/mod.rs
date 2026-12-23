//! Lists the OMT sources on the network for `GstDeviceMonitor`.

mod device;
mod imp;

use gstreamer as gst;
use gstreamer::glib;
use gstreamer::prelude::*;

glib::wrapper! {
    pub struct Provider(ObjectSubclass<imp::Provider>) @extends gst::DeviceProvider, gst::Object;
}

pub fn register(plugin: &gst::Plugin) -> Result<(), glib::BoolError> {
    gst::DeviceProvider::register(
        Some(plugin),
        "omtdeviceprovider",
        gst::Rank::PRIMARY,
        Provider::static_type(),
    )
}
