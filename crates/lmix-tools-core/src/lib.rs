//! The tools without a user interface: their pipelines (LASTENHEFT §6.3).
//! Both programs, `lmix-toolsd` and `lmix-tools`, build on it.

use gstreamer as gst;

/// Starts GStreamer and says which one runs, e.g. `GStreamer 1.24.2`.
pub fn start_engine() -> Result<String, gst::glib::Error> {
    gst::init()?;
    Ok(gst::version_string().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engine_starts() {
        assert!(start_engine().unwrap().starts_with("GStreamer 1."));
    }
}
