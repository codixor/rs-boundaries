use std::{fmt, io};

/// Failures are independent of the input path and do not echo file contents.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// Opening, reading or writing failed.
    Io(io::Error),
    /// File or expanded data exceeds a supported size.
    TooLarge,
    /// Unrecognized format or version.
    Format,
    /// Invalid lengths, references, geometry encoding or trailing bytes.
    InvalidData,
    /// Invalid LZ4 block or decoded length.
    Compression,
    /// The decoded content failed its CRC check.
    Checksum,
    /// Latitude must be in [-90, 90] and both coordinates finite.
    Coordinate,
    /// South exceeds north or a bound is invalid.
    Bounds,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Io(e) => return e.fmt(f),
            Self::TooLarge => "boundary data exceeds the supported limit",
            Self::Format => "unsupported boundary format or version",
            Self::InvalidData => "invalid or incomplete boundary data",
            Self::Compression => "invalid LZ4 block or decoded length",
            Self::Checksum => "boundary checksum mismatch",
            Self::Coordinate => "invalid latitude or longitude",
            Self::Bounds => "invalid geographic bounds",
        })
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
