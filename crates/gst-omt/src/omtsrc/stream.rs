//! The threads of `omtsrc`, two each for picture and sound:
//!
//! ```text
//!  libomt ─► Intake ─► Line ─► Stream ─► pad
//!            copies, gives     makes the pad,
//!            the time          waits for the sink
//! ```

use super::line::Line;
use crate::formats;
use crate::omt::{Audio, Media, Received, Receiver, Statistics, Video, TICK_NS};
use crate::timeline::{Flow, Timeline};
use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_audio as gst_audio;
use gstreamer_video as gst_video;
use gstreamer_video::prelude::*;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// How long a thread waits for a frame before it looks whether to stop.
const PATIENCE: Duration = Duration::from_millis(100);

/// How much longer than its latency a frame may wait for the sink.
const RESERVE: Duration = Duration::from_millis(200);

/// A frame on its way, with its time already.
struct Item {
    format: Format,
    buffer: gst::Buffer,
}

/// One connection, shared by the element and its threads.
pub struct Session {
    pub receiver: Receiver,
    timeline: Mutex<Timeline>,
    latency: gst::ClockTime,
    video: Line<Item>,
    audio: Line<Item>,
    /// Tells players that picture and sound belong together.
    group: gst::GroupId,
    playing: AtomicBool,
    stopped: AtomicBool,
}

impl Session {
    pub fn new(receiver: Receiver, latency: gst::ClockTime) -> Self {
        let limit = Duration::from(latency) + RESERVE;
        Self {
            receiver,
            video: Line::new(limit),
            audio: Line::new(limit),
            timeline: Mutex::new(Timeline::new(latency.nseconds() as i64)),
            latency,
            group: gst::GroupId::next(),
            playing: AtomicBool::new(false),
            stopped: AtomicBool::new(false),
        }
    }

    pub fn set_playing(&self, playing: bool) {
        if playing {
            // Running time stood still in PAUSED; the sender's did not.
            *self.timeline.lock().unwrap() = Timeline::new(self.latency.nseconds() as i64);
        }
        self.playing.store(playing, Ordering::SeqCst);
    }

    fn line(&self, media: Media) -> &Line<Item> {
        match media {
            Media::Video => &self.video,
            Media::Audio => &self.audio,
        }
    }

    /// As libomt counts, and what waited too long for the sink.
    pub fn statistics(&self, media: Media) -> Statistics {
        let mut statistics = self.receiver.statistics(media);
        statistics.dropped += self.line(media).dropped();
        statistics
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
    }

    fn is_playing(&self) -> bool {
        self.playing.load(Ordering::SeqCst)
    }

    fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }
}

pub fn spawn(
    element: &super::OmtSrc,
    session: &Arc<Session>,
    media: Media,
) -> io::Result<[JoinHandle<()>; 2]> {
    let mut intake = Intake {
        element: element.downgrade(),
        session: session.clone(),
        media,
        waiting: true,
    };
    let mut stream = Stream {
        element: element.downgrade(),
        session: session.clone(),
        media,
        pad: None,
        format: None,
    };

    let thread = |part: &str| {
        let name = format!("omtsrc-{}-{part}", name(media));
        std::thread::Builder::new().name(name)
    };
    let intake = thread("in").spawn(move || while intake.step().is_ok() {})?;
    let stream = thread("out").spawn(move || while stream.step().is_ok() {})?;
    Ok([intake, stream])
}

fn name(media: Media) -> &'static str {
    match media {
        Media::Video => "video",
        Media::Audio => "audio",
    }
}

enum Format {
    Video(gst_video::VideoInfo),
    Audio(gst_audio::AudioInfo),
}

impl Format {
    fn caps(&self) -> Option<gst::Caps> {
        match self {
            Self::Video(info) => info.to_caps().ok(),
            Self::Audio(info) => info.to_caps().ok(),
        }
    }

    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Video(a), Self::Video(b)) => a == b,
            (Self::Audio(a), Self::Audio(b)) => a == b,
            _ => false,
        }
    }
}

/// The thread's work is over.
struct Done;

/// Takes the frames from libomt.
struct Intake {
    element: gst::glib::WeakRef<super::OmtSrc>,
    session: Arc<Session>,
    media: Media,
    /// The last wait for a frame was in vain: the next may be the first of
    /// a new connection.
    waiting: bool,
}

impl Intake {
    /// Waits for one frame, gives it its time and puts it in the line.
    fn step(&mut self) -> Result<(), Done> {
        if self.session.is_stopped() {
            return Err(Done);
        }
        let element = self.element.upgrade().ok_or(Done)?;

        let session = self.session.clone();
        let frame = session
            .receiver
            .receive(self.media, PATIENCE, |frame, timestamp| {
                let arrival = element.current_running_time();
                read(frame).map(|(format, buffer)| (format, buffer, timestamp, arrival))
            });
        self.renew_tally(frame.is_some());
        let Some(Some((format, mut buffer, timestamp, arrival))) = frame else {
            return Ok(());
        };
        // In PAUSED frames are taken and dropped: later they would be old.
        let (Some(arrival), true) = (arrival, session.is_playing()) else {
            return Ok(());
        };

        let timestamp = timestamp.saturating_mul(TICK_NS as i64);
        let (time, flow) =
            session
                .timeline
                .lock()
                .unwrap()
                .map(self.media, timestamp, arrival.nseconds() as i64);
        {
            let buffer = buffer.make_mut();
            buffer.set_pts(gst::ClockTime::from_nseconds(time.max(0) as u64));
            if flow == Flow::Fresh {
                buffer.set_flags(gst::BufferFlags::DISCONT);
            }
        }
        session.line(self.media).push(Item { format, buffer });
        Ok(())
    }

