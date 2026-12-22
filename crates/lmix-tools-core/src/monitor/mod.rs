//! Monitor (LASTENHEFT §3.2): one source on the screen, with its sound and
//! its values.
//!
//! ```text
//!  input ┬ video ─ tee ┬─ queue ─ picture 1 (a window)
//!        │   (count)   └─ queue ─ picture 2 (another screen)
//!        └ audio ─ queue ─ convert ─ volume ─ convert ─ speaker
//!                              (levels)
//! ```

mod measure;

pub use crate::input::Stream;
pub use crate::speaker::outputs;
pub use measure::{Picture, Scan, Signal, Sound, Values};

use crate::input::{self, Media};
use crate::{attach, make, speaker, Error, Tool};
use gstreamer as gst;
use gstreamer::prelude::*;
use lmix_netsource::{Protocol, Source};
use measure::Meter;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pace {
    /// In step with the sound.
    #[default]
    Even,
    /// Each picture as soon as it is there; the sound comes after it.
    Immediate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Speaker {
    #[default]
    On,
    Muted,
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub source: Source,
    pub stream: Stream,
    pub pace: Pace,
    /// One of `outputs()`; `None`: the system's choice.
    pub output: Option<String>,
    pub speaker: Speaker,
    pub volume_db: f64,
}

impl Settings {
    pub fn of(source: Source) -> Self {
        Self {
            source,
            stream: Stream::default(),
            pace: Pace::default(),
            output: None,
            speaker: Speaker::default(),
            volume_db: 0.0,
        }
    }
}

/// Is anybody showing the source?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tally {
    /// The protocol does not tell a receiver.
    Unknown,
    Off,
    Preview,
    Program,
}

pub struct Monitor {
    tool: Tool,
    receiver: gst::Element,
    volume: gst::Element,
    meter: Meter,
    traffic: Mutex<Traffic>,
    protocol: Protocol,
}

impl Monitor {
    /// Shows the source in `pictures`: sinks that take raw video.
    pub fn start(settings: &Settings, pictures: Vec<gst::Element>) -> Result<Self, Error> {
        let pipeline = gst::Pipeline::new();
        speaker::hurry(&pipeline);
        let meter = Meter::default();
        if settings.pace == Pace::Immediate {
            pictures.iter().for_each(show_at_once);
        }
        let volume = make("volume")?;
        let sink = speaker::sink(settings.output.as_deref())?;

        let branches = Branches {
            meter: meter.clone(),
            pictures,
            volume: volume.clone(),
            sink,
        };
        let receiver = input::add(
            &pipeline,
            &settings.source,
            settings.stream,
            move |pipeline, media, pad| match media {
                Media::Video => branches.video(pipeline, pad),
                Media::Audio => branches.audio(pipeline, pad),
            },
        )?;
        if settings.pace == Pace::Immediate && settings.source.protocol == Protocol::Omt {
            // For the sound; the pictures wait for nothing anyway.
            receiver.set_property("latency", 0u32);
        }

        let monitor = Self {
            tool: Tool::start(pipeline)?,
            receiver,
            volume,
            meter,
            traffic: Mutex::default(),
            protocol: settings.source.protocol,
        };
        monitor.set_volume(settings.volume_db);
        monitor.set_speaker(settings.speaker);
        Ok(monitor)
    }

    /// See `Tool::watch`.
    pub fn watch(&self, time: Duration) -> Result<(), Error> {
        self.tool.watch(time)
    }

    pub fn values(&self) -> Values {
        self.meter.read()
    }

    /// Received per second, as compressed. `None` where the protocol does
    /// not say, or before a second has passed.
    pub fn megabits(&self) -> Option<f64> {
        let stats = self.stats()?;
        let bytes = |name| stats.get::<u64>(name).unwrap_or(0);
        let bytes = bytes("video-bytes") + bytes("audio-bytes");
        self.traffic.lock().unwrap().rate(bytes, Instant::now())
    }

    pub fn tally(&self) -> Tally {
        let Some(stats) = self.stats() else {
            return Tally::Unknown;
        };
        let lit = |name| stats.get::<bool>(name).unwrap_or(false);
        if lit("tally-program") {
            Tally::Program
        } else if lit("tally-preview") {
            Tally::Preview
        } else {
            Tally::Off
        }
    }

    /// `ndisrc` keeps none.
    fn stats(&self) -> Option<gst::Structure> {
        (self.protocol == Protocol::Omt).then(|| self.receiver.property("stats"))
    }

    pub fn set_volume(&self, db: f64) {
        self.volume
            .set_property("volume", 10f64.powf(db / 20.0).clamp(0.0, 10.0));
    }

    pub fn set_speaker(&self, speaker: Speaker) {
        self.volume.set_property("mute", speaker == Speaker::Muted);
    }
}

