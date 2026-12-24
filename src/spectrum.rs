//! The spectrum view: how strong each frequency is, from bass to treble.

use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Color;

use crate::levels::{SILENCE_DB, to_db};

/// The frequencies from the left to the right edge, in Hz.
const MIN_FREQUENCY: f32 = 30.0;
const MAX_FREQUENCY: f32 = 18_000.0;
/// The level at the bottom of the bars. The top is 0 dB.
const MIN_DB: f32 = -80.0;

/// Time constant for rising bars, in seconds. Short, so that beats stay sharp.
const RISE: f32 = 0.02;
/// How fast bars fall, in dB per second.
const FALL: f32 = 45.0;
const PEAK_HOLD: f32 = 0.6;
const PEAK_FALL: f32 = 30.0;

/// Frequencies to name below the bars, the most useful first.
const LABELS: [(f32, &str); 9] = [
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

/// Partly filled cells, from empty to full in steps of one eighth.
const EIGHTHS: [&str; 9] = [" ", "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];

const BOTTOM_COLOR: [f32; 3] = [70.0, 130.0, 240.0];
const TOP_COLOR: [f32; 3] = [250.0, 120.0, 190.0];

#[derive(Default)]
pub struct Spectrum {
    /// One for each analysed frequency, evenly spaced from 0 Hz.
    ///
    /// The movement is stored here and not per bar, because the number of bars
    /// changes with the window size.
    levels: Vec<Level>,
    spacing: f32,
}

/// The displayed level of one frequency, animated over time.
#[derive(Clone, Copy)]
struct Level {
    db: f32,
    peak_db: f32,
    /// Seconds since the peak was reached.
    peak_age: f32,
}

impl Default for Level {
    fn default() -> Self {
        Self {
            db: SILENCE_DB,
            peak_db: SILENCE_DB,
            peak_age: 0.0,
        }
    }
}

impl Level {
    fn update(&mut self, target_db: f32, seconds: f32) {
        if target_db > self.db {
            self.db += (target_db - self.db) * (1.0 - (-seconds / RISE).exp());
        } else {
            self.db = target_db.max(self.db - FALL * seconds);
        }

        self.peak_age += seconds;
        if self.db >= self.peak_db {
            self.peak_db = self.db;
            self.peak_age = 0.0;
        } else if self.peak_age > PEAK_HOLD {
            self.peak_db = self.db.max(self.peak_db - PEAK_FALL * seconds);
        }
    }
}

impl Spectrum {
    /// Moves the levels towards new amplitudes, which are `spacing` Hz apart.
    pub fn update(&mut self, amplitudes: &[f32], spacing: f32, elapsed: Duration) {
        self.spacing = spacing;
        self.levels.resize(amplitudes.len(), Level::default());
        for (level, &amplitude) in self.levels.iter_mut().zip(amplitudes) {
            level.update(to_db(amplitude), elapsed.as_secs_f32());
        }
    }

    /// Draws the bars, with all levels raised by `gain_db`.
    pub fn render(&self, gain_db: f32, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        let labels_height = u16::from(area.height >= 4);
        let [bars, labels] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(labels_height)]).areas(area);

        let layout = BarLayout::new(bars);
        for index in 0..layout.count {
            let range = layout.frequency(index)..layout.frequency(index + 1);
            let db = self.highest(range.clone(), |level| level.db) + gain_db;
            let peak_db = self.highest(range, |level| level.peak_db) + gain_db;
            render_bar(db, peak_db, layout.bar(index), buf);
        }
        render_labels(&layout, labels, buf);
    }

    /// The highest value among the frequencies in a range.
    fn highest(&self, range: std::ops::Range<f32>, value: fn(&Level) -> f32) -> f32 {
        let Some(last) = self.levels.len().checked_sub(1) else {
            return SILENCE_DB;
        };
        // Bass bars are narrower than the spacing, so there may be nothing inside.
        // The value between the two nearest frequencies fills those gaps smoothly.
        let center = ((range.start * range.end).sqrt() / self.spacing).min(last as f32);
        let below = center as usize;
        let above = (below + 1).min(last);
        let between = value(&self.levels[below])
            + (value(&self.levels[above]) - value(&self.levels[below])) * center.fract();

        let first = ((range.start / self.spacing).ceil() as usize).min(last);
        let end = ((range.end / self.spacing).ceil() as usize).clamp(first, last + 1);
        self.levels[first..end]
            .iter()
            .map(value)
            .fold(between, f32::max)
    }
}

