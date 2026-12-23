//! `omtsink` to `omtsrc` over the machine's own network, through the real
//! libomt. Needs libomt, Avahi and IPv6, so `scripts/check.sh omt` runs it
//! and a plain `cargo test` leaves it out.

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use gstreamer_audio as gst_audio;
use gstreamer_video as gst_video;
use std::process::{Child, Command, Stdio};
use std::sync::Once;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// Finding, connecting and the first frame, on a busy CI machine.
const PATIENCE: Duration = Duration::from_secs(20);
/// Picture and sound may each move the common clock by 2 ms per frame.
const TUNING: gst::ClockTime = gst::ClockTime::from_mseconds(5);
const FRAME: gst::ClockTime = gst::ClockTime::from_mseconds(20);

fn init() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        gst::init().unwrap();
        gstomt::plugin_register_static().unwrap();
    });
}

/// A running pipeline that stops with the test.
struct Running(gst::Pipeline);

impl Running {
    fn prepare(description: &str) -> Self {
        init();
        let pipeline = gst::parse::launch(description).unwrap();
        Self(pipeline.downcast().unwrap())
    }

    fn start(description: &str) -> Self {
        let running = Self::prepare(description);
        running.play();
        running
    }

    fn play(&self) {
        self.0.set_state(gst::State::Playing).unwrap();
    }

    fn sink(&self, name: &str) -> gst_app::AppSink {
        self.0.by_name(name).unwrap().downcast().unwrap()
    }

    fn element(&self, name: &str) -> gst::Element {
        self.0.by_name(name).unwrap()
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.set_state(gst::State::Null);
    }
}

/// 720p50 and stereo sound of 440 Hz. The process id keeps two runs of the
/// tests apart, as names are per machine.
fn sender(name: &str, video: &str) -> Running {
    Running::start(&format!(
        "omtsink name=out omt-name={name}-{} \
         videotestsrc is-live=true {video},width=1280,height=720,framerate=50/1 \
           ! queue ! out.video \
         audiotestsrc is-live=true freq=440 volume=0.5 \
           ! audio/x-raw,format=F32LE,rate=48000,channels=2 ! queue ! out.audio",
        std::process::id()
    ))
}

/// Two sinks, linked to whatever pad of `omtsrc` appears.
fn receiver(sender: &Running, more: &str) -> Running {
    let address: String = sender.element("out").property("address");
    let running = Running::prepare(&format!(
        "omtsrc name=in {more} address=\"{address}\" \
         appsink name=video sync=false async=false \
         appsink name=audio sync=false async=false"
    ));

    let pipeline = running.0.downgrade();
    running.element("in").connect_pad_added(move |_, pad| {
        let pipeline = pipeline.upgrade().unwrap();
        let sink = pipeline.by_name(&pad.name()).unwrap();
        pad.link(&sink.static_pad("sink").unwrap()).unwrap();
    });
    running.play();
    running
}

fn pull(sink: &gst_app::AppSink) -> gst::Sample {
    let timeout = gst::ClockTime::from_nseconds(PATIENCE.as_nanos() as u64);
    sink.try_pull_sample(timeout).expect("a frame in time")
}

fn wait_for(what: &str, condition: impl Fn() -> bool) {
    let end = Instant::now() + PATIENCE;
    while !condition() {
        assert!(Instant::now() < end, "waited in vain: {what}");
        sleep(Duration::from_millis(50));
    }
}

#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn picture_and_sound_arrive_as_sent() {
    let sender = sender("Loop", "pattern=red ! video/x-raw,format=UYVY");
    let receiver = receiver(&sender, "");

    let sample = pull(&receiver.sink("video"));
    let info = gst_video::VideoInfo::from_caps(sample.caps().unwrap()).unwrap();
    assert_eq!((info.width(), info.height()), (1280, 720));
    assert_eq!(info.fps(), gst::Fraction::new(50, 1));
    assert_eq!(info.format(), gst_video::VideoFormat::Uyvy);

    // Red in BT.709 is U 102, Y 63, V 240; the codec may be off a little.
    let map = sample.buffer().unwrap().map_readable().unwrap();
    let middle = 360 * info.stride()[0] as usize + 1280;
    for (value, wanted) in map[middle..].iter().zip([102u8, 63, 240, 63]) {
        assert!(
            value.abs_diff(wanted) <= 3,
            "{:?}",
            &map[middle..middle + 4]
        );
    }

    let sound = pull(&receiver.sink("audio"));
    let info = gst_audio::AudioInfo::from_caps(sound.caps().unwrap()).unwrap();
    assert_eq!((info.rate(), info.channels()), (48_000, 2));
    assert_tone(&receiver.sink("audio"));
}

