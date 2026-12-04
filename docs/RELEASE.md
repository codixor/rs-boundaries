Offline coordinate lookup in safe Rust, with an optional Rust raster builder and an optional rs-geoip 0.5 adapter.

Install with `cargo add rs-boundaries`. For the CLI and converter use `cargo install rs-boundaries --locked --features build`.

Download **one** pack. Start with `boundaries.bin` (260,410 bytes). The medium (198,499 bytes) and small (151,340 bytes) variants use coarser grids. Verify the download against `SHA256SUMS`.

The packs contain simplified land boundaries and selected subdivisions. Data © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), ODbL 1.0. See the attached data notice for attribution and reproducibility.

[crates.io](https://crates.io/crates/rs-boundaries) · [API](https://docs.rs/rs-boundaries) · [Benchmarks](https://github.com/codixor/rs-boundaries/blob/main/docs/BENCH.md)
