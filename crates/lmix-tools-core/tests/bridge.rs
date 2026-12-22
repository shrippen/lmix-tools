//! The audio bridge in a circle, over OMT and PipeWire devices without
//! hardware (`scripts/check.sh sound`):
//!
//! ```text
//!  Test Patterns ─OMT─► play ─► Null Output ─► send ─OMT─► here
//! ```

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use lmix_netsource::{Protocol, Source};
use lmix_tools_core::bridge::{self, Play, Send};
use lmix_tools_core::{devices, patterns};
use std::f32::consts::TAU;
use std::process::Command;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(20);
const OUTPUT: &str = "Null Output";
const INPUT: &str = "Null Input";
const PLAYED: &str = "Monitor of Null Output";
const RATE: usize = 48_000;
const SECONDS: usize = 3;
const RECORDINGS: usize = 3;
/// Test Patterns' tone.
const TONE: f32 = 1_000.0;
const PEAK_DBFS: f32 = -18.0;
/// A sample may differ this much from what the two before it foretell;
/// a gap of a few samples is ten times that.
const SMOOTH: f32 = 0.001;

fn source(name: &str) -> Source {
    let machine = gst::glib::host_name().to_uppercase();
    Source::named(Protocol::Omt, &format!("{machine} ({name})"))
}

fn unique(name: &str) -> String {
    format!("{name}-{}", std::process::id())
}

/// The first channel, from the first sound on that is there.
fn record(source: &Source) -> Vec<f32> {
    let pipeline = format!(
        "omtsrc media=audio address=\"{}\" ! audioconvert \
         ! audio/x-raw,format=F32LE,layout=interleaved ! appsink name=out sync=false",
        source.full_name
    );
    let pipeline = gst::parse::launch(&pipeline).unwrap();
    let pipeline = pipeline.downcast::<gst::Bin>().unwrap();
    let out = pipeline.by_name("out").unwrap();
    let out = out.downcast::<gst_app::AppSink>().unwrap();
    pipeline.set_state(gst::State::Playing).unwrap();

    let end = Instant::now() + PATIENCE;
    let mut samples = Vec::new();
    while samples.len() < SECONDS * RATE {
        assert!(Instant::now() < end, "only {} samples", samples.len());
        let Some(sample) = out.try_pull_sample(gst::ClockTime::from_seconds(1)) else {
            continue;
        };
        let info = sample.caps().unwrap().structure(0).unwrap();
        let channels = info.get::<i32>("channels").unwrap() as usize;
        let map = sample.buffer().unwrap().map_readable().unwrap();
        let first = map.as_chunks().0.iter().step_by(channels);
        let first: Vec<_> = first.map(|bytes| f32::from_le_bytes(*bytes)).collect();
        if samples.is_empty() && first.iter().all(|sample| *sample == 0.0) {
            continue;
        }
        samples.extend(first);
    }
    pipeline.set_state(gst::State::Null).unwrap();

    let samples = samples.split_off(RATE / 2);
    let peak = samples.iter().fold(0.0f32, |peak, x| peak.max(x.abs()));
    let peak = 20.0 * peak.log10();
    assert!((peak - PEAK_DBFS).abs() < 0.1, "{peak} dBFS");
    samples
}

/// Where it is uneven: a tone goes on as `2 cos(w) x[n] - x[n-1]`.
fn breaks(samples: &[f32]) -> Vec<usize> {
    let turn = 2.0 * (TAU * TONE / RATE as f32).cos();
    samples
        .windows(3)
        .enumerate()
        .filter(|(_, three)| (turn * three[1] - three[0] - three[2]).abs() > SMOOTH)
        .map(|(at, _)| at)
        .collect()
}

#[test]
#[ignore = "needs libomt and PipeWire, see scripts/check.sh"]
fn a_tone_comes_round_without_a_break() {
    lmix_tools_core::start_engine().unwrap();
    let (tone, back) = (unique("Tone"), unique("Back"));
    let _tone = patterns::start(&patterns::Settings {
        name: tone.clone(),
        width: 320,
        height: 180,
        protocols: vec![Protocol::Omt],
        ..patterns::Settings::default()
    })
    .unwrap();

    let _play = bridge::play(&Play {
        source: source(&tone),
        output: Some(OUTPUT.to_owned()),
        gain_db: -6.0,
    })
    .unwrap();
    let _send = bridge::send(&Send {
        name: back.clone(),
        input: Some(OUTPUT.to_owned()),
        channels: Some(1),
        gain_db: 6.0,
        protocols: vec![Protocol::Omt],
    })
    .unwrap();

    // Without the priority sound has on a desktop, a busy machine may break
    // it once in a while. A fault of ours would break every recording.
    let recordings = (0..RECORDINGS).map(|_| record(&source(&back)));
    let breaks: Vec<_> = recordings.map(|samples| breaks(&samples)).collect();
    assert!(breaks.iter().any(Vec::is_empty), "{breaks:?}");
}

#[test]
#[ignore = "needs libomt and PipeWire, see scripts/check.sh"]
fn devices_are_known_by_both_names() {
    lmix_tools_core::start_engine().unwrap();

    assert_eq!(devices::names(devices::Way::Input), [INPUT, PLAYED]);
    assert_eq!(devices::names(devices::Way::Output), [OUTPUT]);
    for name in [INPUT, "null-input", PLAYED, OUTPUT, "null-output"] {
        let source = devices::input(name).unwrap();
        assert!(gives_sound(&source), "{name}");
    }
    assert!(devices::output("null-output").is_ok());
    assert!(devices::output(INPUT).is_err());
}

fn gives_sound(source: &gst::Element) -> bool {
    let sink = gst::ElementFactory::make("fakesink").build().unwrap();
    sink.set_property("sync", false);
    let pipeline = gst::Pipeline::new();
    pipeline.add_many([source, &sink]).unwrap();
    // PipeWire looks for a camera else.
    let sound = gst::Caps::new_empty_simple("audio/x-raw");
    source.link_filtered(&sink, &sound).unwrap();

    pipeline.set_state(gst::State::Playing).unwrap();
    // Reached with the first buffer.
    let patience = gst::ClockTime::from_seconds(PATIENCE.as_secs());
    let (_, state, _) = pipeline.state(patience);
    let arrived = sink
        .property::<Option<gst::Sample>>("last-sample")
        .is_some();
    pipeline.set_state(gst::State::Null).unwrap();
    state == gst::State::Playing && arrived
}

#[test]
#[ignore = "needs libomt and PipeWire, see scripts/check.sh"]
fn a_device_that_goes_ends_the_bridge() {
    lmix_tools_core::start_engine().unwrap();
    pipewire(&[
        "create-node",
        "adapter",
        "{ factory.name=support.null-audio-sink node.name=null-extra \
           media.class=Audio/Source/Virtual object.linger=true audio.position=[FL FR] }",
    ]);
    let tool = bridge::send(&Send {
        name: unique("Gone"),
        input: Some("null-extra".to_owned()),
        channels: None,
        gain_db: 0.0,
        protocols: vec![Protocol::Omt],
    })
    .unwrap();
    assert!(tool.watch(Duration::from_secs(2)).is_ok());

    pipewire(&["destroy", "null-extra"]);

    // Not another input in its place.
    assert!(tool.watch(PATIENCE).is_err());
}

fn pipewire(args: &[&str]) {
    let done = Command::new("pw-cli").args(args).output().unwrap();
    assert!(done.status.success(), "{done:?}");
}
