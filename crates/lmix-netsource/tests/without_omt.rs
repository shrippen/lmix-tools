//! NDI without OMT: the list goes on with what is there.

mod fake_ndi;

use lmix_netsource::{Finder, Missing, Protocol, Source};

#[test]
fn ndi_is_listed_and_omt_named_as_missing() {
    // SAFETY: the only test of this process; no other thread reads it.
    unsafe { std::env::set_var("OMT_LIBRARY_PATH", "/nonexistent") };
    fake_ndi::register();
    gstomt::plugin_register_static().unwrap();

    let finder = Finder::start();

    let ndi = Source::named(Protocol::Ndi, fake_ndi::SOURCE);
    assert_eq!(finder.sources(), std::slice::from_ref(&ndi));
    let [Missing::Omt(reason)] = finder.missing() else {
        panic!("{:?}", finder.missing());
    };
    assert!(reason.contains("OMT_LIBRARY_PATH"), "{reason}");

    // A window that opens its list a second time.
    drop(finder);
    assert_eq!(Finder::start().sources(), [ndi]);
}
