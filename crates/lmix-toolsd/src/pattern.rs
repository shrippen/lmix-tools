use crate::stop::Stop;
use lmix_netsource::Protocol;
use lmix_tools_core::patterns::{self, Label, Pattern, Settings, Tone};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use std::error::Error;
use std::fs;
use std::path::PathBuf;

/// Send a test picture and a test tone until stopped
#[derive(clap::Args)]
pub struct Args {
    /// YAML file with the same options, e.g. "name: Stage"; a value with #
    /// needs quotes there. Options given here override it
    #[arg(long, value_name = "FILE")]
    settings: Option<PathBuf>,

    #[command(flatten)]
    options: Options,
}

/// On the command line and in the file alike.
#[derive(clap::Args, Deserialize, Default, Clone)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
struct Options {
    /// Name of the source, without the machine [default: Test Patterns]
    #[serde(deserialize_with = "given")]
    #[arg(long)]
    name: Option<String>,

    /// Picture size [default: 1920x1080]
    #[serde(deserialize_with = "given")]
    #[arg(long, value_name = "WIDTHxHEIGHT")]
    size: Option<String>,

    /// Frames per second, e.g. 50, 59.94 or 60000/1001 [default: 50]
    #[serde(deserialize_with = "given")]
    #[arg(long)]
    fps: Option<String>,

    /// Protocol to send with [default: every one that works here]
    #[serde(deserialize_with = "given")]
    #[arg(long, value_enum)]
    protocol: Option<Send>,

    /// Picture: bars75, bars100, gray, grid, circle, sharpness, motion,
    /// black or a colour as "#rrggbb", in quotes [default: bars75]
    #[serde(deserialize_with = "given")]
    #[arg(long)]
    pattern: Option<String>,

    /// Name, clock and frame counter in the picture [default: shown]
    #[serde(deserialize_with = "given")]
    #[arg(long, value_enum)]
    label: Option<Show>,

    /// Tone of 1 kHz: on all channels, or pips that count the channel
    /// [default: steady]
    #[serde(deserialize_with = "given")]
    #[arg(long, value_enum)]
    tone: Option<Sound>,

    /// Level of the tone in dBFS [default: -18]
    #[serde(deserialize_with = "given")]
    #[arg(long, allow_negative_numbers = true)]
    level: Option<f64>,

    /// Channels of the tone [default: 2]
    #[serde(deserialize_with = "given")]
    #[arg(long)]
    channels: Option<usize>,
}

#[derive(clap::ValueEnum, Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Send {
    Ndi,
    Omt,
    Both,
}

#[derive(clap::ValueEnum, Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Show {
    Shown,
    Hidden,
}

#[derive(clap::ValueEnum, Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Sound {
    Steady,
    Pips,
}

/// A key without a value is a mistake, not the default: a colour without
/// quotes is a comment in YAML.
fn given<'a, D, T>(from: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'a>,
    T: Deserialize<'a>,
{
    let value = Option::deserialize(from)?;
    if value.is_none() {
        let text = "a setting is empty; a value with # needs quotes, e.g. \"#ff8000\"";
        return Err(D::Error::custom(text));
    }
    Ok(value)
}

pub fn run(args: &Args) -> Result<(), Box<dyn Error>> {
    let settings = settings(args)?;

    let stop = Stop::on_signals()?;
    lmix_tools_core::start_engine()?;
    let tool = patterns::start(&settings)?;
    println!("Sending \"{}\"", settings.name);
    stop.wait(&tool)
}

fn settings(args: &Args) -> Result<Settings, Box<dyn Error>> {
    let file = match &args.settings {
        Some(file) => {
            let text = fs::read_to_string(file);
            let text = text.map_err(|error| format!("{}: {error}", file.display()))?;
            serde_yaml_ng::from_str(&text)
                .map_err(|error| format!("{}: {error}", file.display()))?
        }
        None => Options::default(),
    };
    args.options.clone().or(file).settings()
}

impl Options {
    fn or(self, other: Self) -> Self {
        Self {
            name: self.name.or(other.name),
            size: self.size.or(other.size),
            fps: self.fps.or(other.fps),
            protocol: self.protocol.or(other.protocol),
            pattern: self.pattern.or(other.pattern),
            label: self.label.or(other.label),
            tone: self.tone.or(other.tone),
            level: self.level.or(other.level),
            channels: self.channels.or(other.channels),
        }
    }

