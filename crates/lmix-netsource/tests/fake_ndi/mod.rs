//! A stand-in for GStreamer's NDI plugin, as the real one needs NDI's
//! proprietary runtime: same names, class and device name, one source.
//! And the same flaw: after a stop it finds nothing any more.

use gstreamer as gst;
use gstreamer::glib;
use gstreamer::prelude::*;
use gstreamer::subclass::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub const SOURCE: &str = "STAGE (Cam 1)";

pub fn register() {
    gst::init().unwrap();
    gst::DeviceProvider::register(
        None,
        "ndideviceprovider",
        gst::Rank::NONE,
        FakeProvider::static_type(),
    )
    .unwrap();
}

glib::wrapper! {
    pub struct FakeProvider(ObjectSubclass<FakeProviderImp>)
        @extends gst::DeviceProvider, gst::Object;
}

#[derive(Default)]
pub struct FakeProviderImp {
    stopped: AtomicBool,
}

#[glib::object_subclass]
impl ObjectSubclass for FakeProviderImp {
    const NAME: &'static str = "FakeNdiProvider";
    type Type = FakeProvider;
    type ParentType = gst::DeviceProvider;
}

impl ObjectImpl for FakeProviderImp {}
impl GstObjectImpl for FakeProviderImp {}

impl DeviceProviderImpl for FakeProviderImp {
    fn metadata() -> Option<&'static gst::subclass::DeviceProviderMetadata> {
        static METADATA: std::sync::LazyLock<gst::subclass::DeviceProviderMetadata> =
            std::sync::LazyLock::new(|| {
                gst::subclass::DeviceProviderMetadata::new(
                    "Fake NDI",
                    "Source/Audio/Video/Network",
                    "One NDI source",
                    "test",
                )
            });
        Some(&METADATA)
    }

    fn start(&self) -> Result<(), gst::LoggableError> {
        if self.stopped.load(Ordering::SeqCst) {
            return Ok(());
        }
        let device: FakeDevice = glib::Object::builder()
            .property("display-name", SOURCE)
            .property("device-class", "Source/Audio/Video/Network")
            .property("caps", gst::Caps::new_any())
            .build();
        self.obj().device_add(&device);
        Ok(())
    }

    fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
    }
}

glib::wrapper! {
    pub struct FakeDevice(ObjectSubclass<FakeDeviceImp>) @extends gst::Device, gst::Object;
}

#[derive(Default)]
pub struct FakeDeviceImp;

#[glib::object_subclass]
impl ObjectSubclass for FakeDeviceImp {
    const NAME: &'static str = "FakeNdiDevice";
    type Type = FakeDevice;
    type ParentType = gst::Device;
}

impl ObjectImpl for FakeDeviceImp {}
impl GstObjectImpl for FakeDeviceImp {}
impl DeviceImpl for FakeDeviceImp {}
