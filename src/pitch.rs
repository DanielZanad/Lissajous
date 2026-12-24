//! The frequency scale shared by the spectrum and the spectrogram.
//!
//! Frequencies are spread evenly by pitch and not by Hertz, as we hear them.

use std::ops::Range;

/// The frequencies at both ends of the scale, in Hz.
const MIN_FREQUENCY: f32 = 30.0;
const MAX_FREQUENCY: f32 = 18_000.0;

/// Frequencies to name along the scale, the most useful first.
pub const LABELS: [(f32, &str); 9] = [
    (100.0, "100"),
    (1000.0, "1k"),
    (10_000.0, "10k"),
    (300.0, "300"),
    (3000.0, "3k"),
    (50.0, "50"),
    (500.0, "500"),
    (5000.0, "5k"),
    (200.0, "200"),
];

/// Where a frequency is on the scale, from 0 (bass) to 1 (treble).
pub fn position(frequency: f32) -> f32 {
    (frequency / MIN_FREQUENCY).ln() / (MAX_FREQUENCY / MIN_FREQUENCY).ln()
}

/// The frequency at a position from 0 to 1.
fn frequency(position: f32) -> f32 {
    MIN_FREQUENCY * (MAX_FREQUENCY / MIN_FREQUENCY).powf(position)
}

/// One of several equal steps of the scale, which covers some analysed frequencies.
pub struct Band {
    /// The analysed frequencies inside the band. Can be empty for bass bands, which
    /// are narrower than the distance between two analysed frequencies.
    inside: Range<usize>,
    /// The centre of the band, counted in analysed frequencies.
    center: f32,
}

impl Band {
    /// Divides the scale into `count` bands, from bass to treble, for analysed
    /// frequencies that are `spacing` Hz apart.
    pub fn split_scale(count: u16, spacing: f32) -> impl DoubleEndedIterator<Item = Self> {
        let edge = move |index: u16| frequency(f32::from(index) / f32::from(count)) / spacing;
        (0..count).map(move |index| {
            let (start, end) = (edge(index), edge(index + 1));
            Self {
                inside: start.ceil() as usize..end.ceil() as usize,
                center: (start * end).sqrt(),
            }
        })
    }

    /// The highest level in the band. `levels` has one item per analysed frequency.
    pub fn highest<T>(&self, levels: &[T], db: impl Fn(&T) -> f32) -> Option<f32> {
        let last = levels.len().checked_sub(1)?;
        // The value between the two nearest frequencies fills empty bands smoothly.
        let center = self.center.min(last as f32);
        let below = db(&levels[center as usize]);
        let above = db(&levels[(center as usize + 1).min(last)]);
        let between = below + (above - below) * center.fract();

        let end = self.inside.end.min(levels.len());
        let start = self.inside.start.min(end);
        Some(levels[start..end].iter().map(db).fold(between, f32::max))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACING: f32 = 48_000.0 / 2048.0;

    #[test]
    fn position_and_frequency_are_opposites() {
        assert_eq!(position(MIN_FREQUENCY), 0.0);
        assert_eq!(position(MAX_FREQUENCY), 1.0);
        for (hertz, _) in LABELS {
            assert!((frequency(position(hertz)) / hertz - 1.0).abs() < 0.001);
        }
    }

    #[test]
    fn bands_cover_every_frequency_once() {
        for count in [1, 7, 30, 130] {
            let bands: Vec<Band> = Band::split_scale(count, SPACING).collect();
            assert_eq!(bands.len(), usize::from(count));
            assert_eq!(bands[0].inside.start, 2);
            assert_eq!(bands.last().unwrap().inside.end, 768);
            for pair in bands.windows(2) {
                assert_eq!(pair[0].inside.end, pair[1].inside.start);
            }
        }
    }

    #[test]
    fn missing_levels_are_not_a_problem() {
        for band in Band::split_scale(50, SPACING) {
            assert_eq!(band.highest(&[], |&db: &f32| db), None);
            assert_eq!(band.highest(&[-5.0; 3], |&db| db), Some(-5.0));
        }
    }
}