    fn settings(self) -> Result<Settings, Box<dyn Error>> {
        let default = Settings::default();
        let (width, height) = match &self.size {
            Some(size) => parse_size(size).ok_or_else(|| format!("{size} is no size"))?,
            None => (default.width, default.height),
        };
        let fps = match &self.fps {
            Some(fps) => parse_fps(fps).ok_or_else(|| format!("{fps} is no frame rate"))?,
            None => default.fps,
        };
        let pattern = match &self.pattern {
            Some(name) => parse_pattern(name).ok_or_else(|| format!("{name} is no pattern"))?,
            None => default.pattern,
        };

        Ok(Settings {
            name: self.name.unwrap_or(default.name),
            width,
            height,
            fps,
            protocols: match self.protocol {
                Some(Send::Ndi) => vec![Protocol::Ndi],
                Some(Send::Omt) => vec![Protocol::Omt],
                Some(Send::Both) => Protocol::ALL.to_vec(),
                None => Vec::new(),
            },
            pattern,
            label: match self.label {
                Some(Show::Hidden) => Label::Hidden,
                Some(Show::Shown) | None => Label::Shown,
            },
            tone: match self.tone {
                Some(Sound::Pips) => Tone::Pips,
                Some(Sound::Steady) | None => Tone::Steady,
            },
            level_dbfs: self.level.unwrap_or(default.level_dbfs),
            channels: self.channels.unwrap_or(default.channels),
        })
    }
}

fn parse_size(text: &str) -> Option<(usize, usize)> {
    let (width, height) = text.split_once('x')?;
    Some((width.parse().ok()?, height.parse().ok()?))
}

/// `50`, `50.0`, `60000/1001`, or the usual short form of the latter: `59.94`.
fn parse_fps(text: &str) -> Option<(i32, i32)> {
    if let Some((n, d)) = text.split_once('/') {
        return Some((n.parse().ok()?, d.parse().ok()?));
    }

    const NTSC: i32 = 1001;
    let rate: f64 = text.parse().ok()?;
    let whole = rate.ceil();
    if whole == rate {
        return Some((whole as i32, 1));
    }
    let exact = whole * 1000.0 / f64::from(NTSC);
    ((exact - rate).abs() < 0.01).then_some((whole as i32 * 1000, NTSC))
}

fn parse_pattern(text: &str) -> Option<Pattern> {
    Some(match text {
        "bars75" => Pattern::Bars75,
        "bars100" => Pattern::Bars100,
        "gray" => Pattern::Gray,
        "grid" => Pattern::Grid,
        "circle" => Pattern::Circle,
        "sharpness" => Pattern::Sharpness,
        "motion" => Pattern::Motion,
        "black" => Pattern::Black,
        color => {
            let digits = color.strip_prefix('#')?;
            if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            let [_, r, g, b] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
            Pattern::Color([r, g, b])
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_rates_are_read_the_usual_ways() {
        assert_eq!(parse_fps("50"), Some((50, 1)));
        assert_eq!(parse_fps("50.0"), Some((50, 1)));
        assert_eq!(parse_fps("59.94"), Some((60_000, 1001)));
        assert_eq!(parse_fps("29.97"), Some((30_000, 1001)));
        assert_eq!(parse_fps("23.976"), Some((24_000, 1001)));
        assert_eq!(parse_fps("60000/1001"), Some((60_000, 1001)));
        assert_eq!(parse_fps("12.5"), None);
        assert_eq!(parse_fps("fast"), None);
    }

    #[test]
    fn colours_are_red_green_blue() {
        assert_eq!(
            parse_pattern("#ff8000"),
            Some(Pattern::Color([255, 128, 0]))
        );
        for wrong in ["#ff80", "ff8000", "#gg0000", "#+f8000", "stripes"] {
            assert_eq!(parse_pattern(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn the_command_line_overrides_the_file() {
        let file: Options =
            serde_yaml_ng::from_str("name: File\nprotocol: omt\nlevel: -20\nfps: 25").unwrap();
        let line = Options {
            name: Some("Line".to_owned()),
            ..Options::default()
        };

        let settings = line.or(file).settings().unwrap();

        assert_eq!(settings.name, "Line");
        assert_eq!(settings.level_dbfs, -20.0);
        assert_eq!(settings.fps, (25, 1));
        assert_eq!(settings.protocols, [Protocol::Omt]);
    }

    #[test]
    fn a_colour_without_quotes_is_no_silent_default() {
        // YAML takes the colour for a comment.
        let read = serde_yaml_ng::from_str::<Options>;
        let error = read("pattern: #ff8000").err().expect("an empty value");
        assert!(error.to_string().contains("quotes"), "{error}");
        assert!(read("level:").is_err() && read("tone:").is_err());

        let options = read("pattern: \"#ff8000\"").unwrap();
        assert_eq!(options.pattern.as_deref(), Some("#ff8000"));
    }

    #[test]
    fn a_misspelt_setting_is_no_silent_default() {
        assert!(serde_yaml_ng::from_str::<Options>("nmae: Stage").is_err());
    }
}
