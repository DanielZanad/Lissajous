//! The spectrogram view: how the frequencies change over time.
//!
//! Time runs from left to right, with the newest sound at the right edge. Bass is at
//! the bottom, and brighter colours are louder.

use std::collections::VecDeque;
use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style};

use crate::levels::{SILENCE_DB, to_db};
use crate::pitch::{self, Band};

/// How much time one column shows.
///
/// The whole picture moves with every new column, so shorter columns cost more.
const COLUMN_TIME: Duration = Duration::from_millis(50);
const COLUMNS_PER_SECOND: usize = 20;
/// Enough for a window of this many columns, which is 50 seconds.
const MAX_COLUMNS: usize = 1000;

/// Levels below this are left empty.
const MIN_DB: f32 = -80.0;

/// Colours from quiet to loud, always getting brighter.
const COLORS: [[f32; 3]; 6] = [
    [18.0, 12.0, 45.0],
    [75.0, 20.0, 115.0],
    [160.0, 40.0, 110.0],
    [230.0, 85.0, 60.0],
    [250.0, 165.0, 40.0],
    [252.0, 250.0, 170.0],
];
/// How many different colours are used. More look smoother, but neighbours are then
/// rarely equal, and every change of colour has to be sent to the terminal.
const SHADES: usize = 32;

const LABELS_WIDTH: u16 = 4;

#[derive(Default)]
pub struct Spectrogram {
    /// The levels of all analysed frequencies in dB, oldest column first.
    ///
    /// These don't depend on the window size, so resizing keeps the whole picture.
    columns: VecDeque<Vec<f32>>,
    /// The highest amplitudes since the last column.
    next_column: Vec<f32>,
    next_column_age: Duration,
    spacing: f32,
}

impl Spectrogram {
    /// Adds new amplitudes, which are `spacing` Hz apart.
    pub fn update(&mut self, amplitudes: &[f32], spacing: f32, elapsed: Duration) {
        self.spacing = spacing;
        self.next_column.resize(amplitudes.len(), 0.0);
        for (highest, &amplitude) in self.next_column.iter_mut().zip(amplitudes) {
            *highest = highest.max(amplitude);
        }

        // More than a full history would only push itself out again.
        let longest = COLUMN_TIME * MAX_COLUMNS as u32;
        self.next_column_age = (self.next_column_age + elapsed).min(longest);
        if self.next_column_age < COLUMN_TIME {
            return;
        }
        while self.next_column_age >= COLUMN_TIME {
            self.next_column_age -= COLUMN_TIME;
            self.finish_column();
        }
        self.next_column.fill(0.0);
    }

    fn finish_column(&mut self) {
        // Reuse the memory of the oldest column once there are enough.
        let mut column = if self.columns.len() >= MAX_COLUMNS {
            self.columns.pop_front().unwrap_or_default()
        } else {
            Vec::new()
        };
        column.clear();
        column.extend(self.next_column.iter().map(|&amplitude| to_db(amplitude)));
        self.columns.push_back(column);
    }

    /// Draws the newest columns that fit, with all levels raised by `gain_db`.
    pub fn render(&self, gain_db: f32, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        let labels_width = if area.width >= 24 { LABELS_WIDTH } else { 0 };
        let labels_height = u16::from(area.height >= 6);
        let [left, right] =
            Layout::horizontal([Constraint::Length(labels_width), Constraint::Fill(1)]).areas(area);
        let [picture, bottom] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(labels_height)]).areas(right);

        self.render_picture(gain_db, picture, buf);
        if labels_width > 0 {
            render_frequencies(
                Rect {
                    height: picture.height,
                    ..left
                },
                buf,
            );
        }
        render_seconds(bottom, buf);
    }

    fn render_picture(&self, gain_db: f32, area: Rect, buf: &mut Buffer) {
        let shades: [Color; SHADES] =
            std::array::from_fn(|index| color(index as f32 / (SHADES - 1) as f32));
        // Every cell shows two bands, one above the other. From the top down.
        let bands: Vec<Band> = Band::split_scale(area.height * 2, self.spacing)
            .rev()
            .collect();

        for (x, column) in (area.left()..area.right())
            .rev()
            .zip(self.columns.iter().rev())
        {
            let shade = |band: &Band| {
                let db = band.highest(column, |&db| db).unwrap_or(SILENCE_DB) + gain_db;
                let level = 1.0 - db / MIN_DB;
                (level > 0.0).then(|| shades[((level * SHADES as f32) as usize).min(SHADES - 1)])
            };
            for (y, [upper, lower]) in (area.top()..area.bottom()).zip(bands.as_chunks::<2>().0) {
                let (symbol, style) = match (shade(upper), shade(lower)) {
                    (None, None) => continue,
                    (Some(upper), None) => ("▀", Style::new().fg(upper)),
                    (None, Some(lower)) => ("▄", Style::new().fg(lower)),
                    (Some(upper), Some(lower)) => ("▀", Style::new().fg(upper).bg(lower)),
                };
                buf[(x, y)].set_symbol(symbol).set_style(style);
            }
        }
    }
}

