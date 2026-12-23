//! One monitor window: its options, its screens, and the running monitor
//! between them.

use crate::screen::Screen;
use lmix_netsource::{Finder, Protocol, Source};
use lmix_tools_core::devices::{self, Way};
use lmix_tools_core::monitor::{self, Monitor, Pace, Scan, Signal, Speaker, Stream, Tally};
use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::time::{Duration, Instant};

/// After trouble the source is tried again this much later.
const RETRY: Duration = Duration::from_secs(2);

/// What the user chose; kept as YAML, spoken to QML as JSON.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Options {
    /// Empty: none chosen.
    pub source: String,
    pub protocol: Net,
    /// `source` is an address, not a name.
    pub by_address: bool,
    pub proxy: bool,
    pub immediate: bool,
    /// Sound output; empty: the system's.
    pub output: String,
    pub muted: bool,
    pub volume_db: f64,
    pub view: View,
}

/// How the window looks: QML's own business, kept here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct View {
    /// Safe areas of EBU R 95.
    pub safe: bool,
    /// Mask: "", "4:3" or "1:1".
    pub mask: String,
    pub cross: bool,
    pub values: bool,
    pub meters: bool,
    pub tally: bool,
    pub style: Style,
    pub fullscreen: Fullscreen,
    pub on_top: bool,
    pub frameless: bool,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum Fullscreen {
    Off,
    One,
    All,
}

/// The look of the controls (agent.md); the picture's ground stays dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Style {
    Kante,
    KanteLight,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Net {
    Ndi,
    Omt,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            source: String::new(),
            protocol: Net::Omt,
            by_address: false,
            proxy: false,
            immediate: false,
            output: String::new(),
            muted: false,
            volume_db: 0.0,
            view: View::default(),
        }
    }
}

impl Default for View {
    fn default() -> Self {
        Self {
            safe: false,
            mask: String::new(),
            cross: false,
            values: false,
            meters: true,
            tally: true,
            style: Style::Kante,
            fullscreen: Fullscreen::Off,
            on_top: false,
            frameless: false,
            x: None,
            y: None,
            width: 960,
            height: 600,
        }
    }
}

impl From<Net> for Protocol {
    fn from(net: Net) -> Self {
        match net {
            Net::Ndi => Self::Ndi,
            Net::Omt => Self::Omt,
        }
    }
}

impl From<Protocol> for Net {
    fn from(protocol: Protocol) -> Self {
        match protocol {
            Protocol::Ndi => Self::Ndi,
            Protocol::Omt => Self::Omt,
        }
    }
}

impl Options {
    /// `None`: nothing chosen.
    fn monitor(&self) -> Option<monitor::Settings> {
        if self.source.is_empty() {
            return None;
        }
        let find = if self.by_address {
            Source::at
        } else {
            Source::named
        };

        Some(monitor::Settings {
            source: find(self.protocol.into(), &self.source),
            stream: if self.proxy {
                Stream::Proxy
            } else {
                Stream::Full
            },
            pace: if self.immediate {
                Pace::Immediate
            } else {
                Pace::Even
            },
            output: Some(self.output.clone()).filter(|output| !output.is_empty()),
            speaker: self.speaker(),
            volume_db: self.volume_db,
        })
    }

    fn speaker(&self) -> Speaker {
        if self.muted {
            Speaker::Muted
        } else {
            Speaker::On
        }
    }

    /// The same connection, apart from volume and looks?
    fn same_connection(&self, other: &Self) -> bool {
        let connection = |options: &Self| Self {
            muted: false,
            volume_db: 0.0,
            view: View::default(),
            ..options.clone()
        };
        connection(self) == connection(other)
    }
}

/// What QML shows. Words and units are QML's, in the user's language.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub sources: Vec<Listed>,
    /// What a protocol lacks, with the way to get it.
    pub missing: Vec<Lack>,
    pub outputs: Vec<String>,
    /// "none" (no source chosen), "waiting", "present" or "lost"
    pub signal: &'static str,
    /// Why the source is not shown; empty when it is.
    pub trouble: String,
    pub picture: Option<Picture>,
    pub sound: Option<Sound>,
    pub pictures_per_second: f64,
    pub lost: u64,
    pub outages: u64,
    pub megabits: Option<f64>,
    /// dBFS per channel; `null` for silence.
    pub peaks: Vec<f64>,
    /// "unknown", "off", "preview" or "program"
    pub tally: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Listed {
    pub protocol: Net,
    pub name: String,
    pub machine: String,
    pub channel: String,
}

#[derive(Debug, Serialize)]
pub struct Lack {
    pub protocol: Net,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub interlaced: bool,
}

#[derive(Debug, Serialize)]
pub struct Sound {
    pub rate: u32,
    pub channels: usize,
}

pub struct Session {
    options: Options,
    screens: Vec<Screen>,
    finder: Finder,
    outputs: Vec<String>,
    monitor: Option<Monitor>,
    trouble: String,
    /// When to try again.
    retry: Option<Instant>,
}

