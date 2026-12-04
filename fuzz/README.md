# Fuzzing

Run from this directory on Linux. CI uses address sanitization and 45 seconds per target. Increase the time for extended local runs.

```sh
rustup toolchain install nightly-2026-11-13 --profile minimal
cargo install cargo-fuzz --version 0.13.2 --locked
cargo run --locked --example seeds
cargo +nightly-2026-11-13 fuzz run reader --sanitizer address -- -max_total_time=45 -max_len=65536
cargo +nightly-2026-11-13 fuzz run builder --sanitizer address -- -max_total_time=45 -max_len=65536
cargo +nightly-2026-11-13 fuzz run importer --sanitizer address -- -max_total_time=45 -max_len=65536
```

The reader target exercises both file decoding and checksum-valid synthetic payloads. The builder target reopens accepted outputs and compares stream and slice builds. Synthetic seeds include islands and a hole.

The importer generates rectangles, compares plain and LZ4 imports byte for byte, and checks packed and source membership against known interior and exterior points.
