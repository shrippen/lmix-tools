//! Does a firewall keep NDI or OMT out? Read from firewalld or ufw; the
//! command that opens the ports is shown, never run.

use super::ports::{MDNS, NDI_FIRST, NDI_SERVER, OMT_SENDERS, OMT_SERVER};
use super::{Finding, Stops};
use std::fmt;
use std::fs;
use std::io::Read;
use std::ops::RangeInclusive;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

const FIREWALL_CMD: &str = "firewall-cmd";
/// Zones of firewalld that accept everything.
const OPEN_ZONES: [&str; 2] = ["trusted", "docker"];
const MDNS_SERVICE: &str = "mdns";
const UFW_CONFIG: &str = "/etc/ufw/ufw.conf";
const UFW_RULES: &str = "/etc/ufw/user.rules";
const UFW_DEFAULTS: &str = "/etc/default/ufw";
const UFW_TUPLE: &str = "### tuple ###";
const ANYWHERE: &str = "0.0.0.0/0";
/// How long another program may take.
const PATIENCE: Duration = Duration::from_secs(3);
const POLL: Duration = Duration::from_millis(20);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Transport {
    Tcp,
    Udp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Access {
    Open,
    Blocked,
}

/// What a rule says about incoming traffic.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Rule {
    ports: RangeInclusive<u16>,
    /// None: both.
    transport: Option<Transport>,
    access: Access,
}

/// Ports that have to be open.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Need {
    ports: RangeInclusive<u16>,
    transport: Transport,
}

impl fmt::Display for Need {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (first, last) = (self.ports.start(), self.ports.end());
        let transport = match self.transport {
            Transport::Tcp => "tcp",
            Transport::Udp => "udp",
        };
        if first == last {
            return write!(f, "{first}/{transport}");
        }
        write!(f, "{first}-{last}/{transport}")
    }
}

/// NDI takes a port for each source and receiver, from the first on.
const NDI_PORTS: RangeInclusive<u16> = NDI_SERVER..=NDI_FIRST + 9;

/// What stops with a closed port, and the ports.
fn needs() -> [(Stops, Vec<Need>); 2] {
    let need = |ports, transport| Need { ports, transport };
    let omt = vec![
        need(MDNS..=MDNS, Transport::Udp),
        need(OMT_SERVER..=*OMT_SENDERS.end(), Transport::Tcp),
    ];
    let ndi = vec![
        need(NDI_PORTS, Transport::Tcp),
        need(NDI_PORTS, Transport::Udp),
    ];
    [(Stops::Omt, omt), (Stops::Ndi, ndi)]
}

/// `interfaces` are the active ones; firewalld sorts them into zones.
pub fn examine(interfaces: &[&str]) -> Vec<Finding> {
    if run(FIREWALL_CMD, &["--state"]).is_some() {
        return firewalld(interfaces);
    }
    let enabled = fs::read_to_string(UFW_CONFIG).is_ok_and(|text| is_enabled(&text));
    if enabled {
        return ufw();
    }

    let ports: Vec<_> = needs()
        .iter()
        .flat_map(|(_, needs)| needs.iter().map(Need::to_string))
        .collect();
    vec![Finding::Note(format!(
        "Firewall: neither firewalld nor ufw is active; other nftables or iptables rules \
         could not be read. If sources stay missing, open {}.",
        ports.join(", ")
    ))]
}

fn firewalld(interfaces: &[&str]) -> Vec<Finding> {
    let unread = || {
        vec![Finding::Note(
            "Firewall: firewalld runs, but its zones could not be read; check with \
             \"sudo firewall-cmd --list-all\"."
                .to_owned(),
        )]
    };
    let Some(default) = run(FIREWALL_CMD, &["--get-default-zone"]) else {
        return unread();
    };
    let Some(active) = run(FIREWALL_CMD, &["--get-active-zones"]) else {
        return unread();
    };

    let mut findings = Vec::new();
    for zone in zones(&active, default.trim(), interfaces) {
        if OPEN_ZONES.contains(&zone) {
            findings.push(Finding::Ok(format!(
                "Firewall: firewalld's zone {zone} lets everything in"
            )));
            continue;
        }

        let option = format!("--zone={zone}");
        let ports = run(FIREWALL_CMD, &[&option, "--list-ports"]);
        let services = run(FIREWALL_CMD, &[&option, "--list-services"]);
        let (Some(ports), Some(services)) = (ports, services) else {
            return unread();
        };
        let name = format!("firewalld (zone {zone})");
        let rules = firewalld_rules(&ports, &services);
        findings.extend(judge(&name, &rules, Access::Blocked, |missing| {
            firewalld_fix(zone, missing)
        }));
    }
    findings
}

