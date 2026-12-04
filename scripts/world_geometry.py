"""Generate the pinned world-pack cell changes. See DATA-NOTICE.md."""

import hashlib
import io
import json
import math
import struct
import sys
import zipfile
from pathlib import Path

import shapefile
import shapely as g
from shapely.geometry import Point, box, shape
from shapely.ops import split, substring

root = Path(sys.argv[1])
rasters = Path(sys.argv[2])


def admin(name, region):
    for f in json.loads((root / name).read_bytes())["features"]:
        if f["properties"]["shapeName"] == region:
            return shape(f["geometry"])
    raise ValueError(region)


def shp(name):
    with zipfile.ZipFile(root / name) as z:
        return shapefile.Reader(
            shp=io.BytesIO(z.read(next(p for p in z.namelist() if p.endswith(".shp"))))
        )


def shapes(name, zone):
    with shp(name) as f:
        return g.union_all(
            [
                shape(s.__geo_interface__).intersection(zone)
                for s in f.iterShapes()
                if box(*s.bbox).intersects(zone)
            ]
        )


def polygons(p):
    if p.is_empty:
        return []
    if p.geom_type == "Polygon":
        return [p]
    return [item for part in getattr(p, "geoms", []) for item in polygons(part)]


def polygonal(p):
    return g.union_all(polygons(p))


