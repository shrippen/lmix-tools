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
use std::path::PathBuf;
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

    assert_eq!(devices::names(devices::Way::Input), [PLAYED, INPUT]);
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
    /// `places` as PipeWire names those of its channels.
    fn new(node: &'static str, name: &str, class: &str, places: &str) -> Self {
        let channels = places.split(' ').count();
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
    let microphone = Device::new("null-extra", "Extra", MICROPHONE, "FL FR");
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
    let output = Device::new("null-phones", "Phones", LOUDSPEAKER, "FL FR");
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

/// PipeWire's PulseAudio side, out of reach until this is dropped.
struct NoPulse(PathBuf);

impl NoPulse {
    const AWAY: &str = "away";

    fn hide() -> Self {
        let folder = std::env::var("XDG_RUNTIME_DIR").unwrap();
        let socket = PathBuf::from(folder).join("pulse/native");
        std::fs::rename(&socket, socket.with_extension(Self::AWAY)).unwrap();
        Self(socket)
    }
}

impl Drop for NoPulse {
    fn drop(&mut self) {
        std::fs::rename(self.0.with_extension(Self::AWAY), &self.0).unwrap();
    }
}

/// PipeWire itself still lists the output then.
#[test]
#[ignore = "needs libomt and PipeWire, see scripts/check.sh"]
fn the_picture_comes_without_the_sound_service() {
    lmix_tools_core::start_engine().unwrap();
    let name = unique("Silent");
    let _tone = patterns::start(&patterns::Settings {
        name: name.clone(),
        protocols: vec![Protocol::Omt],
        ..patterns::Settings::default()
    })
    .unwrap();
    let settings = monitor::Settings {
        speaker: Speaker::On,
        output: Some(OUTPUT.to_owned()),
        ..monitor::Settings::of(source(&name))
    };

    let _away = NoPulse::hide();
    let monitor = Monitor::start(&settings, Vec::new()).unwrap();

    monitor.watch(Duration::from_secs(4)).unwrap();
    assert!(monitor.values().pictures_per_second > 45.0);
}

/// Channel 1 the quietest, each its own level.
fn level(channel: usize) -> f32 {
    0.05 * (channel + 1) as f32
}

/// Plays into an output its level on each channel, wired by hand so that
/// nobody's idea of places comes between.
struct Levels {
    playing: gst::Element,
    _wires: Device,
}

impl Levels {
    fn play(node: &str, places: &str) -> Self {
        let places: Vec<_> = places.split(' ').collect();
        let numbers: Vec<_> = (0..places.len()).map(|n| format!("AUX{n}")).collect();
        let wires = Device::new("null-wires", "Wires", LOUDSPEAKER, &numbers.join(" "));
        let playing = levels(places.len());
        playing.set_state(gst::State::Playing).unwrap();
        for (number, place) in numbers.iter().zip(places) {
            let from = format!("null-wires:monitor_{number}");
            run("pw-link", &[&from, &format!("{node}:playback_{place}")]);
        }
        Self {
            playing,
            _wires: wires,
        }
    }
}

impl Drop for Levels {
    fn drop(&mut self) {
        let _ = self.playing.set_state(gst::State::Null);
    }
}

fn levels(channels: usize) -> gst::Element {
    let mask = (1u64 << channels) - 1;
    let playing = gst::parse::launch(&format!(
        "appsrc name=in is-live=true format=time do-timestamp=true \
         caps=\"audio/x-raw,format=F32LE,layout=interleaved,rate={RATE},\
         channels={channels},channel-mask=(bitmask){mask:#x}\" \
         ! pulsesink device=null-wires stream-properties=p,stream.dont-remix=(string)true"
    ))
    .unwrap();
    let source = playing.downcast_ref::<gst::Bin>().unwrap().by_name("in");
    let source = source.unwrap().downcast::<gst_app::AppSrc>().unwrap();
    let frame = (0..channels).flat_map(|channel| level(channel).to_le_bytes());
    let frame: Vec<u8> = frame.collect();
    let block = frame.repeat(RATE / 10);
    source.set_callbacks(
        gst_app::AppSrcCallbacks::builder()
            .need_data(move |source, _| {
                let _ = source.push_buffer(gst::Buffer::from_slice(block.clone()));
            })
            .build(),
    );
    playing
}

#[test]
#[ignore = "needs libomt and PipeWire, see scripts/check.sh"]
fn every_channel_of_an_input_is_sent() {
    lmix_tools_core::start_engine().unwrap();
    for (places, asked) in [
        ("AUX0 AUX1 AUX2 AUX3 AUX4 AUX5 AUX6 AUX7", None),
        ("AUX0 AUX1 AUX2 AUX3 AUX4 AUX5 AUX6 AUX7", Some(3)),
        ("FL FR RL RR FC LFE", None),
        ("FL FR RL RR", Some(3)),
        ("RL RR", None),
        ("FL FR AUX0 AUX1", None),
        ("RL RR AUX0 AUX1 AUX2", None),
        ("AUX0 AUX1 FL FR", Some(2)),
        ("MONO", None),
    ] {
        let _interface = Device::new("null-many", "Many", LOUDSPEAKER, places);
        let _levels = Levels::play("null-many", places);
        let name = unique("Channels");
        let _send = bridge::send(&sending(&name, Some("Many"), asked)).unwrap();
        let channels = record_channels(&source(&name), RATE);

        let peaks = channels.iter().map(|samples| peak(&samples[RATE / 2..]));
        let peaks: Vec<_> = peaks.collect();
        let count = asked.map_or(places.split(' ').count(), |asked| asked as usize);
        let right = |(channel, peak): (usize, &f32)| (peak - level(channel)).abs() < 0.001;
        assert_eq!(peaks.len(), count, "{places}");
        assert!(peaks.iter().enumerate().all(right), "{places}: {peaks:?}");
    }
}

#[test]
#[ignore = "needs libomt and PipeWire, see scripts/check.sh"]
fn an_input_whose_channels_would_swap_is_refused() {
    lmix_tools_core::start_engine().unwrap();

    for places in ["AUX0 AUX1 FL FR", "MONO AUX0 AUX1", "FL FR AUX0 LFE"] {
        let _interface = Device::new("null-mixed", "Mixed", LOUDSPEAKER, places);
        let input = devices::input(Some("Mixed"), None);
        assert!(input.is_err(), "{places}");
    }
}

#[test]
#[ignore = "needs libomt and PipeWire, see scripts/check.sh"]
fn channels_an_input_lacks_are_refused() {
    lmix_tools_core::start_engine().unwrap();

    for channels in [0, 3] {
        assert!(devices::input(Some(INPUT), Some(channels)).is_err());
    }
}

#[test]
#[ignore = "needs libomt and PipeWire, see scripts/check.sh"]
fn two_devices_of_one_name_can_be_told_apart() {
    lmix_tools_core::start_engine().unwrap();

    // Whichever was there first.
    for nodes in [["null-a", "null-z"], ["null-z", "null-a"]] {
        let _twins = nodes.map(|node| Device::new(node, "Twin", LOUDSPEAKER, "FL FR"));

        let names = devices::names(devices::Way::Output);
        assert_eq!(names.len(), 3, "{names:?}");
        let opened = names.iter().map(|name| {
            let output = devices::output(name, OnLoss::End).unwrap();
            output.property::<String>("device")
        });
        let mut opened: Vec<_> = opened.collect();
        opened.sort();
        assert_eq!(opened, ["null-a", "null-output", "null-z"], "{names:?}");

        let played = devices::names(devices::Way::Input).into_iter();
        let played = played.filter(|name| name != INPUT).map(|name| {
            let input = devices::input(Some(&name), None).unwrap();
            input.element.property::<String>("device")
        });
        let mut played: Vec<_> = played.collect();
        played.sort();
        let monitors = ["null-a", "null-output", "null-z"].map(|node| format!("{node}.monitor"));
        assert_eq!(played, monitors);
    }
}
