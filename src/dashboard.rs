//! Arranges several views on one screen.

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Color;

use crate::ui::View;

/// From this size on, two views fit next to each other or on top of each other.
const TWO_COLUMNS: u16 = 70;
const TWO_ROWS: u16 = 10;
/// From this height on, there is room for all views.
const ALL_ROWS: u16 = 20;

/// One title row, two bars and their scale.
const METERS_HEIGHT: u16 = 4;
/// Empty columns between neighbours.
const GAP: u16 = 2;

/// Chooses the views that fit into an area, and where each one goes.
pub fn panels(area: Rect) -> Vec<(View, Rect)> {
    let wide = area.width >= TWO_COLUMNS;
    let stack = |views: &[View]| {
        let rows = views.iter().map(|&view| match view {
            View::Meters => Constraint::Length(METERS_HEIGHT),
            _ => Constraint::Fill(1),
        });
        let areas = Layout::vertical(rows).split(area);
        views.iter().copied().zip(areas.iter().copied()).collect()
    };

    if wide && area.height >= ALL_ROWS {
        let [top, middle, bottom] = Layout::vertical([
            Constraint::Fill(1),
            Constraint::Fill(1),
            Constraint::Length(METERS_HEIGHT),
        ])
        .areas(area);
        let [oscilloscope, lissajous] = beside_square(top);
        let [spectrum, spectrogram] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)])
                .spacing(GAP)
                .areas(middle);
        vec![
            (View::Oscilloscope, oscilloscope),
            (View::Lissajous, lissajous),
            (View::Spectrum, spectrum),
            (View::Spectrogram, spectrogram),
            (View::Meters, bottom),
        ]
    } else if area.height >= ALL_ROWS {
        stack(&[
            View::Oscilloscope,
            View::Spectrum,
            View::Spectrogram,
            View::Meters,
        ])
    } else if wide {
        let [spectrum, lissajous] = beside_square(area);
        vec![(View::Spectrum, spectrum), (View::Lissajous, lissajous)]
    } else if area.height >= TWO_ROWS {
        stack(&[View::Oscilloscope, View::Spectrum])
    } else {
        stack(&[View::Spectrum])
    }
}

/// Splits an area so that the right part looks square below its title.
fn beside_square(area: Rect) -> [Rect; 2] {
    let width = (area.height.saturating_sub(1) * 2).min(area.width / 2);
    Layout::horizontal([Constraint::Fill(1), Constraint::Length(width)])
        .spacing(GAP)
        .areas(area)
}

/// Draws the title of a panel, and returns the area below it.
pub fn render_title(name: &str, color: Color, area: Rect, buf: &mut Buffer) -> Rect {
    let [title, content] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area);
    if !title.is_empty() {
        let width = usize::from(title.width);
        let text = format!("{:─<width$}", format!("─ {name} "));
        buf.set_stringn(title.x, title.y, text, width, color);
    }
    content
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_never_overlap_or_leave_the_area() {
        for width in 0..130 {
            for height in 0..50 {
                let area = Rect::new(2, 1, width, height);
                let panels = panels(area);
                for (index, &(view, panel)) in panels.iter().enumerate() {
                    assert_ne!(view, View::Dashboard);
                    assert_eq!(panel.intersection(area), panel, "{view:?} in {area}");
                    for &(other, other_panel) in &panels[..index] {
                        assert!(view != other && !panel.intersects(other_panel), "{area}");
                    }
                }
            }
        }
    }

    #[test]
    fn bigger_areas_show_more() {
        let views = |width, height| -> Vec<View> {
            let panels = panels(Rect::new(0, 0, width, height));
            panels.into_iter().map(|(view, _)| view).collect()
        };
        assert_eq!(views(116, 40).len(), 5);
        assert_eq!(views(50, 40).len(), 4);
        assert_eq!(views(116, 12), [View::Spectrum, View::Lissajous]);
        assert_eq!(views(50, 12), [View::Oscilloscope, View::Spectrum]);
        assert_eq!(views(30, 5), [View::Spectrum]);
    }

    #[test]
    fn every_panel_is_big_enough_to_be_useful() {
        for (width, height) in [(70, 20), (30, 20), (70, 5), (30, 10)] {
            for (view, panel) in panels(Rect::new(0, 0, width, height)) {
                assert!(panel.width >= 8 && panel.height >= 4, "{view:?}: {panel}");
            }
        }
    }
}
