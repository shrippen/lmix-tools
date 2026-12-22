use super::stream::{self, Session};
use crate::formats;
use crate::omt::{self, Media, Receiver, Statistics, Tally};
use crate::quality::Quality;
use gstreamer as gst;
use gstreamer::glib;
use gstreamer::prelude::*;
use gstreamer::subclass::prelude::*;
use std::sync::{Arc, LazyLock, Mutex};
use std::thread::JoinHandle;

/// Two pictures at 50 per second: what jitter and decoding may take.
const DEFAULT_LATENCY_MS: u32 = 40;
const MAX_LATENCY_MS: u32 = 10_000;

/// What to fetch from the source. The rest does not cross the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, glib::Enum)]
#[repr(i32)]
#[enum_type(name = "GstOmtSrcMedia")]
pub enum MediaChoice {
    #[default]
    #[enum_value(name = "Picture and sound", nick = "both")]
    Both,
    #[enum_value(name = "Picture only", nick = "video")]
    Video,
    #[enum_value(name = "Sound only", nick = "audio")]
    Audio,
}

impl MediaChoice {
    fn list(self) -> &'static [Media] {
        match self {
            Self::Both => &[Media::Video, Media::Audio],
            Self::Video => &[Media::Video],
            Self::Audio => &[Media::Audio],
        }
    }
}

#[derive(Default)]
struct Settings {
    address: String,
    media: MediaChoice,
    preview: bool,
    quality: Quality,
    latency_ms: Option<u32>,
    tally: Tally,
}

impl Settings {
    fn latency(&self) -> gst::ClockTime {
        let ms = self.latency_ms.unwrap_or(DEFAULT_LATENCY_MS);
        gst::ClockTime::from_mseconds(ms.into())
    }
}

/// From PAUSED on.
struct Running {
    session: Arc<Session>,
    threads: Vec<JoinHandle<()>>,
}

#[derive(Default)]
pub struct OmtSrc {
    settings: Mutex<Settings>,
    running: Mutex<Option<Running>>,
}

#[glib::object_subclass]
impl ObjectSubclass for OmtSrc {
    const NAME: &'static str = "GstOmtSrc";
    type Type = super::OmtSrc;
    type ParentType = gst::Element;
}

impl ObjectImpl for OmtSrc {
    fn properties() -> &'static [glib::ParamSpec] {
        static PROPERTIES: LazyLock<Vec<glib::ParamSpec>> = LazyLock::new(|| {
            vec![
                glib::ParamSpecString::builder("address")
                    .nick("Address")
                    .blurb("Source: MACHINE (Name) or omt://host:port")
                    .mutable_ready()
                    .build(),
                glib::ParamSpecEnum::builder::<MediaChoice>("media")
                    .nick("Media")
                    .blurb("What to fetch from the source")
                    .mutable_ready()
                    .build(),
                glib::ParamSpecBoolean::builder("preview")
                    .nick("Preview")
                    .blurb("Fetch the preview stream (1/8 of the size) instead of the full picture")
                    .mutable_ready()
                    .build(),
                glib::ParamSpecEnum::builder::<Quality>("quality")
                    .nick("Quality")
                    .blurb("What to ask the sender for; the highest wish of all receivers wins")
                    .mutable_ready()
                    .build(),
                glib::ParamSpecUInt::builder("latency")
                    .nick("Latency")
                    .blurb("Time in ms for network jitter and decoding")
                    .maximum(MAX_LATENCY_MS)
                    .default_value(DEFAULT_LATENCY_MS)
                    .mutable_ready()
                    .build(),
                glib::ParamSpecBoolean::builder("tally-preview")
                    .nick("Preview tally")
                    .blurb("Tell the source that it is in preview here")
                    .mutable_playing()
                    .build(),
                glib::ParamSpecBoolean::builder("tally-program")
                    .nick("Program tally")
                    .blurb("Tell the source that it is on program here")
                    .mutable_playing()
                    .build(),
                glib::ParamSpecBoxed::builder::<gst::Structure>("stats")
                    .nick("Statistics")
                    .blurb(
                        "video-frames, video-dropped, video-bytes and the same for audio, since \
                         the connection was made; tally-preview and tally-program over all \
                         receivers of the source",
                    )
                    .read_only()
                    .build(),
            ]
        });
        &PROPERTIES
    }

    fn set_property(&self, _id: usize, value: &glib::Value, pspec: &glib::ParamSpec) {
        let mut settings = self.settings.lock().unwrap();
        match pspec.name() {
            "address" => {
                settings.address = value.get::<Option<String>>().unwrap().unwrap_or_default();
            }
            "media" => settings.media = value.get().unwrap(),
            "preview" => settings.preview = value.get().unwrap(),
            "quality" => settings.quality = value.get().unwrap(),
            "latency" => settings.latency_ms = Some(value.get().unwrap()),
            "tally-preview" => settings.tally.preview = value.get().unwrap(),
            "tally-program" => settings.tally.program = value.get().unwrap(),
            _ => unimplemented!(),
        }

        if pspec.name().starts_with("tally-") {
            let tally = settings.tally;
            drop(settings);
            if let Some(session) = self.session() {
                session.receiver.set_tally(tally);
            }
        }
    }

    fn property(&self, _id: usize, pspec: &glib::ParamSpec) -> glib::Value {
        if pspec.name() == "stats" {
            return self.stats().to_value();
        }

        let settings = self.settings.lock().unwrap();
        match pspec.name() {
            "address" => settings.address.to_value(),
            "media" => settings.media.to_value(),
            "preview" => settings.preview.to_value(),
            "quality" => settings.quality.to_value(),
            "latency" => settings.latency_ms.unwrap_or(DEFAULT_LATENCY_MS).to_value(),
            "tally-preview" => settings.tally.preview.to_value(),
            "tally-program" => settings.tally.program.to_value(),
            _ => unimplemented!(),
        }
    }

    fn constructed(&self) {
        self.parent_constructed();
        self.obj().set_element_flags(gst::ElementFlags::SOURCE);
    }
}

