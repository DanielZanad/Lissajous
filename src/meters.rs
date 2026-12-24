//! Level meters: one horizontal bar per channel.
//!
//! The bright part of a bar is the RMS level (how loud it sounds), the dark part
//! reaches up to the peak, and the thin line marks the highest recent peak.

use std::time::Duration;

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::widgets::Widget;

use crate::levels::{Levels, SILENCE_DB, to_db};
use crate::theme::{Rgb, Theme};

/// The left end of the bars. The right end is 0 dB, the loudest possible level.
const MIN_DB: f32 = -60.0;
const SCALE_STEP_DB: usize = 12;

/// How fast the peak falls once the sound gets quieter, in dB per second.
const PEAK_FALL: f32 = 24.0;
const PEAK_HOLD: Duration = Duration::from_millis(1500);
/// Time constant of the RMS smoothing, in seconds.
const RMS_SMOOTHING: f32 = 0.3;

/// How bright the part between the RMS level and the peak is.
const PEAK_BRIGHTNESS: f32 = 0.37;

const MAX_BAR_HEIGHT: u16 = 4;
const LABEL_WIDTH: u16 = 2;
const VALUE_WIDTH: u16 = 9;
/// Below this width, the values are hidden to leave room for the bars.
const MIN_WIDTH_WITH_VALUES: u16 = 30;

/// Partly filled cells, from empty to full in steps of one eighth.
const EIGHTHS: [&str; 9] = [" ", "▏", "▎", "▍", "▌", "▋", "▊", "▉", "█"];

#[derive(Default)]
pub struct Meters {
    channels: [Meter; 2],
}

impl Meters {
    /// Moves the meters towards newly measured levels.
    pub fn update(&mut self, levels: [Levels; 2], elapsed: Duration) {
        for (meter, levels) in self.channels.iter_mut().zip(levels) {
            meter.update(levels, elapsed);
        }
    }
}

/// The displayed state of one channel, animated over time.
struct Meter {
    peak_db: f32,
    held_db: f32,
    held_for: Duration,
    mean_square: f32,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            peak_db: SILENCE_DB,
            held_db: SILENCE_DB,
            held_for: Duration::ZERO,
            mean_square: 0.0,
        }
    }
}

impl Meter {
    fn update(&mut self, levels: Levels, elapsed: Duration) {
        let seconds = elapsed.as_secs_f32();
        let fall = PEAK_FALL * seconds;

        // Peaks rise at once and fall slowly, so short ones stay visible.
        self.peak_db = to_db(levels.peak).max(self.peak_db - fall);

        self.held_for += elapsed;
        if self.peak_db >= self.held_db {
            self.held_db = self.peak_db;
            self.held_for = Duration::ZERO;
        } else if self.held_for > PEAK_HOLD {
            self.held_db = self.peak_db.max(self.held_db - fall);
        }

        let blend = 1.0 - (-seconds / RMS_SMOOTHING).exp();
        self.mean_square += (levels.rms * levels.rms - self.mean_square) * blend;
    }

    fn rms_db(&self) -> f32 {
        to_db(self.mean_square.sqrt())
    }

    fn render_bar(&self, theme: &Theme, area: Rect, buf: &mut Buffer) {
        let rms_end = position(self.rms_db(), area.width);
        let peak_end = position(self.peak_db, area.width);
        let held_cell = (self.held_db > MIN_DB)
            .then(|| (position(self.held_db, area.width) as u16).min(area.width.saturating_sub(1)));

        for x in 0..area.width {
            let db = MIN_DB * (1.0 - (f32::from(x) + 0.5) / f32::from(area.width));
            let color = color(theme, db);
            let (bright, dark) = (Color::from(color), color.dimmed(PEAK_BRIGHTNESS));
            let rms = eighths_filled(rms_end, x);
            let peak = eighths_filled(peak_end, x);

            let behind = if peak == 8 { dark } else { Color::Reset };
            let (symbol, style) = if held_cell == Some(x) && rms < 8 {
                ("│", Style::new().fg(bright).bg(behind))
            } else if rms > 0 {
                (EIGHTHS[rms], Style::new().fg(bright).bg(behind))
            } else {
                (EIGHTHS[peak], Style::new().fg(dark))
            };
            for y in area.rows().map(|row| row.y) {
                buf[(area.x + x, y)].set_symbol(symbol).set_style(style);
            }
        }
    }
}

impl Meters {
    pub fn render(&self, theme: &Theme, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return;
        }

        let value_width = if area.width >= MIN_WIDTH_WITH_VALUES {
            VALUE_WIDTH
        } else {
            0
        };
        let [labels, bars, values] = Layout::horizontal([
            Constraint::Length(LABEL_WIDTH),
            Constraint::Fill(1),
            Constraint::Length(value_width),
        ])
        .areas(area);

        // Drop the scale, then the gap between the bars, when height is short.
        let scale_height = u16::from(area.height >= 3);
        let gap = u16::from(area.height >= 5);
        let bar_height =
            ((area.height.saturating_sub(scale_height + gap)) / 2).clamp(1, MAX_BAR_HEIGHT);
        let used = 2 * bar_height + gap + scale_height;
        let top = area.y + area.height.saturating_sub(used) / 2;

