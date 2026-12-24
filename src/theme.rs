//! Colours: the built-in themes, and changing single colours in the config file.

use clap::ValueEnum;
use ratatui::style::Color;
use serde::Deserialize;

/// A colour that can be mixed and dimmed. Written as "#rrggbb" in the config file.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(try_from = "String")]
pub struct Rgb([u8; 3]);

impl Rgb {
    const fn hex(value: u32) -> Self {
        let [_, red, green, blue] = value.to_be_bytes();
        Self([red, green, blue])
    }

    /// Makes the colour darker, from 0 (black) to 1 (unchanged).
    pub fn dimmed(self, brightness: f32) -> Color {
        let [red, green, blue] = self.0.map(|value| (f32::from(value) * brightness) as u8);
        Color::Rgb(red, green, blue)
    }
}

impl From<Rgb> for Color {
    fn from(Rgb([red, green, blue]): Rgb) -> Self {
        Self::Rgb(red, green, blue)
    }
}

impl TryFrom<String> for Rgb {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        text.strip_prefix('#')
            .filter(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .map(Self::hex)
            .ok_or_else(|| format!("{text:?} is not a colour like \"#ff8800\""))
    }
}

/// Colours that blend into each other. There is always at least one.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(try_from = "Vec<Rgb>")]
pub struct Gradient(Vec<Rgb>);

impl Gradient {
    /// The colour at a position from 0 (first) to 1 (last).
    pub fn at(&self, position: f32) -> Color {
        let last = self.0.len() - 1;
        let position = position.clamp(0.0, 1.0) * last as f32;
        let index = position as usize;
        let from = self.0[index].0;
        let to = self.0[(index + 1).min(last)].0;
        let [red, green, blue] = std::array::from_fn(|i| {
            let (from, to) = (f32::from(from[i]), f32::from(to[i]));
            (from + (to - from) * position.fract()) as u8
        });
        Color::Rgb(red, green, blue)
    }
}

impl TryFrom<Vec<Rgb>> for Gradient {
    type Error = &'static str;

    fn try_from(colors: Vec<Rgb>) -> Result<Self, Self::Error> {
        if colors.is_empty() {
            return Err("needs at least one colour");
        }
        Ok(Self(colors))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// The left and right waves of the oscilloscope.
    pub left: Rgb,
    pub right: Rgb,
    pub lissajous: Rgb,
    /// From the bottom to the top of the bars.
    pub spectrum: Gradient,
    /// From quiet to loud.
    pub spectrogram: Gradient,
    /// Normal, loud, and close to the maximum.
    pub meters: [Rgb; 3],
    /// Borders, names and scales.
    pub labels: Color,
}

impl Default for Theme {
    fn default() -> Self {
        Preset::Default.theme()
    }
}

impl Theme {
    /// Replaces the colours that are set in `colors`.
    pub fn with(self, colors: &Colors) -> Self {
        let colors = colors.clone();
        Self {
            left: colors.left.unwrap_or(self.left),
            right: colors.right.unwrap_or(self.right),
            lissajous: colors.lissajous.unwrap_or(self.lissajous),
            spectrum: colors.spectrum.unwrap_or(self.spectrum),
            spectrogram: colors.spectrogram.unwrap_or(self.spectrogram),
            meters: colors.meters.unwrap_or(self.meters),
            labels: colors.labels.map_or(self.labels, Color::from),
        }
    }
}

/// The `[colors]` part of the config file. The fields are explained in [`Theme`].
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Colors {
    left: Option<Rgb>,
    right: Option<Rgb>,
    lissajous: Option<Rgb>,
    spectrum: Option<Gradient>,
    spectrogram: Option<Gradient>,
    meters: Option<[Rgb; 3]>,
    labels: Option<Rgb>,
}

/// The built-in themes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    #[default]
    Default,
    Phosphor,
    Fire,
    Ocean,
    Mono,
}

