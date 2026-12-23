use super::ffi::{self, Handle, Library, MediaFrame};
use super::{Alpha, Matrix, Picture, Pixels, Scan, Tally, MAX_CHANNELS};
use std::ffi::{c_int, CString};
use std::sync::Mutex;
use std::time::Duration;

/// Larger than any picture in use; what a sender claims beyond it is broken.
const MAX_SIDE: i32 = 16384;
/// Below this height a picture without a stated matrix is BT.601 (libomt.h).
const HD_HEIGHT: i32 = 720;
/// Used when a sender states no usable frame rate.
const FALLBACK_FPS: (i32, i32) = (25, 1);
const MAX_RATE: i32 = 768_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Media {
    Video,
    Audio,
}

impl Media {
    fn frame_type(self) -> c_int {
        match self {
            Self::Video => ffi::FRAME_VIDEO,
            Self::Audio => ffi::FRAME_AUDIO,
        }
    }
}

/// What to receive, fixed for the receiver's life.
pub struct Settings<'a> {
    /// `MACHINE (Name)` or `omt://host:port`.
    pub address: &'a str,
    pub media: &'a [Media],
    /// The 1/8 preview stream instead of the full picture.
    pub preview: bool,
    pub quality: i32,
}

/// Connects to a source and connects again when it was gone, for as long as
/// somebody calls `receive`.
pub struct Receiver {
    library: &'static Library,
    handle: Handle,
    /// A frame lives until the next call for its kind: one caller each.
    video: Mutex<()>,
    audio: Mutex<()>,
    /// What was set here, not the source's over all receivers.
    tally: Mutex<Tally>,
}

// SAFETY: libomt takes one thread per kind of frame (libomt.h); the two
// mutexes hold every caller to that.
unsafe impl Send for Receiver {}
unsafe impl Sync for Receiver {}

pub struct Video<'a> {
    pub picture: Picture,
    pub data: &'a [u8],
}

pub struct Audio<'a> {
    pub rate: i32,
    pub channels: i32,
    pub samples: usize,
    /// Channel after channel.
    pub planes: &'a [f32],
}

/// A frame, valid within `receive`'s callback.
pub enum Received<'a> {
    Video(Video<'a>),
    Audio(Audio<'a>),
}

/// Counted since the connection was made; a new connection starts at zero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Statistics {
    pub frames: u64,
    pub dropped: u64,
    pub bytes: u64,
}

impl Receiver {
    pub fn new(settings: &Settings) -> Option<Self> {
        let library = ffi::library().ok()?;
        let address = CString::new(settings.address).ok()?;
        let types = settings
            .media
            .iter()
            .fold(0, |types, media| types | media.frame_type());
        let flags = if settings.preview {
            ffi::RECEIVE_PREVIEW
        } else {
            ffi::RECEIVE_NORMAL
        };

        // SAFETY: `address` outlives the call.
        let handle = unsafe {
            (library.receive_create)(address.as_ptr(), types, ffi::PREFER_UYVY_OR_BGRA, flags)
        };
        if handle.is_null() {
            return None;
        }

        // SAFETY: the handle was just created.
        unsafe { (library.receive_setsuggestedquality)(handle, settings.quality) };

        Some(Self {
            library,
            handle,
            video: Mutex::new(()),
            audio: Mutex::new(()),
            tally: Mutex::default(),
        })
    }

    /// Waits up to `timeout` for a frame of this kind and hands it, with
    /// its timestamp in 100 ns, to `take`. `None`: no frame came, or a
    /// broken one.
    pub fn receive<R>(
        &self,
        media: Media,
        timeout: Duration,
        take: impl FnOnce(Received, i64) -> R,
    ) -> Option<R> {
        let turn = match media {
            Media::Video => &self.video,
            Media::Audio => &self.audio,
        };
        let _turn = turn.lock().unwrap();

        // SAFETY: the only call for this kind, by the lock above. The frame
        // and its data stay valid until the next one, after `take`.
        let raw = unsafe {
            (self.library.receive)(
                self.handle,
                media.frame_type(),
                timeout.as_millis() as c_int,
            )
            .as_ref()?
        };
        let frame = unsafe {
            match media {
                Media::Video => Received::Video(video(raw)?),
                Media::Audio => Received::Audio(audio(raw)?),
            }
        };

        Some(take(frame, raw.timestamp))
    }

