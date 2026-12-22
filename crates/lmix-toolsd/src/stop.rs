use lmix_tools_core::Tool;
use std::error::Error;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// How long a stop may take to be noticed.
const PAUSE: Duration = Duration::from_millis(200);

/// Runs a tool until it fails, or somebody stops the program: Ctrl+C, or
/// systemd with SIGTERM.
pub fn run(tool: &Tool) -> Result<(), Box<dyn Error>> {
    let stopped = Arc::new(AtomicBool::new(false));
    for signal in [signal_hook::consts::SIGINT, signal_hook::consts::SIGTERM] {
        signal_hook::flag::register(signal, stopped.clone())?;
    }

    while !stopped.load(Ordering::Relaxed) {
        tool.watch(PAUSE)?;
    }
    Ok(())
}
