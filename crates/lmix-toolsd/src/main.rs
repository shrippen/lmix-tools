//! lmix-toolsd: the tools without Qt, as a service or on the command line.

mod audio;
mod discovery;
mod doctor;
mod pattern;
mod sources;
mod stop;

use clap::{Parser, Subcommand};
use std::process::ExitCode;

/// lmix tools without a window: NDI and OMT on the command line.
#[derive(Parser)]
#[command(version)]
struct Args {
    #[command(subcommand)]
    tool: Tool,
}

#[derive(Subcommand)]
enum Tool {
    Sources(sources::Args),
    Discovery(discovery::Args),
    Pattern(pattern::Args),
    Audio(audio::Args),
    /// Check this machine for NDI and OMT
    Doctor,
}

fn main() -> ExitCode {
    let result = match Args::parse().tool {
        Tool::Sources(args) => sources::run(&args).map(|()| ExitCode::SUCCESS),
        Tool::Discovery(args) => discovery::run(&args).map(|()| ExitCode::SUCCESS),
        Tool::Pattern(args) => pattern::run(&args).map(|()| ExitCode::SUCCESS),
        Tool::Audio(args) => audio::run(args).map(|()| ExitCode::SUCCESS),
        Tool::Doctor => doctor::run(),
    };

    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
