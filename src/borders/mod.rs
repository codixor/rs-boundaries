//! Local refinements for the exact published grids. See DATA-NOTICE.md.
mod data;
pub(crate) use data::WINDOWS;
use sha2::{Digest, Sha256};

pub(crate) fn recognized(bytes: &[u8]) -> bool {
    let digest: [u8; 32] = Sha256::digest(bytes).into();
    data::PACKS.contains(&digest)
}

pub(crate) struct Window {
    pub(crate) bounds: [f64; 4],
    pub(crate) ids: [&'static str; 2],
    // Closed exterior in millionths of a degree. The second area is the
    // complement inside this two-jurisdiction window.
    ring: &'static [(i32, i32)],
}
#[derive(Clone, Copy)]
pub(crate) struct Side {
    index: u8,
    outside: bool,
    duplicate: bool,
}
impl Side {
    pub(crate) fn new(index: usize, side: usize, duplicate: bool) -> Self {
        Self {
            index: index as u8,
            outside: side == 1,
            duplicate,
        }
    }
    pub(crate) fn hit(self, lat: f64, lon: f64) -> Option<bool> {
        let window = &WINDOWS[self.index as usize];
        let [west, south, east, north] = window.bounds;
        // Compare window edges and polygon edges at the same precision.
        let nano = |value: f64| (value * 1e9).round() as i64;
        let (x, y) = (nano(lon), nano(lat));
        if !(nano(west)..nano(east)).contains(&x) || !(nano(south)..nano(north)).contains(&y) {
            return None;
        }
        // Multiple source fragments can represent the same jurisdiction.
        // Only its first candidate owns the replacement inside the window.
        if self.duplicate {
            return Some(false);
        }
        let mut inside = false;
        for edge in window.ring.windows(2) {
            let [(a, b), (c, d)] =
                [edge[0], edge[1]].map(|(u, v)| (i64::from(u) * 1000, i64::from(v) * 1000));
            if (b > y) != (d > y) {
                // Differences within these windows are below 0.1 degrees.
                let cross = (c - a) * (y - b) - (x - a) * (d - b);
                if (d > b && cross > 0) || (d < b && cross < 0) {
                    inside = !inside
                }
            }
        }
        Some(inside != self.outside)
    }
}
