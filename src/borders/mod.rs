//! Continuous boundary segments for the exact published grids. See DATA-NOTICE.md.
mod data;
pub(crate) use data::WINDOWS;
use sha2::{Digest, Sha256};

pub(crate) fn recognized(bytes: &[u8]) -> bool {
    let digest: [u8; 32] = Sha256::digest(bytes).into();
    if data::PACKS.contains(&digest) {
        return true;
    }
    let hex = digest.iter().fold(String::with_capacity(64), |mut s, b| {
        use std::fmt::Write;
        write!(s, "{b:02x}").unwrap();
        s
    });
    include_str!("../../scripts/packs.sha256")
        .lines()
        .any(|row| row.split_whitespace().next() == Some(hex.as_str()))
}

pub(crate) struct Window {
    pub(crate) bounds: [f64; 4],
    pub(crate) ids: [&'static str; 2],
    east_inside: bool,
    // Longitudes where the original shared edge crosses south and north,
    // for each of the three grids. The generator checks both adjacent areas.
    joins: [[f64; 2]; 3],
    line: &'static [(f64, f64)],
}
#[derive(Clone, Copy)]
pub(crate) struct Side {
    index: u8,
    grid: u8,
    outside: bool,
    duplicate: bool,
}
impl Side {
    pub(crate) fn new(index: usize, side: usize, duplicate: bool, width: usize) -> Self {
        let grid = match width {
            60 => 0,
            180 => 1,
            360 => 2,
            _ => unreachable!("validated grid"),
        };
        Self {
            index: index as u8,
            grid,
            outside: side == 1,
            duplicate,
        }
    }
    pub(crate) fn hit(self, lat: f64, lon: f64) -> Option<bool> {
        let window = &WINDOWS[self.index as usize];
        let [west, south, east, north] = window.bounds;
        if !(west..east).contains(&lon) || !(south..north).contains(&lat) {
            return None;
        }
        if self.duplicate {
            return Some(false);
        }
        let (x, y) = (lon, lat);
        let [start, end] = window.joins[self.grid as usize];
        // Follow a single open line from the original southern crossing,
        // through the government vertices, back to the northern crossing.
        // Both candidates use the same half-open ray and complementary sides.
        let mut inside = window.east_inside;
        let (mut a, mut b) = (start, south);
        for (c, d) in window.line.iter().copied().chain([(end, north)]) {
            if (b > y) != (d > y) {
                let cross = (c - a) * (y - b) - (x - a) * (d - b);
                if (d > b && cross > 0.) || (d < b && cross < 0.) {
                    inside = !inside
                }
            }
            (a, b) = (c, d);
        }
        Some(inside != self.outside)
    }
}

#[test]
#[ignore = "requires the three release packs"]
fn continuous_joins() {
    let root = std::path::PathBuf::from(std::env::var_os("BOUNDARY_PACKS").unwrap());
    for (grid, name) in [
        "boundaries-small.bin",
        "boundaries-medium.bin",
        "boundaries.bin",
    ]
    .into_iter()
    .enumerate()
    {
        let db = crate::Boundaries::open(root.join(name)).unwrap();
        assert!(db.has_border_refinements());
        for w in WINDOWS {
            let [west, south, east, north] = w.bounds;
            let [start, end] = w.joins[grid];
            // Immediately above and below each join, verify BOTH sides of
            // the crossing against the known orientation, including the cut.
            for (x, y) in [(start, south), (end, north)] {
                for lat in [y - 1e-9, y.next_down(), y, y.next_up(), y + 1e-9] {
                    for (lon, inside) in [(x - 1e-7, !w.east_inside), (x + 1e-7, w.east_inside)] {
                        assert_eq!(
                            db.is_in(lat, lon, w.ids[0]).unwrap(),
                            inside,
                            "{name} {lat} {lon}"
                        );
                        assert_eq!(db.is_in(lat, lon, w.ids[1]).unwrap(), !inside);
                    }
                }
            }
            for i in 0..100 {
                let y = south + (north - south) * (f64::from(i) + 0.5) / 100.;
                for x in [west, east] {
                    assert!(
                        db.ids(y, x - 1e-8)
                            .unwrap()
                            .eq(db.ids(y, x + 1e-8).unwrap())
                    );
                }
            }
        }
    }
}
