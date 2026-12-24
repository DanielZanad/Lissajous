//! The Lissajous view: the left channel drawn against the right one.
//!
//! Sound that is the same in both channels becomes a straight line, and the more the
//! channels differ, the wider the figure gets.

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Rect};
use ratatui::style::Color;
use ratatui::symbols::Marker;
use ratatui::widgets::Widget;
use ratatui::widgets::canvas::{Canvas, Painter, Shape};

use crate::audio::Frame;
use crate::theme::Theme;

/// How long the trail is, in milliseconds.
pub const TRAIL_MS: usize = 100;

/// The trail fades in this many steps. More steps look smoother, but change more
/// colours on every frame, which the terminal then has to redraw.
const FADE_STEPS: usize = 8;
/// Brightness of the oldest part of the trail.
const OLDEST_BRIGHTNESS: f32 = 0.15;

pub struct Lissajous<'a> {
    /// The trail, oldest first.
    pub frames: &'a [Frame],
    pub gain: f32,
    /// Turns the figure by 45°, so that equal channels make a vertical line.
    pub rotated: bool,
    pub theme: &'a Theme,
}

impl Lissajous<'_> {
    /// Where a moment of sound goes, with both axes from -1 to 1 and up as positive.
    fn position(&self, [left, right]: Frame) -> [f32; 2] {
        let [x, y] = if self.rotated {
            // Halved, so that the loudest possible sound still fits.
            [(right - left) / 2.0, (left + right) / 2.0]
        } else {
            [left, right]
        };
        [x, y].map(|value| (value * self.gain).clamp(-1.0, 1.0))
    }
}

impl Widget for Lissajous<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        // A cell is about twice as tall as it is wide, so this looks square.
        let height = area.height.min(area.width.div_ceil(2));
        let width = area.width.min(height * 2);
        let square = area.centered(Constraint::Length(width), Constraint::Length(height));

        Canvas::default()
            .marker(Marker::Braille)
            .paint(|canvas| {
                canvas.draw(&Trail {
                    figure: &self,
                    right: i32::from(width) * 2 - 1,
                    bottom: i32::from(height) * 4 - 1,
                });
            })
            .render(square, buf);

        // Name the end of each axis, when there is room.
        if height >= 5 {
            let last_column = square.right() - 1;
            let labels = if self.rotated {
                [("L", square.x, square.y), ("R", last_column, square.y)]
            } else {
                [
                    ("L", last_column, square.y + height / 2),
                    ("R", square.x + width / 2, square.y),
                ]
            };
            for (name, x, y) in labels {
                buf.set_string(x, y, name, self.theme.labels);
            }
        }
    }
}

/// The figure in Braille dots. `right` and `bottom` are the last column and row.
struct Trail<'a> {
    figure: &'a Lissajous<'a>,
    right: i32,
    bottom: i32,
}

impl Trail<'_> {
    /// The colour of a part of the trail, from step 0 (oldest) to `FADE_STEPS - 1` (newest).
    fn fade(&self, step: usize) -> Color {
        let age = step as f32 / (FADE_STEPS - 1) as f32;
        // Squared, so that only the newest part is really bright.
        let brightness = OLDEST_BRIGHTNESS + (1.0 - OLDEST_BRIGHTNESS) * age * age;
        self.figure.theme.lissajous.dimmed(brightness)
    }

    fn dot(&self, frame: Frame) -> (i32, i32) {
        let [x, y] = self.figure.position(frame);
        // Both axes round the same way, so that equal channels stay on the diagonal.
        let dot = |value: f32, last: i32| ((value + 1.0) / 2.0 * last as f32).round() as i32;
        (dot(x, self.right), self.bottom - dot(y, self.bottom))
    }
}

impl Shape for Trail<'_> {
    fn draw(&self, painter: &mut Painter) {
        let frames = self.figure.frames;
        let Some(&first) = frames.first() else {
            // Without any audio, rest in the centre like silence does.
            let (x, y) = self.dot([0.0; 2]);
            painter.paint(x as usize, y as usize, self.fade(FADE_STEPS - 1));
            return;
        };
        // Newer parts are drawn later, so they end up on top.
        let mut previous = self.dot(first);
        for (index, &frame) in frames.iter().enumerate() {
            let current = self.dot(frame);
            draw_line(
                painter,
                previous,
                current,
                self.fade(index * FADE_STEPS / frames.len()),
            );
            previous = current;
        }
    }
}

