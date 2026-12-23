use crate::formats;
use gstreamer as gst;
use gstreamer::glib;
use gstreamer::prelude::*;
use gstreamer::subclass::prelude::*;
use std::sync::OnceLock;

/// What a device is to `GstDeviceMonitor`'s filters.
pub const CLASS: &str = "Source/Audio/Video/Network";

glib::wrapper! {
    pub struct Device(ObjectSubclass<DeviceImp>) @extends gst::Device, gst::Object;
}

impl Device {
    /// `address` is the full name, `MACHINE (Name)`.
    pub fn new(address: &str) -> Self {
        let mut caps = formats::RECEIVE_VIDEO.clone();
        caps.merge(formats::AUDIO.clone());
        let properties = gst::Structure::builder("properties")
            .field("device.api", "omt")
            .field("omt.address", address)
            .build();

        let device: Self = glib::Object::builder()
            .property("display-name", address)
            .property("device-class", CLASS)
            .property("caps", caps)
            .property("properties", properties)
            .build();
        device.imp().address.set(address.to_owned()).unwrap();
        device
    }

    pub fn address(&self) -> &str {
        self.imp().address.get().unwrap()
    }
}

#[derive(Default)]
pub struct DeviceImp {
    address: OnceLock<String>,
}

#[glib::object_subclass]
impl ObjectSubclass for DeviceImp {
    const NAME: &'static str = "GstOmtDevice";
    type Type = Device;
    type ParentType = gst::Device;
}

impl ObjectImpl for DeviceImp {}
impl GstObjectImpl for DeviceImp {}

impl DeviceImpl for DeviceImp {
    fn create_element(&self, name: Option<&str>) -> Result<gst::Element, gst::LoggableError> {
        let element: gst::Element = glib::Object::builder::<crate::omtsrc::OmtSrc>()
            .property("name", name)
            .property("address", self.obj().address())
            .build()
            .upcast();
        Ok(element)
    }
}
