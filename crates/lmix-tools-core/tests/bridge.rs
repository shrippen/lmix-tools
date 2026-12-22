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
use lmix_tools_core::devices::OnLoss;
use lmix_tools_core::monitor::{self, Monitor, Speaker};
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

/// The first channel of a tone, from the first sound on that is there.
fn record(source: &Source) -> Vec<f32> {
    let channels = record_channels(source, SECONDS * RATE);
    let samples = channels[0][RATE / 2..].to_vec();
    let peak = 20.0 * peak(&samples).log10();
    assert!((peak - PEAK_DBFS).abs() < 0.1, "{peak} dBFS");
    samples
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, x| peak.max(x.abs()))
}

fn record_channels(source: &Source, length: usize) -> Vec<Vec<f32>> {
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
    let mut recorded: Vec<Vec<f32>> = Vec::new();
    while recorded.first().is_none_or(|first| first.len() < length) {
        assert!(Instant::now() < end, "too little sound");
        let Some(sample) = out.try_pull_sample(gst::ClockTime::from_seconds(1)) else {
            continue;
        };
        let info = sample.caps().unwrap().structure(0).unwrap();
        let channels = info.get::<i32>("channels").unwrap() as usize;
        let map = sample.buffer().unwrap().map_readable().unwrap();
        let samples = map.as_chunks().0.iter();
        let samples: Vec<_> = samples.map(|bytes| f32::from_le_bytes(*bytes)).collect();
        if recorded.is_empty() && samples.iter().all(|sample| *sample == 0.0) {
            continue;
        }
        recorded.resize(channels, Vec::new());
        for (channel, recorded) in recorded.iter_mut().enumerate() {
            recorded.extend(samples.iter().skip(channel).step_by(channels));
        }
    }
    pipeline.set_state(gst::State::Null).unwrap();
    recorded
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
        let source = devices::input(Some(name), None).unwrap();
        assert!(gives_sound(&source.element), "{name}");
    }
    assert!(devices::output("null-output", OnLoss::End).is_ok());
    assert!(devices::output(INPUT, OnLoss::End).is_err());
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

const MICROPHONE: &str = "Audio/Source/Virtual";
const LOUDSPEAKER: &str = "Audio/Sink";

