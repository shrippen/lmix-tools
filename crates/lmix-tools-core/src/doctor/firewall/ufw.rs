//! ufw: its rule files, which only root may read on some systems.

use super::{judge, needs, range, transport_of, Access, Gate, Need, Rule};
use crate::doctor::interfaces::Discovery;
use crate::doctor::Finding;
use std::fs;

const CONFIG: &str = "/etc/ufw/ufw.conf";
/// What the user allowed.
const USER_RULES: &str = "/etc/ufw/user.rules";
/// What ufw allows out of the box, mDNS among it; applies first.
const BEFORE_RULES: &str = "/etc/ufw/before.rules";
const DEFAULTS: &str = "/etc/default/ufw";
const TUPLE: &str = "### tuple ###";
const BEFORE_INPUT: &str = "-A ufw-before-input ";
const ANYWHERE: &str = "0.0.0.0/0";

pub fn is_on() -> bool {
    fs::read_to_string(CONFIG).is_ok_and(|text| is_enabled(&text))
}

pub fn examine(discovery: Discovery) -> Vec<Finding> {
    let read = |file| fs::read_to_string(file).unwrap_or_default();
    let Ok(user) = fs::read_to_string(USER_RULES) else {
        let commands: Vec<_> = needs().iter().map(|(_, needs)| fix(needs)).collect();
        return vec![Finding::Note(format!(
            "Firewall: ufw is on, but its rules could not be read; see \"sudo ufw status\". \
             To open the ports: {}",
            commands.join(" && ")
        ))];
    };
    judge_files(&user, &read(BEFORE_RULES), &read(DEFAULTS), discovery)
}

fn judge_files(user: &str, before: &str, defaults: &str, discovery: Discovery) -> Vec<Finding> {
    let mut rules = before_rules(before);
    rules.extend(user_rules(user));
    let gate = Gate {
        name: "ufw".to_owned(),
        interfaces: Vec::new(),
        rules,
        default: default_access(defaults),
        fix: Box::new(fix),
    };
    judge(&[gate], discovery)
}

/// The ports `before.rules` opens, e.g.
/// `-A ufw-before-input -p udp -d 224.0.0.251 --dport 5353 -j ACCEPT`.
fn before_rules(text: &str) -> Vec<Rule> {
    text.lines()
        .filter_map(|line| line.strip_prefix(BEFORE_INPUT))
        .filter_map(before_rule)
        .collect()
}

fn before_rule(line: &str) -> Option<Rule> {
    let words: Vec<_> = line.split_whitespace().collect();
    let after = |option| {
        let at = words.iter().position(|word| *word == option)?;
        words.get(at + 1).copied()
    };
    if after("-j") != Some("ACCEPT") {
        return None;
    }
    Some(Rule {
        ports: range(after("--dport")?, ':')?,
        transport: Some(transport_of(after("-p")?)?),
        access: Access::Open,
        from: after("-s").map(str::to_owned),
    })
}

/// `ENABLED=yes` in `ufw.conf`.
fn is_enabled(config: &str) -> bool {
    config.lines().any(|line| line.trim() == "ENABLED=yes")
}

/// What happens to incoming traffic that no rule names.
fn default_access(defaults: &str) -> Access {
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
fn user_rules(text: &str) -> Vec<Rule> {
    text.lines()
        .filter_map(|line| line.strip_prefix(TUPLE))
        .flat_map(user_rule)
        .collect()
}

fn user_rule(tuple: &str) -> Vec<Rule> {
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
        Some("deny" | "reject") => Access::Blocked,
        _ => return Vec::new(),
    };
    let from = Some(*from).filter(|from| *from != ANYWHERE);

    let ports = ports.split(',').filter_map(|ports| match ports {
        "any" => Some(1..=u16::MAX),
        ports => range(ports, ':'),
    });
    ports
        .map(|ports| Rule {
            ports,
            transport: transport_of(protocol),
            access,
            from: from.map(str::to_owned),
        })
        .collect()
}

