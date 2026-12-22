use super::stream::{SharedSender, StreamSink};
use crate::omt::{self, Sender};
use crate::quality::Quality;
use crate::{formats, omt::Tally};
use gstreamer as gst;
use gstreamer::glib;
use gstreamer::prelude::*;
use gstreamer::subclass::prelude::*;
use std::sync::{Arc, LazyLock, Mutex};

const DEFAULT_NAME: &str = "GStreamer";

struct Settings {
    name: String,
    quality: Quality,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            name: DEFAULT_NAME.to_owned(),
            quality: Quality::default(),
        }
    }
}

#[derive(Default)]
pub struct OmtSink {
    settings: Mutex<Settings>,
    sender: SharedSender,
}

#[glib::object_subclass]
impl ObjectSubclass for OmtSink {
    const NAME: &'static str = "GstOmtSink";
    type Type = super::OmtSink;
    type ParentType = gst::Bin;
}

impl ObjectImpl for OmtSink {
    fn properties() -> &'static [glib::ParamSpec] {
        static PROPERTIES: LazyLock<Vec<glib::ParamSpec>> = LazyLock::new(|| {
            vec![
                glib::ParamSpecString::builder("omt-name")
                    .nick("Name")
                    .blurb("Name of the source, without the machine")
                    .default_value(DEFAULT_NAME)
                    .mutable_ready()
                    .build(),
                glib::ParamSpecEnum::builder::<Quality>("quality")
                    .nick("Quality")
                    .blurb("How strongly the picture is compressed")
                    .mutable_ready()
                    .build(),
                glib::ParamSpecString::builder("address")
                    .nick("Address")
                    .blurb("Full name on the network, MACHINE (Name); from READY on")
                    .read_only()
                    .build(),
                glib::ParamSpecBoxed::builder::<gst::Structure>("stats")
                    .nick("Statistics")
                    .blurb("connections (two per receiver of picture and sound), tally-preview, tally-program")
                    .read_only()
                    .build(),
            ]
        });
        &PROPERTIES
    }

    fn set_property(&self, _id: usize, value: &glib::Value, pspec: &glib::ParamSpec) {
        let mut settings = self.settings.lock().unwrap();
        match pspec.name() {
            "omt-name" => {
                settings.name = value
                    .get::<Option<String>>()
                    .unwrap()
                    .unwrap_or_else(|| DEFAULT_NAME.to_owned());
            }
            "quality" => settings.quality = value.get().unwrap(),
            _ => unimplemented!(),
        }
    }

    fn property(&self, _id: usize, pspec: &glib::ParamSpec) -> glib::Value {
        match pspec.name() {
            "omt-name" => self.settings.lock().unwrap().name.to_value(),
            "quality" => self.settings.lock().unwrap().quality.to_value(),
            "address" => self.sender().map(|sender| sender.address()).to_value(),
            "stats" => self.stats().to_value(),
            _ => unimplemented!(),
        }
    }

    fn constructed(&self) {
        self.parent_constructed();
        self.obj()
            .set_suppressed_flags(gst::ElementFlags::SINK | gst::ElementFlags::SOURCE);
        self.obj().set_element_flags(gst::ElementFlags::SINK);
    }
}

impl GstObjectImpl for OmtSink {}

impl ElementImpl for OmtSink {
    fn metadata() -> Option<&'static gst::subclass::ElementMetadata> {
        static METADATA: LazyLock<gst::subclass::ElementMetadata> = LazyLock::new(|| {
            gst::subclass::ElementMetadata::new(
                "OMT sink",
                "Sink/Audio/Video/Network",
                "Sends picture and sound as an OMT source",
                "shrippen",
            )
        });
        Some(&METADATA)
    }

    fn pad_templates() -> &'static [gst::PadTemplate] {
        static TEMPLATES: LazyLock<Vec<gst::PadTemplate>> = LazyLock::new(|| {
            [
                ("video", &*formats::SEND_VIDEO),
                ("audio", &*formats::AUDIO),
            ]
            .map(|(name, caps)| {
                gst::PadTemplate::new(
                    name,
                    gst::PadDirection::Sink,
                    gst::PadPresence::Request,
                    caps,
                )
                .unwrap()
            })
            .into()
        });
        &TEMPLATES
    }

    fn request_new_pad(
        &self,
        template: &gst::PadTemplate,
        _name: Option<&str>,
        _caps: Option<&gst::Caps>,
    ) -> Option<gst::Pad> {
        let bin = self.obj();
        // One picture and one sound per source.
        if bin.static_pad(template.name_template()).is_some() {
            return None;
        }

        let sink = StreamSink::new(&self.sender);
        bin.add(&sink).ok()?;
        let target = sink.static_pad("sink")?;
        let pad = gst::GhostPad::builder_from_template_with_target(template, &target)
            .ok()?
            .name(template.name_template())
            .build();
        pad.set_active(true).ok()?;
        bin.add_pad(&pad).ok()?;
        sink.sync_state_with_parent().ok()?;

        Some(pad.upcast())
    }

    fn release_pad(&self, pad: &gst::Pad) {
        let sink = pad
            .downcast_ref::<gst::GhostPad>()
            .and_then(|pad| pad.target())
            .and_then(|target| target.parent_element());

        let _ = pad.set_active(false);
        let _ = self.obj().remove_pad(pad);
        if let Some(sink) = sink {
            let _ = sink.set_state(gst::State::Null);
            let _ = self.obj().remove(&sink);
        }
    }

    fn change_state(
        &self,
        transition: gst::StateChange,
    ) -> Result<gst::StateChangeSuccess, gst::StateChangeError> {
        if transition == gst::StateChange::NullToReady {
            self.open().map_err(|error| {
                self.post_error_message(error);
                gst::StateChangeError
            })?;
        }

        let result = self.parent_change_state(transition);

        let closed = match transition {
            gst::StateChange::NullToReady => result.is_err(),
            gst::StateChange::ReadyToNull => true,
            _ => false,
        };
        if closed {
            self.sender.lock().unwrap().take();
        }
        result
    }
}

impl BinImpl for OmtSink {}

impl OmtSink {
    fn sender(&self) -> Option<Arc<Sender>> {
        self.sender.lock().unwrap().clone()
    }

    /// Announces the source. It stays on the network until NULL.
    fn open(&self) -> Result<(), gst::ErrorMessage> {
        omt::load().map_err(|missing| gst::error_msg!(gst::LibraryError::Init, ("{missing}")))?;

        // Not locked for long: a name that is taken is tried for seconds.
        let (name, quality) = {
            let settings = self.settings.lock().unwrap();
            (settings.name.clone(), settings.quality as i32)
        };
        let sender = Sender::new(&name, quality).map_err(|refusal| {
            gst::error_msg!(
                gst::ResourceError::OpenWrite,
                ("OMT does not send as \"{name}\": {refusal}")
            )
        })?;

        *self.sender.lock().unwrap() = Some(Arc::new(sender));
        Ok(())
    }

    fn stats(&self) -> gst::Structure {
        let sender = self.sender();
        let connections = sender.as_ref().map_or(0, |sender| sender.connections());
        let tally = sender.map_or(Tally::default(), |sender| sender.tally());

        gst::Structure::builder("omtsink-stats")
            .field("connections", connections)
            .field("tally-preview", tally.preview)
            .field("tally-program", tally.program)
            .build()
    }
}
