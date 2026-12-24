//! The oscilloscope view: the sound wave over time, left above right.

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Color;
use ratatui::symbols::Marker;
use ratatui::widgets::Widget;
use ratatui::widgets::canvas::{Canvas, Painter, Shape};

use crate::audio::Frame;
use crate::history::History;
use crate::theme::Theme;

/// How much time fits on the screen, in milliseconds: one full wave at 40 Hz.
const WINDOW_MS: usize = 25;

/// How far the wave must swing past zero, relative to its peak, to count as a real
/// crossing. This ignores the small wiggles that high notes add around zero.
const TRIGGER_LEVEL: f32 = 0.25;
/// Waves with a swing this close to the largest one count as equally good triggers.
const SIMILAR_SWING: f32 = 0.9;
/// Below this peak (-80 dB) there is nothing worth triggering on.
const MIN_TRIGGER_PEAK: f32 = 1e-4;

#[derive(Default)]
pub struct Oscilloscope {
    /// The piece of audio on the screen.
    shown: Vec<Frame>,
}

impl Oscilloscope {
    /// Picks the newest audio to show, aligned so that a steady note stands still.
    pub fn update(&mut self, history: &History, sample_rate: u32) {
        let window = sample_rate as usize * WINDOW_MS / 1000;
        // Twice the window, to have room to move the start.
        let recent = history.latest(2 * window);
        let start = find_trigger(recent, window);

        self.shown.clear();
        self.shown
            .extend(recent[start..].iter().take(window).copied());
        self.shown.resize(window, [0.0; 2]);
    }

    /// Draws the waves, with the amplitude multiplied by `gain`.
    pub fn render(&self, theme: &Theme, gain: f32, area: Rect, buf: &mut Buffer) {
        let halves: [Rect; 2] =
            Layout::vertical([Constraint::Fill(1), Constraint::Fill(1)]).areas(area);
        let channels = [("L", theme.left), ("R", theme.right)];
        for (channel, (half, (name, color))) in halves.into_iter().zip(channels).enumerate() {
            if half.is_empty() {
                continue;
            }
            let wave = Wave {
                frames: &self.shown,
                channel,
                gain,
                color: color.into(),
                width: usize::from(half.width) * 2,
                height: usize::from(half.height) * 4,
            };
            Canvas::default()
                .marker(Marker::Braille)
                .paint(|canvas| canvas.draw(&wave))
                .render(half, buf);
            buf.set_string(half.x, half.y, name, theme.labels);
        }
    }
}

/// One channel's wave. Sizes are in Braille dots.
struct Wave<'a> {
    frames: &'a [Frame],
    channel: usize,
    gain: f32,
    color: Color,
    width: usize,
    height: usize,
}

impl Wave<'_> {
    fn row(&self, sample: f32) -> usize {
        let from_top = (1.0 - (sample * self.gain).clamp(-1.0, 1.0)) / 2.0;
        (from_top * (self.height - 1) as f32).round() as usize
    }
}

impl Shape for Wave<'_> {
    fn draw(&self, painter: &mut Painter) {
        let Some(last) = self.frames.len().checked_sub(1) else {
            return;
        };
        for x in 0..self.width {
            // Several samples share a column, so fill it from their lowest to their highest.
            // Including the next column's first sample joins the columns together.
            let start = x * self.frames.len() / self.width;
            let end = ((x + 1) * self.frames.len() / self.width).min(last);
            let (low, high) = self.frames[start..=end]
                .iter()
                .map(|frame| frame[self.channel])
                .fold((f32::MAX, f32::MIN), |(low, high), sample| {
                    (low.min(sample), high.max(sample))
                });
            for y in self.row(high)..=self.row(low) {
                painter.paint(x, y, self.color);
            }
        }
    }
}

