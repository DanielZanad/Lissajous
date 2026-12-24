//! Captures what the computer is playing.
//!
//! Every output has a "monitor": an input that carries a copy of what the output
//! is playing. We record from the monitor of the default output.

use std::sync::mpsc;

use color_eyre::eyre::{OptionExt, Result, WrapErr};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, ErrorKind, HostId, StreamConfig};
use nix::sys::signal::{SigSet, SigmaskHow};
use rtrb::{Consumer, RingBuffer};

/// One moment of stereo audio: `[left, right]`.
pub type Frame = [f32; 2];

/// Frames per callback, about 11 ms at 48 kHz.
///
/// This must be set explicitly: with the default size, PulseAudio sends chunks of
/// about 170 ms, far too slow for smooth animation.
const CALLBACK_FRAMES: u32 = 512;

/// A running recording of an output. Recording stops when this is dropped.
pub struct Capture {
    frames: Consumer<Frame>,
    errors: mpsc::Receiver<cpal::Error>,
    device_name: String,
    sample_rate: u32,
    _stream: cpal::Stream,
}

impl Capture {
    /// Starts recording what the default output is playing.
    pub fn default_output() -> Result<Self> {
        with_signals_blocked(|| {
            let host = pulseaudio()?;
            let output = host
                .default_output_device()
                .ok_or_eyre("no default audio output found")?;
            Self::output(&host, output.id()?.id())
        })?
    }

