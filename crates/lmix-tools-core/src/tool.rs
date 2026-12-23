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
            // With no time left, waiting would not even look.
            let waiting = bus.pop_filtered(&kinds);
            let Some(message) = waiting.or_else(|| bus.timed_pop_filtered(left, &kinds)) else {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trouble_is_seen_without_waiting() {
        crate::start_engine().unwrap();
        let pipeline = gst::Pipeline::new();
        let tool = Tool::start(pipeline.clone()).unwrap();
        assert!(tool.watch(Duration::ZERO).is_ok());

        gst::element_error!(pipeline, gst::LibraryError::Failed, ("Unplugged"));

        let trouble = tool.watch(Duration::ZERO).unwrap_err().to_string();
        assert!(trouble.contains("Unplugged"), "{trouble}");
    }

    #[test]
    fn a_failed_start_says_why() {
        crate::start_engine().unwrap();
        let pipeline = gst::parse::launch("filesrc location=/no/such/file ! fakesink").unwrap();

        let Err(error) = Tool::start(pipeline.downcast().unwrap()) else {
            panic!("it started");
        };

        assert!(error.to_string().contains("not found"), "{error}");
    }
}
