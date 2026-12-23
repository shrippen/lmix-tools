//! OMT's formats and GStreamer's.

use crate::omt::{
    Alpha, Audio, Matrix, Picture, Pixels, Scan, MAX_CHANNELS, MAX_HEIGHT, MAX_WIDTH, MIN_SIDE,
};
use gstreamer as gst;
use gstreamer_audio as gst_audio;
use gstreamer_video as gst_video;
use std::sync::LazyLock;

const MAX_SIDE: i32 = 16384;
const MAX_FPS: i32 = 240;

/// The closest pixel aspect ratios in use; a float ratio turned into a
/// fraction directly gives numbers like 1000003/1000000.
const PIXEL_ASPECTS: [(i32, i32); 12] = [
    (1, 1),
    (4, 3),
    (3, 4),
    (3, 2),
    (12, 11),
    (16, 11),
    (10, 11),
    (40, 33),
    (16, 15),
    (64, 45),
    (8, 9),
    (32, 27),
];
/// Two aspect ratios closer than this are the same.
const ASPECT_TOLERANCE: f64 = 0.01;

/// What `omtsink` takes. libomt reads more, all of it planar; videoconvert
/// does that better in front of the sink.
pub static SEND_VIDEO: LazyLock<gst::Caps> = LazyLock::new(|| {
    use gst_video::VideoFormat::{Bgra, Bgrx, Uyvy, Yuy2};
    const EVEN: i32 = 2;

    gst_video::VideoCapsBuilder::new()
        .format_list([Uyvy, Yuy2, Bgra, Bgrx])
        .field("width", gst::IntRange::with_step(MIN_SIDE, MAX_WIDTH, EVEN))
        .height_range(MIN_SIDE..=MAX_HEIGHT)
        .framerate_range(gst::Fraction::new(1, 1)..=gst::Fraction::new(MAX_FPS, 1))
        .build()
});

/// What `omtsrc` gives: UYVY, or BGRA when the picture has alpha.
pub static RECEIVE_VIDEO: LazyLock<gst::Caps> = LazyLock::new(|| {
    use gst_video::VideoFormat::{Bgra, Uyvy};
    gst_video::VideoCapsBuilder::new()
        .format_list([Uyvy, Bgra])
        .width_range(1..=MAX_SIDE)
        .height_range(1..=MAX_SIDE)
        .build()
});

pub static AUDIO: LazyLock<gst::Caps> = LazyLock::new(|| {
    gst_audio::AudioCapsBuilder::new_interleaved()
        .format(gst_audio::AUDIO_FORMAT_F32)
        .channels_range(1..=MAX_CHANNELS as i32)
        .build()
});

/// GStreamer's description of a received picture.
pub fn video_info(picture: &Picture) -> Option<gst_video::VideoInfo> {
    let format = match picture.pixels {
        Pixels::Uyvy => gst_video::VideoFormat::Uyvy,
        Pixels::Yuy2 => gst_video::VideoFormat::Yuy2,
        Pixels::Bgra => gst_video::VideoFormat::Bgra,
    };
    let mut flags = gst_video::VideoFlags::empty();
    if picture.alpha == Alpha::Premultiplied {
        flags |= gst_video::VideoFlags::PREMULTIPLIED_ALPHA;
    }

    let mut builder =
        gst_video::VideoInfo::builder(format, picture.width as u32, picture.height as u32)
            .fps(gst::Fraction::new(picture.fps.0, picture.fps.1))
            .par(pixel_aspect(picture))
            .flags(flags)
            .interlace_mode(match picture.scan {
                Scan::Progressive => gst_video::VideoInterlaceMode::Progressive,
                Scan::Interlaced => gst_video::VideoInterlaceMode::Interleaved,
            });

    // RGB keeps GStreamer's own colorimetry: libomt has converted already.
    let colorimetry = match picture.matrix {
        Matrix::Bt601 => "bt601",
        Matrix::Bt709 => "bt709",
    };
    let parsed = colorimetry.parse::<gst_video::VideoColorimetry>().ok();
    if picture.pixels != Pixels::Bgra {
        builder = builder.colorimetry_if_some(parsed.as_ref());
    }

    builder.build().ok()
}

fn pixel_aspect(picture: &Picture) -> gst::Fraction {
    let square = f64::from(picture.width) / f64::from(picture.height);
    let wanted = f64::from(picture.aspect) / square;

    let (n, d) = PIXEL_ASPECTS
        .into_iter()
        .find(|(n, d)| (f64::from(*n) / f64::from(*d) - wanted).abs() < ASPECT_TOLERANCE)
        .unwrap_or((1, 1));
    gst::Fraction::new(n, d)
}