        let row = |column: Rect, y: u16, height: u16| {
            Rect::new(column.x, y, column.width, height).intersection(area)
        };
        for (index, (meter, name)) in self.channels.iter().zip(["L", "R"]).enumerate() {
            let y = top + index as u16 * (bar_height + gap);
            meter.render_bar(theme, row(bars, y, bar_height), buf);

            let middle = y + (bar_height - 1) / 2;
            name.render(row(labels, middle, 1), buf);
            format_db(meter.held_db).render(row(values, middle, 1), buf);
        }
        if scale_height > 0 {
            render_scale(theme.labels, row(bars, top + used - 1, 1), buf);
        }
    }
}

/// Writes the dB numbers under the bars, skipping those that don't fit.
fn render_scale(color: Color, area: Rect, buf: &mut Buffer) {
    if area.is_empty() {
        return;
    }
    // From right to left, so that 0 dB is always shown.
    let mut free_until = area.width;
    for db in (0..=-MIN_DB as usize).step_by(SCALE_STEP_DB) {
        let label = if db == 0 {
            "0".into()
        } else {
            format!("-{db}")
        };
        let width = label.len() as u16;
        let center = position(-(db as f32), area.width) as u16;
        let start = center
            .saturating_sub(width / 2)
            .min(area.width.saturating_sub(width));
        if start + width <= free_until {
            buf.set_string(area.x + start, area.y, label, color);
            free_until = start.saturating_sub(1);
        }
    }
}

/// Where a level falls on a bar, in cells from the left.
fn position(db: f32, width: u16) -> f32 {
    (1.0 - db / MIN_DB).clamp(0.0, 1.0) * f32::from(width)
}

/// How much of the cell at `x` is covered by a bar that ends at `end`.
fn eighths_filled(end: f32, x: u16) -> usize {
    ((end - f32::from(x)).clamp(0.0, 1.0) * 8.0).round() as usize
}

/// The colour of a level, which warns when it gets loud.
fn color(theme: &Theme, db: f32) -> Rgb {
    let [normal, loud, too_loud] = theme.meters;
    if db < -18.0 {
        normal
    } else if db < -6.0 {
        loud
    } else {
        too_loud
    }
}

/// Formats a level right-aligned, always with the same width.
fn format_db(db: f32) -> String {
    if db <= SILENCE_DB {
        "  -inf dB".into()
    } else {
        format!("{db:6.1} dB")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOUD: Levels = Levels {
        peak: 1.0,
        rms: 0.5,
    };
    const SILENCE: Levels = Levels {
        peak: 0.0,
        rms: 0.0,
    };

    #[test]
    fn peak_rises_at_once_and_falls_slowly() {
        let mut meter = Meter::default();
        meter.update(LOUD, Duration::from_millis(16));
        assert_eq!(meter.peak_db, 0.0);

        meter.update(SILENCE, Duration::from_millis(500));
        assert!((meter.peak_db + PEAK_FALL / 2.0).abs() < 1e-3);
    }

    #[test]
    fn held_peak_waits_before_falling() {
        let mut meter = Meter::default();
        meter.update(LOUD, Duration::from_millis(16));
        meter.update(SILENCE, Duration::from_secs(1));
        assert_eq!(meter.held_db, 0.0);

        meter.update(SILENCE, Duration::from_secs(1));
        assert!(meter.held_db < 0.0);
    }

    #[test]
    fn animation_does_not_depend_on_frame_rate() {
        let run = |frames: u32| {
            let mut meter = Meter::default();
            meter.update(LOUD, Duration::from_secs(5));
            for _ in 0..frames {
                meter.update(SILENCE, Duration::from_secs(1) / frames);
            }
            (meter.peak_db, meter.rms_db())
        };
        let (slow, fast) = (run(10), run(120));
        assert!((slow.0 - fast.0).abs() < 0.01, "{slow:?} {fast:?}");
        assert!((slow.1 - fast.1).abs() < 0.01, "{slow:?} {fast:?}");
    }

    #[test]
    fn everything_returns_to_silence() {
        let mut meter = Meter::default();
        meter.update(LOUD, Duration::from_millis(16));
        for _ in 0..600 {
            meter.update(SILENCE, Duration::from_millis(16));
        }
        assert_eq!(meter.peak_db, SILENCE_DB);
        assert_eq!(meter.held_db, SILENCE_DB);
        assert_eq!(meter.rms_db(), SILENCE_DB);
    }

    #[test]
    fn bar_length_follows_the_level() {
        assert_eq!(position(0.0, 40), 40.0);
        assert_eq!(position(-30.0, 40), 20.0);
        assert_eq!(position(-90.0, 40), 0.0);
        assert_eq!(eighths_filled(2.5, 1), 8);
        assert_eq!(eighths_filled(2.5, 2), 4);
        assert_eq!(eighths_filled(2.5, 3), 0);
    }

    #[test]
    fn values_have_a_constant_width() {
        for db in [0.0, -6.02, -45.5, SILENCE_DB] {
            assert_eq!(format_db(db).len(), usize::from(VALUE_WIDTH));
        }
    }
}
