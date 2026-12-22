//! The sender's clock on the receiver's.

/// How far the offset moves in one step: well below what an audio sink
/// takes for a gap (40 ms), and enough for any drift (1000 ppm).
const STEP_NS: i64 = 2_000_000;
/// Within this time at least one frame crosses the network without delay.
const WINDOW_NS: i64 = 2_000_000_000;
/// Further off than any network delay: the sender started over.
const RESTART_NS: i64 = 1_000_000_000;

/// Maps the sender's timestamps to running time. One for picture and sound
/// together, so they stay in sync.
///
/// `offset` is how much later than its timestamp a frame arrives that met
/// no delay. A frame earlier than expected lowers it at once; it rises when
/// every frame of a window came late:
///
/// ```text
///  timestamp   0    20    40    60          (sender, ms)
///  arrival   105   123   160   164          (receiver, ms)
///  delay     105   103   120   104   ──►  offset 103, the rest is jitter
/// ```
#[derive(Default)]
pub struct Timeline {
    state: Option<State>,
}

struct State {
    offset: i64,
    window_start: i64,
    /// The smallest lateness in this window.
    least_late: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Flow {
    Continuous,
    /// The first frame, or the first of a sender that started over.
    Fresh,
}

impl Timeline {
    /// The running time to show a frame at, all in nanoseconds.
    pub fn map(&mut self, timestamp: i64, arrival: i64) -> (i64, Flow) {
        let delay = arrival.saturating_sub(timestamp);

        let state = match &mut self.state {
            Some(state) if (delay - state.offset).abs() < RESTART_NS => state,
            _ => {
                self.state = Some(State {
                    offset: delay,
                    window_start: arrival,
                    least_late: i64::MAX,
                });
                return (arrival, Flow::Fresh);
            }
        };

        let late = delay - state.offset;
        if late < 0 {
            state.offset += late.max(-STEP_NS);
        }
        state.least_late = state.least_late.min(late);

        if arrival - state.window_start >= WINDOW_NS {
            state.offset += state.least_late.clamp(0, STEP_NS);
            state.window_start = arrival;
            state.least_late = i64::MAX;
        }

        (timestamp + state.offset, Flow::Continuous)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: i64 = 1_000_000;
    const FRAME: i64 = 20 * MS;

    #[test]
    fn network_jitter_does_not_reach_the_picture() {
        let mut timeline = Timeline::default();
        let jitter = [0, 7, 3, 12, 0, 9, 1, 15];
        let mut last = None;

        for frame in 0..1000 {
            let timestamp = frame * FRAME;
            let arrival = timestamp + 100 * MS + jitter[frame as usize % jitter.len()] * MS;
            let (time, _) = timeline.map(timestamp, arrival);

            if let Some(last) = last {
                assert_eq!(time - last, FRAME, "frame {frame}");
            }
            last = Some(time);
        }
    }

    #[test]
    fn a_late_first_frame_is_corrected_in_small_steps() {
        let mut timeline = Timeline::default();
        timeline.map(0, 80 * MS);
        let mut last = 80 * MS;

        for frame in 1..100 {
            let (time, _) = timeline.map(frame * FRAME, frame * FRAME + 10 * MS);
            assert!((time - last - FRAME).abs() <= STEP_NS);
            last = time;
        }

        assert_eq!(last, 99 * FRAME + 10 * MS);
    }

    #[test]
    fn a_drifting_clock_is_followed() {
        const HOUR: i64 = 3600 * 50;

        for drift_ppm in [-200, 200] {
            let mut timeline = Timeline::default();

            for frame in 0..HOUR {
                let timestamp = frame * FRAME;
                let arrival = timestamp + timestamp / 1_000_000 * drift_ppm + 50 * MS;
                let (time, flow) = timeline.map(timestamp, arrival);

                assert!((time - arrival).abs() <= 2 * STEP_NS, "{drift_ppm} ppm");
                assert_eq!(flow == Flow::Fresh, frame == 0);
            }
        }
    }

    #[test]
    fn a_sender_that_starts_over_is_fresh() {
        let mut timeline = Timeline::default();
        timeline.map(5_000 * MS, 10 * MS);

        assert_eq!(timeline.map(0, 30 * MS), (30 * MS, Flow::Fresh));
        assert_eq!(timeline.map(FRAME, 50 * MS), (50 * MS, Flow::Continuous));
    }
}
