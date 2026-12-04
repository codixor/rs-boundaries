//! Offline reverse geocoding with one immutable boundary pack.
//!
//! Open a [release pack](https://github.com/codixor/rs-boundaries/releases)
//! once and reuse it across threads. A point may have zero or multiple IDs.
//!
//! ```no_run
//! use rs_boundaries::Boundaries;
//! let db = Boundaries::open("boundaries.bin")?;
//! let ids: Vec<_> = db.ids(33.0, -97.0)?.collect();
//! assert_eq!(ids, ["US-TX", "US"]);
//! # Ok::<(), rs_boundaries::Error>(())
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]
mod borders;
#[cfg(feature = "build")]
pub mod builder;
mod confidence;
#[cfg(feature = "geoip")]
pub use confidence::GeoIpEvidence;
mod error;
#[cfg(feature = "geojson")]
pub mod geojson;
mod index;
pub use confidence::{CountryEvidence, CountryPolicy, CountryStatus};
pub use error::Error;
pub use index::{Boundaries, Bounds};

use std::io::Read;
const MAX_RAW: usize = 2 << 20;
const MAX_FILE: usize = MAX_RAW + MAX_RAW / 10;
const MAGIC: &[u8; 4] = b"CBX2";
fn read_limit(reader: impl Read, limit: usize) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    reader.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(Error::TooLarge);
    }
    Ok(bytes)
}
fn budget(value: usize, max: usize) -> Result<usize, Error> {
    if value > max {
        Err(Error::TooLarge)
    } else {
        Ok(value)
    }
}
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
#[cfg(any(feature = "build", test))]
fn pack(raw: &[u8]) -> Result<Vec<u8>, Error> {
    if raw.is_empty() || raw.len() > MAX_RAW {
        return Err(Error::TooLarge);
    }
    let mut bytes = MAGIC.to_vec();
    bytes.extend((raw.len() as u32).to_le_bytes());
    bytes.extend(crc32fast::hash(raw).to_le_bytes());
    bytes.extend(lz4_flex::block::compress(raw));
    Ok(bytes)
}
#[cfg(test)]
mod checks;
