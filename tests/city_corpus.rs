//! Optional large-data comparison, independent of the network-free CI fixture.
#![cfg(all(feature = "geoip", not(target_arch = "wasm32")))]
#![forbid(unsafe_code)]
use rs_boundaries::Boundaries;
use rs_geoip::{GeoIpResolver, ip_city_pack::PagedPackedIpCityDb};
use std::{
    fs,
    net::{IpAddr, Ipv4Addr},
    path::PathBuf,
};

#[test]
#[ignore = "requires BOUNDARY_PACKS and GEOIP_CITY_PACK"]
fn compare_city_corpus() {
    let dir = PathBuf::from(std::env::var_os("BOUNDARY_PACKS").unwrap());
    let path = PathBuf::from(std::env::var_os("GEOIP_CITY_PACK").unwrap());
    let grids = [
        "boundaries-small.bin",
        "boundaries-medium.bin",
        "boundaries.bin",
    ]
    .map(|file| Boundaries::open(dir.join(file)).unwrap());
    let samples = {
        let (db, _, v6) =
            PagedPackedIpCityDb::decode_bytes_with_ipv6(&fs::read(&path).unwrap()).unwrap();
        let mut samples = vec![None; db.city_count as usize];
        for r in &db.ranges {
            samples[r.city_id as usize].get_or_insert(IpAddr::V4(Ipv4Addr::from(r.ip_range_start)));
        }
        for r in &v6 {
            samples[r.city_id() as usize].get_or_insert(IpAddr::V6(r.start()));
        }
        samples
    };
    let geo = GeoIpResolver::from_paged_packed_file(&path).unwrap();
    let (mut v6, mut different, mut empty, mut conflicts) = (0, 0, 0, 0);
    for ip in &samples {
        let ip = ip.expect("city without a representative IP");
        v6 += usize::from(ip.is_ipv6());
        let record = geo.lookup_ip_with_zone(ip).unwrap().unwrap();
        let ids = grids
            .each_ref()
            .map(|g| g.ids_for_fix(&record.fix).unwrap().collect::<Vec<_>>());
        if ids[0] != ids[2] || ids[1] != ids[2] {
            eprintln!(
                "cross-grid disagreement for city sample {}: {ids:?}",
                different + 1
            );
        }
        different += usize::from(ids[0] != ids[2] || ids[1] != ids[2]);
        empty += usize::from(ids[2].is_empty());
        if let Some(provider) = record.fix.country_code.as_deref() {
            conflicts += usize::from(!ids[2].is_empty() && !ids[2].contains(&provider));
        }
    }
    println!(
        "{} cities, {v6} IPv6, {different} cross-grid differences, {empty} empty, {conflicts} provider disagreements",
        samples.len()
    );
    assert!(v6 > 0 && v6 < samples.len());
    // New GeoIP snapshots may introduce border cases. Inspect before accepting.
    assert_eq!(different, 0);
}
