"""Rebuild test vectors with Shapely 2.2 and python-lz4 4.4.5.

The four clipped Census/BEV pairs and their attribution are in DATA-NOTICE.md.
All distances use a local planar approximation, not a geodesic buffer.
"""
import json
import math
import struct
from pathlib import Path

import lz4.block
import lz4.frame
import shapely as g
from shapely.affinity import scale
from shapely.geometry import shape

root = Path("tests/data")
raw = (root / "paired.geojson").read_bytes()
(root / "paired.lz4").write_bytes(lz4.frame.compress(raw, content_checksum=True))
features = json.loads(raw)["features"]
rows = bytearray()
for k in range(0, len(features), 2):
    a, b = [shape(f["geometry"]) for f in features[k:k+2]]
    box = a.union(b)
    west, south, east, north = box.bounds
    assert box.equals(box.envelope) and a.intersection(b).area == 0
    g.prepare(a)
    g.prepare(b)

    def record(group, x, y):
        p = g.Point(x, y)
        assert a.contains(p) != b.contains(p)
        rows.extend(struct.pack("<BBdd", group, k + int(b.contains(p)), x, y))

    for i in range(50):
        for j in range(50):
            record(0, west+(i+.5)*(east-west)/50, south+(j+.5)*(north-south)/50)
    sx = 111320 * math.cos(math.radians((south+north)/2))
    sy = 111320
    line = g.line_merge(a.boundary.intersection(box.buffer(-0.0004)))
    m = scale(line, xfact=sx, yfact=sy, origin=(0, 0))
    for i in range(100):
        d = (i+.5)*m.length/100
        c, u, v = [m.interpolate(t) for t in (d, d-.01, d+.01)]
        dx, dy = v.x-u.x, v.y-u.y
        r = math.hypot(dx, dy)
        for group, dist in enumerate([1, 5, 15], 1):
            for sign in [-1, 1]:
                record(group, (c.x+sign*dist*dy/r)/sx, (c.y-sign*dist*dx/r)/sy)
(root / "expected.block").write_bytes(lz4.block.compress(bytes(rows)))
