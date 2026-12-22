//! Sources on the network, NDI and OMT alike (LASTENHEFT §6.3). lmix uses
//! this crate too, so it knows nothing of the tools.

use std::fmt;

/// The name both protocols announce: `Machine (Channel)`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SourceName {
    pub machine: String,
    pub channel: String,
}

impl SourceName {
    /// Splits at the first ` (`, as a machine name holds none:
    /// `STUDIO (Cam (wide))` is channel `Cam (wide)` on `STUDIO`.
    /// `None` when the text is not of this form.
    pub fn parse(full: &str) -> Option<Self> {
        let (machine, rest) = full.split_once(" (")?;
        let channel = rest.strip_suffix(')')?;

        if machine.is_empty() || channel.is_empty() {
            return None;
        }

        Some(Self {
            machine: machine.to_owned(),
            channel: channel.to_owned(),
        })
    }
}

impl fmt::Display for SourceName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.machine, self.channel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_survives_the_round_trip() {
        let name = SourceName::parse("STUDIO (Cam (wide))").unwrap();

        assert_eq!(name.machine, "STUDIO");
        assert_eq!(name.channel, "Cam (wide)");
        assert_eq!(name.to_string(), "STUDIO (Cam (wide))");
    }

    #[test]
    fn other_text_is_no_name() {
        for text in [
            "",
            "STUDIO",
            "STUDIO (",
            "STUDIO ()",
            " (Cam)",
            "STUDIO (Cam",
        ] {
            assert_eq!(SourceName::parse(text), None, "{text:?}");
        }
    }
}