class Grid:
    def __init__(self, data):
        stream = io.BytesIO(data)

        def n(size):
            return int.from_bytes(stream.read(size), "big")

        def label():
            return stream.read(n(2)).decode("ascii")

        assert n(2) == 2
        self.names = [(label(), stream.read(8)) for _ in range(n(4))]
        self.width = n(4)
        self.step = 360 / self.width
        self.cells = []
        for i in range(n(4)):
            full = [(label(), None) for _ in range(n(1))]
            for _ in range(n(1)):
                key = label()
                start = stream.tell()
                for _ in range(2):
                    for _ in range(n(1)):
                        count = n(4)
                        stream.seek(4 * count, 1)
                full.append((key, data[start : stream.tell()]))
            self.cells.append(full)
        assert not stream.read()

    def origin(self, i):
        return -180 + i % self.width * self.step, 90 - (1 + i // self.width) * self.step

    def tile(self, i):
        x, y = self.origin(i)
        return box(x, y, x + self.step, y + self.step)

    def indices(self, zone):
        a, b, c, d = zone.bounds
        for j in range(
            max(0, math.floor((90 - d) / self.step)),
            min(self.width // 2, math.ceil((90 - b) / self.step)),
        ):
            for i in range(
                max(0, math.floor((a + 180) / self.step)),
                min(self.width, math.ceil((c + 180) / self.step)),
            ):
                yield j * self.width + i

    def decode(self, i, body):
        if body is None:
            return self.tile(i)
        x, y = self.origin(i)
        s = io.BytesIO(body)

        def n(k):
            return int.from_bytes(s.read(k), "big")

        groups = []
        for _ in range(2):
            rings = []
            for _ in range(n(1)):
                points = [
                    (x + n(2) * self.step / 65535, y + n(2) * self.step / 65535)
                    for _ in range(n(4))
                ]
                rings.append(g.make_valid(g.Polygon(points)))
            groups.append(g.union_all(rings))
        return polygonal(groups[0].difference(groups[1]))

    def area(self, key, zone):
        return g.union_all(
            [
                self.decode(i, b)
                for i in self.indices(zone)
                for k, b in self.cells[i]
                if k == key
            ]
        ).intersection(zone)


zones = [
    ("niagara", box(-79.11, 43.05, -79.02, 43.13), "CA"),
    ("cornwall", box(-74.72, 44.96, -74.57, 45.04), "CA"),
    ("clyde", box(-68.9, 70.34, -68.37, 70.62), "CA"),
]


def inputs():
    nu = admin("canada-simple.geojson", "Nunavut")
    matsu = admin("taiwan.geojson", "Matsu Islands")
    lines = {k: g.line_merge(shapes("ibc.zip", z)) for k, z, _ in zones[:2]}
    return nu, matsu, lines


def uint(n, size=4):
    return int(n).to_bytes(size, "big")


def label(name):
    return uint(len(name), 2) + name.encode("ascii")


def encode_cell(entries):
    full = [label(k) for k, b in entries if b is None]
    partial = [label(k) + b for k, b in entries if b is not None]
    return (
        uint(len(full), 1) + b"".join(full) + uint(len(partial), 1) + b"".join(partial)
    )


def encode_geometry(grid, i, key, geom):
    # Round after clipping. Repair collapsed sub-grid slivers on the integer
    # lattice, then encode each polygon separately so islands in holes survive.
    from shapely.affinity import affine_transform

    x, y = grid.origin(i)
    k = 65535 / grid.step
    local = affine_transform(geom, [k, 0, 0, k, -x * k, -y * k])
    local = g.set_precision(polygonal(g.make_valid(local)), 1)
    if local.equals(box(0, 0, 65535, 65535)):
        return [(key, None)]

    def ring(r):
        pts = list(r.coords)[:-1]
        assert 3 <= len(pts) <= 65536
        return uint(len(pts)) + b"".join(
            struct.pack(">HH", int(a), int(b)) for a, b in pts
        )

    return [
        (
            key,
            b"\x01"
            + ring(p.exterior)
            + uint(len(p.interiors), 1)
            + b"".join(ring(r) for r in p.interiors),
        )
        for p in polygons(local)
    ]


def change(grid, key, remove, add):
    scope = g.union_all([remove, add])
    if scope.is_empty:
        return
    g.prepare(scope)
    for i in grid.indices(scope):
        tile = grid.tile(i)
        if not scope.intersects(tile) or scope.intersection(tile).area == 0:
            continue
        entries = grid.cells[i]
        old = g.union_all([grid.decode(i, b) for k, b in entries if k == key])
        new = old.difference(remove.intersection(tile)).union(add.intersection(tile))
        grid.cells[i] = [(k, b) for k, b in entries if k != key] + encode_geometry(
            grid, i, key, new
        )


def river(grid, key, z, official):
    # Join to the original shared boundary at the two crossings of the
    # rectangle. No rectangular replacement edge is introduced.
    ca = grid.area("CA", z)
    us = grid.area("US", z)
    assert ca.union(us).equals(z) and ca.intersection(us).area == 0
    old = g.line_merge(ca.boundary.intersection(us.boundary))
    assert old.geom_type == "LineString"
    ends = [Point(old.coords[j]) for j in (0, -1)]
    if ends[1].distance(Point(official.coords[0])) < ends[0].distance(
        Point(official.coords[0])
    ):
        ends.reverse()
    core = substring(official, 0.07, 0.93, normalized=True)
    line = g.LineString([ends[0], *core.coords, ends[1]])
    assert line.is_simple
    a, _other = sorted(
        split(z, line).geoms, key=lambda p: p.intersection(ca).area, reverse=True
    )
    assert a.intersection(ca).area > ca.area * 0.8
    lost = ca.difference(a)
    gained = a.difference(ca)
    for code in ["US", "US-NY"]:
        change(grid, code, gained, lost)
    change(grid, "CA", lost, gained)
    if key == "niagara":
        change(grid, "CA-ON", lost, gained)
    else:
        # The international line does not resolve the Ontario/Quebec split.
        # Retain existing provincial evidence only on the Canadian side.
        for code in ["CA-ON", "CA-QC"]:
            change(grid, code, lost, g.Polygon())


def clyde(grid, nu):
    z = box(-70, 69.8, -67.4, 71)
    old = grid.area("CA-NU", z)
    new = g.make_valid(nu).intersection(z)

    # Only complete differences bounded by real crossings, never a hard
    # switch at the clipping rectangle. Leave remote coast sections alone.
    def local(geom):
        return g.union_all([p for p in polygons(geom) if not p.intersects(z.boundary)])

    remove, add = local(old.difference(new)), local(new.difference(old))
    for k in ["CA", "CA-NU"]:
        change(grid, k, remove, add)


def antarctica():
    with shapefile.Reader(str(root / "ne.zip")) as f:
        land = next(
            shape(r.shape.__geo_interface__)
            for r in f.iterShapeRecords()
            if r.record["ISO_A2"] == "AQ"
        )
    # Grounded land only. Do not extrapolate a country from latitude.
    shelves = shapes("ice.zip", box(-180, -90, 180, -60))
    return (
        polygonal(land.difference(shelves))
        .simplify(0.003)
        .difference(shelves.simplify(0.003))
    )


def main():
    for row in Path("scripts/geometry.sha256").read_text().splitlines():
        digest, name = row.split()
        if hashlib.sha256((root / name).read_bytes()).hexdigest() != digest:
            raise ValueError("unexpected geometry " + name)
    nu, matsu, lines = inputs()
    aq = antarctica()
    for row in Path("scripts/sources.sha256").read_text().splitlines():
        digest, name = row.split()
        data = (rasters / name).read_bytes()
        assert hashlib.sha256(data).hexdigest() == digest
        grid = Grid(data)
        previous = grid.cells.copy()
        for key, z, _ in zones[:2]:
            river(grid, key, z, lines[key])
        clyde(grid, nu)
        for k in ["CN", "CN-FJ"]:
            change(grid, k, matsu, g.Polygon())
        change(grid, "TW", g.Polygon(), matsu)
        # Index separate pieces before clipping to keep maintenance bounded.
        pieces = polygons(aq)
        tree = g.STRtree(pieces)
        for i in grid.indices(aq):
            tile = grid.tile(i)
            selected = [pieces[j].intersection(tile) for j in sorted(tree.query(tile))]
            if selected:
                grid.cells[i] = grid.cells[i] + encode_geometry(
                    grid, i, "AQ", g.union_all(selected)
                )
        changes = [
            (i, encode_cell(cell))
            for i, cell in enumerate(grid.cells)
            if cell != previous[i]
        ]
        body = bytes.fromhex(digest) + struct.pack(">d", aq.area) + uint(len(changes))
        body += b"".join(uint(i) + uint(len(value)) + value for i, value in changes)
        (root / f"{grid.width}.delta").write_bytes(body)
        print(grid.width, len(changes), len(body), flush=True)


if __name__ == "__main__":
    main()
