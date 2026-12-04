"""Download and verify the exact maintenance inputs in a scratch directory."""

import hashlib
import subprocess
import sys
from pathlib import Path

out = Path(sys.argv[1])
out.mkdir(exist_ok=True, parents=True)
base = "https://www.geoboundaries.org/data/snapshots/1c423398df24ddf6e730b116567d2181c9782778d0459c3f3b76ca2f9f12b6bc/gbOpen"
urls = {
    "ibc.zip": "https://www.internationalboundarycommission.org/uploads/shapefile/us-canada-boundary-v1-3.zip",
    "ne.zip": "https://naturalearth.s3.amazonaws.com/10m_cultural/ne_10m_admin_0_map_units.zip",
    "ice.zip": "https://naturalearth.s3.amazonaws.com/10m_physical/ne_10m_antarctic_ice_shelves_polys.zip",
    "canada-simple.geojson": base
    + "/CAN/ADM1/geoBoundaries-CAN-ADM1_simplified.geojson",
    "taiwan.geojson": base + "/TWN/ADM1/geoBoundaries-TWN-ADM1.geojson",
}
for manifest in ["geometry", "sources"]:
    for line in Path(f"scripts/{manifest}.sha256").read_text().splitlines():
        digest, name = line.split()
        path = out / name
        if not path.exists():
            url = urls.get(
                name,
                "https://raw.githubusercontent.com/westnordost/country-boundaries-rust/4bcb9e7509c7011fc8aebc27554cf66db1e8e34c/data/"
                + name,
            )
            subprocess.run(
                ["curl", "-fsSL", "--max-time", "90", "--retry", "2", url, "-o", path],
                check=True,
            )
        if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            raise ValueError(
                f"Changed input {name}. Review vintage and licence before updating."
            )
