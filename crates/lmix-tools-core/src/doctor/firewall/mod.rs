//! Does a firewall keep NDI or OMT out? Read from firewalld or ufw; the
//! command that opens the ports is shown, never run.

mod firewalld;
mod ufw;

use super::ports::{MDNS, NDI_FIRST, NDI_SERVER, OMT_SENDERS};
use super::{Finding, Stops};
use std::fmt;
use std::io::Read;
use std::ops::RangeInclusive;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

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
    /// The only sender it is about; none: anybody.
    from: Option<String>,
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

/// What stops with a closed port, and the ports. A discovery server is not
/// among them: only the server itself listens.
fn needs() -> [(Stops, Vec<Need>); 3] {
    let need = |ports, transport| Need { ports, transport };
    let ndi = vec![
        need(NDI_PORTS, Transport::Tcp),
        need(NDI_PORTS, Transport::Udp),
    ];
    [
        (Stops::Omt, vec![need(MDNS..=MDNS, Transport::Udp)]),
        (Stops::Sending, vec![need(OMT_SENDERS, Transport::Tcp)]),
        (Stops::Ndi, ndi),
    ]
}

fn purpose(stops: Stops) -> &'static str {
    match stops {
        Stops::Omt => "mDNS, to find sources",
        Stops::Sending => "OMT sending: other machines cannot receive this one's sources",
        Stops::Ndi => "NDI",
    }
}

/// `interfaces` are the active ones; firewalld sorts them into zones.
pub fn examine(interfaces: &[&str]) -> Vec<Finding> {
    match run(firewalld::PROGRAM, &["--state"]) {
        Ok(_) => return firewalld::examine(interfaces),
        // Only a running one keeps its caller waiting.
        Err(Failure::Silent) => return firewalld::unread(),
        Err(Failure::Missing | Failure::Failed) => {}
    }
    if ufw::is_on() {
        return ufw::examine();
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

/// Who gets to a port.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Reach {
    Anybody,
    /// These senders alone.
    Only(Vec<String>),
    Nobody,
}

/// The first rule about anybody decides; those before it let single senders in.
fn reach(port: u16, transport: Transport, rules: &[Rule], default: Access) -> Reach {
    let matching = rules.iter().filter(|rule| {
        rule.ports.contains(&port) && rule.transport.is_none_or(|of| of == transport)
    });

    let mut senders = Vec::new();
    let mut access = default;
    for rule in matching {
        let Some(sender) = &rule.from else {
            access = rule.access;
            break;
        };
        if rule.access == Access::Open {
            senders.push(sender.clone());
        }
    }

    match access {
        Access::Open => Reach::Anybody,
        Access::Blocked if senders.is_empty() => Reach::Nobody,
        Access::Blocked => Reach::Only(senders),
    }
}

/// What a set of needs gets through one set of rules.
#[derive(Default)]
struct Verdict {
    blocked: Vec<Need>,
    /// Senders that alone get to some port.
    senders: Vec<String>,
}

fn weigh(needs: &[Need], rules: &[Rule], default: Access) -> Verdict {
    let mut verdict = Verdict::default();
    for need in needs {
        let mut shut = false;
        for port in need.ports.clone() {
            match reach(port, need.transport, rules, default) {
                Reach::Anybody => {}
                Reach::Only(senders) => verdict.senders.extend(senders),
                Reach::Nobody => shut = true,
            }
        }
        if shut {
            verdict.blocked.push(need.clone());
        }
    }
    verdict.senders.sort_unstable();
    verdict.senders.dedup();
    verdict
}

/// The command that opens these ports.
type Fix = Box<dyn Fn(&[Need]) -> String>;

/// One way into this machine: a zone of firewalld, or all of ufw.
struct Gate {
    /// E.g. `firewalld (zone public)`.
    name: String,
    /// Those behind it, if the firewall tells them apart.
    interfaces: Vec<String>,
    rules: Vec<Rule>,
    default: Access,
    fix: Fix,
}

/// A closed gate is a problem only when no other one lets the same in.
fn judge(gates: &[Gate]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (stops, needs) in needs() {
        let verdicts: Vec<_> = gates
            .iter()
            .map(|gate| (gate, weigh(&needs, &gate.rules, gate.default)))
            .collect();
        let elsewhere = verdicts
            .iter()
            .any(|(_, verdict)| verdict.blocked.is_empty());
        findings.extend(
            verdicts
                .iter()
                .map(|(gate, verdict)| finding(gate, verdict, stops, elsewhere)),
        );
    }
    findings
}

fn finding(gate: &Gate, verdict: &Verdict, stops: Stops, elsewhere: bool) -> Finding {
    let (name, purpose) = (&gate.name, purpose(stops));
    if verdict.blocked.is_empty() && verdict.senders.is_empty() {
        return Finding::Ok(format!("Firewall: {name} lets {purpose} in"));
    }
    if verdict.blocked.is_empty() {
        return Finding::Note(format!(
            "Firewall: {name} lets {purpose} in only from {}",
            verdict.senders.join(", ")
        ));
    }

    let ports: Vec<_> = verdict.blocked.iter().map(Need::to_string).collect();
    let text = format!("Firewall: {name} blocks {} ({purpose})", ports.join(", "));
    let remedy = (gate.fix)(&verdict.blocked);
    if elsewhere {
        return Finding::Note(format!(
            "{text} on {}. If sources belong there: {remedy}",
            gate.interfaces.join(", ")
        ));
    }
    Finding::Problem {
        text,
        remedy: Some(remedy),
        stops,
    }
}

/// Why a program said nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failure {
    /// It is not there.
    Missing,
    Failed,
    /// Not done within `PATIENCE`.
    Silent,
}

/// What a program prints.
fn run(program: &str, args: &[&str]) -> Result<String, Failure> {
    let mut child = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Failure::Missing)?;

    let deadline = Instant::now() + PATIENCE;
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|_| Failure::Failed)? {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Failure::Silent);
        }
        sleep(POLL);
    };
    if !status.success() {
        return Err(Failure::Failed);
    }

    let mut text = String::new();
    let mut out = child.stdout.take().ok_or(Failure::Failed)?;
    out.read_to_string(&mut text).map_err(|_| Failure::Failed)?;
    Ok(text)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_says_why_it_says_nothing() {
        assert_eq!(run("lmix-no-such-program", &[]), Err(Failure::Missing));
        assert_eq!(run("false", &[]), Err(Failure::Failed));
        assert_eq!(run("echo", &["hi"]).as_deref(), Ok("hi\n"));
    }
}
