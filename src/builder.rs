//! Deterministic conversion from country-boundaries v2 big-endian raster files.
//! The input must already contain clipped cells. No network or Java runtime is used.
use crate::{Boundaries, Error, MAX_RAW, budget, pack, read_limit, valid_id};
use std::{
    collections::{BTreeMap, HashMap},
    io::Read,
};

pub(crate) const MAX_SOURCE: usize = 16 << 20;
type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy)]
struct Source<'a>(&'a [u8]);
impl<'a> Source<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (head, tail) = self.0.split_at_checked(n).ok_or(Error::InvalidData)?;
        self.0 = tail;
        Ok(head)
    }
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take(N)?.try_into().map_err(|_| Error::InvalidData)
    }
    fn byte(&mut self) -> Result<usize> {
        Ok(self.bytes::<1>()?[0] as usize)
    }
    fn short(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.bytes()?))
    }
    fn count(&mut self) -> Result<usize> {
        Ok(u32::from_be_bytes(self.bytes()?) as usize)
    }
    fn id(&mut self) -> Result<&'a str> {
        let n = budget(self.short()? as usize, 32)?;
        let id = std::str::from_utf8(self.take(n)?).map_err(|_| Error::InvalidData)?;
        if !valid_id(id) {
            return Err(Error::InvalidData);
        }
        Ok(id)
    }
    fn ring_len(&mut self) -> Result<usize> {
        let n = self.count()?;
        if budget(n, 65536)? < 3 {
            return Err(Error::InvalidData);
        }
        Ok(n)
    }
    // Keep borrowed geometry until candidates have been sorted by source area.
    fn polygon(&mut self) -> Result<Self> {
        let start = *self;
        for _ in 0..2 {
            for _ in 0..self.byte()? {
                let n = self.ring_len()?;
                self.take(4 * n)?;
            }
        }
        Ok(start)
    }
}
fn var(out: &mut Vec<u8>, mut n: usize) {
    while n >= 128 {
        out.push((n as u8) | 128);
        n >>= 7
    }
    out.push(n as u8)
}
#[derive(Default, PartialEq)]
struct Cell {
    body: Vec<u8>,
    coords: Vec<u8>,
}
impl Cell {
    fn append(&self, run: usize, body: &mut Vec<u8>, coords: &mut Vec<u8>) -> Result<()> {
        var(body, run);
        body.extend(&self.body);
        coords.extend(&self.coords);
        if body.len() + coords.len() > MAX_RAW {
            return Err(Error::TooLarge);
        }
        Ok(())
    }
    fn polygon(
        &mut self,
        mut src: Source<'_>,
        seen: &mut HashMap<(u16, u16), usize>,
    ) -> Result<()> {
        fn tag(n: u16) -> u8 {
            match n {
                0 => 1,
                65535 => 2,
                _ => 0,
            }
        }
        for _ in 0..2 {
            let groups = src.byte()?;
            var(&mut self.body, groups);
            for _ in 0..groups {
                let n = src.ring_len()?;
                var(&mut self.body, n);
                for _ in 0..n {
                    let p = (src.short()?, src.short()?);
                    if let Some(&i) = seen.get(&p) {
                        var(&mut self.body, 9 + i)
                    } else {
                        seen.insert(p, seen.len());
                        self.body.push(tag(p.0) + 3 * tag(p.1));
                        for v in [p.0, p.1] {
                            if tag(v) == 0 {
                                self.coords.extend(v.to_le_bytes())
                            }
                        }
                    }
                    if self.body.len() + self.coords.len() > MAX_RAW {
                        return Err(Error::TooLarge);
                    }
                }
            }
        }
        Ok(())
    }
}
/// Convert a bounded stream of v2 raster data to a complete CBX2 file.
pub fn from_reader(reader: impl Read) -> Result<Vec<u8>> {
    from_bytes(&read_limit(reader, MAX_SOURCE)?)
}
/// Convert a v2 raster. Supports 60×30, 180×90 and 360×180.
/// Every output is decoded and checked by the same reader used at runtime.
pub fn from_bytes(bytes: &[u8]) -> Result<Vec<u8>> {
    if bytes.len() > MAX_SOURCE {
        return Err(Error::TooLarge);
    }
    let mut src = Source(bytes);
    if src.short()? != 2 {
        return Err(Error::Format);
    }
    let n = src.count()?;
    if budget(n, 4096)? == 0 {
        return Err(Error::InvalidData);
    }
    let mut dictionary = BTreeMap::new();
    for _ in 0..n {
        let id = src.id()?;
        let size = f64::from_be_bytes(src.bytes()?);
        if !size.is_finite() || size < 0. || dictionary.insert(id, (0usize, size)).is_some() {
            return Err(Error::InvalidData);
        }
    }
    let width = src.count()?;
    let cells = src.count()?;
    if !matches!(width, 60 | 180 | 360) || cells != width * width / 2 {
        return Err(Error::InvalidData);
    }
    let mut body = Vec::new();
    let mut coords = Vec::new();
    var(&mut body, width);
    var(&mut body, n);
    for (i, (id, (index, _))) in dictionary.iter_mut().enumerate() {
        *index = i;
        var(&mut body, id.len());
        body.extend(id.as_bytes())
    }
    let mut previous = Cell::default();
    let mut run = 0;
    let mut seen = HashMap::new();
    for _ in 0..cells {
        let mut areas = Vec::new();
        // Separate clipped fragments can legitimately share an area ID.
        for partial in [false, true] {
            let count = src.byte()?;
            budget(areas.len() + count, 128)?;
            for _ in 0..count {
                let (index, size) = *dictionary.get(src.id()?).ok_or(Error::InvalidData)?;

                let polygon = if partial { Some(src.polygon()?) } else { None };
                areas.push((index, size, polygon))
            }
        }
        // Reference ties preserve partial IDs before full IDs, then original order.
        areas.sort_by(|a, b| {
            a.1.total_cmp(&b.1)
                .then_with(|| b.2.is_some().cmp(&a.2.is_some()))
        });
        let mut cell = Cell::default();
        seen.clear();
        var(&mut cell.body, areas.len());
        for (index, _, polygon) in areas {
            var(&mut cell.body, 2 * index + usize::from(polygon.is_some()));
            if let Some(poly) = polygon {
                cell.polygon(poly, &mut seen)?
            }
        }
        if run > 0 && cell != previous {
            previous.append(run, &mut body, &mut coords)?;
            run = 0
        }
        previous = cell;
        run += 1;
    }
    if !src.0.is_empty() {
        return Err(Error::InvalidData);
    }
    previous.append(run, &mut body, &mut coords)?;
    let mut raw = Vec::new();
    var(&mut raw, coords.len());
    raw.extend(coords);
    raw.extend(body);
    let result = pack(&raw)?;
    Boundaries::from_bytes(&result)?;
    Ok(result)
}

#[path = "world/mod.rs"]
mod world;

/// Build a world pack from one of the three pinned upstream rasters.
/// Includes reviewed corrections and Antarctic land. Rejects other snapshots.
/// Use [from_reader] for a literal conversion of arbitrary v2 rasters.
pub fn world_from_reader(reader: impl Read) -> Result<Vec<u8>> {
    world::build(&read_limit(reader, MAX_SOURCE)?)
}
