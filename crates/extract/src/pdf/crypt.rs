//! Opens files that anybody may read, but that are encrypted to forbid copying
//! or printing: their password is empty. With any other, the file is protected.
//!
//! It only undoes what others did, as the PDF specification says. Nothing of
//! the vault goes through here: for that there is `paios-crypto`.

use super::object::Dict;
use crate::input::{Res, Stop, bad, fill};
use std::io::{self, Read};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Method {
    None,
    Rc4,
    Aes,
    Aes256,
}

pub struct Crypt {
    key: Vec<u8>,
    streams: Method,
    strings: Method,
}

const PAD: [u8; 32] = [
    0x28, 0xbf, 0x4e, 0x5e, 0x4e, 0x75, 0x8a, 0x41, 0x64, 0x00, 0x4e, 0x56, 0xff, 0xfa, 0x01, 0x08, 0x2e, 0x2e, 0x00,
    0xb6, 0xd0, 0x68, 0x3e, 0x80, 0x2f, 0x0c, 0xa9, 0xfe, 0x64, 0x53, 0x69, 0x7a,
];

impl Crypt {
    /// `dict` has no references inside.
    pub fn open(dict: &Dict, id: &[u8]) -> Res<Crypt> {
        let int = |k: &str| dict.get(k).int().unwrap_or(0);
        let text = |k: &str| dict.get(k).text().unwrap_or(b"").to_vec();
        if dict.get("Filter").name() != "Standard" {
            return Err(Stop::Protected);
        }
        let (version, revision) = (int("V"), int("R"));
        let mut size = if version == 1 { 5 } else { (int("Length").clamp(0, 256) / 8) as usize };
        let method = |which: &str| {
            let filter = dict.get(which).name();
            if filter.is_empty() || filter == "Identity" {
                return (Method::None, 0);
            }
            let found = dict.get("CF").dict().and_then(|c| c.get(filter).dict().cloned());
            let Some(found) = found else { return (Method::None, 0) };
            let length = found.get("Length").int().unwrap_or(0);
            let kind = match found.get("CFM").name() {
                "V2" => Method::Rc4,
                "AESV2" => Method::Aes,
                "AESV3" => Method::Aes256,
                _ => Method::None,
            };
            // Some write it in bits.
            (kind, if length > 32 { length / 8 } else { length } as usize)
        };
        let (streams, strings) = if version < 4 {
            (Method::Rc4, Method::Rc4)
        } else {
            let (streams, strings) = (method("StmF"), method("StrF"));
            if size == 0 || (version == 4 && size < 16) {
                size = if streams.0 == Method::Aes { 16 } else { streams.1.max(strings.1).max(5) };
            }
            if version == 4 && (streams.0 == Method::Aes || strings.0 == Method::Aes) {
                size = 16;
            }
            (streams.0, strings.0)
        };
        let size = if size == 0 { 5 } else { size.clamp(5, 16) };
        let (owner, user) = (text("O"), text("U"));
        let key = if revision >= 5 {
            let part = |from: usize, to: usize| user.get(from..to).ok_or(Stop::Protected);
            let hash = |salt: &[u8]| if revision == 5 { sha256(salt).to_vec() } else { slow_hash(salt) };
            if hash(part(32, 40)?) != part(0, 32)? {
                return Err(Stop::Protected);
            }
            let mut key = text("UE");
            key.truncate(32);
            if key.len() < 32 {
                return Err(Stop::Protected);
            }
            Aes::new(&hash(part(40, 48)?)).cbc_decrypt([0; 16], &mut key);
            key
        } else {
            let mut data = PAD.to_vec();
            data.extend_from_slice(&owner[..owner.len().min(32)]);
            data.extend_from_slice(&(int("P") as i32).to_le_bytes());
            data.extend_from_slice(id);
            if revision >= 4 && matches!(dict.get("EncryptMetadata"), super::object::Value::Bool(false)) {
                data.extend_from_slice(&[0xff; 4]);
            }
            let mut key = md5(&data);
            if revision >= 3 {
                for _ in 0..50 {
                    key = md5(&key[..size]);
                }
            }
            let key = key[..size].to_vec();
            let (check, n) = if revision == 2 {
                (rc4(&key, &PAD), 32)
            } else {
                let mut check = rc4(&key, &md5(&[&PAD[..], id].concat()));
                for i in 1..20u8 {
                    let other: Vec<u8> = key.iter().map(|b| b ^ i).collect();
                    check = rc4(&other, &check);
                }
                (check, 16)
            };
            if user.get(..n) != Some(&check[..n]) {
                return Err(Stop::Protected);
            }
            key
        };
        Ok(Crypt { key, streams, strings })
    }

