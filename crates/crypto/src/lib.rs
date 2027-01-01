//! Ciphers, password and keys. Knows nothing about memories.
//!
//! The algorithms live in `vendor`, copied from reviewed projects. This file
//! only decides how they are combined.
#![forbid(unsafe_code)]

#[rustfmt::skip]
mod vendor;

pub mod owner;

pub const KEY: usize = 32;
pub const SALT: usize = 24;
pub const TAG: usize = 16;
/// Identifier written to disk. A new algorithm gets a new name.
pub const SEAL_ALGORITHM: &str = "blake2b-chacha20poly1305";
pub const PASSWORD_ALGORITHM: &str = "argon2id";

/// Wipes a buffer on a best-effort basis, without `unsafe`.
pub fn wipe(bytes: &mut [u8]) {
    bytes.fill(0);
    core::hint::black_box(bytes);
}

/// A key that wipes itself and never prints itself.
pub struct Key([u8; KEY]);

impl Key {
    pub fn new(bytes: [u8; KEY]) -> Self {
        Key(bytes)
    }
    pub fn from_slice(bytes: &[u8]) -> Option<Self> {
        bytes.try_into().ok().map(Key)
    }
    pub fn expose(&self) -> &[u8; KEY] {
        &self.0
    }
    /// An independent key for another purpose.
    pub fn derive(&self, purpose: &[u8]) -> Key {
        let mut out = [0u8; KEY];
        blake2b(&self.0, purpose, &mut out);
        Key(out)
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        wipe(&mut self.0);
    }
}

impl core::fmt::Debug for Key {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        f.write_str("Key(hidden)")
    }
}

/// BLAKE2b, keyed when `key` is not empty. The size of `out` sets the digest size.
pub fn blake2b(key: &[u8], input: &[u8], out: &mut [u8]) {
    assert!(key.len() <= 64 && (1..=64).contains(&out.len()) && input.len() < u32::MAX as usize);
    let (n, len, k) = (out.len() as u32, input.len() as u32, key.len() as u32);
    vendor::hacl::hash_blake2b::hash_with_key(out, n, input, len, key, k);
}

/// The plain RFC 8439 construction. A nonce must never repeat under one key,
/// so use [`seal`] unless you are implementing a standard.
pub fn chacha20poly1305_encrypt(key: &Key, nonce: &[u8; 12], context: &[u8], text: &[u8]) -> Vec<u8> {
    assert!(text.len() < u32::MAX as usize - 64 && context.len() < u32::MAX as usize);
    let mut out = vec![0u8; text.len() + TAG];
    let (body, tag) = out.split_at_mut(text.len());
    let (n, c) = (text.len() as u32, context.len() as u32);
    vendor::hacl::aead_chacha20poly1305::encrypt(body, tag, text, n, context, c, &key.0, nonce);
    out
}

pub fn chacha20poly1305_decrypt(key: &Key, nonce: &[u8; 12], context: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    let n = sealed.len().checked_sub(TAG)?;
    if n >= u32::MAX as usize - 64 || context.len() >= u32::MAX as usize {
        return None;
    }
    let (body, tag) = sealed.split_at(n);
    let mut out = vec![0u8; n];
    let c = context.len() as u32;
    let r = vendor::hacl::aead_chacha20poly1305::decrypt(&mut out, body, n as u32, context, c, &key.0, nonce, tag);
    (r == 0).then_some(out)
}

/// Encrypts and authenticates, with a key used only once.
///
/// The one-time key comes from `key` and a 24-byte random salt. That way no
/// counter has to be kept, and restoring an old copy of the vault can never
/// repeat a key and nonce pair.
pub fn seal(key: &Key, salt: &[u8; SALT], context: &[u8], text: &[u8]) -> Vec<u8> {
    chacha20poly1305_encrypt(&key.derive(salt), &[0; 12], context, text)
}

/// Returns nothing if the key, the salt, the context or the data were changed.
pub fn open(key: &Key, salt: &[u8; SALT], context: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    chacha20poly1305_decrypt(&key.derive(salt), &[0; 12], context, sealed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PasswordCost {
    pub memory_kib: u32,
    pub passes: u32,
    pub lanes: u32,
}

impl PasswordCost {
    /// RFC 9106 recommends at least 64 MiB with these passes and lanes.
    pub const DEFAULT: Self = PasswordCost { memory_kib: 256 * 1024, passes: 3, lanes: 4 };
    /// Only for tests: offers no protection.
    pub const TEST: Self = PasswordCost { memory_kib: 32, passes: 1, lanes: 1 };

    /// The cost is read from a file that someone may have altered, so it is
    /// bounded: otherwise opening a vault could exhaust the machine.
    pub fn is_sane(&self) -> bool {
        (1..=16).contains(&self.lanes)
            && (1..=64).contains(&self.passes)
            && self.memory_kib >= 8 * self.lanes
            && self.memory_kib <= 4 * 1024 * 1024
    }
}

/// Turns a password into a key, slowly on purpose.
pub fn password_key(password: &[u8], salt: &[u8], cost: PasswordCost) -> Option<Key> {
    let mut out = [0u8; KEY];
    argon2id(password, salt, &[], &[], cost, &mut out).then_some(Key(out))
}

#[doc(hidden)]
pub fn argon2id(password: &[u8], salt: &[u8], secret: &[u8], data: &[u8], cost: PasswordCost, out: &mut [u8]) -> bool {
    if !cost.is_sane() || salt.len() < 8 || out.len() < 4 || password.len() > 1 << 20 {
        return false;
    }
    let input = vendor::argon2::Input {
        password,
        salt,
        secret,
        data,
        memory_kib: cost.memory_kib,
        passes: cost.passes,
        lanes: cost.lanes,
    };
    vendor::argon2::argon2id(&input, out);
    true
}
