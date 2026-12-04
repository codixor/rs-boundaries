#![cfg(feature = "build")]
#![forbid(unsafe_code)]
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
