//! The window as a user sees it: Test Patterns sends a colour over OMT, and
//! the test looks at the screen and presses keys. The screen is Xvfb's, so
//! nobody sees it (`scripts/check.sh window`). A unit test, as those in
//! `tests/` do not link with cxx-qt.

use gstreamer as gst;
use gstreamer::prelude::*;
use gstreamer_app as gst_app;
use lmix_netsource::Protocol;
use lmix_tools_core::{patterns, Tool};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// The program under test, named by the script.
const PROGRAM: &str = "LMIX_TOOLS_PROGRAM";
const PATIENCE: Duration = Duration::from_secs(30);
/// Green; the window has no such colour of its own.
const COLOR: [u8; 3] = [0, 200, 0];
/// Rounding of the video's way there and back.
const NEAR: i32 = 12;
const SCREEN: (usize, usize) = (1280, 1024);
const WINDOW: (usize, usize) = (960, 540);
/// Within the bar's first button, from the window's bottom left.
const BUTTON: (usize, usize) = (40, 34);

struct Program {
    child: Child,
    settings: PathBuf,
}

impl Program {
    fn start(source: &str, view: &str) -> Self {
        let config = PathBuf::from(env!("OUT_DIR")).join("window");
        let settings = config.join("lmix-tools/monitor.yaml");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        let (width, height) = WINDOW;
        let text = format!(
            "source: {source}\nmuted: true\n\
             view: {{x: 0, y: 0, width: {width}, height: {height}, meters: false, frameless: true, {view}}}\n"
        );
        std::fs::write(&settings, text).unwrap();

        let child = Command::new(std::env::var(PROGRAM).expect(PROGRAM))
            .env("XDG_CONFIG_HOME", config)
            .env("QT_QPA_PLATFORM", "xcb")
            .spawn()
            .unwrap();
        Self { child, settings }
    }

    fn press(&self, key: &str) {
        self.act(&["windowfocus", "sleep", "0.3", "key", key]);
    }

    /// The button at the left end of the bar opens the sources.
    fn click_sources(&self, window_height: usize) {
        let y = (window_height - BUTTON.1).to_string();
        let to = ["mousemove", &BUTTON.0.to_string(), &y];
        self.act(&[&to[..], &["sleep", "0.3", "click", "1", "sleep", "0.5"]].concat());
    }

    fn act(&self, actions: &[&str]) {
        let done = Command::new("xdotool")
            .args(["search", "--sync", "--onlyvisible", "--name", " – Monitor"])
            .args(actions)
            .stdout(Stdio::null())
            .status();
        assert!(done.unwrap().success(), "{actions:?}");
    }

    /// Closes the window as its frame would.
    fn close(mut self) -> ExitStatus {
        self.act(&["windowquit"]);
        self.child.wait().unwrap()
    }

    fn kept(&self, line: &str) -> bool {
        let text = std::fs::read_to_string(&self.settings).unwrap();
        text.lines().any(|kept| kept.trim() == line)
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Shot(Vec<u8>);

impl Shot {
    fn take() -> Self {
        let pipeline = "ximagesrc num-buffers=1 use-damage=false ! videoconvert \
             ! video/x-raw,format=RGB ! appsink name=out sync=false";
        let pipeline = gst::parse::launch(pipeline).unwrap();
        let pipeline = pipeline.downcast::<gst::Bin>().unwrap();
        let out = pipeline.by_name("out").unwrap();
        let out = out.downcast::<gst_app::AppSink>().unwrap();
        pipeline.set_state(gst::State::Playing).unwrap();
        let sample = out.pull_sample().unwrap();
        pipeline.set_state(gst::State::Null).unwrap();

        let map = sample.buffer().unwrap().map_readable().unwrap();
        assert_eq!(map.len(), SCREEN.0 * SCREEN.1 * 3, "the size of the screen");
        Self(map.to_vec())
    }

    fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let start = (y * SCREEN.0 + x) * 3;
        self.0[start..start + 3].try_into().unwrap()
    }

    fn is(&self, x: usize, y: usize, color: [u8; 3]) -> bool {
        let pairs = self.at(x, y).into_iter().zip(color);
        pairs
            .into_iter()
            .all(|(a, b)| (i32::from(a) - i32::from(b)).abs() <= NEAR)
    }
}

fn wait_for(what: &str, condition: impl Fn() -> bool) {
    let end = Instant::now() + PATIENCE;
    while !condition() {
        assert!(Instant::now() < end, "waited in vain: {what}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn send(name: &str) -> Tool {
    let settings = patterns::Settings {
        name: name.to_owned(),
        width: 1280,
        height: 720,
        fps: (25, 1),
        protocols: vec![Protocol::Omt],
        pattern: patterns::Pattern::Color(COLOR),
        label: patterns::Label::Hidden,
        ..patterns::Settings::default()
    };
    patterns::start(&settings).unwrap()
}

/// A second receiver that says it is on air.
fn put_on_air(source: &str) -> gst::Element {
    let receiver = format!("omtsrc address=\"{source}\" tally-program=true ! fakesink async=false");
    let receiver = gst::parse::launch(&receiver).unwrap();
    receiver.set_state(gst::State::Playing).unwrap();
    receiver
}

#[test]
#[ignore = "needs libomt, a screen and xdotool, see scripts/check.sh"]
fn the_window_shows_the_source_and_its_helps() {
    lmix_tools_core::start_engine().unwrap();
    let name = format!("Window-{}", std::process::id());
    let machine = gst::glib::host_name().to_uppercase();
    let source = format!("{machine} ({name})");
    let sending = send(&name);
    let program = Program::start(&source, "mask: '1:1'");

    // Away from the mark in the middle, and outside the square.
    let inside = (WINDOW.0 / 2 + 50, WINDOW.1 / 2 + 50);
    let outside = (40, WINDOW.1 / 2);
    wait_for("the picture", || {
        let shot = Shot::take();
        shot.is(inside.0, inside.1, COLOR) && !shot.is(outside.0, outside.1, COLOR)
    });

    // Tally of the source: a red frame.
    let edge = (1, WINDOW.1 / 4);
    let red = || {
        let [r, g, b] = Shot::take().at(edge.0, edge.1);
        r > 150 && g < 120 && b < 120
    };
    assert!(!red());
    let on_air = put_on_air(&source);
    wait_for("the red frame", red);
    on_air.set_state(gst::State::Null).unwrap();
    wait_for("its end", || !red());

    // Keys, and what is kept of them; also after a click.
    program.click_sources(WINDOW.1);
    program.press("Escape");
    program.press("m");
    wait_for("the sound", || program.kept("muted: false"));
    program.press("i");
    wait_for("the values", || program.kept("values: true"));
    program.press("f");
    let corner = (SCREEN.0 / 2 + 200, SCREEN.1 - 200);
    wait_for("full screen", || Shot::take().is(corner.0, corner.1, COLOR));
    assert!(program.kept("fullscreen: one"));
    program.click_sources(SCREEN.1);
    program.press("Escape");
    std::thread::sleep(Duration::from_secs(1));
    assert!(
        program.kept("fullscreen: one"),
        "Esc closes the panel first"
    );
    program.press("Escape");
    wait_for("the window", || !Shot::take().is(corner.0, corner.1, COLOR));

    // The source goes and comes back.
    drop(sending);
    wait_for("the loss", || !Shot::take().is(inside.0, inside.1, COLOR));
    let _again = send(&name);
    wait_for("the return", || Shot::take().is(inside.0, inside.1, COLOR));

    let status = program.close();
    assert!(status.success(), "{status}");
}
