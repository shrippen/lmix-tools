//! What a received source is like: format, rate, lost pictures, levels
//! (TMO.4, TMO.13). Counted where the frames pass, so it holds for NDI and
//! OMT alike.

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_audio as gst_audio;
use gstreamer_video as gst_video;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The picture rate is measured over this time.
const RATE_WINDOW: Duration = Duration::from_secs(1);
/// Longer without a picture: the source is gone.
const SILENCE: Duration = Duration::from_secs(1);

/// Whether the source sends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Signal {
    /// Nothing came yet.
    #[default]
    Waiting,
    Present,
    Lost,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub fps: (i32, i32),
    pub scan: Scan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scan {
    Progressive,
    Interlaced,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sound {
    pub rate: u32,
    pub channels: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Values {
    pub signal: Signal,
    pub picture: Option<Picture>,
    pub sound: Option<Sound>,
    /// Pictures of the last second.
    pub pictures_per_second: f64,
    /// Pictures missing between those that came.
    pub lost: u64,
    /// Pauses too long to count pictures: trouble, or a new start of the
    /// source.
    pub outages: u64,
    /// Peak of each channel since the last reading, in dBFS.
    pub peaks_dbfs: Vec<f64>,
}

#[derive(Default)]
struct State {
    values: Values,
    last_time: Option<gst::ClockTime>,
    last_picture: Option<Instant>,
    last_sound: Option<Instant>,
    window: Option<(Instant, u32)>,
    peaks: Vec<f32>,
}

/// Shared by the pipeline, which counts, and whoever reads.
#[derive(Clone, Default)]
pub struct Meter(Arc<Mutex<State>>);

impl Meter {
    pub fn read(&self) -> Values {
        let mut state = self.0.lock().unwrap();
        // Sound alone counts for a source that never sent a picture.
        let last = state.last_picture.or(state.last_sound);
        let silent = last.map(|last| last.elapsed() > SILENCE);

        state.values.signal = match silent {
            None => Signal::Waiting,
            Some(false) => Signal::Present,
            Some(true) => Signal::Lost,
        };
        if state.values.signal == Signal::Lost {
            state.values.pictures_per_second = 0.0;
        }

        let peaks = std::mem::take(&mut state.peaks);
        state.values.peaks_dbfs = peaks.iter().map(|peak| dbfs(*peak)).collect();
        state.values.clone()
    }

    /// Counts the pictures that pass `pad`.
    pub fn count_video(&self, pad: &gst::Pad) {
        let meter = self.clone();
        watch(pad, move |data| {
            let mut state = meter.0.lock().unwrap();
            match data {
                Data::Caps(caps) => {
                    let info = gst_video::VideoInfo::from_caps(caps).ok();
                    state.values.picture = info.as_ref().map(Picture::of);
                    // A new rate: the gap to the old one says nothing.
                    state.last_time = None;
                }
                Data::Buffer(buffer) => state.picture(buffer.pts(), Instant::now()),
            }
        });
    }

    /// Reads the levels of the sound that passes `pad`: F32, interleaved.
    pub fn measure_audio(&self, pad: &gst::Pad) {
        let meter = self.clone();
        watch(pad, move |data| {
            let mut state = meter.0.lock().unwrap();
            match data {
                Data::Caps(caps) => {
                    let info = gst_audio::AudioInfo::from_caps(caps).ok();
                    state.values.sound = info.map(|info| Sound {
                        rate: info.rate(),
                        channels: info.channels() as usize,
                    });
                    state.peaks.clear();
                }
                Data::Buffer(buffer) => {
                    if let Ok(map) = buffer.map_readable() {
                        state.sound(&map, Instant::now());
                    }
                }
            }
        });
    }
}

impl State {
    fn picture(&mut self, time: Option<gst::ClockTime>, now: Instant) {
        // The source may have begun anew: its times then say nothing.
        if self.last_picture.is_some_and(|last| now - last > SILENCE) {
            self.last_time = None;
            self.values.outages += 1;
        }
        self.last_picture = Some(now);
        self.values.lost += self.missing_before(time);
        self.last_time = time;

        let (start, count) = self.window.get_or_insert((now, 0));
        let passed = now - *start;
        if passed >= RATE_WINDOW {
            self.values.pictures_per_second = f64::from(*count) / passed.as_secs_f64();
            (*start, *count) = (now, 0);
        }
        *count += 1;
    }

    /// The timestamps run evenly; a gap of three frames misses two.
    fn missing_before(&self, time: Option<gst::ClockTime>) -> u64 {
        let (Some(last), Some(time), Some(picture)) =
            (self.last_time, time, self.values.picture.as_ref())
        else {
            return 0;
        };
        let (n, d) = picture.fps;
        if n <= 0 {
            return 0;
        }

        let gap = time.saturating_sub(last).nseconds() as f64;
        let frame = 1e9 * f64::from(d) / f64::from(n);
        ((gap / frame).round() as u64).saturating_sub(1)
    }

    fn sound(&mut self, data: &[u8], now: Instant) {
        self.last_sound = Some(now);
        let channels = self.values.sound.as_ref().map_or(1, |sound| sound.channels);
        self.peaks.resize(channels, 0.0);

        for (index, bytes) in data.as_chunks().0.iter().enumerate() {
            let peak = &mut self.peaks[index % channels];
            *peak = peak.max(f32::from_ne_bytes(*bytes).abs());
        }
    }
}

impl Picture {
    fn of(info: &gst_video::VideoInfo) -> Self {
        Self {
            width: info.width(),
            height: info.height(),
            fps: (info.fps().numer(), info.fps().denom()),
            scan: if info.is_interlaced() {
                Scan::Interlaced
            } else {
                Scan::Progressive
            },
        }
    }
}

fn dbfs(peak: f32) -> f64 {
    20.0 * f64::from(peak).log10()
}

enum Data<'a> {
    Caps(&'a gst::CapsRef),
    Buffer(&'a gst::BufferRef),
}

fn watch(pad: &gst::Pad, take: impl Fn(Data) + Send + Sync + 'static) {
    let kinds = gst::PadProbeType::BUFFER | gst::PadProbeType::EVENT_DOWNSTREAM;
    pad.add_probe(kinds, move |_, info| {
        if let Some(buffer) = info.buffer() {
            take(Data::Buffer(buffer));
        } else if let Some(gst::EventView::Caps(event)) = info.event().map(|event| event.view()) {
            take(Data::Caps(event.caps()));
        }
        gst::PadProbeReturn::Ok
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_50_fps() -> State {
        let mut state = State::default();
        state.values.picture = Some(Picture {
            width: 1920,
            height: 1080,
            fps: (50, 1),
            scan: Scan::Progressive,
        });
        state
    }

    #[test]
    fn missing_pictures_are_counted_through_jitter() {
        let mut state = at_50_fps();
        // 20 ms apart, give or take 5; after 60 two are missing.
        for ms in [0, 22, 39, 60, 121, 140] {
            state.picture(Some(gst::ClockTime::from_mseconds(ms)), Instant::now());
        }
        assert_eq!(state.values.lost, 2);
    }

    #[test]
    fn a_long_pause_is_one_outage() {
        let mut state = at_50_fps();
        let start = Instant::now();
        for seconds in [0, 10, 20] {
            let time = gst::ClockTime::from_seconds(seconds);
            state.picture(Some(time), start + time.into());
        }
        assert_eq!((state.values.lost, state.values.outages), (0, 2));
    }

    #[test]
    fn sound_alone_is_a_signal_but_not_for_a_lost_picture() {
        let meter = Meter::default();
        let mut state = meter.0.lock().unwrap();
        state.sound(&[], Instant::now());
        drop(state);
        assert_eq!(meter.read().signal, Signal::Present);

        let mut state = meter.0.lock().unwrap();
        state.picture(None, Instant::now() - 2 * SILENCE);
        drop(state);
        assert_eq!(meter.read().signal, Signal::Lost);
    }

    #[test]
    fn the_rate_is_what_comes_not_what_is_promised() {
        let mut state = at_50_fps();
        let start = Instant::now();
        for frame in 0..=25 {
            state.picture(None, start + frame * Duration::from_millis(40));
        }
        assert_eq!(state.values.pictures_per_second, 25.0);
    }

    #[test]
    fn a_reading_takes_the_peaks_along() {
        let meter = Meter::default();
        {
            let mut state = meter.0.lock().unwrap();
            state.values.sound = Some(Sound {
                rate: 48_000,
                channels: 2,
            });
            let samples = [0.5f32, 0.0, -1.0, 0.0].map(f32::to_ne_bytes);
            state.sound(samples.as_flattened(), Instant::now());
        }
        assert_eq!(meter.read().peaks_dbfs, [0.0, f64::NEG_INFINITY]);
        assert!(meter.read().peaks_dbfs.is_empty());
    }
}
