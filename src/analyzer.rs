//! Splits sound into its frequencies.

use std::f32::consts::TAU;
use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};

use crate::audio::Frame;

/// How much sound is analysed at once by default, at least. This gives 2048 samples at 48 kHz.
///
/// More time separates low notes better, but reacts more slowly.
const MIN_BLOCK_SECONDS: f32 = 0.04;

pub struct Analyzer {
    fft: Arc<dyn RealToComplex<f32>>,
    /// Fades the block in and out. Without this, its hard edges would add
    /// frequencies that aren't in the sound.
    window: Vec<f32>,
    /// Makes a sine wave at full scale come out as 1.0.
    scale: f32,
    /// Hertz between one frequency and the next.
    spacing: f32,
    amplitudes: Vec<f32>,

    // Working memory, kept to avoid allocating on every frame.
    input: Vec<f32>,
    output: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
}

impl Analyzer {
    /// Analyses `size` frames at once, or as many as fit the sample rate.
    pub fn new(sample_rate: u32, size: Option<usize>) -> Self {
        let size = size.unwrap_or_else(|| {
            ((sample_rate as f32 * MIN_BLOCK_SECONDS) as usize)
                .max(2)
                .next_power_of_two()
        });
        let fft = RealFftPlanner::new().plan_fft_forward(size);
        let window: Vec<f32> = (0..size)
            .map(|i| 0.5 - 0.5 * (TAU * i as f32 / size as f32).cos())
            .collect();
        Self {
            scale: 2.0 / window.iter().sum::<f32>(),
            spacing: sample_rate as f32 / size as f32,
            window,
            input: fft.make_input_vec(),
            output: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            amplitudes: vec![0.0; fft.complex_len()],
            fft,
        }
    }

    /// How many frames are analysed at once.
    pub fn block_size(&self) -> usize {
        self.window.len()
    }

    /// Hertz between one amplitude and the next.
    pub fn spacing(&self) -> f32 {
        self.spacing
    }

    /// Measures how strong each frequency is, starting at 0 Hz.
    ///
    /// Expects up to [`Self::block_size`] frames. Anything missing counts as silence.
    pub fn analyze(&mut self, frames: &[Frame]) -> &[f32] {
        self.amplitudes.fill(0.0);
        for channel in 0..2 {
            self.add_power_of(channel, frames);
        }
        for amplitude in &mut self.amplitudes {
            *amplitude = amplitude.sqrt() * self.scale;
        }
        &self.amplitudes
    }

    /// Adds half of a channel's power, so that both together make the average.
    ///
    /// The channels are analysed separately because mixing them first would lose
    /// sounds that are opposite in the left and right channels.
    fn add_power_of(&mut self, channel: usize, frames: &[Frame]) {
        let missing = self.input.len().saturating_sub(frames.len());
        self.input[..missing].fill(0.0);
        for ((input, window), frame) in self
            .input
            .iter_mut()
            .zip(&self.window)
            .skip(missing)
            .zip(frames)
        {
            *input = frame[channel] * window;
        }
        self.fft
            .process_with_scratch(&mut self.input, &mut self.output, &mut self.scratch)
            .expect("the buffers were made for this FFT");
        for (power, value) in self.amplitudes.iter_mut().zip(&self.output) {
            *power += value.norm_sqr() / 2.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn strongest(amplitudes: &[f32]) -> (usize, f32) {
        amplitudes
            .iter()
            .copied()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
    }

    fn tone(frequency: f32, left: f32, right: f32) -> Vec<Frame> {
        (0..2048)
            .map(|i| {
                let sample = (TAU * frequency * i as f32 / RATE as f32).sin();
                [left * sample, right * sample]
            })
            .collect()
    }

    #[test]
    fn block_size_follows_the_sample_rate() {
        for (rate, size) in [(44_100, 2048), (48_000, 2048), (96_000, 4096), (8000, 512)] {
            assert_eq!(Analyzer::new(rate, None).block_size(), size);
        }
        assert_eq!(Analyzer::new(RATE, Some(8192)).block_size(), 8192);
    }

    #[test]
    fn finds_the_frequency_and_level_of_a_tone() {
        let mut analyzer = Analyzer::new(RATE, None);
        for index in [10, 43, 500] {
            let frequency = index as f32 * analyzer.spacing();
            let (found, amplitude) = strongest(analyzer.analyze(&tone(frequency, 0.5, 0.5)));
            assert_eq!(found, index);
            assert!((amplitude - 0.5).abs() < 0.001, "{amplitude}");
        }
    }

    #[test]
    fn a_tone_does_not_spill_far() {
        let mut analyzer = Analyzer::new(RATE, None);
        // Halfway between two frequencies, the worst case.
        let amplitudes = analyzer.analyze(&tone(100.5 * 48_000.0 / 2048.0, 1.0, 1.0));
        assert!(strongest(amplitudes).1 > 0.8);
        assert!(
            amplitudes[..90]
                .iter()
                .chain(&amplitudes[111..])
                .all(|&a| a < 0.002)
        );
    }

    #[test]
    fn opposite_channels_do_not_cancel_out() {
        let mut analyzer = Analyzer::new(RATE, None);
        let frequency = 50.0 * analyzer.spacing();
        let (_, amplitude) = strongest(analyzer.analyze(&tone(frequency, 0.5, -0.5)));
        assert!((amplitude - 0.5).abs() < 0.001);
    }

    #[test]
    fn missing_audio_is_silence() {
        let mut analyzer = Analyzer::new(RATE, None);
        analyzer.analyze(&tone(1000.0, 1.0, 1.0));
        assert!(analyzer.analyze(&[]).iter().all(|&a| a == 0.0));
        assert!(strongest(analyzer.analyze(&tone(1000.0, 1.0, 1.0)[..1000])).1 > 0.1);
    }
}