/// Divides an area into bars, spread evenly by pitch and not by Hertz, as we hear them.
struct BarLayout {
    area: Rect,
    bar_width: u16,
    gap: u16,
    count: u16,
}

impl BarLayout {
    fn new(area: Rect) -> Self {
        let (bar_width, gap) = match area.width {
            0..30 => (1, 0),
            30..60 => (1, 1),
            _ => (2, 1),
        };
        // The last bar needs no gap after it.
        let count = (area.width + gap) / (bar_width + gap);
        let used = (count * (bar_width + gap)).saturating_sub(gap);
        Self {
            area: Rect {
                x: area.x + (area.width - used) / 2,
                width: used,
                ..area
            },
            bar_width,
            gap,
            count,
        }
    }

    /// The lowest frequency of a bar, which is where the one before it ends.
    fn frequency(&self, index: u16) -> f32 {
        let position = f32::from(index) / f32::from(self.count);
        MIN_FREQUENCY * (MAX_FREQUENCY / MIN_FREQUENCY).powf(position)
    }

    fn bar(&self, index: u16) -> Rect {
        Rect {
            x: self.area.x + index * (self.bar_width + self.gap),
            width: self.bar_width,
            ..self.area
        }
    }

    /// The middle column of the bar that contains a frequency.
    fn column(&self, frequency: f32) -> u16 {
        let position = (frequency / MIN_FREQUENCY).ln() / (MAX_FREQUENCY / MIN_FREQUENCY).ln();
        let index = (position * f32::from(self.count)) as u16;
        self.bar(index).x + self.bar_width / 2
    }
}

fn render_bar(db: f32, peak_db: f32, area: Rect, buf: &mut Buffer) {
    let height = f32::from(area.height);
    let end = |db: f32| (1.0 - db / MIN_DB).clamp(0.0, 1.0) * height;
    let bar_end = end(db);
    let peak_row = (peak_db > MIN_DB).then(|| (end(peak_db) as u16).min(area.height - 1));

    // Rows are counted from the bottom.
    for row in 0..area.height {
        let filled = ((bar_end - f32::from(row)).clamp(0.0, 1.0) * 8.0).round() as usize;
        let symbol = if filled == 0 && peak_row == Some(row) {
            "▁"
        } else {
            EIGHTHS[filled]
        };
        let color = color((f32::from(row) + 0.5) / height);
        for x in area.left()..area.right() {
            buf[(x, area.bottom() - 1 - row)]
                .set_symbol(symbol)
                .set_fg(color);
        }
    }
}

/// The colour at a height from 0 (bottom) to 1 (top).
fn color(height: f32) -> Color {
    let [red, green, blue] = std::array::from_fn(|i| {
        (BOTTOM_COLOR[i] + (TOP_COLOR[i] - BOTTOM_COLOR[i]) * height) as u8
    });
    Color::Rgb(red, green, blue)
}

