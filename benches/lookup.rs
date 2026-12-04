#![forbid(unsafe_code)]
use country_boundaries::*;
use country_boundaries::{CountryBoundaries as Ref, LatLon};
use rs_boundaries::{Boundaries as Map, builder};
use std::{hint::black_box as bb, time::Instant};
type Point = (f64, f64);
fn pos((a, b): Point) -> LatLon {
    LatLon::new(a, b).unwrap()
}
fn rnd(state: &mut u64) -> f64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 11) as f64 / (1u64 << 53) as f64
}
fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}
fn timed<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let t = Instant::now();
    let v = f();
    (v, t.elapsed().as_secs_f64() * 1e9)
}
fn verify(m: &Map, r: &Ref, p: Point) {
    let a = r.ids(pos(p));
    let b = m.ids(p.0, p.1).unwrap().collect::<Vec<_>>();
    assert_eq!(a, b, "{p:?}");
    for id in a.iter().copied().chain(["AE", "US-TX", "ZZ"]) {
        assert_eq!(
            m.is_in(p.0, p.1, id).unwrap(),
            r.is_in(pos(p), id),
            "{p:?} {id}"
        )
    }
}
fn bench(m: &Map, r: &Ref, pts: &[Point], label: &str) {
    let mut samples: [Vec<f64>; 5] = Default::default();
    for round in 0..10 {
        for j in 0..5 {
            let k = (j + round) % 5;
            let (_, t) = timed(|| match k {
                0 => {
                    for &p in pts {
                        bb(r.ids(pos(bb(p))));
                    }
                }
                1 => {
                    for &p in pts {
                        let (a, b) = bb(p);
                        bb(m.ids(a, b).unwrap().collect::<Vec<_>>());
                    }
                }
                2 => {
                    for &p in pts {
                        let (a, b) = bb(p);
                        for id in m.ids(a, b).unwrap() {
                            bb(id);
                        }
                    }
                }
                3 => {
                    for &p in pts {
                        bb(r.is_in(pos(bb(p)), bb("AE")));
                    }
                }
                _ => {
                    for &p in pts {
                        let (a, b) = bb(p);
                        bb(m.is_in(a, b, bb("AE")).unwrap());
                    }
                }
            });
            if round > 0 {
                samples[k].push(t / pts.len() as f64)
            }
        }
    }
    println!(
        "{label} n={} ns/query [upstream_vec,pack_vec,pack_iter,upstream_is_in_AE,pack_is_in_AE] {:.2?}",
        pts.len(),
        samples.map(|mut v| median(&mut v))
    );
}
fn main() {
    let mut grids = Vec::new();
    for (width, src) in [
        (60, BOUNDARIES_ODBL_60X30),
        (180, BOUNDARIES_ODBL_180X90),
        (360, BOUNDARIES_ODBL_360X180),
    ] {
        let grid = format!("{}x{}", width, width / 2);
        let external = std::env::var_os("BOUNDARY_SOURCES").map(|dir| {
            std::fs::read(std::path::Path::new(&dir).join(format!("boundaries{grid}.ser"))).unwrap()
        });
        let src = external.as_deref().unwrap_or(src);
        let legacy = builder::from_bytes(src).unwrap();
        let bytes = if external.is_some() {
            builder::world_from_reader(src).unwrap()
        } else {
            legacy.clone()
        };
        let m = Map::from_bytes(&bytes).unwrap();
        let source = Map::from_bytes(&legacy).unwrap().with_source_semantics();
        let r = Ref::from_reader(src).unwrap();
        println!("{grid} source={} packed={}", src.len(), bytes.len());
        let mut open = [vec![], vec![]];
        for _ in 0..15 {
            let (a, t) = timed(|| Ref::from_reader(bb(src)).unwrap());
            bb(&a);
            open[0].push(t / 1e6);
            let (b, t) = timed(|| Map::from_bytes(bb(&bytes)).unwrap());
            bb(&b);
            open[1].push(t / 1e6);
        }
        println!(
            "open from memory ms [upstream,pack] {:.3?}",
            open.map(|mut v| median(&mut v))
        );
        let mut seed = 0xa44f38e76b04cc91;
        let mut world = Vec::new();
        let mut mixed = Vec::new();
        while world.len() < 100000 || mixed.len() < 100000 {
            let p = (rnd(&mut seed) * 180. - 90., rnd(&mut seed) * 360. - 180.);
            if world.len() < 100000 {
                world.push(p)
            }
            if mixed.len() < 100000 && m.is_mixed_cell(p.0, p.1).unwrap() {
                mixed.push(p)
            }
        }
        let cities = [
            (25.2048, 55.2708),
            (24.7136, 46.6753),
            (30.0444, 31.2357),
            (51.5074, -0.1278),
            (33., -97.),
            (47.6973, 8.691),
            (1.3521, 103.8198),
            (35.6762, 139.6503),
            (-33.8688, 151.2093),
            (40.7128, -74.006),
        ];
        let urban: Vec<_> = (0..100000)
            .map(|i| {
                let (a, b) = cities[i % cities.len()];
                (
                    a + (rnd(&mut seed) - 0.5) * 0.1,
                    b + (rnd(&mut seed) - 0.5) * 0.1,
                )
            })
            .collect();
        let mut extra = 0;
        let probes = vertices(src);
        let mut changed = 0;
        for &(a, b) in &probes {
            let ids = || m.ids(a, b).unwrap();
            for wrapped in [b - 360., b + 360.] {
                assert!(
                    ids().eq(m.ids(a, wrapped).unwrap()),
                    "wrap at {a} {b} -> {wrapped}"
                );
            }
            changed += usize::from(!ids().eq(source.ids(a, b).unwrap()));
            for delta in [-1.1, 0., 1.1] {
                let d = delta * 360. / width as f64 / 65535.;
                verify(&source, &r, ((a + d).clamp(-90., 90.), b + d));
                extra += 1;
            }
        }
        println!(
            "default vertex checks: {} stable across both wraps, {changed} differ from source",
            probes.len()
        );
        for y in 0..=width / 2 {
            for x in 0..=width {
                let d = 360. / width as f64;
                let p = (90. - y as f64 * d, x as f64 * d - 180.);
                verify(&source, &r, p);
                extra += 1;
                if x < width && y < width / 2 {
                    verify(&source, &r, (p.0 - d / 2., p.1 + d / 2.));
                    extra += 1
                }
            }
        }
        for p in [
            (0., 540.),
            (-90., -540.),
            (90., 180.),
            (45.5, 16.),
            (45., 16.),
            (0., -180.),
            (0., 360.),
        ]
        .into_iter()
        .chain(cities)
        {
            verify(&source, &r, p);
            extra += 1
        }
        let mut adjusted = 0;
        for p in world.iter().chain(&mixed).chain(&urban) {
            verify(&source, &r, *p);
            let ids = m.ids(p.0, p.1).unwrap().collect::<Vec<_>>();
            let original = source.ids(p.0, p.1).unwrap().collect::<Vec<_>>();
            adjusted += usize::from(ids != original);
            for &id in original.iter().chain(&ids) {
                assert_eq!(m.is_in(p.0, p.1, id).unwrap(), ids.contains(&id));
            }
        }
        println!("default differs from source on {adjusted}/300000 timed inputs");
        println!(
            "source mode matched {} point queries and membership probes",
            extra + 300000
        );
        bench(&m, &r, &world, "world");
        bench(&m, &r, &mixed, "mixed");
        bench(&m, &r, &urban, "city");
        if width == 360 {
            let mut differences = 0;
            for &(a, b) in &probes {
                if grids
                    .iter()
                    .any(|other: &Map| !other.ids(a, b).unwrap().eq(m.ids(a, b).unwrap()))
                {
                    differences += 1;
                }
            }
            println!(
                "cross-grid differences at default vertices: {differences}/{}",
                probes.len()
            );
        }
        grids.push(m);
    }
}
// Independent traversal of the three trusted, pinned benchmark fixtures only.
// Sampling on and just either side of each vertex catches rounding differences.
fn vertices(mut input: &[u8]) -> Vec<Point> {
    fn take<const N: usize>(s: &mut &[u8]) -> [u8; N] {
        let (a, b) = s.split_at(N);
        *s = b;
        a.try_into().unwrap()
    }
    fn byte(s: &mut &[u8]) -> usize {
        take::<1>(s)[0] as usize
    }
    fn short(s: &mut &[u8]) -> usize {
        u16::from_be_bytes(take(s)) as usize
    }
    fn count(s: &mut &[u8]) -> usize {
        u32::from_be_bytes(take(s)) as usize
    }
    fn id(s: &mut &[u8]) {
        let n = short(s);
        *s = &s[n..]
    }
    let s = &mut input;
    assert_eq!(short(s), 2);
    for _ in 0..count(s) {
        id(s);
        take::<8>(s);
    }
    let width = count(s);
    let step = 360. / width as f64;
    let mut points = Vec::new();
    for i in 0..count(s) {
        for _ in 0..byte(s) {
            id(s)
        }
        for _ in 0..byte(s) {
            id(s);
            for _ in 0..2 {
                for _ in 0..byte(s) {
                    for _ in 0..count(s) {
                        let x = short(s) as f64;
                        let y = short(s) as f64;
                        points.push((
                            90. - step * (1 + i / width) as f64 + step * y / 65535.,
                            -180. + step * (i % width) as f64 + step * x / 65535.,
                        ));
                    }
                }
            }
        }
    }
    assert!(s.is_empty());
    points.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    points.dedup();
    points
}
