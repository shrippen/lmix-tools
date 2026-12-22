//! lmix-toolsd: the tools without Qt, as a service or on the command line.

mod discovery;
mod sources;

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
}

fn main() -> ExitCode {
    let result = match Args::parse().tool {
        Tool::Sources(args) => sources::run(&args),
        Tool::Discovery(args) => discovery::run(&args),
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
