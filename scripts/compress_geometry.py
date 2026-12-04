"""Compress the three maintenance deltas with python-lz4 4.4.5."""

import sys
from pathlib import Path

import lz4.block

for width in [60, 180, 360]:
    path = Path(sys.argv[1]) / f"{width}.delta"
    raw = path.read_bytes()
    data = lz4.block.compress(raw, mode="high_compression", compression=12)
    assert lz4.block.decompress(data) == raw
    (Path("src/world") / (path.name + ".lz4")).write_bytes(data)
