//! Optional polygon import. The resulting CBX2 pack needs no GeoJSON support
//! at lookup time. Coordinates are longitude first in the input document.
use crate::{Error, budget, builder, valid_id};
use geo::{
    Area, BooleanOps, BoundingRect, Coord, CoordsIter, Distance, Euclidean, Intersects, LineString,
    MultiPolygon, Point, Polygon, Rect, Validation,
};
use rs_geojson::{Feature, GeoJson, Geometry, Object, Position};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    io::Read,
};

/// The stage that rejected an import. Diagnostics never include source values.
#[derive(Debug)]
#[non_exhaustive]
pub enum ImportError {
    /// JSON, GeoJSON or frame decoding failed.
    Input(rs_geojson::Error),
    /// The source cannot be represented in the requested boundary grid.
    Geometry(&'static str),
    /// A pack limit or encoding check failed.
    Pack(Error),
}
impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Input(e) => e.fmt(f),
            Self::Geometry(s) => f.write_str(s),
            Self::Pack(e) => e.fmt(f),
        }
    }
}
impl std::error::Error for ImportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Input(e) => Some(e),
            Self::Pack(e) => Some(e),
            Self::Geometry(_) => None,
        }
    }
}
impl From<Error> for ImportError {
    fn from(e: Error) -> Self {
        Self::Pack(e)
    }
}
impl From<rs_geojson::Error> for ImportError {
    fn from(e: rs_geojson::Error) -> Self {
        Self::Input(e)
    }
}
type Result<T> = std::result::Result<T, ImportError>;
use ImportError::Geometry as Invalid;

/// Read one Feature or FeatureCollection. Enable `geojson-lz4` for LZ4 input.
/// Supply a string property name or use the feature's top-level ID with None.
pub fn from_reader(reader: impl Read, width: usize, property: Option<&str>) -> Result<Vec<u8>> {
    from_document(&GeoJson::from_reader(reader)?, width, property)
}

/// Clip polygon features to a 60, 180 or 360 column grid and encode CBX2.
/// Smaller planar areas sort first. Split antimeridian crossings before import.
/// Altitude, properties other than the selected ID and foreign members are discarded.
pub fn from_document(doc: &GeoJson, width: usize, property: Option<&str>) -> Result<Vec<u8>> {
    from_document_with_policy(doc, width, property, LongitudePolicy::RequireSplit)
}

/// Interpretation of an edge spanning more than 180 degrees of longitude.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LongitudePolicy {
    /// Reject ambiguous edges. Split short crossings at the antimeridian.
    #[default]
    RequireSplit,
    /// Follow the literal straight segment in longitude/latitude space (RFC 7946).
    /// For example, a segment from -100 to +100 passes through Greenwich.
    Cartesian,
}

/// Import a document with an explicit long-edge policy.
pub fn from_document_with_policy(
    doc: &GeoJson,
    width: usize,
    property: Option<&str>,
    policy: LongitudePolicy,
) -> Result<Vec<u8>> {
    if !matches!(width, 60 | 180 | 360) {
        return Err(Invalid("expected grid width 60, 180 or 360"));
    }
    let mut grid = Grid::new(width);
    for (id, polygons) in regions(doc, property, policy)? {
        grid.sizes.insert(id.clone(), polygons.unsigned_area());
        grid.insert(&id, &polygons)?;
    }
    grid.encode()
}

fn regions(
    doc: &GeoJson,
    property: Option<&str>,
    policy: LongitudePolicy,
) -> Result<Vec<(String, MultiPolygon)>> {
    let features = match doc.root() {
        Object::Feature(f) => std::slice::from_ref(f),
        Object::FeatureCollection(features) if !features.is_empty() => features,
        _ => return Err(Invalid("expected a feature or nonempty feature collection")),
    };
    budget(features.len(), 4096)?;
    let mut seen = BTreeSet::new();
    let mut result = Vec::with_capacity(features.len());
    for feature in features {
        let id = identifier(feature, property)?;
        if !valid_id(&id) || !seen.insert(id.clone()) {
            return Err(Invalid(
                "expected unique 1–32 byte alphanumeric or hyphen IDs",
            ));
        }
        let parts = match &feature.geometry {
            Some(Geometry::Polygon(p)) => std::slice::from_ref(p),
            Some(Geometry::MultiPolygon(parts)) => parts,
            _ => return Err(Invalid("every feature needs a Polygon or MultiPolygon")),
        };
        let polygons = MultiPolygon(
            parts
                .iter()
                .map(|p| {
                    let mut rings = p.iter().map(|r| line(r, policy));
                    let exterior = rings.next().ok_or(Invalid("missing exterior"))??;
                    Ok(Polygon::new(exterior, rings.collect::<Result<Vec<_>>>()?))
                })
                .collect::<Result<Vec<_>>>()?,
        );
        if !polygons.is_valid() || polygons.unsigned_area() <= 0. {
            return Err(Invalid("invalid polygon topology"));
        }
        result.push((id, polygons));
    }
    Ok(result)
}

