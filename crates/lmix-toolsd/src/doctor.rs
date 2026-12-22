use lmix_tools_core::doctor::{self, Finding, Stops};
use std::error::Error;
use std::process::ExitCode;

/// Fails only when OMT, the protocol without a licence, cannot be used at all.
pub fn run() -> Result<ExitCode, Box<dyn Error>> {
    lmix_tools_core::start_engine()?;
    let findings = doctor::examine();

    for finding in &findings {
        print!("{}", lines(finding));
    }
    Ok(match findings.iter().any(stops_omt) {
        true => ExitCode::FAILURE,
        false => ExitCode::SUCCESS,
    })
}

fn stops_omt(finding: &Finding) -> bool {
    matches!(
        finding,
        Finding::Problem {
            stops: Stops::Omt,
            ..
        }
    )
}

/// Example:
///
/// ```text
/// problem  Firewall: ufw blocks 5353/udp (OMT and mDNS)
///          fix: sudo ufw allow 5353/udp
/// ```
fn lines(finding: &Finding) -> String {
    match finding {
        Finding::Ok(text) => format!("ok       {text}\n"),
        Finding::Note(text) => format!("note     {text}\n"),
        Finding::Problem { text, remedy, .. } => {
            let remedy = remedy
                .as_ref()
                .map(|remedy| format!("         fix: {remedy}\n"));
            format!("problem  {text}\n{}", remedy.unwrap_or_default())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_problem_of_omt_fails() {
        let problem = |stops| Finding::Problem {
            text: String::new(),
            remedy: None,
            stops,
        };

        assert!(stops_omt(&problem(Stops::Omt)));
        assert!(!stops_omt(&problem(Stops::Ndi)));
        assert!(!stops_omt(&problem(Stops::Sending)));
        assert!(!stops_omt(&Finding::Note(String::new())));
    }
}
