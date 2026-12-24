//! The main loop: reads audio, handles keys and draws the screen.

use std::time::{Duration, Instant};

use color_eyre::eyre::Result;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Alignment, Margin};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Block, BorderType};
use ratatui::{DefaultTerminal, Frame};

use crate::audio::{self, Capture};
use crate::levels::Levels;
use crate::meters::Meters;

const FRAME_TIME: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// How long audio may be missing before it is treated as silence.
///
/// Audio arrives in small chunks, so a frame without any is normal.
const MAX_AUDIO_GAP: Duration = Duration::from_millis(100);

pub struct App {
    capture: Capture,
    /// Describes what we are listening to.
    source: String,
    /// Audio received since the last frame. Kept to reuse its memory.
    new_audio: Vec<audio::Frame>,
    last_audio: Instant,
    meters: Meters,
}

impl App {
    pub fn new(capture: Capture) -> Self {
        Self {
            source: format!("{} ({} Hz)", capture.device_name(), capture.sample_rate()),
            capture,
            new_audio: Vec::new(),
            last_audio: Instant::now(),
            meters: Meters::default(),
        }
    }

    /// Runs until the user quits.
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        let mut next_frame = Instant::now();
        loop {
            self.update()?;
            terminal.draw(|frame| draw(frame, &self.meters, &self.source))?;

            // If drawing was too slow, skip frames instead of trying to catch up.
            next_frame = (next_frame + FRAME_TIME).max(Instant::now());
            if quit_requested_before(next_frame)? {
                return Ok(());
            }
        }
    }

    fn update(&mut self) -> Result<()> {
        self.capture.check()?;
        self.new_audio.clear();
        self.capture.read_into(&mut self.new_audio);

        let elapsed = self.last_audio.elapsed();
        if !self.new_audio.is_empty() || elapsed > MAX_AUDIO_GAP {
            self.last_audio = Instant::now();
            self.meters
                .update(Levels::per_channel(&self.new_audio), elapsed);
        }
        Ok(())
    }
}

/// Handles input until `deadline`. Returns whether the user asked to quit.
fn quit_requested_before(deadline: Instant) -> Result<bool> {
    while event::poll(deadline.saturating_duration_since(Instant::now()))? {
        // A resize needs no handling here: every draw uses the current size.
        if let Event::Key(key) = event::read()?
            && is_quit(key)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_quit(key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Char('q') | KeyCode::Esc => true,
        // The terminal no longer turns Ctrl+C into a signal while we are drawing.
        KeyCode::Char('c') => key.modifiers.contains(KeyModifiers::CONTROL),
        _ => false,
    }
}

fn draw(frame: &mut Frame, meters: &Meters, source: &str) {
    let area = frame.area();
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(Color::DarkGray))
        .title_top(Line::from(" Lissajous ").bold())
        .title_top(Line::from(" q quit ").alignment(Alignment::Right))
        .title_bottom(format!(" {source} "));
    let inner = block.inner(area).inner(Margin::new(1, 0));

    frame.render_widget(block, area);
    frame.render_widget(meters, inner);
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;

    fn draw_test_screen(width: u16, height: u16) -> TestBackend {
        let mut meters = Meters::default();
        let loud = Levels {
            peak: 0.9,
            rms: 0.4,
        };
        let quiet = Levels {
            peak: 0.1,
            rms: 0.03,
        };
        meters.update([loud, quiet], Duration::from_secs(5));

        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| draw(frame, &meters, "Test speaker"))
            .unwrap();
        terminal.backend().clone()
    }

    #[test]
    fn draws_at_any_size_without_panicking() {
        for width in 0..90 {
            for height in 0..30 {
                draw_test_screen(width, height);
            }
        }
    }

    #[test]
    fn shows_device_and_both_channels() {
        let screen = draw_test_screen(80, 12).to_string();
        for text in ["Lissajous", "q quit", "Test speaker", "L ", "R ", "-0.9 dB"] {
            assert!(screen.contains(text), "missing {text:?} in:\n{screen}");
        }
    }

    #[test]
    fn quit_keys() {
        let key = |code, modifiers| is_quit(KeyEvent::new(code, modifiers));
        assert!(key(KeyCode::Char('q'), KeyModifiers::NONE));
        assert!(key(KeyCode::Esc, KeyModifiers::NONE));
        assert!(key(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(!key(KeyCode::Char('c'), KeyModifiers::NONE));
    }
}
