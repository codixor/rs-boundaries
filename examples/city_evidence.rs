//! Emit one comparison per city, in pack order. Pipe into rs-geoip's audit.
#![forbid(unsafe_code)]
use rs_boundaries::{Boundaries, Bounds, CountryStatus};
use rs_geoip::ip_city_pack::{PagedPackedIpCityDb, PagedPackedIpCityLookup};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Write},
    net::{IpAddr, Ipv4Addr},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let boundary = fs::read(args.next().ok_or("expected boundary pack")?)?;
    let city = fs::read(args.next().ok_or("expected city pack")?)?;
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    let map = Boundaries::from_bytes(&boundary)?;
    let samples = {
        let (db, _, v6) = PagedPackedIpCityDb::decode_bytes_with_ipv6(&city)?;
        let mut samples = vec![None; db.city_count as usize];
        for r in db.ranges {
            samples[r.city_id as usize].get_or_insert(IpAddr::V4(Ipv4Addr::from(r.ip_range_start)));
        }
        for r in v6 {
            samples[r.city_id() as usize].get_or_insert(IpAddr::V6(r.start()));
        }
        samples
    };
    let lookup = PagedPackedIpCityLookup::from_bytes(&city)?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(
        out,
        "city-evidence-v1\t{}\t{}\t{}",
        hex(&city),
        hex(&boundary),
        samples.len()
    )?;
    // Several records share one point. Cache by provider too, since
    // classifications can differ at identical coordinates.
    let mut seen = std::collections::HashMap::new();
    for (i, ip) in samples.into_iter().enumerate() {
        let hit = lookup
            .find_ip(ip.ok_or("unreferenced city")?)
            .ok_or("missing range")?;
        if hit.city_id as usize != i {
            return Err("city ID mismatch".into());
        }
        let c = hit.city();
        let (lat, lon) = (c.latitude, c.longitude);
        let key = (lat.to_bits(), lon.to_bits(), c.country_code.clone());
        if let Some(row) = seen.get(&key) {
            writeln!(out, "{i}\t{row}")?;
            continue;
        }
        let evidence = map.assess(lat, lon, Some(&c.country_code))?;
        // Absence even among cell candidates is useful evidence. Presence
        // is inconclusive because the box query is deliberately conservative.
        let distant = if matches!(
            evidence.status,
            CountryStatus::Conflict | CountryStatus::NoLandMatch
        ) {
            let dx = (0.091 / (lat.abs() + 0.091).min(90.).to_radians().cos()).min(180.);
            let b = Bounds::new(
                (lat - 0.091).max(-90.),
                lon - dx,
                (lat + 0.091).min(90.),
                lon + dx,
            )?;
            !map.intersecting_ids(b).contains(c.country_code.as_str())
        } else {
            false
        };
        let row = format!(
            "{}\t{}\t{distant}",
            evidence.status.as_str(),
            evidence.ids.join(",")
        );
        writeln!(out, "{i}\t{row}")?;
        seen.insert(key, row);
    }
    out.flush()?;
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut s, b| {
            use std::fmt::Write;
            write!(s, "{b:02x}").unwrap();
            s
        })
}
