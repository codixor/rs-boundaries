#![no_main]
#![forbid(unsafe_code)]
use libfuzzer_sys::fuzz_target;
use rs_boundaries::{Boundaries, builder};
fuzz_target!(|data: &[u8]| {
    if let Ok(pack) = builder::from_bytes(data) {
        let db = Boundaries::from_bytes(&pack).unwrap();
        assert_eq!(builder::from_reader(data).unwrap(), pack);
        for id in db.ids(89., -175.).unwrap() {
            assert!(db.is_in(89., -175., id).unwrap())
        }
    }
});