/// The colour of a level from 0 (quiet) to 1 (loud).
fn color(level: f32) -> Color {
    let position = level * (COLORS.len() - 1) as f32;
    let index = (position as usize).min(COLORS.len() - 2);
    let blend = position - index as f32;
    let [red, green, blue] = std::array::from_fn(|i| {
        (COLORS[index][i] + (COLORS[index + 1][i] - COLORS[index][i]) * blend) as u8
    });
    Color::Rgb(red, green, blue)
}

/// Names some frequencies on the left, with at least one empty row in between.
fn render_frequencies(area: Rect, buf: &mut Buffer) {
    let mut taken: Vec<u16> = Vec::new();
    for (frequency, name) in pitch::LABELS {
        let from_bottom = (pitch::position(frequency) * f32::from(area.height)) as u16;
        let row = area.height.saturating_sub(1 + from_bottom);
        if row < area.height && taken.iter().all(|&other| other.abs_diff(row) >= 2) {
            // Right-aligned, with a space before the picture.
            let x = area.right() - 1 - name.len() as u16;
            buf.set_string(x, area.y + row, name, Color::DarkGray);
            taken.push(row);
        }
    }
}

/// Writes below the picture how long ago each second was.
fn render_seconds(area: Rect, buf: &mut Buffer) {
    if area.is_empty() {
        return;
    }
    for seconds in 1..=MAX_COLUMNS / COLUMNS_PER_SECOND {
        let label = format!("-{seconds}s");
        // From the right edge to the left end of the label.
        let distance = seconds * COLUMNS_PER_SECOND + label.len().div_ceil(2);
        if distance > usize::from(area.width) {
            return;
        }
        let x = area.right() - distance as u16;
        buf.set_string(x, area.y, label, Color::DarkGray);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACING: f32 = 48_000.0 / 2048.0;
    /// The picture is 76 by 20 cells, after 4 columns and 1 row of labels.
    const AREA: Rect = Rect::new(0, 0, 80, 21);

    fn tone(frequency: f32, amplitude: f32) -> Vec<f32> {
        let mut amplitudes = vec![0.0; 1025];
        amplitudes[(frequency / SPACING).round() as usize] = amplitude;
        amplitudes
    }

    fn render(spectrogram: &Spectrogram, gain_db: f32) -> Buffer {
        let mut buf = Buffer::empty(AREA);
        spectrogram.render(gain_db, AREA, &mut buf);
        buf
    }

    /// The rows of a column that aren't empty.
    fn rows(buf: &Buffer, x: u16) -> Vec<u16> {
        (0..20).filter(|&y| buf[(x, y)].symbol() != " ").collect()
    }

    #[test]
    fn column_time_matches_columns_per_second() {
        assert_eq!(
            COLUMN_TIME * COLUMNS_PER_SECOND as u32,
            Duration::from_secs(1)
        );
    }

    #[test]
    fn a_tone_is_at_its_frequency() {
        for frequency in [200.0, 1000.0, 10_000.0] {
            let mut spectrogram = Spectrogram::default();
            spectrogram.update(&tone(frequency, 1.0), SPACING, COLUMN_TIME);
            let rows = rows(&render(&spectrogram, 0.0), 79);
            let expected = (1.0 - pitch::position(frequency)) * 20.0;
            assert!(!rows.is_empty() && rows.len() <= 5, "{rows:?}");
            assert!(
                rows.iter()
                    .any(|&row| (f32::from(row) + 0.5 - expected).abs() <= 1.0),
                "{frequency} Hz: {rows:?} instead of {expected}"
            );
        }
    }

    #[test]
    fn sound_moves_left_over_time() {
        let mut spectrogram = Spectrogram::default();
        spectrogram.update(&tone(1000.0, 1.0), SPACING, COLUMN_TIME);
        spectrogram.update(&tone(1000.0, 0.0), SPACING, COLUMN_TIME * 10);
        let buf = render(&spectrogram, 0.0);
        for x in 4..80 {
            assert_eq!(rows(&buf, x).is_empty(), x != 69, "column {x}");
        }
    }

    #[test]
    fn short_sounds_are_not_missed() {
        let mut spectrogram = Spectrogram::default();
        let part = COLUMN_TIME / 5;
        for index in 0..5 {
            let amplitude = if index == 1 { 1.0 } else { 0.0 };
            spectrogram.update(&tone(1000.0, amplitude), SPACING, part);
        }
        assert_eq!(spectrogram.columns.len(), 1);
        assert!(!rows(&render(&spectrogram, 0.0), 79).is_empty());

        // And they don't leak into the next column.
        spectrogram.update(&tone(1000.0, 0.0), SPACING, COLUMN_TIME);
        assert!(rows(&render(&spectrogram, 0.0), 79).is_empty());
    }

    #[test]
    fn louder_is_brighter() {
        let brightness = |level: f32| match color(level) {
            Color::Rgb(red, green, blue) => {
                0.21 * f32::from(red) + 0.72 * f32::from(green) + 0.07 * f32::from(blue)
            }
            other => panic!("unexpected colour {other:?}"),
        };
        let levels: Vec<f32> = (0..=50).map(|i| brightness(i as f32 / 50.0)).collect();
        assert!(levels.is_sorted(), "{levels:?}");
    }

    #[test]
    fn gain_shows_quieter_sounds() {
        let mut spectrogram = Spectrogram::default();
        // -86 dB
        spectrogram.update(&tone(1000.0, 0.000_05), SPACING, COLUMN_TIME);
        assert!(rows(&render(&spectrogram, 0.0), 79).is_empty());
        assert!(!rows(&render(&spectrogram, 9.0), 79).is_empty());
    }

    #[test]
    fn silence_draws_nothing() {
        let mut spectrogram = Spectrogram::default();
        spectrogram.update(&[0.0; 1025], SPACING, COLUMN_TIME * 100);
        for spectrogram in [Spectrogram::default(), spectrogram] {
            let buf = render(&spectrogram, 0.0);
            assert!((4..80).all(|x| rows(&buf, x).is_empty()));
        }
    }

    #[test]
    fn history_has_a_limit() {
        let mut spectrogram = Spectrogram::default();
        spectrogram.update(&tone(1000.0, 1.0), SPACING, Duration::from_secs(1_000_000));
        assert_eq!(spectrogram.columns.len(), MAX_COLUMNS);
        spectrogram.update(&tone(1000.0, 1.0), SPACING, COLUMN_TIME * 3);
        assert_eq!(spectrogram.columns.len(), MAX_COLUMNS);
    }

    #[test]
    fn labels_say_how_long_ago() {
        let buf = render(&Spectrogram::default(), 0.0);
        let line: String = (0..80).map(|x| buf[(x, 20)].symbol()).collect();
        let labels: Vec<&str> = line.split_whitespace().collect();
        assert_eq!(labels, ["-3s", "-2s", "-1s"]);
        let left: String = (0..20).map(|y| buf[(2, y)].symbol()).collect();
        assert!(left.contains('k') && left.contains('0'), "{left:?}");
    }
}
