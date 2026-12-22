//! The C side of libomt, after its `libomt.h` (MIT, Open Media Transport
//! Contributors). Loaded at runtime: without it the plugin still loads and
//! its elements say what is missing.

use super::{announce, avahi};
use gstreamer as gst;
use libloading::os::unix::{Library as Dl, Symbol, RTLD_GLOBAL, RTLD_NOW};
use std::ffi::{c_char, c_int, c_longlong, c_void, CStr};
use std::fmt;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex, OnceLock};

/// The folder with `libomt.so` and `libvmx.so`, when they are not where the
/// system looks.
const FOLDER_VARIABLE: &str = "OMT_LIBRARY_PATH";
const LIBOMT: &str = "libomt.so";
const LIBVMX: &str = "libvmx.so";

pub const FRAME_VIDEO: c_int = 2;
pub const FRAME_AUDIO: c_int = 4;

pub const CODEC_UYVY: u32 = u32::from_le_bytes(*b"UYVY");
pub const CODEC_YUY2: u32 = u32::from_le_bytes(*b"YUY2");
pub const CODEC_BGRA: u32 = u32::from_le_bytes(*b"BGRA");
/// Planar 32 bit float audio.
pub const CODEC_FPA1: u32 = u32::from_le_bytes(*b"FPA1");

pub const FLAG_INTERLACED: c_int = 1;
pub const FLAG_ALPHA: c_int = 2;
pub const FLAG_PREMULTIPLIED: c_int = 4;

/// BGRA when the picture has alpha, UYVY otherwise.
pub const PREFER_UYVY_OR_BGRA: c_int = 1;

pub const RECEIVE_NORMAL: c_int = 0;
pub const RECEIVE_PREVIEW: c_int = 1;

pub const COLOR_BT601: c_int = 601;
pub const COLOR_BT709: c_int = 709;

/// The library's enums are `int`; as such a value from the network that no
/// Rust enum knows stays harmless.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MediaFrame {
    pub kind: c_int,
    pub timestamp: i64,
    pub codec: u32,
    pub width: c_int,
    pub height: c_int,
    pub stride: c_int,
    pub flags: c_int,
    pub fps_n: c_int,
    pub fps_d: c_int,
    pub aspect: f32,
    pub color_space: c_int,
    pub sample_rate: c_int,
    pub channels: c_int,
    pub samples: c_int,
    pub data: *mut c_void,
    pub data_length: c_int,
    pub compressed: *mut c_void,
    pub compressed_length: c_int,
    pub metadata: *mut c_void,
    pub metadata_length: c_int,
}

impl MediaFrame {
    pub fn empty() -> Self {
        // SAFETY: integers, a float and pointers; all zero is what libomt.h
        // asks for before use.
        unsafe { std::mem::zeroed() }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Tally {
    pub preview: c_int,
    pub program: c_int,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Statistics {
    pub bytes_sent: i64,
    pub bytes_received: i64,
    pub bytes_sent_since_last: i64,
    pub bytes_received_since_last: i64,
    pub frames: i64,
    pub frames_since_last: i64,
    pub frames_dropped: i64,
    pub codec_time: i64,
    pub codec_time_since_last: i64,
    pub reserved: [i64; 7],
}

/// A sender or receiver of libomt.
pub type Handle = *mut c_longlong;

type LogLine = unsafe extern "C" fn(*const c_char);

/// Declares the functions the elements use, as fields of `Library`.
macro_rules! functions {
    ($($field:ident = $symbol:literal: fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        pub struct Library {
            $(pub $field: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)*
        }

        impl Library {
            /// # Safety
            /// `dl` is libomt, so its functions have these types.
            unsafe fn of(dl: &Dl) -> Result<Self, libloading::Error> {
                Ok(Self {
                    $($field: {
                        let symbol: Symbol<unsafe extern "C" fn($($arg),*) $(-> $ret)?> =
                            unsafe { dl.get($symbol)? };
                        *symbol
                    },)*
                })
            }
        }
    };
}

functions! {
    discovery_getaddresses = b"omt_discovery_getaddresses": fn(*mut c_int) -> *mut *mut c_char;

    send_create = b"omt_send_create": fn(*const c_char, c_int) -> Handle;
    send_destroy = b"omt_send_destroy": fn(Handle);
    send_getaddress = b"omt_send_getaddress": fn(Handle, *mut c_char, c_int) -> c_int;
    send = b"omt_send": fn(Handle, *mut MediaFrame) -> c_int;
    send_connections = b"omt_send_connections": fn(Handle) -> c_int;
    send_gettally = b"omt_send_gettally": fn(Handle, c_int, *mut Tally) -> c_int;

    receive_create = b"omt_receive_create": fn(*const c_char, c_int, c_int, c_int) -> Handle;
    receive_destroy = b"omt_receive_destroy": fn(Handle);
    receive = b"omt_receive": fn(Handle, c_int, c_int) -> *mut MediaFrame;
    receive_settally = b"omt_receive_settally": fn(Handle, *mut Tally);
    receive_gettally = b"omt_receive_gettally": fn(Handle, c_int, *mut Tally) -> c_int;
    receive_setsuggestedquality = b"omt_receive_setsuggestedquality": fn(Handle, c_int);
    receive_getvideostatistics = b"omt_receive_getvideostatistics": fn(Handle, *mut Statistics);
    receive_getaudiostatistics = b"omt_receive_getaudiostatistics": fn(Handle, *mut Statistics);

    settings_get_string = b"omt_settings_get_string": fn(*const c_char, *mut c_char, c_int) -> c_int;

    setloggingfilename = b"omt_setloggingfilename": fn(*const c_char);
    setloggingcallback = b"omt_setloggingcallback": fn(Option<LogLine>);
}

/// Why OMT cannot be used here, and what to do about it.
#[derive(Debug, Clone)]
pub enum Missing {
    Library(String),
    Avahi(String),
}

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Library(reason) => write!(
                f,
                "The OMT library ({LIBOMT}) could not be loaded: {reason}. Install it or set \
                 {FOLDER_VARIABLE} to its folder."
            ),
            Self::Avahi(reason) => write!(
                f,
                "OMT needs the Avahi service to find sources: {reason}. Start it with \
                 \"systemctl start avahi-daemon\"."
            ),
        }
    }
}

static LOG: LazyLock<gst::DebugCategory> = LazyLock::new(|| {
    gst::DebugCategory::new(
        "omt",
        gst::DebugColorFlags::empty(),
        Some("libomt's own log"),
    )
});

/// libomt's log lines go to GStreamer's log, as `omt` on level INFO.
unsafe extern "C" fn log_line(line: *const c_char) {
    if line.is_null() {
        return;
    }
    // SAFETY: libomt passes a C string that lives through the call.
    let line = unsafe { CStr::from_ptr(line) };
    let line = line.to_string_lossy();
    gst::info!(LOG, "{line}");
    announce::hear(&line);
}

/// The library, once Avahi runs too. After an error the next call tries
/// again, so a tool that waits goes on then.
pub fn library() -> Result<&'static Library, Missing> {
    static READY: OnceLock<&'static Library> = OnceLock::new();

