#![no_main]
#![forbid(unsafe_code)]
use libfuzzer_sys::fuzz_target;
use rs_boundaries::{Boundaries, geojson};
fuzz_target!(|data: &[u8]| {
    let [a, b, c, d, ..] = data else { return };
    // An independent rectangle predicate, away from quantized edges.
    let x = i32::from(*a) - 128;
    let y = i32::from(*b) % 140 - 70;
    let w = x + 1 + i32::from(*c % 8);
    let n = y + 1 + i32::from(*d % 8);
    let json = format!(
        r#"{{"type":"Feature","id":"XY","properties":null,"geometry":{{"type":"Polygon","coordinates":[[[{x},{y}],[{w},{y}],[{w},{n}],[{x},{n}],[{x},{y}]]]}}}}"#
    );
    let bytes = geojson::from_reader(json.as_bytes(), 60, None).unwrap();
    use std::io::Write;
    let mut encoder = lz4_flex::frame::FrameEncoder::new(Vec::new());
    encoder.write_all(json.as_bytes()).unwrap();
    let frame = encoder.finish().unwrap();
    assert_eq!(bytes, geojson::from_reader(&frame[..], 60, None).unwrap());
    let db = Boundaries::from_bytes(&bytes).unwrap();
    let source =
        geojson::SourcePolygons::from_reader(json.as_bytes(), None, Default::default()).unwrap();
    for (lon, lat, inside) in [
        (f64::from(x + w) / 2., f64::from(y + n) / 2., true),
        (f64::from(x) - 0.25, f64::from(y) + 0.25, false),
    ] {
        assert_eq!(db.is_in(lat, lon, "XY").unwrap(), inside);
        assert_eq!(source.ids(lat, lon).unwrap().next().is_some(), inside);
    }
});
