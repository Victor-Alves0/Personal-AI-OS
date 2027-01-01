const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

const VALUES: [u8; 256] = {
    let mut t = [0xff; 256];
    let mut i = 0;
    while i < 64 {
        t[LETTERS[i] as usize] = i as u8;
        i += 1;
    }
    t
};

/// Standard alphabet, without padding.
pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() {
            out.push(LETTERS[(n >> (18 - 6 * i)) as usize & 63] as char);
        }
    }
    out
}

pub fn decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3 + 2);
    for c in s.as_bytes().chunks(4) {
        let mut n = 0u32;
        let mut bad = 0;
        for b in c {
            let v = VALUES[*b as usize];
            bad |= v;
            n = n << 6 | v as u32;
        }
        if bad > 63 || c.len() == 1 {
            return None;
        }
        n <<= 6 * (4 - c.len());
        // Leftover bits must be zero, so that each content has one spelling.
        if c.len() < 4 && n << (8 * c.len()) != 0 {
            return None;
        }
        out.extend_from_slice(&n.to_be_bytes()[1..c.len()]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        assert_eq!(encode(b"Man is"), "TWFuIGlz");
        for n in 0..70u8 {
            let v: Vec<u8> = (0..n).map(|b| b.wrapping_mul(73).wrapping_add(n)).collect();
            assert_eq!(decode(&encode(&v)).unwrap(), v);
        }
        for bad in ["A", "AB=", "A B", "é", "AB"] {
            assert!(decode(bad).is_none() == (bad != "AA"), "{bad}");
        }
    }
}
