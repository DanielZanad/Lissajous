//! The settings: from the config file, then changed by the command line.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use clap::Parser;
use color_eyre::eyre::{Result, WrapErr};
use serde::{Deserialize, Deserializer, de::Error};

use crate::theme::{Colors, Preset};
use crate::ui::{MAX_GAIN_DB, View};

const MIN_FFT_SIZE: usize = 512;
/// About 170 ms at 48 kHz. Anything longer would react too slowly.
const MAX_FFT_SIZE: usize = 8192;

const KEYS: &str = "\
Keys:
  1-6, Tab  Choose a view
  + / -     Make the picture larger or smaller
  t         Next colour theme
  r         Rotate the Lissajous figure
  Space     Freeze the picture
  q, Esc    Quit

Settings are read from ~/.config/lissajous/config.toml, if it exists.";

#[derive(Debug, Default, Parser)]
#[command(version, about, after_help = KEYS)]
pub struct Args {
    /// Listen to this output instead of the default one; part of its name is enough
    #[arg(short, long, value_name = "NAME")]
    device: Option<String>,

    /// The view to start with
    #[arg(short, long, value_enum)]
    view: Option<View>,

    /// The colour theme
    #[arg(short, long, value_enum)]
    theme: Option<Preset>,

    /// Read the settings from this file
    #[arg(short, long, value_name = "FILE")]
    config: Option<PathBuf>,

    /// List the outputs that can be used with --device, and exit
    #[arg(short, long)]
    pub list_devices: bool,
}

/// What can be set in the config file. `config.example.toml` explains each setting.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// All or part of the name of an output. Without it, the default output is used.
    pub device: Option<String>,
    pub view: View,
    pub theme: Preset,
    /// Changes to the theme.
    pub colors: Colors,
    /// In dB.
    #[serde(deserialize_with = "gain")]
    pub gain: i32,
    pub rotate: bool,
    /// Without it, the size fits the sample rate.
    #[serde(deserialize_with = "fft_size")]
    pub fft_size: Option<usize>,
}

impl Config {
    /// Reads the config file, and applies the command line on top of it.
    pub fn load(args: Args) -> Result<Self> {
        let file = match &args.config {
            Some(path) => Some(
                fs::read_to_string(path)
                    .map(|text| (path.clone(), text))
                    .wrap_err_with(|| format!("could not read {}", path.display()))?,
            ),
            None => match default_path(env::var_os("XDG_CONFIG_HOME"), env::home_dir()) {
                Some(path) => read_if_exists(&path)?.map(|text| (path, text)),
                None => None,
            },
        };
        let mut config = match file {
            Some((path, text)) => toml::from_str(&text)
                .wrap_err_with(|| format!("there is a mistake in {}", path.display()))?,
            None => Self::default(),
        };
        config.apply(args);
        Ok(config)
    }

    fn apply(&mut self, args: Args) {
        if args.device.is_some() {
            self.device = args.device;
        }
        if let Some(view) = args.view {
            self.view = view;
        }
        if let Some(theme) = args.theme {
            self.theme = theme;
            // Those were made for the theme in the file.
            self.colors = Colors::default();
        }
    }
}

/// `$XDG_CONFIG_HOME/lissajous/config.toml`, usually in `~/.config`.
fn default_path(xdg_config_home: Option<OsString>, home: Option<PathBuf>) -> Option<PathBuf> {
    xdg_config_home
        .map(PathBuf::from)
        // The specification says to ignore relative paths, which includes empty ones.
        .filter(|path| path.is_absolute())
        .or_else(|| home.map(|home| home.join(".config")))
        .map(|directory| directory.join("lissajous/config.toml"))
}

fn read_if_exists(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).wrap_err_with(|| format!("could not read {}", path.display())),
    }
}

fn gain<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i32, D::Error> {
    let gain = i32::deserialize(deserializer)?;
    if !(-MAX_GAIN_DB..=MAX_GAIN_DB).contains(&gain) {
        return Err(D::Error::custom(format!(
            "gain must be from -{MAX_GAIN_DB} to {MAX_GAIN_DB}"
        )));
    }
    Ok(gain)
}

fn fft_size<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<usize>, D::Error> {
    let size = usize::deserialize(deserializer)?;
    if !size.is_power_of_two() || !(MIN_FFT_SIZE..=MAX_FFT_SIZE).contains(&size) {
        return Err(D::Error::custom(
            "fft_size must be 512, 1024, 2048, 4096 or 8192",
        ));
    }
    Ok(Some(size))
}

#[cfg(test)]
mod tests {
    use clap::{CommandFactory, ValueEnum};

    use super::*;
    use crate::theme::Theme;

    const EXAMPLE: &str = include_str!("../config.example.toml");

    fn args(line: &str) -> Args {
        Args::try_parse_from(line.split_whitespace()).unwrap()
    }

