# Boundary data

The three release databases are derived from © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright) and are available under the [Open Database License 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Provide visible attribution and the licence link when using the data. Preserve applicable share-alike and database access obligations when redistributing or modifying them.

The source is the simplified JOSM-derived raster distributed by Tobias Zwick in [country-boundaries-rust at 4bcb9e7](https://github.com/westnordost/country-boundaries-rust/tree/4bcb9e7509c7011fc8aebc27554cf66db1e8e34c/data). The upstream Rust implementation is Apache-2.0. Its code licence is separate from the database licence.

The [Rust converter](https://github.com/codixor/rs-boundaries/tree/v0.1.0/src) preserves local integer coordinates and source area ordering. It interns identifiers, encodes repeated cell runs and shared vertices, and compresses the resulting streams. The [rebuild script](https://github.com/codixor/rs-boundaries/blob/v0.1.0/scripts/packs.sh) and input hashes reproduce all three derivative databases. Source simplification and limited subdivision coverage still apply.


## Local border data in the reader

These four clipped polygons are distributed in the reader separately from the unchanged ODbL pack bytes. Keep this notice when redistributing the data. The software licence applies to code. The BEV geometry has its own attribution terms below.

* Indiana, Texas and South Carolina use U.S. Census Bureau [TIGERweb States, January 2026](https://tigerweb.geo.census.gov/arcgis/rest/services/TIGERweb/State_County/MapServer/0) geometry. The Census coordinate service independently returned [Indiana](https://geocoding.geo.census.gov/geocoder/geographies/coordinates?x=-87.5202&y=41.7071&benchmark=Public_AR_Current&vintage=Current_Current&layers=States&format=json), [Texas](https://geocoding.geo.census.gov/geocoder/geographies/coordinates?x=-94.0433&y=33.4216&benchmark=Public_AR_Current&vintage=Current_Current&layers=States&format=json) and [South Carolina](https://geocoding.geo.census.gov/geocoder/geographies/coordinates?x=-80.8502&y=35.0076&benchmark=Public_AR_Current&vintage=Current_Current&layers=States&format=json) for the review points. These live endpoints may change vintage.
* Austrian geometry © BEV 2025, [Verwaltungsgrenzen 1:50,000, 1 October 2025](https://data.bev.gv.at/geonetwork/srv/api/records/a1c6cd3c-30af-47cb-bd65-9f864e38db48), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). We dissolved local cadastral boundaries, transformed EPSG:31287 to WGS84, clipped and rounded the result. The polygon includes 47.6667° N, 12.1833° E. The generalized line carries positional uncertainty.

| Interior / other side | West | South | East | North |
|---|---:|---:|---:|---:|
| US-IN / US-IL | −87.54 | 41.68 | −87.50 | 41.72 |
| US-TX / US-AR | −94.06 | 33.40 | −94.02 | 33.44 |
| US-SC / US-NC | −80.88 | 35.001 | −80.82 | 35.03 |
| AT / DE | 12.16 | 47.65 | 12.21 | 47.69 |

Each rectangle includes its west and south edges. The reader rounds query coordinates to nanodegrees in these cells and tests a polygon rounded to microdegrees. Within each rectangle the other jurisdiction occupies the complement. A horizontal ray counts crossings strictly to the east with the lower endpoint included. Outside each window the simplified raster resumes, so discontinuities are possible at the window edges. These are approximate geographical assignments.

To reproduce the checked-in geometry, obtain the following snapshots and run `python scripts/refinements.py DIRECTORY` in the repository. The script pins source hashes and lists the maintenance dependencies. If a live service changes, review the new vintage before regenerating. Neither building packs nor querying them needs Python.

```sh
for id in 18 48 45; do
  curl -fL "https://tigerweb.geo.census.gov/arcgis/rest/services/TIGERweb/State_County/MapServer/0/query?where=STATE%3D%27${id}%27&outFields=STATE&returnGeometry=true&outSR=4326&f=geojson" -o "$id.json"
done
curl -fL https://data.bev.gv.at/download/Verwaltungsgrenzen/shp/20251001/VGD_Oesterreich_gen_50_20251001.zip -o at.zip
```
