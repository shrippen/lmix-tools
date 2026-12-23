//! Test Patterns (LASTENHEFT §3.3): test pictures and a test tone as a
//! source on the network.
//!
//! ```text
//!  picture ─ appsrc ─ imagefreeze ─ moving bar ─ label ─┐
//!                                                       ├─ output (NDI, OMT)
//!  audiotestsrc ─ tone ─────────────────────────────────┘
//! ```

mod live;
mod picture;
mod tone;

pub use tone::Tone;

use crate::{link, make, output, Error, Tool};
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_audio as gst_audio;
use gstreamer_video as gst_video;
use lmix_netsource::Protocol;
use picture::Picture;

const RATE: u32 = 48_000;
/// What OMT carries in one source.
const MAX_CHANNELS: usize = 32;
/// 2160p in both directions; smaller than 16 OMT does not encode.
const SIDES: std::ops::RangeInclusive<usize> = 16..=4096;
const MAX_FPS: i32 = 240;
/// Label height in parts of the picture height.
const LABEL_PART: usize = 20;
/// Where the label stands, from the top: over the bars, not over the
/// brightness stripes below them, and inside the circle.
const LABEL_TOP: f64 = 0.65;
/// From here on the colours are those of HD (BT.709).
const HD_HEIGHT: usize = 720;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pattern {
    /// Colour bars at 75 %, below them stripes to set the brightness.
    Bars75,
    Bars100,
    /// Grey in steps and as a ramp.
    Gray,
    Grid,
    /// A circle over a grid, for geometry.
    Circle,
    /// Lines of 1 to 4 pixels.
    Sharpness,
    /// A bar that moves evenly.
    Motion,
    Black,
    /// One colour, red, green and blue.
    Color([u8; 3]),
}

/// Name, clock and frame counter in the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    Shown,
    Hidden,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The source's name, without the machine.
    pub name: String,
    pub width: usize,
    pub height: usize,
    pub fps: (i32, i32),
    /// Empty: every protocol that works here.
    pub protocols: Vec<Protocol>,
    pub pattern: Pattern,
    pub label: Label,
    pub tone: Tone,
    /// Level of the tone, 0 is full scale.
    pub level_dbfs: f64,
    pub channels: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            name: "Test Patterns".to_owned(),
            width: 1920,
            height: 1080,
            fps: (50, 1),
            protocols: Vec::new(),
            pattern: Pattern::Bars75,
            label: Label::Shown,
            tone: Tone::Steady,
            // EBU R 68: the alignment level.
            level_dbfs: -18.0,
            channels: 2,
        }
    }
}

impl Settings {
    fn check(&self) -> Result<(), Error> {
        let wrong = |text: String| Err(Error::Setting(text));

        if self.name.trim().is_empty() {
            return wrong("The source needs a name".to_owned());
        }
        let sides = SIDES.contains(&self.width) && SIDES.contains(&self.height);
        if !sides || !self.width.is_multiple_of(2) {
            let (width, height) = (self.width, self.height);
            return wrong(format!("{width}x{height}: 16 to 4096, the width even"));
        }
        let (n, d) = self.fps;
        if n <= 0 || d <= 0 || n / d > MAX_FPS {
            return wrong(format!("{n}/{d} is no frame rate up to {MAX_FPS}"));
        }
        if !(1..=MAX_CHANNELS).contains(&self.channels) {
            return wrong(format!("{} channels: 1 to {MAX_CHANNELS}", self.channels));
        }
        if self.level_dbfs.is_nan() || self.level_dbfs > 0.0 {
            return wrong(format!("{} dBFS: at most 0", self.level_dbfs));
        }
        Ok(())
    }
}

/// Starts sending. `start_engine` comes first.
pub fn start(settings: &Settings) -> Result<Tool, Error> {
    settings.check()?;
    let protocols = match settings.protocols.as_slice() {
        [] => output::available()?,
        some => some.to_vec(),
    };

    let pipeline = gst::Pipeline::new();
    let video = add_video(&pipeline, settings)?;
    let audio = add_audio(&pipeline, settings)?;
    output::add(&pipeline, &protocols, &settings.name, &video, &audio)?;
    Tool::start(pipeline)
}

fn add_video(pipeline: &gst::Pipeline, settings: &Settings) -> Result<gst::Element, Error> {
    let picture = picture::draw(settings.pattern, settings.width, settings.height);
    let caps = video_caps(settings)?;

    let source = still(picture, &caps);
    let freeze = make("imagefreeze")?;
    freeze.set_property("is-live", true);
    let filter = make("capsfilter")?;
    filter.set_property("caps", &caps);
    let label = make("textoverlay")?;
    label.set_property_from_str("valignment", "position");
    label.set_property("ypos", LABEL_TOP);
    label.set_property("silent", settings.label == Label::Hidden);
    label.set_property("shaded-background", true);
    label.set_property("auto-resize", false);
    // Pango's points: 1/72 inch at 96 dpi.
    let points = settings.height / LABEL_PART * 3 / 4;
    label.set_property("font-desc", format!("Monospace {points}"));

    animate(&filter, &label, settings);
    link(pipeline, &[source.upcast_ref(), &freeze, &filter, &label])?;
    Ok(label)
}

