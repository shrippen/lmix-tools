use lmix_tools_core::Tool;
use std::error::Error;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// How long a stop may take to be noticed.
const PAUSE: Duration = Duration::from_millis(200);

/// Somebody stops the program: Ctrl+C, or systemd with SIGTERM.
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    /// To be called before a tool starts, so that it always ends in order.
    pub fn on_signals() -> io::Result<Self> {
        let stopped = Arc::new(AtomicBool::new(false));
        for signal in [signal_hook::consts::SIGINT, signal_hook::consts::SIGTERM] {
            signal_hook::flag::register(signal, stopped.clone())?;
        }
        Ok(Self(stopped))
    }

    /// Until then, or until the tool fails.
    pub fn wait(&self, tool: &Tool) -> Result<(), Box<dyn Error>> {
        while !self.0.load(Ordering::Relaxed) {
            tool.watch(PAUSE)?;
        }
        Ok(())
    }
}