/// Half a second of 440 Hz crosses zero upwards 220 times and peaks at 0.5.
fn assert_tone(sink: &gst_app::AppSink) {
    const HALF_SECOND: usize = 24_000;

    let mut left = Vec::new();
    while left.len() < HALF_SECOND {
        let sample = pull(sink);
        let map = sample.buffer().unwrap().map_readable().unwrap();
        left.extend(
            map.as_chunks::<8>()
                .0
                .iter()
                .map(|both| f32::from_ne_bytes(both[..4].try_into().unwrap())),
        );
    }
    left.truncate(HALF_SECOND);

    let crossings = left
        .windows(2)
        .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
        .count();
    let peak = left.iter().fold(0f32, |peak, value| peak.max(value.abs()));
    assert!((218..=222).contains(&crossings), "{crossings} crossings");
    assert!((0.49..=0.51).contains(&peak), "peak {peak}");
}

#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn pictures_come_evenly() {
    let sender = sender("Even", "! video/x-raw,format=UYVY");
    let receiver = receiver(&sender, "");
    let sink = receiver.sink("video");

    // While the two connect, pictures may be lost.
    for _ in 0..50 {
        pull(&sink);
    }

    let video: Vec<_> = (0..100)
        .map(|_| pull(&sink).buffer().unwrap().pts().unwrap())
        .collect();
    for pair in video.windows(2) {
        let step = pair[1].nseconds().abs_diff(pair[0].nseconds());
        let off = step.abs_diff(FRAME.nseconds());
        assert!(off <= TUNING.nseconds(), "{} after {}", pair[1], pair[0]);
    }
}

/// A white picture and a tick leave together, once a second.
#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn picture_and_sound_stay_in_step() {
    const WHITE: u8 = 235;

    let sender = Running::prepare(&format!(
        "omtsink name=out omt-name=Step-{} \
         videotestsrc name=picture is-live=true pattern=black \
           ! video/x-raw,format=UYVY,width=320,height=180,framerate=50/1 ! queue ! out.video \
         audiotestsrc is-live=true wave=ticks samplesperbuffer=480 \
           ! audio/x-raw,format=F32LE,rate=48000,channels=1 ! queue ! out.audio",
        std::process::id()
    ));
    let pad = sender.element("picture").static_pad("src").unwrap();
    pad.add_probe(gst::PadProbeType::BUFFER, |_, info| {
        let buffer = info.buffer_mut().unwrap();
        if buffer.pts().unwrap().mseconds() % 1000 < FRAME.mseconds() {
            buffer.make_mut().map_writable().unwrap().fill(WHITE);
        }
        gst::PadProbeReturn::Ok
    });
    sender.play();
    let receiver = receiver(&sender, "");

    let flash = first(&receiver.sink("video"), |data| {
        (data[1] > WHITE / 2).then_some(gst::ClockTime::ZERO)
    });
    let tick = first(&receiver.sink("audio"), |data| {
        let loud = |bytes: &[u8; 4]| f32::from_ne_bytes(*bytes).abs() > 0.05;
        let sample = data.as_chunks().0.iter().position(loud)? as u64;
        gst::ClockTime::SECOND.mul_div_floor(sample, 48_000)
    });

    // They may stem from two different seconds.
    let apart = flash.absdiff(tick).nseconds() % 1_000_000_000;
    let apart = apart.min(1_000_000_000 - apart);
    assert!(apart < FRAME.nseconds(), "{apart} ns apart");
}

/// The moment of what `find` looks for in a buffer.
fn first(
    sink: &gst_app::AppSink,
    find: impl Fn(&[u8]) -> Option<gst::ClockTime>,
) -> gst::ClockTime {
    loop {
        let sample = pull(sink);
        let buffer = sample.buffer().unwrap();
        let data = buffer.map_readable().unwrap();
        if let Some(offset) = find(&data) {
            return buffer.pts().unwrap() + offset;
        }
    }
}

