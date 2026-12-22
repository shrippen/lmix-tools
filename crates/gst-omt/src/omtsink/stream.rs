//! One stream of `omtsink`: picture or sound, told apart by its caps.

use crate::formats;
use crate::omt::{AudioFrame, Picture, Sender, VideoFrame, TICK_NS};
use gstreamer as gst;
use gstreamer::glib;
use gstreamer::prelude::*;
use gstreamer::subclass::prelude::*;
use gstreamer_audio as gst_audio;
use gstreamer_base as gst_base;
use gstreamer_base::prelude::*;
use gstreamer_base::subclass::prelude::*;
use gstreamer_video as gst_video;
use gstreamer_video::prelude::*;
use std::sync::{Arc, LazyLock, Mutex};

/// A picture later than this is left out: a machine too slow to encode
/// loses pictures, but the picture does not fall behind the sound.
const MAX_LATENESS_NS: i64 = 100_000_000;
/// Per channel in one OMT frame; keeps 32 channels below libomt's 1 MiB.
const MAX_SAMPLES: usize = 4096;

/// The bin's sender, there from READY on.
pub type SharedSender = Arc<Mutex<Option<Arc<Sender>>>>;

glib::wrapper! {
    pub struct StreamSink(ObjectSubclass<StreamSinkImp>)
        @extends gst_base::BaseSink, gst::Element, gst::Object;
}

impl StreamSink {
    pub fn new(sender: &SharedSender) -> Self {
        let sink: Self = glib::Object::new();
        *sink.imp().sender.lock().unwrap() = sender.clone();
        sink
    }
}

enum Format {
    Video {
        info: gst_video::VideoInfo,
        picture: Picture,
    },
    Audio {
        info: gst_audio::AudioInfo,
        /// Kept between buffers to save the allocation.
        planes: Vec<f32>,
    },
}

#[derive(Default)]
pub struct StreamSinkImp {
    sender: Mutex<SharedSender>,
    format: Mutex<Option<Format>>,
}

static CAT: LazyLock<gst::DebugCategory> = LazyLock::new(|| {
    gst::DebugCategory::new("omtsink", gst::DebugColorFlags::empty(), Some("OMT sender"))
});

#[glib::object_subclass]
impl ObjectSubclass for StreamSinkImp {
    const NAME: &'static str = "GstOmtStreamSink";
    type Type = StreamSink;
    type ParentType = gst_base::BaseSink;
}

impl ObjectImpl for StreamSinkImp {}
impl GstObjectImpl for StreamSinkImp {}

impl ElementImpl for StreamSinkImp {
    fn pad_templates() -> &'static [gst::PadTemplate] {
        static TEMPLATES: LazyLock<Vec<gst::PadTemplate>> = LazyLock::new(|| {
            let mut caps = formats::SEND_VIDEO.clone();
            caps.merge(formats::AUDIO.clone());
            vec![gst::PadTemplate::new(
                "sink",
                gst::PadDirection::Sink,
                gst::PadPresence::Always,
                &caps,
            )
            .unwrap()]
        });
        &TEMPLATES
    }
}

impl BaseSinkImpl for StreamSinkImp {
    fn set_caps(&self, caps: &gst::Caps) -> Result<(), gst::LoggableError> {
        let refused = || gst::loggable_error!(CAT, "cannot send {}", caps);

        let sound = caps
            .structure(0)
            .is_some_and(|first| first.name() == "audio/x-raw");
        let format = if sound {
            let info = gst_audio::AudioInfo::from_caps(caps).map_err(|_| refused())?;
            Format::Audio {
                info,
                planes: Vec::new(),
            }
        } else {
            let info = gst_video::VideoInfo::from_caps(caps).map_err(|_| refused())?;
            let picture = formats::picture(&info).ok_or_else(refused)?;
            self.obj().set_max_lateness(MAX_LATENESS_NS);
            self.obj().set_qos(true);
            Format::Video { info, picture }
        };

        *self.format.lock().unwrap() = Some(format);
        Ok(())
    }

    fn render(&self, buffer: &gst::Buffer) -> Result<gst::FlowSuccess, gst::FlowError> {
        let sender = self.sender.lock().unwrap().lock().unwrap().clone();
        let sender = sender.ok_or(gst::FlowError::Flushing)?;
        let timestamp = self.timestamp(buffer);

        match self.format.lock().unwrap().as_mut() {
            Some(Format::Video { info, picture }) => {
                send_video(&sender, buffer, info, *picture, timestamp)
            }
            Some(Format::Audio { info, planes }) => {
                send_audio(&sender, buffer, info, planes, timestamp)
            }
            None => Err(gst::FlowError::NotNegotiated),
        }
    }
}

impl StreamSinkImp {
    /// The buffer's moment on the pipeline's clock, in 100 ns. The clock's
    /// time instead of the running time: it does not restart with the
    /// pipeline.
    fn timestamp(&self, buffer: &gst::Buffer) -> i64 {
        let sink = self.obj();
        let running = sink
            .segment()
            .downcast::<gst::ClockTime>()
            .ok()
            .and_then(|segment| segment.to_running_time(buffer.pts()))
            .or_else(|| sink.current_running_time())
            .unwrap_or_default();
        let time = sink.base_time().unwrap_or_default() + running;

        i64::try_from(time.nseconds() / TICK_NS).unwrap_or(0)
    }
}

fn send_video(
    sender: &Sender,
    buffer: &gst::Buffer,
    info: &gst_video::VideoInfo,
    mut picture: Picture,
    timestamp: i64,
) -> Result<gst::FlowSuccess, gst::FlowError> {
    let frame = gst_video::VideoFrameRef::from_buffer_ref_readable(buffer, info)
        .map_err(|_| gst::FlowError::Error)?;
    // A buffer may bring its own stride.
    picture.stride = frame.plane_stride()[0];
    let data = frame.plane_data(0).map_err(|_| gst::FlowError::Error)?;
    if data.len() < picture.stride as usize * picture.height as usize {
        return Err(gst::FlowError::Error);
    }

    sender.send_video(&VideoFrame {
        picture,
        timestamp,
        data,
    });
    Ok(gst::FlowSuccess::Ok)
}

fn send_audio(
    sender: &Sender,
    buffer: &gst::Buffer,
    info: &gst_audio::AudioInfo,
    planes: &mut Vec<f32>,
    timestamp: i64,
) -> Result<gst::FlowSuccess, gst::FlowError> {
    const TICKS_PER_SECOND: u64 = gst::ClockTime::SECOND.nseconds() / TICK_NS;

    let map = buffer.map_readable().map_err(|_| gst::FlowError::Error)?;
    let channels = info.channels() as usize;
    let samples: Vec<f32> = map
        .as_chunks()
        .0
        .iter()
        .map(|bytes| f32::from_ne_bytes(*bytes))
        .collect();

    for (index, block) in samples.chunks(MAX_SAMPLES * channels).enumerate() {
        let before = (index * MAX_SAMPLES) as u64;
        formats::deinterleave(block, channels, planes);

        sender.send_audio(&AudioFrame {
            rate: info.rate() as i32,
            channels: channels as i32,
            timestamp: timestamp + (before * TICKS_PER_SECOND / u64::from(info.rate())) as i64,
            planes,
        });
    }
    Ok(gst::FlowSuccess::Ok)
}
