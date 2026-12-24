//! What is on the screen: the views, the keys that control them, and the frame around them.

use std::time::Duration;

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Alignment, Margin};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType};

use crate::audio;
use crate::history::History;
use crate::levels::Levels;
use crate::meters::Meters;
use crate::oscilloscope::Oscilloscope;

const GAIN_STEP_DB: i32 = 3;
const MAX_GAIN_DB: i32 = 36;

/// Below this width, the list of views is hidden.
const MIN_WIDTH_WITH_VIEWS: u16 = 56;

#[derive(Clone, Copy, Debug, PartialEq)]
enum View {
    Meters,
    Oscilloscope,
}

impl View {
    /// In key order: the first view is on key 1.
    const ALL: [Self; 2] = [Self::Meters, Self::Oscilloscope];

    fn name(self) -> &'static str {
        match self {
            Self::Meters => "Meters",
            Self::Oscilloscope => "Oscilloscope",
        }
    }

    fn next(self) -> Self {
        let index = Self::ALL.iter().position(|&view| view == self);
        Self::ALL[index.map_or(0, |index| (index + 1) % Self::ALL.len())]
    }
}

pub struct Ui {
    /// Describes what we are listening to.
    source: String,
    sample_rate: u32,
    view: View,
    frozen: bool,
    gain_db: i32,
    history: History,
    meters: Meters,
    oscilloscope: Oscilloscope,
}

impl Ui {
    pub fn new(device_name: &str, sample_rate: u32) -> Self {
        Self {
            source: format!("{device_name} ({sample_rate} Hz)"),
            sample_rate,
            view: View::Oscilloscope,
            frozen: false,
            gain_db: 0,
            // A quarter of a second.
            history: History::new(sample_rate as usize / 4),
            meters: Meters::default(),
            oscilloscope: Oscilloscope::default(),
        }
    }

    /// Updates the views with new audio. No audio at all means that it stopped.
    pub fn update(&mut self, new_audio: &[audio::Frame], elapsed: Duration) {
        if self.frozen {
            return;
        }
        if new_audio.is_empty() {
            self.history.clear();
        } else {
            self.history.push(new_audio);
        }
        self.meters.update(Levels::per_channel(new_audio), elapsed);
        self.oscilloscope.update(&self.history, self.sample_rate);
    }

