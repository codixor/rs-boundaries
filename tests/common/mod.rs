// Synthetic raster with two disconnected fragments of the same ID and a hole.
pub fn fixture() -> Vec<u8> {
    fn rect(v: &mut Vec<u8>, lo: u16, hi: u16) {
        v.extend(4u32.to_be_bytes());
        for (x, y) in [(lo, lo), (lo, hi), (hi, hi), (hi, lo)] {
            v.extend(x.to_be_bytes());
            v.extend(y.to_be_bytes())
        }
    }
    let mut v = vec![0, 2, 0, 0, 0, 1, 0, 2, b'X', b'Y'];
    v.extend(1f64.to_be_bytes());
    v.extend(60u32.to_be_bytes());
    v.extend(1800u32.to_be_bytes());
    v.extend([0, 2, 0, 2, b'X', b'Y', 1]);
    rect(&mut v, 0, 40000);
    v.push(1);
    rect(&mut v, 10000, 20000);
    v.extend([0, 2, b'X', b'Y', 1]);
    rect(&mut v, 45000, 65535);
    v.push(0);
    v.resize(v.len() + 1799 * 2, 0);
    v
}
