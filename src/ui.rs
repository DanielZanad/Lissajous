//! What is on the screen: the views, the keys that control them, and the frame around them.

use std::time::Duration;

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Alignment, Margin, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType};

use crate::analyzer::Analyzer;
use crate::audio;
use crate::dashboard;
use crate::history::History;
use crate::levels::Levels;
use crate::lissajous::{self, Lissajous};
use crate::meters::Meters;
use crate::oscilloscope::Oscilloscope;
use crate::spectrogram::Spectrogram;
use crate::spectrum::Spectrum;

const GAIN_STEP_DB: i32 = 3;
const MAX_GAIN_DB: i32 = 36;

const TITLE: &str = " Lissajous ";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    Meters,
    Oscilloscope,
    Lissajous,
    Spectrum,
    Spectrogram,
    /// Several of the others at once.
    Dashboard,
}

impl View {
    /// In key order: the first view is on key 1.
    const ALL: [Self; 6] = [
        Self::Meters,
        Self::Oscilloscope,
        Self::Lissajous,
        Self::Spectrum,
        Self::Spectrogram,
        Self::Dashboard,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Meters => "Meters",
            Self::Oscilloscope => "Oscilloscope",
            Self::Lissajous => "Lissajous",
            Self::Spectrum => "Spectrum",
            Self::Spectrogram => "Spectrogram",
            Self::Dashboard => "Dashboard",
        }
    }

    /// Whether the gain changes this view. The meters always show the real level.
    fn uses_gain(self) -> bool {
        self != Self::Meters
    }

    /// Whether this view shows the Lissajous figure, which can be rotated.
    fn can_rotate(self) -> bool {
        matches!(self, Self::Lissajous | Self::Dashboard)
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
    /// Whether the Lissajous figure is turned by 45°.
    rotated: bool,
    history: History,
    meters: Meters,
    oscilloscope: Oscilloscope,
    analyzer: Analyzer,
    spectrum: Spectrum,
    spectrogram: Spectrogram,
}

impl Ui {
    pub fn new(device_name: &str, sample_rate: u32) -> Self {
        Self {
            source: format!("{device_name} ({sample_rate} Hz)"),
            sample_rate,
            view: View::Oscilloscope,
            frozen: false,
            gain_db: 0,
            rotated: false,
            // A quarter of a second.
            history: History::new(sample_rate as usize / 4),
            meters: Meters::default(),
            oscilloscope: Oscilloscope::default(),
            analyzer: Analyzer::new(sample_rate),
            spectrum: Spectrum::default(),
            spectrogram: Spectrogram::default(),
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

        let block = self.history.latest(self.analyzer.block_size());
        let spacing = self.analyzer.spacing();
        let amplitudes = self.analyzer.analyze(block);
        self.spectrum.update(amplitudes, spacing, elapsed);
        self.spectrogram.update(amplitudes, spacing, elapsed);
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
            KeyCode::Char('r') if self.view.can_rotate() => self.rotated = !self.rotated,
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
            .title_top(Line::from(TITLE).bold())
            .title_top(self.keys(area.width).alignment(Alignment::Right))
            .title_bottom(format!(" {} ", self.source))
            .title_bottom(self.state().alignment(Alignment::Right));
        let inner = block.inner(area).inner(Margin::new(1, 0));

        frame.render_widget(block, area);
        self.draw_view(self.view, inner, frame);
    }

    fn draw_view(&self, view: View, area: Rect, frame: &mut Frame) {
        let gain_db = self.gain_db as f32;
        let gain = 10_f32.powf(gain_db / 20.0);
        match view {
            View::Meters => frame.render_widget(&self.meters, area),
            View::Oscilloscope => self.oscilloscope.render(gain, area, frame.buffer_mut()),
            View::Lissajous => {
                let trail = self.sample_rate as usize * lissajous::TRAIL_MS / 1000;
                let figure = Lissajous {
                    frames: self.history.latest(trail),
                    gain,
                    rotated: self.rotated,
                };
                frame.render_widget(figure, area);
            }
            View::Spectrum => self.spectrum.render(gain_db, area, frame.buffer_mut()),
            View::Spectrogram => self.spectrogram.render(gain_db, area, frame.buffer_mut()),
            View::Dashboard => {
                for (view, panel) in dashboard::panels(area) {
                    let area = dashboard::render_title(view.name(), panel, frame.buffer_mut());
                    self.draw_view(view, area, frame);
                }
            }
        }
    }

    /// The keys, in the longest version that fits next to the title.
    fn keys(&self, width: u16) -> Line<'static> {
        // Leaves room for the title, both corners, and a bit of border in between.
        let room = usize::from(width).saturating_sub(TITLE.len() + 3);
        [true, false]
            .map(|all_names| self.view_keys(all_names))
            .into_iter()
            .find(|line| line.width() <= room)
            .unwrap_or_else(|| Line::from(" q quit "))
    }

