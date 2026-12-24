//! The main loop: connects the audio, the keyboard and the screen.

use std::time::{Duration, Instant};

use color_eyre::eyre::Result;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event};
use ratatui::crossterm::terminal::{BeginSynchronizedUpdate, EndSynchronizedUpdate};
use ratatui::crossterm::{execute, queue};

use crate::audio::{Capture, Frame};
use crate::config::Config;
use crate::ui::Ui;

const FRAME_TIME: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// How long audio may be missing before it is treated as silence.
///
/// Audio arrives in small chunks, so a frame without any is normal.
const MAX_AUDIO_GAP: Duration = Duration::from_millis(100);

pub struct App {
    ui: Ui,
    capture: Capture,
    /// Audio received since the last frame. Kept to reuse its memory.
    new_audio: Vec<Frame>,
    last_audio: Instant,
}

impl App {
    pub fn new(capture: Capture, config: &Config) -> Self {
        Self {
            ui: Ui::new(capture.device_name(), capture.sample_rate(), config),
            capture,
            new_audio: Vec::new(),
            last_audio: Instant::now(),
        }
    }

    /// Runs until the user quits.
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        let mut next_frame = Instant::now();
        loop {
            self.read_audio()?;
            self.draw(terminal)?;

            // If drawing was too slow, skip frames instead of trying to catch up.
            next_frame = (next_frame + FRAME_TIME).max(Instant::now());
            if self.handle_input_until(next_frame)? {
                return Ok(());
            }
        }
    }

    fn draw(&self, terminal: &mut DefaultTerminal) -> Result<()> {
        // Asks the terminal to show the frame only once it is complete. Terminals that
        // don't know this ignore it.
        queue!(terminal.backend_mut(), BeginSynchronizedUpdate)?;
        terminal.draw(|frame| self.ui.draw(frame))?;
        execute!(terminal.backend_mut(), EndSynchronizedUpdate)?;
        Ok(())
    }

    fn read_audio(&mut self) -> Result<()> {
        self.capture.check()?;
        self.new_audio.clear();
        self.capture.read_into(&mut self.new_audio);

        let elapsed = self.last_audio.elapsed();
        if !self.new_audio.is_empty() || elapsed > MAX_AUDIO_GAP {
            self.last_audio = Instant::now();
            self.ui.update(&self.new_audio, elapsed);
        }
        Ok(())
    }

    /// Returns whether the user asked to quit.
    fn handle_input_until(&mut self, deadline: Instant) -> Result<bool> {
        while event::poll(deadline.saturating_duration_since(Instant::now()))? {
            // A resize needs no handling here: every draw uses the current size.
            if let Event::Key(key) = event::read()?
                && self.ui.handle_key(key)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