    pub fn set_tally(&self, tally: Tally) {
        *self.tally.lock().unwrap() = tally;
        self.send_tally();
    }

    /// Tells the source the tally that was set last.
    pub fn send_tally(&self) {
        let tally = self.tally.lock().unwrap();
        let mut raw = ffi::Tally {
            preview: tally.preview.into(),
            program: tally.program.into(),
        };
        // SAFETY: `raw` outlives the call.
        unsafe { (self.library.receive_settally)(self.handle, &mut raw) };
    }

    /// The source's tally over all its receivers.
    pub fn tally(&self) -> Tally {
        let mut raw = ffi::Tally::default();
        // SAFETY: `raw` outlives the call. 0 ms: the last known state.
        unsafe { (self.library.receive_gettally)(self.handle, 0, &mut raw) };
        raw.into()
    }

    pub fn statistics(&self, media: Media) -> Statistics {
        let mut raw = ffi::Statistics::default();
        let read = match media {
            Media::Video => self.library.receive_getvideostatistics,
            Media::Audio => self.library.receive_getaudiostatistics,
        };
        // SAFETY: `raw` outlives the call.
        unsafe { read(self.handle, &mut raw) };

        let count = |value: i64| u64::try_from(value).unwrap_or(0);
        Statistics {
            frames: count(raw.frames),
            dropped: count(raw.frames_dropped),
            bytes: count(raw.bytes_received),
        }
    }
}

impl Drop for Receiver {
    fn drop(&mut self) {
        // SAFETY: the last owner, so no other thread uses the handle.
        unsafe { (self.library.receive_destroy)(self.handle) };
    }
}

/// Checks a picture: its numbers come from the network.
///
/// # Safety
/// `raw.data` holds `raw.data_length` bytes for as long as `raw` lives.
unsafe fn video(raw: &MediaFrame) -> Option<Video<'_>> {
    let picture = picture(raw)?;
    let needed = picture.stride as usize * picture.height as usize;

    if raw.data.is_null() || usize::try_from(raw.data_length).ok()? < needed {
        return None;
    }

    Some(Video {
        picture,
        data: unsafe { std::slice::from_raw_parts(raw.data.cast(), needed) },
    })
}

fn picture(raw: &MediaFrame) -> Option<Picture> {
    let pixels = match raw.codec {
        ffi::CODEC_UYVY => Pixels::Uyvy,
        ffi::CODEC_BGRA => Pixels::Bgra,
        _ => return None,
    };
    let sides = 1..=MAX_SIDE;
    if !sides.contains(&raw.width) || !sides.contains(&raw.height) {
        return None;
    }
    if usize::try_from(raw.stride).ok()? < raw.width as usize * pixels.bytes() {
        return None;
    }

    let matrix = match raw.color_space {
        ffi::COLOR_BT601 => Matrix::Bt601,
        ffi::COLOR_BT709 => Matrix::Bt709,
        _ if raw.height < HD_HEIGHT => Matrix::Bt601,
        _ => Matrix::Bt709,
    };

    Some(Picture {
        pixels,
        width: raw.width,
        height: raw.height,
        stride: raw.stride,
        fps: if raw.fps_n > 0 && raw.fps_d > 0 {
            (raw.fps_n, raw.fps_d)
        } else {
            FALLBACK_FPS
        },
        aspect: raw.aspect,
        scan: if raw.flags & ffi::FLAG_INTERLACED != 0 {
            Scan::Interlaced
        } else {
            Scan::Progressive
        },
        alpha: alpha(raw.flags),
        matrix,
    })
}

fn alpha(flags: c_int) -> Alpha {
    if flags & ffi::FLAG_ALPHA == 0 {
        Alpha::None
    } else if flags & ffi::FLAG_PREMULTIPLIED == 0 {
        Alpha::Straight
    } else {
        Alpha::Premultiplied
    }
}

