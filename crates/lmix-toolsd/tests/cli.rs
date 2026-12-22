//! The program as a user calls it.

use std::fs::Permissions;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

/// Runs it with an empty home and without any OMT or NDI library.
fn run(home: &str, args: &[&str]) -> Output {
    command(home, args).output().unwrap()
}

fn command(home: &str, args: &[&str]) -> Command {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(home);
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();

    let mut command = Command::new(env!("CARGO_BIN_EXE_lmix-toolsd"));
    command
        .args(args)
        .env("HOME", home)
        .env("OMT_LIBRARY_PATH", "/nonexistent")
        .env("NDI_RUNTIME_DIR_V6", "/nonexistent")
        .env_remove("OMT_STORAGE_PATH")
        .env_remove("NDI_CONFIG_DIR");
    command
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

#[test]
fn a_pattern_without_any_protocol_says_why() {
    let out = run("pattern", &["pattern", "--size", "320x180"]);

    let errors = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success());
    assert!(errors.contains("OMT: The OMT library"), "{errors}");
}

#[test]
fn the_doctor_names_what_is_missing() {
    let out = run("doctor", &["doctor"]);

    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("problem  OMT: The OMT library"), "{text}");
    assert!(text.contains("problem  NDI: "), "{text}");
}

/// A `firewall-cmd` of this script's text, alone in its folder.
fn fake_firewalld(folder: &str, text: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(folder);
    std::fs::create_dir_all(&folder).unwrap();
    let script = folder.join("firewall-cmd");
    std::fs::write(&script, text).unwrap();
    std::fs::set_permissions(&script, Permissions::from_mode(0o755)).unwrap();
    folder
}

#[test]
fn a_silent_firewalld_counts_as_running() {
    let folder = fake_firewalld("silent", "#!/bin/sh\nexec /bin/sleep 5\n");

    let out = command("doctor-silent", &["doctor"])
        .env("PATH", &folder)
        .output()
        .unwrap();

    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("firewalld runs, but"), "{text}");
}

/// A zone of its own that accepts everything, without any port listed.
#[test]
fn a_zone_that_accepts_all_is_open() {
    let script = "#!/bin/sh\ncase \"$*\" in\n\
                  --state) echo running ;;\n\
                  --get-default-zone) echo lab ;;\n\
                  *--list-all) echo '  target: ACCEPT' ;;\n\
                  esac\n";
    let folder = fake_firewalld("accepting", script);

    let out = command("doctor-accepting", &["doctor"])
        .env("PATH", &folder)
        .output()
        .unwrap();

    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("(zone lab) lets mDNS"), "{text}");
    assert!(!text.contains("(zone lab) blocks"), "{text}");
}

/// Sources are then found through the server, not by mDNS.
#[test]
fn with_a_discovery_server_blocked_mdns_is_a_note() {
    let script = "#!/bin/sh\ncase \"$*\" in\n\
                  --state) echo running ;;\n\
                  --get-default-zone) echo public ;;\n\
                  esac\n";
    let folder = fake_firewalld("server-firewalld", script);
    let mut doctor = command("doctor-server", &["doctor"]);
    let settings = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("doctor-server/.OMT");
    std::fs::create_dir_all(&settings).unwrap();
    std::fs::write(
        settings.join("settings.xml"),
        "<Settings><DiscoveryServer>omt://10.0.0.3:6399</DiscoveryServer></Settings>",
    )
    .unwrap();

    let out = doctor.env("PATH", &folder).output().unwrap();

    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("note     Firewall: firewalld (zone public) blocks 5353/udp"),
        "{text}"
    );
}

/// A firewalld that lets ssh in and nothing else.
#[test]
fn the_doctor_names_a_blocked_port() {
    let script = "#!/bin/sh\ncase \"$*\" in\n\
                --state) echo running ;;\n\
                --get-default-zone) echo public ;;\n\
                *--list-services) echo ssh ;;\n\
                esac\n";
    let folder = fake_firewalld("firewalld", script);

    let out = command("doctor-firewall", &["doctor"])
        .env("PATH", &folder)
        .output()
        .unwrap();

    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("blocks 5353/udp"), "{text}");
    assert!(text.contains("blocks 6400-6600/tcp"), "{text}");
    assert!(text.contains("--add-port=6400-6600/tcp"), "{text}");
}

/// As systemd does it: options from a file, stopped with SIGTERM.
#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn a_service_sends_until_it_is_stopped() {
    let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("pattern.yaml");
    let name = format!("Service-{}", std::process::id());
    std::fs::write(
        &file,
        format!("name: {name}\nprotocol: omt\nsize: 320x180\n"),
    )
    .unwrap();
    let mut service = Command::new(env!("CARGO_BIN_EXE_lmix-toolsd"))
        .args(["pattern", "--settings"])
        .arg(&file)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();

    let mut line = String::new();
    let mut out = BufReader::new(service.stdout.take().unwrap());
    out.read_line(&mut line).unwrap();
    assert_eq!(line, format!("Sending \"{name}\"\n"));

    let pid = service.id().to_string();
    assert!(Command::new("kill").arg(pid).status().unwrap().success());
    assert!(service.wait().unwrap().success());
}
