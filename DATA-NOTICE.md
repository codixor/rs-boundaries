# Boundary data

The three release databases are derived from © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright) and are available under the [Open Database License 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Provide visible attribution and the licence link when using the data. Preserve applicable share-alike and database access obligations when redistributing or modifying them.

The source is the simplified JOSM-derived raster distributed by Tobias Zwick in [country-boundaries-rust at 4bcb9e7](https://github.com/westnordost/country-boundaries-rust/tree/4bcb9e7509c7011fc8aebc27554cf66db1e8e34c/data). The upstream Rust implementation is Apache-2.0. Its code licence is separate from the database licence.

The [Rust converter](https://github.com/codixor/rs-boundaries/tree/v0.3.0/src) preserves local integer coordinates and source area ordering. It interns identifiers, encodes repeated cell runs and shared vertices, and compresses the resulting streams. The [rebuild script](https://github.com/codixor/rs-boundaries/blob/v0.3.0/scripts/packs.sh) and input hashes reproduce all three derivative databases. Source simplification and limited subdivision coverage still apply.


## Reviewed world pack inputs

The 0.3.0 description above covers the base raster. The world builder adds the following adapted data to the ODbL database. The compressed cell changes in src/world are database material too. Retain this notice with redistributed packs. The data are generalized and unsuitable for determining a legal boundary or a person's location.

* The Niagara and Cornwall segments use the [International Boundary Commission](https://www.internationalboundarycommission.org/uploads/shapefile/us-canada-boundary-v1-3.zip) Canada–US line v1.3. Contains information licensed under the [Open Government Licence – Canada](https://open.canada.ca/en/open-government-licence-canada). NAD83 positions are treated as WGS84 at this resolution. The middle 86% of each clipped line joins the existing raster at both ends. Both countries change together. At Cornwall a newly Canadian point can lack a province because this line cannot establish the Ontario–Quebec split.
* The Clyde River changes adapt 2023 Statistics Canada boundaries via the simplified Canada ADM1 layer from [geoBoundaries](https://www.geoboundaries.org/). Contains information adapted from Statistics Canada under the [Statistics Canada Open Licence](https://www.statcan.gc.ca/en/reference/licence). Only complete local differences enclosed within the study window are transferred to CA and CA-NU. This adaptation has no official endorsement.
* The Matsu polygons use the 2017 Taiwan ADM1 layer via geoBoundaries, Wambacher and © OpenStreetMap contributors under ODbL. Mapped island land uses TW for administration and is removed from CN and CN-FJ. This convention expresses no view on sovereignty. Water is never assigned TW by proximity.
* Credit for both ADM1 extracts goes to the William & Mary geoLab and Runfola et al., [geoBoundaries](https://doi.org/10.1371/journal.pone.0231866). The pinned downloads and checksums are in scripts/fetch_geometry.py and scripts/geometry.sha256.
* AQ uses [Natural Earth](https://www.naturalearthdata.com/) 1:10m map units and Antarctic ice shelves, public domain. Floating shelves are excluded and the result is simplified at 0.003 degrees before raster quantization. AQ denotes mapped land. It cannot identify a station, political authority or clock.
* The regression fixture adapts IP Geolocation by [DB-IP](https://db-ip.com/) and [GeoNames](https://www.geonames.org/) under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), with enriched zones from the [December city release](https://github.com/codixor/rs-geoip/releases/tag/v0.5.0). It pairs selected original fields with old and reviewed ODbL IDs. No IP intervals are included.

### Rebuild

Ordinary pack builds need Rust and the three pinned source rasters. Run `bash scripts/packs.sh`. For maintenance, regenerate the embedded deltas from the repository root with Python, Shapely 2.2.0, pyshp 3.1.11 and lz4 4.4.5. Use ordinary Python with assertions enabled.

```sh
python scripts/fetch_geometry.py target/geometry
python scripts/world_geometry.py target/geometry target/geometry
python scripts/compress_geometry.py target/geometry
bash scripts/packs.sh
git diff --exit-code -- src/world scripts/packs.sha256
```

Review upstream changes before updating any hash. Retain the old pack digests for reader compatibility. The five separate reader refinements below apply to both generations.

## Local border data in the reader

These five clipped border lines and their raster joins are distributed in the reader separately from the ODbL pack bytes. Keep this notice when redistributing the data. The software licence applies to code. The BEV geometry has its own attribution terms below.

* Indiana, Texas and South Carolina use U.S. Census Bureau [TIGERweb States, January 2026](https://tigerweb.geo.census.gov/arcgis/rest/services/TIGERweb/State_County/MapServer/0) geometry. The Census coordinate service independently returned [Indiana](https://geocoding.geo.census.gov/geocoder/geographies/coordinates?x=-87.5202&y=41.7071&benchmark=Public_AR_Current&vintage=Current_Current&layers=States&format=json), [Texas](https://geocoding.geo.census.gov/geocoder/geographies/coordinates?x=-94.0433&y=33.4216&benchmark=Public_AR_Current&vintage=Current_Current&layers=States&format=json) and [South Carolina](https://geocoding.geo.census.gov/geocoder/geographies/coordinates?x=-80.8502&y=35.0076&benchmark=Public_AR_Current&vintage=Current_Current&layers=States&format=json) for the review points. These live endpoints may change vintage.
* Austrian geometry © BEV 2025, [Verwaltungsgrenzen 1:50,000, 1 October 2025](https://data.bev.gv.at/geonetwork/srv/api/records/a1c6cd3c-30af-47cb-bd65-9f864e38db48), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). We dissolved local cadastral boundaries, transformed EPSG:31287 to WGS84, clipped the result. The polygon includes 47.6667° N, 12.1833° E. The generalized line carries positional uncertainty.

| First / second side | West | South | East | North | Government line latitude interval |
|---|---:|---:|---:|---:|---:|
| US-CA / US-NV | −119.992 | 38.94 | −119.895 | 38.978 | 38.947–38.967 |
| US-IN / US-IL | −87.548 | 41.65 | −87.49 | 41.747 | 41.678–41.722 |
| US-TX / US-AR | −94.07 | 33.38 | −94.01 | 33.46 | 33.398–33.442 |
| US-SC / US-NC | −80.90 | 35.0001 | −80.81 | 35.045 | 35.0008–35.032 |
| AT / DE | 12.14 | 47.63 | 12.23 | 47.71 | 47.648–47.692 |

The generator checks that both raster neighbours tile each corridor and share one continuous edge. It joins the government line to the actual southern and northern crossings for each grid. The two straight connecting segments are approximations. Both neighbours use complementary sides of the same line. The west and south rectangle edges are included. Outside, the original raster takes over.

The South Lake Tahoe segment corrects a coarse-grid disagreement at 38.9567° N, 119.944° W. The pinned California polygon contains that point.

The paired test polygons under `tests/data` clip the same Census and © BEV 2025 geometry to the earlier review rectangles and derive the opposite sides by subtraction. The Austrian derivatives retain CC BY 4.0 attribution as above. Run `python scripts/reference.py` to regenerate the compressed fixture and reference classifications.

To reproduce the checked-in geometry, obtain the following snapshots and run `python scripts/refinements.py DIRECTORY PINNED_RASTER_DIRECTORY` in the repository. The script pins source hashes and lists the maintenance dependencies. If a live service changes, review the new vintage before regenerating. Neither building packs nor querying them needs Python.

```sh
for id in 06 18 48 45; do
  curl -fL "https://tigerweb.geo.census.gov/arcgis/rest/services/TIGERweb/State_County/MapServer/0/query?where=STATE%3D%27${id}%27&outFields=STATE&returnGeometry=true&outSR=4326&f=geojson" -o "$id.json"
done
curl -fL https://data.bev.gv.at/download/Verwaltungsgrenzen/shp/20251001/VGD_Oesterreich_gen_50_20251001.zip -o at.zip
```
