# Lissajous

**See what your computer is playing, right in your terminal.**

```text
⡤⠖⠚⠉⠉⠉⠉⠉⠉⠉⠉⠙⠒⠒⠒⠒⠦⠤⠤⢄⣀⣀⣀⣀⡠⠤⠤⠴⠒⠒⠒⠒⠋⠉⠉⠉⠉⠉⠉⠉⠉⠓⠲⢤
⠳⣄⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⢀⣀⡤⠤⠖⠒⠋⠉⠉⠉⠉⠙⠒⠲⠤⢤⣀⡀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⣠⠞
⠀⠈⠙⠢⣄⡀⠀⠀⣀⡤⠴⠒⠋⠉⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠉⠙⠒⠦⢤⣀⠀⠀⢀⣠⠔⠋⠁⠀
⠀⠀⠀⠀⣠⠽⠛⠯⢄⣀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⣀⡠⠽⠛⠯⣄⠀⠀⠀⠀
⠀⢀⡴⠋⠁⠀⠀⠀⠀⠈⠙⠒⠤⣄⡀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⢀⣠⠤⠒⠋⠁⠀⠀⠀⠀⠈⠙⢦⡀⠀
⣰⠋⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠉⠙⠲⠤⣄⡀⠀⠀⠀⠀⢀⣠⠤⠖⠋⠉⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠙⣆
⡇⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⣉⣹⠶⠶⣏⣉⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⢸
⠹⣄⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⣀⣠⠴⠒⠋⠁⠀⠀⠀⠀⠈⠙⠒⠦⣄⣀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⣠⠏
⠀⠈⠳⣄⡀⠀⠀⠀⠀⢀⣠⠤⠒⠋⠁⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠈⠙⠒⠤⣄⡀⠀⠀⠀⠀⢀⣠⠞⠁⠀
⠀⠀⠀⠀⠙⣲⣤⣖⠊⠉⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠉⠑⣲⣤⣖⠋⠀⠀⠀⠀
⠀⢀⣠⠔⠋⠁⠀⠀⠉⠓⠲⠤⣄⣀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⣀⣠⠤⠖⠚⠉⠀⠀⠈⠙⠢⣄⡀⠀
⡴⠋⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠈⠉⠓⠒⠦⠤⣄⣀⣀⣀⣀⣠⠤⠴⠒⠚⠉⠁⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠀⠙⢦
⠓⠦⢤⣀⣀⣀⣀⣀⣀⣀⣀⣠⠤⠤⠤⠤⠖⠒⠒⠊⠉⠉⠉⠉⠑⠒⠒⠲⠤⠤⠤⠤⣄⣀⣀⣀⣀⣀⣀⣀⣀⡤⠴⠚
```

Lissajous is a real-time audio visualizer written in Rust. It listens to whatever your PC is playing (music, a video, a game) and draws it live as waves, spectrum bars and moving shapes, using only text characters.

> **Status:** early development. It can already show whatever your PC is playing in all the views below, one at a time or together on a dashboard, with colour themes and a config file. Polishing and packaging come next. See the [roadmap](#roadmap).

## The name

Draw the left audio channel on the X axis and the right one on the Y axis, and stereo sound becomes a moving shape: a [Lissajous curve](https://en.wikipedia.org/wiki/Lissajous_curve). The figure above is what two pure tones in a 3:2 ratio, a perfect fifth, look like.

## Features

| View | What it shows |
| --- | --- |
| **Oscilloscope** | The sound wave itself, per channel |
| **Spectrum** | Frequency bars, from bass to treble |
| **Lissajous** | The stereo image as a moving shape |
| **Spectrogram** | How frequencies change over time, in colour |
| **Meters** | Loudness per channel |
| **Dashboard** | Several views at once, as many as fit the window |

- **No audio setup:** it finds your current output by itself and doesn't use the microphone.
- **Smooth and light:** designed for 60 FPS with low CPU use.
- **At home in tiling window managers:** adapts to any window size and is fully keyboard-driven.
- **Customisable:** five colour themes, your own colours, and a simple config file.

## How it works

```text
your music ──▶ PipeWire / PulseAudio ──▶ capture ──▶ analysis ──▶ terminal
```

Linux sound servers offer a "monitor" for each output: a live copy of what it is playing. Lissajous reads that copy, analyses it and redraws the screen many times per second.

## Built with

| | |
| --- | --- |
| [Rust](https://www.rust-lang.org) | Language |
| [cpal](https://github.com/RustAudio/cpal) | Audio capture |
| [ratatui](https://ratatui.rs) | Terminal interface |
| [realfft](https://github.com/HEnquist/realfft) | Frequency analysis |
| [rtrb](https://github.com/mgeier/rtrb) | Real-time-safe audio buffer |
| [clap](https://github.com/clap-rs/clap), [serde](https://serde.rs), [toml](https://github.com/toml-rs/toml) | Command line and config file |

## Roadmap

- [x] Design and technology choices
- [x] Capture system audio
- [x] Terminal interface and level meters
- [x] Oscilloscope
- [x] Lissajous
- [x] Spectrum
- [x] Spectrogram and dashboard
- [x] Configuration and themes
- [ ] Polish and AUR package

## Try it

```sh
cargo run --release
```

Then play some music.

| Key | Action |
| --- | --- |
| `1` / `2` / `3` | Meters / oscilloscope / Lissajous |
| `4` / `5` / `6` | Spectrum / spectrogram / dashboard |
| `Tab` | Next view |
| `+` / `-` | Make the picture larger or smaller (not the meters) |
| `t` | Next colour theme |
| `r` | Turn the Lissajous figure by 45° |
| `Space` | Freeze the picture |
| `q` / `Esc` | Quit |

## Configuration

Some settings can be given when starting:

```sh
lissajous --view dashboard --theme ocean
lissajous --list-devices       # the outputs it can listen to
lissajous --device headphones  # part of the name is enough
```

(With cargo, put them after `--`: `cargo run --release -- --view dashboard`.)

To keep them, and to change more, such as single colours, use a config file. [`config.example.toml`](config.example.toml) explains every setting:

```sh
mkdir -p ~/.config/lissajous
cp config.example.toml ~/.config/lissajous/config.toml
```

The themes are `default`, `phosphor`, `fire`, `ocean` and `mono`. Press `t` to try them.

## Requirements

- Linux with PipeWire (plus `pipewire-pulse`) or PulseAudio
- A terminal with true colour and a font with Braille characters
- To build: a recent stable Rust toolchain, `alsa-lib` and `pkgconf`

It is developed on Arch Linux with i3 and Alacritty. Windows and macOS are not planned for now.

## Inspired by

- [cava](https://github.com/karlstav/cava), the classic terminal spectrum visualizer
- [scope-tui](https://github.com/alemidev/scope-tui), an oscilloscope for the terminal
