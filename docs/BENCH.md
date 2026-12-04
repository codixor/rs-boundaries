# Lookup benchmarks

Run `bash scripts/packs.sh`, then `BOUNDARY_SOURCES=target/sources cargo bench --locked --features build --bench lookup`. Default fixtures without the environment variable come from the older upstream 1.2.0 crate. The release uses the SHA-256 pinned GitHub data. Both start from identical source bytes. The world builder adds reviewed cell geometry.

The harness uses source compatibility mode to check ordered IDs and membership on grid corners, centers, vertices, nearby offsets, wrapped longitudes, city samples and random points. It then rotates five operations over 100,000 pre-generated coordinates per workload. Each figure is the median of nine timed passes after warmup, in nanoseconds per lookup. Both Vec paths collect results. The borrowed path consumes IDs without allocating a Vec. Membership tests target AE and are mostly misses. The opening measurement is the median of 15 parses from memory and excludes disk I/O.

World samples use independent uniform latitude and longitude. Mixed samples are restricted to cells with partial polygons, including coasts. City samples jitter ten locations. Results vary by machine and workload. Cross-compilation does not measure mobile performance.

## Reviewed world packs

[Linux x64 run on Rust 1.100](https://github.com/codixor/rs-boundaries/actions/runs/47376942550) used 100,000 points per workload. Times are median ns/query for the borrowed ID iterator. The original raster remains the parity reference. The enhanced packs intentionally differ in their geography.

| Grid | Legacy bytes | Reviewed bytes | World | Mixed cells | Cities |
|---|---:|---:|---:|---:|---:|
| 60×30 | 151,340 | 241,516 | 81.02 | 120.36 | 158.90 |
| 180×90 | 198,499 | 295,537 | 57.39 | 109.96 | 91.79 |
| 360×180 | 260,410 | 366,397 | 54.24 | 119.24 | 67.89 |

On the full grid, collecting city IDs took 80.70 ns versus upstream 82.82 ns. Testing AE membership on the same city workload took 33.31 ns versus 23.75 ns upstream. Timings vary by host and operation.

The pinned rs-geoip 0.5.0 snapshot contains 562,567 referenced cities, including 142,719 represented by IPv6. Agreement counts a provider code present anywhere in the complete ID list. All three grids agree at every sampled city. Provider agreement rose from 562,468 to 562,479. Exactly 11 ID lists changed, all to agreement. The 99 historical cases are checked individually on each grid. CI also compares all city results against the legacy full grid and runs the existing 12,400 independent polygon probes per grid.

* Eight empty results gained land coverage, six in Antarctica and two in Clyde River. Three Antarctic labels outside the chosen land mask and the offshore Polish point remain empty.
* Two Matsu records and Cornwall now agree. At latitude 43.0902 the commission line crosses longitude −79.067648. The Niagara Falls point at −79.0676 is only metres away. The provider reports CA and all grids return US. Treat its precise side as uncertain.
* Of 84 remaining disagreements, 46 need policy review. The other 38 include Niagara, 12 suspect locality/coordinate combinations and 25 unresolved local border cases. In the prior independent comparison, secondary evidence for those 25 favoured the provider in six, the boundary answer in twelve and was split in seven. No coordinates were moved on that basis.
* A matching country does not validate the city, IP location or clock. Forty-two of the original 99 clocks came from the coordinates themselves. Keep station and ocean clocks under review.

For the full replay use the environment variables and pinned SHA-256 in the packs job in .github/workflows/checks.yml. The older sections below describe earlier packs.

## Accuracy checks

Timings use the default reader. The benchmark separately verifies both longitude wraps on every source vertex, counts intentional differences from source semantics and reports differences between grids on the finest grid's vertices. CI tests the actual output files against both sides of four government border segments, conservative boxes and a dual-stack GeoIP fixture. The ordinary test suite retains the older upstream fixtures.

For a full city comparison, set `BOUNDARY_PACKS` to the release pack directory and `GEOIP_CITY_PACK` to the decompressed rs-geoip 0.5.0 paged city file. Run `cargo test --locked --all-features --test city_corpus -- --ignored --nocapture`. The test selects the first IPv4 range start for each city, falling back to IPv6. It flags any new grid disagreement for review when the GeoIP snapshot changes.

| Measurement | 0.1.0 | 0.2.0 |
|---|---:|---:|
| Cross-grid differences across 562,567 city records, including 142,719 IPv6 representatives | 4 | 0 |
| Nonempty default results missing the provider country | 88 | 87 |
| Empty default results | 12 | 12 |
| Default results changed by adding 360° at 47,726 source vertices | 6,737 | 0 |
| Cross-grid differences at those vertices | 15,139 | 10,431 |

The city corpus is approximate. The vertices deliberately stress rounding and simplification. Neither sample establishes a global error rate.

## Historical Linux x64 measurements for 0.1.0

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

## 0.2.0 reader on Windows x64

Rust 1.100, one logical CPU, pinned release inputs, 4 December 2026. Each timing pair is upstream followed by the revised reader. The borrowed column measures the revised reader only.

| Grid | Open ms | World collected ns | Mixed collected ns | City collected ns | Borrowed world / mixed / city ns |
|---|---:|---:|---:|---:|---:|
| 60×30 | 0.973 / 3.366 | 143.22 / 97.08 | 238.39 / 157.34 | 432.14 / 256.35 | 73.97 / 120.47 / 233.56 |
| 180×90 | 2.925 / 4.382 | 127.46 / 87.75 | 243.68 / 158.81 | 202.41 / 158.56 | 54.25 / 103.30 / 110.47 |
| 360×180 | 7.812 / 6.690 | 167.11 / 100.05 | 309.02 / 196.10 | 163.37 / 129.43 | 51.18 / 119.15 / 82.08 |

Collected lookup was faster in all nine cases on this run. Opening the two smaller grids was slower. The mostly-negative AE membership check near cities was also slightly slower on the medium and default grids. Compare timings within a run.

All 1,402,233 source-mode queries matched upstream. All 111,893 grid vertex probes were stable under both wraps. The revised default differed from source mode at 5,851 small, 6,778 medium and 7,985 default grid vertices. All 900,000 timed inputs agreed.

The city snapshot above had SHA-256 `55cb01e34f6ec7bc2903fe87e7f881d494373fc4a99604650d1805f20b2ef290`.

## GeoJSON importer compatibility

On Windows x64 with Rust 1.100, I wrapped the four clipped government polygons described in DATA-NOTICE.md as separate features with IDs US-IN, US-TX, US-SC and AT. The plain input was 11,140 bytes. Import at width 360 produced a 1,003-byte CBX2 file. The unmodified crates.io rs-boundaries 0.1.0 CLI opened it and returned the expected ID at all four review coordinates. This small fixture contains only one side of each border and is unsuitable as a world database.

The integration tests also compare pack bytes from plain and LZ4-framed input and exercise holes, disjoint parts, grid seams, split antimeridian polygons and numeric IDs.

## Fractional lookup and source comparison

The earlier timings and vertex counts above describe their respective releases.
The following comparison uses four clipped Census and BEV border pairs (see DATA-NOTICE.md).
Shapely 2.2 supplies independent planar containment. Each distance group samples
both sides of 100 locations per border using approximate local metre offsets.
The table counts incorrect classifications before and after retaining fractional queries.

| Custom CBX2 width | Interior / 10,000 | ~1 m / 800 | ~5 m / 800 | ~15 m / 800 |
|---|---:|---:|---:|---:|
| 60 | 8 → 2 | 340 → 262 | 114 → 2 | 2 → 1 |
| 180 | 2 → 1 | 272 → 91 | 3 → 0 | 0 → 0 |
| 360 | 3 → 0 | 96 → 1 | 0 → 0 | 0 → 0 |

The source polygon path and all three recognized packs matched all 12,400 reference points.
Across the former US rectangle edges, false changes fell from 154, 153 and 154 to zero
per 4,800 pairs. These samples do not establish worldwide accuracy. The custom packs
still round vertices. The recognized packs use additional government geometry only
in the five documented corridors, with approximate straight transitions.

Run `cargo test --all-features --test precision -- --nocapture` to repeat the custom comparison.

## 0.3.0 reader on Linux x64

The [review run](https://github.com/codixor/rs-boundaries/actions/runs/47364750176)
measured collected IDs in nanoseconds per query. Each entry shows upstream → rs-boundaries.

| Width | World | Mixed cells | Cities |
|---|---:|---:|---:|
| 60 | 91.75 → 76.04 | 154.33 → 119.46 | 224.33 → 160.20 |
| 180 | 64.13 → 62.49 | 126.20 → 114.89 | 93.78 → 98.69 |
| 360 | 97.56 → 65.86 | 126.31 → 123.83 | 71.38 → 74.72 |

The new reader was faster in seven of nine comparisons. City collection was slower
on the two finer grids. Timings vary by host. The default differed from source mode
on 33 of 900,000 timed inputs. Source mode matched all 1,402,233 upstream probes.
Both longitude wraps agreed on 111,893 vertex probes. The grids differed at
12,069 of 47,726 finest-grid vertices. Across the same city snapshot as above,
the grids agreed on all records, including 12 empty results. There were 87
nonempty disagreements with the provider.
