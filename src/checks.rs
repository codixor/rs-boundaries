use super::*;
fn valid() -> Vec<u8> {
    // Empty coordinate section, width 60, one ID, one run covering all 1,800 cells.
    vec![0, 60, 1, 2, b'A', b'E', 0x88, 14, 1, 0]
}
#[test]
fn complete_cell_and_coordinates() {
    let m = Boundaries::from_bytes(&pack(&valid()).unwrap()).unwrap();
    for (a, b) in [(0., 0.), (-90., 180.), (90., -180.), (12., 1080.)] {
        assert_eq!(m.ids(a, b).unwrap().collect::<Vec<_>>(), ["AE"])
    }
    assert!(m.ids(0., f64::NAN).is_err());
    assert!(m.ids(91., 0.).is_err());
}
#[test]
fn truncation_and_checksum() {
    let data = pack(&valid()).unwrap();
    for n in 0..data.len() {
        assert!(Boundaries::from_bytes(&data[..n]).is_err())
    }
    let mut bad = data.clone();
    bad[8] ^= 1;
    assert!(Boundaries::from_bytes(&bad).is_err());
    let mut bad = data;
    bad[4..8].fill(255);
    assert!(Boundaries::from_bytes(&bad).is_err());
}
#[test]
fn reject_invalid_structure_even_with_correct_checksum() {
    for (pos, v) in [(0, 100), (1, 61), (2, 0), (4, 255), (6, 0), (7, 15), (9, 2)] {
        let mut bad = valid();
        bad[pos] = v;
        assert!(Boundaries::from_bytes(&pack(&bad).unwrap()).is_err());
    }
    let mut bad = valid();
    bad.push(1);
    assert!(Boundaries::from_bytes(&pack(&bad).unwrap()).is_err());
    let mut bad = valid();
    bad.pop();
    bad.extend([1, 1, 1, 9, 0]);
    assert!(Boundaries::from_bytes(&pack(&bad).unwrap()).is_err());
}