/// Finds where to start drawing so that a repeating wave always looks the same.
///
/// Looks for the points where the wave rises through zero. A wave can do that several
/// times per cycle, so this takes the one with the largest swing from low to high, and
/// the newest of those. Without any, it returns the newest possible start.
fn find_trigger(frames: &[Frame], window: usize) -> usize {
    let newest_start = frames.len().saturating_sub(window);
    let peak_of = |signal: fn(&Frame) -> f32| {
        frames
            .iter()
            .map(|frame| signal(frame).abs())
            .fold(0.0, f32::max)
    };

    // Use both channels together, unless they cancel each other out.
    let both: fn(&Frame) -> f32 = |frame| (frame[0] + frame[1]) / 2.0;
    let left: fn(&Frame) -> f32 = |frame| frame[0];
    let signal = if peak_of(both) < peak_of(left) / 4.0 {
        left
    } else {
        both
    };

    let peak = peak_of(signal);
    if peak < MIN_TRIGGER_PEAK {
        return newest_start;
    }
    let level = peak * TRIGGER_LEVEL;

    let mut best = None;
    let mut best_swing = 0.0;
    // The lowest and highest points around the current crossing.
    let mut low = 0.0_f32;
    let mut high = 0.0_f32;
    let mut crossing = None;
    let mut previous = 0.0;
    for (index, sample) in frames.iter().map(signal).enumerate() {
        if sample < -level && high > 0.0 {
            // The wave went back down: a new cycle starts.
            (low, high, crossing) = (0.0, 0.0, None);
        }
        if high == 0.0 {
            low = low.min(sample);
            if low < -level && previous < 0.0 && sample >= 0.0 {
                crossing = Some(index);
            }
        }
        if let Some(start) = crossing
            && start <= newest_start
            && sample > level
            && sample > high
        {
            high = sample;
            if high - low >= best_swing * SIMILAR_SWING {
                best = Some(start);
                best_swing = best_swing.max(high - low);
            }
        }
        previous = sample;
    }
    best.unwrap_or(newest_start)
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;

    const RATE: u32 = 48_000;
    const WINDOW: usize = RATE as usize * WINDOW_MS / 1000;

    /// Two windows of a repeating wave, starting `offset` samples into it.
    fn frames(offset: usize, wave: impl Fn(f32) -> Frame) -> Vec<Frame> {
        (offset..offset + 2 * WINDOW)
            .map(|i| wave(i as f32 / RATE as f32))
            .collect()
    }

    /// Checks that the picture barely changes, whatever the moment it is taken.
    fn assert_stands_still(wave: impl Fn(f32) -> Frame) {
        let picture = |offset| {
            let frames = frames(offset, &wave);
            let start = find_trigger(&frames, WINDOW);
            assert!(start + WINDOW <= frames.len());
            frames[start..start + WINDOW].to_vec()
        };
        let first = picture(0);
        for offset in (0..4000).step_by(37) {
            let error = picture(offset)
                .iter()
                .zip(&first)
                .map(|(a, b)| (a[0] - b[0]).abs())
                .fold(0.0, f32::max);
            assert!(error < 0.12, "moved by {error} at offset {offset}");
        }
    }

    fn sine(frequency: f32, time: f32) -> f32 {
        (TAU * frequency * time).sin()
    }

    #[test]
    fn a_steady_note_stands_still() {
        for frequency in [50.0, 100.0, 440.0, 1000.0] {
            assert_stands_still(|t| [0.5 * sine(frequency, t); 2]);
        }
    }

    #[test]
    fn a_note_that_crosses_zero_many_times_stands_still() {
        assert_stands_still(|t| {
            [0.4 * sine(100.0, t) + 0.3 * sine(300.0, t + 0.001) + 0.1 * sine(1500.0, t); 2]
        });
    }

    #[test]
    fn channels_that_cancel_out_stand_still() {
        assert_stands_still(|t| [0.5 * sine(200.0, t), -0.5 * sine(200.0, t)]);
    }

    #[test]
    fn starts_at_a_rising_zero_crossing() {
        let frames = frames(123, |t| [0.5 * sine(440.0, t); 2]);
        let start = find_trigger(&frames, WINDOW);
        assert!(frames[start - 1][0] < 0.0 && frames[start][0] >= 0.0);
    }

    #[test]
    fn shows_the_newest_audio_without_a_trigger() {
        assert_eq!(find_trigger(&[[0.0; 2]; 2000], 500), 1500);
        assert_eq!(find_trigger(&[[0.5; 2]; 2000], 500), 1500);
        assert_eq!(find_trigger(&[[0.0; 2]; 100], 500), 0);
        assert_eq!(find_trigger(&[], 500), 0);
    }

    fn drawn(frames: Vec<Frame>, gain: f32) -> Vec<String> {
        let area = Rect::new(0, 0, 40, 10);
        let mut buf = Buffer::empty(area);
        Oscilloscope { shown: frames }.render(&Theme::default(), gain, area, &mut buf);
        area.rows()
            .map(|row| row.columns().map(|cell| buf[cell].symbol()).collect())
            .collect()
    }

    fn has_dots(line: &str) -> bool {
        line.chars().any(|c| ('\u{2801}'..='\u{28ff}').contains(&c))
    }

    #[test]
    fn silence_is_a_flat_line_in_each_half() {
        let lines = drawn(vec![[0.0; 2]; WINDOW], 1.0);
        let rows: Vec<usize> = (0..10).filter(|&row| has_dots(&lines[row])).collect();
        assert_eq!(rows, [2, 7]);
    }

    #[test]
    fn loud_waves_fill_the_height_and_gain_enlarges_quiet_ones() {
        let wave = |level: f32| frames(0, |t| [level * sine(80.0, t); 2]);
        let used = |lines: &[String]| lines.iter().filter(|line| has_dots(line)).count();
        assert_eq!(used(&drawn(wave(1.0), 1.0)), 10);
        assert!(used(&drawn(wave(0.1), 1.0)) < 5);
        assert_eq!(used(&drawn(wave(0.1), 10.0)), 10);
        // Too much gain is cut off at the edges instead of going outside.
        assert_eq!(used(&drawn(wave(1.0), 50.0)), 10);
    }
}
