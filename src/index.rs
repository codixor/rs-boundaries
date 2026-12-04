use crate::{Error, MAGIC, MAX_FILE, MAX_RAW, read_limit, valid_id};
use lz4_flex::block;
use std::{collections::BTreeSet, fs::File, io::Read, ops::Range, path::Path};
struct Input<'a>(&'a [u8]);
impl<'a> Input<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn num(&mut self, limit: usize) -> Option<usize> {
        let mut x = 0u64;
        for i in 0..5 {
            let b = self.take(1)?[0];
            x |= u64::from(b & 127) << (7 * i);
            if b < 128 {
                return (x <= limit as u64 && (i == 0 || b != 0)).then_some(x as usize);
            }
        }
        None
    }
    fn coord(&mut self, t: usize) -> Option<i64> {
        match t {
            0 => Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?) as i64),
            1 => Some(0),
            2 => Some(65535),
            _ => None,
        }
    }
}
type Pt = (i64, i64);
#[derive(Clone, Copy)]
struct Edge {
    lo: u16,
    hi: u16,
    sign: i8,
    x0: u16,
    x1: u16,
}
impl Edge {
    fn new(mut a: Pt, mut b: Pt) -> Option<Self> {
        if a.1 == b.1 {
            return None;
        }
        let sign = if a.1 < b.1 {
            1
        } else {
            std::mem::swap(&mut a, &mut b);
            -1
        };

        Some(Self {
            lo: a.1 as u16,
            hi: b.1 as u16,
            sign,
            x0: a.0 as u16,
            x1: b.0 as u16,
        })
    }
}
#[derive(Clone, Copy, Default)]
struct Span {
    start: u32,
    end: u32,
}
impl Span {
    fn range(self) -> Range<usize> {
        self.start as usize..self.end as usize
    }
}
struct Ring {
    lo: (u16, u16),
    hi: (u16, u16),
    sign: i32,
    scan: Scan,
}
enum Scan {
    Direct(Span),
    Bands(u32),
}
struct Area {
    id: u16,
    partial: bool,
    rings: Span,
}
/// Validated, immutable world grid. Share one instance across queries.
pub struct Boundaries {
    w: usize,
    step: f64,
    names: Vec<String>,
    cells: Vec<Span>,
    areas: Vec<Area>,
    rings: Vec<Ring>,
    bands: Vec<Span>,
    edges: Vec<Edge>,
}
impl Boundaries {
    /// Open a local pack, reading at most the file limit plus one byte.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        Self::from_reader(File::open(path)?)
    }
    /// Read and validate one complete pack. No file handle is retained.
    pub fn from_reader(reader: impl Read) -> Result<Self, Error> {
        Self::from_bytes(&read_limit(reader, MAX_FILE)?)
    }
    /// Decode a complete CBX2 pack. The input may be dropped afterwards.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_FILE {
            return Err(Error::TooLarge);
        }
        let mut s = Input(bytes);
        if s.take(4) != Some(MAGIC.as_slice()) {
            return Err(Error::Format);
        }
        let mut word = || {
            s.take(4)
                .and_then(|b| b.try_into().ok())
                .map(u32::from_le_bytes)
                .ok_or(Error::InvalidData)
        };
        let size = word()? as usize;
        if size == 0 || size > MAX_RAW {
            return Err(Error::TooLarge);
        }
        let crc = word()?;
        let mut raw = vec![0; size];
        if block::decompress_into(s.0, &mut raw).map_err(|_| Error::Compression)? != size {
            return Err(Error::Compression);
        }
        if crc32fast::hash(&raw) != crc {
            return Err(Error::Checksum);
        }
        Self::decode(&raw).ok_or(Error::InvalidData)
    }
    // Only validated spans enter the immutable index. The count limits also
    // bound all u32 offsets, signed winding sums and temporary buffers.
    fn decode(raw: &[u8]) -> Option<Self> {
        let mut s = Input(raw);
        let k = s.num(MAX_RAW)?;
        let mut coords = Input(s.take(k)?);
        let w = s.num(360)?;
        if !matches!(w, 60 | 180 | 360) {
            return None;
        }
        let count = w * w / 2;
        let n = s.num(4096)?;
        if n == 0 {
            return None;
        }
        let mut names = Vec::with_capacity(n);
        for _ in 0..n {
            let len = s.num(32)?;
            let id = std::str::from_utf8(s.take(len)?).ok()?;
            if !valid_id(id) || names.last().is_some_and(|v: &String| v.as_str() >= id) {
                return None;
            }
            names.push(id.to_owned())
        }
        let mut m = Self {
            w,
            step: (360 / w) as f64,
            names,
            cells: Vec::with_capacity(count),
            areas: Vec::new(),
            rings: Vec::new(),
            bands: Vec::new(),
            edges: Vec::new(),
        };
        let mut points = Vec::new();
        let mut ring = Vec::new();
        let mut edges = Vec::new();
        while m.cells.len() < count {
            let run = s.num(count - m.cells.len())?;
            if run == 0 {
                return None;
            }
            let start = m.areas.len() as u32;
            points.clear();
            let num = s.num(128)?;
            if m.areas.len() + num > 100_000 {
                return None;
            }
            for _ in 0..num {
                let code = s.num(2 * n - 1)?;
                let id = (code / 2) as u16;
                let partial = code & 1 != 0;
                let r = m.rings.len() as u32;
                if partial {
                    for sign in [1, -1] {
                        let nr = s.num(255)?;
                        if m.rings.len() + nr > 100_000 {
                            return None;
                        }
                        for _ in 0..nr {
                            ring.clear();
                            let len = s.num(65536)?;
                            if len < 3 {
                                return None;
                            }
                            let mut lo = (65535, 65535);
                            let mut hi = (0, 0);
                            for _ in 0..len {
                                let tag = s.num(MAX_RAW)?;
                                let p = if tag >= 9 {
                                    *points.get(tag - 9)?
                                } else {
                                    let p = (coords.coord(tag % 3)?, coords.coord(tag / 3)?);
                                    points.push(p);
                                    p
                                };
                                lo = (lo.0.min(p.0), lo.1.min(p.1));
                                hi = (hi.0.max(p.0), hi.1.max(p.1));
                                ring.push(p)
                            }
                            edges.clear();
                            let mut prev = *ring.last()?;
                            for &p in &ring {
                                if let Some(e) = Edge::new(prev, p) {
                                    edges.push(e)
                                }
                                prev = p
                            }
                            // Long rings use eight latitude bands. Short rings use one contiguous scan.
                            let scan = if edges.len() < 10 {
                                let start = m.edges.len() as u32;
                                if m.edges.len() + edges.len() > 1_000_000 {
                                    return None;
                                }
                                m.edges.extend_from_slice(&edges);
                                Scan::Direct(Span {
                                    start,
                                    end: m.edges.len() as u32,
                                })
                            } else {
                                let bands = m.bands.len() as u32;
                                for b in 0..8 {
                                    let start = m.edges.len() as u32;
                                    for &e in &edges {
                                        if e.lo >> 13 <= b && (e.hi - 1) >> 13 >= b {
                                            if m.edges.len() >= 1_000_000 {
                                                return None;
                                            }
                                            m.edges.push(e);
                                        }
                                    }
                                    m.bands.push(Span {
                                        start,
                                        end: m.edges.len() as u32,
                                    });
                                }
                                Scan::Bands(bands)
                            };
                            m.rings.push(Ring {
                                lo: (lo.0 as u16, lo.1 as u16),
                                hi: (hi.0 as u16, hi.1 as u16),
                                sign,
                                scan,
                            });
                        }
                    }
                }
                m.areas.push(Area {
                    id,
                    partial,
                    rings: Span {
                        start: r,
                        end: m.rings.len() as u32,
                    },
                })
            }
            m.cells.resize(
                m.cells.len() + run,
                Span {
                    start,
                    end: m.areas.len() as u32,
                },
            )
        }
        if !coords.0.is_empty() || !s.0.is_empty() {
            return None;
        }
        m.edges.shrink_to_fit();
        m.bands.shrink_to_fit();
        m.areas.shrink_to_fit();
        m.rings.shrink_to_fit();
        Some(m)
    }
    #[inline]
    fn cell(&self, lat: f64, lon: f64) -> Option<(usize, usize, f64)> {
        if !(-90.0..=90.0).contains(&lat) || !lon.is_finite() {
            return None;
        }
        let mut lon = if (-180.0..180.0).contains(&lon) {
            lon
        } else {
            lon % 360.0
        };
        if lon >= 180.0 {
            lon -= 360.0
        } else if lon < -180.0 {
            lon += 360.0
        }
        let w = self.w as f64;
        let h = w / 2.0;
        // Keep the reference multiply/divide order near grid edges. For a positive
        // integral row, the point belongs to the preceding (northern) cell.
        let x = ((w * (180. + lon) / 360.) as u32 as usize).min(self.w - 1);
        let row = h * (90. - lat) / 180.;
        let whole = row as u32;
        let y = whole.saturating_sub(u32::from(row == f64::from(whole))) as usize;
        Some((x, y, lon))
    }
    #[inline]
    fn locate(&self, lat: f64, lon: f64) -> Result<(&[Area], (f64, f64)), Error> {
        let (x, y, lon) = self.cell(lat, lon).ok_or(Error::Coordinate)?;
        let a = &self.areas[self.cells[y * self.w + x].range()];
        Ok((
            a,
            (
                lon - (-180. + self.step * x as f64),
                lat - (90. - self.step * (y + 1) as f64),
            ),
        ))
    }
    // One conversion per query, shared by every fragment in the cell.
    #[inline]
    fn local(&self, (u, v): (f64, f64)) -> (u16, u16) {
        let w = self.w as f64;
        let h = w / 2.;
        (
            (u * w * 65535. / 360.) as u16,
            (v * h * 65535. / 180.) as u16,
        )
    }
    #[inline]
    fn hit(&self, a: &Area, (x, y): (u16, u16)) -> bool {
        if !a.partial {
            return true;
        }
        let mut score = 0;
        for r in &self.rings[a.rings.range()] {
            if (x < r.lo.0) | (x >= r.hi.0) | (y < r.lo.1) | (y >= r.hi.1) {
                continue;
            }
            let span = match r.scan {
                Scan::Direct(s) => s,
                Scan::Bands(first) => self.bands[first as usize + (y >> 13) as usize],
            };
            let mut wind = 0i32;
            for e in &self.edges[span.range()] {
                // Widen before subtraction. A full-width cross product exceeds i32.
                // The half-open interval counts a vertex on the ray only once.
                let left = (i64::from(y) - i64::from(e.lo)) * (i64::from(e.x1) - i64::from(e.x0));
                let right = (i64::from(x) - i64::from(e.x0)) * i64::from(e.hi - e.lo);
                let crosses = (y >= e.lo) & (y < e.hi) & (left > right);
                wind += i32::from(crosses) * i32::from(e.sign);
            }
            if wind != 0 {
                score += r.sign
            }
        }
        score > 0
    }
    /// Iterate matching IDs in increasing source area order without allocating.
    /// Longitude wraps. Invalid coordinates return an error. Empty matches are valid.
    #[inline]
    pub fn ids(&self, lat: f64, lon: f64) -> Result<impl Iterator<Item = &str>, Error> {
        let (areas, p) = self.locate(lat, lon)?;
        let p = self.local(p);
        Ok(areas
            .iter()
            .filter(move |a| self.hit(a, p))
            .map(|a| self.names[a.id as usize].as_str()))
    }
    /// Test one exact, case-sensitive ID without collecting the other matches.
    #[inline]
    pub fn is_in(&self, lat: f64, lon: f64, id: &str) -> Result<bool, Error> {
        let (areas, p) = self.locate(lat, lon)?;
        Ok(areas
            .iter()
            .any(|a| self.names[a.id as usize] == id && self.hit(a, self.local(p))))
    }
    /// Match any requested ID in a single pass over the cell.
    pub fn is_in_any(&self, lat: f64, lon: f64, ids: &[&str]) -> Result<bool, Error> {
        let (areas, p) = self.locate(lat, lon)?;
        Ok(areas.iter().any(|a| {
            ids.contains(&self.names[a.id as usize].as_str()) && self.hit(a, self.local(p))
        }))
    }
    /// Resolve a GeoIP city centroid. The IP provider's country, accuracy and
    /// time zone remain available on the original fix. A centroid is approximate.
    #[cfg(feature = "geoip")]
    pub fn ids_for_fix<'a>(
        &'a self,
        fix: &rs_geoip::GeoFix,
    ) -> Result<impl Iterator<Item = &'a str> + use<'a>, Error> {
        self.ids(fix.point.latitude, fix.point.longitude)
    }
    /// Sorted dictionary of all area identifiers in the source.
    pub fn area_ids(&self) -> impl ExactSizeIterator<Item = &str> {
        self.names.iter().map(String::as_str)
    }
    /// Number of longitude columns and latitude rows.
    pub fn dimensions(&self) -> (usize, usize) {
        (self.w, self.w / 2)
    }
    /// Whether this grid cell contains any partial polygons.
    pub fn is_mixed_cell(&self, lat: f64, lon: f64) -> Result<bool, Error> {
        Ok(self.locate(lat, lon)?.0.iter().any(|a| a.partial))
    }
    fn cells(&self, b: Bounds) -> impl Iterator<Item = &[Area]> {
        // Bounds validates both endpoints before construction.
        let (west, south, west_lon) = self.cell(b.south, b.west).expect("validated bounds");
        let (east, north, east_lon) = self.cell(b.north, b.east).expect("validated bounds");
        let width = if (b.east - b.west).abs() >= 360. || (west == east && west_lon > east_lon) {
            self.w
        } else {
            (east + self.w - west) % self.w + 1
        };
        (north..=south).flat_map(move |y| {
            (0..width)
                .map(move |i| &self.areas[self.cells[y * self.w + (west + i) % self.w].range()])
        })
    }
    /// Candidate IDs in any touched cell. A partial polygon may miss the box itself.
    pub fn intersecting_ids(&self, b: Bounds) -> BTreeSet<&str> {
        self.cells(b)
            .flatten()
            .map(|a| self.names[a.id as usize].as_str())
            .collect()
    }
    /// IDs known to cover every touched cell completely. Conservative for small boxes.
    pub fn containing_ids(&self, b: Bounds) -> BTreeSet<&str> {
        let mut cells = self.cells(b);
        let mut ids: BTreeSet<u16> = cells
            .next()
            .unwrap_or_default()
            .iter()
            .filter(|a| !a.partial)
            .map(|a| a.id)
            .collect();
        for cell in cells {
            if ids.is_empty() {
                break;
            }
            ids.retain(|id| cell.iter().any(|a| !a.partial && a.id == *id));
        }
        ids.into_iter()
            .map(|i| self.names[i as usize].as_str())
            .collect()
    }
}
/// Geographic box in degrees. West to east can cross the antimeridian.
#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    south: f64,
    west: f64,
    north: f64,
    east: f64,
}
impl Bounds {
    /// A longitude difference of at least 360 degrees selects every column.
    pub fn new(south: f64, west: f64, north: f64, east: f64) -> Result<Self, Error> {
        if !(-90.0..=90.0).contains(&south)
            || !(south..=90.).contains(&north)
            || !west.is_finite()
            || !east.is_finite()
        {
            return Err(Error::Bounds);
        }
        Ok(Self {
            south,
            west,
            north,
            east,
        })
    }
}