    /// Reacts to a key. Returns whether the user asked to quit.
    pub fn handle_key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return true,
            // The terminal no longer turns Ctrl+C into a signal while we are drawing.
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return true,
            KeyCode::Tab => self.view = self.view.next(),
            KeyCode::Char(' ') => self.frozen = !self.frozen,
            // "=" is "+" without Shift on many keyboards.
            KeyCode::Char('+' | '=') => self.change_gain(GAIN_STEP_DB),
            KeyCode::Char('-') => self.change_gain(-GAIN_STEP_DB),
            KeyCode::Char(digit @ '1'..='9') => {
                let index = digit as usize - '1' as usize;
                if let Some(&view) = View::ALL.get(index) {
                    self.view = view;
                }
            }
            _ => {}
        }
        false
    }

    fn change_gain(&mut self, change: i32) {
        self.gain_db = (self.gain_db + change).clamp(-MAX_GAIN_DB, MAX_GAIN_DB);
    }

    pub fn draw(&self, frame: &mut Frame) {
        let area = frame.area();
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(Color::DarkGray))
            .title_top(Line::from(" Lissajous ").bold())
            .title_top(self.keys(area.width).alignment(Alignment::Right))
            .title_bottom(format!(" {} ", self.source))
            .title_bottom(self.state().alignment(Alignment::Right));
        let inner = block.inner(area).inner(Margin::new(1, 0));

        frame.render_widget(block, area);
        match self.view {
            View::Meters => frame.render_widget(&self.meters, inner),
            View::Oscilloscope => {
                let gain = 10_f32.powf(self.gain_db as f32 / 20.0);
                self.oscilloscope.render(gain, inner, frame.buffer_mut());
            }
        }
    }

    /// The views with their keys, with the current one highlighted.
    fn keys(&self, width: u16) -> Line<'static> {
        let mut line = Line::from(" ");
        if width >= MIN_WIDTH_WITH_VIEWS {
            for (index, view) in View::ALL.into_iter().enumerate() {
                let text = Span::from(format!("{} {}", index + 1, view.name()));
                line.push_span(if view == self.view {
                    text.fg(Color::Reset).bold()
                } else {
                    text
                });
                line.push_span("  ");
            }
        }
        line.push_span("q quit ");
        line
    }

    /// Settings that differ from normal, so that they are never a surprise.
    fn state(&self) -> Line<'static> {
        let mut parts = Vec::new();
        // Gain only changes the oscilloscope: the meters always show the real level.
        if self.gain_db != 0 && self.view == View::Oscilloscope {
            parts.push(format!("gain {:+} dB", self.gain_db));
        }
        if self.frozen {
            parts.push("frozen".to_owned());
        }
        if parts.is_empty() {
            Line::default()
        } else {
            Line::from(format!(" {} ", parts.join(", "))).fg(Color::Yellow)
        }
    }
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;

    const RATE: u32 = 48_000;

    /// 100 ms of a tone, louder on the left.
    fn tone() -> Vec<audio::Frame> {
        (0..RATE / 10)
            .map(|i| {
                let phase = std::f32::consts::TAU * 120.0 * i as f32 / RATE as f32;
                [0.9 * phase.sin(), 0.1 * (2.0 * phase).sin()]
            })
            .collect()
    }

    fn playing() -> Ui {
        let mut ui = Ui::new("Test speaker", RATE);
        ui.update(&tone(), Duration::from_secs(5));
        ui
    }

    fn press(ui: &mut Ui, code: KeyCode) -> bool {
        ui.handle_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    fn draw(ui: &Ui, width: u16, height: u16) -> TestBackend {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| ui.draw(frame)).unwrap();
        terminal.backend().clone()
    }

    #[test]
    fn every_view_draws_at_any_size_without_panicking() {
        let mut ui = playing();
        press(&mut ui, KeyCode::Char('+'));
        for view in View::ALL {
            ui.view = view;
            for width in 0..90 {
                for height in 0..30 {
                    draw(&ui, width, height);
                }
            }
        }
    }

    #[test]
    fn meters_show_device_and_both_channels() {
        let mut ui = playing();
        press(&mut ui, KeyCode::Char('1'));
        let screen = draw(&ui, 80, 12).to_string();
        for text in ["Lissajous", "q quit", "Test speaker", "L ", "R ", "-0.9 dB"] {
            assert!(screen.contains(text), "missing {text:?} in:\n{screen}");
        }
    }

    #[test]
    fn keys_change_the_view() {
        let mut ui = playing();
        press(&mut ui, KeyCode::Char('1'));
        assert_eq!(ui.view, View::Meters);
        press(&mut ui, KeyCode::Char('9'));
        assert_eq!(ui.view, View::Meters);
        press(&mut ui, KeyCode::Tab);
        assert_eq!(ui.view, View::Oscilloscope);
        press(&mut ui, KeyCode::Tab);
        assert_eq!(ui.view, View::Meters);
    }

    #[test]
    fn gain_has_limits_and_is_shown() {
        let mut ui = playing();
        assert!(!draw(&ui, 80, 12).to_string().contains("gain"));
        for _ in 0..50 {
            press(&mut ui, KeyCode::Char('+'));
        }
        assert!(draw(&ui, 80, 12).to_string().contains("gain +36 dB"));
        for _ in 0..50 {
            press(&mut ui, KeyCode::Char('-'));
        }
        assert!(draw(&ui, 80, 12).to_string().contains("gain -36 dB"));
    }

    #[test]
    fn freezing_keeps_the_picture() {
        let mut ui = playing();
        press(&mut ui, KeyCode::Char(' '));
        let before = draw(&ui, 80, 12);
        assert!(before.to_string().contains("frozen"));

        ui.update(&[[0.0; 2]; 4800], Duration::from_millis(100));
        assert_eq!(draw(&ui, 80, 12), before);

        press(&mut ui, KeyCode::Char(' '));
        ui.update(&[[0.0; 2]; 4800], Duration::from_millis(100));
        assert_ne!(draw(&ui, 80, 12), before);
    }

    #[test]
    fn quit_keys() {
        let mut ui = playing();
        assert!(press(&mut ui, KeyCode::Char('q')));
        assert!(press(&mut ui, KeyCode::Esc));
        assert!(!press(&mut ui, KeyCode::Char('c')));
        assert!(ui.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)));
    }
}
