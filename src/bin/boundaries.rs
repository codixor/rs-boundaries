//! Build and query offline boundary packs.
#![forbid(unsafe_code)]
use rs_boundaries::Boundaries;
use std::collections::BTreeSet;

fn coverage(db: &Boundaries) {
    let used: BTreeSet<_> = db.referenced_area_ids().collect();
    let (w, h) = db.dimensions();
    println!(
        "{w}x{h} grid, {} dictionary IDs, {} referenced IDs",
        db.area_ids().len(),
        used.len()
    );
    println!("Local border refinements: {}", db.has_border_refinements());
    for id in db.area_ids().filter(|id| !used.contains(id)) {
        eprintln!("warning: unreferenced dictionary ID {id}");
    }
}

#[cfg(feature = "build")]
fn publish(
    path: &std::path::Path,
    write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
    sync: impl FnOnce(&std::fs::File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."));
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    write(staged.as_file_mut())?;
    sync(staged.as_file())?;
    staged.persist_noclobber(path)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    const USAGE: &str = concat!(
        "usage: boundaries lookup PACK LAT LON | info PACK | build INPUT.ser NEW.bin | build-world PINNED.ser NEW.bin (build feature)",
        " | import-geojson INPUT NEW.bin WIDTH [ID_PROPERTY] [--cartesian] (geojson feature)"
    );
    match args.as_slice() {
        [cmd, path, lat, lon] if cmd == "lookup" => {
            let db = Boundaries::open(path)?;
            let lat = lat.to_str().ok_or("invalid latitude")?.parse()?;
            let lon = lon.to_str().ok_or("invalid longitude")?.parse()?;
            for id in db.ids(lat, lon)? {
                println!("{id}")
            }
        }
        [cmd, path] if cmd == "info" => coverage(&Boundaries::open(path)?),
        #[cfg(feature = "build")]
        [cmd, input, output] if cmd == "build-world" => {
            let pack = rs_boundaries::builder::world_from_reader(std::fs::File::open(input)?)?;
            save(output.as_ref(), &pack)?;
        }
        #[cfg(feature = "build")]
        [cmd, input, output] if cmd == "build" => {
            let pack = rs_boundaries::builder::from_reader(std::fs::File::open(input)?)?;
            save(output.as_ref(), &pack)?;
        }
        #[cfg(feature = "geojson")]
        [cmd, input, output, width, rest @ ..] if cmd == "import-geojson" => {
            use rs_boundaries::geojson::{LongitudePolicy, from_document_with_policy};
            let (rest, policy) = match rest {
                [props @ .., flag] if flag == "--cartesian" => (props, LongitudePolicy::Cartesian),
                _ => (rest, LongitudePolicy::RequireSplit),
            };
            if rest.len() > 1 {
                return Err(USAGE.into());
            }
            let width = width.to_str().ok_or("invalid grid width")?.parse()?;
            let property = rest
                .first()
                .map(|p| p.to_str().ok_or("invalid property name"))
                .transpose()?;
            let pack = from_document_with_policy(
                &rs_geojson::GeoJson::from_reader(std::fs::File::open(input)?)?,
                width,
                property,
                policy,
            )?;
            save(output.as_ref(), &pack)?;
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

#[cfg(feature = "build")]
fn save(path: &std::path::Path, pack: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
    use std::{fs::File, io::Write};
    coverage(&Boundaries::from_bytes(pack)?);
    publish(path, |f| f.write_all(pack), File::sync_all)?;
    println!("Wrote {} bytes", pack.len());
    Ok(())
}

#[cfg(all(test, feature = "build"))]
mod tests {
    use super::*;
    use std::{
        fs,
        io::{self, Write},
    };
    #[test]
    fn publish_only_after_successful_write_and_sync() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pack.bin");
        for fail_write in [true, false] {
            let result = publish(
                &path,
                |f| {
                    f.write_all(b"prefix")?;
                    assert!(!path.exists());
                    if fail_write {
                        Err(io::Error::other("write"))
                    } else {
                        Ok(())
                    }
                },
                |_| {
                    assert!(!path.exists());
                    Err(io::Error::other("sync"))
                },
            );
            assert_eq!(
                result.unwrap_err().to_string(),
                if fail_write { "write" } else { "sync" }
            );
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
        }
        let race = publish(
            &path,
            |f| f.write_all(b"ours"),
            |f| {
                fs::write(&path, b"concurrent")?;
                f.sync_all()
            },
        );
        assert!(race.is_err());
        assert_eq!(fs::read(&path).unwrap(), b"concurrent");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
