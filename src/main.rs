mod analyzer;
mod app;
mod audio;
mod config;
mod dashboard;
mod history;
mod levels;
mod lissajous;
mod meters;
mod oscilloscope;
mod pitch;
mod spectrogram;
mod spectrum;
mod theme;
mod ui;

use std::io::{self, IsTerminal};

use clap::Parser;
use color_eyre::config::HookBuilder;
use color_eyre::eyre::{Result, ensure};

use app::App;
use audio::Capture;
use config::{Args, Config};

fn main() -> Result<()> {
    HookBuilder::default()
        .display_env_section(false)
        // Only useful to developers.
        .display_location_section(cfg!(debug_assertions))
        .install()?;

    let args = Args::parse();
    if args.list_devices {
        return list_devices();
    }
    let config = Config::load(args)?;
    ensure!(
        io::stdout().is_terminal(),
        "lissajous draws on the screen, so it must run in a terminal"
    );

    // Connect before touching the screen, so connection errors are easy to read.
    let capture = Capture::start(config.device.as_deref())?;
    let mut app = App::new(capture, &config);
    // Restores the terminal when the app ends, fails or panics.
    ratatui::run(|terminal| app.run(terminal))
}

fn list_devices() -> Result<()> {
    for output in audio::outputs()? {
        let mark = if output.is_default { " (default)" } else { "" };
        println!("{}{mark}\n    {}", output.description, output.name);
    }
    Ok(())
}
