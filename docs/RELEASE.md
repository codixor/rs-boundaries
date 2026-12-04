## rs-boundaries 0.2.0

Upgrade with `cargo add rs-boundaries@0.2`. Rust 1.100 is required. Existing 0.1.0 CBX2 packs remain byte-for-byte compatible. If you already have one, keep it and update the reader.

### Lookup changes

- Equivalent wrapped longitudes now use a consistent tie rule near grid and polygon coordinate boundaries.
- The three official packs use finer Census and Austrian BEV geometry in four documented border areas. The reader recognizes the exact files by SHA-256. Custom packs retain their own geometry.
- Use `db.with_source_semantics()` to reproduce the previous raster answers. Border results remain approximate.
- The CLI reports dictionary and referenced IDs separately. All three grids reference 515 of 516 IDs. RU-CHU has no source geometry.
- Builds stage and sync output before publishing without overwrite. Capacity errors now return `TooLarge`.

### Optional GeoJSON import

Install with `cargo install rs-boundaries --version 0.2.0 --locked --features geojson-lz4` to convert plain or LZ4-framed Polygon and MultiPolygon features into CBX2. The `geojson` feature supports plain input. The default lookup reader needs neither importer.

```sh
boundaries import-geojson areas.geojson.lz4 areas.bin 360 ISO_A2
boundaries info areas.bin
```

### Choose one pack

| File | Grid | Bytes |
|---|---:|---:|
| [boundaries.bin](https://github.com/codixor/rs-boundaries/releases/download/v0.2.0/boundaries.bin) | 360×180 | 260,410 |
| [boundaries-medium.bin](https://github.com/codixor/rs-boundaries/releases/download/v0.2.0/boundaries-medium.bin) | 180×90 | 198,499 |
| [boundaries-small.bin](https://github.com/codixor/rs-boundaries/releases/download/v0.2.0/boundaries-small.bin) | 60×30 | 151,340 |

Verify the selected file against `SHA256SUMS`. Keep the [data notice](https://github.com/codixor/rs-boundaries/blob/v0.2.0/DATA-NOTICE.md) for attribution, source details and limitations. The packs contain © OpenStreetMap contributors data under ODbL 1.0. The reader includes modified © BEV 2025 geometry under CC BY 4.0 and U.S. Census Bureau geometry.

See the [accuracy checks and benchmarks](https://github.com/codixor/rs-boundaries/blob/v0.2.0/docs/BENCH.md). All three grids agreed across the tested GeoIP city snapshot. Results still differ at some border positions.