    /// Starts recording what the output with this PulseAudio name is playing.
    fn output(host: &cpal::Host, output_name: &str) -> Result<Self> {
        let monitor_name = format!("{output_name}.monitor");
        let monitor = host
            .input_devices()?
            .find(|device| device.id().is_ok_and(|id| id.id() == monitor_name))
            .ok_or_eyre(format!("audio monitor not found: {monitor_name}"))?;

        let sample_rate = monitor.default_input_config()?.sample_rate();
        let config = StreamConfig {
            channels: 2,
            sample_rate,
            buffer_size: BufferSize::Fixed(CALLBACK_FRAMES),
        };

        // Room for one second of audio.
        let (mut producer, frames) = RingBuffer::new(sample_rate as usize);
        let (error_sender, errors) = mpsc::channel();

        let stream = monitor
            .build_input_stream(
                config,
                // Runs on the audio thread: it must never block or allocate.
                move |samples: &[f32], _| {
                    let (new_frames, _) = samples.as_chunks::<2>();
                    // If the ring is full, the frames that don't fit are dropped.
                    let _ = producer.push_partial_slice(new_frames);
                },
                move |error| {
                    let _ = error_sender.send(error);
                },
                None,
            )
            .wrap_err("could not open the audio monitor")?;
        stream.play().wrap_err("could not start recording")?;

        Ok(Self {
            frames,
            errors,
            device_name: monitor.to_string(),
            sample_rate,
            _stream: stream,
        })
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Appends all audio received since the last call to `out`.
    pub fn read_into(&mut self, out: &mut Vec<Frame>) {
        let available = self.frames.slots();
        if let Ok(chunk) = self.frames.read_chunk(available) {
            let (first, second) = chunk.as_slices();
            out.extend_from_slice(first);
            out.extend_from_slice(second);
            chunk.commit_all();
        }
    }

    /// Returns an error if recording has failed since the last call.
    pub fn check(&self) -> Result<()> {
        for error in self.errors.try_iter() {
            // These are only warnings: the stream keeps running.
            if !matches!(
                error.kind(),
                ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied
            ) {
                return Err(error).wrap_err("audio recording failed");
            }
        }
        Ok(())
    }
}

/// Runs `start` so that the threads it creates never receive signals.
///
/// The PulseAudio client treats a signal on its thread as a lost connection. Resizing
/// the terminal sends one (SIGWINCH), so without this a resize could end the recording.
fn with_signals_blocked<T>(start: impl FnOnce() -> T) -> Result<T> {
    // New threads inherit the signal mask of the thread that creates them.
    let previous = SigSet::all().thread_swap_mask(SigmaskHow::SIG_SETMASK)?;
    let result = start();
    previous.thread_set_mask()?;
    Ok(result)
}

fn pulseaudio() -> Result<cpal::Host> {
    cpal::host_from_id(HostId::PulseAudio)
        .wrap_err("could not connect to PulseAudio (on PipeWire, is pipewire-pulse running?)")
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::process::{Child, Command, Stdio};
    use std::thread;
    use std::time::Duration;

    use super::*;
    use crate::levels::Levels;

    const TEST_OUTPUT: &str = "lissajous_test";

    /// A virtual output that plays nowhere, removed when dropped.
    struct VirtualOutput {
        module: String,
    }

    impl VirtualOutput {
        fn new() -> Self {
            let output = Command::new("pactl")
                .args(["load-module", "module-null-sink"])
                .arg(format!("sink_name={TEST_OUTPUT}"))
                .output()
                .expect("pactl should be installed");
            assert!(output.status.success(), "{output:?}");
            let module = String::from_utf8(output.stdout).unwrap().trim().to_owned();
            Self { module }
        }
    }

    impl Drop for VirtualOutput {
        fn drop(&mut self) {
            let _ = Command::new("pactl")
                .args(["unload-module", &self.module])
                .status();
        }
    }

    /// Plays a constant tone at half amplitude, on the left channel only.
    fn play_left_tone(seconds: usize) -> Child {
        let mut player = Command::new("pacat")
            .args(["--raw", "--format=float32le", "--rate=48000"])
            .args(["--channels=2", "--device", TEST_OUTPUT])
            .stdin(Stdio::piped())
            .spawn()
            .expect("pacat should be installed");
        let tone: Vec<u8> = (0..48_000 * seconds)
            .flat_map(|i| {
                let phase = std::f32::consts::TAU * 480.0 * (i % 100) as f32 / 48_000.0;
                [0.5 * phase.sin(), 0.0]
            })
            .flat_map(f32::to_le_bytes)
            .collect();
        let mut stdin = player.stdin.take().unwrap();
        thread::spawn(move || stdin.write_all(&tone));
        player
    }

    fn record(capture: &mut Capture, time: Duration) -> Vec<Frame> {
        let mut frames = Vec::new();
        capture.read_into(&mut frames);
        frames.clear();
        thread::sleep(time);
        capture.check().unwrap();
        capture.read_into(&mut frames);
        frames
    }

    #[test]
    fn audio_threads_do_not_receive_signals() {
        use nix::sys::signal::Signal::SIGWINCH;

        let blocked = || SigSet::thread_get_mask().unwrap().contains(SIGWINCH);
        let in_new_thread =
            with_signals_blocked(|| thread::spawn(blocked).join().unwrap()).unwrap();

        assert!(in_new_thread);
        assert!(!blocked(), "this thread should still receive signals");
    }

    /// Makes no audible sound.
    #[test]
    #[ignore = "needs a running PipeWire or PulseAudio server"]
    fn captures_what_an_output_plays() {
        let _output = VirtualOutput::new();
        let mut capture = Capture::output(&pulseaudio().unwrap(), TEST_OUTPUT).unwrap();

        let mut player = play_left_tone(10);
        thread::sleep(Duration::from_secs(1));
        let playing = record(&mut capture, Duration::from_millis(500));
        player.kill().unwrap();
        player.wait().unwrap();
        thread::sleep(Duration::from_secs(1));
        let stopped = record(&mut capture, Duration::from_millis(500));

        // 500 ms of audio, give or take a few callbacks.
        assert!(
            (22_000..27_000).contains(&playing.len()),
            "{}",
            playing.len()
        );
        let [left, right] = Levels::per_channel(&playing);
        assert!((left.peak - 0.5).abs() < 0.01, "{left:?}");
        assert!((left.rms - 0.354).abs() < 0.01, "{left:?}");
        assert!(right.peak < 0.001, "{right:?}");

        let [left, right] = Levels::per_channel(&stopped);
        assert!(
            left.peak < 0.001 && right.peak < 0.001,
            "{left:?} {right:?}"
        );
    }
}
