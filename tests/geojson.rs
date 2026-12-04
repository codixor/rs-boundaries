#![cfg(feature = "geojson")]
#![forbid(unsafe_code)]
use rs_boundaries::{Boundaries, Bounds, geojson};
const DATA:&[u8]=br#"{"type":"FeatureCollection","features":[
 {"type":"Feature","id":"AA","properties":{"iso":"BB"},"geometry":{"type":"Polygon","coordinates":[[[-3,-3],[3,-3],[3,3],[-3,3],[-3,-3]],[[-0.5,-0.5],[-0.5,0.5],[0.5,0.5],[0.5,-0.5],[-0.5,-0.5]]]}},
 {"type":"Feature","id":"AA-1","properties":{"iso":"BB-1"},"geometry":{"type":"Polygon","coordinates":[[[1,1],[2,1],[2,2],[1,2],[1,1]]]}},
 {"type":"Feature","id":"CC","properties":{"iso":"DD"},"geometry":{"type":"MultiPolygon","coordinates":[[[[179,5],[180,5],[180,6],[179,6],[179,5]]],[[[-180,5],[-179,5],[-179,6],[-180,6],[-180,5]]]]}}
 ]}"#;
#[test]
fn all_grids_preserve_holes_seams_subdivisions_and_split_dateline() {
    for width in [60, 180, 360] {
        let pack = geojson::from_reader(DATA, width, None).unwrap();
        assert_eq!(pack, geojson::from_reader(DATA, width, None).unwrap());
        let db = Boundaries::from_bytes(&pack).unwrap();
        assert_eq!(db.dimensions(), (width, width / 2));
        assert!(!db.has_border_refinements());
        for (lat, lon) in [(0., 0.), (0.2, -0.2), (-0.2, 0.2)] {
            assert!(!db.is_in(lat, lon, "AA").unwrap());
        }
        for (lat, lon) in [(0., 1.), (1., 0.), (-1., -1.), (2.5, 2.5)] {
            assert!(db.is_in(lat, lon, "AA").unwrap());
        }
        assert_eq!(
            db.ids(1.5, 1.5).unwrap().collect::<Vec<_>>(),
            ["AA-1", "AA"]
        );
        for x in [179.5, -179.5, 180., -180., 540.] {
            assert!(db.is_in(5.5, x, "CC").unwrap());
        }
        assert!(!db.is_in(5.5, 0., "CC").unwrap());
        let b = Bounds::new(1.2, 1.2, 1.8, 1.8).unwrap();
        assert!(db.intersecting_ids(b).contains("AA-1"));
        if width == 360 {
            assert!(db.containing_ids(b).contains("AA-1"))
        }
    }
}
#[test]
fn property_ids_and_cli_output() {
    use std::{fs, process::Command};
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("data.geojson");
    let output = dir.path().join("areas.bin");
    fs::write(&input, DATA).unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_boundaries"))
            .arg("import-geojson")
            .arg(&input)
            .arg(&output)
            .args(["360", "iso"])
            .output()
            .unwrap()
    };
    assert!(run().status.success());
    assert!(!run().status.success());
    let db = Boundaries::open(output).unwrap();
    assert_eq!(
        db.ids(1.5, 1.5).unwrap().collect::<Vec<_>>(),
        ["BB-1", "BB"]
    );
}
#[cfg(feature = "geojson-lz4")]
#[test]
fn standard_frame_produces_identical_pack() {
    let mut frame = Vec::new();
    rs_geojson::GeoJson::from_slice(DATA)
        .unwrap()
        .write_lz4(&mut frame)
        .unwrap();
    assert_eq!(
        geojson::from_reader(frame.as_slice(), 360, None).unwrap(),
        geojson::from_reader(DATA, 360, None).unwrap()
    );
    frame.pop();
    assert!(geojson::from_reader(frame.as_slice(), 360, None).is_err());
}
#[test]
fn reject_ambiguous_or_unrepresentable_features() {
    assert!(geojson::from_reader(DATA, 90, None).is_err());
    assert!(geojson::from_reader(DATA, 360, Some("missing")).is_err());
    for g in [
        "null",
        r#"{"type":"Point","coordinates":[0,0]}"#,
        r#"{"type":"Polygon","coordinates":[[[179,0],[-179,0],[-179,1],[179,0]]]}"#,
        r#"{"type":"Polygon","coordinates":[[[0,0],[1,1],[1,0],[0,1],[0,0]]]}"#,
        r#"{"type":"Polygon","coordinates":[[[0,0],[0.00000001,0],[0,0.00000001],[0,0]]]}"#,
    ] {
        let json = format!(r#"{{"type":"Feature","id":"AA","properties":null,"geometry":{g}}}"#);
        assert!(
            geojson::from_reader(json.as_bytes(), 360, None).is_err(),
            "{g}"
        );
    }
    let dup = String::from_utf8(DATA.to_vec())
        .unwrap()
        .replace("AA-1", "AA");
    assert!(geojson::from_reader(dup.as_bytes(), 360, None).is_err());
}

#[test]
fn multiple_parts_and_an_interior_hole_share_a_cell() {
    let data=br#"{"type":"Feature","id":42,"properties":null,"geometry":{"type":"MultiPolygon","coordinates":[
      [[[0.1,0.1],[0.6,0.1],[0.6,0.6],[0.1,0.6],[0.1,0.1]],
       [[0.2,0.2],[0.2,0.4],[0.4,0.4],[0.4,0.2],[0.2,0.2]]],
      [[[0.7,0.7],[0.9,0.7],[0.9,0.9],[0.7,0.9],[0.7,0.7]]]
    ]}}"#;
    let doc = rs_geojson::GeoJson::from_slice(data).unwrap();
    let pack = geojson::from_document(&doc, 360, None).unwrap();
    let db = Boundaries::from_bytes(&pack).unwrap();
    assert!(db.is_in(0.5, 0.5, "42").unwrap());
    assert!(!db.is_in(0.3, 0.3, "42").unwrap());
    assert!(!db.is_in(0.65, 0.65, "42").unwrap());
    assert_eq!(db.ids(0.8, 0.8).unwrap().collect::<Vec<_>>(), ["42"]);
}

