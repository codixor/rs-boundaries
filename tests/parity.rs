#![cfg(feature = "build")]
#![forbid(unsafe_code)]
#[path = "support/cases.rs"]
mod cases;
use country_boundaries::{
    BOUNDARIES_ODBL_60X30, BOUNDARIES_ODBL_180X90, BOUNDARIES_ODBL_360X180, BoundingBox,
    CountryBoundaries, LatLon,
};
use rs_boundaries::{Boundaries, Bounds, builder};
use std::collections::BTreeSet;

#[test]
fn all_grids_match_reference() {
    for src in [
        BOUNDARIES_ODBL_60X30,
        BOUNDARIES_ODBL_180X90,
        BOUNDARIES_ODBL_360X180,
    ] {
        let bytes = builder::from_bytes(src).unwrap();
        assert_eq!(bytes, builder::from_reader(src).unwrap());
        let db = Boundaries::from_bytes(&bytes).unwrap();
        assert!(!db.has_border_refinements());
        parity(src, &db.with_source_semantics());
    }
}
fn parity(src: &[u8], db: &Boundaries) {
    let reference = CountryBoundaries::from_reader(src).unwrap();
    assert_eq!(db.area_ids().len(), 516);
    let (w, h) = db.dimensions();
    let step = 360. / w as f64;
    for y in 0..=h {
        for x in 0..=w {
            let a = 90. - y as f64 * step;
            let b = x as f64 * step - 180.;
            let check = |lat, lon| {
                let p = LatLon::new(lat, lon).unwrap();
                assert_eq!(
                    reference.ids(p),
                    db.ids(lat, lon).unwrap().collect::<Vec<_>>(),
                    "{lat} {lon}"
                );
            };
            check(a, b);
            if x < w && y < h {
                check(a - step / 2., b + step / 2.)
            }
        }
    }
    for (s, w, n, e) in [
        (35.001, -80.88, 35.03, -80.82),
        (47.66, 12.17, 47.68, 12.20),
        (50., 163., 67., -150.),
        (66., 178., 68., -178.),
        (50.6, 5.9, 50.8, 6.1),
        (-90., 0., 90., 0.),
        (45., 16., 45., 16.),
    ] {
        let b = Bounds::new(s, w, n, e).unwrap();
        let other = BoundingBox::new(s, w, n, e).unwrap();
        assert_eq!(
            db.intersecting_ids(b),
            reference
                .intersecting_ids(other)
                .into_iter()
                .collect::<BTreeSet<_>>()
        );
        assert_eq!(
            db.containing_ids(b),
            reference
                .containing_ids(other)
                .into_iter()
                .collect::<BTreeSet<_>>()
        );
    }
    let world = Bounds::new(-90., -180., 90., 180.).unwrap();
    let all = db.intersecting_ids(world);
    assert!(all.contains("AE") && all.contains("US-TX") && all.contains("NZ"));
    assert!(db.containing_ids(world).is_empty());
    assert_eq!(
        all,
        db.intersecting_ids(Bounds::new(-90., 0.9, 90., 0.1).unwrap())
    );
    assert!(db.is_in_any(33., -97., &["US", "CA"]).unwrap());
    assert!(!db.is_in_any(33., -97., &[]).unwrap());
    assert!(db.is_in(47.6973, 8.691, "DE").unwrap());
    assert_eq!(
        db.ids(33., -97.).unwrap().collect::<Vec<_>>(),
        ["US-TX", "US"]
    );
    assert!(db.ids(0., 0.).unwrap().next().is_none());
}
#[test]
fn reader_is_shareable_and_rejects_bad_inputs() {
    fn share<T: Send + Sync>() {}
    share::<Boundaries>();
    assert!(Bounds::new(20., 0., 10., 0.).is_err());
    assert!(Bounds::new(0., f64::NAN, 0., 0.).is_err());
    for n in [0, 1, 2, 5, 9, 50, 100, BOUNDARIES_ODBL_60X30.len() - 1] {
        assert!(builder::from_bytes(&BOUNDARIES_ODBL_60X30[..n]).is_err())
    }
    let mut bytes = BOUNDARIES_ODBL_60X30.to_vec();
    bytes.push(0);
    assert!(builder::from_bytes(&bytes).is_err());
    let mut bytes = builder::from_bytes(BOUNDARIES_ODBL_60X30).unwrap();
    bytes[8] ^= 1;
    assert!(matches!(
        Boundaries::from_bytes(&bytes),
        Err(rs_boundaries::Error::Checksum)
    ));
}
#[cfg(feature = "geoip")]
#[test]
fn centroid_preserves_provider_evidence() {
    use rs_geoip::{AccuracyKind, GeoFix, GeoPoint, GeoSource};
    let fix = GeoFix {
        point: GeoPoint {
            latitude: 25.2048,
            longitude: 55.2708,
        },
        source: GeoSource::PackedPaged,
        accuracy_kind: AccuracyKind::ApproximateIp,
        city_name: None,
        country_code: Some("ZZ".into()),
    };
    let db =
        Boundaries::from_bytes(&builder::from_bytes(BOUNDARIES_ODBL_360X180).unwrap()).unwrap();
    let matches = db.ids_for_fix(&fix).unwrap();
    assert_eq!(fix.country_code.as_deref(), Some("ZZ"));
    drop(fix);
    assert_eq!(matches.collect::<Vec<_>>(), ["AE"]);
}

