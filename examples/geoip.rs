//! Keep the IP provider's estimate alongside the coordinate matches.
#![forbid(unsafe_code)]
#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [pack, city, ip] = args.as_slice() else {
        return Err("usage: geoip BOUNDARIES.bin CITY.bin IP".into());
    };
    let map = rs_boundaries::Boundaries::open(pack)?;
    let resolver = rs_geoip::GeoIpResolver::from_paged_packed_file(city)?;
    if let Some(record) = resolver.lookup_ip_with_zone(ip.parse()?)? {
        let ids: Vec<_> = map.ids_for_fix(&record.fix)?.collect();
        println!(
            "Approximate IP country {:?}, time zone {:?}, centroid matches {:?}",
            record.fix.country_code, record.time_zone, ids
        );
    } else {
        println!("No IP match")
    }
    Ok(())
}
#[cfg(target_arch = "wasm32")]
fn main() {}
