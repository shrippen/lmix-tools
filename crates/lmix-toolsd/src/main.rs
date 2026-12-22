//! lmix-toolsd: the tools without Qt, as a service or on the command line.

use clap::Parser;
use std::process::ExitCode;

/// lmix tools without a window: NDI and OMT on the command line.
#[derive(Parser)]
#[command(version)]
struct Args {}

fn main() -> ExitCode {
    Args::parse();

    match lmix_tools_core::start_engine() {
        Ok(engine) => {
            println!("{engine}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("GStreamer does not start: {error}");
            ExitCode::FAILURE
        }
    }
}