/// Draws a line between two dots, including both ends.
fn draw_line(painter: &mut Painter, from: (i32, i32), to: (i32, i32), color: Color) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let steps = dx.abs().max(dy.abs());
    // Also draws a single dot when both ends are the same.
    for step in 0..=steps {
        let along = |start: i32, distance: i32| {
            // Rounds to the nearest dot, also for negative distances.
            (start + (2 * distance * step + steps).div_euclid((2 * steps).max(1))) as usize
        };
        painter.paint(along(from.0, dx), along(from.1, dy), color);
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, TAU};

    use ratatui::layout::Position;

    use super::*;

    fn render(frames: &[Frame], gain: f32, rotated: bool) -> Buffer {
        // 40 by 20 cells is a square of 80 by 80 dots.
        let mut buf = Buffer::empty(Rect::new(0, 0, 40, 20));
        let figure = Lissajous {
            frames,
            gain,
            rotated,
            theme: &Theme::default(),
        };
        figure.render(buf.area, &mut buf);
        buf
    }

    /// The cells that contain part of the figure.
    fn cells(buf: &Buffer) -> Vec<Position> {
        buf.area
            .positions()
            .filter(|&cell| {
                let symbol = buf[cell].symbol();
                ("\u{2801}"..="\u{28ff}").contains(&symbol)
            })
            .collect()
    }

    fn tone(wave: impl Fn(f32) -> Frame) -> Vec<Frame> {
        (0..4800).map(|i| wave(TAU * i as f32 / 480.0)).collect()
    }

    #[test]
    fn equal_channels_make_a_diagonal_line() {
        let buf = render(&tone(|t| [t.sin(); 2]), 1.0, false);
        let cells = cells(&buf);
        assert_eq!(cells.len(), 40);
        for cell in cells {
            // Up and to the right, two columns per row.
            assert_eq!(cell.x / 2, 19 - cell.y, "{cell:?}");
        }
    }

    #[test]
    fn equal_channels_make_a_vertical_line_when_rotated() {
        let cells = cells(&render(&tone(|t| [t.sin(); 2]), 1.0, true));
        assert_eq!(cells.len(), 20);
        assert!(cells.iter().all(|cell| cell.x == cells[0].x));
        assert!((19..=20).contains(&cells[0].x));
    }

    #[test]
    fn a_circle_is_round_and_closed() {
        let buf = render(&tone(|t| [t.sin(), (t + FRAC_PI_2).sin()]), 0.8, false);
        let cells = cells(&buf);
        for cell in &cells {
            // Distance from the centre, in rows.
            let x = (f32::from(cell.x) + 0.5) / 2.0 - 10.0;
            let y = f32::from(cell.y) + 0.5 - 10.0;
            assert!((x.hypot(y) - 8.0).abs() < 0.9, "{cell:?}");
        }
        for row in 3..17 {
            assert!(cells.iter().any(|cell| cell.y == row && cell.x < 20));
            assert!(cells.iter().any(|cell| cell.y == row && cell.x >= 20));
        }
    }

    #[test]
    fn single_channels_follow_their_axis() {
        let left = cells(&render(&tone(|t| [t.sin(), 0.0]), 1.0, false));
        assert!(left.len() >= 39 && left.iter().all(|cell| cell.y == left[0].y));
        let right = cells(&render(&tone(|t| [0.0, t.sin()]), 1.0, false));
        assert!(right.len() >= 19 && right.iter().all(|cell| cell.x == right[0].x));

        // When rotated, a push on the left channel goes up and to the left.
        let left = cells(&render(&[[0.5, 0.0]], 1.0, true));
        assert!(left[0].x < 19 && left[0].y < 9);
    }

    #[test]
    fn newer_sound_is_brighter() {
        // Moves from left to right over the whole trail.
        let frames: Vec<Frame> = (0..4800).map(|i| [i as f32 / 2400.0 - 1.0, 0.0]).collect();
        let buf = render(&frames, 1.0, false);
        let green: Vec<u8> = cells(&buf)
            .iter()
            .map(|&cell| match buf[cell].fg {
                Color::Rgb(_, green, _) => green,
                other => panic!("unexpected colour {other:?}"),
            })
            .collect();
        assert!(green.is_sorted(), "{green:?}");
        assert_eq!(green[0], 37);
        assert_eq!(*green.last().unwrap(), 250);
    }

    #[test]
    fn silence_is_a_dot_in_the_centre() {
        for frames in [&[][..], &[[0.0; 2]; 4800][..]] {
            let cells = cells(&render(frames, 1.0, false));
            assert_eq!(cells.len(), 1);
            assert!((19..=20).contains(&cells[0].x) && (9..=10).contains(&cells[0].y));
        }
    }

    #[test]
    fn too_much_gain_stays_inside() {
        for rotated in [false, true] {
            render(&tone(|t| [t.sin(), (3.0 * t).cos()]), 60.0, rotated);
        }
    }
}