#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn alpha_survives() {
    let sender = sender(
        "Alpha",
        "pattern=solid-color foreground-color=0x800000ff ! video/x-raw,format=BGRA",
    );
    let receiver = receiver(&sender, "media=video");

    let sample = pull(&receiver.sink("video"));
    let info = gst_video::VideoInfo::from_caps(sample.caps().unwrap()).unwrap();
    assert_eq!(info.format(), gst_video::VideoFormat::Bgra);

    let map = sample.buffer().unwrap().map_readable().unwrap();
    let alpha = map[360 * info.stride()[0] as usize + 3];
    assert!(alpha.abs_diff(0x80) <= 3, "alpha {alpha}");
}

#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn tally_reaches_the_sender() {
    let sender = sender("Tally", "! video/x-raw,format=UYVY");
    let receiver = receiver(&sender, "");
    pull(&receiver.sink("video"));

    let lamp = |name: &str| {
        let stats: gst::Structure = sender.element("out").property("stats");
        stats.get::<bool>(name).unwrap()
    };
    assert!(!lamp("tally-program"));

    receiver.element("in").set_property("tally-program", true);
    wait_for("the program lamp", || lamp("tally-program"));
    assert!(!lamp("tally-preview"));

    receiver.element("in").set_property("tally-program", false);
    wait_for("the lamp to go out", || !lamp("tally-program"));
}

/// Without a picture libomt forgets the tally of a new connection.
#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn tally_of_sound_alone_reaches_the_sender() {
    let sender = sender("Sound", "! video/x-raw,format=UYVY");
    let receiver = receiver(&sender, "media=audio tally-program=true");
    pull(&receiver.sink("audio"));

    wait_for("the program lamp", || {
        let stats: gst::Structure = sender.element("out").property("stats");
        stats.get::<bool>("tally-program").unwrap()
    });
}

/// libomt sends on without a word when nobody can find the source.
#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn a_name_that_cannot_be_announced_is_an_error() {
    let _first = sender("Once", "! video/x-raw,format=UYVY");
    let refused = |name: &str| {
        let second = Running::prepare(&format!("omtsink omt-name={name} fakesrc ! fakesink"));
        assert!(second.0.set_state(gst::State::Ready).is_err(), "{name}");
        let bus = second.0.bus().unwrap();
        let message = bus.pop_filtered(&[gst::MessageType::Error]).unwrap();
        let gst::MessageView::Error(error) = message.view() else {
            unreachable!();
        };
        error.error().to_string()
    };

    let taken = refused(&format!("Once-{}", std::process::id()));
    assert!(taken.contains("already"), "{taken}");
    let long = refused(&"ü".repeat(40));
    assert!(long.contains("too long"), "{long}");
}

const OTHER_PROCESS: &str = "GST_OMT_TEST_OTHER_PROCESS";

/// No test of its own: the second process of the test below.
#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn other_process() {
    let Ok(name) = std::env::var(OTHER_PROCESS) else {
        return;
    };
    init();
    let _sender = Running::start(&format!("omtsink omt-name={name} fakesrc ! fakesink"));
    // Until the test lets go of the pipe.
    let _ = std::io::stdin().read_line(&mut String::new());
}

fn start_other(test: &str, name: &str) -> Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", test])
        .env(OTHER_PROCESS, name)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap()
}

/// No test of its own: a process whose search has just begun, and finds
/// the name while `omtsink` starts.
#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn late_process() {
    let Ok(name) = std::env::var(OTHER_PROCESS) else {
        return;
    };
    init();
    let provider = gst::DeviceProviderFactory::by_name("omtdeviceprovider").unwrap();
    let _ = provider.devices();
    sleep(Duration::from_millis(9));

    let sink = Running::prepare(&format!("omtsink omt-name={name} fakesrc ! fakesink"));
    assert!(sink.0.set_state(gst::State::Ready).is_ok());
}

/// Another process that sends `name`, found by the search.
fn found_other(name: &str) -> Child {
    let other = start_other("other_process", name);
    let provider = gst::DeviceProviderFactory::by_name("omtdeviceprovider").unwrap();
    wait_for("the other process's source", || {
        let devices = provider.devices();
        devices
            .iter()
            .any(|device| device.display_name().contains(name))
    });
    other
}

fn end(mut other: Child) {
    drop(other.stdin.take());
    other.wait().unwrap();
}

fn starts(name: &str) -> bool {
    start_other("late_process", name).wait().unwrap().success()
}

