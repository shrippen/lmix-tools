//! Test Patterns to a receiver, over OMT and the real libomt
//! (`scripts/check.sh omt`).

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_audio as gst_audio;
use gstreamer_video as gst_video;
use lmix_netsource::{Protocol, Source};
use lmix_tools_core::patterns::{self, Label, Pattern, Settings};

const PATIENCE: gst::ClockTime = gst::ClockTime::from_seconds(20);

struct Receiver {
    pipeline: gst::Pipeline,
    video: gst_app::AppSink,
    audio: gst_app::AppSink,
}

impl Receiver {
    fn start(name: &str) -> Self {
        let machine = gst::glib::host_name().to_uppercase();
        let source = Source::named(Protocol::Omt, &format!("{machine} ({name})"));
        let source = source.receiver().unwrap();
        let sink = || {
            gst_app::AppSink::builder()
                .sync(false)
                .async_(false)
                .build()
        };
        let (video, audio) = (sink(), sink());

        let pipeline = gst::Pipeline::new();
        pipeline
            .add_many([&source, video.upcast_ref(), audio.upcast_ref()])
            .unwrap();
        let (to_video, to_audio) = (video.clone(), audio.clone());
        source.connect_pad_added(move |_, pad| {
            let sink = match pad.name().as_str() {
                "video" => &to_video,
                _ => &to_audio,
            };
            pad.link(&sink.static_pad("sink").unwrap()).unwrap();
        });
        pipeline.set_state(gst::State::Playing).unwrap();

        Self {
            pipeline,
            video,
            audio,
        }
    }
}

impl Drop for Receiver {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}

fn settings(name: &str) -> Settings {
    Settings {
        name: format!("{name}-{}", std::process::id()),
        protocols: vec![Protocol::Omt],
        ..Settings::default()
    }
}

fn pull(sink: &gst_app::AppSink) -> gst::Sample {
    sink.try_pull_sample(PATIENCE).expect("a frame in time")
}

#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn the_receiver_reads_format_colours_and_level() {
    lmix_tools_core::start_engine().unwrap();
    let settings = Settings {
        label: Label::Hidden,
        ..settings("Bars")
    };
    let tool = patterns::start(&settings).unwrap();
    let receiver = Receiver::start(&settings.name);

    let sample = pull(&receiver.video);
    let info = gst_video::VideoInfo::from_caps(sample.caps().unwrap()).unwrap();
    assert_eq!((info.width(), info.height()), (1920, 1080));
    assert_eq!(info.fps(), gst::Fraction::new(50, 1));
    let bt709 = "bt709".parse::<gst_video::VideoColorimetry>().unwrap();
    assert_eq!(info.colorimetry(), bt709);

    // The middle of the 75 % red bar: Cb 109, Y 51, Cr 212.
    let map = sample.buffer().unwrap().map_readable().unwrap();
    let at = 400 * info.stride()[0] as usize + (5 * 240 + 120) * 2;
    for (value, wanted) in map[at..].iter().zip([109u8, 51, 212, 51]) {
        assert!(value.abs_diff(wanted) <= 2, "{:?}", &map[at..at + 4]);
    }

    let sample = pull(&receiver.audio);
    let info = gst_audio::AudioInfo::from_caps(sample.caps().unwrap()).unwrap();
    assert_eq!((info.rate(), info.channels()), (48_000, 2));
    let map = sample.buffer().unwrap().map_readable().unwrap();
    let values = map
        .as_chunks()
        .0
        .iter()
        .map(|bytes| f32::from_ne_bytes(*bytes));
    let peak = values.fold(0f32, |peak, value| peak.max(value.abs()));
    let dbfs = 20.0 * peak.log10();
    assert!((dbfs + 18.0).abs() < 0.1, "{dbfs} dBFS");

    tool.watch(std::time::Duration::ZERO).unwrap();
}

#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn the_bar_and_the_label_move() {
    lmix_tools_core::start_engine().unwrap();
    let settings = Settings {
        pattern: Pattern::Motion,
        ..settings("Motion")
    };
    let _tool = patterns::start(&settings).unwrap();
    let receiver = Receiver::start(&settings.name);

    let bar = |sample: &gst::Sample| {
        let map = sample.buffer().unwrap().map_readable().unwrap();
        let row = &map[100 * 1920 * 2..][..1920 * 2];
        let white = row
            .as_chunks::<2>()
            .0
            .iter()
            .position(|pixel| pixel[1] > 200);
        white.expect("a white bar") as i64
    };
    // The label starts at 65 % of the height.
    let label = |sample: &gst::Sample| {
        let map = sample.buffer().unwrap().map_readable().unwrap();
        map[1920 * 2 * 700..].to_vec()
    };

    let samples: Vec<_> = (0..10).map(|_| pull(&receiver.video)).collect();
    let bars: Vec<_> = samples.iter().map(bar).collect();
    let mut moved: Vec<_> = bars.windows(2).map(|pair| pair[1] - pair[0]).collect();
    // Once it may start over at the left edge.
    moved.retain(|step| *step > 0);
    assert!(moved.len() >= 8, "{bars:?}");
    // 10 pixels per frame; a multiple after a loss.
    assert!(moved.iter().all(|step| step % 10 == 0), "{bars:?}");

    assert_ne!(label(&samples[0]), label(&samples[9]));
}

#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn a_name_in_use_is_said() {
    lmix_tools_core::start_engine().unwrap();
    let settings = settings("Taken");
    let _first = patterns::start(&settings).unwrap();

    let Err(error) = patterns::start(&settings) else {
        panic!("two sources of one name");
    };

    assert!(error.to_string().contains("already"), "{error}");
}
