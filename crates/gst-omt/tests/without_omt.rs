//! A machine without libomt: everything else goes on, and the elements say
//! what is missing.

use gstreamer as gst;
use gstreamer::prelude::*;

#[test]
fn without_the_library_the_elements_say_so() {
    // SAFETY: the only test of this process; no other thread reads it.
    unsafe { std::env::set_var("OMT_LIBRARY_PATH", "/nonexistent") };
    gst::init().unwrap();
    gstomt::plugin_register_static().unwrap();

    let elements = [("omtsrc", "address"), ("omtsink", "omt-name")];
    for (element, name) in elements {
        let pipeline = gst::Pipeline::new();
        let element = gst::ElementFactory::make(element)
            .property(name, "Probe")
            .build()
            .unwrap();
        pipeline.add(&element).unwrap();

        assert!(pipeline.set_state(gst::State::Paused).is_err());

        let message = pipeline
            .bus()
            .unwrap()
            .pop_filtered(&[gst::MessageType::Error])
            .expect("an error message");
        let gst::MessageView::Error(error) = message.view() else {
            unreachable!();
        };
        assert!(
            error.error().to_string().contains("OMT library"),
            "{error:?}"
        );
        pipeline.set_state(gst::State::Null).unwrap();
    }

    let monitor = gst::DeviceMonitor::new();
    monitor.add_filter(Some("Source/Network"), None).unwrap();
    monitor
        .start()
        .expect("the search for other sources starts");
    monitor.stop();
}
