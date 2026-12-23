//! The options from the command line and from the last time.
//!
//! ```text
//!  ~/.config/lmix-tools/monitor.yaml         the only monitor
//!  ~/.config/lmix-tools/monitor-<name>.yaml  one of several (TGM.6)
//! ```

use crate::session::{Fullscreen, Net, Options};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::{env, fs, io};

/// NDI and OMT tools with a window
#[derive(clap::Parser, Debug, Clone, Default)]
#[command(version)]
pub struct Args {
    /// Source to show: MACHINE (Name) [default: the last one]
    #[arg(long)]
    pub source: Option<String>,

    /// Source by its address, host:port, e.g. behind a router
    #[arg(long, conflicts_with = "source")]
    pub address: Option<String>,

    /// Protocol of --source or --address [default: omt]
    #[arg(long, value_enum)]
    pub protocol: Option<Net>,

    /// Fill one screen, or all of them
    #[arg(long, value_enum)]
    pub fullscreen: Option<Fullscreen>,

    /// Keeps the settings apart from those of other monitors
    #[arg(long, value_parser = plain)]
    pub name: Option<String>,
}

/// It becomes part of a file's name.
fn plain(name: &str) -> Result<String, String> {
    let good = |c: char| c.is_alphanumeric() || "-_".contains(c);
    if name.is_empty() || !name.chars().all(good) {
        return Err("letters, digits, - and _".to_owned());
    }
    Ok(name.to_owned())
}

static ARGS: OnceLock<Args> = OnceLock::new();

/// Before QML makes its first `MonitorCore`.
pub fn set_args(args: Args) {
    ARGS.set(args).expect("set once, in main");
}

fn args() -> Args {
    ARGS.get().cloned().unwrap_or_default()
}

/// What was kept, with the command line over it.
pub fn start_options() -> Options {
    let kept = read().unwrap_or_else(|error| {
        eprintln!("The settings are not read: {error}");
        Options::default()
    });
    apply(&args(), kept)
}

fn apply(args: &Args, mut options: Options) -> Options {
    let source = args.source.as_ref().or(args.address.as_ref());
    if let Some(source) = source {
        options.source.clone_from(source);
        options.by_address = args.address.is_some();
        options.protocol = args.protocol.unwrap_or(Net::Omt);
    }
    if let Some(fullscreen) = args.fullscreen {
        options.view.fullscreen = fullscreen;
    }
    options
}

fn read() -> io::Result<Options> {
    let text = match fs::read_to_string(file()?) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Options::default()),
        other => other?,
    };
    serde_yaml_ng::from_str(&text).map_err(io::Error::other)
}

pub fn save(options: &Options) -> io::Result<()> {
    let text = serde_yaml_ng::to_string(options).map_err(io::Error::other)?;
    write(&file()?, &text)
}

fn write(file: &Path, text: &str) -> io::Result<()> {
    fs::create_dir_all(file.parent().expect("it lies in a folder"))?;
    // A link stays one; what it points at changes.
    let file = fs::canonicalize(file).unwrap_or_else(|_| file.to_owned());
    // Whole or not at all: a second monitor may start right now.
    let new = file.with_extension("new");
    fs::write(&new, text)?;
    fs::rename(new, file)
}

fn file() -> io::Result<PathBuf> {
    let folder = |name| env::var_os(name).filter(|value| !value.is_empty());
    let config = folder("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(folder("HOME")?).join(".config")))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;

    let name = match args().name {
        Some(name) => format!("monitor-{name}.yaml"),
        None => "monitor.yaml".to_owned(),
    };
    Ok(config.join("lmix-tools").join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_stays_one() {
        let folder = PathBuf::from(env!("OUT_DIR")).join("link");
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let (kept, link) = (folder.join("kept.yaml"), folder.join("monitor.yaml"));
        fs::write(&kept, "old").unwrap();
        std::os::unix::fs::symlink(&kept, &link).unwrap();

        write(&link, "new").unwrap();

        assert!(link.is_symlink());
        assert_eq!(fs::read_to_string(&kept).unwrap(), "new");
    }

    #[test]
    fn the_command_line_goes_over_the_kept_options() {
        let kept = Options {
            source: "A (1)".to_owned(),
            protocol: Net::Ndi,
            volume_db: -6.0,
            ..Options::default()
        };
        assert_eq!(apply(&Args::default(), kept.clone()), kept);

        let args = Args {
            address: Some("10.0.0.7:6400".to_owned()),
            ..Args::default()
        };
        let options = apply(&args, kept);
        assert_eq!(options.source, "10.0.0.7:6400");
        assert_eq!((options.by_address, options.protocol), (true, Net::Omt));
        assert_eq!(options.volume_db, -6.0);
    }

    #[test]
    fn options_survive_the_file() {
        let options = Options {
            source: "A (1)".to_owned(),
            ..Options::default()
        };
        let text = serde_yaml_ng::to_string(&options).unwrap();
        assert_eq!(serde_yaml_ng::from_str::<Options>(&text).unwrap(), options);
        // Files of an older version lack what came later.
        assert!(
            serde_yaml_ng::from_str::<Options>("muted: true")
                .unwrap()
                .muted
        );
    }

    #[test]
    fn a_name_stays_in_the_folder() {
        assert!(plain("left_2").is_ok());
        assert!(plain("../x").is_err() && plain("").is_err());
    }
}