/// The zones of the interfaces; one that no zone names is in the default.
///
/// ```text
/// public (default)
///   interfaces: eth0
/// ```
fn zones<'a>(active: &'a str, default: &'a str, interfaces: &[&str]) -> Vec<&'a str> {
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

    let mut zones: Vec<_> = interfaces
        .iter()
        .map(|interface| {
            let found = listed.iter().find(|(name, _)| name == interface);
            found.map_or(default, |(_, zone)| zone)
        })
        .collect();
    zones.sort_unstable();
    zones.dedup();
    if zones.is_empty() {
        zones.push(default);
    }
    zones
}

/// Examples: `--list-ports` gives `5353/udp 6399-6600/tcp`,
/// `--list-services` gives `mdns ssh`.
fn firewalld_rules(ports: &str, services: &str) -> Vec<Rule> {
    let open = |ports, transport| Rule {
        ports,
        transport: Some(transport),
        access: Access::Open,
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

fn firewalld_fix(zone: &str, missing: &[Need]) -> String {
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

fn ufw() -> Vec<Finding> {
    let defaults = fs::read_to_string(UFW_DEFAULTS).unwrap_or_default();
    let Ok(text) = fs::read_to_string(UFW_RULES) else {
        let commands: Vec<_> = needs().iter().map(|(_, needs)| ufw_fix(needs)).collect();
        return vec![Finding::Note(format!(
            "Firewall: ufw is on, but its rules could not be read; see \"sudo ufw status\". \
             To open the ports: {}",
            commands.join(" && ")
        ))];
    };
    judge("ufw", &ufw_rules(&text), ufw_default(&defaults), ufw_fix)
}

/// `ENABLED=yes` in `ufw.conf`.
fn is_enabled(config: &str) -> bool {
    config.lines().any(|line| line.trim() == "ENABLED=yes")
}

/// What happens to incoming traffic that no rule names.
fn ufw_default(defaults: &str) -> Access {
    let open = defaults
        .lines()
        .any(|line| line.trim() == "DEFAULT_INPUT_POLICY=\"ACCEPT\"");
    if open {
        return Access::Open;
    }
    Access::Blocked
}

/// The rules as ufw notes them above each one:
///
/// ```text
/// ### tuple ### allow tcp 6399:6600 0.0.0.0/0 any 0.0.0.0/0 in
///               action, protocol, port, to, from port, from, direction
/// ```
fn ufw_rules(text: &str) -> Vec<Rule> {
    text.lines()
        .filter_map(|line| line.strip_prefix(UFW_TUPLE))
        .flat_map(ufw_rule)
        .collect()
}

fn ufw_rule(tuple: &str) -> Vec<Rule> {
    let fields: Vec<_> = tuple.split_whitespace().collect();
    let [action, protocol, ports, _, _, from, rest @ ..] = fields.as_slice() else {
        return Vec::new();
    };
    // `in` or `in_eth0`; outgoing and routed traffic does not count.
    if !rest
        .iter()
        .any(|way| *way == "in" || way.starts_with("in_"))
    {
        return Vec::new();
    }
    let access = match action.split('_').next() {
        Some("allow" | "limit") => Access::Open,
        // Shutting out one sender does not close the port.
        Some("deny" | "reject") if *from == ANYWHERE => Access::Blocked,
        _ => return Vec::new(),
    };

    let ports = ports.split(',').filter_map(|ports| match ports {
        "any" => Some(1..=u16::MAX),
        ports => range(ports, ':'),
    });
    ports
        .map(|ports| Rule {
            ports,
            transport: transport_of(protocol),
            access,
        })
        .collect()
}

fn ufw_fix(missing: &[Need]) -> String {
    let commands: Vec<_> = missing
        .iter()
        .map(|need| format!("sudo ufw allow {}", need.to_string().replace('-', ":")))
        .collect();
    commands.join(" && ")
}

fn transport_of(name: &str) -> Option<Transport> {
    match name {
        "tcp" => Some(Transport::Tcp),
        "udp" => Some(Transport::Udp),
        _ => None,
    }
}

/// `80` or, with `-` between, `80-90`.
fn range(text: &str, between: char) -> Option<RangeInclusive<u16>> {
    let (first, last) = text.split_once(between).unwrap_or((text, text));
    Some(first.parse().ok()?..=last.parse().ok()?)
}

/// The needs with a port that stays shut; the first rule for a port counts.
fn blocked(needs: &[Need], rules: &[Rule], default: Access) -> Vec<Need> {
    let access = |port: u16, transport| {
        let rule = rules.iter().find(|rule| {
            rule.ports.contains(&port) && rule.transport.is_none_or(|of| of == transport)
        });
        rule.map_or(default, |rule| rule.access)
    };
    needs
        .iter()
        .filter(|need| {
            let mut ports = need.ports.clone();
            ports.any(|port| access(port, need.transport) == Access::Blocked)
        })
        .cloned()
        .collect()
}

fn judge(
    firewall: &str,
    rules: &[Rule],
    default: Access,
    fix: impl Fn(&[Need]) -> String,
) -> Vec<Finding> {
    needs()
        .into_iter()
        .map(|(stops, needs)| {
            let protocol = match stops {
                Stops::Omt => "OMT and mDNS",
                Stops::Ndi => "NDI",
            };
            let missing = blocked(&needs, rules, default);
            if missing.is_empty() {
                return Finding::Ok(format!("Firewall: {firewall} lets {protocol} in"));
            }

            let ports: Vec<_> = missing.iter().map(Need::to_string).collect();
            Finding::Problem {
                text: format!(
                    "Firewall: {firewall} blocks {} ({protocol})",
                    ports.join(", ")
                ),
                remedy: Some(fix(&missing)),
                stops,
            }
        })
        .collect()
}

/// What a program prints; none when it is not there, fails or takes too long.
fn run(program: &str, args: &[&str]) -> Option<String> {
    let mut child = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;

    let deadline = Instant::now() + PATIENCE;
    let status = loop {
        if let Some(status) = child.try_wait().ok()? {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        sleep(POLL);
    };
    if !status.success() {
        return None;
    }

    let mut text = String::new();
    child.stdout.take()?.read_to_string(&mut text).ok()?;
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The blocked ports of OMT, then of NDI.
    fn shut(rules: &[Rule]) -> [String; 2] {
        needs().map(|(_, needs)| {
            let missing = blocked(&needs, rules, Access::Blocked);
            let missing: Vec<_> = missing.iter().map(Need::to_string).collect();
            missing.join(" ")
        })
    }

    #[test]
    fn firewalld_ports_and_services_open() {
        let rules = firewalld_rules("5959-5969/tcp 5959-5969/udp 6399-6600/tcp\n", "ssh mdns\n");
        assert_eq!(shut(&rules), ["", ""]);

        let rules = firewalld_rules("1025-65535/tcp 1025-65535/udp", "mdns");
        assert_eq!(shut(&rules), ["", ""]);
    }

    #[test]
    fn firewalld_names_what_stays_shut() {
        // One port short of the range.
        let rules = firewalld_rules("5353/udp 6399-6599/tcp 5959-5969/tcp", "ssh");

        assert_eq!(shut(&rules), ["6399-6600/tcp", "5959-5969/udp"]);
    }

    #[test]
    fn a_zone_is_found_by_its_interface() {
        let active = "docker\n  interfaces: docker0\nhome\n  interfaces: eth0 eth1\n  \
                      sources: 10.0.0.0/8\npublic (default)\n";

        assert_eq!(
            zones(active, "public", &["eth1", "wlan0"]),
            ["home", "public"]
        );
        assert_eq!(zones(active, "public", &[]), ["public"]);
    }

    #[test]
    fn ufw_rules_open_ports_and_ranges() {
        let text = "\
### tuple ### allow udp 5353 0.0.0.0/0 any 0.0.0.0/0 in
-A ufw-user-input -p udp --dport 5353 -j ACCEPT
### tuple ### allow tcp 6399:6600 0.0.0.0/0 any 192.168.0.0/24 in
### tuple ### allow any 5959:5969 0.0.0.0/0 any 0.0.0.0/0 in_eth0 comment=4e4449
";
        assert_eq!(shut(&ufw_rules(text)), ["", ""]);
    }

    #[test]
    fn ufw_denies_and_what_is_not_named_stay_shut() {
        let text = "\
### tuple ### deny tcp 6500 0.0.0.0/0 any 0.0.0.0/0 in
### tuple ### deny udp 5353 0.0.0.0/0 any 10.0.0.9 in
### tuple ### allow any any 0.0.0.0/0 any 10.0.0.0/8 out
### tuple ### allow tcp 6399:6600 0.0.0.0/0 any 0.0.0.0/0 in
### tuple ### allow udp 5353,5959 0.0.0.0/0 any 0.0.0.0/0 in
";
        assert_eq!(
            shut(&ufw_rules(text)),
            ["6399-6600/tcp", "5959-5969/tcp 5959-5969/udp"]
        );
    }

    #[test]
    fn ufw_is_on_when_its_file_says_so() {
        assert!(is_enabled("# ufw\nENABLED=yes\nLOGLEVEL=low\n"));
        assert!(!is_enabled("ENABLED=no\n"));
        assert_eq!(ufw_default("DEFAULT_INPUT_POLICY=\"ACCEPT\""), Access::Open);
    }

    #[test]
    fn the_fix_is_a_command() {
        let [(_, omt), _] = needs();

        assert_eq!(
            firewalld_fix("public", &omt),
            "sudo firewall-cmd --zone=public --permanent --add-service=mdns \
             --add-port=6399-6600/tcp && sudo firewall-cmd --reload"
        );
        assert_eq!(
            ufw_fix(&omt),
            "sudo ufw allow 5353/udp && sudo ufw allow 6399:6600/tcp"
        );
    }

    #[test]
    fn a_program_that_is_not_there_says_nothing() {
        assert_eq!(run("lmix-no-such-program", &[]), None);
        assert_eq!(run("false", &[]), None);
        assert_eq!(run("echo", &["hi"]).as_deref(), Some("hi\n"));
    }
}
