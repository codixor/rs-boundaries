#![cfg(feature = "build")]
#![forbid(unsafe_code)]
mod common;
use rs_boundaries::{Boundaries, builder};
#[test]
fn holes_and_disconnected_fragments_survive() {
    let source = common::fixture();
    let pack = builder::from_bytes(&source).unwrap();
    let db = Boundaries::from_bytes(&pack).unwrap();
    for (offset, hit) in [
        (0.5, true),
        (1.5, false),
        (3., true),
        (3.9, false),
        (5., true),
    ] {
        assert_eq!(db.is_in(84. + offset, -180. + offset, "XY").unwrap(), hit);
        assert_eq!(db.is_in(84. + offset, 180. + offset, "XY").unwrap(), hit);
    }
    for i in 0..source.len() {
        assert!(builder::from_bytes(&source[..i]).is_err())
    }
}
#[test]
fn cli_build_never_overwrites_input_or_existing_output() {
    use std::{fs, process::Command};
    let dir = std::env::temp_dir().join(format!(
        "rs-boundaries-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&dir).unwrap();
    let src = dir.join("input.ser");
    let out = dir.join("result.bin");
    fs::write(&src, common::fixture()).unwrap();
    let build = || {
        Command::new(env!("CARGO_BIN_EXE_boundaries"))
            .arg("build")
            .arg(&src)
            .arg(&out)
            .output()
            .unwrap()
    };
    assert!(build().status.success());
    let before = fs::read(&out).unwrap();
    assert!(!build().status.success());
    assert_eq!(before, fs::read(&out).unwrap());
    assert_eq!(common::fixture(), fs::read(&src).unwrap());
    assert!(
        Boundaries::open(&out)
            .unwrap()
            .is_in(89., -175., "XY")
            .unwrap()
    );
    fs::remove_file(out).unwrap();
    fs::remove_file(src).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn orphan_dictionary_entries_are_reported_by_build_and_info() {
    use std::{fs, process::Command};
    let mut source = common::fixture();
    source[5] = 2;
    source.splice(18..18, [0, 2, b'Z', b'Z', 0, 0, 0, 0, 0, 0, 0, 0]);
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in.ser");
    let output = dir.path().join("out.bin");
    fs::write(&input, source).unwrap();
    let cli = || Command::new(env!("CARGO_BIN_EXE_boundaries"));
    let build = cli()
        .arg("build")
        .arg(&input)
        .arg(&output)
        .output()
        .unwrap();
    let info = cli().arg("info").arg(&output).output().unwrap();
    for result in [build, info] {
        assert!(result.status.success());
        assert!(String::from_utf8_lossy(&result.stdout).contains("2 dictionary IDs, 1 referenced"));
        assert!(String::from_utf8_lossy(&result.stderr).contains("unreferenced dictionary ID ZZ"));
    }
    let db = Boundaries::open(output).unwrap();
    assert_eq!(db.area_ids().collect::<Vec<_>>(), ["XY", "ZZ"]);
    assert_eq!(db.referenced_area_ids().collect::<Vec<_>>(), ["XY"]);
}

#[test]
fn builder_limits_and_invalid_geometry_have_distinct_errors() {
    use rs_boundaries::Error;
    let mut src = common::fixture();
    src[26] = 129;
    assert!(matches!(builder::from_bytes(&src), Err(Error::TooLarge)));
    let mut src = common::fixture();
    src[33..37].copy_from_slice(&65537u32.to_be_bytes());
    assert!(matches!(builder::from_bytes(&src), Err(Error::TooLarge)));
    src[33..37].copy_from_slice(&2u32.to_be_bytes());
    assert!(matches!(builder::from_bytes(&src), Err(Error::InvalidData)));
}

#[test]
fn longitude_ties_do_not_swallow_distinct_points() {
    let db = Boundaries::from_bytes(&builder::from_bytes(&common::fixture()).unwrap()).unwrap();
    let edge: f64 = -180. + 40000. * 6. / 65535.;
    for lon in [edge, edge - 360., edge + 360.] {
        for x in [lon.next_down(), lon, lon.next_up()] {
            assert!(!db.is_in(84.5, x, "XY").unwrap());
        }
        assert!(db.is_in(84.5, lon - 1e-10, "XY").unwrap());
        assert!(!db.is_in(84.5, lon + 1e-10, "XY").unwrap());
    }
    for x in [-540., -180., 180., 540.] {
        assert!(db.is_in(84.5, x, "XY").unwrap());
        assert!(!db.is_in(84.5, x - 1e-10, "XY").unwrap());
    }
}
