//! The test tone: a sine on every channel, or pips that count the channel.

/// Hz. Fits every usual sample rate with whole periods per second.
const FREQUENCY: u64 = 1000;

/// One pip and the silence after it, in thousandths of a second.
const PIP_MS: u64 = 80;
const PIP_STEP_MS: u64 = 160;
/// Silence before the next channel.
const PAUSE_MS: u64 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// The same sine on all channels, for levels.
    Steady,
    /// One channel after the other, with as many pips as its number: a
    /// swapped channel is heard.
    Pips,
}

pub struct Generator {
    pub tone: Tone,
    /// Peak of the sine, 1.0 is full scale.
    pub peak: f32,
    pub rate: u32,
    pub channels: usize,
}

impl Generator {
    /// Fills interleaved samples; `first` counts the samples per channel
    /// since the start.
    pub fn fill(&self, first: u64, samples: &mut [f32]) {
        for (index, all) in samples.chunks_exact_mut(self.channels).enumerate() {
            let at = first + index as u64;
            let value = self.sine(at);

            match self.tone {
                Tone::Steady => all.fill(value),
                Tone::Pips => {
                    all.fill(0.0);
                    if let Some(channel) = self.pip(at) {
                        all[channel] = value;
                    }
                }
            }
        }
    }

    fn sine(&self, at: u64) -> f32 {
        // Whole seconds are whole periods; the rest stays exact in f64.
        let rate = u64::from(self.rate);
        let periods = ((at % rate) * FREQUENCY) as f64 / rate as f64;
        (periods.fract() * std::f64::consts::TAU).sin() as f32 * self.peak
    }

    /// The channel that sounds at this sample.
    fn pip(&self, at: u64) -> Option<usize> {
        let turn = |channel: usize| (channel as u64 + 1) * PIP_STEP_MS + PAUSE_MS;
        let round: u64 = (0..self.channels).map(turn).sum();
        let mut ms = at * 1000 / u64::from(self.rate) % round;

        for channel in 0..self.channels {
            if ms < turn(channel) {
                let pips = (channel as u64 + 1) * PIP_STEP_MS;
                return (ms < pips && ms % PIP_STEP_MS < PIP_MS).then_some(channel);
            }
            ms -= turn(channel);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn seconds(tone: Tone, channels: usize, seconds: usize) -> Vec<f32> {
        let generator = Generator {
            tone,
            peak: 0.1,
            rate: RATE,
            channels,
        };
        let mut samples = vec![0.0; RATE as usize * seconds * channels];
        // In blocks, as the pipeline asks for them.
        for (index, block) in samples.chunks_mut(441 * channels).enumerate() {
            generator.fill(index as u64 * 441, block);
        }
        samples
    }

    #[test]
    fn the_steady_tone_is_1_khz_at_its_level_on_all_channels() {
        let samples = seconds(Tone::Steady, 2, 1);
        let left: Vec<_> = samples.iter().step_by(2).copied().collect();
        let right: Vec<_> = samples.iter().skip(1).step_by(2).copied().collect();
        assert_eq!(left, right);

        let rises = left
            .windows(2)
            .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
            .count();
        let peak = left.iter().copied().fold(0.0, f32::max);
        assert_eq!(rises, 1000);
        assert!((peak - 0.1).abs() < 1e-4, "{peak}");
    }

    #[test]
    fn every_channel_counts_itself_and_no_two_sound_together() {
        let channels = 4;
        let samples = seconds(Tone::Pips, channels, 4);
        let mut starts = vec![0; channels];
        let mut quiet = vec![usize::MAX / 2; channels];

        for all in samples.chunks(channels) {
            assert!(all.iter().filter(|value| **value != 0.0).count() <= 1);
            for (channel, value) in all.iter().enumerate() {
                if value.abs() > 1e-6 {
                    // More than a zero crossing of the sine.
                    starts[channel] += usize::from(quiet[channel] > 100);
                    quiet[channel] = 0;
                } else {
                    quiet[channel] += 1;
                }
            }
        }

        // One round of four channels takes 4 * 0.6 + 10 * 0.16 s = 4 s.
        assert_eq!(starts, [1, 2, 3, 4]);
    }
}