fn fix(missing: &[Need]) -> String {
    let commands: Vec<_> = missing
        .iter()
        .map(|need| format!("sudo ufw allow {}", need.to_string().replace('-', ":")))
        .collect();
    commands.join(" && ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doctor::Stops;

    fn problems(findings: &[Finding]) -> Vec<(&str, Stops)> {
        findings
            .iter()
            .filter_map(|finding| match finding {
                Finding::Problem { text, stops, .. } => Some((text.as_str(), *stops)),
                _ => None,
            })
            .collect()
    }

    const MDNS: &str = "### tuple ### allow udp 5353 0.0.0.0/0 any 0.0.0.0/0 in\n";
    const SENDERS: &str = "### tuple ### allow tcp 6400:6600 0.0.0.0/0 any 0.0.0.0/0 in\n";
    const NDI: &str = "### tuple ### allow any 5959:5969 0.0.0.0/0 any 0.0.0.0/0 in\n";

    #[test]
    fn ufw_rules_open_ports_and_ranges() {
        let text = "\
### tuple ### allow udp 5353 0.0.0.0/0 any 0.0.0.0/0 in
-A ufw-user-input -p udp --dport 5353 -j ACCEPT
### tuple ### allow tcp 6400:6600 0.0.0.0/0 any 0.0.0.0/0 in
### tuple ### allow any 5959:5969 0.0.0.0/0 any 0.0.0.0/0 in_eth0 comment=4e4449
";
        let findings = judge_files(text, "", "", Discovery::Mdns);

        let is_ok = |finding: &Finding| matches!(finding, Finding::Ok(_));
        assert!(findings.iter().all(is_ok), "{findings:?}");
    }

    #[test]
    fn ufw_denies_and_what_is_not_named_stay_shut() {
        let text = "\
### tuple ### deny tcp 6500 0.0.0.0/0 any 0.0.0.0/0 in
### tuple ### deny udp 5353 0.0.0.0/0 any 10.0.0.9 in
### tuple ### allow any any 0.0.0.0/0 any 10.0.0.0/8 out
### tuple ### allow tcp 6400:6600 0.0.0.0/0 any 0.0.0.0/0 in
### tuple ### allow udp 5353,5959 0.0.0.0/0 any 0.0.0.0/0 in
";
        let findings = judge_files(text, "", "", Discovery::Mdns);

        assert_eq!(
            problems(&findings),
            [
                (
                    "Firewall: ufw blocks 6400-6600/tcp (OMT senders): other machines cannot \
                     receive this one's sources",
                    Stops::Sending
                ),
                (
                    "Firewall: ufw blocks 5959-5969/tcp, 5959-5969/udp (NDI)",
                    Stops::Ndi
                ),
            ]
        );
    }

    /// As ufw comes: mDNS is let in by `before.rules`.
    #[test]
    fn ufw_lets_mdns_in_before_its_user_rules() {
        let user = "### tuple ### allow tcp 6400:6600 0.0.0.0/0 any 0.0.0.0/0 in\n\
                    ### tuple ### allow any 5959:5969 0.0.0.0/0 any 0.0.0.0/0 in\n";
        let before = "-A ufw-before-input -p udp -d 224.0.0.251 --dport 5353 -j ACCEPT\n";

        let findings = judge_files(user, before, "", Discovery::Mdns);

        assert_eq!(problems(&findings), [], "{findings:?}");
    }

    #[test]
    fn no_port_of_a_discovery_server_is_needed() {
        let findings = judge_files(&[MDNS, SENDERS, NDI].concat(), "", "", Discovery::Mdns);

        assert_eq!(problems(&findings), [], "{findings:?}");
    }

    #[test]
    fn closed_sender_ports_stop_sending_only() {
        let findings = judge_files(&[MDNS, NDI].concat(), "", "", Discovery::Mdns);

        let stops: Vec<_> = problems(&findings)
            .iter()
            .map(|(_, stops)| *stops)
            .collect();
        assert_eq!(stops, [Stops::Sending], "{findings:?}");
    }

    #[test]
    fn a_rule_for_one_sender_is_a_note() {
        let user = "### tuple ### allow any any 0.0.0.0/0 any 10.0.0.5 in\n";

        let findings = judge_files(user, "", "", Discovery::Mdns);

        assert!(
            findings
                .iter()
                .all(|finding| matches!(finding, Finding::Note(text) if text.contains("10.0.0.5"))),
            "{findings:?}"
        );
    }

    fn texts(findings: &[Finding]) -> Vec<&str> {
        findings
            .iter()
            .map(|finding| match finding {
                Finding::Ok(text) | Finding::Note(text) => text.as_str(),
                Finding::Problem { text, .. } => text.as_str(),
            })
            .collect()
    }

    fn worded(user: &str) -> Vec<String> {
        let findings = judge_files(user, "", "", Discovery::Mdns);
        texts(&findings).into_iter().map(str::to_owned).collect()
    }

    #[test]
    fn open_ports_are_worded_as_open() {
        assert_eq!(
            worded(&[MDNS, SENDERS, NDI].concat()),
            [
                "Firewall: ufw lets mDNS in",
                "Firewall: ufw lets OMT senders in",
                "Firewall: ufw lets NDI in",
            ]
        );
    }

    #[test]
    fn a_single_sender_is_worded_as_such() {
        assert_eq!(
            worded("### tuple ### allow any any 0.0.0.0/0 any 10.0.0.5 in\n"),
            [
                "Firewall: ufw lets mDNS in only from 10.0.0.5",
                "Firewall: ufw lets OMT senders in only from 10.0.0.5",
                "Firewall: ufw lets NDI in only from 10.0.0.5",
            ]
        );
    }

    #[test]
    fn closed_ports_are_worded_with_what_follows() {
        assert_eq!(
            worded(""),
            [
                "Firewall: ufw blocks 5353/udp (mDNS)",
                "Firewall: ufw blocks 6400-6600/tcp (OMT senders): \
                 other machines cannot receive this one's sources",
                "Firewall: ufw blocks 5959-5969/tcp, 5959-5969/udp (NDI)",
            ]
        );
    }

    #[test]
    fn with_a_discovery_server_mdns_is_optional() {
        let findings = judge_files(&[SENDERS, NDI].concat(), "", "", Discovery::Server);

        assert_eq!(problems(&findings), [], "{findings:?}");
        let noted = matches!(&findings[0], Finding::Note(text)
            if text.contains("5353/udp") && text.contains("sudo ufw allow 5353/udp"));
        assert!(noted, "{findings:?}");
    }

    #[test]
    fn ufw_is_on_when_its_file_says_so() {
        assert!(is_enabled("# ufw\nENABLED=yes\nLOGLEVEL=low\n"));
        assert!(!is_enabled("ENABLED=no\n"));
        let open = default_access("DEFAULT_INPUT_POLICY=\"ACCEPT\"");
        assert_eq!(open, Access::Open);
    }

    #[test]
    fn the_fix_is_a_command() {
        let [(_, mdns), (_, senders), _] = needs();

        assert_eq!(
            fix(&[mdns, senders].concat()),
            "sudo ufw allow 5353/udp && sudo ufw allow 6400:6600/tcp"
        );
    }
}
