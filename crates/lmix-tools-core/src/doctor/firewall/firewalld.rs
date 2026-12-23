//! firewalld: one gate for each zone that holds an active interface.

use super::{judge, range, run, transport_of, Access, Gate, Need, Rule, Transport};
use crate::doctor::interfaces::Discovery;
use crate::doctor::ports::MDNS;
use crate::doctor::Finding;
use std::collections::BTreeMap;

pub const PROGRAM: &str = "firewall-cmd";
/// Accepts everything.
const TRUSTED: &str = "trusted";
/// Holds Docker's bridge, never the network of the sources.
const CONTAINERS: &str = "docker";
/// The line of a zone that lets everything in.
const ACCEPTS: &str = "target: ACCEPT";
const MDNS_SERVICE: &str = "mdns";

/// A zone, its interfaces and what it lets in.
struct Zone<'a> {
    name: &'a str,
    interfaces: Vec<&'a str>,
    rules: Vec<Rule>,
    /// What happens to traffic that no rule names.
    unnamed: Access,
}

pub fn unread() -> Vec<Finding> {
    vec![Finding::Note(
        "Firewall: firewalld runs, but its zones could not be read; check with \
         \"sudo firewall-cmd --list-all\"."
            .to_owned(),
    )]
}

pub fn examine(interfaces: &[&str], discovery: Discovery) -> Vec<Finding> {
    let (Ok(default), Ok(active)) = (
        run(PROGRAM, &["--get-default-zone"]),
        run(PROGRAM, &["--get-active-zones"]),
    ) else {
        return unread();
    };

    let mut read = Vec::new();
    for (name, interfaces) in zones(&active, default.trim(), interfaces) {
        let option = format!("--zone={name}");
        let (Ok(ports), Ok(services)) = (
            run(PROGRAM, &[&option, "--list-ports"]),
            run(PROGRAM, &[&option, "--list-services"]),
        ) else {
            return unread();
        };
        // Without it the ports and services alone tell.
        let all = run(PROGRAM, &[&option, "--list-all"]).unwrap_or_default();
        read.push(Zone {
            name,
            interfaces,
            rules: rules(&ports, &services),
            unnamed: unnamed(name, &all),
        });
    }
    judge_zones(read, discovery)
}

fn judge_zones(zones: Vec<Zone>, discovery: Discovery) -> Vec<Finding> {
    let gates: Vec<_> = zones
        .into_iter()
        .filter(|zone| zone.name != CONTAINERS)
        .map(gate)
        .collect();
    if gates.is_empty() {
        return vec![Finding::Note(format!(
            "Firewall: firewalld has no zone to check: every active interface is in zone \
             {CONTAINERS}"
        ))];
    }
    judge(&gates, discovery)
}

fn gate(zone: Zone) -> Gate {
    let name = zone.name.to_owned();
    Gate {
        name: format!("firewalld (zone {name})"),
        interfaces: zone
            .interfaces
            .iter()
            .map(|&name| name.to_owned())
            .collect(),
        rules: zone.rules,
        default: zone.unnamed,
        fix: Box::new(move |missing| fix(&name, missing)),
    }
}

/// A zone accepts what nothing names when `--list-all` says
/// `target: ACCEPT`, and `trusted` always does.
fn unnamed(zone: &str, list_all: &str) -> Access {
    let accepts = list_all.lines().any(|line| line.trim() == ACCEPTS);
    if accepts || zone == TRUSTED {
        return Access::Open;
    }
    Access::Blocked
}

/// The zones of the interfaces; one that no zone names is in the default.
///
/// ```text
/// public (default)
///   interfaces: eth0
/// ```
fn zones<'a>(
    active: &'a str,
    default: &'a str,
    interfaces: &[&'a str],
) -> BTreeMap<&'a str, Vec<&'a str>> {
    let mut zone = default;
    let mut listed = Vec::new();
    for line in active.lines() {
        if !line.starts_with(char::is_whitespace) {
            zone = line.split_whitespace().next().unwrap_or(default);
            continue;
        }
        let Some(names) = line.trim().strip_prefix("interfaces:") else {
            continue;
        };
        listed.extend(names.split_whitespace().map(|name| (name, zone)));
    }

    let mut zones: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for &interface in interfaces {
        let found = listed.iter().find(|(name, _)| *name == interface);
        let zone = found.map_or(default, |(_, zone)| zone);
        zones.entry(zone).or_default().push(interface);
    }
    if zones.is_empty() {
        zones.insert(default, Vec::new());
    }
    zones
}

/// Examples: `--list-ports` gives `5353/udp 6399-6600/tcp`,
/// `--list-services` gives `mdns ssh`.
fn rules(ports: &str, services: &str) -> Vec<Rule> {
    let open = |ports, transport| Rule {
        ports,
        transport: Some(transport),
        access: Access::Open,
        from: None,
    };
    let mut rules: Vec<_> = ports
        .split_whitespace()
        .filter_map(|entry| {
            let (ports, transport) = entry.split_once('/')?;
            Some(open(range(ports, '-')?, transport_of(transport)?))
        })
        .collect();
    if services.split_whitespace().any(|name| name == MDNS_SERVICE) {
        rules.push(open(MDNS..=MDNS, Transport::Udp));
    }
    rules
}

