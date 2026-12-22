use lmix_netsource::{Finder, Source};
use std::error::Error;
use std::thread::sleep;
use std::time::Duration;

/// List the NDI and OMT sources on the network
#[derive(clap::Args)]
pub struct Args {
    /// How long to search, in seconds
    #[arg(long, default_value_t = 3)]
    seconds: u64,
}

pub fn run(args: &Args) -> Result<(), Box<dyn Error>> {
    lmix_tools_core::start_engine()?;

    let finder = Finder::start();
    for missing in finder.missing() {
        eprintln!("{}: {missing}", missing.protocol());
    }

    sleep(Duration::from_secs(args.seconds));
    print!("{}", list(&finder.sources()));
    Ok(())
}

/// By machine:
///
/// ```text
/// STUDIO
///   NDI  Cam 1
///   OMT  Cam 1
/// ```
fn list(sources: &[Source]) -> String {
    let mut text = String::new();
    let mut machine = None;

    for source in sources {
        let name = source.name();
        let (of, channel) = name.as_ref().map_or(("", &source.full_name), |name| {
            (name.machine.as_str(), &name.channel)
        });

        if machine.as_deref() != Some(of) {
            text += &format!("{of}\n");
            machine = Some(of.to_owned());
        }
        text += &format!("  {}  {channel}\n", source.protocol);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use lmix_netsource::Protocol;

    #[test]
    fn sources_stand_below_their_machine() {
        let sources = [
            Source::named(Protocol::Ndi, "STAGE (Cam 1)"),
            Source::named(Protocol::Omt, "STAGE (Cam 1)"),
            Source::named(Protocol::Omt, "STUDIO (Out)"),
        ];

        assert_eq!(
            list(&sources),
            "STAGE\n  NDI  Cam 1\n  OMT  Cam 1\nSTUDIO\n  OMT  Out\n"
        );
    }
}
