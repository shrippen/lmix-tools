//! The network this machine is on.

use super::{Finding, Stops};
use std::ffi::CStr;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, UdpSocket};
use std::path::Path;
use std::ptr::null_mut;

const INTERFACES: &str = "/sys/class/net";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Multicast {
    Able,
    Unable,
}

/// An interface that is up, neither the loopback nor held by a bridge, and
/// has an address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interface {
    pub name: String,
    addresses: Vec<IpAddr>,
    multicast: Multicast,
}

/// One address of one interface, as `getifaddrs` gives it.
struct Entry {
    name: String,
    flags: u32,
    address: IpAddr,
}

pub fn list() -> io::Result<Vec<Interface>> {
    Ok(group(entries()?, is_bridge_port))
}

fn entries() -> io::Result<Vec<Entry>> {
    let mut first = null_mut();
    // SAFETY: `first` outlives the call and is freed below.
    if unsafe { libc::getifaddrs(&mut first) } != 0 {
        return Err(io::Error::last_os_error());
    }

    let mut entries = Vec::new();
    let mut next = first;
    // SAFETY: a list that ends with null and lives until freeifaddrs.
    while let Some(entry) = unsafe { next.as_ref() } {
        next = entry.ifa_next;
        let Some(address) = (unsafe { address(entry.ifa_addr) }) else {
            continue;
        };
        let name = unsafe { CStr::from_ptr(entry.ifa_name) };
        entries.push(Entry {
            name: name.to_string_lossy().into_owned(),
            flags: entry.ifa_flags,
            address,
        });
    }

    // SAFETY: the list of getifaddrs, not used after this.
    unsafe { libc::freeifaddrs(first) };
    Ok(entries)
}

/// The IPv4 or IPv6 address; none for other families.
///
/// # Safety
/// `address` is null or points at a socket address of its family's size.
unsafe fn address(address: *const libc::sockaddr) -> Option<IpAddr> {
    match i32::from(unsafe { address.as_ref() }?.sa_family) {
        libc::AF_INET => {
            let address = unsafe { &*address.cast::<libc::sockaddr_in>() };
            // In network order in memory.
            let bytes = address.sin_addr.s_addr.to_ne_bytes();
            Some(Ipv4Addr::from(bytes).into())
        }
        libc::AF_INET6 => {
            let address = unsafe { &*address.cast::<libc::sockaddr_in6>() };
            Some(Ipv6Addr::from(address.sin6_addr.s6_addr).into())
        }
        _ => None,
    }
}

/// What a bridge holds, e.g. a container's `veth`, is no network of its own.
fn is_bridge_port(name: &str) -> bool {
    Path::new(INTERFACES).join(name).join("brport").exists()
}

/// How OMT finds sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Discovery {
    Mdns,
    Server,
}

fn group(entries: Vec<Entry>, is_port: impl Fn(&str) -> bool) -> Vec<Interface> {
    let mut interfaces: Vec<Interface> = Vec::new();
    for entry in entries {
        let has = |flag: i32| entry.flags & flag as u32 != 0;
        if !has(libc::IFF_UP) || !has(libc::IFF_RUNNING) || has(libc::IFF_LOOPBACK) {
            continue;
        }
        if is_port(&entry.name) {
            continue;
        }

        if let Some(known) = interfaces.iter_mut().find(|known| known.name == entry.name) {
            known.addresses.push(entry.address);
            continue;
        }
        let multicast = if has(libc::IFF_MULTICAST) {
            Multicast::Able
        } else {
            Multicast::Unable
        };
        interfaces.push(Interface {
            name: entry.name,
            addresses: vec![entry.address],
            multicast,
        });
    }
    interfaces
}

pub fn examine(interfaces: &io::Result<Vec<Interface>>, discovery: Discovery) -> Vec<Finding> {
    let mut findings = match interfaces {
        Ok(interfaces) => judge(interfaces, discovery),
        Err(error) => vec![Finding::Note(format!(
            "Network: the interfaces could not be read: {error}"
        ))],
    };
    findings.push(ipv6());
    findings
}

