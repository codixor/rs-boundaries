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