/// Else each picture waits until its sound is out.
fn show_at_once(picture: &gst::Element) {
    let Some(bin) = picture.downcast_ref::<gst::Bin>() else {
        picture.set_property("sync", false);
        return;
    };
    for sink in bin.iterate_sinks().into_iter().flatten() {
        sink.set_property("sync", false);
    }
}

/// What is linked once the source sends it.
struct Branches {
    meter: Meter,
    pictures: Vec<gst::Element>,
    volume: gst::Element,
    sink: gst::Element,
}

impl Branches {
    fn video(&self, pipeline: &gst::Pipeline, pad: &gst::Pad) -> Result<(), Error> {
        self.meter.count_video(pad);

        let tee = make("tee")?;
        attach(pipeline, pad, &[&tee])?;
        for picture in &self.pictures {
            let queue = make("queue")?;
            let from = tee.request_pad_simple("src_%u").expect("tee has them");
            attach(pipeline, &from, &[&queue, picture])?;
        }
        Ok(())
    }

    fn audio(&self, pipeline: &gst::Pipeline, pad: &gst::Pad) -> Result<(), Error> {
        let queue = make("queue")?;
        let first = make("audioconvert")?;
        let format = make("capsfilter")?;
        let caps = gst::Caps::builder("audio/x-raw")
            .field("format", "F32LE")
            .field("layout", "interleaved")
            .build();
        format.set_property("caps", &caps);
        self.meter
            .measure_audio(&format.static_pad("src").expect("capsfilter has one"));

        let convert = make("audioconvert")?;
        let arrival = first.static_pad("sink").expect("audioconvert has one");
        speaker::hear_two(&arrival, &convert);
        let resample = make("audioresample")?;
        let elements = [
            &queue,
            &first,
            &format,
            &self.volume,
            &convert,
            &resample,
            &self.sink,
        ];
        attach(pipeline, pad, &elements)
    }
}

#[derive(Default)]
struct Traffic {
    since: Option<(Instant, u64)>,
    megabits: Option<f64>,
}

impl Traffic {
    const WINDOW: Duration = Duration::from_secs(1);

    /// `bytes` counts up; a new connection starts at zero.
    fn rate(&mut self, bytes: u64, now: Instant) -> Option<f64> {
        let (start, before) = *self.since.get_or_insert((now, bytes));
        let passed = now - start;

        if bytes < before {
            self.since = Some((now, bytes));
        } else if passed >= Self::WINDOW {
            let bits = (bytes - before) as f64 * 8.0;
            self.megabits = Some(bits / 1e6 / passed.as_secs_f64());
            self.since = Some((now, bytes));
        }
        self.megabits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gstreamer_app as gst_app;

    /// A sound card with two channels takes a source with eight.
    #[test]
    fn of_many_channels_two_are_heard() {
        crate::start_engine().unwrap();
        // As OMT and NDI have them: numbered, without a place in the room.
        let caps = "audio/x-raw,format=F32LE,layout=interleaved,rate=48000,\
                    channels=8,channel-mask=(bitmask)0";
        let source = gst_app::AppSrc::builder().format(gst::Format::Time);
        let source = source.caps(&caps.parse().unwrap()).build();
        let card =
            "capsfilter caps=audio/x-raw,format=F32LE,channels=2 ! appsink name=out sync=false";
        let card = gst::parse::bin_from_description(card, true).unwrap();
        let out = card.by_name("out").unwrap();
        let out = out.downcast::<gst_app::AppSink>().unwrap();
        let pipeline = gst::Pipeline::new();
        pipeline.add(&source).unwrap();

        let branches = Branches {
            meter: Meter::default(),
            pictures: Vec::new(),
            volume: make("volume").unwrap(),
            sink: card.upcast(),
        };
        let pad = source.static_pad("src").unwrap();
        branches.audio(&pipeline, &pad).unwrap();
        pipeline.set_state(gst::State::Playing).unwrap();
        let samples = [0.1f32, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8].map(f32::to_le_bytes);
        let samples = gst::Buffer::from_mut_slice(samples.as_flattened().to_vec());
        source.push_buffer(samples).unwrap();
        source.end_of_stream().unwrap();

        let heard = out.try_pull_sample(gst::ClockTime::from_seconds(10));
        let heard = heard.expect("it plays");
        let heard = heard.buffer().unwrap().map_readable().unwrap();
        assert_eq!(*heard, *[0.1f32, 0.2].map(f32::to_le_bytes).as_flattened());
        pipeline.set_state(gst::State::Null).unwrap();
    }

    #[test]
    fn traffic_is_measured_over_a_second_and_across_a_new_connection() {
        let mut traffic = Traffic::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);

        assert_eq!(traffic.rate(1_000, at(0)), None);
        assert_eq!(traffic.rate(5_000, at(500)), None);
        assert_eq!(traffic.rate(1_001_000, at(1_000)), Some(8.0));
        assert_eq!(traffic.rate(10, at(1_500)), Some(8.0));
        assert_eq!(traffic.rate(500_010, at(2_500)), Some(4.0));
    }
}
