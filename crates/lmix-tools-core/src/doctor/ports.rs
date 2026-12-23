//! Who holds the ports of NDI and OMT here? Asked by binding them for a
//! moment; nothing is sent.

use super::{Finding, Stops};
use std::io::{ErrorKind, Result};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpListener, UdpSocket};
use std::ops::RangeInclusive;

pub const MDNS: u16 = 5353;
/// Where OMT senders listen.
pub const OMT_SENDERS: RangeInclusive<u16> = 6400..=6600;
pub const OMT_SERVER: u16 = 6399;
pub const NDI_SERVER: u16 = 5959;
/// The first port of NDI's messages and sources.
pub const NDI_FIRST: u16 = 5960;

const EVERYWHERE: [IpAddr; 2] = [
    IpAddr::V4(Ipv4Addr::UNSPECIFIED),
    IpAddr::V6(Ipv6Addr::UNSPECIFIED),
];

pub fn examine() -> Vec<Finding> {
    let mut findings = vec![senders(OMT_SENDERS)];

    let single = [
        (OMT_SERVER, "an OMT discovery server runs here"),
        (NDI_SERVER, "an NDI discovery server runs here"),
        (NDI_FIRST, "an NDI program runs here"),
    ];
    let notes: Vec<_> = single
        .into_iter()
        .filter(|(port, _)| taken(*port..=*port) > 0)
        .map(|(port, who)| Finding::Note(format!("Ports: {port}/tcp is taken; {who}")))
        .collect();
    if notes.is_empty() {
        findings.push(Finding::Ok(format!(
            "Ports: {OMT_SERVER}, {NDI_SERVER} and {NDI_FIRST}/tcp are free"
        )));
    }
    findings.extend(notes);
    findings
}

/// A sender needs one free port of the range.
fn senders(ports: RangeInclusive<u16>) -> Finding {
    let (first, last) = (*ports.start(), *ports.end());
    let all = usize::from(last - first) + 1;
    let taken = taken(ports);

    if taken == all {
        return Finding::Problem {
            text: format!("Ports: {first}-{last}/tcp are all taken, so OMT cannot send"),
            remedy: Some(format!(
                "Stop a program that holds one; \"ss -ltnp\" names them ({first}-{last})."
            )),
            stops: Stops::Sending,
        };
    }
    if taken > 0 {
        return Finding::Note(format!(
            "Ports: {taken} of {first}-{last}/tcp are taken; OMT has enough left"
        ));
    }
    Finding::Ok(format!("Ports: {first}-{last}/tcp are free for OMT"))
}

/// How many of these TCP ports somebody listens on.
fn taken(ports: RangeInclusive<u16>) -> usize {
    ports
        .filter(|port| {
            EVERYWHERE
                .iter()
                .any(|address| in_use(TcpListener::bind((*address, *port))))
        })
        .count()
}

/// Other errors, e.g. a kernel without IPv6, say nothing about the port.
fn in_use<T>(bound: Result<T>) -> bool {
    bound.is_err_and(|error| error.kind() == ErrorKind::AddrInUse)
}

/// Does anybody hold the port of mDNS? Whether Avahi answers is OMT's own
/// check.
pub fn responder() -> Finding {
    if in_use(UdpSocket::bind((Ipv4Addr::UNSPECIFIED, MDNS))) {
        return Finding::Ok(format!("mDNS: {MDNS}/udp is in use"));
    }
    Finding::Note(format!(
        "mDNS: nothing listens on {MDNS}/udp; OMT needs Avahi there"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A port that this test holds.
    fn hold(address: IpAddr) -> Option<(TcpListener, u16)> {
        let listener = TcpListener::bind((address, 0)).ok()?;
        let port = listener.local_addr().unwrap().port();
        Some((listener, port))
    }

    #[test]
    fn a_held_port_counts_as_taken() {
        let (_listener, port) = hold(Ipv4Addr::LOCALHOST.into()).unwrap();
        assert_eq!(taken(port..=port), 1);

        // Not every machine has IPv6.
        if let Some((_listener, port)) = hold(Ipv6Addr::UNSPECIFIED.into()) {
            assert_eq!(taken(port..=port), 1);
        }
    }

    #[test]
    fn a_held_mdns_port_is_only_in_use() {
        // Fails where a responder holds it already, which is as good.
        let _socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, MDNS));

        let found = responder();

        assert_eq!(found, Finding::Ok("mDNS: 5353/udp is in use".to_owned()));
    }

    #[test]
    fn a_range_without_a_free_port_is_a_problem() {
        let (_listener, port) = hold(Ipv4Addr::LOCALHOST.into()).unwrap();

        let full = senders(port..=port);
        let sending = matches!(
            full,
            Finding::Problem {
                stops: Stops::Sending,
                ..
            }
        );
        assert!(sending, "{full:?}");
        // Its neighbour may be anybody's, so only "not all taken" is sure.
        let wider = port - 3..=port;
        assert!(matches!(senders(wider), Finding::Note(_)));
    }
}
