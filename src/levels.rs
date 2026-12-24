//! Loudness measurements.

use std::fmt;

use crate::audio::Frame;

/// Anything quieter than this is shown as silence.
const FLOOR_DB: f32 = -90.0;

/// Peak and RMS level of one channel, as linear amplitude (1.0 is full scale).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Levels {
    pub peak: f32,
    pub rms: f32,
}

impl Levels {
    /// Measures the left and right channels of a block of audio.
    ///
    /// An empty block counts as silence.
    pub fn per_channel(frames: &[Frame]) -> [Self; 2] {
        [0, 1].map(|channel| Self::measure(frames.iter().map(|frame| frame[channel])))
    }

    fn measure(samples: impl ExactSizeIterator<Item = f32>) -> Self {
        let count = samples.len();
        if count == 0 {
            return Self::default();
        }
        let (peak, sum_of_squares) = samples.fold((0.0_f32, 0.0_f32), |(peak, sum), sample| {
            (peak.max(sample.abs()), sum + sample * sample)
        });
        Self {
            peak,
            rms: (sum_of_squares / count as f32).sqrt(),
        }
    }
}

impl fmt::Display for Levels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "peak {}  rms {}", Db(self.peak), Db(self.rms))
    }
}

/// Formats a linear amplitude as decibels, always with the same width.
struct Db(f32);

impl fmt::Display for Db {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let db = 20.0 * self.0.log10();
        if db < FLOOR_DB {
            write!(f, " -inf dB")
        } else {
            write!(f, "{db:5.1} dB")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_has_expected_peak_and_rms() {
        // One second of a 440 Hz sine at half amplitude, on the left only.
        let frames: Vec<Frame> = (0..48_000)
            .map(|i| {
                let phase = std::f32::consts::TAU * 440.0 * i as f32 / 48_000.0;
                [0.5 * phase.sin(), 0.0]
            })
            .collect();

        let [left, right] = Levels::per_channel(&frames);

        assert!((left.peak - 0.5).abs() < 1e-3, "{left:?}");
        assert!((left.rms - 0.5 / 2.0_f32.sqrt()).abs() < 1e-3, "{left:?}");
        assert_eq!(right, Levels::default());
    }

    #[test]
    fn peak_counts_negative_samples() {
        let [left, right] = Levels::per_channel(&[[-0.8, 0.1], [0.2, -0.3]]);
        assert_eq!(left.peak, 0.8);
        assert_eq!(right.peak, 0.3);
    }

    #[test]
    fn empty_block_is_silence() {
        assert_eq!(Levels::per_channel(&[]), [Levels::default(); 2]);
    }

    #[test]
    fn decibels_keep_a_constant_width() {
        assert_eq!(Db(1.0).to_string(), "  0.0 dB");
        assert_eq!(Db(0.1).to_string(), "-20.0 dB");
        assert_eq!(Db(0.0).to_string(), " -inf dB");
    }
}
