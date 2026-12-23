//! Sources on the network, NDI and OMT alike (LASTENHEFT §6.3). lmix uses
//! this crate too, so it knows nothing of the tools.
//!
//! ```text
//!  Finder ──► ndideviceprovider ──► NDI runtime (proprietary, optional)
//!         └─► omtdeviceprovider ──► libomt
//! ```
//!
//! Each protocol runs by itself: what one lacks does not stop the other.

mod finder;
mod name;
mod protocol;
pub mod servers;

pub use finder::{Finder, Source};
pub use name::SourceName;
pub use protocol::{Missing, Protocol};
