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

#[test]
fn distinguish_structural_errors_from_capacity() {
    let decode = |raw: &[u8]| Boundaries::from_bytes(&pack(raw).unwrap());
    for raw in [
        vec![0, 60, 129, 32],                             // 4097 IDs
        vec![0, 60, 1, 33],                               // long ID
        vec![0, 60, 1, 1, b'A', 1, 129, 1],               // 129 candidates
        vec![0, 60, 1, 1, b'A', 1, 1, 1, 128, 2],         // 256 rings
        vec![0, 60, 1, 1, b'A', 1, 1, 1, 1, 129, 128, 4], // 65537 points
    ] {
        assert!(matches!(decode(&raw), Err(Error::TooLarge)))
    }
    for raw in [
        vec![128, 0],                              // noncanonical
        vec![0, 60, 1, 1, b'A', 1, 1, 2],          // unknown ID
        vec![0, 60, 1, 1, b'A', 1, 1, 1, 1, 3, 9], // missing vertex
        vec![0, 60, 1, 1, b'A', 137, 14],          // run over grid
    ] {
        assert!(matches!(decode(&raw), Err(Error::InvalidData)))
    }
    for limit in [
        32, 128, 255, 4096, 65536, 100_000, 1_000_000, MAX_RAW, MAX_FILE,
    ] {
        assert_eq!(budget(limit, limit).unwrap(), limit);
        assert!(matches!(budget(limit + 1, limit), Err(Error::TooLarge)));
    }
}

#[test]
fn stored_candidates_at_capacity_and_one_more() {
    // Different runs may legitimately reference the same ID.
    let mut raw = vec![0, 60, 1, 1, b'A'];
    for _ in 0..781 {
        raw.extend([1, 128, 1]);
        raw.extend([0; 128]);
    }
    raw.extend([0xfb, 7, 32]); // remaining 1019 cells, 32 more candidates
    let count = raw.len() - 1;
    raw.extend([0; 32]);
    assert!(Boundaries::from_bytes(&pack(&raw).unwrap()).is_ok());
    raw[count] += 1;
    raw.push(0);
    assert!(matches!(
        Boundaries::from_bytes(&pack(&raw).unwrap()),
        Err(Error::TooLarge)
    ));
}