    fn key_of(&self, (number, generation): (u32, u32), method: Method) -> Vec<u8> {
        if method == Method::Aes256 {
            return self.key.clone();
        }
        let mut data = self.key.clone();
        data.extend_from_slice(&number.to_le_bytes()[..3]);
        data.extend_from_slice(&generation.to_le_bytes()[..2]);
        if method == Method::Aes {
            data.extend_from_slice(b"sAlT");
        }
        let size = (self.key.len() + 5).min(16);
        md5(&data)[..size].to_vec()
    }

    pub fn string(&self, id: (u32, u32), text: &[u8]) -> Vec<u8> {
        let key = self.key_of(id, self.strings);
        match self.strings {
            Method::None => text.to_vec(),
            Method::Rc4 => rc4(&key, text),
            Method::Aes | Method::Aes256 => {
                let mut out = Vec::new();
                let _ = AesReader::new(&key, Box::new(text)).read_to_end(&mut out);
                out
            }
        }
    }

    pub fn stream<'r>(&self, id: (u32, u32), from: Box<dyn Read + 'r>) -> Box<dyn Read + 'r> {
        let key = self.key_of(id, self.streams);
        match self.streams {
            Method::None => from,
            Method::Rc4 => Box::new(Rc4Reader { state: Rc4::new(&key), from }),
            Method::Aes | Method::Aes256 => Box::new(AesReader::new(&key, from)),
        }
    }
}

struct Rc4 {
    s: [u8; 256],
    i: u8,
    j: u8,
}

impl Rc4 {
    fn new(key: &[u8]) -> Rc4 {
        let mut s = [0; 256];
        s.iter_mut().enumerate().for_each(|(i, s)| *s = i as u8);
        let mut j = 0u8;
        for i in 0..256 {
            j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
            s.swap(i, j as usize);
        }
        Rc4 { s, i: 0, j: 0 }
    }

    fn apply(&mut self, data: &mut [u8]) {
        for b in data {
            self.i = self.i.wrapping_add(1);
            self.j = self.j.wrapping_add(self.s[self.i as usize]);
            self.s.swap(self.i as usize, self.j as usize);
            *b ^= self.s[self.s[self.i as usize].wrapping_add(self.s[self.j as usize]) as usize];
        }
    }
}

fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = data.to_vec();
    Rc4::new(key).apply(&mut out);
    out
}

struct Rc4Reader<'r> {
    state: Rc4,
    from: Box<dyn Read + 'r>,
}

impl Read for Rc4Reader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.from.read(buf)?;
        self.state.apply(&mut buf[..n]);
        Ok(n)
    }
}

const AES_PIECE: usize = 4096;

/// The first block is where the chain starts, and the last says how much of it is fill.
struct AesReader<'r> {
    aes: Aes,
    from: Box<dyn Read + 'r>,
    chain: Option<[u8; 16]>,
    next: Vec<u8>,
    out: Vec<u8>,
    at: usize,
    over: bool,
}

