use crate::stop::Stop;
use lmix_netsource::{Protocol, Source};
use lmix_tools_core::bridge::{self, Play, Send};
use lmix_tools_core::devices::{self, Way};
use std::error::Error;

/// Carry sound between this machine's devices and the network
#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    action: Action,
}

#[derive(clap::Subcommand)]
enum Action {
    /// List the sound inputs and outputs of this machine
    Devices,
    Send(SendArgs),
    Play(PlayArgs),
}

/// Send an input as a source of sound until stopped
#[derive(clap::Args)]
struct SendArgs {
    /// Input by its name; an output sends what is played there
    /// [default: the system's]
    #[arg(long)]
    input: Option<String>,

    /// Name of the source, without the machine
    #[arg(long, default_value = "Audio Bridge")]
    name: String,

    /// Its first channels, 18 at most [default: all it has]
    #[arg(long)]
    channels: Option<i32>,

    /// Louder or quieter, in dB
    #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
    gain: f64,

    /// Protocol to send with [default: every one that works here]
    #[arg(long, value_enum)]
    protocol: Option<Net>,
}

/// Play channels 1 and 2 of a source until stopped
#[derive(clap::Args)]
struct PlayArgs {
    /// Source by its name: "MACHINE (Channel)"
    #[arg(long, required_unless_present = "address")]
    source: Option<String>,

    /// Source by its address: host:port
    #[arg(long, conflicts_with = "source")]
    address: Option<String>,

    #[arg(long, value_enum, default_value_t = Net::Omt)]
    protocol: Net,

    /// Output by its name [default: the system's]
    #[arg(long)]
    output: Option<String>,

    /// Louder or quieter, in dB
    #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
    gain: f64,
}

#[derive(clap::ValueEnum, Clone, Copy)]
enum Net {
    Ndi,
    Omt,
}

impl From<Net> for Protocol {
    fn from(net: Net) -> Self {
        match net {
            Net::Ndi => Self::Ndi,
            Net::Omt => Self::Omt,
        }
    }
}

pub fn run(args: Args) -> Result<(), Box<dyn Error>> {
    let stop = Stop::on_signals()?;
    lmix_tools_core::start_engine()?;

    match args.action {
        Action::Devices => list(),
        Action::Send(args) => {
            let settings = args.settings();
            let tool = bridge::send(&settings)?;
            println!("Sending \"{}\"", settings.name);
            stop.wait(&tool)?;
        }
        Action::Play(args) => {
            let settings = args.settings();
            let tool = bridge::play(&settings)?;
            println!("Playing \"{}\"", settings.source.full_name);
            stop.wait(&tool)?;
        }
    }
    Ok(())
}

fn list() {
    for (way, word) in [(Way::Input, "in "), (Way::Output, "out")] {
        for name in devices::names(way) {
            println!("{word}  {name}");
        }
    }
}

impl SendArgs {
    fn settings(self) -> Send {
        Send {
            name: self.name,
            input: self.input,
            channels: self.channels,
            gain_db: self.gain,
            protocols: self.protocol.map(Protocol::from).into_iter().collect(),
        }
    }
}

impl PlayArgs {
    fn settings(self) -> Play {
        let protocol = self.protocol.into();
        let source = match (&self.source, &self.address) {
            (Some(name), _) => Source::named(protocol, name),
            (None, address) => Source::at(protocol, address.as_deref().unwrap_or_default()),
        };
        Play {
            source,
            output: self.output,
            gain_db: self.gain,
        }
    }
}
