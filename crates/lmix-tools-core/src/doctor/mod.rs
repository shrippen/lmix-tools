//! Is this machine ready for NDI and OMT, and if not, what to do about it.
//! It only looks: nothing is changed and no other machine is called.
//!
//! ```text
//!  examine ─┬─ Protocol::check     runtime, plugins, libomt, Avahi
//!           ├─ interfaces.rs       getifaddrs, multicast, IPv6
//!           ├─ ports.rs            who holds the ports, by binding them
//!           └─ firewall.rs         firewalld, ufw
//! ```

mod firewall;
mod interfaces;
mod ports;

use lmix_netsource::Protocol;

/// One line of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    Ok(String),
    /// Worth knowing; nothing has to be done.
    Note(String),
    Problem {
        text: String,
        /// Unless `text` says it already, e.g. a command.
        remedy: Option<String>,
        stops: Stops,
    },
}

/// What a problem keeps from working.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stops {
    /// NDI alone; OMT goes on.
    Ndi,
    /// OMT, which needs no licence, or both.
    Omt,
}

/// GStreamer must be started (`start_engine`).
pub fn examine() -> Vec<Finding> {
    // First: the check of NDI starts its search, which may take a port.
    let ports = ports::examine();

    let mut findings: Vec<_> = Protocol::ALL.into_iter().map(protocol).collect();
    let interfaces = interfaces::list();
    findings.push(ports::responder());
    findings.extend(interfaces::examine(&interfaces));
    findings.extend(ports);

    let names: Vec<_> = interfaces
        .iter()
        .flatten()
        .map(|interface| interface.name.as_str())
        .collect();
    findings.extend(firewall::examine(&names));
    findings
}

fn protocol(protocol: Protocol) -> Finding {
    let Err(missing) = protocol.check() else {
        let parts = match protocol {
            Protocol::Ndi => "plugin and runtime",
            Protocol::Omt => "plugin, library and Avahi",
        };
        return Finding::Ok(format!("{protocol}: {parts} are there"));
    };

    Finding::Problem {
        text: format!("{protocol}: {missing}"),
        remedy: None,
        stops: match protocol {
            Protocol::Ndi => Stops::Ndi,
            Protocol::Omt => Stops::Omt,
        },
    }
}
