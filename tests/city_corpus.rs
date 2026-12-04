//! Large-data comparison. Release CI pins the December snapshot and checks every changed ID.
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
    #[cfg(feature = "build")]
    let legacy = std::env::var_os("PIN_DECEMBER_CORPUS").map(|_| {
        let dir = PathBuf::from(std::env::var_os("BOUNDARY_SOURCES").unwrap());
        let bytes = rs_boundaries::builder::from_bytes(
            &fs::read(dir.join("boundaries360x180.ser")).unwrap(),
        )
        .unwrap();
        Boundaries::from_bytes(&bytes).unwrap()
    });
    #[cfg(feature = "build")]
    let mut changed = Vec::new();
    for (id, ip) in samples.iter().enumerate() {
        let ip = ip.unwrap_or_else(|| panic!("city {id} without a representative IP"));
        v6 += usize::from(ip.is_ipv6());
        let record = geo.lookup_ip_with_zone(ip).unwrap().unwrap();
        let ids = grids
            .each_ref()
            .map(|g| g.ids_for_fix(&record.fix).unwrap().collect::<Vec<_>>());

        #[cfg(feature = "build")]
        if let Some(old) = &legacy {
            let before = old.ids_for_fix(&record.fix).unwrap().collect::<Vec<_>>();
            if before != ids[2] {
                let provider = record.fix.country_code.as_deref().unwrap();
                assert!(
                    !before.contains(&provider) && ids[2].contains(&provider),
                    "unexpected changed city {id}"
                );
                changed.push(id);
            }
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
    #[cfg(feature = "build")]
    if legacy.is_some() {
        assert_eq!(
            changed,
            [
                53035, 60629, 103820, 129227, 156451, 276317, 411170, 420058, 500601, 500833,
                557380
            ]
        );
    }
    if std::env::var_os("PIN_DECEMBER_CORPUS").is_some() {
        assert_eq!(
            (samples.len(), v6, empty, conflicts),
            (562_567, 142_719, 4, 84)
        );
    }
}
