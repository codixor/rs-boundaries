"""Extract the two splice endpoints from each trusted, hash-pinned v2 grid."""
import hashlib
import io
from pathlib import Path

import shapely as geo


def joins(directory, zones):
    result = {}
    for row in Path("scripts/sources.sha256").read_text().splitlines():
        digest, name = row.split()
        data = (directory / name).read_bytes()
        if hashlib.sha256(data).hexdigest() != digest:
            raise ValueError(f"unexpected raster {name}")
        stream = io.BytesIO(data)

        def n(size):
            return int.from_bytes(stream.read(size), "big")

        def label():
            return stream.read(n(2)).decode("ascii")

        assert n(2) == 2
        for _ in range(n(4)):
            label()
            stream.read(8)
        width = n(4)
        step = 360 / width
        wanted = {}
        for state, ids, bounds, _, _ in zones:
            west, south, east, north = bounds
            col = int((west + 180) / step)
            row = int((90 - south) / step)
            assert col == int((east + 180) / step)
            assert row == int((90 - north) / step)
            wanted[row * width + col] = state, ids, bounds
        for cell in range(n(4)):
            for _ in range(n(1)):
                label()
            parts = {}
            for _ in range(n(1)):
                key = label()
                keep = cell in wanted and key in wanted[cell][1]
                groups = []
                for _ in range(2):
                    rings = []
                    for _ in range(n(1)):
                        count = n(4)
                        if not keep:
                            stream.seek(4 * count, 1)
                            continue
                        x = -180 + cell % width * step
                        y = 90 - (1 + cell // width) * step
                        rings.append(geo.Polygon([
                            (x + n(2) * step / 65535, y + n(2) * step / 65535)
                            for _ in range(count)
                        ]))
                    if keep:
                        groups.append(geo.union_all(rings))
                if keep:
                    parts.setdefault(key, []).append(groups[0].difference(groups[1]))
            if cell not in wanted:
                continue
            state, ids, bounds = wanted[cell]
            rect = geo.box(*bounds)
            a, b = [geo.union_all(parts[key]).intersection(rect) for key in ids]
            assert a.union(b).equals(rect) and a.intersection(b).area == 0
            line = geo.line_merge(a.boundary.intersection(b.boundary))
            assert line.geom_type == "LineString" and line.is_simple
            ends = sorted(line.intersection(rect.boundary).geoms, key=lambda p: p.y)
            bottom, top = ends
            west, south, east, north = bounds
            assert bottom.y == south and top.y == north
            assert west < line.bounds[0] and line.bounds[2] < east
            result[width, state] = (bottom.x, top.x, a.covers(geo.Point(east, (south+north)/2)))
    return result

