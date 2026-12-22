//! Is the Avahi service there? libomt searches the network through it and,
//! as of version 1.0.0.22, aborts the whole process without it
//! (`OMTDiscoveryAvahi` hands a null client to `avahi_service_browser_new`).
//! So it is asked before libomt starts its search.

use libloading::Library;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::ptr::null_mut;
use std::sync::OnceLock;

/// The library libomt itself loads.
const LIBAVAHI: &str = "libavahi-client.so.3";

type OnState = unsafe extern "C" fn(*mut c_void, c_int, *mut c_void);
type ClientNew =
    unsafe extern "C" fn(*const c_void, c_int, OnState, *mut c_void, *mut c_int) -> *mut c_void;

unsafe extern "C" fn ignore(_client: *mut c_void, _state: c_int, _data: *mut c_void) {}

/// The functions of Avahi's stable C API (soname 3), with the types of
/// avahi-client/client.h and avahi-common/simple-watch.h.
struct Avahi {
    poll_new: unsafe extern "C" fn() -> *mut c_void,
    poll_get: unsafe extern "C" fn(*mut c_void) -> *const c_void,
    poll_free: unsafe extern "C" fn(*mut c_void),
    client_new: ClientNew,
    client_free: unsafe extern "C" fn(*mut c_void),
    strerror: unsafe extern "C" fn(c_int) -> *const c_char,
}

impl Avahi {
    /// Loaded once and kept: whoever waits for the service asks often, and
    /// each loading leaves some memory behind.
    fn get() -> Result<&'static Self, String> {
        static AVAHI: OnceLock<Avahi> = OnceLock::new();

        if let Some(avahi) = AVAHI.get() {
            return Ok(avahi);
        }
        let avahi = Self::open().map_err(|error| error.to_string())?;
        Ok(AVAHI.get_or_init(|| avahi))
    }

    fn open() -> Result<Self, libloading::Error> {
        // SAFETY: the types above are the header's. avahi-common is a
        // dependency of this library, so its symbols are found through it.
        // It stays loaded, so the functions stay valid.
        unsafe {
            let library = Library::new(LIBAVAHI)?;
            let avahi = Self {
                poll_new: *library.get(b"avahi_simple_poll_new")?,
                poll_get: *library.get(b"avahi_simple_poll_get")?,
                poll_free: *library.get(b"avahi_simple_poll_free")?,
                client_new: *library.get(b"avahi_client_new")?,
                client_free: *library.get(b"avahi_client_free")?,
                strerror: *library.get(b"avahi_strerror")?,
            };
            std::mem::forget(library);
            Ok(avahi)
        }
    }
}

/// Opens a connection to Avahi, as libomt does, and closes it.
pub fn check() -> Result<(), String> {
    let avahi = Avahi::get()?;

    // SAFETY: every object is freed once, the client before its poll.
    unsafe {
        let poll = (avahi.poll_new)();
        if poll.is_null() {
            return Err("out of memory".into());
        }

        let mut error = 0;
        let client = (avahi.client_new)((avahi.poll_get)(poll), 0, ignore, null_mut(), &mut error);
        let result = if client.is_null() {
            let text = CStr::from_ptr((avahi.strerror)(error));
            Err(text.to_string_lossy().into_owned())
        } else {
            (avahi.client_free)(client);
            Ok(())
        };

        (avahi.poll_free)(poll);
        result
    }
}
