#![forbid(unsafe_code)]
#[path = "../../tests/common/mod.rs"]
mod common;
fn main() -> std::io::Result<()> {
    use std::fs;
    fs::create_dir_all("corpus/builder")?;
    fs::create_dir_all("corpus/reader")?;
    fs::create_dir_all("corpus/importer")?;
    fs::write("corpus/importer/square", [0, 0, 1, 2])?;
    let source = common::fixture();
    let pack = rs_boundaries::builder::from_bytes(&source).unwrap();
    let n = u32::from_le_bytes(pack[4..8].try_into().unwrap()) as usize;
    let raw = lz4_flex::block::decompress(&pack[12..], n).unwrap();
    fs::write("corpus/builder/islands", source)?;
    fs::write("corpus/reader/pack", pack)?;
    fs::write("corpus/reader/payload", raw)
}