    /// libomt tells a new connection the tally only with a picture in it; a
    /// receiver of sound alone has to repeat it.
    fn renew_tally(&mut self, received: bool) {
        if received && self.waiting && self.media == Media::Audio {
            self.session.receiver.send_tally();
        }
        self.waiting = !received;
    }
}

/// Passes the frames on.
struct Stream {
    element: gst::glib::WeakRef<super::OmtSrc>,
    session: Arc<Session>,
    media: Media,
    /// There from the first frame on.
    pad: Option<gst::Pad>,
    format: Option<Format>,
}

impl Stream {
    fn step(&mut self) -> Result<(), Done> {
        if self.session.is_stopped() {
            return Err(Done);
        }
        let Some(item) = self.session.line(self.media).pop(PATIENCE) else {
            return Ok(());
        };
        let element = self.element.upgrade().ok_or(Done)?;

        let pad = self.pad(&element)?;
        self.announce(&pad, item.format);
        self.push(&element, &pad, item.buffer)
    }

    /// The pad, made with the first frame.
    fn pad(&mut self, element: &super::OmtSrc) -> Result<gst::Pad, Done> {
        if let Some(pad) = &self.pad {
            return Ok(pad.clone());
        }

        let template = element.pad_template(name(self.media)).ok_or(Done)?;
        let latency = self.session.latency;
        let pad = gst::Pad::builder_from_template(&template)
            .name(name(self.media))
            .query_function(move |pad, parent, query| {
                if let gst::QueryViewMut::Latency(query) = query.view_mut() {
                    query.set(true, latency, gst::ClockTime::NONE);
                    return true;
                }
                gst::Pad::query_default(pad, parent, query)
            })
            .build();
        pad.set_active(true).map_err(|_| Done)?;

        let id = format!("{}/{}", element.name(), name(self.media));
        pad.push_event(
            gst::event::StreamStart::builder(&id)
                .group_id(self.session.group)
                .build(),
        );
        element.add_pad(&pad).map_err(|_| Done)?;
        // The pipeline asked for the latency before this pad was there.
        let _ = element.post_message(gst::message::Latency::builder().src(element).build());

        self.pad = Some(pad.clone());
        Ok(pad)
    }

    /// Tells downstream about a new format.
    fn announce(&mut self, pad: &gst::Pad, format: Format) {
        if self.format.as_ref().is_some_and(|old| old.same(&format)) {
            return;
        }
        let Some(caps) = format.caps() else {
            return;
        };

        pad.push_event(gst::event::Caps::new(&caps));
        if self.format.is_none() {
            let segment = gst::FormattedSegment::<gst::ClockTime>::new();
            pad.push_event(gst::event::Segment::new(&segment));
        }
        self.format = Some(format);
    }

    fn push(
        &self,
        element: &super::OmtSrc,
        pad: &gst::Pad,
        buffer: gst::Buffer,
    ) -> Result<(), Done> {
        match pad.push(buffer) {
            // Nobody listens here; the other pad goes on, and somebody may
            // still link this one.
            Ok(_) | Err(gst::FlowError::NotLinked) => Ok(()),
            Err(gst::FlowError::Flushing | gst::FlowError::Eos) => Err(Done),
            Err(error) => {
                gst::element_error!(
                    element,
                    gst::StreamError::Failed,
                    ["{} stopped: {}", name(self.media), error]
                );
                Err(Done)
            }
        }
    }
}

/// Copies a frame out of libomt's memory. `None` for one GStreamer has no
/// format for.
fn read(frame: Received) -> Option<(Format, gst::Buffer)> {
    match frame {
        Received::Video(video) => read_video(&video),
        Received::Audio(audio) => read_audio(&audio),
    }
}

fn read_video(video: &Video) -> Option<(Format, gst::Buffer)> {
    let info = formats::video_info(&video.picture)?;
    let mut buffer = gst::Buffer::with_size(info.size()).ok()?;
    {
        let buffer = buffer.get_mut()?;
        buffer.set_duration(duration(info.fps()));
        if info.is_interlaced() {
            // OMT does not say which field is first; HD is top field first.
            buffer.set_video_flags(
                gst_video::VideoBufferFlags::INTERLACED | gst_video::VideoBufferFlags::TFF,
            );
        }

        let stride = info.stride()[0] as usize;
        let row = video.picture.width as usize * video.picture.pixels.bytes();
        let mut map = buffer.map_writable().ok()?;
        for (to, from) in map
            .chunks_exact_mut(stride)
            .zip(video.data.chunks_exact(video.picture.stride as usize))
        {
            to[..row].copy_from_slice(&from[..row]);
        }
    }
    Some((Format::Video(info), buffer))
}

/// How long a picture stands; none for a source without a fixed rate.
fn duration(fps: gst::Fraction) -> Option<gst::ClockTime> {
    let (pictures, seconds) = (fps.numer() as u64, fps.denom() as u64);
    gst::ClockTime::SECOND.mul_div_floor(seconds, pictures)
}

fn read_audio(audio: &Audio) -> Option<(Format, gst::Buffer)> {
    let info = formats::audio_info(audio)?;
    let mut samples = vec![0f32; audio.planes.len()];
    formats::interleave(audio.planes, audio.channels as usize, &mut samples);

    let bytes: Vec<u8> = samples
        .iter()
        .flat_map(|value| value.to_ne_bytes())
        .collect();
    let mut buffer = gst::Buffer::from_mut_slice(bytes);
    buffer.get_mut()?.set_duration(
        gst::ClockTime::SECOND.mul_div_floor(audio.samples as u64, audio.rate as u64),
    );
    Some((Format::Audio(info), buffer))
}