fn video_caps(settings: &Settings) -> Result<gst::Caps, Error> {
    let (width, height) = (settings.width as u32, settings.height as u32);
    let colorimetry = if settings.height < HD_HEIGHT {
        "bt601"
    } else {
        "bt709"
    };
    let info = gst_video::VideoInfo::builder(gst_video::VideoFormat::Uyvy, width, height)
        .fps(gst::Fraction::new(settings.fps.0, settings.fps.1))
        .colorimetry_if_some(colorimetry.parse().ok().as_ref())
        .build()?;
    Ok(info.to_caps()?)
}

/// Hands out the picture once; `imagefreeze` repeats it.
fn still(picture: Picture, caps: &gst::Caps) -> gst_app::AppSrc {
    debug_assert_eq!(picture.data.len(), picture.width * picture.height * 2);

    let source = gst_app::AppSrc::builder()
        .caps(caps)
        .format(gst::Format::Time)
        .build();
    // Both only fail in a source that is stopping.
    let _ = source.push_buffer(gst::Buffer::from_mut_slice(picture.data));
    let _ = source.end_of_stream();
    source
}

/// Changes every frame on its way: bar and label.
fn animate(filter: &gst::Element, label: &gst::Element, settings: &Settings) {
    let settings = settings.clone();
    let label = label.downgrade();
    let pad = filter.static_pad("src").expect("capsfilter has one");

    pad.add_probe(gst::PadProbeType::BUFFER, move |_, info| {
        let (Some(buffer), Some(label)) = (info.buffer_mut(), label.upgrade()) else {
            return gst::PadProbeReturn::Ok;
        };
        let frame = live::frame(&settings, buffer.pts().unwrap_or_default());

        if settings.label == Label::Shown {
            label.set_property("text", live::label(&settings, frame));
        }
        if settings.pattern == Pattern::Motion {
            // Copies the picture: `imagefreeze` keeps its own.
            if let Ok(mut map) = buffer.make_mut().map_writable() {
                live::draw_bar(&settings, frame, &mut map);
            }
        }
        gst::PadProbeReturn::Ok
    });
}

/// `audiotestsrc` gives the pace, the samples are ours.
fn add_audio(pipeline: &gst::Pipeline, settings: &Settings) -> Result<gst::Element, Error> {
    let source = make("audiotestsrc")?;
    source.set_property("is-live", true);
    source.set_property_from_str("wave", "silence");
    let filter = make("capsfilter")?;
    filter.set_property("caps", audio_caps(settings.channels)?);

    let generator = tone::Generator {
        tone: settings.tone,
        peak: 10f64.powf(settings.level_dbfs / 20.0) as f32,
        rate: RATE,
        channels: settings.channels,
    };
    let pad = filter.static_pad("src").expect("capsfilter has one");
    pad.add_probe(gst::PadProbeType::BUFFER, move |_, info| {
        let Some(buffer) = info.buffer_mut() else {
            return gst::PadProbeReturn::Ok;
        };
        // audiotestsrc counts its samples there.
        let first = buffer.offset();
        if let Ok(mut map) = buffer.make_mut().map_writable() {
            let mut samples = vec![0.0; map.len() / size_of::<f32>()];
            generator.fill(first, &mut samples);
            for (to, from) in map.as_chunks_mut().0.iter_mut().zip(&samples) {
                *to = from.to_ne_bytes();
            }
        }
        gst::PadProbeReturn::Ok
    });

    link(pipeline, &[&source, &filter])?;
    Ok(filter)
}

fn audio_caps(channels: usize) -> Result<gst::Caps, Error> {
    let format = gst_audio::AUDIO_FORMAT_F32;
    // Test channels stand for themselves, not for front left and so on.
    let positions = vec![gst_audio::AudioChannelPosition::None; channels];
    let info = gst_audio::AudioInfo::builder(format, RATE, channels as u32)
        .positions(&positions)
        .build()?;
    Ok(info.to_caps()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_nobody_can_send_are_refused() {
        assert!(Settings::default().check().is_ok());

        let wrong: [fn(&mut Settings); 8] = [
            |s| s.name = " ".to_owned(),
            |s| s.width = 1921,
            |s| s.height = 0,
            |s| s.fps = (0, 1),
            |s| s.fps = (50, 0),
            |s| s.channels = 0,
            |s| s.level_dbfs = 1.0,
            |s| s.level_dbfs = f64::NAN,
        ];
        for (index, break_it) in wrong.iter().enumerate() {
            let mut settings = Settings::default();
            break_it(&mut settings);
            assert!(settings.check().is_err(), "{index}");
        }
    }
}
