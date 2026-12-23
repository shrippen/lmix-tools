//! Discovery servers: the list of sources without mDNS, e.g. across
//! subnets. NDI's and OMT's libraries read them from their own settings
//! files, so one setting holds for every program of this user.
//!
//! ```text
//!  NDI  ~/.ndi/ndi-config.v1.json   ndi.networks.discovery   several
//!  OMT  ~/.OMT/settings.xml         DiscoveryServer          one
//! ```

use crate::Protocol;
use serde_json::{json, Value};
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::{env, fs};

const NDI_FOLDER: &str = "NDI_CONFIG_DIR";
const NDI_FILE: &str = "ndi-config.v1.json";
const OMT_FOLDER: &str = "OMT_STORAGE_PATH";
const OMT_FILE: &str = "settings.xml";
const OMT_SCHEME: &str = "omt://";

/// The servers in use, as `host` or `host:port`; empty: mDNS alone.
pub fn get(protocol: Protocol) -> Result<Vec<String>> {
    let text = read(&file(protocol)?)?;
    match protocol {
        Protocol::Ndi => ndi::get(&text),
        Protocol::Omt => omt::get(&text),
    }
}

/// New servers for a protocol, checked and not yet written.
pub struct Change {
    file: PathBuf,
    text: String,
}

impl Change {
    /// Every other setting in the file stays.
    pub fn new(protocol: Protocol, servers: &[String]) -> Result<Self> {
        for server in servers {
            check(server)?;
        }
        if protocol == Protocol::Omt && servers.len() > 1 {
            return Err(invalid("OMT knows only one discovery server"));
        }

        let file = file(protocol)?;
        let old = read(&file)?;
        let text = match protocol {
            Protocol::Ndi => ndi::set(&old, servers)?,
            Protocol::Omt => omt::set(&old, servers.first())?,
        };
        Ok(Self { file, text })
    }

    /// Programs that start from now on use them.
    pub fn write(&self) -> Result<()> {
        write(&self.file, &self.text)
    }
}

fn file(protocol: Protocol) -> Result<PathBuf> {
    let (variable, folder, name) = match protocol {
        Protocol::Ndi => (NDI_FOLDER, ".ndi", NDI_FILE),
        Protocol::Omt => (OMT_FOLDER, ".OMT", OMT_FILE),
    };
    let set = |name| env::var_os(name).filter(|value| !value.is_empty());

    if let Some(folder) = set(variable) {
        return Ok(PathBuf::from(folder).join(name));
    }
    let home = set("HOME").ok_or_else(|| Error::new(ErrorKind::NotFound, "HOME is not set"))?;
    Ok(PathBuf::from(home).join(folder).join(name))
}

/// A file that is not there reads as empty.
fn read(file: &Path) -> Result<String> {
    match fs::read_to_string(file) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        other => other,
    }
}

/// Other programs read the file at any time, so it changes at once. A link
/// stays one; what it points at changes.
fn write(file: &Path, text: &str) -> Result<()> {
    let target = target(file);
    let file = target.as_path();
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = file.with_extension("new");
    fs::write(&new, text)?;
    fs::rename(new, file)
}

/// Where a link leads, even when nothing is there yet.
fn target(file: &Path) -> PathBuf {
    const MAX_LINKS: usize = 40;

    let mut file = file.to_owned();
    for _ in 0..MAX_LINKS {
        let Ok(next) = fs::read_link(&file) else {
            break;
        };
        file = file.parent().unwrap_or(Path::new("")).join(next);
    }
    file
}

/// `host`, `host:port` or `[ipv6]:port`. Nothing that would need escaping in
/// JSON, XML or NDI's comma list passes.
fn check(server: &str) -> Result<()> {
    let plain = |c: char| c.is_ascii_alphanumeric() || ".-:[]_".contains(c);
    if server.is_empty() || !server.chars().all(plain) {
        return Err(invalid(&format!("\"{server}\" is no host or host:port")));
    }
    Ok(())
}

