mod analyzer;
mod app;
mod audio;
mod dashboard;
mod history;
mod levels;
mod lissajous;
mod meters;
mod oscilloscope;
mod pitch;
mod spectrogram;
mod spectrum;
mod ui;

use std::io::{self, IsTerminal};

use color_eyre::eyre::{Result, ensure};

use app::App;
use audio::Capture;

fn main() -> Result<()> {
    color_eyre::install()?;
    ensure!(
        io::stdout().is_terminal(),
        "lissajous draws on the screen, so it must run in a terminal"
    );

    // Connect before touching the screen, so connection errors are easy to read.
    let mut app = App::new(Capture::default_output()?);
    // Restores the terminal when the app ends, fails or panics.
    ratatui::run(|terminal| app.run(terminal))
}