// Run explicitly against scripts/packs.sh artifacts. Missing inputs must fail CI.
#[test]
#[ignore = "requires BOUNDARY_SOURCES and BOUNDARY_PACKS"]
fn release_rasters() {
    use std::{fs, path::PathBuf};
    let sources = PathBuf::from(std::env::var_os("BOUNDARY_SOURCES").unwrap());
    let packs = PathBuf::from(std::env::var_os("BOUNDARY_PACKS").unwrap());
    for (grid, name) in [
        ("60x30", "boundaries-small"),
        ("180x90", "boundaries-medium"),
        ("360x180", "boundaries"),
    ] {
        let src = fs::read(sources.join(format!("boundaries{grid}.ser"))).unwrap();
        let bytes = fs::read(packs.join(format!("{name}.bin"))).unwrap();
        let legacy = builder::from_bytes(&src).unwrap();
        assert_eq!(builder::world_from_reader(&src[..]).unwrap(), bytes);
        assert!(builder::world_from_reader(&src[..src.len() - 1]).is_err());
        let db = Boundaries::from_bytes(&bytes).unwrap();
        assert!(db.has_border_refinements());
        for lat in [41.679999, 41.680001] {
            assert!(db.is_in(lat, -87.52035, "US-IN").unwrap());
            assert!(!db.is_in(lat, -87.52035, "US-IL").unwrap());
        }
        // Census agrees across all 4,800 pairs straddling the former US cuts.
        for [w, s, e, n] in [
            [-87.54, 41.68, -87.5, 41.72],
            [-94.06, 33.4, -94.02, 33.44],
            [-80.88, 35.001, -80.82, 35.03],
        ] {
            for i in 0..400 {
                let t = (f64::from(i) + 0.5) / 400.;
                let (x, y) = (w + t * (e - w), s + t * (n - s));
                for (x, y, dx, dy) in [
                    (w, y, 1e-6, 0.),
                    (e, y, 1e-6, 0.),
                    (x, s, 0., 1e-6),
                    (x, n, 0., 1e-6),
                ] {
                    assert!(
                        db.ids(y - dy, x - dx)
                            .unwrap()
                            .eq(db.ids(y + dy, x + dx).unwrap()),
                        "{grid} {x} {y}"
                    );
                }
            }
        }
        let world = db.intersecting_ids(Bounds::new(-90., -180., 90., 180.).unwrap());
        for (west, east) in [
            (0., 360f64.next_down()),
            (1e-14, 0.),
            (180., 180f64.next_down()),
            (720., 1080.),
        ] {
            let b = Bounds::new(-90., west, 90., east).unwrap();
            assert_eq!(db.intersecting_ids(b), world);
            assert!(db.containing_ids(b).is_empty());
        }
        for east in [0., 1e-14] {
            assert_ne!(
                db.intersecting_ids(Bounds::new(-90., 0., 90., east).unwrap()),
                world
            );
        }
        let used: BTreeSet<_> = db.referenced_area_ids().collect();
        assert_eq!(used.len(), 516);
        assert_eq!(
            db.area_ids()
                .filter(|id| !used.contains(id))
                .collect::<Vec<_>>(),
            ["RU-CHU"]
        );
        // The first point in each pair comes from the independent review.
        // The second exercises the opposite side of the same official border.
        for (lat, lon, expected) in [
            (38.9567, -119.944, &["US-CA", "US"][..]),
            (38.9567, -119.93, &["US-NV", "US"]),
            (41.7071, -87.5202, &["US-IN", "US"][..]),
            (41.7071, -87.53, &["US-IL", "US"]),
            (33.4216, -94.0433, &["US-TX", "US"]),
            (33.4216, -94.04, &["US-AR", "US"]),
            (35.0076, -80.8502, &["US-SC", "US"]),
            (35.0076, -80.83, &["US-NC", "US"]),
            (47.6667, 12.1833, &["AT"]),
            (47.6667, 12.17, &["DE"]),
        ] {
            for x in [lon, lon + 360., lon - 360.] {
                assert_eq!(
                    db.ids(lat, x).unwrap().collect::<Vec<_>>(),
                    expected,
                    "{grid} {lat} {x}"
                );
                let bounds = Bounds::new(lat, x, lat, x).unwrap();
                let possible = db.intersecting_ids(bounds);
                assert!(
                    db.containing_ids(bounds)
                        .iter()
                        .all(|id| expected.contains(id))
                );
                assert!(db.is_mixed_cell(lat, x).unwrap());
                for id in possible {
                    assert_eq!(db.is_in(lat, x, id).unwrap(), expected.contains(&id));
                    assert_eq!(db.is_in_any(lat, x, &[id]).unwrap(), expected.contains(&id));
                }
                for id in expected {
                    assert!(db.intersecting_ids(bounds).contains(id));
                }
            }
        }
        for (a, b) in [(19.6922, 104.2_f64), (48.84, 39.8)] {
            for x in [b.next_up(), b.next_down(), b - 360., b + 360., b + 720.] {
                assert!(db.ids(a, b).unwrap().eq(db.ids(a, x).unwrap()));
            }
        }
        #[cfg(feature = "geoip")]
        release_geoip(&db);
        let old = Boundaries::from_bytes(&legacy).unwrap();
        assert!(old.has_border_refinements());
        review_snapshot(&old, &db);
        let original = Boundaries::from_bytes(&legacy)
            .unwrap()
            .with_source_semantics();
        assert!(!original.has_border_refinements());
        if grid == "360x180" {
            // Independent planar containment on the untruncated raster puts both wraps in Laos.
            assert!(db.is_in(19.6922, 464.2, "LA").unwrap());
            assert!(original.is_in(19.6922, 464.2, "LA").unwrap());
            assert!(original.is_in(35.0076, -80.8502, "US-NC").unwrap());
        }
        parity(&src, &original);
        for (west, east) in [(178., -178.), (-80.88, -80.82), (12.17, 12.20)] {
            let b = Bounds::new(35., west, 68., east).unwrap();
            assert_eq!(db.intersecting_ids(b), original.intersecting_ids(b));
            assert_eq!(db.containing_ids(b), original.containing_ids(b));
        }
    }
}

