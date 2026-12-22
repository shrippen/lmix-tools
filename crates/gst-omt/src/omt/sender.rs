use super::announce::{announce, when_free, Claim, Refusal, Silence};
use super::ffi::{self, Handle, Library, MediaFrame};
use super::{Alpha, Matrix, Picture, Scan, Tally};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::Arc;

/// OMT_MAX_STRING_LENGTH in libomt.h.
const MAX_STRING: usize = 1024;

const DISCOVERY_SERVER: &CStr = c"DiscoveryServer";

fn silence(library: &Library) -> Silence {
    let mut server = [0 as c_char; MAX_STRING];

    // SAFETY: libomt writes at most MAX_STRING bytes; `server` starts zeroed.
    unsafe {
        (library.settings_get_string)(
            DISCOVERY_SERVER.as_ptr(),
            server.as_mut_ptr(),
            MAX_STRING as c_int,
        );
    }
    if server[0] == 0 {
        Silence::Taken
    } else {
        Silence::Normal
    }
}

/// A source on the network, announced until it is dropped. Picture and
/// sound may come from two threads.
pub struct Sender {
    library: &'static Library,
    handle: Handle,
    /// Freed after `handle`, when the name has left the network.
    _claim: Arc<Claim>,
}

// SAFETY: libomt locks picture, sound and metadata of a sender by itself.
unsafe impl Send for Sender {}
unsafe impl Sync for Sender {}

pub struct VideoFrame<'a> {
    pub picture: Picture,
    /// In 100 ns, never negative: libomt would pace the frames by itself.
    pub timestamp: i64,
    pub data: &'a [u8],
}

pub struct AudioFrame<'a> {
    pub rate: i32,
    pub channels: i32,
    pub timestamp: i64,
    /// Channel after channel, each with the same number of samples.
    pub planes: &'a [f32],
}

impl Sender {
    /// Announces `name` as `MACHINE (name)`.
    pub fn new(name: &str, quality: i32) -> Result<Self, Refusal> {
        let library = ffi::library().map_err(|_| Refusal::NoSender)?;
        let claim = Arc::new(Claim::new(name)?);
        let text = CString::new(name).map_err(|_| Refusal::NoSender)?;

        let create = || {
            // SAFETY: `text` outlives the call.
            let handle = unsafe { (library.send_create)(text.as_ptr(), quality) };
            (!handle.is_null()).then(|| Self {
                library,
                handle,
                _claim: claim.clone(),
            })
        };
        let sources = || super::sources().unwrap_or_default();
        when_free(name, sources, || announce(silence(library), create))
    }

    /// The name receivers see: `MACHINE (name)`.
    pub fn address(&self) -> String {
        let mut text = [0 as c_char; MAX_STRING];

        // SAFETY: libomt writes at most MAX_STRING bytes with the closing
        // zero; `text` starts zeroed, so it always ends in one.
        unsafe {
            (self.library.send_getaddress)(self.handle, text.as_mut_ptr(), MAX_STRING as c_int);
            CStr::from_ptr(text.as_ptr()).to_string_lossy().into_owned()
        }
    }

    pub fn send_video(&self, frame: &VideoFrame) {
        let picture = &frame.picture;
        let needed = picture.stride as usize * picture.height as usize;
        assert!(
            frame.data.len() >= needed,
            "picture shorter than its format"
        );

        let mut raw = MediaFrame::empty();
        raw.kind = ffi::FRAME_VIDEO;
        raw.timestamp = frame.timestamp;
        raw.codec = picture.pixels.fourcc();
        raw.width = picture.width;
        raw.height = picture.height;
        raw.stride = picture.stride;
        raw.flags = flags(picture);
        (raw.fps_n, raw.fps_d) = picture.fps;
        raw.aspect = picture.aspect;
        raw.color_space = match picture.matrix {
            Matrix::Bt601 => ffi::COLOR_BT601,
            Matrix::Bt709 => ffi::COLOR_BT709,
        };
        raw.data = frame.data.as_ptr() as *mut c_void;
        raw.data_length = needed as c_int;

        self.send(raw);
    }

    pub fn send_audio(&self, frame: &AudioFrame) {
        let mut raw = MediaFrame::empty();
        raw.kind = ffi::FRAME_AUDIO;
        raw.timestamp = frame.timestamp;
        raw.codec = ffi::CODEC_FPA1;
        raw.sample_rate = frame.rate;
        raw.channels = frame.channels;
        raw.samples = frame.planes.len() as c_int / frame.channels;
        raw.data = frame.planes.as_ptr() as *mut c_void;
        raw.data_length = std::mem::size_of_val(frame.planes) as c_int;

        self.send(raw);
    }

    fn send(&self, mut raw: MediaFrame) {
        // SAFETY: the frame and its data outlive the call; libomt copies
        // and does not write to them.
        unsafe { (self.library.send)(self.handle, &mut raw) };
    }

    /// Open connections. A receiver of picture and sound holds two.
    pub fn connections(&self) -> i32 {
        // SAFETY: the handle is valid until drop.
        unsafe { (self.library.send_connections)(self.handle) }
    }

    pub fn tally(&self) -> Tally {
        let mut raw = ffi::Tally::default();
        // SAFETY: `raw` outlives the call. 0 ms: the last known state.
        unsafe { (self.library.send_gettally)(self.handle, 0, &mut raw) };
        raw.into()
    }
}

impl Drop for Sender {
    fn drop(&mut self) {
        // SAFETY: the last owner, so no other thread uses the handle.
        unsafe { (self.library.send_destroy)(self.handle) };
    }
}

fn flags(picture: &Picture) -> c_int {
    let scan = match picture.scan {
        Scan::Progressive => 0,
        Scan::Interlaced => ffi::FLAG_INTERLACED,
    };
    let alpha = match picture.alpha {
        Alpha::None => 0,
        Alpha::Straight => ffi::FLAG_ALPHA,
        Alpha::Premultiplied => ffi::FLAG_ALPHA | ffi::FLAG_PREMULTIPLIED,
    };
    scan | alpha
}

impl From<ffi::Tally> for Tally {
    fn from(raw: ffi::Tally) -> Self {
        Self {
            preview: raw.preview != 0,
            program: raw.program != 0,
        }
    }
}