impl Preset {
    pub fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Phosphor => "phosphor",
            Self::Fire => "fire",
            Self::Ocean => "ocean",
            Self::Mono => "mono",
        }
    }

    pub fn theme(self) -> Theme {
        let gradient = |colors: &[u32]| Gradient(colors.iter().copied().map(Rgb::hex).collect());
        // The terminal's own dark grey, which fits its background.
        let labels = Color::DarkGray;
        match self {
            Self::Default => Theme {
                left: Rgb::hex(0x5ac8fa),
                right: Rgb::hex(0xfa96c8),
                lissajous: Rgb::hex(0x78faaa),
                spectrum: gradient(&[0x4682f0, 0xfa78be]),
                spectrogram: gradient(&[
                    0x120c2d, 0x4b1473, 0xa0286e, 0xe6553c, 0xfaa528, 0xfcfaaa,
                ]),
                meters: [0x50dc78, 0xf0c846, 0xf05050].map(Rgb::hex),
                labels,
            },
            Self::Phosphor => Theme {
                left: Rgb::hex(0x5af078),
                right: Rgb::hex(0xc8f05a),
                lissajous: Rgb::hex(0x5af078),
                spectrum: gradient(&[0x147832, 0x8cfa96]),
                spectrogram: gradient(&[0x04140a, 0x0a4620, 0x1e8c3c, 0x5adc64, 0xd2ffc8]),
                meters: [0x50dc78, 0xb4e650, 0xf0fac8].map(Rgb::hex),
                labels,
            },
            Self::Fire => Theme {
                left: Rgb::hex(0xffb43c),
                right: Rgb::hex(0xff5a3c),
                lissajous: Rgb::hex(0xffa03c),
                spectrum: gradient(&[0xb4281e, 0xffdc64]),
                spectrogram: gradient(&[
                    0x1e0805, 0x6e140a, 0xc83c0f, 0xfa8c1e, 0xffd250, 0xfffadc,
                ]),
                meters: [0xe6a03c, 0xf06e32, 0xff3c3c].map(Rgb::hex),
                labels,
            },
            Self::Ocean => Theme {
                left: Rgb::hex(0x50b4ff),
                right: Rgb::hex(0x64f0c8),
                lissajous: Rgb::hex(0x5ae6f0),
                spectrum: gradient(&[0x1e50b4, 0x78f0e6]),
                spectrogram: gradient(&[
                    0x050a23, 0x0f2864, 0x1464aa, 0x28aac8, 0x82e6d2, 0xf0fff0,
                ]),
                meters: [0x3cb4dc, 0x78e6c8, 0xfa8282].map(Rgb::hex),
                labels,
            },
            Self::Mono => Theme {
                left: Rgb::hex(0xf0f0f0),
                right: Rgb::hex(0xa0a0a0),
                lissajous: Rgb::hex(0xf0f0f0),
                spectrum: gradient(&[0x6e6e6e, 0xfafafa]),
                spectrogram: gradient(&[0x121212, 0xfafafa]),
                meters: [0xaaaaaa, 0xd2d2d2, 0xffffff].map(Rgb::hex),
                labels,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_written_in_hex() {
        assert_eq!(Rgb::try_from("#ff8800".to_owned()), Ok(Rgb([255, 136, 0])));
        for wrong in [
            "", "#", "ff8800", "#ff88", "#ff88001", "#gg8800", "#+f8800", "#é8800",
        ] {
            assert!(Rgb::try_from(wrong.to_owned()).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn gradients_blend_their_colours() {
        let gradient = Gradient(vec![Rgb([0; 3]), Rgb([100; 3]), Rgb([200; 3])]);
        for (position, value) in [
            (-1.0, 0),
            (0.0, 0),
            (0.25, 50),
            (0.5, 100),
            (1.0, 200),
            (2.0, 200),
        ] {
            assert_eq!(gradient.at(position), Color::Rgb(value, value, value));
        }
        assert_eq!(Gradient(vec![Rgb([7; 3])]).at(0.5), Color::Rgb(7, 7, 7));
        assert!(Gradient::try_from(Vec::new()).is_err());
    }

    #[test]
    fn louder_is_always_brighter() {
        for &preset in Preset::value_variants() {
            let theme = preset.theme();
            for gradient in [theme.spectrum, theme.spectrogram] {
                let brightness = |i: u8| match gradient.at(f32::from(i) / 50.0) {
                    Color::Rgb(red, green, blue) => {
                        0.21 * f32::from(red) + 0.72 * f32::from(green) + 0.07 * f32::from(blue)
                    }
                    other => panic!("unexpected colour {other:?}"),
                };
                let first = brightness(0);
                let last = brightness(50);
                assert!(last > first, "{preset:?}: from {first} to {last}");
                // Rounding can make equal colours differ a little.
                assert!(
                    (1..=50).all(|i| brightness(i) >= brightness(i - 1) - 1.0),
                    "{preset:?}"
                );
            }
        }
    }

    #[test]
    fn names_are_the_same_everywhere() {
        for preset in Preset::value_variants() {
            assert_eq!(
                preset.to_possible_value().unwrap().get_name(),
                preset.name()
            );
        }
    }
}