    /// The views with their keys, with the current one highlighted. The others can be
    /// shown without their names to save space.
    fn view_keys(&self, all_names: bool) -> Line<'static> {
        let mut line = Line::from(" ");
        for (index, view) in View::ALL.into_iter().enumerate() {
            let key = index + 1;
            line.push_span(if view == self.view {
                Span::from(format!("{key} {}", view.name()))
                    .fg(Color::Reset)
                    .bold()
            } else if all_names {
                Span::from(format!("{key} {}", view.name()))
            } else {
                Span::from(key.to_string())
            });
            line.push_span("  ");
        }
        if self.view.can_rotate() {
            line.push_span("r rotate  ");
        }
        line.push_span("q quit ");
        line
    }

    /// Settings that differ from normal, so that they are never a surprise.
    fn state(&self) -> Line<'static> {
        let mut parts = Vec::new();
        if self.gain_db != 0 && self.view.uses_gain() {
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

    /// One test per view, so that they run at the same time.
    fn draw_at_any_size(view: View) {
        let mut ui = playing();
        press(&mut ui, KeyCode::Char('+'));
        ui.view = view;
        for width in 0..90 {
            for height in 0..30 {
                draw(&ui, width, height);
            }
        }
    }

    #[test]
    fn meters_draw_at_any_size_without_panicking() {
        draw_at_any_size(View::Meters);
    }

    #[test]
    fn oscilloscope_draws_at_any_size_without_panicking() {
        draw_at_any_size(View::Oscilloscope);
    }

    #[test]
    fn spectrum_draws_at_any_size_without_panicking() {
        draw_at_any_size(View::Spectrum);
    }

    #[test]
    fn spectrogram_draws_at_any_size_without_panicking() {
        draw_at_any_size(View::Spectrogram);
    }

    #[test]
    fn dashboard_draws_at_any_size_without_panicking() {
        draw_at_any_size(View::Dashboard);
    }

    #[test]
    fn lissajous_draws_at_any_size_without_panicking() {
        draw_at_any_size(View::Lissajous);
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
        for expected in [
            View::Oscilloscope,
            View::Lissajous,
            View::Spectrum,
            View::Spectrogram,
            View::Dashboard,
            View::Meters,
        ] {
            press(&mut ui, KeyCode::Tab);
            assert_eq!(ui.view, expected);
        }
    }

    #[test]
    fn rotating_changes_only_the_lissajous_figure() {
        let mut ui = playing();
        press(&mut ui, KeyCode::Char('r'));
        assert!(!ui.rotated);

        press(&mut ui, KeyCode::Char('3'));
        let before = draw(&ui, 80, 24);
        press(&mut ui, KeyCode::Char('r'));
        assert_ne!(draw(&ui, 80, 24), before);
        press(&mut ui, KeyCode::Char('r'));
        assert_eq!(draw(&ui, 80, 24), before);
    }

    #[test]
    fn keys_are_shortened_to_fit() {
        let mut ui = playing();
        press(&mut ui, KeyCode::Char('3'));
        for (width, expected) in [
            (
                120,
                "─ 1 Meters  2 Oscilloscope  3 Lissajous  4 Spectrum  5 Spectrogram  6 Dashboard  r rotate  q quit ╮",
            ),
            (80, "─ 1  2  3 Lissajous  4  5  6  r rotate  q quit ╮"),
            (40, "─ q quit ╮"),
        ] {
            let screen = draw(&ui, width, 12).to_string();
            for text in [" Lissajous ─", expected] {
                assert!(screen.contains(text), "missing {text:?} in:\n{screen}");
            }
        }
    }

    #[test]
    fn spectrum_shows_the_tones_that_are_playing() {
        let mut ui = playing();
        press(&mut ui, KeyCode::Char('4'));
        let screen = draw(&ui, 80, 16).to_string();
        assert!(screen.contains('█') && screen.contains("1k"), "{screen}");
        // The tones are at 120 and 240 Hz, so the right side stays empty.
        assert!(
            screen
                .lines()
                .skip(1)
                .take(12)
                .all(|line| { line.chars().skip(50).take(25).all(|c| c == ' ') }),
            "{screen}"
        );
    }

    #[test]
    fn dashboard_shows_the_other_views() {
        let mut ui = playing();
        press(&mut ui, KeyCode::Char('6'));
        let before = draw(&ui, 100, 40);
        let screen = before.to_string();
        for text in [
            "─ Oscilloscope ─",
            "─ Lissajous ─",
            "─ Spectrum ─",
            "─ Spectrogram ─",
            "─ Meters ─",
            "-0.9 dB",
        ] {
            assert!(screen.contains(text), "missing {text:?} in:\n{screen}");
        }
        press(&mut ui, KeyCode::Char('r'));
        assert_ne!(draw(&ui, 100, 40), before);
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
