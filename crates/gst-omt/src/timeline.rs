//! The sender's clock on the receiver's.

use crate::omt::Media;

/// How far the offset moves in one step: well below what an audio sink
/// takes for a gap (40 ms), and enough for any drift (1000 ppm).
const STEP_NS: i64 = 2_000_000;
/// Within this time at least one frame crosses the network without delay.
const WINDOW_NS: i64 = 2_000_000_000;
/// Further off than any network delay: the sender started over.
const RESTART_NS: i64 = 1_000_000_000;
/// Picture and sound closer than this count the same time; coding one of
/// them does not take longer.
const TOGETHER_NS: i64 = 500_000_000;

/// Maps the sender's timestamps to running time.
///
/// Picture and sound share a clock, so they stay in sync. A sender that
/// counts each from its own first frame gets one for each.
pub struct Timeline {
    /// How late a frame may come, in nanoseconds.
    latency: i64,
    clocks: [Option<Clock>; 2],
    /// Of picture and sound.
    streams: [Option<Stream>; 2],
}

/// `offset` is how much later than its timestamp a frame arrives that met
/// no delay. A frame earlier than expected lowers it at once; it rises when
/// every frame of a window came late:
///
/// ```text
///  timestamp   0    20    40    60          (sender, ms)
///  arrival   105   123   160   164          (receiver, ms)
///  delay     105   103   120   104   ──►  offset 103, the rest is jitter
/// ```
struct Clock {
    offset: i64,
    window_start: i64,
    /// The smallest lateness in this window.
    least_late: i64,
    /// Counts the jumps of `offset`.
    jumps: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stream {
    /// Index in `clocks`.
    clock: usize,
    /// The clock's jumps this stream knows of.
    jumps: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Flow {
    Continuous,
    /// The first frame of a stream, of a sender that started over, or after
    /// a jump.
    Fresh,
}

impl Timeline {
    pub fn new(latency: i64) -> Self {
        Self {
            latency,
            clocks: [None, None],
            streams: [None, None],
        }
    }

    /// The running time to show a frame at, all in nanoseconds.
    pub fn map(&mut self, media: Media, timestamp: i64, arrival: i64) -> (i64, Flow) {
        let (own, other) = match media {
            Media::Video => (0, 1),
            Media::Audio => (1, 0),
        };
        let delay = arrival.saturating_sub(timestamp);
        let before = self.streams[own];
        let fits = |stream: Option<Stream>, limit: i64| {
            let index = stream?.clock;
            let clock = self.clocks[index].as_ref()?;
            ((delay - clock.offset).abs() < limit).then_some(index)
        };

        let index = fits(before, RESTART_NS)
            .or_else(|| fits(self.streams[other], TOGETHER_NS))
            // The slot the other stream does not use.
            .unwrap_or_else(|| {
                let free = self.streams[other].map_or(0, |other| 1 - other.clock);
                self.clocks[free] = Some(Clock::start(delay, arrival, before));
                free
            });
        let clock = self.clocks[index].as_mut().expect("found or just made");
        clock.follow(delay, arrival, self.latency);

        let now = Stream {
            clock: index,
            jumps: clock.jumps,
        };
        self.streams[own] = Some(now);
        let flow = match before == Some(now) {
            true => Flow::Continuous,
            false => Flow::Fresh,
        };
        (timestamp + clock.offset, flow)
    }
}

impl Clock {
    /// `before`: what the stream followed until now, to differ from it.
    fn start(offset: i64, arrival: i64, before: Option<Stream>) -> Self {
        Self {
            offset,
            window_start: arrival,
            least_late: i64::MAX,
            jumps: before.map_or(0, |stream| stream.jumps.wrapping_add(1)),
        }
    }

    fn follow(&mut self, delay: i64, arrival: i64, latency: i64) {
        let late = delay - self.offset;
        if late < 0 {
            self.offset += late.max(-STEP_NS);
        }
        self.least_late = self.least_late.min(late);

        if arrival - self.window_start < WINDOW_NS {
            return;
        }
        if self.least_late > latency {
            // The way got longer: a sink would drop every frame until the
            // small steps were through.
            self.offset += self.least_late;
            self.jumps = self.jumps.wrapping_add(1);
        } else {
            self.offset += self.least_late.clamp(0, STEP_NS);
        }
        self.window_start = arrival;
        self.least_late = i64::MAX;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: i64 = 1_000_000;
    const FRAME: i64 = 20 * MS;
    const LATENCY: i64 = 40 * MS;

    #[test]
    fn network_jitter_does_not_reach_the_picture() {
        let mut timeline = Timeline::new(LATENCY);
        let jitter = [0, 7, 3, 12, 0, 9, 1, 15];
        let mut last = None;

        for frame in 0..1000 {
            let timestamp = frame * FRAME;
            let arrival = timestamp + 100 * MS + jitter[frame as usize % jitter.len()] * MS;
            let (time, _) = timeline.map(Media::Video, timestamp, arrival);

            if let Some(last) = last {
                assert_eq!(time - last, FRAME, "frame {frame}");
            }
            last = Some(time);
        }
    }

    #[test]
    fn a_late_first_frame_is_corrected_in_small_steps() {
        let mut timeline = Timeline::new(LATENCY);
        timeline.map(Media::Video, 0, 80 * MS);
        let mut last = 80 * MS;

        for frame in 1..100 {
            let (time, _) = timeline.map(Media::Video, frame * FRAME, frame * FRAME + 10 * MS);
            assert!((time - last - FRAME).abs() <= STEP_NS);
            last = time;
        }

        assert_eq!(last, 99 * FRAME + 10 * MS);
    }

    #[test]
    fn a_drifting_clock_is_followed() {
        const HOUR: i64 = 3600 * 50;

        for drift_ppm in [-200, 200] {
            let mut timeline = Timeline::new(LATENCY);

            for frame in 0..HOUR {
                let timestamp = frame * FRAME;
                let arrival = timestamp + timestamp / 1_000_000 * drift_ppm + 50 * MS;
                let (time, flow) = timeline.map(Media::Video, timestamp, arrival);

                assert!((time - arrival).abs() <= 2 * STEP_NS, "{drift_ppm} ppm");
                assert_eq!(flow == Flow::Fresh, frame == 0);
            }
        }
    }

    #[test]
    fn a_sender_that_starts_over_is_fresh() {
        let mut timeline = Timeline::new(LATENCY);
        timeline.map(Media::Video, 5_000 * MS, 10 * MS);

        assert_eq!(
            timeline.map(Media::Video, 0, 30 * MS),
            (30 * MS, Flow::Fresh)
        );
        assert_eq!(
            timeline.map(Media::Video, FRAME, 50 * MS),
            (50 * MS, Flow::Continuous)
        );
    }

    /// A sender that lets libomt count the time: picture and sound each
    /// from their own first frame.
    #[test]
    fn streams_that_started_apart_run_on_their_own() {
        for apart in [600 * MS, 3_000 * MS] {
            let mut timeline = Timeline::new(LATENCY);
            timeline.map(Media::Video, 0, 0);

            for frame in 0..500 {
                let arrival = apart + frame * FRAME;
                let picture = timeline.map(Media::Video, arrival, arrival);
                let sound = timeline.map(Media::Audio, frame * FRAME, arrival);

                assert_eq!(picture, (arrival, Flow::Continuous));
                assert_eq!(sound.0, arrival);
                assert_eq!(sound.1 == Flow::Fresh, frame == 0);
            }
        }
    }

    /// A detour in the network, for good: later than the latency covers,
    /// every frame would be dropped. One jump, for both streams.
    #[test]
    fn a_longer_way_is_followed_with_one_jump() {
        const LONGER: i64 = 110 * MS;
        let mut timeline = Timeline::new(LATENCY);
        let mut fresh = 0;

        for frame in 0..500 {
            let delay = if frame < 100 { 0 } else { LONGER };
            let timestamp = frame * FRAME;
            let arrival = timestamp + delay;

            for media in [Media::Video, Media::Audio] {
                let (time, flow) = timeline.map(media, timestamp, arrival);
                fresh += i32::from(flow == Flow::Fresh);
                // 2 s to be sure, and the window that ran already.
                if frame > 300 {
                    assert_eq!(time, arrival);
                }
            }
        }
        assert_eq!(fresh, 4, "the start and one jump, for two streams");
    }

    #[test]
    fn a_way_within_the_latency_is_followed_unheard() {
        let mut timeline = Timeline::new(LATENCY);
        timeline.map(Media::Video, 0, 0);

        for frame in 1..5_000 {
            let timestamp = frame * FRAME;
            let (_, flow) = timeline.map(Media::Video, timestamp, timestamp + 30 * MS);
            assert_eq!(flow, Flow::Continuous);
        }
    }
}
