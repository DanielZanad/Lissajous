//! Loudness measurements.

use crate::audio::Frame;

/// The quietest level we tell apart. Anything below it counts as silence.
pub const SILENCE_DB: f32 = -90.0;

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

/// Converts a linear amplitude to decibels, never below [`SILENCE_DB`].
pub fn to_db(amplitude: f32) -> f32 {
    (20.0 * amplitude.log10()).max(SILENCE_DB)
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
    fn converts_to_decibels() {
        assert_eq!(to_db(1.0), 0.0);
        assert!((to_db(0.1) + 20.0).abs() < 1e-3);
        assert_eq!(to_db(0.0), SILENCE_DB);
    }
}