fn invalid(text: &str) -> Error {
    Error::new(ErrorKind::InvalidInput, text)
}

mod ndi {
    use super::*;

    const PATH: &str = "/ndi/networks/discovery";

    fn parse(text: &str) -> Result<Value> {
        if text.trim().is_empty() {
            return Ok(json!({}));
        }
        serde_json::from_str(text).map_err(|error| broken(NDI_FILE, &error.to_string()))
    }

    pub fn get(text: &str) -> Result<Vec<String>> {
        let settings = parse(text)?;
        let list = settings.pointer(PATH).and_then(Value::as_str);
        Ok(list
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|server| !server.is_empty())
            .map(str::to_owned)
            .collect())
    }

    pub fn set(text: &str, servers: &[String]) -> Result<String> {
        let mut settings = parse(text)?;

        let mut place = &mut settings;
        for key in PATH.split('/').skip(1) {
            if place.is_null() {
                *place = json!({});
            }
            let object = place.as_object_mut();
            let object = object.ok_or_else(|| broken(NDI_FILE, &format!("{key} has no place")))?;
            place = object.entry(key).or_insert(Value::Null);
        }
        *place = servers.join(",").into();

        Ok(format!("{settings:#}\n"))
    }
}

/// Edited as text at the places the parser finds, so comments and layout
/// stay.
mod omt {
    use super::*;
    use roxmltree::{Document, Node};

    const ROOT: &str = "Settings";
    const SERVER: &str = "DiscoveryServer";

    fn parse(text: &str) -> Result<Document<'_>> {
        let document = Document::parse(text);
        let document = document.map_err(|error| broken(OMT_FILE, &error.to_string()))?;
        if !document.root_element().has_tag_name(ROOT) {
            return Err(broken(OMT_FILE, "no <Settings>"));
        }
        Ok(document)
    }

    /// The first one: libomt reads no other.
    fn server<'a, 'b>(document: &'a Document<'b>) -> Option<Node<'a, 'b>> {
        let mut settings = document.root_element().children();
        settings.find(|setting| setting.has_tag_name(SERVER))
    }

    pub fn get(text: &str) -> Result<Vec<String>> {
        if text.trim().is_empty() {
            return Ok(Vec::new());
        }
        let document = parse(text)?;
        let address = server(&document).and_then(|server| server.text());
        let address = address.unwrap_or_default().trim();
        let address = address.strip_prefix(OMT_SCHEME).unwrap_or(address);
        Ok(match address {
            "" => Vec::new(),
            address => vec![address.to_owned()],
        })
    }

    pub fn set(text: &str, address: Option<&String>) -> Result<String> {
        let address = address.map_or(String::new(), |address| format!("{OMT_SCHEME}{address}"));
        let element = format!("<{SERVER}>{address}</{SERVER}>");
        let whole = format!("<{ROOT}>\n  {element}\n</{ROOT}>");
        if text.trim().is_empty() {
            return Ok(format!("{whole}\n"));
        }

        let document = parse(text)?;
        let root = document.root_element();
        let (place, new) = match (server(&document), root.last_child()) {
            (Some(server), _) => (server.range(), element),
            (None, Some(last)) => {
                let end = last.range().end;
                (end..end, format!("  {element}\n"))
            }
            // `<Settings/>` or `<Settings></Settings>`
            (None, None) => (root.range(), whole),
        };
        Ok(format!(
            "{}{new}{}",
            &text[..place.start],
            &text[place.end..]
        ))
    }
}

