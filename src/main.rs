mod audio;
mod levels;

use std::io::{self, IsTerminal, Write};
use std::thread;
use std::time::Duration;

use color_eyre::eyre::Result;

use audio::Capture;
use levels::Levels;

/// How often the levels are measured and printed.
const UPDATE_INTERVAL: Duration = Duration::from_millis(50);

fn main() -> Result<()> {
    color_eyre::install()?;

    let mut capture = Capture::default_output()?;
    let mut out = io::stdout();
    writeln!(
        out,
        "Listening to: {} ({} Hz)\nPress Ctrl+C to quit.\n",
        capture.device_name(),
        capture.sample_rate()
    )?;

    // On a terminal, redraw a single line. When piped, print one line per update.
    let (start, end) = if out.is_terminal() {
        ("\r\x1b[2K", "")
    } else {
        ("", "\n")
    };

    let mut frames = Vec::new();
    loop {
        thread::sleep(UPDATE_INTERVAL);
        capture.check()?;

        frames.clear();
        capture.read_into(&mut frames);
        let [left, right] = Levels::per_channel(&frames);
        write!(out, "{start}L {left}  |  R {right}{end}")?;
        out.flush()?;
    }
}
