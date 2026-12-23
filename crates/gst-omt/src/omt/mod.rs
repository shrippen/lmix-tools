//! libomt behind a safe interface. The elements see senders, receivers and
//! frames; only `ffi.rs` knows the C side.
//!
//! ```text
//!  omtsink, omtsrc, device provider
//!        │ Sender, Receiver, sources()
//!        ▼
//!  sender.rs, receiver.rs
//!        │ Library: libomt's functions
//!        ▼
//!  ffi.rs ──dlopen──► libomt.so ──► libvmx.so
//! ```

mod announce;
mod avahi;
mod ffi;
mod receiver;
mod sender;

pub use ffi::Missing;
pub use receiver::{Audio, Media, Received, Receiver, Settings, Statistics, Video};
pub use sender::{AudioFrame, Sender, VideoFrame};

use std::ffi::CStr;
use std::os::raw::c_int;
use std::sync::Mutex;

/// OMT counts time in 100 ns.
pub const TICK_NS: u64 = 100;

/// What libomt accepts in one audio frame.
pub const MAX_CHANNELS: u32 = 32;

/// The pictures libomt encodes; the width is even. For any other it sends
/// nothing and says nothing.
pub const MIN_SIDE: i32 = 16;
pub const MAX_WIDTH: i32 = 7680;
pub const MAX_HEIGHT: i32 = 4320;

/// Pixels in memory, as the elements use them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pixels {
    Uyvy,
    Yuy2,
    /// BGRA; without the alpha flag the fourth byte means nothing.
    Bgra,
}

impl Pixels {
    pub fn bytes(self) -> usize {
        match self {
            Self::Uyvy | Self::Yuy2 => 2,
            Self::Bgra => 4,
        }
    }

    fn fourcc(self) -> u32 {
        match self {
            Self::Uyvy => ffi::CODEC_UYVY,
            Self::Yuy2 => ffi::CODEC_YUY2,
            Self::Bgra => ffi::CODEC_BGRA,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Matrix {
    Bt601,
    Bt709,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scan {
    Progressive,
    Interlaced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alpha {
    None,
    Straight,
    Premultiplied,
}

/// The picture's format, the same for sending and receiving.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Picture {
    pub pixels: Pixels,
    pub width: i32,
    pub height: i32,
    pub stride: i32,
    pub fps: (i32, i32),
    /// Width / height as displayed, e.g. 1.7777778.
    pub aspect: f32,
    pub scan: Scan,
    pub alpha: Alpha,
    pub matrix: Matrix,
}

/// Lamps of a source: is anybody showing it?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tally {
    pub preview: bool,
    pub program: bool,
}

/// Loads libomt, unless it is already. The error says what to do about it.
pub fn load() -> Result<(), Missing> {
    ffi::library().map(|_| ())
}

/// The full names (`MACHINE (Name)`) of all sources known right now. The
/// first call starts the search, so it finds little; ask again.
pub fn sources() -> Result<Vec<String>, Missing> {
    // The array belongs to libomt and lives until the next call.
    static CALL: Mutex<()> = Mutex::new(());

    let library = ffi::library()?;
    let _call = CALL.lock().unwrap();

    let mut count: c_int = 0;
    // SAFETY: `count` outlives the call; calls are serialised by CALL.
    let names = unsafe { (library.discovery_getaddresses)(&mut count) };
    if names.is_null() {
        return Ok(Vec::new());
    }

    Ok((0..usize::try_from(count).unwrap_or(0))
        .map(|index| {
            // SAFETY: libomt filled `count` pointers to C strings.
            let name = unsafe { CStr::from_ptr(*names.add(index)) };
            name.to_string_lossy().into_owned()
        })
        .collect())
}