#[test]
fn clipping_a_concave_polygon_can_leave_two_islands() {
    // The connecting bar is south of the equator, outside the northern cell.
    let data=br#"{"type":"Feature","id":"U","properties":null,"geometry":{"type":"Polygon","coordinates":[[
      [0.1,-0.5],[0.9,-0.5],[0.9,0.8],[0.7,0.8],[0.7,-0.2],[0.3,-0.2],[0.3,0.8],[0.1,0.8],[0.1,-0.5]
    ]]}}"#;
    let db = Boundaries::from_bytes(&geojson::from_reader(&data[..], 360, None).unwrap()).unwrap();
    for (lat, lon, inside) in [
        (0.4, 0.2, true),
        (0.4, 0.5, false),
        (0.4, 0.8, true),
        (-0.4, 0.5, true),
    ] {
        assert_eq!(db.is_in(lat, lon, "U").unwrap(), inside);
    }
}

#[test]
fn importer_checks_box_dimensions_before_clipping() {
    let data=br#"{"type":"Feature","id":"XY","bbox":[0,0,0,1,1,5],"properties":null,"geometry":{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,0]]]}}"#;
    assert!(matches!(
        geojson::from_reader(&data[..], 60, None),
        Err(geojson::ImportError::Input(_))
    ));
}

#[cfg(feature = "geojson-lz4")]
#[test]
fn importer_reads_the_whole_frame_across_empty_blocks() {
    // Independent LZ4 frame with stored blocks and no optional checksums.
    let mut frame = vec![4, 34, 77, 24, 0x60, 0x40, 0x82];
    for part in [&DATA[..20], &[][..], &DATA[20..], &[][..]] {
        frame.extend((0x8000_0000u32 | part.len() as u32).to_le_bytes());
        frame.extend(part);
    }
    frame.extend([0; 4]);
    assert_eq!(
        geojson::from_reader(&frame[..], 60, None).unwrap(),
        geojson::from_reader(DATA, 60, None).unwrap()
    );
    frame.truncate(frame.len() - 4);
    frame.extend(0x8000_0001u32.to_le_bytes());
    frame.push(b'x');
    frame.extend([0; 4]);
    assert!(matches!(
        geojson::from_reader(&frame[..], 60, None),
        Err(geojson::ImportError::Input(_))
    ));
}
