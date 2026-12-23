//! What moves in a test picture: the bar, and the label with clock and
//! frame counter.

use super::Settings;
use gstreamer as gst;
use gstreamer::glib;
use gstreamer::prelude::*;

/// Seconds the bar takes from edge to edge.
const SWEEP_SECONDS: u64 = 4;
/// Bars side by side that would fill the picture.
const BAR_PART: usize = 60;
/// Two pixels of white in UYVY.
const WHITE: [u8; 4] = [128, 235, 128, 235];

/// The frame's number since the start.
pub fn frame(settings: &Settings, time: gst::ClockTime) -> u64 {
    let (n, d) = settings.fps;
    // Rounded: a time stamp is cut to whole nanoseconds.
    time.mul_div_round(n as u64, d as u64 * gst::ClockTime::SECOND.nseconds())
        .map_or(0, gst::ClockTime::nseconds)
}

/// Draws an upright white bar that moves by the same whole number of
/// pixels with every frame: any stutter is the way's fault.
pub fn draw_bar(settings: &Settings, frame: u64, data: &mut [u8]) {
    let pairs = settings.width / 2;
    let (n, d) = settings.fps;
    let frames = (SWEEP_SECONDS * n as u64 / d as u64).max(1);
    let step = (pairs as u64).div_ceil(frames);

    let left = (frame * step % pairs as u64) as usize;
    let width = (pairs / BAR_PART).max(1);

    for row in data.chunks_exact_mut(settings.width * 2) {
        for pair in left..(left + width).min(pairs) {
            row[pair * 4..][..4].copy_from_slice(&WHITE);
        }
    }
}

/// Name, time of day and frame number: a frozen way shows at once. In
/// Pango's markup, as `textoverlay` reads it.
pub fn label(settings: &Settings, frame: u64) -> String {
    let time = glib::DateTime::now_local().and_then(|now| now.format("%H:%M:%S"));
    format!(
        "{}\n{}  #{frame:07}",
        glib::markup_escape_text(&settings.name),
        time.unwrap_or_default()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// White pixels of the label as `textoverlay` draws it.
    fn drawn(name: &str) -> usize {
        crate::start_engine().unwrap();
        let settings = Settings {
            name: name.to_owned(),
            ..Settings::default()
        };
        let pipeline = "videotestsrc num-buffers=1 pattern=black \
             ! video/x-raw,format=GRAY8,width=640,height=360 ! textoverlay name=label \
             ! appsink name=out sync=false";
        let pipeline = gst::parse::launch(pipeline).unwrap();
        let pipeline = pipeline.downcast::<gst::Bin>().unwrap();
        let overlay = pipeline.by_name("label").unwrap();
        overlay.set_property("text", label(&settings, 0));
        let out = pipeline.by_name("out").unwrap();
        let out = out.downcast::<gstreamer_app::AppSink>().unwrap();

        pipeline.set_state(gst::State::Playing).unwrap();
        let sample = out.pull_sample().unwrap();
        pipeline.set_state(gst::State::Null).unwrap();

        let map = sample.buffer().unwrap().map_readable().unwrap();
        map.iter().filter(|pixel| **pixel > 200).count()
    }

    #[test]
    fn any_name_can_be_drawn() {
        let plain = drawn("Ton + Bild");
        assert!(plain > 0);
        for name in ["Ton & Bild", "Ton < Bild", "<b>Bild"] {
            assert!(drawn(name) > plain / 2, "{name}");
        }
    }

    #[test]
    fn frames_are_counted_at_odd_rates() {
        let settings = Settings {
            fps: (60_000, 1001),
            ..Settings::default()
        };
        for number in [0, 1, 2, 59, 60, 1_000_003] {
            let time = gst::ClockTime::SECOND.mul_div_floor(number * 1001, 60_000);
            assert_eq!(frame(&settings, time.unwrap()), number);
        }
    }

    #[test]
    fn the_bar_moves_evenly_and_stays_in_the_picture() {
        let settings = Settings {
            width: 1280,
            height: 2,
            fps: (50, 1),
            ..Settings::default()
        };
        let left = |frame| {
            let mut data = vec![0; 1280 * 2 * 2];
            draw_bar(&settings, frame, &mut data);
            data.iter().position(|byte| *byte == 235).unwrap() / 2
        };

        assert_eq!([0, 1, 2, 3].map(left), [0, 8, 16, 24]);
        assert_eq!(left(159), 1272);
        assert_eq!(left(160), 0);
    }
}