impl Session {
    pub fn new(options: Options) -> Self {
        Self {
            options,
            screens: Vec::new(),
            finder: Finder::start(),
            outputs: Vec::new(),
            monitor: None,
            trouble: String::new(),
            retry: None,
        }
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    /// # Safety
    /// `item` is a `GstGLQt6VideoItem` that lives until `remove_screen`.
    pub unsafe fn add_screen(&mut self, item: *mut c_void) {
        // SAFETY: passed on.
        self.screens.push(unsafe { Screen::new(item) });
        self.restart();
    }

    pub fn remove_screen(&mut self, item: *mut c_void) {
        // Nothing may draw into it any more.
        self.monitor = None;
        self.screens.retain(|screen| !screen.is(item));
        self.restart();
    }

    pub fn set_options(&mut self, options: Options) {
        let same = self.options.same_connection(&options);
        self.options = options;
        if !same {
            self.restart();
            return;
        }
        if let Some(monitor) = &self.monitor {
            monitor.set_volume(self.options.volume_db);
            monitor.set_speaker(self.options.speaker());
        }
    }

    /// Takes a moment, so it is not part of `state`.
    pub fn find_outputs(&mut self) {
        self.outputs = devices::names(Way::Output);
    }

    fn restart(&mut self) {
        // The old one goes first: both would draw into the same items.
        self.monitor = None;
        self.retry = None;
        self.trouble.clear();

        let Some(settings) = self.options.monitor() else {
            return;
        };
        if self.screens.is_empty() {
            return;
        }
        let sinks: Result<_, _> = self.screens.iter().map(Screen::sink).collect();
        match sinks.and_then(|sinks| Monitor::start(&settings, sinks)) {
            Ok(monitor) => self.monitor = Some(monitor),
            Err(error) => self.fail(error.to_string()),
        }
    }

    fn fail(&mut self, trouble: String) {
        self.monitor = None;
        self.trouble = trouble;
        self.retry = Some(Instant::now() + RETRY);
    }

    pub fn state(&mut self) -> State {
        let trouble = self
            .monitor
            .as_ref()
            .and_then(|monitor| monitor.watch(Duration::ZERO).err());
        if let Some(trouble) = trouble {
            self.fail(trouble.to_string());
        }
        if self.retry.is_some_and(|retry| Instant::now() >= retry) {
            // Shown until it works again.
            let trouble = self.trouble.clone();
            self.restart();
            if self.monitor.is_some() {
                self.trouble = trouble;
            }
        }
        self.read()
    }

    fn read(&mut self) -> State {
        let monitor = self.monitor.as_ref();
        let values = monitor.map(Monitor::values).unwrap_or_default();
        if values.signal == Signal::Present {
            self.trouble.clear();
        }

        State {
            sources: self.finder.sources().iter().map(Listed::of).collect(),
            missing: self.finder.missing().iter().map(Lack::of).collect(),
            outputs: self.outputs.clone(),
            signal: match values.signal {
                _ if self.options.source.is_empty() => "none",
                Signal::Waiting => "waiting",
                Signal::Present => "present",
                Signal::Lost => "lost",
            },
            trouble: self.trouble.clone(),
            picture: values.picture.map(|picture| Picture {
                width: picture.width,
                height: picture.height,
                fps: f64::from(picture.fps.0) / f64::from(picture.fps.1),
                interlaced: picture.scan == Scan::Interlaced,
            }),
            sound: values.sound.map(|sound| Sound {
                rate: sound.rate,
                channels: sound.channels,
            }),
            pictures_per_second: values.pictures_per_second,
            lost: values.lost,
            outages: values.outages,
            megabits: monitor.and_then(Monitor::megabits),
            peaks: values.peaks_dbfs,
            tally: match monitor.map_or(Tally::Unknown, Monitor::tally) {
                Tally::Unknown => "unknown",
                Tally::Off => "off",
                Tally::Preview => "preview",
                Tally::Program => "program",
            },
        }
    }
}

impl Listed {
    fn of(source: &Source) -> Self {
        let name = source.name();
        Self {
            protocol: source.protocol.into(),
            name: source.full_name.clone(),
            machine: name
                .as_ref()
                .map(|name| name.machine.clone())
                .unwrap_or_default(),
            channel: name.map_or_else(|| source.full_name.clone(), |name| name.channel),
        }
    }
}

impl Lack {
    fn of(missing: &lmix_netsource::Missing) -> Self {
        Self {
            protocol: missing.protocol().into(),
            text: missing.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_volume_and_looks_keep_the_connection() {
        let options = Options::default();

        let mut louder = options.clone();
        louder.volume_db = 6.0;
        louder.muted = true;
        louder.view.cross = true;
        assert!(options.same_connection(&louder));

        let mut other = options.clone();
        other.proxy = true;
        assert!(!options.same_connection(&other));
    }

    #[test]
    fn a_source_is_asked_for_by_its_name_or_its_address() {
        let mut options = Options::default();
        assert!(options.monitor().is_none());

        options.source = "10.0.0.7:6400".to_owned();
        options.by_address = true;
        let source = options.monitor().unwrap().source;
        assert_eq!(source, Source::at(Protocol::Omt, "10.0.0.7:6400"));
    }
}
