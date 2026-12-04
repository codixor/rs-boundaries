use crate::{Error, MAGIC, MAX_FILE, MAX_RAW, read_limit, valid_id};
use crate::{borders, budget};
use lz4_flex::block;
use std::{collections::BTreeSet, fs::File, io::Read, ops::Range, path::Path};
#[inline]
pub(crate) fn longitude(lat: f64, lon: f64) -> Option<f64> {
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
    Some(lon)
}

struct Input<'a>(&'a [u8]);
impl<'a> Input<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let (a, b) = self.0.split_at_checked(n).ok_or(Error::InvalidData)?;
        self.0 = b;
        Ok(a)
    }
    fn num(&mut self) -> Result<usize, Error> {
        let mut x = 0u64;
        for i in 0..5 {
            let b = self.take(1)?[0];
            x |= u64::from(b & 127) << (7 * i);
            if b < 128 {
                if i > 0 && b == 0 {
                    return Err(Error::InvalidData);
                }
                return usize::try_from(x).map_err(|_| Error::InvalidData);
            }
        }
        Err(Error::InvalidData)
    }
    fn count(&mut self, limit: usize) -> Result<usize, Error> {
        budget(self.num()?, limit)
    }
    fn coord(&mut self, t: usize) -> Result<i64, Error> {
        match t {
            0 => Ok(
                u16::from_le_bytes(self.take(2)?.try_into().map_err(|_| Error::InvalidData)?)
                    as i64,
            ),
            1 => Ok(0),
            2 => Ok(65535),
            _ => Err(Error::InvalidData),
        }
    }
}
// Keep 24 fractional bits through the ray test. Products of a scaled
// coordinate difference and a u16 edge delta remain below 2^56.
const SCALE: i64 = 1 << 24;
const TIE: f64 = 1024.0 * f64::EPSILON;
#[derive(Clone, Copy)]
struct Position {
    local: (i64, i64),
    lat: f64,
    lon: f64,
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
    border: Option<borders::Side>,
    id: u16,
    partial: bool,
    rings: Span,
}
/// Validated, immutable world grid. Share one instance across queries.
pub struct Boundaries {
    source: bool,
    w: usize,
    step: f64,
    names: Vec<String>,
    referenced: Vec<bool>,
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
    /// The default stabilizes longitude ties and refines five local borders
    /// in the recognized release packs. See [Self::with_source_semantics].
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_FILE {
            return Err(Error::TooLarge);
        }
        let mut s = Input(bytes);
        if s.take(4).ok() != Some(MAGIC.as_slice()) {
            return Err(Error::Format);
        }
        let mut word = || {
            s.take(4)
                .ok()
                .and_then(|b| b.try_into().ok())
                .map(u32::from_le_bytes)
                .ok_or(Error::InvalidData)
        };
        let size = word()? as usize;
        budget(size, MAX_RAW)?;
        if size == 0 {
            return Err(Error::InvalidData);
        }
        let crc = word()?;
        let mut raw = vec![0; size];
        if block::decompress_into(s.0, &mut raw).map_err(|_| Error::Compression)? != size {
            return Err(Error::Compression);
        }
        if crc32fast::hash(&raw) != crc {
            return Err(Error::Checksum);
        }
        let mut db = Self::decode(&raw)?;
        if borders::recognized(bytes) {
            db.attach_borders()?;
        }
        Ok(db)
    }
    // Only validated spans enter the immutable index. The count limits also
    // bound all u32 offsets, signed winding sums and temporary buffers.
    fn decode(raw: &[u8]) -> Result<Self, Error> {
        let mut s = Input(raw);
        let k = s.count(MAX_RAW)?;
        let mut coords = Input(s.take(k)?);
        let w = s.num()?;
        if !matches!(w, 60 | 180 | 360) {
            return Err(Error::InvalidData);
        }
        let count = w * w / 2;
        let n = s.count(4096)?;
        if n == 0 {
            return Err(Error::InvalidData);
        }
        let mut names = Vec::with_capacity(n);
        for _ in 0..n {
            let len = s.count(32)?;
            let id = std::str::from_utf8(s.take(len)?).map_err(|_| Error::InvalidData)?;
            if !valid_id(id) || names.last().is_some_and(|v: &String| v.as_str() >= id) {
                return Err(Error::InvalidData);
            }
            names.push(id.to_owned())
        }
        let mut m = Self {
            source: false,
            w,
            step: (360 / w) as f64,
            referenced: vec![false; names.len()],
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
            let run = s.num()?;
            if run > count - m.cells.len() || run == 0 {
                return Err(Error::InvalidData);
            }
            let start = m.areas.len() as u32;
            points.clear();
            let num = s.count(128)?;
            budget(m.areas.len() + num, 100_000)?;
            for _ in 0..num {
                let code = s.num()?;
                if code >= 2 * n {
                    return Err(Error::InvalidData);
                }
                let id = (code / 2) as u16;
                let partial = code & 1 != 0;
                let r = m.rings.len() as u32;
                if partial {
                    for sign in [1, -1] {
                        let nr = s.count(255)?;
                        budget(m.rings.len() + nr, 100_000)?;
                        for _ in 0..nr {
                            ring.clear();
                            let len = s.count(65536)?;
                            if len < 3 {
                                return Err(Error::InvalidData);
                            }
                            let mut lo = (65535, 65535);
                            let mut hi = (0, 0);
                            for _ in 0..len {
                                let tag = s.num()?;
                                let p = if tag >= 9 {
                                    *points.get(tag - 9).ok_or(Error::InvalidData)?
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
                            let mut prev = *ring.last().ok_or(Error::InvalidData)?;
                            for &p in &ring {
                                if let Some(e) = Edge::new(prev, p) {
                                    edges.push(e)
                                }
                                prev = p
                            }
                            // Long rings use eight latitude bands. Short rings use one contiguous scan.
                            let scan = if edges.len() < 10 {
                                let start = m.edges.len() as u32;
                                budget(m.edges.len() + edges.len(), 1_000_000)?;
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
                                            budget(m.edges.len() + 1, 1_000_000)?;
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
                    border: None,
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
            return Err(Error::InvalidData);
        }
        for a in &m.areas {
            m.referenced[a.id as usize] = true;
        }
        m.edges.shrink_to_fit();
        m.bands.shrink_to_fit();
        m.areas.shrink_to_fit();
        m.rings.shrink_to_fit();
        Ok(m)
    }
    /// Whether this instance uses the documented local border polygons.
    /// Only the three SHA-256 pinned release packs qualify.
    pub fn has_border_refinements(&self) -> bool {
        !self.source && self.areas.iter().any(|area| area.border.is_some())
    }

    /// Reproduce the original raster reader's truncation, including its wrap
    /// sensitivity. Also bypasses the published packs' local border refinements.
    pub fn with_source_semantics(mut self) -> Self {
        self.source = true;
        self
    }

    // Each window lies inside one mixed cell in every recognized pack. Both
    // sides already occur as partial candidates, so cell-level box bounds hold.
    fn attach_borders(&mut self) -> Result<(), Error> {
        for (index, window) in borders::WINDOWS.iter().enumerate() {
            let [west, south, east, north] = window.bounds;
            let cell = |lat, lon| {
                self.cell(lat, lon)
                    .map(|(x, y, _)| y * self.w + x)
                    .ok_or(Error::InvalidData)
            };
            let i = cell(south, west)?;
            if cell(north, east)? != i {
                return Err(Error::InvalidData);
            }
            let mut seen = [false; 2];
            for area in &mut self.areas[self.cells[i].range()] {
                if let Some(side) = window
                    .ids
                    .iter()
                    .position(|id| *id == self.names[area.id as usize])
                {
                    if !area.partial || area.border.is_some() {
                        return Err(Error::InvalidData);
                    }
                    area.border = Some(borders::Side::new(index, side, seen[side], self.w));
                    seen[side] = true;
                }
            }
            if seen != [true, true] {
                return Err(Error::InvalidData);
            }
        }
        Ok(())
    }
    #[inline]
    fn cell(&self, lat: f64, lon: f64) -> Option<(usize, usize, f64)> {
        let mut lon = longitude(lat, lon)?;
        let w = self.w as f64;
        let h = w / 2.0;
        // Keep the reference multiply/divide order near grid edges. For a positive
        // integral row, the point belongs to the preceding (northern) cell.
        // Snap only longitude ties. The tolerance covers rounding from a few
        // turns of binary64 arithmetic, including the addition of 180 degrees.
        let mut x = ((w * (180. + lon) / 360.) as usize).min(self.w - 1);
        if !self.source {
            let left = -180. + self.step * x as f64;
            if (lon - left).abs() <= TIE {
                lon = left
            } else if (lon - (left + self.step)).abs() <= TIE {
                x = (x + 1) % self.w;
                lon = -180. + self.step * x as f64;
            }
        }
        let row = h * (90. - lat) / 180.;
        let whole = row as u32;
        let y = whole.saturating_sub(u32::from(row == f64::from(whole))) as usize;
        Some((x, y, lon))
    }
    #[inline]
    fn locate(&self, lat: f64, lon: f64) -> Result<(&[Area], Position), Error> {
        let (x, y, lon) = self.cell(lat, lon).ok_or(Error::Coordinate)?;
        let a = &self.areas[self.cells[y * self.w + x].range()];
        Ok((
            a,
            Position {
                lat,
                lon,
                local: self.local((
                    lon - (-180. + self.step * x as f64),
                    lat - (90. - self.step * (y + 1) as f64),
                )),
            },
        ))
    }
    // One conversion per query, shared by every fragment in the cell.
    #[inline]
    fn local(&self, (u, v): (f64, f64)) -> (i64, i64) {
        let x = u * self.w as f64 * 65535. / 360.;
        let y = v * (self.w / 2) as f64 * 65535. / 180.;
        if self.source {
            return (i64::from(x as u16) * SCALE, i64::from(y as u16) * SCALE);
        }
        let fixed = |t: f64| (t * SCALE as f64).round() as i64;
        // Wrapped decimal spellings can straddle an exact integer vertex.
        let nearest = x.round();
        let x = if (x - nearest).abs() <= TIE * 65535. / self.step {
            nearest
        } else {
            x
        };
        (fixed(x), fixed(y))
    }
    #[inline]
    fn hit(&self, a: &Area, p: Position) -> bool {
        if !self.source
            && let Some(side) = a.border
            && let Some(hit) = side.hit(p.lat, p.lon)
        {
            return hit;
        }
        let (x, y) = p.local;
        if !a.partial {
            return true;
        }
        let fixed = |v: u16| i64::from(v) * SCALE;
        let mut score = 0;
        for r in &self.rings[a.rings.range()] {
            if (x < fixed(r.lo.0))
                | (x >= fixed(r.hi.0))
                | (y < fixed(r.lo.1))
                | (y >= fixed(r.hi.1))
            {
                continue;
            }
            let span = match r.scan {
                Scan::Direct(s) => s,
                Scan::Bands(first) => self.bands[first as usize + ((y / SCALE) >> 13) as usize],
            };
            let mut wind = 0i32;
            for e in &self.edges[span.range()] {
                // Widen before subtraction. A full-width cross product exceeds i32.
                // The half-open interval counts a vertex on the ray only once.
                let left = (y - fixed(e.lo)) * (i64::from(e.x1) - i64::from(e.x0));
                let right = (x - fixed(e.x0)) * i64::from(e.hi - e.lo);
                let crosses = (y >= fixed(e.lo)) & (y < fixed(e.hi)) & (left > right);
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
            .any(|a| self.names[a.id as usize] == id && self.hit(a, p)))
    }
    /// Match any requested ID in a single pass over the cell.
    pub fn is_in_any(&self, lat: f64, lon: f64, ids: &[&str]) -> Result<bool, Error> {
        let (areas, p) = self.locate(lat, lon)?;
        Ok(areas
            .iter()
            .any(|a| ids.contains(&self.names[a.id as usize].as_str()) && self.hit(a, p)))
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
    /// Sorted IDs mentioned by at least one cell. A reference alone does
    /// not guarantee that a polygon contains a queryable point.
    pub fn referenced_area_ids(&self) -> impl Iterator<Item = &str> {
        self.area_ids()
            .zip(self.referenced.iter().copied())
            .filter_map(|(id, used)| used.then_some(id))
    }

    pub(crate) fn references(&self, id: &str) -> bool {
        self.names
            .binary_search_by(|s| s.as_str().cmp(id))
            .is_ok_and(|i| self.referenced[i])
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
        // Compute the directed span before snapping. Endpoints in the same
        // column can describe a short interval or nearly a complete turn.
        let delta = b.east - b.west;
        let span = if delta.abs() >= 360. {
            360.
        } else if delta < 0. {
            360. + delta
        } else {
            delta
        };
        let (west, south, _) = self.cell(b.south, b.west).expect("validated bounds");
        let (east, north, _) = self.cell(b.north, b.east).expect("validated bounds");
        let width = if span >= 360. || (west == east && span > 180.) {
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
