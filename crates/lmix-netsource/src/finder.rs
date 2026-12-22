use crate::{Missing, Protocol, SourceName};
use gstreamer as gst;
use gstreamer::glib;
use gstreamer::prelude::*;

/// A source to receive.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Source {
    pub protocol: Protocol,
    /// `MACHINE (Channel)`, or the address of a source given by hand.
    pub full_name: String,
    origin: Origin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Origin {
    Found,
    ByHand,
}

impl Source {
    /// A source the search does not see, e.g. behind a router: `host:port`,
    /// for OMT also `omt://host:port`.
    pub fn at(protocol: Protocol, address: &str) -> Self {
        let address = match protocol {
            Protocol::Omt if !address.starts_with(OMT_SCHEME) => format!("{OMT_SCHEME}{address}"),
            _ => address.to_owned(),
        };
        Self {
            protocol,
            full_name: address,
            origin: Origin::ByHand,
        }
    }

    /// A source by its name on the network, found already or not.
    pub fn named(protocol: Protocol, full_name: &str) -> Self {
        Self {
            protocol,
            full_name: full_name.to_owned(),
            origin: Origin::Found,
        }
    }

    pub fn name(&self) -> Option<SourceName> {
        SourceName::parse(&self.full_name)
    }

    /// The element that receives it.
    pub fn receiver(&self) -> Result<gst::Element, glib::BoolError> {
        let (element, by_name, by_address) = self.protocol.receiver();
        let property = match self.origin {
            Origin::Found => by_name,
            Origin::ByHand => by_address,
        };
        gst::ElementFactory::make(element)
            .property(property, &self.full_name)
            .build()
    }
}

const OMT_SCHEME: &str = "omt://";

/// Searches the network for as long as it lives.
pub struct Finder {
    providers: Vec<(Protocol, gst::DeviceProvider)>,
    missing: Vec<Missing>,
}

impl Finder {
    /// GStreamer must be initialised. The first sources take a moment.
    pub fn start() -> Self {
        let mut finder = Self {
            providers: Vec::new(),
            missing: Vec::new(),
        };

        for protocol in Protocol::ALL {
            if let Err(missing) = protocol.check() {
                finder.missing.push(missing);
                continue;
            }

            let provider = gst::DeviceProviderFactory::by_name(protocol.provider())
                .filter(|provider| provider.start().is_ok());
            match provider {
                Some(provider) => finder.providers.push((protocol, provider)),
                None => finder.missing.push(Missing::Plugin(protocol)),
            }
        }
        finder
    }

    /// The protocols that cannot be searched here.
    pub fn missing(&self) -> &[Missing] {
        &self.missing
    }

    /// Everything known right now, by machine, then name, then protocol.
    pub fn sources(&self) -> Vec<Source> {
        // Each coming and going leaves a message nobody else takes.
        for (_, provider) in &self.providers {
            while provider.bus().pop().is_some() {}
        }

        let mut sources: Vec<_> = self
            .providers
            .iter()
            .flat_map(|(protocol, provider)| {
                let devices = provider.devices().into_iter();
                devices.map(|device| Source::named(*protocol, &device.display_name()))
            })
            .collect();

        sources.sort_by_cached_key(|source| (source.full_name.to_lowercase(), source.protocol));
        sources.dedup();
        sources
    }
}

impl Drop for Finder {
    fn drop(&mut self) {
        for (_, provider) in &self.providers {
            provider.stop();
        }
    }
}
