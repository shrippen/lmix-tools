use crate::Error;
use gstreamer as gst;
use gstreamer::prelude::*;
use std::time::Duration;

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

    /// Waits up to `time` for trouble.
    pub fn watch(&self, time: Duration) -> Result<(), Error> {
        let bus = self.pipeline.bus().expect("every pipeline has a bus");
        let time = gst::ClockTime::try_from(time).unwrap_or(gst::ClockTime::MAX);

        match bus.timed_pop_filtered(time, &[gst::MessageType::Error]) {
            Some(message) => Err(Error::from_message(&message)),
            None => Ok(()),
        }
    }
}

impl Drop for Tool {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(gst::State::Null);
    }
}
