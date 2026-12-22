//! Audio Bridge (LASTENHEFT §3.8): sound between this machine's devices and
//! the network.
//!
//! ```text
//!  send:  input ─ channels ─ queue ─ convert ─ gain ─ output (NDI, OMT)
//!  play:  NDI or OMT source ─ queue ─ convert ─ gain ─ output device
//! ```

use crate::devices::{self, OnLoss};
use crate::input::{self, Media, Stream};
use crate::speaker::{self, Buffer, MAX_GAIN_DB};
use crate::{attach, link, make, output, Error, Tool};
use gstreamer as gst;
use gstreamer::prelude::*;
use lmix_netsource::{Protocol, Source};

/// What both protocols are used with everywhere.
const RATE: i32 = 48_000;

#[derive(Debug, Clone)]
pub struct Send {
    /// The source's name, without the machine.
    pub name: String,
    /// An input, or an output for what is played there; `None`: the input
    /// the system prefers.
    pub input: Option<String>,
    /// The first so many; `None`: all the input has.
    pub channels: Option<i32>,
    pub gain_db: f64,
    /// Empty: every protocol that works here.
    pub protocols: Vec<Protocol>,
}

#[derive(Debug, Clone)]
pub struct Play {
    pub source: Source,
    /// `None`: the output the system prefers.
    pub output: Option<String>,
    pub gain_db: f64,
}

/// Sends an input as a source. `start_engine` comes first.
pub fn send(settings: &Send) -> Result<Tool, Error> {
    if settings.name.trim().is_empty() {
        return Err(Error::Setting("The source needs a name".to_owned()));
    }
    let protocols = match settings.protocols.as_slice() {
        [] => output::available()?,
        some => some.to_vec(),
    };
    let input = devices::input(settings.input.as_deref(), settings.channels)?;
    let channels = make("capsfilter")?;
    channels.set_property("caps", &input.caps);
    let format = make("capsfilter")?;
    format.set_property("caps", format_caps());
    let gain = gain(settings.gain_db)?;

    let pipeline = gst::Pipeline::new();
    let queue = make("queue")?;
    let convert = make("audioconvert")?;
    let arriving = input.caps.structure(0).expect("one").get::<i32>("channels");
    let arriving = arriving.expect("a number") as usize;
    convert.set_property("mix-matrix", speaker::pick(arriving, &input.order));
    let resample = make("audioresample")?;
    link(
        &pipeline,
        &[
            &input.element,
            &channels,
            &queue,
            &convert,
            &resample,
            &format,
            &gain,
        ],
    )?;
    output::add_sound(&pipeline, &protocols, &settings.name, &gain)?;
    Tool::start(pipeline)
}

fn format_caps() -> gst::Caps {
    gst::Caps::builder("audio/x-raw")
        .field("format", "F32LE")
        .field("rate", RATE)
        .build()
}

/// Plays the first two channels of a source. It waits for the source and goes on when it
/// comes back.
pub fn play(settings: &Play) -> Result<Tool, Error> {
    let sink = match &settings.output {
        Some(name) => devices::output(name, OnLoss::End)?,
        None => make("autoaudiosink")?,
    };
    let gain = gain(settings.gain_db)?;

    let pipeline = gst::Pipeline::new();
    speaker::set_buffer(&pipeline, Buffer::Safe);
    input::add(
        &pipeline,
        &settings.source,
        Stream::Sound,
        move |pipeline, media, pad| {
            if media == Media::Video {
                return Ok(());
            }
            let queue = make("queue")?;
            let convert = make("audioconvert")?;
            let arrival = convert.static_pad("sink").expect("audioconvert has one");
            speaker::hear_two(&arrival, &convert);
            let resample = make("audioresample")?;
            attach(pipeline, pad, &[&queue, &convert, &resample, &gain, &sink])
        },
    )?;
    Tool::start(pipeline)
}

fn gain(db: f64) -> Result<gst::Element, Error> {
    if db.is_nan() || db > MAX_GAIN_DB {
        return Err(Error::Setting(format!("{db} dB: at most {MAX_GAIN_DB}")));
    }
    let volume = make("volume")?;
    speaker::amplify(&volume, db);
    Ok(volume)
}
