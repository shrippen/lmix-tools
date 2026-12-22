//! Is the Avahi service there? libomt searches the network through it and,
//! as of version 1.0.0.22, aborts the whole process without it
//! (`OMTDiscoveryAvahi` hands a null client to `avahi_service_browser_new`).
//! So it is asked before libomt starts its search.

use libloading::Library;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::ptr::null_mut;

/// The library libomt itself loads.
const LIBAVAHI: &str = "libavahi-client.so.3";

type OnState = unsafe extern "C" fn(*mut c_void, c_int, *mut c_void);

unsafe extern "C" fn ignore(_client: *mut c_void, _state: c_int, _data: *mut c_void) {}

/// Opens a connection to Avahi, as libomt does, and closes it.
pub fn check() -> Result<(), String> {
    // SAFETY: the functions of Avahi's stable C API (soname 3), with the
    // types of avahi-client/client.h and avahi-common/simple-watch.h. The
    // second library is a dependency of the first, so its symbols are found
    // through it.
    unsafe {
        let avahi = Library::new(LIBAVAHI).map_err(|error| error.to_string())?;
        let get = |error: libloading::Error| error.to_string();

        let poll_new = avahi
            .get::<unsafe extern "C" fn() -> *mut c_void>(b"avahi_simple_poll_new")
            .map_err(get)?;
        let poll_get = avahi
            .get::<unsafe extern "C" fn(*mut c_void) -> *const c_void>(b"avahi_simple_poll_get")
            .map_err(get)?;
        let poll_free = avahi
            .get::<unsafe extern "C" fn(*mut c_void)>(b"avahi_simple_poll_free")
            .map_err(get)?;
        let client_new = avahi
            .get::<unsafe extern "C" fn(
                *const c_void,
                c_int,
                OnState,
                *mut c_void,
                *mut c_int,
            ) -> *mut c_void>(b"avahi_client_new")
            .map_err(get)?;
        let client_free = avahi
            .get::<unsafe extern "C" fn(*mut c_void)>(b"avahi_client_free")
            .map_err(get)?;
        let strerror = avahi
            .get::<unsafe extern "C" fn(c_int) -> *const c_char>(b"avahi_strerror")
            .map_err(get)?;

        let poll = poll_new();
        if poll.is_null() {
            return Err("out of memory".into());
        }

        let mut error = 0;
        let client = client_new(poll_get(poll), 0, ignore, null_mut(), &mut error);
        let result = if client.is_null() {
            Err(CStr::from_ptr(strerror(error))
                .to_string_lossy()
                .into_owned())
        } else {
            client_free(client);
            Ok(())
        };

        poll_free(poll);
        result
    }
}