/// Planar lookups on the original binary64 polygons, without clipping or
/// quantization. Retains more memory and scans features on each lookup.
pub struct SourcePolygons {
    regions: Vec<(String, MultiPolygon, Rect)>,
}

impl SourcePolygons {
    /// Read plain GeoJSON or, with the appropriate feature, one LZ4 frame.
    pub fn from_reader(
        reader: impl Read,
        property: Option<&str>,
        policy: LongitudePolicy,
    ) -> Result<Self> {
        Self::from_document(&GeoJson::from_reader(reader)?, property, policy)
    }

    /// Keep the original geometry, including features too thin for CBX2.
    pub fn from_document(
        doc: &GeoJson,
        property: Option<&str>,
        policy: LongitudePolicy,
    ) -> Result<Self> {
        let mut regions = regions(doc, property, policy)?;
        regions.sort_by_cached_key(|(_, p)| p.unsigned_area().to_bits());
        let regions = regions
            .into_iter()
            .map(|(id, poly)| {
                let bounds = poly.bounding_rect().ok_or(Invalid("empty polygon"))?;
                Ok((id, poly, bounds))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self { regions })
    }

    /// Smaller areas first, with input order for ties. A point exactly on
    /// a shared edge belongs to both features. Test both dateline spellings.
    pub fn ids(
        &self,
        lat: f64,
        lon: f64,
    ) -> std::result::Result<impl Iterator<Item = &str>, Error> {
        let x = crate::index::longitude(lat, lon).ok_or(Error::Coordinate)?;
        Ok(self.regions.iter().filter_map(move |(id, poly, bounds)| {
            let hit = |p: Point| bounds.intersects(&p) && poly.intersects(&p);
            (hit(Point::new(x, lat)) || (x == -180. && hit(Point::new(180., lat))))
                .then_some(id.as_str())
        }))
    }

    /// Flag proximity to any original ring, including holes, within a
    /// caller-selected planar tolerance in degrees. This is a review aid,
    /// not a geodesic distance or a guarantee about the underlying survey.
    pub fn near_edge(
        &self,
        lat: f64,
        lon: f64,
        tolerance: f64,
    ) -> std::result::Result<bool, Error> {
        let x = crate::index::longitude(lat, lon).ok_or(Error::Coordinate)?;
        if !tolerance.is_finite() || tolerance < 0. {
            return Err(Error::Coordinate);
        }
        Ok(self.regions.iter().any(|(_, poly, _)| {
            poly.0.iter().any(|p| {
                std::iter::once(p.exterior())
                    .chain(p.interiors())
                    .any(|ring| {
                        [x, x - 360., x + 360.]
                            .into_iter()
                            .any(|lon| Euclidean.distance(&Point::new(lon, lat), ring) <= tolerance)
                    })
            })
        }))
    }
}

fn identifier(feature: &Feature, key: Option<&str>) -> Result<String> {
    let missing = Invalid("missing feature ID or selected string property");
    if let Some(key) = key {
        let props = feature.properties()?;
        props
            .as_ref()
            .and_then(|doc| doc.root().get(key)?.as_str().map(|s| s.into_owned()))
            .ok_or(missing)
    } else {
        feature
            .id
            .as_ref()
            .map(|id| id.as_str().to_owned())
            .ok_or(missing)
    }
}
fn line(points: &[Position], policy: LongitudePolicy) -> Result<LineString> {
    if policy == LongitudePolicy::RequireSplit
        && points
            .windows(2)
            .any(|p| (p[0].longitude - p[1].longitude).abs() > 180.)
    {
        return Err(Invalid("split antimeridian crossings before import"));
    }
    Ok(points
        .iter()
        .map(|p| Coord {
            x: p.longitude,
            y: p.latitude,
        })
        .collect())
}

// The intermediate raster shares the existing converter's ordering, encoding
// limits and final decode check. Each cell holds one candidate per feature.
type Candidates = Vec<(String, Option<Vec<u8>>)>;
struct Grid {
    width: usize,
    sizes: BTreeMap<String, f64>,
    cells: Vec<Candidates>,
    work: usize,
    stored: usize,
}
impl Grid {
    fn new(width: usize) -> Self {
        Self {
            width,
            sizes: BTreeMap::new(),
            cells: vec![vec![]; width * width / 2],
            work: 0,
            stored: 0,
        }
    }
    fn insert(&mut self, id: &str, polys: &MultiPolygon) -> Result<()> {
        let step = 360. / self.width as f64;
        let mut fragments: BTreeMap<usize, Vec<Polygon>> = BTreeMap::new();
        let mut vertices = 0usize;
        for poly in &polys.0 {
            let b = poly.bounding_rect().ok_or(Invalid("empty polygon"))?;
            let cols = ((b.min().x + 180.) / step).floor() as usize
                ..((b.max().x + 180.) / step).ceil() as usize;
            let rows = ((90. - b.max().y) / step).floor() as usize
                ..((90. - b.min().y) / step).ceil() as usize;
            // Charge the candidate rectangle before clipping. Saturation also covers
            // 32-bit hosts. Keep large or widely separated polygons in separate parts.
            self.work = self.work.saturating_add(
                poly.coords_count()
                    .saturating_mul(rows.len())
                    .saturating_mul(cols.len()),
            );
            budget(self.work, 24_000_000)?;
            let mut emitted = false;
            for y in rows {
                for x in cols.clone() {
                    let west = -180. + step * x as f64;
                    let south = 90. - step * (y + 1) as f64;
                    let tile = Rect::new((west, south), (west + step, south + step)).to_polygon();
                    for piece in poly.intersection(&tile).0 {
                        vertices += piece.coords_count();
                        budget(vertices, 1_000_000)?;
                        let quantize = |line: &LineString| {
                            let mut points: Vec<Coord> = line
                                .0
                                .iter()
                                .map(|p| Coord {
                                    x: ((p.x - west) * 65535. / step).round().clamp(0., 65535.),
                                    y: ((p.y - south) * 65535. / step).round().clamp(0., 65535.),
                                })
                                .collect();
                            points.dedup();
                            LineString::new(points)
                        };
                        let local = Polygon::new(
                            quantize(piece.exterior()),
                            piece.interiors().iter().map(quantize).collect(),
                        );
                        fragments.entry(y * self.width + x).or_default().push(local);
                        emitted = true;
                    }
                }
            }
            if !emitted {
                return Err(Invalid("polygon disappeared during clipping"));
            }
        }
        for (index, parts) in fragments {
            let cell = MultiPolygon(parts);
            if !cell.is_valid() || cell.unsigned_area() <= 0. {
                return Err(Invalid(
                    "geometry collapsed on the grid, use finer cells or simplify the source",
                ));
            }
            let body = if cell.unsigned_area() == 65535. * 65535. {
                None
            } else {
                Some(encode_rings(&cell)?)
            };
            self.stored += 2 + id.len() + body.as_ref().map_or(0, Vec::len);
            budget(self.stored, builder::MAX_SOURCE)?;
            let candidates = &mut self.cells[index];
            budget(candidates.len() + 1, 128)?;
            candidates.push((id.to_owned(), body));
        }
        Ok(())
    }
    fn encode(self) -> Result<Vec<u8>> {
        let mut out = 2u16.to_be_bytes().to_vec();
        out.extend((self.sizes.len() as u32).to_be_bytes());
        for (id, size) in self.sizes {
            put_id(&mut out, &id);
            out.extend(size.to_be_bytes());
        }
        out.extend((self.width as u32).to_be_bytes());
        out.extend((self.cells.len() as u32).to_be_bytes());
        for cell in self.cells {
            for partial in [false, true] {
                let entries = cell.iter().filter(|(_, body)| body.is_some() == partial);
                out.push(entries.clone().count() as u8);
                for (id, body) in entries {
                    put_id(&mut out, id);
                    if let Some(bytes) = body {
                        out.extend(bytes)
                    }
                }
            }
        }
        Ok(builder::from_bytes(&out)?)
    }
}
fn put_id(out: &mut Vec<u8>, id: &str) {
    out.extend((id.len() as u16).to_be_bytes());
    out.extend(id.as_bytes());
}
fn encode_rings(cell: &MultiPolygon) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let outer = cell.0.iter().map(Polygon::exterior).collect::<Vec<_>>();
    let inner = cell
        .0
        .iter()
        .flat_map(Polygon::interiors)
        .collect::<Vec<_>>();
    for group in [outer, inner] {
        out.push(budget(group.len(), 255)? as u8);
        for ring in group {
            // CBX2 closes each ring implicitly.
            let n = ring.0.len() - 1;
            if n < 3 {
                return Err(Invalid("collapsed ring"));
            }
            out.extend((budget(n, 65536)? as u32).to_be_bytes());
            for p in &ring.0[..n] {
                out.extend((p.x as u16).to_be_bytes());
                out.extend((p.y as u16).to_be_bytes());
            }
        }
    }
    Ok(out)
}
