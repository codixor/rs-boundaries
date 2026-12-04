#![no_main]
#![forbid(unsafe_code)]
use libfuzzer_sys::fuzz_target;
use rs_boundaries::{Boundaries, Bounds};
fn check(data: &[u8]) {
    if let Ok(db) = Boundaries::from_bytes(data) {
        for (a, b) in [(89., -175.), (85.5, 181.5), (0., 180.), (-90., -180.)] {
            for id in db.ids(a, b).unwrap() {
                assert!(db.is_in(a, b, id).unwrap())
            }
        }
        let b = Bounds::new(84., 175., 90., -170.).unwrap();
        assert!(db.containing_ids(b).is_subset(&db.intersecting_ids(b)));
    }
}
fuzz_target!(|data: &[u8]| {
    check(data);
    // Also explore the entire structural decoder behind the checksum.
    if data.len() <= 65536 {
        let mut wrapped = b"CBX2".to_vec();
        wrapped.extend((data.len() as u32).to_le_bytes());
        wrapped.extend(crc32fast::hash(data).to_le_bytes());
        wrapped.extend(lz4_flex::block::compress(data));
        check(&wrapped);
    }
});
