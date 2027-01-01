//! The recovery key: another way to reach the vault key, for whoever forgets
//! the password. Long and random, so it needs no slow function in front.

use crate::{Error, Random, Result, base64};
use paios_core::json::{Json, object};
use paios_crypto::{self as crypto, Key, SALT};

const SECRET: usize = 24;
/// The same letters as the identifiers: none that look like another.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// How it is kept in the header.
#[derive(Clone, PartialEq)]
pub struct Recovery {
    seal: [u8; SALT],
    sealed_key: Vec<u8>,
    /// Proves, to whoever opened with the password, that it still works.
    check: Vec<u8>,
}

fn sum(secret: &[u8]) -> u8 {
    let mut out = [0; 32];
    crypto::blake2b(&[], secret, &mut out);
    out[0]
}

/// Eight groups of five letters. The last byte catches typing mistakes.
fn write(secret: &[u8; SECRET]) -> String {
    let (mut out, mut bits, mut n) = (String::new(), 0u32, 0);
    for b in secret.iter().copied().chain([sum(secret)]) {
        (bits, n) = (bits << 8 | u32::from(b), n + 8);
        while n >= 5 {
            n -= 5;
            if out.len() % 6 == 5 {
                out.push('-');
            }
            out.push(LETTERS[(bits >> n & 31) as usize] as char);
        }
    }
    out
}

/// Forgives spaces, lower case and letters that look alike.
fn read(text: &str) -> Option<[u8; SECRET]> {
    let (mut out, mut bits, mut n) = (Vec::new(), 0u32, 0);
    for c in text.chars().filter(|c| !c.is_whitespace() && *c != '-') {
        let c = match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        let v = LETTERS.iter().position(|l| *l as char == c)?;
        (bits, n) = (bits << 5 | v as u32, n + 5);
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    let (secret, end) = out.split_last_chunk::<1>().map(|(s, e)| (s.try_into().ok(), e[0]))?;
    secret.filter(|s: &[u8; SECRET]| n == 0 && sum(s) == end)
}

fn context(id: &str) -> Vec<u8> {
    format!("paios recovery 1 {id}").into_bytes()
}

impl Recovery {
    /// Returns also the text to write down. It is not kept anywhere.
    pub fn new(id: &str, key: &Key, random: Random) -> Result<(Recovery, String)> {
        let (mut secret, mut seal) = ([0; SECRET], [0; SALT]);
        random(&mut secret)?;
        random(&mut seal)?;
        let sealed_key = crypto::seal(&lock(&secret), &seal, &context(id), key.expose());
        let text = write(&secret);
        crypto::wipe(&mut secret);
        let mut r = Recovery { seal, sealed_key, check: Vec::new() };
        r.check = r.proof(key);
        Ok((r, text))
    }

    fn proof(&self, key: &Key) -> Vec<u8> {
        let mut out = vec![0; 16];
        let data = [&self.seal[..], &self.sealed_key].concat();
        crypto::blake2b(key.derive(b"recovery check").expose(), &data, &mut out);
        out
    }

    pub fn is_intact(&self, key: &Key) -> bool {
        self.proof(key) == self.check
    }

    pub fn open(&self, id: &str, text: &str) -> Result<Key> {
        let mistyped = || Error::Damaged("this is not a recovery key, check for a typing mistake".into());
        let mut secret = read(text).ok_or_else(mistyped)?;
        let key = crypto::open(&lock(&secret), &self.seal, &context(id), &self.sealed_key);
        crypto::wipe(&mut secret);
        let mut key = key.ok_or_else(|| Error::Damaged("this recovery key is not for this vault".into()))?;
        let out = Key::from_slice(&key).ok_or(Error::WrongPassword);
        crypto::wipe(&mut key);
        out
    }

    pub fn json(&self) -> Json {
        object([
            ("seal", base64::encode(&self.seal).into()),
            ("key", base64::encode(&self.sealed_key).into()),
            ("check", base64::encode(&self.check).into()),
        ])
    }

    pub fn parse(j: &Json) -> Option<Recovery> {
        let get = |k: &str| base64::decode(j.get(k)?.str()?);
        Some(Recovery { seal: get("seal")?.try_into().ok()?, sealed_key: get("key")?, check: get("check")? })
    }
}

fn lock(secret: &[u8; SECRET]) -> Key {
    let mut out = [0; crypto::KEY];
    crypto::blake2b(secret, b"recovery", &mut out);
    Key::new(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_handwriting() {
        let secret: [u8; SECRET] = std::array::from_fn(|i| (i * 37 + 11) as u8);
        let text = write(&secret);
        assert_eq!((text.len(), text.matches('-').count()), (47, 7), "{text}");
        assert_eq!(read(&text), Some(secret));
        let sloppy = text.to_lowercase().replace('-', " ").replace('0', "o").replace('1', "l");
        assert_eq!(read(&sloppy), Some(secret));
        for bad in ["", "-", "ABCDE", &text[1..], &format!("{text}0"), &text.replace('-', "u")] {
            assert_eq!(read(bad), None, "{bad}");
        }
        // One wrong letter is almost always caught, and never panics.
        let caught = (0..text.len()).filter(|i| {
            let mut t = text.clone().into_bytes();
            t[*i] = if t[*i] == b'7' { b'8' } else { b'7' };
            read(&String::from_utf8(t).unwrap()).is_none()
        });
        assert!(caught.count() >= 45);
    }
}
