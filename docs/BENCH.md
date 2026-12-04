# Lookup benchmarks

Run `bash scripts/packs.sh`, then `BOUNDARY_SOURCES=target/sources cargo bench --locked --features build --bench lookup`. Default fixtures without the environment variable come from the older upstream 1.2.0 crate. The release uses the SHA-256 pinned GitHub data. Each comparison builds both readers from identical source bytes.

The harness checks ordered IDs and membership on grid corners, centers, vertices, nearby offsets, wrapped longitudes, city samples and random points. It then rotates five operations over 100,000 pre-generated coordinates per workload. Each figure is the median of nine timed passes after warmup, in nanoseconds per lookup. Both Vec paths collect results. The borrowed path consumes IDs without allocating a Vec. Membership tests target AE and are mostly misses. The opening measurement is the median of 15 parses from memory and excludes disk I/O.

World samples use independent uniform latitude and longitude. Mixed samples are restricted to cells with partial polygons, including coasts. City samples jitter ten locations. Results vary by machine and workload. Cross-compilation does not measure mobile performance.
