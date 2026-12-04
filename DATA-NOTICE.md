# Boundary data

The three release databases are derived from © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright) and are available under the [Open Database License 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Provide visible attribution and the licence link when using the data. Preserve applicable share-alike and database access obligations when redistributing or modifying them.

The source is the simplified JOSM-derived raster distributed by Tobias Zwick in [country-boundaries-rust at 4bcb9e7](https://github.com/westnordost/country-boundaries-rust/tree/4bcb9e7509c7011fc8aebc27554cf66db1e8e34c/data). The upstream Rust implementation is Apache-2.0. Its code licence is separate from the database licence.

The [Rust converter](https://github.com/codixor/rs-boundaries/tree/v0.1.0/src) preserves local integer coordinates and source area ordering. It interns identifiers, encodes repeated cell runs and shared vertices, and compresses the resulting streams. The [rebuild script](https://github.com/codixor/rs-boundaries/blob/v0.1.0/scripts/packs.sh) and input hashes reproduce all three derivative databases. Source simplification and limited subdivision coverage still apply.
