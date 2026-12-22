//! The program as a user calls it.

use std::process::Command;

#[test]
fn it_runs_and_names_its_engine() {
    let out = Command::new(env!("CARGO_BIN_EXE_lmix-toolsd"))
        .output()
        .unwrap();

    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("GStreamer 1."));
}
