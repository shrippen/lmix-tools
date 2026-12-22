//! The window opens, on a screen that does not exist (offscreen).

// The test links the window's generated C++, which needs both crates.
use cxx_qt as _;
use cxx_qt_lib as _;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Long enough for Qt to load the window's QML; a broken file ends the
/// program well before.
const SETTLE: Duration = Duration::from_secs(3);

#[test]
fn the_window_opens_without_a_complaint() {
    let mut window = Command::new(env!("CARGO_BIN_EXE_lmix-tools"))
        .env("QT_QPA_PLATFORM", "offscreen")
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    std::thread::sleep(SETTLE);
    let ended = window.try_wait().unwrap();
    window.kill().unwrap();
    window.wait().unwrap();

    let mut complaints = String::new();
    window
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut complaints)
        .unwrap();

    assert_eq!(ended, None, "the program ended by itself: {complaints}");
    assert!(!complaints.contains(".qml"), "{complaints}");
}
