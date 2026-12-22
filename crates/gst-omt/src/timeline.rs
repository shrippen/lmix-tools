//! The sender's clock on the receiver's.

use crate::omt::Media;

/// How far the offset moves in one step: well below what an audio sink
/// takes for a gap (40 ms), and enough for any drift (1000 ppm).
const STEP_NS: i64 = 2_000_000;
/// Within this time at least one frame crosses the network without delay.
const WINDOW_NS: i64 = 2_000_000_000;
/// Further off than any network delay: the sender started over.
const RESTART_NS: i64 = 1_000_000_000;
/// Later than the latency, or this much: too late. Below it the small steps
/// are quick enough.
const LATE_NS: i64 = 10_000_000;

/// Maps the sender's timestamps to running time.
///
/// Picture and sound share a clock, so they stay in sync. A sender that
/// counts each from its own first frame gets one for each: whichever stream
/// does not fit the other's clock, from the start or for a whole window.
pub struct Timeline {
    /// How late a frame may come, in nanoseconds.
    limit: i64,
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
    window: Window,
}

struct Stream {
    /// Index in `clocks`.
    clock: usize,
    window: Window,
}

/// The smallest lateness within `WINDOW_NS`: what is no jitter.
struct Window {
    start: i64,
    least_late: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Flow {
    Continuous,
    /// The first frame of a stream, or the first on another clock.
    Fresh,
}

impl Timeline {
    pub fn new(latency: i64) -> Self {
        Self {
            limit: latency.max(LATE_NS),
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

        let flow = match self.keeps(own, delay, arrival) {
            true => Flow::Continuous,
            false => {
                let clock = self.choose(other, delay, arrival);
                let window = Window::new(arrival);
                self.streams[own] = Some(Stream { clock, window });
                Flow::Fresh
            }
        };

        let index = self.streams[own].as_ref().map_or(0, |stream| stream.clock);
        let clock = self.clocks[index].as_mut().expect("a stream has one");
        clock.follow(delay, arrival);
        (timestamp + clock.offset, flow)
    }

    /// Does the stream still fit its clock? Not if the sender started over,
    /// nor if every frame of a window came too late: a sink would drop them
    /// all until the small steps were through.
    fn keeps(&mut self, own: usize, delay: i64, arrival: i64) -> bool {
        let Some(stream) = self.streams[own].as_mut() else {
            return false;
        };
        let Some(clock) = &self.clocks[stream.clock] else {
            return false;
        };
        let late = delay - clock.offset;
        let least = stream.window.add(late, arrival);
        late.abs() < RESTART_NS && least.is_none_or(|least| least <= self.limit)
    }

    /// The other stream's clock if it fits, else a new one in the slot that
    /// the other does not use.
    fn choose(&mut self, other: usize, delay: i64, arrival: i64) -> usize {
        let theirs = self.streams[other].as_ref().map(|stream| stream.clock);
        if let Some(index) = theirs {
            let clock = self.clocks[index].as_ref();
            if clock.is_some_and(|clock| (delay - clock.offset).abs() <= self.limit) {
                return index;
            }
        }

        let free = theirs.map_or(0, |theirs| 1 - theirs);
        self.clocks[free] = Some(Clock {
            offset: delay,
            window: Window::new(arrival),
        });
        free
    }
}

impl Clock {
    fn follow(&mut self, delay: i64, arrival: i64) {
        let late = delay - self.offset;
        if late < 0 {
            self.offset += late.max(-STEP_NS);
        }
        if let Some(least) = self.window.add(late, arrival) {
            self.offset += least.clamp(0, STEP_NS);
        }
    }
}

impl Window {
    fn new(start: i64) -> Self {
        Self {
            start,
            least_late: i64::MAX,
        }
    }

    /// The smallest lateness, once a window is full.
    fn add(&mut self, late: i64, arrival: i64) -> Option<i64> {
        self.least_late = self.least_late.min(late);
        if arrival - self.start < WINDOW_NS {
            return None;
        }
        let least = self.least_late;
        *self = Self::new(arrival);
        Some(least)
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
        for apart in [100 * MS, 200 * MS, 450 * MS, 3_000 * MS] {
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

    #[test]
    fn sound_may_start_first() {
        for apart in [100 * MS, 450 * MS] {
            let mut timeline = Timeline::new(LATENCY);
            timeline.map(Media::Audio, 0, 0);

            for frame in 0..500 {
                let arrival = apart + frame * FRAME;
                assert_eq!(timeline.map(Media::Audio, arrival, arrival).0, arrival);
                assert_eq!(
                    timeline.map(Media::Video, frame * FRAME, arrival).0,
                    arrival
                );
            }
        }
    }

    /// Only its first frame came with the picture's delay: the sound must
    /// not stay behind for good.
    #[test]
    fn a_stream_that_proves_late_leaves_the_common_clock() {
        const LATE: i64 = 150 * MS;
        let mut timeline = Timeline::new(LATENCY);
        timeline.map(Media::Video, 0, 0);
        timeline.map(Media::Audio, 0, 0);

        for frame in 1..500 {
            let timestamp = frame * FRAME;
            let picture = timeline.map(Media::Video, timestamp, timestamp);
            let sound = timeline.map(Media::Audio, timestamp, timestamp + LATE);

            assert_eq!(picture, (timestamp, Flow::Continuous));
            if frame > 200 {
                assert_eq!(sound, (timestamp + LATE, Flow::Continuous));
            }
        }
    }

    #[test]
    fn without_latency_a_little_lateness_is_no_jump() {
        let mut timeline = Timeline::new(0);
        timeline.map(Media::Video, 0, 0);

        for frame in 1..3_000 {
            let timestamp = frame * FRAME;
            let arrival = timestamp + timestamp / 10_000 + frame % 7 * MS / 5;
            let (_, flow) = timeline.map(Media::Video, timestamp, arrival);
            assert_eq!(flow, Flow::Continuous, "frame {frame}");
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