/// Names some frequencies, skipping those that would touch another name.
fn render_labels(layout: &BarLayout, area: Rect, buf: &mut Buffer) {
    if area.is_empty() || layout.count == 0 {
        return;
    }
    let mut taken: Vec<(u16, u16)> = Vec::new();
    for (frequency, name) in LABELS {
        let width = name.len() as u16;
        let start = layout
            .column(frequency)
            .saturating_sub(width / 2)
            .max(area.x);
        let end = start + width;
        let free = taken.iter().all(|&(from, to)| end < from || start > to);
        if free && end <= area.right() {
            buf.set_string(start, area.y, name, Color::DarkGray);
            taken.push((start, end));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACING: f32 = 48_000.0 / 2048.0;
    const AREA: Rect = Rect::new(0, 0, 80, 21);

    /// A spectrum that is silent except for the given frequencies and amplitudes.
    fn spectrum(tones: &[(f32, f32)]) -> Spectrum {
        let mut spectrum = Spectrum::default();
        spectrum.update(&amplitudes(tones), SPACING, Duration::from_secs(5));
        spectrum
    }

    fn amplitudes(tones: &[(f32, f32)]) -> Vec<f32> {
        let mut amplitudes = vec![0.0; 1025];
        for (frequency, amplitude) in tones {
            amplitudes[(frequency / SPACING).round() as usize] = *amplitude;
        }
        amplitudes
    }

    fn render(spectrum: &Spectrum, gain_db: f32) -> Buffer {
        let mut buf = Buffer::empty(AREA);
        spectrum.render(gain_db, AREA, &mut buf);
        buf
    }

    /// How many rows a column has, not counting the labels.
    fn height_at(buf: &Buffer, x: u16) -> usize {
        (0..20).filter(|&y| buf[(x, y)].symbol() == "█").count()
    }

    #[test]
    fn a_tone_shows_up_at_its_frequency_and_level() {
        let layout = BarLayout::new(Rect::new(0, 0, 80, 20));
        for frequency in [100.0, 1000.0, 10_000.0] {
            let exact = (frequency / SPACING).round() * SPACING;
            let buf = render(&spectrum(&[(frequency, 0.1)]), 0.0);
            // -20 dB is three quarters of the way up from -80 dB.
            assert_eq!(height_at(&buf, layout.column(exact)), 15, "{frequency} Hz");
        }
    }

    #[test]
    fn two_tones_make_two_separate_hills() {
        let layout = BarLayout::new(Rect::new(0, 0, 80, 20));
        let buf = render(&spectrum(&[(200.0, 1.0), (4000.0, 1.0)]), 0.0);
        assert!(height_at(&buf, layout.column(200.0)) > 15);
        assert!(height_at(&buf, layout.column(4000.0)) > 15);
        assert_eq!(height_at(&buf, layout.column(1000.0)), 0);
    }

    #[test]
    fn every_frequency_in_range_is_visible() {
        for index in 2..750 {
            let frequency = index as f32 * SPACING;
            let buf = render(&spectrum(&[(frequency, 1.0)]), 0.0);
            let highest = (0..80).map(|x| height_at(&buf, x)).max().unwrap();
            assert!(highest >= 12, "{frequency} Hz is only {highest} rows high");
        }
    }

    #[test]
    fn gain_raises_the_bars() {
        let quiet = spectrum(&[(1000.0, 0.001)]);
        let column = BarLayout::new(Rect::new(0, 0, 80, 20)).column(1000.0);
        assert_eq!(height_at(&render(&quiet, 0.0), column), 5);
        assert_eq!(height_at(&render(&quiet, 20.0), column), 10);
    }

    #[test]
    fn bars_rise_quickly_and_fall_slowly() {
        let mut level = Level::default();
        level.update(0.0, 0.05);
        assert!(level.db > -10.0, "{}", level.db);

        level.update(0.0, 5.0);
        level.update(SILENCE_DB, 0.5);
        assert!((level.db + FALL / 2.0).abs() < 0.01);
        assert_eq!(level.peak_db, 0.0);

        level.update(SILENCE_DB, 10.0);
        assert_eq!((level.db, level.peak_db), (SILENCE_DB, SILENCE_DB));
    }

    #[test]
    fn movement_does_not_depend_on_frame_rate() {
        let run = |frames: usize, from: f32, to: f32| {
            let mut level = Level::default();
            level.update(from, 5.0);
            for _ in 0..frames {
                level.update(to, 0.1 / frames as f32);
            }
            level.db
        };
        for (from, to) in [(SILENCE_DB, 0.0), (0.0, SILENCE_DB)] {
            assert!((run(3, from, to) - run(12, from, to)).abs() < 0.01);
        }
    }

    #[test]
    fn silence_and_no_data_draw_nothing() {
        for spectrum in [Spectrum::default(), spectrum(&[])] {
            let buf = render(&spectrum, 0.0);
            assert!((0..20).all(|y| (0..80).all(|x| buf[(x, y)].symbol() == " ")));
        }
    }

    #[test]
    fn labels_do_not_touch_each_other() {
        for width in 0..200 {
            let area = Rect::new(0, 0, width, 5);
            let mut buf = Buffer::empty(area);
            Spectrum::default().render(0.0, area, &mut buf);
            let line: String = (0..width).map(|x| buf[(x, 4)].symbol()).collect();
            for word in line.split_whitespace() {
                assert!(LABELS.iter().any(|(_, name)| *name == word), "{line:?}");
            }
        }
    }
}
