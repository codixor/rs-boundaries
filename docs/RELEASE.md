## rs-boundaries 0.4.0

Upgrade with `cargo add rs-boundaries@0.4.0` on Rust 1.100. Download one reviewed world pack below and verify it against [SHA256SUMS](https://github.com/codixor/rs-boundaries/releases/download/v0.4.0/SHA256SUMS). Existing 0.3.0 packs still open. Install a new pack to get the geometry changes, and use the 0.4.0 reader to enable its hash-selected border refinements.

| Pack | Grid | Bytes |
|---|---:|---:|
| [boundaries.bin](https://github.com/codixor/rs-boundaries/releases/download/v0.4.0/boundaries.bin) | 360×180 | 366,397 |
| [boundaries-medium.bin](https://github.com/codixor/rs-boundaries/releases/download/v0.4.0/boundaries-medium.bin) | 180×90 | 295,537 |
| [boundaries-small.bin](https://github.com/codixor/rs-boundaries/releases/download/v0.4.0/boundaries-small.bin) | 60×30 | 241,516 |

### Changes

- Add Antarctic land coverage excluding floating shelves, improve the Clyde River coastline, refine the Niagara and Cornwall border segments and represent the administered Matsu islands.
- Compare provider labels with every returned ID using `Boundaries::assess`. Choose explicitly whether to require agreement, keep the provider or use an unambiguous boundary result.
- The optional `geoip` feature now uses [rs-geoip 0.6.0](https://crates.io/crates/rs-geoip/0.6.0). Upgrade callers passing GeoIP types. The `city_evidence` example feeds its optional offline audit.
- Rebuild the reviewed files with `build-world`. The original `build` converter remains available.

### Verification

On the fixed December snapshot, all three grids agreed across 562,567 city records. Eleven previously unmatched or conflicting records now agree with the provider. No other city changed. Four results remain empty and 84 disagree, including 46 flagged for policy review. These counts measure consistency with provider labels. Actual IP locations remain approximate.

See the [crate](https://crates.io/crates/rs-boundaries/0.4.0), [measurements](https://github.com/codixor/rs-boundaries/blob/v0.4.0/docs/BENCH.md) and [data notice](https://github.com/codixor/rs-boundaries/releases/download/v0.4.0/DATA-NOTICE.md). Keep the notice with redistributed data. These packs include © OpenStreetMap contributors under ODbL 1.0 and additional credited sources.
