Offline coordinate lookup in safe Rust, with an optional Rust raster builder and an optional rs-geoip 0.5 adapter.

Install with `cargo add rs-boundaries`. For the CLI and converter use `cargo install rs-boundaries --locked --features build`.

Download **one** pack. Start with `boundaries.bin` (260,410 bytes). The medium (198,499 bytes) and small (151,340 bytes) variants use coarser grids. Verify the download against `SHA256SUMS`.

The packs contain simplified land boundaries and selected subdivisions. Data © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), ODbL 1.0. See the attached data notice for attribution and reproducibility.

[crates.io](https://crates.io/crates/rs-boundaries) · [API](https://docs.rs/rs-boundaries) · [Benchmarks](https://github.com/codixor/rs-boundaries/blob/main/docs/BENCH.md)

## Linux x64 measurements

[Full benchmark log](https://github.com/codixor/rs-boundaries/actions/runs/47344889183/job/145081879720) on the released reader source, Rust 1.100. The two readers used identical pinned input data. All 1,402,233 sampled point cases matched across the three grids, including area ordering. The default file is 260,410 bytes versus 990,786 bytes for the source raster.

| Default 360×180 grid | country-boundaries 1.2.0 | rs-boundaries collected | rs-boundaries borrowed |
|---|---:|---:|---:|
| Worldwide | 74.16 ns | 44.86 ns | 36.72 ns |
| Mixed cells | 171.52 ns | 108.41 ns | 95.45 ns |
| Near cities | 82.03 ns | 58.16 ns | 46.57 ns |

These are medians over nine timed passes of 100,000 points per workload on one hosted runner. Both collected columns return vectors. Borrowed iteration consumes all IDs without allocating the vector.

Opening the default pack from memory took 3.75 ms versus 2.39 ms upstream. Reuse the open index. Results depend on the device and query distribution.
