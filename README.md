# rs-boundaries

Look up countries and subdivisions offline from latitude and longitude. Open one compact file and reuse the immutable index across threads. Point queries return borrowed identifiers in source area order without allocating a result vector.

Rust 1.100 · First-party unsafe code forbidden · MIT or Apache-2.0 code · ODbL release data

## Quick start

```toml
[dependencies]
rs-boundaries = "0.1"
```

Download one [release pack](https://github.com/codixor/rs-boundaries/releases/latest) and verify its SHA-256 against the release checksums. Each file is self-contained. The library makes no network requests.

| File | Grid | Bytes | Suggested use |
|---|---:|---:|---|
| [boundaries.bin](https://github.com/codixor/rs-boundaries/releases/download/v0.1.0/boundaries.bin) | 360×180 | 260,410 | Repeated city and GPS lookups |
| [boundaries-medium.bin](https://github.com/codixor/rs-boundaries/releases/download/v0.1.0/boundaries-medium.bin) | 180×90 | 198,499 | Smaller in-memory index |
| [boundaries-small.bin](https://github.com/codixor/rs-boundaries/releases/download/v0.1.0/boundaries-small.bin) | 60×30 | 151,340 | Smallest download |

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

Use `Boundaries::from_bytes(include_bytes!("boundaries.bin"))` to embed a pack in your own binary. The crate includes four small border polygons. It requires a separate world pack. Opening expands one LZ4 block to a checked index. Keep the instance alive for repeated queries.

Latitude must be finite and between −90 and 90 degrees. Finite longitudes wrap. A valid point may return no IDs or multiple matches. A subdivision may come first. Matching preserves the source's clipped fragments and order. The underlying simplified boundaries target land and include selected subdivisions. Treat disputed areas, offshore positions and points close to borders with care.

Box queries operate on touched grid cells. `intersecting_ids` returns candidates and can include areas outside the actual box. `containing_ids` requires full coverage of every touched cell. West-to-east boxes may cross the antimeridian. A longitude span of at least 360° covers every column.

## Border accuracy and compatibility

The three grids simplify borders independently. For official dates or jurisdiction, ask for confirmation near borders, when IDs disagree or when there is no match. A larger grid can still give the wrong state.

By default, longitude ties within about 2.27 × 10⁻¹³ degrees of a grid or local integer boundary go east. This handles ordinary decimal wraps such as 104.2° and 464.2°. Very large inputs can lose precision before lookup. Latitude and the original pack bytes are unchanged.

For the three exact release files above, the reader uses [four finer border polygons](DATA-NOTICE.md) around Hammond, Texarkana, Old Point and the Austrian–German border near Mühlgraben. The file SHA-256 selects these refinements. A custom or recompressed file with a different digest uses only its raster. Check `db.has_border_refinements()` or `boundaries info`. Use `db.with_source_semantics()` for the original raster answers, including the original longitude truncation. New methods described here require this revision of the reader.

On the sampled rs-geoip 0.5.0 city database all three grids now agree on 562,567 records. The default grid still disagrees with 87 nonempty provider results and returns 12 empty results. The grids still differ at 10,431 of 47,726 deliberately border-heavy vertex probes. These counts measure agreement, not geographic accuracy. See the [comparison procedure](docs/BENCH.md).

## CLI and Rust builder

```sh
cargo install rs-boundaries --locked --features build
boundaries info boundaries.bin
boundaries lookup boundaries.bin 25.2048 55.2708
boundaries build boundaries360x180.ser custom.bin
```

The optional `build` feature provides `builder::from_reader` and `builder::from_bytes`. The converter consumes the [country-boundaries v2 raster format](https://github.com/westnordost/country-boundaries-rust/tree/4bcb9e7509c7011fc8aebc27554cf66db1e8e34c/data). It runs entirely in Rust and checks the resulting pack with the runtime reader. It requires already clipped raster geometry. The CLI writes and syncs a temporary file beside the destination before publishing without overwrite. A hard interruption can leave a temporary file. This does not guarantee directory durability after power loss.

`area_ids()` lists all dictionary entries. `referenced_area_ids()` lists only IDs mentioned by cells, an upper bound on reachable IDs. Both CLI build and info report unused entries. All three release rasters declare 516 IDs and reference 515. RU-CHU has no candidate geometry in these sources. See the [format and limits](https://github.com/codixor/rs-boundaries/blob/main/docs/FORMAT.md).

## Optional rs-geoip integration

Enable `geoip` to call `db.ids_for_fix(&fix)` on an `rs_geoip::GeoFix` from the 0.5 city API. This adds no dependencies to default builds. The example takes the boundary pack and the separate [GeoIP city pack](https://github.com/codixor/rs-geoip/releases/tag/v0.5.0).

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

Release databases contain © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright) data under [ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Retain attribution when using or distributing the data. See [DATA-NOTICE.md](https://github.com/codixor/rs-boundaries/blob/main/DATA-NOTICE.md). The Rust crate code is dual licensed under MIT or Apache-2.0. The unsafe prohibition covers this project's code. Dependencies have their own implementations and licences.
