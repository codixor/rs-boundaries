## rs-boundaries 0.3.0

Upgrade with `cargo add rs-boundaries@0.3`. Rust 1.100 is required. All three CBX2 packs have the same bytes as 0.2.0. If you already have one, keep it and update the reader.

### Lookup changes

- Refined state and country borders now connect to the surrounding raster on every grid. The reader recognizes the official files by SHA-256 and applies five local refinements, including South Lake Tahoe.
- Nearly global boxes retain their longitude span even when both endpoints round to the same column.
- Polygon tests retain fractional query coordinates. Some answers near borders change. Use `with_source_semantics()` for the upstream raster convention.
- All three grids agreed across 562,567 sampled GeoIP city records. The packs remain approximate and can disagree near borders.

### Optional GeoJSON import

The `geojson` and `geojson-lz4` features now require [rs-geojson 0.1.1](https://crates.io/crates/rs-geojson/0.1.1) or a compatible patch. The importer validates bounding-box dimensions and reads through empty LZ4 blocks. Default builds keep the same dependencies.

Use `SourcePolygons` to query the original coordinates and flag points near a ring with `near_edge`. To interpret a long edge literally in longitude and latitude, choose `LongitudePolicy::Cartesian` or append `--cartesian` to the CLI import command.

```sh
cargo install rs-boundaries --version 0.3.0 --locked --features geojson-lz4
boundaries import-geojson areas.geojson.lz4 areas.bin 360 ISO_A2
boundaries info areas.bin
```

### Choose one pack

| File | Grid | Bytes |
|---|---:|---:|
| [boundaries.bin](https://github.com/codixor/rs-boundaries/releases/download/v0.3.0/boundaries.bin) | 360×180 | 260,410 |
| [boundaries-medium.bin](https://github.com/codixor/rs-boundaries/releases/download/v0.3.0/boundaries-medium.bin) | 180×90 | 198,499 |
| [boundaries-small.bin](https://github.com/codixor/rs-boundaries/releases/download/v0.3.0/boundaries-small.bin) | 60×30 | 151,340 |

Verify the selected file against `SHA256SUMS`. Keep the [data notice](https://github.com/codixor/rs-boundaries/blob/v0.3.0/DATA-NOTICE.md) for attribution, source details and limitations. The packs contain © OpenStreetMap contributors data under ODbL 1.0. The reader includes modified © BEV 2025 geometry under CC BY 4.0 and U.S. Census Bureau geometry.

See the [accuracy checks and benchmarks](https://github.com/codixor/rs-boundaries/blob/v0.3.0/docs/BENCH.md).
