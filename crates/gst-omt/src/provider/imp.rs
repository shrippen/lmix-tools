use super::device::{Device, CLASS};
use crate::omt;
use gstreamer as gst;
use gstreamer::glib;
use gstreamer::prelude::*;
use gstreamer::subclass::prelude::*;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{LazyLock, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// libomt tells nobody about changes; it is asked this often.
const POLL: Duration = Duration::from_millis(500);
/// How often it is looked for while something is missing.
const RETRY: Duration = Duration::from_secs(3);

static CAT: LazyLock<gst::DebugCategory> = LazyLock::new(|| {
    gst::DebugCategory::new(
        "omtdeviceprovider",
        gst::DebugColorFlags::empty(),
        Some("OMT sources on the network"),
    )
});

struct Poller {
    /// Dropped to end the thread.
    stop: Sender<()>,
    thread: JoinHandle<()>,
}

#[derive(Default)]
pub struct Provider {
    poller: Mutex<Option<Poller>>,
}

#[glib::object_subclass]
impl ObjectSubclass for Provider {
    const NAME: &'static str = "GstOmtDeviceProvider";
    type Type = super::Provider;
    type ParentType = gst::DeviceProvider;
}

impl ObjectImpl for Provider {}
impl GstObjectImpl for Provider {}

impl DeviceProviderImpl for Provider {
    fn metadata() -> Option<&'static gst::subclass::DeviceProviderMetadata> {
        static METADATA: LazyLock<gst::subclass::DeviceProviderMetadata> = LazyLock::new(|| {
            gst::subclass::DeviceProviderMetadata::new(
                "OMT device provider",
                CLASS,
                "Lists OMT sources on the network",
                "shrippen",
            )
        });
        Some(&METADATA)
    }

    fn probe(&self) -> Vec<gst::Device> {
        omt::sources()
            .unwrap_or_default()
            .iter()
            .map(|address| Device::new(address).upcast())
            .collect()
    }

    /// Without libomt or Avahi the list stays empty until they are there. An
    /// error here would stop the whole `GstDeviceMonitor`, NDI and cameras
    /// included.
    fn start(&self) -> Result<(), gst::LoggableError> {
        if let Err(missing) = omt::load() {
            gst::warning!(CAT, imp = self, "{missing}");
        }

        let (stop, stopped) = channel();
        let provider = self.obj().downgrade();
        let thread = std::thread::Builder::new()
            .name("omt-discovery".into())
            .spawn(move || {
                let mut known: Vec<Device> = Vec::new();

                loop {
                    let Some(provider) = provider.upgrade() else {
                        return;
                    };
                    let pause = if omt::load().is_ok() { POLL } else { RETRY };
                    update(&provider, &mut known);
                    drop(provider);

                    if stopped.recv_timeout(pause) != Err(RecvTimeoutError::Timeout) {
                        return;
                    }
                }
            })
            .map_err(|error| gst::loggable_error!(CAT, "no thread: {}", error))?;

        *self.poller.lock().unwrap() = Some(Poller { stop, thread });
        Ok(())
    }

    fn stop(&self) {
        let Some(poller) = self.poller.lock().unwrap().take() else {
            return;
        };
        drop(poller.stop);
        let _ = poller.thread.join();
    }
}

/// Announces what came and went since the last call.
fn update(provider: &super::Provider, known: &mut Vec<Device>) {
    let sources = omt::sources().unwrap_or_default();

    known.retain(|device| {
        let there = sources.iter().any(|source| source == device.address());
        if !there {
            provider.device_remove(device);
        }
        there
    });

    for source in &sources {
        if known.iter().any(|device| device.address() == source) {
            continue;
        }
        let device = Device::new(source);
        provider.device_add(&device);
        known.push(device);
    }
}