fn broken(file: &str, reason: &str) -> Error {
    Error::new(
        ErrorKind::InvalidData,
        format!("{file} is broken: {reason}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(servers: &[&str]) -> Vec<String> {
        servers.iter().map(|server| server.to_string()).collect()
    }

    #[test]
    fn ndi_servers_change_and_the_rest_stays() {
        let old = r#"{"ndi": {"machinename": "STAGE", "networks": {"ips": "10.0.0.7"}}}"#;
        assert_eq!(ndi::get(old).unwrap(), list(&[]));

        let servers = list(&["10.0.0.1", "10.0.0.2:5960"]);
        let new = ndi::set(old, &servers).unwrap();

        assert_eq!(ndi::get(&new).unwrap(), servers);
        assert!(new.contains("STAGE") && new.contains("10.0.0.7"), "{new}");
        assert_eq!(ndi::get(&ndi::set(&new, &[]).unwrap()).unwrap(), list(&[]));
    }

    #[test]
    fn the_omt_server_changes_and_the_rest_stays() {
        let old = "<Settings>\n  <NetworkPortStart>7000</NetworkPortStart>\n</Settings>";
        assert_eq!(omt::get(old).unwrap(), list(&[]));

        let new = omt::set(old, Some(&"10.0.0.1:6399".into())).unwrap();
        assert!(new.contains("<DiscoveryServer>omt://10.0.0.1:6399</DiscoveryServer>"));
        assert!(new.contains("7000"), "{new}");
        assert_eq!(omt::get(&new).unwrap(), list(&["10.0.0.1:6399"]));

        let newer = omt::set(&new, Some(&"host".into())).unwrap();
        assert_eq!(omt::get(&newer).unwrap(), list(&["host"]));
        assert_eq!(newer.matches("<DiscoveryServer>").count(), 1);
        assert_eq!(
            omt::get(&omt::set(&newer, None).unwrap()).unwrap(),
            list(&[])
        );
    }

    #[test]
    fn a_first_file_is_whole() {
        for old in ["", "<Settings />"] {
            let new = omt::set(old, Some(&"host".into())).unwrap();
            assert!(new.starts_with("<Settings>") && new.trim_end().ends_with("</Settings>"));
        }
        let new = ndi::set("", &list(&["host"])).unwrap();
        assert_eq!(ndi::get(&new).unwrap(), list(&["host"]));
    }

    /// Files edited by hand.
    #[test]
    fn every_way_to_write_the_omt_file_is_understood() {
        for old in [
            "<Settings/>",
            "<Settings></Settings>",
            "<Settings><DiscoveryServer/></Settings>",
            "<Settings>\n  <!-- <DiscoveryServer>omt://old</DiscoveryServer> -->\n</Settings>",
            "<?xml version=\"1.0\"?>\n<Settings>\n  <DiscoveryServer >x</DiscoveryServer >\n</Settings>",
        ] {
            let new = omt::set(old, Some(&"host".into())).unwrap();
            assert_eq!(omt::get(&new).unwrap(), list(&["host"]), "{new}");
            assert_eq!(new.contains("<!--"), old.contains("<!--"), "{new}");
        }
    }

    #[test]
    fn a_linked_file_stays_linked() {
        let folder = env::temp_dir().join(format!("lmix-servers-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (file, link) = (folder.join("file"), folder.join("link"));
        // As dotfiles do it: relative, and the file comes later.
        std::os::unix::fs::symlink("file", &link).unwrap();

        write(&link, "new").unwrap();

        assert!(link.is_symlink());
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_broken_file_is_left_alone() {
        assert!(ndi::set("{", &[]).is_err());
        assert!(ndi::set(r#"{"ndi": 1}"#, &[]).is_err());
        assert!(omt::set("nonsense", None).is_err());
    }

    #[test]
    fn a_server_is_a_host_with_or_without_a_port() {
        for good in ["studio-pc.local", "10.0.0.1:5959", "[fd00::1]:6399"] {
            assert!(check(good).is_ok(), "{good}");
        }
        for bad in ["", "a,b", "a b", "<x>", "a\"b"] {
            assert!(check(bad).is_err(), "{bad}");
        }
    }
}