    #[test]
    fn command_line_is_consistent() {
        Args::command().debug_assert();
    }

    #[test]
    fn example_does_nothing_until_it_is_changed() {
        assert_eq!(
            toml::from_str::<Config>(EXAMPLE).unwrap(),
            Config::default()
        );
    }

    #[test]
    fn example_shows_every_setting_with_its_default() {
        // Settings start with "#", and explanations with "# ".
        let text: String = EXAMPLE
            .lines()
            .map(|line| match line.strip_prefix('#') {
                Some(setting) if !setting.starts_with(' ') => format!("{setting}\n"),
                _ => format!("{line}\n"),
            })
            .collect();
        let config: Config = toml::from_str(&text).unwrap();
        // These two have no fixed default.
        assert!(config.device.is_some() && config.fft_size == Some(2048));

        let labels_only: Config = toml::from_str("colors.labels = '#666666'").unwrap();
        assert_eq!(
            Theme::default().with(&config.colors),
            Theme::default().with(&labels_only.colors)
        );
        let others = Config {
            device: None,
            fft_size: None,
            colors: Colors::default(),
            ..config
        };
        assert_eq!(others, Config::default());

        for name in [
            "left",
            "right",
            "lissajous",
            "spectrum",
            "spectrogram",
            "meters",
            "labels",
        ] {
            assert!(text.contains(&format!("\n{name} = ")), "{name}");
        }
        for name in Preset::value_variants().iter().map(|preset| preset.name()) {
            assert!(EXAMPLE.contains(name), "{name}");
        }
        for view in View::value_variants() {
            assert!(
                EXAMPLE.contains(view.to_possible_value().unwrap().get_name()),
                "{view:?}"
            );
        }
    }

    #[test]
    fn names_are_the_same_in_the_file_and_on_the_command_line() {
        for view in View::value_variants() {
            let name = view.to_possible_value().unwrap().get_name().to_owned();
            let config: Config = toml::from_str(&format!("view = '{name}'")).unwrap();
            assert_eq!(config.view, *view);
        }
        for theme in Preset::value_variants() {
            let config: Config = toml::from_str(&format!("theme = '{}'", theme.name())).unwrap();
            assert_eq!(config.theme, *theme);
        }
    }

    #[test]
    fn command_line_wins_over_the_file() {
        let file =
            "device = 'a'\nview = 'meters'\ntheme = 'fire'\ngain = 6\n[colors]\nleft = '#ffffff'";
        let config: Config = toml::from_str(file).unwrap();

        let mut same = config.clone();
        same.apply(args("lissajous"));
        assert_eq!(same, config);

        let mut changed = config.clone();
        changed.apply(args("lissajous --device b --view spectrum --theme ocean"));
        let expected = Config {
            device: Some("b".into()),
            view: View::Spectrum,
            theme: Preset::Ocean,
            colors: Colors::default(),
            ..config
        };
        assert_eq!(changed, expected);
    }

    #[test]
    fn mistakes_are_explained() {
        for (text, expected) in [
            ("gain = 50", "from -36 to 36"),
            ("fft_size = 3000", "must be 512"),
            ("fft_size = 16384", "must be 512"),
            ("fft_size = -1", "integer"),
            ("veiw = 'meters'", "unknown field `veiw`"),
            ("view = 'waves'", "unknown variant `waves`"),
            ("colors.left = 'red'", "is not a colour like"),
            ("colors.spectrum = []", "at least one colour"),
            ("colors.meters = ['#ffffff']", "3"),
            ("colors.lines = '#ffffff'", "unknown field `lines`"),
        ] {
            let error = toml::from_str::<Config>(text).unwrap_err().to_string();
            assert!(error.contains(expected), "{text}: {error}");
            assert!(error.contains("line 1"), "{text}: {error}");
        }
    }

    #[test]
    fn finds_the_config_directory() {
        let path = |xdg: Option<&str>, home: Option<&str>| {
            default_path(xdg.map(OsString::from), home.map(PathBuf::from))
        };
        let in_home = Some(PathBuf::from("/home/me/.config/lissajous/config.toml"));
        assert_eq!(path(None, Some("/home/me")), in_home);
        assert_eq!(path(Some(""), Some("/home/me")), in_home);
        assert_eq!(
            path(Some("/xdg"), Some("/home/me")),
            Some(PathBuf::from("/xdg/lissajous/config.toml"))
        );
        assert_eq!(path(None, None), None);
    }

    #[test]
    fn a_missing_file_is_only_a_problem_when_asked_for() {
        let missing = Path::new("/nonexistent/config.toml");
        assert_eq!(read_if_exists(missing).unwrap(), None);
        assert!(Config::load(args("lissajous --config /nonexistent/config.toml")).is_err());
    }
}