#[cfg(feature = "geoip")]
fn release_geoip(db: &Boundaries) {
    use rs_geoip::{GeoIpResolver, ip_city_pack::*};
    use std::net::{Ipv4Addr, Ipv6Addr};
    // A tiny dual-stack fixture. Keep the provider evidence separate even
    // when a coordinate has no match or disagrees with the provider.
    let rows = [
        (
            "Hammond",
            "US",
            41.7071,
            -87.5202,
            "America/Chicago",
            &["US-IN", "US"][..],
        ),
        (
            "McMurdo",
            "AQ",
            -82.8628,
            135.,
            "Antarctica/McMurdo",
            &["AQ"],
        ),
        (
            "Hong Kong",
            "HK",
            22.3193,
            114.169,
            "Asia/Hong_Kong",
            &["HK", "CN"],
        ),
        ("Conflict", "ZZ", 25.2048, 55.2708, "Asia/Dubai", &["AE"]),
        (
            "Muhlgraben",
            "AT",
            47.6667,
            12.1833,
            "Europe/Vienna",
            &["AT"],
        ),
    ];
    let cities = rows
        .iter()
        .map(
            |&(name, code, latitude, longitude, _, _)| PackedCityRecord {
                city_name: name.into(),
                country_code: code.into(),
                latitude,
                longitude,
            },
        )
        .collect();
    let ranges = (0..4u32)
        .map(|i| PackedRangeRecord {
            ip_range_start: i + 1,
            ip_range_end: i + 1,
            city_id: i,
        })
        .collect();
    let packed = PackedIpCityDb {
        version: PACKED_IP_CITY_DB_VERSION,
        city_count: 5,
        range_count: 4,
        cities,
        ranges,
    };
    let zones = CityTimeZones::from_city_names(rows.iter().map(|r| Some(r.4))).unwrap();
    let v6: Ipv6Addr = "2001:4bc9:d02d::".parse().unwrap();
    let bytes = packed
        .encode_lz4_with_ipv6(&zones, &[Ipv6CityRange::new(v6, v6, 4)])
        .unwrap();
    let geo = GeoIpResolver::from_flat_packed_bytes(&bytes).unwrap();
    for (i, (_, country, _, _, zone, expected)) in rows.into_iter().enumerate() {
        let ip = if i == 4 {
            v6.into()
        } else {
            Ipv4Addr::from(i as u32 + 1).into()
        };
        let record = geo.lookup_ip_with_zone(ip).unwrap().unwrap();
        assert_eq!(
            db.ids_for_fix(&record.fix).unwrap().collect::<Vec<_>>(),
            expected
        );
        let compared = db.assess_record(&record).unwrap();
        assert_eq!(compared.record, &record);
        assert_eq!(compared.country.provider, Some(country));
        assert_eq!(record.fix.country_code.as_deref(), Some(country));
        assert_eq!(record.time_zone.as_deref(), Some(zone));
    }
}

