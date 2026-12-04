# rs-boundaries

Look up countries and subdivisions offline from latitude and longitude. Open one compact file and reuse the immutable index across threads. Point queries return borrowed identifiers in source area order without allocating a result vector.

Rust 1.100 · First-party unsafe code forbidden · MIT or Apache-2.0 code · ODbL release data

## Quick start

```toml
[dependencies]
rs-boundaries = "0.4.0"
```

Download one [release pack](https://github.com/codixor/rs-boundaries/releases/latest) and verify its SHA-256 against the release checksums. Each file is self-contained. The library makes no network requests.

These are the reviewed 0.4.0 packs. Upgrade the reader and download one new file to use the revised geography. To reproduce the files, run `bash scripts/packs.sh`.

| File | Grid | Bytes | Suggested use |
|---|---:|---:|---|
| [boundaries.bin](https://github.com/codixor/rs-boundaries/releases/download/v0.4.0/boundaries.bin) | 360×180 | 366,397 | Repeated city and GPS lookups |
| [boundaries-medium.bin](https://github.com/codixor/rs-boundaries/releases/download/v0.4.0/boundaries-medium.bin) | 180×90 | 295,537 | Smaller in-memory index |
| [boundaries-small.bin](https://github.com/codixor/rs-boundaries/releases/download/v0.4.0/boundaries-small.bin) | 60×30 | 241,516 | Smallest download |

```rust
use rs_boundaries::{Boundaries, Bounds};

fn main() -> Result<(), rs_boundaries::Error> {
    let db = Boundaries::open("boundaries.bin")?;
    assert!(db.is_in(25.2048, 55.2708, "AE")?);
    assert_eq!(db.ids(33.0, -97.0)?.collect::<Vec<_>>(), ["US-TX", "US"]);
    assert!(db.is_in_any(33.0, -97.0, &["CA", "US"])?);

    let across_dateline = Bounds::new(50.0, 163.0, 67.0, -150.0)?;
    let candidates = db.intersecting_ids(across_dateline);
    assert!(candidates.contains("RU"));
    Ok(())
}
```

Use `Boundaries::from_bytes(include_bytes!("boundaries.bin"))` to embed a pack in your own binary. The crate includes five local border refinements. It requires a separate world pack. Opening expands one LZ4 block to a checked index. Keep the instance alive for repeated queries.

Latitude must be finite and between −90 and 90 degrees. Finite longitudes wrap. A valid point may return no IDs or multiple matches. A subdivision may come first. Matching preserves the source's clipped fragments and order. The underlying simplified boundaries target land and include selected subdivisions. Treat disputed areas, offshore positions and points close to borders with care.

Box queries operate on touched grid cells. `intersecting_ids` returns candidates and can include areas outside the actual box. `containing_ids` requires full coverage of every touched cell. West-to-east boxes may cross the antimeridian. A longitude span of at least 360° covers every column.

## Border accuracy and compatibility

The three grids simplify borders independently. For official dates or jurisdiction, ask for confirmation near borders, when IDs disagree or when there is no match. A larger grid can still give the wrong state.

By default, longitude ties within about 2.27 × 10⁻¹³ degrees of a grid or local integer boundary go east. This handles ordinary decimal wraps such as 104.2° and 464.2°. Very large inputs can lose precision before lookup. The reader keeps fractional coordinates through polygon tests. Original pack bytes are unchanged.

For the three exact release files above, the reader uses [five continuous border segments](https://github.com/codixor/rs-boundaries/blob/v0.4.0/DATA-NOTICE.md) around South Lake Tahoe, Hammond, Texarkana, Old Point and the Austrian–German border near Mühlgraben. The file SHA-256 selects these refinements. A custom or recompressed file with a different digest uses only its raster. Check `db.has_border_refinements()` or `boundaries info`. Use `db.with_source_semantics()` for legacy query rules on the opened raster, including longitude truncation.

On the December rs-geoip snapshot, all three reviewed grids agree on every one of 562,567 city records. Four points have no match and 84 have different provider labels, including 46 flagged for policy review. Eleven previously unmatched or conflicting points now agree. This measures provider consistency. See [measurements and limitations](https://github.com/codixor/rs-boundaries/blob/v0.4.0/docs/BENCH.md).

## CLI and Rust builder

```sh
cargo install rs-boundaries --locked --features build
boundaries info boundaries.bin
boundaries lookup boundaries.bin 25.2048 55.2708
boundaries build boundaries360x180.ser custom.bin
boundaries build-world boundaries360x180.ser reviewed.bin
```

The optional `build` feature provides `builder::from_reader` and `builder::from_bytes`. The converter consumes the [country-boundaries v2 raster format](https://github.com/westnordost/country-boundaries-rust/tree/4bcb9e7509c7011fc8aebc27554cf66db1e8e34c/data). It runs entirely in Rust and checks the resulting pack with the runtime reader. It requires already clipped raster geometry. The CLI writes and syncs a temporary file beside the destination before publishing without overwrite. A hard interruption can leave a temporary file. This does not guarantee directory durability after power loss.

`area_ids()` lists all dictionary entries. `referenced_area_ids()` lists only IDs mentioned by cells, an upper bound on reachable IDs. Both CLI build and info report unused entries. The 0.3.0 rasters declare 516 IDs and reference 515. The new world packs add AQ to both counts. RU-CHU has no candidate geometry in these sources. See the [format and limits](https://github.com/codixor/rs-boundaries/blob/main/docs/FORMAT.md).

## Optional GeoJSON import

Enable `geojson` for plain JSON or `geojson-lz4` for both plain JSON and standard LZ4 frames. These optional features use [rs-geojson 0.1.1](https://crates.io/crates/rs-geojson/0.1.1) and the Rust `geo` library. The resulting CBX2 file works with the ordinary default reader. An app can ship just that pack.

```sh
cargo run --features geojson --bin boundaries -- import-geojson areas.geojson areas.bin 360
cargo run --features geojson-lz4 --bin boundaries -- import-geojson areas.geojson.lz4 other.bin 180 ISO_A2
cargo run --bin boundaries -- lookup areas.bin 25.2048 55.2708
```

The optional ID argument selects a string property. Otherwise each feature needs a top-level string or numeric ID. IDs must be unique, case-sensitive and contain 1–32 ASCII letters, digits or hyphens. Supply a Feature or FeatureCollection of Polygons and MultiPolygons in longitude, latitude order. Group disconnected parts of one ID in a MultiPolygon. By default, split dateline crossings first. For deliberate Cartesian edges longer than 180°, append `--cartesian` or use `geojson::from_document_with_policy` with `LongitudePolicy::Cartesian`. In that mode −100° to +100° crosses Greenwich. Altitude and extra properties stay in the source document.

```rust
# #[cfg(feature = "geojson")]
# {
let input = br#"{"type":"Feature","id":"AA","properties":null,"geometry":{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,1],[0,0]]]}}"#;
let pack = rs_boundaries::geojson::from_reader(&input[..], 360, None)?;
let db = rs_boundaries::Boundaries::from_bytes(&pack)?;
assert!(db.is_in(0.5, 0.5, "AA")?);
# }
# Ok::<(), Box<dyn std::error::Error>>(())
```

Use `geojson::from_document` for an already parsed document. Import validates polygon topology, clips each part to cells, rounds to local 16-bit coordinates and checks the quantized polygons again. Smaller planar areas sort first. A fine grid reduces rounding error. Thin fragments or holes may collapse and cause an import error. Borders remain approximate, especially on cell edges. Keep the original GeoJSON when attributes or exact coordinates matter.

For sensitive border decisions, use `geojson::SourcePolygons::from_reader(reader, property, policy)` on the original plain or LZ4 document. Its `ids(latitude, longitude)` scans feature bounds and tests the original binary64 rings. Both neighbours can match on a shared edge. Use `near_edge(latitude, longitude, tolerance_degrees)` to flag points near a ring for review. This costs more memory and query time. The tolerance is planar and cannot account for survey errors. See the [per-grid comparison](https://github.com/codixor/rs-boundaries/blob/v0.4.0/docs/BENCH.md).

Supported widths are 60, 180 and 360. The decoded input and intermediate raster each have a 16 MiB limit. To bound clipping work the importer allows 24 million input vertex × candidate cell pairs in total and one million clipped vertices per feature. Existing [pack limits](https://github.com/codixor/rs-boundaries/blob/v0.4.0/docs/FORMAT.md) also apply. Simplify or split large sources before import.

## Reviewed world packs and country selection

The Rust `build-world` command accepts the three pinned upstream rasters. It applies the reviewed changes described in [DATA-NOTICE.md](https://github.com/codixor/rs-boundaries/blob/v0.4.0/DATA-NOTICE.md). Small, medium and full files are 241,516, 295,537 and 366,397 bytes. The ordinary `build` command still converts arbitrary supported rasters. Both generations of release hashes activate the five existing local refinements. `with_source_semantics()` changes query behavior on the opened raster. Open a legacy file to recover legacy geometry.

```rust
use rs_boundaries::{Boundaries, CountryPolicy};
# fn compare(db: &Boundaries) -> Result<(), rs_boundaries::Error> {
let e = db.assess(43.0902, -79.0676, Some("CA"))?;
let strict = e.select(CountryPolicy::RequireAgreement);
let labelled_fallback = e.select(CountryPolicy::Provider);
println!("{:?} {:?} {strict:?} {labelled_fallback:?}", e.status, e.ids);
# Ok(())
# }
```

Agreement means the provider occurs among all IDs. Strict selection also requires one unambiguous uppercase two-letter ID. Boundary selection requires a single such ID even on disagreement. Provider selection explicitly preserves the label. A missing provider, an unrepresented code, an empty point, a conflict and a policy review are distinct. Policy pairs are review hints, never aliases or decisions about sovereignty. A custom dictionary needs compatible country codes. Empty points stay empty even near land.

With `geoip`, `assess_record` keeps the original approximate fix and clock alongside the comparison. For an offline build audit, run `cargo build --features geoip --example city_evidence` and pipe `target/debug/examples/city_evidence boundaries.bin city.bin` to the companion rs-geoip audit command. Use the same city file on both sides. The stream is for the standard world dictionary. It carries both file hashes and one ordered row per city, including IPv6-only cities.

## Optional rs-geoip integration

Enable `geoip` to call `db.ids_for_fix(&fix)` on an `rs_geoip::GeoFix` from the [0.6 city API](https://docs.rs/rs-geoip/0.6.0/rs_geoip/). This adds no dependencies to default builds. The example takes the boundary pack and the separate [GeoIP city pack](https://github.com/codixor/rs-geoip/releases/tag/v0.6.0).

```sh
cargo run --example geoip --features geoip -- boundaries.bin ip-city-packed-paged.bin 1.178.20.0
```

An IP city centroid is approximate. Keep the provider's country and time zone alongside the coordinate matches. Boundaries alone cannot resolve IANA time zones or determine a religious authority.

## Reproduce and test

```sh
cargo test --locked --all-features
cargo clippy --locked --all-features --all-targets -- -D warnings
cargo deny check
bash scripts/packs.sh
BOUNDARY_SOURCES=target/sources cargo bench --locked --features build --bench lookup
```

The script fetches the pinned source files and verifies input and output hashes. The release uses the newer GitHub snapshot. Without `BOUNDARY_SOURCES` the benchmark uses the older fixtures in the upstream crates.io 1.2.0 package. Compare each reader on the same inputs. See [benchmark methodology](https://github.com/codixor/rs-boundaries/blob/main/docs/BENCH.md) and [fuzzing](https://github.com/codixor/rs-boundaries/blob/main/fuzz/README.md).

## Attribution

Release databases contain © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright) data under [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Retain attribution when using or distributing the data. See [DATA-NOTICE.md](https://github.com/codixor/rs-boundaries/blob/v0.4.0/DATA-NOTICE.md). The Rust crate code is dual licensed under MIT or Apache-2.0. The unsafe prohibition covers this project's code. Dependencies have their own implementations and licences.