/// OMT's description of a picture to send. `None` for a format outside
/// `SEND_VIDEO`.
pub fn picture(info: &gst_video::VideoInfo) -> Option<Picture> {
    let pixels = match info.format() {
        gst_video::VideoFormat::Uyvy => Pixels::Uyvy,
        gst_video::VideoFormat::Yuy2 => Pixels::Yuy2,
        gst_video::VideoFormat::Bgra | gst_video::VideoFormat::Bgrx => Pixels::Bgra,
        _ => return None,
    };
    let premultiplied = info
        .flags()
        .contains(gst_video::VideoFlags::PREMULTIPLIED_ALPHA);
    let alpha = match (info.has_alpha(), premultiplied) {
        (false, _) => Alpha::None,
        (true, false) => Alpha::Straight,
        (true, true) => Alpha::Premultiplied,
    };
    let sd = gst_video::VideoColorMatrix::Bt601;
    let par = info.par();

    Some(Picture {
        pixels,
        width: info.width() as i32,
        height: info.height() as i32,
        stride: info.stride()[0],
        fps: (info.fps().numer(), info.fps().denom()),
        aspect: (f64::from(info.width()) * f64::from(par.numer())
            / (f64::from(info.height()) * f64::from(par.denom()))) as f32,
        scan: if info.is_interlaced() {
            Scan::Interlaced
        } else {
            Scan::Progressive
        },
        alpha,
        matrix: matrix(info, sd),
    })
}

/// RGB has no matrix of its own; libomt then encodes by the usual rule.
fn matrix(info: &gst_video::VideoInfo, sd: gst_video::VideoColorMatrix) -> Matrix {
    const HD_HEIGHT: u32 = 720;

    let is_sd = if info.is_rgb() {
        info.height() < HD_HEIGHT
    } else {
        info.colorimetry().matrix() == sd
    };
    if is_sd {
        Matrix::Bt601
    } else {
        Matrix::Bt709
    }
}

pub fn audio_info(audio: &Audio) -> Option<gst_audio::AudioInfo> {
    // More than two channels carry no positions: OMT names none.
    gst_audio::AudioInfo::builder(
        gst_audio::AUDIO_FORMAT_F32,
        audio.rate as u32,
        audio.channels as u32,
    )
    .build()
    .ok()
}

/// Channel after channel → sample after sample.
pub fn interleave(planes: &[f32], channels: usize, out: &mut [f32]) {
    let samples = planes.len() / channels;

    for (channel, plane) in planes.chunks_exact(samples).enumerate() {
        for (sample, value) in plane.iter().enumerate() {
            out[sample * channels + channel] = *value;
        }
    }
}

/// Sample after sample → channel after channel.
pub fn deinterleave(frames: &[f32], channels: usize, out: &mut Vec<f32>) {
    out.clear();
    for channel in 0..channels {
        out.extend(frames.iter().skip(channel).step_by(channels));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn there_and_back(caps: &str) {
        gst::init().unwrap();
        let caps: gst::Caps = caps.parse().unwrap();
        let info = gst_video::VideoInfo::from_caps(&caps).unwrap();

        let back = video_info(&picture(&info).unwrap()).unwrap();

        assert_eq!(back.format(), info.format(), "{caps}");
        assert_eq!(back.fps(), info.fps(), "{caps}");
        assert_eq!(back.par(), info.par(), "{caps}");
        assert_eq!(back.interlace_mode(), info.interlace_mode(), "{caps}");
        assert_eq!(back.flags(), info.flags(), "{caps}");
        assert_eq!(back.colorimetry(), info.colorimetry(), "{caps}");
    }

    #[test]
    fn a_format_survives_the_way_there_and_back() {
        there_and_back("video/x-raw,format=UYVY,width=1920,height=1080,framerate=50/1");
        there_and_back("video/x-raw,format=UYVY,width=1920,height=1080,framerate=30000/1001,interlace-mode=interleaved");
        there_and_back(
            "video/x-raw,format=UYVY,width=720,height=576,framerate=25/1,pixel-aspect-ratio=16/11",
        );
        for par in ["8/9", "32/27"] {
            there_and_back(&format!(
                "video/x-raw,format=UYVY,width=720,height=480,framerate=30000/1001,pixel-aspect-ratio={par}"
            ));
        }
        there_and_back("video/x-raw,format=BGRA,width=1280,height=720,framerate=60/1");
    }

    /// libomt drops any other picture without a word.
    #[test]
    fn only_pictures_the_codec_takes_are_accepted() {
        gst::init().unwrap();
        let taken = |width: i32, height: i32| {
            let caps = gst::Caps::builder("video/x-raw")
                .field("format", "BGRA")
                .field("width", width)
                .field("height", height)
                .field("framerate", gst::Fraction::new(25, 1))
                .build();
            SEND_VIDEO.can_intersect(&caps)
        };
        assert!(taken(640, 360) && taken(640, 361) && taken(7680, 4320));
        assert!(!taken(641, 360) && !taken(7682, 4320) && !taken(3840, 4322));
    }

    #[test]
    fn channels_survive_the_way_there_and_back() {
        let frames = [1.0, 10.0, 100.0, 2.0, 20.0, 200.0];
        let mut planes = Vec::new();
        deinterleave(&frames, 3, &mut planes);
        assert_eq!(planes, [1.0, 2.0, 10.0, 20.0, 100.0, 200.0]);

        let mut back = [0.0; 6];
        interleave(&planes, 3, &mut back);
        assert_eq!(back, frames);
    }
}
