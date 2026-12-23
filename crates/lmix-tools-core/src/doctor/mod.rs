//! Is this machine ready for NDI and OMT, and if not, what to do about it.
//! It only looks: nothing is changed and no other machine is called.
//!
//! ```text
//!  examine ─┬─ Protocol::check     runtime, plugins, libomt, Avahi
//!           ├─ interfaces.rs       getifaddrs, multicast, IPv6
//!           ├─ ports.rs            who holds the ports, by binding them
//!           └─ firewall/           firewalld, ufw
//! ```

mod firewall;
mod interfaces;
mod ports;

use lmix_netsource::{servers, Protocol};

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

/// What a problem keeps from working. Example: a firewall that keeps
/// other machines from the sender ports stops `Sending`; receiving works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stops {
    /// NDI alone; OMT goes on.
    Ndi,
    /// Other machines cannot receive this one's OMT sources.
    Sending,
    /// OMT, which needs no licence: it cannot be used at all.
    Omt,
}

/// GStreamer must be started (`start_engine`).
pub fn examine() -> Vec<Finding> {
    // First: the check of NDI starts its search, which may take a port.
    let ports = ports::examine();

    let mut findings: Vec<_> = Protocol::ALL.into_iter().map(protocol).collect();
    let interfaces = interfaces::list();
    findings.push(ports::responder());
    findings.extend(interfaces::examine(&interfaces, discovery()));
    findings.extend(ports);

    let names: Vec<_> = interfaces
        .iter()
        .flatten()
        .map(|interface| interface.name.as_str())
        .collect();
    findings.extend(firewall::examine(&names, discovery()));
    findings
}

/// A settings file that cannot be read names no server.
fn discovery() -> interfaces::Discovery {
    match servers::get(Protocol::Omt) {
        Ok(servers) if !servers.is_empty() => interfaces::Discovery::Server,
        _ => interfaces::Discovery::Mdns,
    }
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
