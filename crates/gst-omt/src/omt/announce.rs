//! Is the source on the network? `omt_send_create` succeeds without it, and
//! a second source of one name takes the first off the network when it
//! stops. So a name is taken once per process, and libomt's log tells what
//! Avahi said.

use gstreamer::glib;
use std::collections::HashSet;
use std::fmt;
use std::sync::mpsc::{channel, Sender};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

/// Bytes of a service name (DNS-SD, RFC 6763): `MACHINE (Name)`.
const MAX_FULL_NAME: usize = 63;
/// The line is written before `omt_send_create` returns, but read by
/// another thread. With a discovery server none comes.
const PATIENCE: Duration = Duration::from_millis(250);

/// libomt's log after it asked Avahi (`OMTDiscoveryAvahi`).
const ANNOUNCED: &str = "RegisterAddress.Success";
const REFUSED: [&str; 3] = [
    "Could not create avahi group",
    "Could not add entry to avahi group",
    "Could not commit new avahi group",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    TooLong,
    Taken,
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
            Self::NoSender => f.write_str("no free port, or a kernel without IPv6"),
        }
    }
}

static NAMES: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);
/// Who waits for Avahi's answer: one sender at a time.
static WAITING: Mutex<Option<Sender<Result<(), Refusal>>>> = Mutex::new(None);

/// A name in use by this process, until it is dropped.
pub struct Claim(String);

impl Claim {
    pub fn new(name: &str) -> Result<Self, Refusal> {
        let full = format!("{} ({name})", glib::host_name());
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

/// Runs `create`, which announces a source, and says what came of it.
pub fn announce<T>(create: impl FnOnce() -> Option<T>) -> Result<T, Refusal> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap();

    let (answer, answered) = channel();
    *WAITING.lock().unwrap() = Some(answer);
    let created = create().ok_or(Refusal::NoSender);
    let answer = match created {
        Ok(_) => answered.recv_timeout(PATIENCE).unwrap_or(Ok(())),
        Err(_) => Ok(()),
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
    } else if REFUSED.iter().any(|refused| line.contains(refused)) {
        Err(Refusal::Taken)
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
            announce(|| {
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
        assert_eq!(announce(|| None::<()>), Err(Refusal::NoSender));
    }
}
