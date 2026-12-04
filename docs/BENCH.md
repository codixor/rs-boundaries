# Lookup benchmarks

Run `bash scripts/packs.sh`, then `BOUNDARY_SOURCES=target/sources cargo bench --locked --features build --bench lookup`. Default fixtures without the environment variable come from the older upstream 1.2.0 crate. The release uses the SHA-256 pinned GitHub data. Each comparison builds both readers from identical source bytes.

The harness checks ordered IDs and membership on grid corners, centers, vertices, nearby offsets, wrapped longitudes, city samples and random points. It then rotates five operations over 100,000 pre-generated coordinates per workload. Each figure is the median of nine timed passes after warmup, in nanoseconds per lookup. Both Vec paths collect results. The borrowed path consumes IDs without allocating a Vec. Membership tests target AE and are mostly misses. The opening measurement is the median of 15 parses from memory and excludes disk I/O.

World samples use independent uniform latitude and longitude. Mixed samples are restricted to cells with partial polygons, including coasts. City samples jitter ten locations. Results vary by machine and workload. Cross-compilation does not measure mobile performance.

## Linux x64 measurements

[Full benchmark log](https://github.com/codixor/rs-boundaries/actions/runs/47344889183/job/145081879720) on commit 573b4e2, Rust 1.100. The two readers used identical pinned input data. All 1,402,233 sampled point cases matched across the three grids, including area ordering. The default file is 260,410 bytes versus 990,786 bytes for the source raster.

| Default 360×180 grid | country-boundaries 1.2.0 | rs-boundaries collected | rs-boundaries borrowed |
|---|---:|---:|---:|
| Worldwide | 74.16 ns | 44.86 ns | 36.72 ns |
| Mixed cells | 171.52 ns | 108.41 ns | 95.45 ns |
| Near cities | 82.03 ns | 58.16 ns | 46.57 ns |

These are medians over nine timed passes of 100,000 points per workload on one hosted runner. Both collected columns return vectors. Borrowed iteration consumes all IDs without allocating the vector.

Opening the default pack from memory took 3.75 ms versus 2.39 ms upstream. Reuse the open index. Results depend on the device and query distribution.

| Grid | File bytes | Open upstream → pack, ms | World upstream → pack, ns | Mixed upstream → pack, ns | City upstream → pack, ns |
|---|---:|---:|---:|---:|---:|
| 60×30 | 151,340 | 0.341 → 1.353 | 103.18 → 72.81 | 175.30 → 117.14 | 247.69 → 124.70 |
| 180×90 | 198,499 | 0.944 → 1.810 | 74.65 → 49.49 | 146.33 → 101.94 | 110.37 → 74.54 |
| 360×180 | 260,410 | 2.394 → 3.752 | 74.16 → 44.86 | 171.52 → 108.41 | 82.03 → 58.16 |