#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn a_name_found_meanwhile_is_an_error() {
    const PROCESSES: usize = 5;

    init();
    let name = format!("Meanwhile-{}", std::process::id());
    let other = found_other(&name);

    let accepted = (0..PROCESSES).filter(|_| starts(&name)).count();

    end(other);
    assert_eq!(accepted, 0, "of {PROCESSES}");
}

/// Avahi names a source for about a second after its end.
#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn a_program_started_anew_gets_its_name_back() {
    const RESTARTS: usize = 6;

    init();
    let refused = (0..RESTARTS).filter(|restart| {
        let name = format!("Anew-{}-{restart}", std::process::id());
        end(found_other(&name));
        !starts(&name)
    });
    assert_eq!(refused.count(), 0, "of {RESTARTS}");
}

/// libomt knows the other source from its search, and then says nothing.
#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn a_name_of_another_process_is_an_error() {
    init();
    let name = format!("Elsewhere-{}", std::process::id());
    let other = found_other(&name);

    let second = Running::prepare(&format!("omtsink omt-name={name} fakesrc ! fakesink"));
    let sink = second.0.upcast_ref::<gst::Bin>();
    let sink = sink
        .iterate_sinks()
        .find(|sink| sink.has_property("omt-name"));
    let refused = std::thread::scope(|scope| {
        let start = scope.spawn(|| second.0.set_state(gst::State::Ready).is_err());
        // It is trying for a while; its settings can be read meanwhile.
        sleep(Duration::from_millis(500));
        let asked = Instant::now();
        let _ = sink.unwrap().property_value("quality");
        assert!(asked.elapsed() < Duration::from_millis(500));
        start.join().unwrap()
    });

    end(other);
    assert!(refused);
}

/// A sink without a queue holds each frame until its time. libomt's few
/// places must not fill up meanwhile.
#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn a_waiting_sink_loses_nothing() {
    let sender = Running::start(&format!(
        "omtsink name=out omt-name=Slow-{} \
         audiotestsrc is-live=true samplesperbuffer=480 \
           ! audio/x-raw,format=F32LE,rate=48000,channels=2 ! out.audio",
        std::process::id()
    ));
    let address: String = sender.element("out").property("address");
    let receiver = Running::start(&format!(
        "omtsrc name=in media=audio address=\"{address}\" \
           ! fakesink sync=true async=false processing-deadline=20000000"
    ));

    let count = |name: &str| {
        let stats: gst::Structure = receiver.element("in").property("stats");
        stats.get::<u64>(name).unwrap()
    };
    wait_for("sound", || count("audio-frames") > 0);
    // As every player does when `omtsrc` tells its latency.
    receiver.0.recalculate_latency().unwrap();
    // Past the first windows of the clock, where it may jump.
    wait_for("eight seconds of sound", || count("audio-frames") > 800);
    assert_eq!(count("audio-dropped"), 0);
}

#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn a_source_that_comes_back_is_picked_up() {
    let first = sender("Again", "! video/x-raw,format=UYVY");
    let receiver = receiver(&first, "");
    let video = receiver.sink("video");
    pull(&video);

    drop(first);
    while video.try_pull_sample(gst::ClockTime::SECOND).is_some() {}

    let _second = sender("Again", "! video/x-raw,format=UYVY");
    let time = pull(&video).buffer().unwrap().pts().unwrap();
    let now = receiver.0.current_running_time().unwrap();
    assert!(
        now.absdiff(time) < gst::ClockTime::SECOND,
        "{time} at {now}"
    );
}

#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn the_receiver_starts_and_stops_again_and_again() {
    let sender = sender("Cycle", "! video/x-raw,format=UYVY");
    let receiver = receiver(&sender, "");

    for _ in 0..5 {
        pull(&receiver.sink("video"));
        pull(&receiver.sink("audio"));
        receiver.0.set_state(gst::State::Null).unwrap();
        receiver.play();
    }
}

#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn the_device_monitor_sees_a_source_come_and_go() {
    init();
    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some("Source/Network"), None).unwrap();
    monitor.start().unwrap();
    let name = format!("(Seen-{})", std::process::id());
    let listed = || {
        let devices = monitor.devices();
        devices
            .iter()
            .any(|device| device.display_name().ends_with(&name))
    };
    assert!(!listed());

    let sender = sender("Seen", "! video/x-raw,format=UYVY");
    wait_for("the source in the list", listed);

    drop(sender);
    wait_for("the source to leave the list", || !listed());
    monitor.stop();
}