    if let Some(library) = READY.get() {
        return Ok(library);
    }
    let library = loaded().map_err(|error| Missing::Library(reason(&error)))?;
    avahi::check().map_err(Missing::Avahi)?;
    Ok(READY.get_or_init(|| library))
}

/// Loaded once and kept: .NET's runtime in it cannot be unloaded.
fn loaded() -> Result<&'static Library, libloading::Error> {
    static LIBRARY: OnceLock<Library> = OnceLock::new();
    static OPENING: Mutex<()> = Mutex::new(());

    let _opening = OPENING.lock().unwrap();
    if let Some(library) = LIBRARY.get() {
        return Ok(library);
    }
    let library = open()?;
    Ok(LIBRARY.get_or_init(|| library))
}

/// The loader's own words, e.g. which file is missing.
fn reason(error: &libloading::Error) -> String {
    let source = std::error::Error::source(error);
    source.map_or_else(|| error.to_string(), |source| source.to_string())
}

fn open() -> Result<Library, libloading::Error> {
    let folder = std::env::var_os(FOLDER_VARIABLE).map(PathBuf::from);
    let file = |name: &str| match &folder {
        Some(folder) => folder.join(name),
        None => PathBuf::from(name),
    };
    let flags = RTLD_NOW | RTLD_GLOBAL;

    // SAFETY: loading runs the libraries' initialisers; these are the
    // official builds, or what the user points at.
    unsafe {
        // libomt asks for its codec by name with the first picture. Loaded
        // here, it is found in the same folder, and missing it shows now.
        std::mem::forget(Dl::open(Some(file(LIBVMX)), flags)?);

        let dl = Dl::open(Some(file(LIBOMT)), flags)?;
        let library = Library::of(&dl)?;
        std::mem::forget(dl);

        // By default libomt writes a file per process to ~/.OMT/logs, which
        // grows for as long as a tool runs. Without any file (null) its
        // callback gets nothing either.
        (library.setloggingfilename)(c"/dev/null".as_ptr());
        (library.setloggingcallback)(Some(log_line));

        Ok(library)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    /// The layout a C compiler gives libomt.h on 64 bit.
    #[test]
    fn the_structs_match_the_header() {
        assert_eq!(offset_of!(MediaFrame, timestamp), 8);
        assert_eq!(offset_of!(MediaFrame, codec), 16);
        assert_eq!(offset_of!(MediaFrame, samples), 60);
        assert_eq!(offset_of!(MediaFrame, data), 64);
        assert_eq!(offset_of!(MediaFrame, compressed), 80);
        assert_eq!(offset_of!(MediaFrame, metadata), 96);
        assert_eq!(size_of::<MediaFrame>(), 112);
        assert_eq!(size_of::<Statistics>(), 16 * 8);
    }
}
