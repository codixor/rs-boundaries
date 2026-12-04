//! Apply checked-in cell replacements to an exact upstream snapshot.
//!
//! Each delta contains its source SHA-256, the area for the new AQ entry,
//! and sorted (index, length, complete v2 cell) records in big-endian order.
//! Only built-in deltas are decoded. The normal builder validates the result.
use super::{Error, MAX_SOURCE, Result, Source, budget, from_bytes};
use sha2::{Digest, Sha256};

pub(super) fn build(bytes: &[u8]) -> Result<Vec<u8>> {
    budget(bytes.len(), MAX_SOURCE)?;
    let mut src = Source(bytes);
    if src.short()? != 2 {
        return Err(Error::Format);
    }
    let count = src.count()?;
    let dict = src.0;
    for _ in 0..count {
        src.id()?;
        src.take(8)?;
    }
    let dict = &dict[..dict.len() - src.0.len()];
    let width = src.count()?;
    let cells = src.count()?;
    let compressed: &[u8] = match width {
        60 => include_bytes!("60.delta.lz4"),
        180 => include_bytes!("180.delta.lz4"),
        360 => include_bytes!("360.delta.lz4"),
        _ => return Err(Error::InvalidData),
    };
    let delta =
        lz4_flex::block::decompress_size_prepended(compressed).map_err(|_| Error::InvalidData)?;
    let mut patch = Source(&delta);
    if patch.take(32)? != &Sha256::digest(bytes)[..] {
        return Err(Error::InvalidData);
    }
    let mut out = 2u16.to_be_bytes().to_vec();
    out.extend(((count + 1) as u32).to_be_bytes());
    out.extend(dict);
    out.extend(b"\0\x02AQ");
    out.extend(patch.take(8)?);
    out.extend((width as u32).to_be_bytes());
    out.extend((cells as u32).to_be_bytes());
    let mut remaining = patch.count()?;
    let mut next = patch.count()?;
    for i in 0..cells {
        let before = src.0;
        for _ in 0..src.byte()? {
            src.id()?;
        }
        for _ in 0..src.byte()? {
            src.id()?;
            src.polygon()?;
        }
        if i == next {
            let len = patch.count()?;
            out.extend(patch.take(len)?);
            remaining = remaining.checked_sub(1).ok_or(Error::InvalidData)?;
            next = if remaining == 0 {
                cells
            } else {
                patch.count()?
            };
        } else {
            out.extend(&before[..before.len() - src.0.len()]);
        }
    }
    if remaining != 0 || !patch.0.is_empty() || !src.0.is_empty() {
        return Err(Error::InvalidData);
    }
    from_bytes(&out)
}