impl GstObjectImpl for OmtSrc {}

impl ElementImpl for OmtSrc {
    fn metadata() -> Option<&'static gst::subclass::ElementMetadata> {
        static METADATA: LazyLock<gst::subclass::ElementMetadata> = LazyLock::new(|| {
            gst::subclass::ElementMetadata::new(
                "OMT source",
                "Source/Audio/Video/Network",
                "Receives an OMT source",
                "shrippen",
            )
        });
        Some(&METADATA)
    }

    fn pad_templates() -> &'static [gst::PadTemplate] {
        static TEMPLATES: LazyLock<Vec<gst::PadTemplate>> = LazyLock::new(|| {
            [
                ("video", &*formats::RECEIVE_VIDEO),
                ("audio", &*formats::AUDIO),
            ]
            .map(|(name, caps)| {
                gst::PadTemplate::new(
                    name,
                    gst::PadDirection::Src,
                    gst::PadPresence::Sometimes,
                    caps,
                )
                .unwrap()
            })
            .into()
        });
        &TEMPLATES
    }

    fn change_state(
        &self,
        transition: gst::StateChange,
    ) -> Result<gst::StateChangeSuccess, gst::StateChangeError> {
        use gst::StateChange as Change;

        match transition {
            Change::NullToReady | Change::ReadyToPaused => {
                self.prepare(transition).map_err(|error| {
                    self.post_error_message(error);
                    gst::StateChangeError
                })?;
            }
            Change::PlayingToPaused => self.set_playing(false),
            // The threads see it before the pads go down and wait for them.
            Change::PausedToReady => {
                if let Some(session) = self.session() {
                    session.stop();
                }
            }
            _ => (),
        }

        let result = self.parent_change_state(transition)?;

        match transition {
            Change::PausedToPlaying => self.set_playing(true),
            Change::PausedToReady => self.finish(),
            // A live source has nothing to show before PLAYING.
            Change::ReadyToPaused | Change::PlayingToPaused => {
                return Ok(gst::StateChangeSuccess::NoPreroll)
            }
            _ => (),
        }
        Ok(result)
    }
}

impl OmtSrc {
    fn session(&self) -> Option<Arc<Session>> {
        let running = self.running.lock().unwrap();
        running.as_ref().map(|running| running.session.clone())
    }

    fn set_playing(&self, playing: bool) {
        if let Some(session) = self.session() {
            session.set_playing(playing);
        }
    }

    fn prepare(&self, transition: gst::StateChange) -> Result<(), gst::ErrorMessage> {
        match transition {
            gst::StateChange::NullToReady => omt::load()
                .map_err(|missing| gst::error_msg!(gst::LibraryError::Init, ("{missing}"))),
            _ => self.connect(),
        }
    }

    /// Starts the receiver. It need not find its source yet.
    fn connect(&self) -> Result<(), gst::ErrorMessage> {
        let settings = self.settings.lock().unwrap();
        if settings.address.is_empty() {
            return Err(gst::error_msg!(
                gst::ResourceError::NotFound,
                ("No address given")
            ));
        }

        let receiver = Receiver::new(&omt::Settings {
            address: &settings.address,
            media: settings.media.list(),
            preview: settings.preview,
            quality: settings.quality as i32,
        })
        .ok_or_else(|| {
            gst::error_msg!(
                gst::ResourceError::OpenRead,
                ("OMT cannot receive \"{}\"", settings.address)
            )
        })?;
        receiver.set_tally(settings.tally);

        let session = Arc::new(Session::new(receiver, settings.latency()));
        let threads = settings
            .media
            .list()
            .iter()
            .map(|media| stream::spawn(&self.obj(), &session, *media))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| {
                session.stop();
                gst::error_msg!(gst::ResourceError::Failed, ("No thread: {error}"))
            })?;

        *self.running.lock().unwrap() = Some(Running {
            session,
            threads: threads.into_iter().flatten().collect(),
        });
        Ok(())
    }

    /// Waits for the threads and takes their pads away.
    fn finish(&self) {
        let Some(running) = self.running.lock().unwrap().take() else {
            return;
        };
        for thread in running.threads {
            let _ = thread.join();
        }

        let element = self.obj();
        for pad in element.src_pads() {
            let _ = pad.set_active(false);
            let _ = element.remove_pad(&pad);
        }
    }

    fn stats(&self) -> gst::Structure {
        let session = self.session();
        let count = |media| {
            session
                .as_ref()
                .map_or(Statistics::default(), |s| s.statistics(media))
        };
        let (video, audio) = (count(Media::Video), count(Media::Audio));
        let tally = session
            .as_ref()
            .map_or(Tally::default(), |session| session.receiver.tally());

        gst::Structure::builder("omtsrc-stats")
            .field("video-frames", video.frames)
            .field("video-dropped", video.dropped)
            .field("video-bytes", video.bytes)
            .field("audio-frames", audio.frames)
            .field("audio-dropped", audio.dropped)
            .field("audio-bytes", audio.bytes)
            .field("tally-preview", tally.preview)
            .field("tally-program", tally.program)
            .build()
    }
}
