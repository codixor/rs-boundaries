#![cfg(feature = "geojson")]
#![forbid(unsafe_code)]
use rs_boundaries::{
    Boundaries, Bounds,
    geojson::{self, LongitudePolicy as Policy, SourcePolygons},
};
use rs_geojson::GeoJson;

#[test]
fn long_cartesian_edges_are_explicit() {
    for ring in [
        "[-100,0],[100,0],[100,1],[-100,1],[-100,0]",
        "[-100,0],[0,0],[100,0],[100,1],[0,1],[-100,1],[-100,0]",
    ] {
        let json = format!(
            r#"{{"type":"Feature","id":"LAND","properties":null,"geometry":{{"type":"Polygon","coordinates":[[{ring}]]}}}}"#
        );
        let doc = GeoJson::from_slice(json.as_bytes()).unwrap();
        let source = SourcePolygons::from_document(&doc, None, Policy::Cartesian).unwrap();
        let bytes = geojson::from_document_with_policy(&doc, 60, None, Policy::Cartesian).unwrap();
        let db = Boundaries::from_bytes(&bytes).unwrap();
        for (x, inside) in [(0., true), (99., true), (179., false), (-179., false)] {
            assert_eq!(db.is_in(0.5, x, "LAND").unwrap(), inside);
            assert_eq!(source.ids(0.5, x).unwrap().next().is_some(), inside);
        }
    }
}

#[test]
fn nearly_full_turn_cannot_be_contained_by_one_tile() {
    let doc=br#"{"type":"Feature","id":"XY","properties":null,"geometry":{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,1],[0,0]]]}}"#;
    let db = Boundaries::from_bytes(&geojson::from_reader(&doc[..], 360, None).unwrap()).unwrap();
    for (w, e, covered) in [
        (0., 0., true),
        (0., 1e-14, true),
        (1e-14, 0., false),
        (0., 360f64.next_down(), false),
    ] {
        let b = Bounds::new(0.25, w, 0.75, e).unwrap();
        assert_eq!(db.containing_ids(b).contains("XY"), covered);
        assert!(db.intersecting_ids(b).contains("XY"));
    }
}

#[test]
fn fractional_queries_and_source_edge_policy() {
    let data=br#"{"type":"FeatureCollection","features":[
    {"type":"Feature","id":"LOW","properties":null,"geometry":{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,0.5],[0,0]]]}},
    {"type":"Feature","id":"HIGH","properties":null,"geometry":{"type":"Polygon","coordinates":[[[0,0],[1,0.5],[1,1],[0,1],[0,0]]]}}]}"#;
    let db = Boundaries::from_bytes(&geojson::from_reader(&data[..], 360, None).unwrap()).unwrap();
    let source = SourcePolygons::from_reader(&data[..], None, Policy::RequireSplit).unwrap();
    let (x, y) = (16384.25 / 65535., 8192.75 / 65535.);
    assert!(db.ids(y, x).unwrap().eq(["HIGH"]));
    assert!(source.ids(y, x).unwrap().eq(["HIGH"]));
    assert!(source.ids(0.25, 360.5).unwrap().eq(["LOW", "HIGH"]));
    assert!(source.near_edge(y, x, 0.00002).unwrap());
    assert!(!source.near_edge(0.8, 0.5, 0.01).unwrap());
    assert!(source.near_edge(y, x, -1.).is_err());
    assert!(source.ids(91., x).is_err());
}

#[test]
fn independent_polygon_reference() {
    let plain = &include_bytes!("data/paired.geojson")[..];
    let doc = GeoJson::from_slice(plain).unwrap();
    let source = SourcePolygons::from_document(&doc, None, Policy::RequireSplit).unwrap();
    let (names, rows) = reference();
    for (width, limit) in [
        (60, [2, 262, 2, 1]),
        (180, [1, 91, 0, 0]),
        (360, [0, 1, 0, 0]),
    ] {
        let bytes = geojson::from_document(&doc, width, None).unwrap();
        #[cfg(feature = "geojson-lz4")]
        assert_eq!(
            geojson::from_reader(&include_bytes!("data/paired.lz4")[..], width, None).unwrap(),
            bytes
        );
        let db = Boundaries::from_bytes(&bytes).unwrap();
        let mut wrong = [0; 4];
        for row in rows.as_chunks::<18>().0 {
            let expected = names[row[1] as usize];
            let x = f64::from_le_bytes(row[2..10].try_into().unwrap());
            let y = f64::from_le_bytes(row[10..18].try_into().unwrap());
            assert!(source.ids(y, x).unwrap().eq([expected]), "{x} {y}");
            let mut ids = db.ids(y, x).unwrap();
            let id = ids.next().expect("missing coverage");
            assert!(ids.next().is_none(), "overlap at {x} {y}");
            wrong[row[0] as usize] += usize::from(id != expected);
        }
        eprintln!("width {width} wrong by group {wrong:?}");
        assert!(
            wrong.into_iter().zip(limit).all(|(n, max)| n <= max),
            "{width} {wrong:?}"
        );
    }
}

#[test]
fn source_preserves_thin_features_and_both_dateline_spellings() {
    let data=br#"{"type":"Feature","id":"SLIVER","properties":null,"geometry":{"type":"Polygon","coordinates":[[[179.9999999,0],[180,0],[180,1],[179.9999999,1],[179.9999999,0]]]}}"#;
    let source = SourcePolygons::from_reader(&data[..], None, Policy::RequireSplit).unwrap();
    for lon in [179.99999995, 180., -180., 540.] {
        assert!(source.ids(0.5, lon).unwrap().eq(["SLIVER"]));
    }
    assert!(source.near_edge(0.5, -179.999999, 0.000002).unwrap());
    assert!(geojson::from_reader(&data[..], 360, None).is_err());
}

fn reference() -> ([&'static str; 8], Vec<u8>) {
    let names = [
        "US-IN", "US-IL", "US-TX", "US-AR", "US-SC", "US-NC", "AT", "DE",
    ];
    // Generated by scripts/reference.py using Shapely, independent of geo.
    let rows =
        lz4_flex::block::decompress_size_prepended(include_bytes!("data/expected.block")).unwrap();
    assert_eq!(rows.len(), 12400 * 18);
    (names, rows)
}

#[test]
#[ignore = "requires the three release packs"]
fn recognized_packs_match_independent_reference() {
    let root = std::path::PathBuf::from(std::env::var_os("BOUNDARY_PACKS").unwrap());
    let (names, rows) = reference();
    for file in [
        "boundaries-small.bin",
        "boundaries-medium.bin",
        "boundaries.bin",
    ] {
        let db = Boundaries::open(root.join(file)).unwrap();
        for row in rows.as_chunks::<18>().0 {
            let expected = names[row[1] as usize];
            let x = f64::from_le_bytes(row[2..10].try_into().unwrap());
            let y = f64::from_le_bytes(row[10..18].try_into().unwrap());
            assert!(
                db.ids(y, x)
                    .unwrap()
                    .filter(|id| names.contains(id))
                    .eq([expected]),
                "{file} {x} {y}"
            );
        }
    }
}