fn review_snapshot(old: &Boundaries, db: &Boundaries) {
    use rs_boundaries::{CountryPolicy as P, CountryStatus as S};
    let mut counts = [0; 4];
    for line in cases::CASES.lines() {
        let fields: Vec<_> = line.split('|').collect();
        let [id, y, x, cc, before, after, status, _, _, _] = fields[..] else {
            panic!("bad fixture")
        };
        let (y, x) = (y.parse().unwrap(), x.parse().unwrap());
        let a = old.assess(y, x, Some(cc)).unwrap();
        assert_eq!(a.ids.join(","), before, "old city {id}");
        let b = db.assess(y, x, Some(cc)).unwrap();
        assert_eq!(b.ids.join(","), after, "new city {id}");
        assert_eq!(b.status.as_str(), status, "city {id}");
        assert_eq!(b.select(P::Provider), Some(cc));
        assert_eq!(
            b.select(P::RequireAgreement),
            (status == "agreement").then_some(cc)
        );
        counts[match b.status {
            S::Agreement => 0,
            S::PolicyReview => 1,
            S::Conflict => 2,
            S::NoLandMatch => 3,
            _ => panic!("{id}"),
        }] += 1;
    }
    assert_eq!(counts, [11, 46, 38, 4]);
    assert_eq!(
        old.assess(-80.4174, 77.1166, Some("AQ")).unwrap().status,
        S::OutsideCoverage
    );
    assert_eq!(
        db.assess(-65., -120., Some("AQ")).unwrap().status,
        S::NoLandMatch
    );
    assert_eq!(db.assess(0., 0., None).unwrap().status, S::NoProvider);
    for (y, x, expected) in [
        (43.0902, -79.075, "CA"),
        (43.0902, -79.060, "US"),
        (45.0029, -74.66, "CA"),
        (44.99, -74.648, "US"),
        (26.16, 119.95, "TW"),
    ] {
        assert!(db.is_in(y, x, expected).unwrap(), "{y} {x} {expected}");
    }
    assert!(!db.is_in(26.16, 120.04, "TW").unwrap());
}
