#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
rev=4bcb9e7509c7011fc8aebc27554cf66db1e8e34c
mkdir -p target/sources
for grid in 60x30 180x90 360x180; do
  file="boundaries$grid.ser"
  curl --fail --silent --show-error --location --retry 3 --max-time 90 \
    "https://raw.githubusercontent.com/westnordost/country-boundaries-rust/$rev/data/$file" \
    -o "target/sources/$file"
done
(cd target/sources && sha256sum -c ../../scripts/sources.sha256)
cargo build --locked --release --features build --bin boundaries
out=$(mktemp -d target/packs.XXXXXXXX)
for pair in 60x30:boundaries-small 180x90:boundaries-medium 360x180:boundaries; do
  target/release/boundaries build-world "target/sources/boundaries${pair%:*}.ser" "$out/${pair#*:}.bin"
done
cp DATA-NOTICE.md "$out/"
(cd "$out" && sha256sum -c ../../scripts/packs.sha256 && sha256sum *.bin DATA-NOTICE.md > SHA256SUMS)
test "$(target/release/boundaries lookup "$out/boundaries.bin" 25.2048 55.2708)" = AE
echo "Verified packs in $out"
if [[ -n "${GITHUB_OUTPUT:-}" ]]; then echo "dir=$out" >> "$GITHUB_OUTPUT"; fi