fn judge(interfaces: &[Interface], discovery: Discovery) -> Vec<Finding> {
    if interfaces.is_empty() {
        return vec![Finding::Problem {
            text: "Network: no interface is up besides the loopback".to_owned(),
            remedy: Some("Connect a cable or a wireless network.".to_owned()),
            stops: Stops::Omt,
        }];
    }

    let list: Vec<_> = interfaces.iter().map(describe).collect();
    let list = format!("Network: {}", list.join(", "));
    let found = if interfaces.len() == 1 {
        Finding::Ok(list)
    } else {
        Finding::Note(format!("{list}; sources may be searched on the wrong one"))
    };

    vec![found, multicast(interfaces, discovery)]
}

/// mDNS needs it; with a discovery server OMT goes on without.
fn multicast(interfaces: &[Interface], discovery: Discovery) -> Finding {
    let able = interfaces
        .iter()
        .any(|interface| interface.multicast == Multicast::Able);
    if able {
        return Finding::Ok("mDNS: an interface can do multicast".to_owned());
    }

    if discovery == Discovery::Server {
        return Finding::Note(
            "mDNS: no interface can do multicast; OMT asks its discovery server".to_owned(),
        );
    }
    Finding::Problem {
        text: "mDNS: no interface can do multicast, so no source is found".to_owned(),
        remedy: Some(format!(
            "sudo ip link set {} multicast on, or name a server with \
             \"lmix-toolsd discovery\".",
            interfaces[0].name
        )),
        stops: Stops::Omt,
    }
}

/// Example: `eth0 (10.0.0.2, fe80::1)`.
fn describe(interface: &Interface) -> String {
    let addresses: Vec<_> = interface.addresses.iter().map(IpAddr::to_string).collect();
    format!("{} ({})", interface.name, addresses.join(", "))
}

/// libomt opens IPv6 sockets only.
fn ipv6() -> Finding {
    match UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0)) {
        Ok(_) => Finding::Ok("IPv6: the kernel has it".to_owned()),
        Err(error) => Finding::Problem {
            text: format!("IPv6: no socket, so OMT does not work: {error}"),
            remedy: Some(
                "Use a kernel with IPv6 and remove \"ipv6.disable=1\" from its command line."
                    .to_owned(),
            ),
            stops: Stops::Omt,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, flags: i32, address: &str) -> Entry {
        Entry {
            name: name.to_owned(),
            flags: flags as u32,
            address: address.parse().unwrap(),
        }
    }

    const UP: i32 = libc::IFF_UP | libc::IFF_RUNNING;

    #[test]
    fn addresses_stand_with_their_active_interface() {
        let interfaces = group(
            vec![
                entry("lo", UP | libc::IFF_LOOPBACK, "127.0.0.1"),
                entry("eth0", UP | libc::IFF_MULTICAST, "10.0.0.2"),
                entry("eth1", libc::IFF_UP, "10.0.1.2"),
                entry("eth0", UP | libc::IFF_MULTICAST, "fe80::1"),
            ],
            |_| false,
        );

        assert_eq!(interfaces.len(), 1);
        assert_eq!(describe(&interfaces[0]), "eth0 (10.0.0.2, fe80::1)");
    }

    #[test]
    fn no_interface_and_no_multicast_are_problems() {
        let is_problem = |finding: &Finding| matches!(finding, Finding::Problem { .. });
        assert!(judge(&[], Discovery::Mdns).iter().any(is_problem));

        let tunnel = group(vec![entry("tun0", UP, "10.0.0.2")], |_| false);
        assert!(judge(&tunnel, Discovery::Mdns).iter().any(is_problem));
    }

    #[test]
    fn several_interfaces_are_noted() {
        let two = group(
            vec![
                entry("eth0", UP | libc::IFF_MULTICAST, "10.0.0.2"),
                entry("wlan0", UP, "10.0.1.2"),
            ],
            |_| false,
        );

        assert!(matches!(judge(&two, Discovery::Mdns)[0], Finding::Note(_)));
    }

    #[test]
    fn bridge_ports_are_left_out() {
        let entries = vec![
            entry("docker0", UP, "172.17.0.1"),
            entry("veth1a2b", UP, "fe80::1"),
        ];

        let interfaces = group(entries, |name| name.starts_with("veth"));

        assert_eq!(interfaces.len(), 1, "{interfaces:?}");
    }

    #[test]
    fn with_a_discovery_server_multicast_is_optional() {
        let tunnel = group(vec![entry("tun0", UP, "10.0.0.2")], |_| false);

        let findings = judge(&tunnel, Discovery::Server);

        assert!(
            !findings
                .iter()
                .any(|finding| matches!(finding, Finding::Problem { .. })),
            "{findings:?}"
        );
    }
}
