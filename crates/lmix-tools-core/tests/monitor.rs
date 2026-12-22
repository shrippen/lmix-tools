//! Test Patterns to Monitor (LASTENHEFT TNF.7), over OMT and the real
//! libomt (`scripts/check.sh omt`). Muted: a machine may have a speaker.

use gstreamer as gst;
use lmix_netsource::{Protocol, Source};
use lmix_tools_core::monitor::{Monitor, Pace, Scan, Settings, Signal, Speaker, Stream, Tally};
use lmix_tools_core::patterns;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(20);

fn send(name: &str) -> (Source, patterns::Settings) {
    lmix_tools_core::start_engine().unwrap();
    let settings = patterns::Settings {
        name: format!("{name}-{}", std::process::id()),
        protocols: vec![Protocol::Omt],
        ..patterns::Settings::default()
    };
    let machine = gst::glib::host_name().to_uppercase();
    let source = Source::named(Protocol::Omt, &format!("{machine} ({})", settings.name));
    (source, settings)
}

/// A screen that nobody sees.
fn screen() -> gst::Element {
    gst::ElementFactory::make("fakesink")
        .property("sync", true)
        .property("async", false)
        .build()
        .unwrap()
}

fn muted(source: Source) -> Settings {
    Settings {
        speaker: Speaker::Muted,
        ..Settings::of(source)
    }
}

fn wait_for(monitor: &Monitor, what: &str, condition: impl Fn(&Monitor) -> bool) {
    let end = Instant::now() + PATIENCE;
    while !condition(monitor) {
        assert!(Instant::now() < end, "waited in vain: {what}");
        monitor.watch(Duration::from_millis(50)).unwrap();
    }
}

#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn the_values_are_read_without_a_lost_picture() {
    let (source, sender) = send("Values");
    let sending = patterns::start(&sender).unwrap();
    let monitor = Monitor::start(&muted(source), vec![screen(), screen()]).unwrap();

    // While the two connect, pictures may be lost.
    wait_for(&monitor, "a second of pictures", |monitor| {
        monitor.values().pictures_per_second > 45.0
    });
    let before = monitor.values();
    monitor.watch(Duration::from_secs(3)).unwrap();
    let values = monitor.values();

    let picture = values.picture.unwrap();
    assert_eq!((picture.width, picture.height), (1920, 1080));
    assert_eq!((picture.fps, picture.scan), ((50, 1), Scan::Progressive));
    assert!((values.pictures_per_second - 50.0).abs() < 2.0);
    assert_eq!(values.lost - before.lost, 0);

    assert_eq!(values.sound.unwrap().channels, 2);
    for peak in &values.peaks_dbfs {
        assert!((peak + 18.0).abs() < 0.1, "{peak} dBFS");
    }
    assert!(monitor.megabits().is_none_or(|megabits| megabits > 1.0));
    assert_eq!(monitor.tally(), Tally::Off);

    drop(sending);
    wait_for(&monitor, "the loss", |monitor| {
        monitor.values().signal == Signal::Lost
    });
    let _again = patterns::start(&sender).unwrap();
    wait_for(&monitor, "the return", |monitor| {
        monitor.values().signal == Signal::Present
    });
}

#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn the_proxy_is_small_and_comes_at_once() {
    let (source, sender) = send("Proxy");
    let _sending = patterns::start(&sender).unwrap();
    let settings = Settings {
        stream: Stream::Proxy,
        pace: Pace::Immediate,
        ..muted(source)
    };
    let monitor = Monitor::start(&settings, vec![screen()]).unwrap();

    wait_for(&monitor, "pictures", |monitor| {
        monitor.values().pictures_per_second > 45.0
    });
    let width = monitor.values().picture.unwrap().width;
    assert!(width < 1920, "{width}");
}