/// Checks a block of sound: its numbers come from the network.
///
/// # Safety
/// `raw.data` holds `raw.data_length` bytes for as long as `raw` lives.
unsafe fn audio(raw: &MediaFrame) -> Option<Audio<'_>> {
    if raw.codec != ffi::CODEC_FPA1
        || !(1..=MAX_CHANNELS as c_int).contains(&raw.channels)
        || !(1..=MAX_RATE).contains(&raw.sample_rate)
        || raw.samples <= 0
        || raw.data.is_null()
        || !raw.data.cast::<f32>().is_aligned()
    {
        return None;
    }

    let samples = raw.samples as usize;
    let total = samples.checked_mul(raw.channels as usize)?;
    if usize::try_from(raw.data_length).ok()? < total.checked_mul(size_of::<f32>())? {
        return None;
    }

    Some(Audio {
        rate: raw.sample_rate,
        channels: raw.channels,
        samples,
        planes: unsafe { std::slice::from_raw_parts(raw.data.cast(), total) },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLES: usize = 480;

    fn raw_video(data: &mut [u8]) -> MediaFrame {
        let mut raw = MediaFrame::empty();
        raw.codec = ffi::CODEC_UYVY;
        (raw.width, raw.height, raw.stride) = (64, 32, 128);
        (raw.fps_n, raw.fps_d) = (50, 1);
        raw.data = data.as_mut_ptr().cast();
        raw.data_length = data.len() as c_int;
        raw
    }

    fn raw_audio(data: &mut [f32]) -> MediaFrame {
        let mut raw = MediaFrame::empty();
        raw.codec = ffi::CODEC_FPA1;
        (raw.sample_rate, raw.channels, raw.samples) = (48000, 2, SAMPLES as c_int);
        raw.data = data.as_mut_ptr().cast();
        raw.data_length = std::mem::size_of_val(data) as c_int;
        raw
    }

    #[test]
    fn a_picture_that_lies_about_its_size_is_dropped() {
        let mut data = vec![0u8; 128 * 32];
        let good = raw_video(&mut data);
        assert!(unsafe { video(&good) }.is_some());

        let lies: [fn(&mut MediaFrame); 7] = [
            |raw| raw.height = 33,
            |raw| raw.height = -1,
            |raw| raw.width = 65,
            |raw| raw.width = i32::MAX,
            |raw| raw.stride = -128,
            |raw| raw.data_length = 0,
            |raw| raw.codec = 0,
        ];
        for (index, lie) in lies.iter().enumerate() {
            let mut raw = good;
            lie(&mut raw);
            assert!(unsafe { video(&raw) }.is_none(), "lie {index}");
        }
    }

    #[test]
    fn sound_that_lies_about_its_length_is_dropped() {
        let mut data = vec![0f32; 2 * SAMPLES];
        let good = raw_audio(&mut data);
        assert!(unsafe { audio(&good) }.is_some());

        let lies: [fn(&mut MediaFrame); 5] = [
            |raw| raw.channels = 33,
            |raw| raw.channels = 0,
            |raw| raw.samples = SAMPLES as c_int + 1,
            |raw| raw.samples = i32::MAX,
            |raw| raw.sample_rate = 0,
        ];
        for (index, lie) in lies.iter().enumerate() {
            let mut raw = good;
            lie(&mut raw);
            assert!(unsafe { audio(&raw) }.is_none(), "lie {index}");
        }
    }

    #[test]
    fn missing_format_details_get_the_header_s_defaults() {
        let mut data = vec![0u8; 128 * 32];
        let mut raw = raw_video(&mut data);
        (raw.fps_n, raw.fps_d) = (50, 0);

        let picture = picture(&raw).unwrap();

        assert_eq!(picture.fps, FALLBACK_FPS);
        assert_eq!(picture.matrix, Matrix::Bt601);
        assert_eq!(picture.alpha, Alpha::None);
    }
}
