use crate::Error;
use gstreamer as gst;
use gstreamer::prelude::*;
use std::time::{Duration, Instant};

/// A running pipeline. Dropped, it stops.
pub struct Tool {
    pipeline: gst::Pipeline,
}

impl Tool {
    pub(crate) fn start(pipeline: gst::Pipeline) -> Result<Self, Error> {
        let tool = Self { pipeline };
        if tool.pipeline.set_state(gst::State::Playing).is_err() {
            // The bus knows more than "failed".
            tool.watch(Duration::ZERO)?;
            return Err(Error::Engine("The pipeline does not start".to_owned()));
        }
        Ok(tool)
    }

    /// Waits up to `time` for trouble. To be called again and again: it
    /// also answers what the pipeline asks for.
    pub fn watch(&self, time: Duration) -> Result<(), Error> {
        let bus = self.pipeline.bus().expect("every pipeline has a bus");
        let end = Instant::now() + time;

        loop {
            let left = end.saturating_duration_since(Instant::now());
            let left = gst::ClockTime::try_from(left).unwrap_or(gst::ClockTime::MAX);
            let kinds = [gst::MessageType::Error, gst::MessageType::Latency];
            let Some(message) = bus.timed_pop_filtered(left, &kinds) else {
                return Ok(());
            };

            if message.type_() == gst::MessageType::Error {
                return Err(Error::from_message(&message));
            }
            // A source or a sink came late and brings its own latency.
            let _ = self.pipeline.recalculate_latency();
        }
    }
}

impl Drop for Tool {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}
