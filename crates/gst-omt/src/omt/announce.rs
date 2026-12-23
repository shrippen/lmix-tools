//! Is the source on the network? `omt_send_create` succeeds without it, and
//! a second source of one name takes the first off the network when it
//! stops. So a name is taken once per process, and libomt's log tells what
//! Avahi said.

use gstreamer::glib;
use std::collections::HashSet;
use std::fmt;
use std::sync::mpsc::{channel, Sender};
use std::sync::{LazyLock, Mutex};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// Bytes of a service name (DNS-SD, RFC 6763): `MACHINE (Name)`.
const MAX_FULL_NAME: usize = 63;
/// The line is written before `omt_send_create` returns, but read by
/// another thread.
const PATIENCE: Duration = Duration::from_secs(1);
const PAUSE: Duration = Duration::from_millis(50);
/// Avahi names a source for about a second after its end.
const REMNANT: Duration = Duration::from_secs(3);

/// libomt's log after it asked Avahi (`OMTDiscoveryAvahi`).
const ANNOUNCED: &str = "RegisterAddress.Success";
const TAKEN: &str = "Could not add entry to avahi group";
/// The connection to Avahi is broken, e.g. since that was started anew.
const REFUSED: [&str; 2] = [
    "Could not create avahi group",
    "Could not commit new avahi group",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    TooLong,
    Taken,
    /// Avahi does not listen to this process.
    Refused,
    /// libomt made no sender.
    NoSender,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong => write!(
                f,
                "the name is too long; with the machine's it may have {MAX_FULL_NAME} bytes"
            ),
            Self::Taken => f.write_str("this machine has a source of that name already"),
            Self::Refused => f.write_str(
                "Avahi did not announce it; if Avahi was restarted, start this program anew",
            ),
            Self::NoSender => f.write_str("no free port, or a kernel without IPv6"),
        }
    }
}

static NAMES: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);
/// Who waits for Avahi's answer: one sender at a time.
static WAITING: Mutex<Option<Sender<Result<(), Refusal>>>> = Mutex::new(None);

fn full(name: &str) -> String {
    format!("{} ({name})", glib::host_name())
}

/// Runs `start` once no other process has the name. libomt knows such from
/// its search; it would not announce ours then, and not say so either.
/// `sources` lists what it knows. The search may find the name while
/// `start` runs, so that is tried again: a source that just stopped stands
/// there a moment longer.
pub fn when_free<T>(
    name: &str,
    sources: impl Fn() -> Vec<String>,
    start: impl Fn() -> Result<T, Refusal>,
) -> Result<T, Refusal> {
    let full = full(name).to_lowercase();
    let known = || sources().iter().any(|known| known.to_lowercase() == full);
    let end = Instant::now() + REMNANT;

    loop {
        let started = if known() {
            Err(Refusal::Taken)
        } else {
            start()
        };
        if started.as_ref().err() != Some(&Refusal::Taken) || Instant::now() > end {
            return started;
        }
        sleep(PAUSE);
    }
}

/// A name in use by this process, until it is dropped.
pub struct Claim(String);

impl Claim {
    pub fn new(name: &str) -> Result<Self, Refusal> {
        let full = full(name);
        if full.len() > MAX_FULL_NAME {
            return Err(Refusal::TooLong);
        }
        // Avahi compares without case.
        let key = name.to_lowercase();
        if !NAMES.lock().unwrap().insert(key.clone()) {
            return Err(Refusal::Taken);
        }
        Ok(Self(key))
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        NAMES.lock().unwrap().remove(&self.0);
    }
}

/// What it means that libomt's log has no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Silence {
    /// A discovery server is told, not Avahi, and that is not logged.
    Normal,
    /// The search found the name elsewhere, perhaps while it was announced.
    Taken,
}

/// Runs `create`, which announces a source, and says what came of it.
pub fn announce<T>(silence: Silence, create: impl FnOnce() -> Option<T>) -> Result<T, Refusal> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap();

    let (answer, answered) = channel();
    *WAITING.lock().unwrap() = Some(answer);
    let created = create().ok_or(Refusal::NoSender);
    let answer = match (&created, silence) {
        (Ok(_), Silence::Taken) => answered
            .recv_timeout(PATIENCE)
            .unwrap_or(Err(Refusal::Taken)),
        _ => Ok(()),
    };
    WAITING.lock().unwrap().take();

    let created = created?;
    answer?;
    Ok(created)
}

/// Takes every line of libomt's log.
pub fn hear(line: &str) {
    let answer = if line.contains(ANNOUNCED) {
        Ok(())
    } else if line.contains(TAKEN) {
        Err(Refusal::Taken)
    } else if REFUSED.iter().any(|refused| line.contains(refused)) {
        Err(Refusal::Refused)
    } else {
        return;
    };

    if let Some(waiting) = WAITING.lock().unwrap().as_ref() {
        let _ = waiting.send(answer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_taken_once_until_it_is_free_again() {
        let first = Claim::new("Stage").unwrap();
        assert_eq!(Claim::new("stage").err(), Some(Refusal::Taken));

        drop(first);
        assert!(Claim::new("Stage").is_ok());
    }

    #[test]
    fn a_name_is_measured_in_bytes() {
        assert_eq!(Claim::new(&"ü".repeat(31)).err(), Some(Refusal::TooLong));
    }

    #[test]
    fn avahis_answer_reaches_the_sender() {
        let said = |line: &'static str| {
            announce(Silence::Taken, || {
                hear(line);
                Some(())
            })
        };
        assert_eq!(
            said("[OMTDiscoveryAvahi],RegisterAddress.Success: A (B)"),
            Ok(())
        );
        assert_eq!(
            said("[OMTDiscoveryAvahi],Could not add entry to avahi group"),
            Err(Refusal::Taken)
        );
        assert_eq!(
            said("[OMTDiscoveryAvahi],Could not create avahi group"),
            Err(Refusal::Refused)
        );
        assert_eq!(
            announce(Silence::Taken, || None::<()>),
            Err(Refusal::NoSender)
        );
    }

    #[test]
    fn nobody_waits_for_avahi_with_a_discovery_server() {
        // From its turn on: the other tests announce too.
        let start = announce(Silence::Normal, || Some(Instant::now())).unwrap();
        assert!(start.elapsed() < PATIENCE / 2);
    }

    #[test]
    fn silence_is_normal_with_a_discovery_server_only() {
        assert_eq!(announce(Silence::Normal, || Some(())), Ok(()));
        assert_eq!(announce(Silence::Taken, || Some(())), Err(Refusal::Taken));
    }
}
