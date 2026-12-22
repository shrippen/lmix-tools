use gstreamer as gst;
use gstreamer::prelude::*;
use std::fmt;
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Protocol {
    Ndi,
    Omt,
}

impl Protocol {
    pub const ALL: [Self; 2] = [Self::Ndi, Self::Omt];

    pub(crate) fn provider(self) -> &'static str {
        match self {
            Self::Ndi => "ndideviceprovider",
            Self::Omt => "omtdeviceprovider",
        }
    }

    /// The element that receives, and its properties for a source's name
    /// and its address.
    pub(crate) fn receiver(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Ndi => ("ndisrc", "ndi-name", "url-address"),
            Self::Omt => ("omtsrc", "address", "address"),
        }
    }

    /// Can this protocol be used on this machine?
    pub fn check(self) -> Result<(), Missing> {
        let provider =
            gst::DeviceProviderFactory::by_name(self.provider()).ok_or(Missing::Plugin(self))?;

        match self {
            Self::Ndi => start_ndi(&provider),
            Self::Omt => check_omt(),
        }
    }
}

impl fmt::Display for Protocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(match self {
            Self::Ndi => "NDI",
            Self::Omt => "OMT",
        })
    }
}

/// Starts the search for NDI, once and for good: gst-plugin-ndi (0.15.4)
/// finds nothing any more after a stop. It starts only with the runtime;
/// the plugin's reason stays in GStreamer's log.
fn start_ndi(provider: &gst::DeviceProvider) -> Result<(), Missing> {
    static RUNNING: Mutex<bool> = Mutex::new(false);

    let mut running = RUNNING.lock().unwrap();
    if !*running {
        provider.start().map_err(|_| Missing::NdiRuntime)?;
        *running = true;
    }
    Ok(())
}

/// `omtsrc` loads its library on the way to READY and says what is wrong.
fn check_omt() -> Result<(), Missing> {
    let element = gst::ElementFactory::make("omtsrc")
        .build()
        .map_err(|_| Missing::Plugin(Protocol::Omt))?;
    try_out(&element)
}

fn try_out(element: &gst::Element) -> Result<(), Missing> {
    let bus = gst::Bus::new();
    element.set_bus(Some(&bus));

    let ready = element.set_state(gst::State::Ready);
    let _ = element.set_state(gst::State::Null);
    // Its messages on the bus keep the element, and the element the bus.
    element.set_bus(None);
    if ready.is_ok() {
        return Ok(());
    }

    let message = bus.pop_filtered(&[gst::MessageType::Error]);
    let reason = message.map(|message| match message.view() {
        gst::MessageView::Error(error) => error.error().to_string(),
        _ => unreachable!("only errors pass the filter"),
    });
    Err(Missing::Omt(reason.unwrap_or_default()))
}

/// Why a protocol cannot be used here, and what to do about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Missing {
    /// GStreamer does not know its elements.
    Plugin(Protocol),
    NdiRuntime,
    /// In the words of `omtsrc`.
    Omt(String),
}

impl Missing {
    pub fn protocol(&self) -> Protocol {
        match self {
            Self::Plugin(protocol) => *protocol,
            Self::NdiRuntime => Protocol::Ndi,
            Self::Omt(_) => Protocol::Omt,
        }
    }
}

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Plugin(Protocol::Ndi) => write!(
                f,
                "GStreamer's NDI plugin (gst-plugin-ndi) is missing; scripts/build-gst-ndi.sh of \
                 lmix tools builds it."
            ),
            Self::Plugin(Protocol::Omt) => write!(
                f,
                "GStreamer's OMT plugin (libgstomt.so) is missing. It comes with lmix tools; \
                 GST_PLUGIN_PATH names its folder."
            ),
            Self::NdiRuntime => write!(
                f,
                "The NDI runtime (libndi.so.6) is missing. It comes with the NDI SDK for Linux, \
                 https://ndi.video/for-developers/ndi-sdk/; NDI_RUNTIME_DIR_V6 names its folder."
            ),
            Self::Omt(reason) => f.write_str(reason),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_tried_out_goes() {
        gst::init().unwrap();
        let element = gst::ElementFactory::make("fakesrc").build().unwrap();
        let weak = element.downgrade();

        try_out(&element).unwrap();
        drop(element);
        assert!(weak.upgrade().is_none());
    }
}