fn fix(zone: &str, missing: &[Need]) -> String {
    let options: Vec<_> = missing
        .iter()
        .map(|need| {
            if need.ports == (MDNS..=MDNS) {
                return format!("--add-service={MDNS_SERVICE}");
            }
            format!("--add-port={need}")
        })
        .collect();
    format!(
        "sudo firewall-cmd --zone={zone} --permanent {} && sudo firewall-cmd --reload",
        options.join(" ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doctor::firewall::{needs, weigh};
    use crate::doctor::Stops;

    /// The blocked ports of mDNS, of OMT's senders and of NDI.
    fn shut(rules: &[Rule]) -> [String; 3] {
        needs().map(|(_, needs)| {
            let missing = weigh(&needs, rules, Access::Blocked).blocked;
            let missing: Vec<_> = missing.iter().map(Need::to_string).collect();
            missing.join(" ")
        })
    }

    fn zone(name: &'static str, interface: &'static str, ports: &str) -> Zone<'static> {
        Zone {
            name,
            interfaces: vec![interface],
            rules: rules(ports, ""),
            unnamed: Access::Blocked,
        }
    }

    fn stops(findings: &[Finding]) -> Vec<Stops> {
        findings
            .iter()
            .filter_map(|finding| match finding {
                Finding::Problem { stops, .. } => Some(*stops),
                _ => None,
            })
            .collect()
    }

    const EVERYTHING: &str = "1-65535/tcp 1-65535/udp";

    #[test]
    fn firewalld_ports_and_services_open() {
        let open = rules("5959-5969/tcp 5959-5969/udp 6400-6600/tcp\n", "ssh mdns\n");
        assert_eq!(shut(&open), ["", "", ""]);

        let open = rules("1025-65535/tcp 1025-65535/udp", "mdns");
        assert_eq!(shut(&open), ["", "", ""]);
    }

    #[test]
    fn firewalld_names_what_stays_shut() {
        // One port short of the range.
        let some = rules("5353/udp 6400-6599/tcp 5959-5969/tcp", "ssh");

        assert_eq!(shut(&some), ["", "6400-6600/tcp", "5959-5969/udp"]);
    }

    #[test]
    fn a_zone_is_found_by_its_interface() {
        let active = "docker\n  interfaces: docker0\nhome\n  interfaces: eth0 eth1\n  \
                      sources: 10.0.0.0/8\npublic (default)\n";

        let found = zones(active, "public", &["eth1", "wlan0"]);
        let expected = [("home", vec!["eth1"]), ("public", vec!["wlan0"])];
        assert_eq!(found, BTreeMap::from(expected));
        assert!(zones(active, "public", &[]).contains_key("public"));
    }

    #[test]
    fn a_closed_zone_beside_an_open_one_is_a_note() {
        let findings = judge_zones(
            vec![zone("home", "eth0", EVERYTHING), zone("public", "wg0", "")],
            Discovery::Mdns,
        );

        assert_eq!(stops(&findings), [], "{findings:?}");
        let noted = findings.iter().any(|finding| {
            matches!(finding, Finding::Note(text) if text.contains("zone public")
                && text.contains("wg0") && text.contains("firewall-cmd --zone=public"))
        });
        assert!(noted, "{findings:?}");
    }

    #[test]
    fn closed_in_every_zone_is_a_problem() {
        let findings = judge_zones(
            vec![zone("home", "eth0", ""), zone("public", "wg0", "")],
            Discovery::Mdns,
        );

        assert!(stops(&findings).contains(&Stops::Omt), "{findings:?}");
    }

    /// Its open bridge must not excuse the closed network.
    #[test]
    fn dockers_zone_opens_nothing() {
        let findings = judge_zones(
            vec![
                zone(CONTAINERS, "docker0", EVERYTHING),
                zone("public", "eth0", ""),
            ],
            Discovery::Mdns,
        );

        assert!(stops(&findings).contains(&Stops::Omt), "{findings:?}");
    }

    #[test]
    fn no_zone_to_check_is_said() {
        let docker = zone(CONTAINERS, "eth0", "");

        let findings = judge_zones(vec![docker], Discovery::Mdns);

        assert!(
            matches!(findings.as_slice(), [Finding::Note(text)] if text.contains("no zone")),
            "{findings:?}"
        );
    }

    #[test]
    fn the_fix_is_a_command() {
        let [(_, mdns), (_, senders), _] = needs();

        assert_eq!(
            fix("public", &[mdns, senders].concat()),
            "sudo firewall-cmd --zone=public --permanent --add-service=mdns \
             --add-port=6400-6600/tcp && sudo firewall-cmd --reload"
        );
    }
}
