//! An OMT source sent here, through the real libomt (`scripts/check.sh
//! omt`), and a stand-in for an NDI source, in one list.

mod fake_ndi;

use gstreamer as gst;
use gstreamer::prelude::*;
use lmix_netsource::{Finder, Protocol, Source};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(20);

#[test]
#[ignore = "needs libomt, see scripts/check.sh"]
fn both_protocols_are_found() {
    fake_ndi::register();
    gstomt::plugin_register_static().unwrap();
    let sender = gst::parse::launch(&format!(
        "omtsink name=out omt-name=Found-{} videotestsrc is-live=true ! out.video",
        std::process::id()
    ))
    .unwrap();
    sender.set_state(gst::State::Playing).unwrap();
    let out = sender.downcast_ref::<gst::Bin>().unwrap().by_name("out");
    let address: String = out.unwrap().property("address");

    let finder = Finder::start();
    assert_eq!(finder.missing(), []);

    let ndi = Source::named(Protocol::Ndi, fake_ndi::SOURCE);
    let omt = Source::named(Protocol::Omt, &address);
    let end = Instant::now() + PATIENCE;
    loop {
        let sources = finder.sources();
        if sources.contains(&ndi) && sources.contains(&omt) {
            break;
        }
        assert!(Instant::now() < end, "found only {sources:?}");
        std::thread::sleep(Duration::from_millis(50));
    }

    let receiver = omt.receiver().unwrap();
    assert_eq!(receiver.property::<String>("address"), address);
    sender.set_state(gst::State::Null).unwrap();
}
