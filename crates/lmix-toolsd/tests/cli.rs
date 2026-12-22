//! The program as a user calls it.

use std::path::PathBuf;
use std::process::{Command, Output};

/// Runs it with an empty home and without any OMT or NDI library.
fn run(home: &str, args: &[&str]) -> Output {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(home);
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();

    Command::new(env!("CARGO_BIN_EXE_lmix-toolsd"))
        .args(args)
        .env("HOME", home)
        .env("OMT_LIBRARY_PATH", "/nonexistent")
        .env("NDI_RUNTIME_DIR_V6", "/nonexistent")
        .env_remove("OMT_STORAGE_PATH")
        .env_remove("NDI_CONFIG_DIR")
        .output()
        .unwrap()
}

#[test]
fn the_list_names_what_is_missing_and_goes_on() {
    let out = run("missing", &["sources", "--seconds", "0"]);

    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{errors}");
    assert!(errors.contains("OMT: The OMT library"), "{errors}");
}

#[test]
fn discovery_servers_are_kept() {
    let args = [
        "discovery",
        "--ndi",
        "10.0.0.1,10.0.0.2",
        "--omt",
        "10.0.0.3:6399",
    ];
    let out = run("servers", &args);

    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "NDI  10.0.0.1, 10.0.0.2\nOMT  10.0.0.3:6399\n"
    );
}

#[test]
fn one_wrong_server_changes_nothing() {
    let args = ["discovery", "--ndi", "10.0.0.1", "--omt", "a b"];
    let out = run("wrong-server", &args);

    assert!(!out.status.success());
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("wrong-server");
    assert!(!home.join(".ndi").exists());
}