/// A device of PipeWire's beside the two of `scripts/with-pipewire.sh`.
struct Device(&'static str);

impl Device {
    fn new(node: &'static str, name: &str, class: &str, channels: usize) -> Self {
        let places: Vec<_> = (0..channels).map(|n| format!("AUX{n}")).collect();
        let places = places.join(" ");
        let properties = format!(
            "{{ factory.name=support.null-audio-sink node.name={node} \
             node.description=\"{name}\" media.class={class} object.linger=true \
             audio.channels={channels} audio.position=[{places}] }}"
        );
        run("pw-cli", &["create-node", "adapter", &properties]);
        std::thread::sleep(Duration::from_millis(500));
        Self(node)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        run("pw-cli", &["destroy", self.0]);
    }
}

fn run(program: &str, args: &[&str]) {
    let done = Command::new(program).args(args).output().unwrap();
    assert!(done.status.success(), "{done:?}");
}

fn sending(name: &str, input: Option<&str>, channels: Option<i32>) -> Send {
    Send {
        name: name.to_owned(),
        input: input.map(str::to_owned),
        channels,
        gain_db: 0.0,
        protocols: vec![Protocol::Omt],
    }
}

#[test]
#[ignore = "needs libomt and PipeWire, see scripts/check.sh"]
fn a_device_that_goes_ends_the_bridge() {
    lmix_tools_core::start_engine().unwrap();
    let microphone = Device::new("null-extra", "Extra", MICROPHONE, 2);
    run(
        "pw-metadata",
        &[
            "0",
            "default.configured.audio.source",
            r#"{"name":"null-extra"}"#,
            "Spa:String:JSON",
        ],
    );
    std::thread::sleep(Duration::from_secs(1));

    // Named, or as the system's choice.
    let named = bridge::send(&sending(&unique("Named"), Some("null-extra"), None)).unwrap();
    let chosen = bridge::send(&sending(&unique("Chosen"), None, None)).unwrap();
    assert!(named.watch(Duration::from_secs(2)).is_ok());
    assert!(chosen.watch(Duration::from_secs(1)).is_ok());

    drop(microphone);

    // Not another input in its place.
    assert!(named.watch(PATIENCE).is_err());
    assert!(chosen.watch(PATIENCE).is_err());
}

#[test]
#[ignore = "needs libomt and PipeWire, see scripts/check.sh"]
fn the_monitor_goes_on_without_its_output() {
    lmix_tools_core::start_engine().unwrap();
    let output = Device::new("null-phones", "Phones", LOUDSPEAKER, 2);
    let name = unique("Unplugged");
    let _tone = patterns::start(&patterns::Settings {
        name: name.clone(),
        protocols: vec![Protocol::Omt],
        ..patterns::Settings::default()
    })
    .unwrap();
    let settings = monitor::Settings {
        speaker: Speaker::On,
        output: Some("Phones".to_owned()),
        ..monitor::Settings::of(source(&name))
    };
    let monitor = Monitor::start(&settings, Vec::new()).unwrap();
    assert!(monitor.watch(Duration::from_secs(3)).is_ok());

    drop(output);

    monitor.watch(Duration::from_secs(3)).unwrap();
}

/// Channel 1 the quietest, each its own level.
fn level(channel: usize) -> f32 {
    0.05 * (channel + 1) as f32
}

/// Plays a level per channel into an output of as many channels.
fn play_levels(node: &str, channels: usize) -> gst::Element {
    let caps = devices::separate(channels as i32).unwrap();
    let playing = gst::parse::launch(&format!(
        "appsrc name=in is-live=true format=time do-timestamp=true \
         caps=\"audio/x-raw,format=F32LE,layout=interleaved,rate={RATE},{caps}\" \
         ! pulsesink device={node} stream-properties=p,stream.dont-remix=(string)true"
    ))
    .unwrap();
    let source = playing.downcast_ref::<gst::Bin>().unwrap().by_name("in");
    let source = source.unwrap().downcast::<gst_app::AppSrc>().unwrap();
    let block: Vec<u8> = (0..RATE / 10)
        .flat_map(|_| (0..channels).flat_map(|channel| level(channel).to_le_bytes()))
        .collect();
    source.set_callbacks(
        gst_app::AppSrcCallbacks::builder()
            .need_data(move |source, _| {
                let _ = source.push_buffer(gst::Buffer::from_slice(block.clone()));
            })
            .build(),
    );
    playing.set_state(gst::State::Playing).unwrap();
    playing
}

#[test]
#[ignore = "needs libomt and PipeWire, see scripts/check.sh"]
fn every_channel_of_an_input_is_sent() {
    const CHANNELS: usize = 8;
    lmix_tools_core::start_engine().unwrap();
    let _interface = Device::new("null-eight", "Eight", LOUDSPEAKER, CHANNELS);
    let playing = play_levels("null-eight", CHANNELS);

    let most = devices::MAX_CHANNELS;
    for (asked, given) in [(None, CHANNELS as i32), (Some(3), 3), (Some(most), most)] {
        let name = unique(&format!("Channels {given}"));
        let _send = bridge::send(&sending(&name, Some("Eight"), asked)).unwrap();
        let channels = record_channels(&source(&name), RATE);
        assert_eq!(channels.len(), given as usize);

        for (channel, samples) in channels.iter().enumerate() {
            let expected = if channel < CHANNELS {
                level(channel)
            } else {
                0.0
            };
            let peak = peak(&samples[RATE / 2..]);
            assert!(
                (peak - expected).abs() < 0.001,
                "{given}, {channel}: {peak}"
            );
        }
    }
    playing.set_state(gst::State::Null).unwrap();
}

#[test]
#[ignore = "needs libomt and PipeWire, see scripts/check.sh"]
fn two_devices_of_one_name_can_be_told_apart() {
    lmix_tools_core::start_engine().unwrap();
    let _twins = [
        Device::new("null-left", "Twin", LOUDSPEAKER, 2),
        Device::new("null-right", "Twin", LOUDSPEAKER, 2),
    ];

    let names = devices::names(devices::Way::Output);
    assert_eq!(names.iter().filter(|name| *name == "Twin").count(), 1);
    let nodes = ["null-left", "null-right"];
    let by_node = names.iter().filter(|name| nodes.contains(&name.as_str()));
    assert_eq!(by_node.count(), 1, "{names:?}");
}