impl<'r> AesReader<'r> {
    fn new(key: &[u8], from: Box<dyn Read + 'r>) -> AesReader<'r> {
        AesReader { aes: Aes::new(key), from, chain: None, next: Vec::new(), out: Vec::new(), at: 0, over: false }
    }

    fn piece(&mut self) -> io::Result<Vec<u8>> {
        let mut b = vec![0; AES_PIECE];
        let n = fill(&mut *self.from, &mut b)?;
        b.truncate(n / 16 * 16);
        Ok(b)
    }
}

impl Read for AesReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.at == self.out.len() {
            if self.over {
                return Ok(0);
            }
            let chain = match self.chain {
                Some(c) => c,
                None => {
                    let mut c = [0; 16];
                    if fill(&mut *self.from, &mut c)? < 16 {
                        return Err(bad());
                    }
                    self.next = self.piece()?;
                    c
                }
            };
            let after = if self.next.len() == AES_PIECE { self.piece()? } else { Vec::new() };
            self.out = std::mem::replace(&mut self.next, after);
            self.over = self.next.is_empty();
            self.chain = Some(self.aes.cbc_decrypt(chain, &mut self.out));
            if self.over {
                let fill = self.out.last().map_or(0, |n| *n as usize);
                if (1..=16).contains(&fill) {
                    self.out.truncate(self.out.len() - fill);
                }
            }
            self.at = 0;
        }
        let n = buf.len().min(self.out.len() - self.at);
        buf[..n].copy_from_slice(&self.out[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

fn double(b: u8) -> u8 {
    b << 1 ^ if b & 0x80 != 0 { 0x1b } else { 0 }
}

fn times(mut a: u8, mut b: u8) -> u8 {
    let mut out = 0;
    while b != 0 {
        if b & 1 != 0 {
            out ^= a;
        }
        a = double(a);
        b >>= 1;
    }
    out
}

struct Aes {
    keys: Vec<[u8; 16]>,
    table: [u8; 256],
    back: [u8; 256],
    /// Each byte times 14, 9, 13 and 11.
    mixed: Vec<[u8; 4]>,
}

impl Aes {
    /// The key has 16 or 32 bytes.
    fn new(key: &[u8]) -> Aes {
        let (mut table, mut back) = ([0u8; 256], [0u8; 256]);
        let (mut p, mut q) = (1u8, 1u8);
        loop {
            // `q` is always the inverse of `p`.
            p ^= double(p);
            q ^= q << 1;
            q ^= q << 2;
            q ^= q << 4;
            q ^= if q & 0x80 != 0 { 9 } else { 0 };
            let s = q ^ q.rotate_left(1) ^ q.rotate_left(2) ^ q.rotate_left(3) ^ q.rotate_left(4) ^ 0x63;
            table[p as usize] = s;
            if p == 1 {
                break;
            }
        }
        table[0] = 0x63;
        table.iter().enumerate().for_each(|(i, s)| back[*s as usize] = i as u8);
        let words = key.len() / 4;
        let mut w: Vec<[u8; 4]> = key.as_chunks::<4>().0.to_vec();
        let mut round = 1;
        for i in words..(words + 7) * 4 {
            let mut t = w[i - 1];
            if i % words == 0 {
                t = [table[t[1] as usize] ^ round, table[t[2] as usize], table[t[3] as usize], table[t[0] as usize]];
                round = double(round);
            } else if words > 6 && i % words == 4 {
                t = t.map(|b| table[b as usize]);
            }
            let before = w[i - words];
            w.push([0, 1, 2, 3].map(|k| before[k] ^ t[k]));
        }
        let keys = w.as_chunks::<4>().0.iter().map(|k| std::array::from_fn(|i| k[i / 4][i % 4])).collect();
        let mixed = (0..=255).map(|b| [times(b, 14), times(b, 9), times(b, 13), times(b, 11)]).collect();
        Aes { keys, table, back, mixed }
    }

    fn encrypt(&self, b: &mut [u8; 16]) {
        let last = self.keys.len() - 1;
        for (r, key) in self.keys.iter().enumerate() {
            if r > 0 {
                let s: [u8; 16] = std::array::from_fn(|i| self.table[b[(i + i % 4 * 4) % 16] as usize]);
                *b = s;
                if r < last {
                    for c in b.as_chunks_mut::<4>().0 {
                        let all = c[0] ^ c[1] ^ c[2] ^ c[3];
                        *c = std::array::from_fn(|i| c[i] ^ all ^ double(c[i] ^ c[(i + 1) % 4]));
                    }
                }
            }
            b.iter_mut().zip(key).for_each(|(b, k)| *b ^= k);
        }
    }

    fn decrypt(&self, b: &mut [u8; 16]) {
        let last = self.keys.len() - 1;
        for (r, key) in self.keys.iter().enumerate().rev() {
            b.iter_mut().zip(key).for_each(|(b, k)| *b ^= k);
            if r == 0 {
                return;
            }
            if r < last {
                for c in b.as_chunks_mut::<4>().0 {
                    let m = c.map(|b| self.mixed[b as usize]);
                    *c = std::array::from_fn(|i| m[i][0] ^ m[(i + 1) % 4][3] ^ m[(i + 2) % 4][2] ^ m[(i + 3) % 4][1]);
                }
            }
            let s: [u8; 16] = std::array::from_fn(|i| self.back[b[(i + 16 - i % 4 * 4) % 16] as usize]);
            *b = s;
        }
    }

    /// Gives the block where the next piece goes on from.
    fn cbc_decrypt(&self, mut chain: [u8; 16], data: &mut [u8]) -> [u8; 16] {
        for b in data.as_chunks_mut::<16>().0 {
            let packed = *b;
            self.decrypt(b);
            b.iter_mut().zip(chain).for_each(|(b, c)| *b ^= c);
            chain = packed;
        }
        chain
    }

    fn cbc_encrypt(&self, mut chain: [u8; 16], data: &mut [u8]) {
        for b in data.as_chunks_mut::<16>().0 {
            b.iter_mut().zip(chain).for_each(|(b, c)| *b ^= c);
            self.encrypt(b);
            chain = *b;
        }
    }
}

/// The hash of the last revision, made to be slow.
fn slow_hash(salt: &[u8]) -> Vec<u8> {
    let mut k = sha256(salt).to_vec();
    let mut round = 0;
    loop {
        let mut data = k.repeat(64);
        let chain: [u8; 16] = std::array::from_fn(|i| k[16 + i]);
        Aes::new(&k[..16]).cbc_encrypt(chain, &mut data);
        k = match data[..16].iter().map(|b| *b as u32).sum::<u32>() % 3 {
            0 => sha256(&data).to_vec(),
            1 => sha512(&data, true)[..48].to_vec(),
            _ => sha512(&data, false).to_vec(),
        };
        round += 1;
        if round >= 64 && data.last().is_some_and(|b| *b as u32 + 32 <= round) {
            k.truncate(32);
            return k;
        }
    }
}

/// A message with its end, in blocks of `N` bytes.
fn padded<const N: usize>(data: &[u8], little: bool) -> Vec<u8> {
    let mut m = data.to_vec();
    m.push(0x80);
    while m.len() % N != N - 8 {
        m.push(0);
    }
    let bits = (data.len() as u64).wrapping_mul(8);
    m.extend_from_slice(&if little { bits.to_le_bytes() } else { bits.to_be_bytes() });
    m
}

fn md5(data: &[u8]) -> [u8; 16] {
    const TURNS: [u32; 16] = [7, 12, 17, 22, 5, 9, 14, 20, 4, 11, 16, 23, 6, 10, 15, 21];
    let k: [u32; 64] = std::array::from_fn(|i| ((i as f64 + 1.0).sin().abs() * 4_294_967_296.0) as u32);
    let mut h = [0x6745_2301u32, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    for block in padded::<64>(data, true).as_chunks::<64>().0 {
        let w: Vec<u32> = block.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
        let [mut a, mut b, mut c, mut d] = h;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => (b & c | !b & d, i),
                1 => (d & b | !d & c, (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), 7 * i % 16),
            };
            let t = a.wrapping_add(f).wrapping_add(k[i]).wrapping_add(w[g]);
            (a, d, c) = (d, c, b);
            b = b.wrapping_add(t.rotate_left(TURNS[i / 16 * 4 + i % 4]));
        }
        for (h, v) in h.iter_mut().zip([a, b, c, d]) {
            *h = h.wrapping_add(v);
        }
    }
    std::array::from_fn(|i| h[i / 4].to_le_bytes()[i % 4])
}

/// The first bits after the point of the roots of the first primes, which both hashes use.
fn roots(count: usize, cube: bool) -> Vec<u64> {
    let primes = (2u128..).filter(|n| (2..*n).take_while(|d| d * d <= *n).all(|d| n % d != 0));
    let root = |n: u128| {
        // The biggest `r` with r² ≤ n·2¹²⁸, or r³ ≤ n·2¹⁹², found bit by bit.
        let mut r = 0u128;
        for bit in (0..68).rev() {
            let t = r | 1 << bit;
            if at_most(t, n, cube) {
                r = t;
            }
        }
        r as u64
    };
    primes.take(count).map(root).collect()
}

/// Whether t² ≤ n·2¹²⁸, or t³ ≤ n·2¹⁹². In numbers of 32 bits, as they are too long.
fn at_most(t: u128, n: u128, cube: bool) -> bool {
    let parts = |v: u128| -> Vec<u64> { (0..4).map(|i| (v >> (32 * i)) as u32 as u64).collect() };
    let multiply = |a: &[u64], b: &[u64]| {
        let mut out = vec![0u64; a.len() + b.len()];
        for (i, x) in a.iter().enumerate() {
            let mut carry = 0;
            for (j, y) in b.iter().enumerate() {
                let v = x * y + out[i + j] + carry;
                out[i + j] = v & 0xffff_ffff;
                carry = v >> 32;
            }
            out[i + b.len()] += carry;
        }
        out
    };
    let t = parts(t);
    let mut power = multiply(&t, &t);
    if cube {
        power = multiply(&power, &t);
    }
    let mut limit = vec![0; if cube { 6 } else { 4 }];
    limit.extend(parts(n));
    limit.resize(power.len().max(limit.len()), 0);
    power.resize(limit.len(), 0);
    power.iter().rev().cmp(limit.iter().rev()).is_le()
}

fn sha256(data: &[u8]) -> [u8; 32] {
    use std::sync::OnceLock;
    static K: OnceLock<(Vec<u32>, Vec<u32>)> = OnceLock::new();
    let high = |v: Vec<u64>| v.into_iter().map(|n| (n >> 32) as u32).collect();
    let (k, start) = K.get_or_init(|| (high(roots(64, true)), high(roots(8, false))));
    let mut h: [u32; 8] = std::array::from_fn(|i| start[i]);
    for block in padded::<64>(data, false).as_chunks::<64>().0 {
        let mut w: Vec<u32> = block.as_chunks::<4>().0.iter().map(|b| u32::from_be_bytes(*b)).collect();
        for i in 16..64 {
            let (a, b) = (w[i - 15], w[i - 2]);
            let s0 = a.rotate_right(7) ^ a.rotate_right(18) ^ a >> 3;
            let s1 = b.rotate_right(17) ^ b.rotate_right(19) ^ b >> 10;
            w.push(w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1));
        }
        let mut v = h;
        for i in 0..64 {
            let [a, b, c, d, e, f, g, last] = v;
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let t = last.wrapping_add(s1).wrapping_add(e & f ^ !e & g).wrapping_add(k[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let u = s0.wrapping_add(a & b ^ a & c ^ b & c);
            v = [t.wrapping_add(u), a, b, c, d.wrapping_add(t), e, f, g];
        }
        h.iter_mut().zip(v).for_each(|(h, v)| *h = h.wrapping_add(v));
    }
    std::array::from_fn(|i| h[i / 4].to_be_bytes()[i % 4])
}

/// SHA-512, or SHA-384 in its first 48 bytes.
fn sha512(data: &[u8], short: bool) -> [u8; 64] {
    use std::sync::OnceLock;
    static K: OnceLock<(Vec<u64>, Vec<u64>)> = OnceLock::new();
    let (k, start) = K.get_or_init(|| (roots(80, true), roots(16, false)));
    let mut h: [u64; 8] = std::array::from_fn(|i| start[if short { 8 + i } else { i }]);
    let mut m = padded::<128>(data, false);
    // The size of the message has 16 bytes here, and the first ones are zero.
    if data.len() % 128 >= 112 && data.len() % 128 < 120 {
        let size = m.split_off(m.len() - 8);
        m.extend([0; 128]);
        m.extend(size);
    }
    for block in m.as_chunks::<128>().0 {
        let mut w: Vec<u64> = block.as_chunks::<8>().0.iter().map(|b| u64::from_be_bytes(*b)).collect();
        for i in 16..80 {
            let (a, b) = (w[i - 15], w[i - 2]);
            let s0 = a.rotate_right(1) ^ a.rotate_right(8) ^ a >> 7;
            let s1 = b.rotate_right(19) ^ b.rotate_right(61) ^ b >> 6;
            w.push(w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1));
        }
        let mut v = h;
        for i in 0..80 {
            let [a, b, c, d, e, f, g, last] = v;
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let t = last.wrapping_add(s1).wrapping_add(e & f ^ !e & g).wrapping_add(k[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let u = s0.wrapping_add(a & b ^ a & c ^ b & c);
            v = [t.wrapping_add(u), a, b, c, d.wrapping_add(t), e, f, g];
        }
        h.iter_mut().zip(v).for_each(|(h, v)| *h = h.wrapping_add(v));
    }
    std::array::from_fn(|i| h[i / 8].to_be_bytes()[i % 8])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn known_answers() {
        assert_eq!(hex(&md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(&md5(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert!(hex(&sha512(b"abc", false)).starts_with("ddaf35a193617abacc417349ae204131"));
        assert!(hex(&sha512(b"abc", true)).starts_with("cb00753f45a35e8bb5a03d699ac65007"));
        // Around the sizes where the padding needs one more block.
        for (n, start) in [(111, "fa9121c7b32b9e01"), (112, "c01d080efd492776"), (119, "130396a75cb483f2")] {
            assert!(hex(&sha512(&vec![b'a'; n], false)).starts_with(start), "{n}");
        }
        assert_eq!(hex(&rc4(b"Key", b"Plaintext")), "bbf316e8d940af0ad3");
        // FIPS 197, appendix C.
        let key: Vec<u8> = (0..32).collect();
        let plain: [u8; 16] = std::array::from_fn(|i| (i * 17) as u8);
        for (size, expected) in [(16, "69c4e0d86a7b0430d8cdb78070b4c55a"), (32, "8ea2b7ca516745bfeafc49904b496089")] {
            let aes = Aes::new(&key[..size]);
            let mut b = plain;
            aes.encrypt(&mut b);
            assert_eq!(hex(&b), expected);
            aes.decrypt(&mut b);
            assert_eq!(b, plain);
        }
    }
}
