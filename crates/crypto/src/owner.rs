//! Signature of the vault's owner: classical and post-quantum together.
//!
//! A signature counts only when both halves are valid, so a forger has to
//! break Ed25519 and ML-DSA-65 at the same time.

use crate::vendor::{hacl, mldsa};
use crate::{Key, blake2b, wipe};
use mldsa::ml_dsa_generic::instantiations::portable::ml_dsa_65;

/// Identifier written to disk. A new algorithm gets a new name.
pub const SIGNATURE_ALGORITHM: &str = "ed25519+ml-dsa-65";
pub const PUBLIC_KEY: usize = 32 + MLDSA_PUBLIC;
pub const SIGNATURE: usize = 64 + MLDSA_SIGNATURE;
const MLDSA_PUBLIC: usize = 1952;
const MLDSA_SECRET: usize = 4032;
const MLDSA_SIGNATURE: usize = 3309;

/// The signing keys. Nothing extra is stored: they come from the vault key.
pub struct Owner {
    classical: Key,
    lattice: Key,
    public: Vec<u8>,
}

impl Owner {
    pub fn new(vault: &Key) -> Owner {
        let (classical, lattice) = (vault.derive(b"owner ed25519"), vault.derive(b"owner ml-dsa-65"));
        let mut public = ed25519_public(classical.expose()).to_vec();
        let (mut secret, lattice_public) = mldsa65_keys(lattice.expose());
        wipe(&mut secret);
        public.extend(lattice_public);
        Owner { classical, lattice, public }
    }

    pub fn public(&self) -> &[u8] {
        &self.public
    }

    /// `purpose` keeps a signature made for one thing from being used for another.
    /// `random` may be anything: if it is predictable the signature is still safe.
    pub fn sign(&self, purpose: &str, message: &[u8], random: &[u8; 32]) -> Vec<u8> {
        let digest = digest(&self.public, purpose, message);
        let mut out = ed25519_sign(self.classical.expose(), &digest).to_vec();
        let (mut secret, _) = mldsa65_keys(self.lattice.expose());
        out.extend(mldsa65_sign(&secret, &digest, CONTEXT, random).expect("the context is short"));
        wipe(&mut secret);
        out
    }
}

const CONTEXT: &[u8] = b"paios owner 1";

/// Whether the owner of `public` signed `message` for this `purpose`.
pub fn verify(public: &[u8], purpose: &str, message: &[u8], signature: &[u8]) -> bool {
    if public.len() != PUBLIC_KEY || signature.len() != SIGNATURE {
        return false;
    }
    let digest = digest(public, purpose, message);
    let ((a, b), (c, d)) = (public.split_at(32), signature.split_at(64));
    ed25519_verify(a, &digest, c) && mldsa65_verify(b, &digest, CONTEXT, d)
}

/// What is really signed. Both keys are in it, so neither half can be moved to
/// another pair of keys.
fn digest(public: &[u8], purpose: &str, message: &[u8]) -> Vec<u8> {
    let mut out = [CONTEXT, &[0], purpose.as_bytes(), &[0]].concat();
    for part in [public, message] {
        let mut hash = [0; 64];
        blake2b(&[], part, &mut hash);
        out.extend(hash);
    }
    out
}

#[doc(hidden)]
pub fn sha512(input: &[u8]) -> [u8; 64] {
    let mut out = [0; 64];
    hacl::hash_sha2::hash_512(&mut out, input, input.len().try_into().expect("short input"));
    out
}

#[doc(hidden)]
pub fn ed25519_public(secret: &[u8; 32]) -> [u8; 32] {
    let mut out = [0; 32];
    hacl::ed25519::secret_to_public(&mut out, secret);
    out
}

#[doc(hidden)]
pub fn ed25519_sign(secret: &[u8; 32], message: &[u8]) -> [u8; 64] {
    let mut out = [0; 64];
    hacl::ed25519::sign(&mut out, secret, message.len().try_into().expect("short message"), message);
    out
}

#[doc(hidden)]
pub fn ed25519_verify(public: &[u8], message: &[u8], signature: &[u8]) -> bool {
    public.len() == 32
        && signature.len() == 64
        && message.len().try_into().is_ok_and(|n| hacl::ed25519::verify(public, n, message, signature))
}

/// The secret and the public key.
#[doc(hidden)]
pub fn mldsa65_keys(seed: &[u8; 32]) -> ([u8; MLDSA_SECRET], [u8; MLDSA_PUBLIC]) {
    let (mut secret, mut public) = ([0; MLDSA_SECRET], [0; MLDSA_PUBLIC]);
    ml_dsa_65::generate_key_pair(*seed, &mut secret, &mut public);
    (secret, public)
}

#[doc(hidden)]
pub fn mldsa65_sign(
    secret: &[u8; MLDSA_SECRET],
    message: &[u8],
    context: &[u8],
    random: &[u8; 32],
) -> Option<[u8; MLDSA_SIGNATURE]> {
    let mut out = [0; MLDSA_SIGNATURE];
    ml_dsa_65::sign_mut(secret, message, context, *random, &mut out).ok().map(|()| out)
}

#[doc(hidden)]
pub fn mldsa65_verify(public: &[u8], message: &[u8], context: &[u8], signature: &[u8]) -> bool {
    let (Ok(public), Ok(signature)) = (public.try_into(), signature.try_into()) else {
        return false;
    };
    ml_dsa_65::verify(public, message, context, signature).is_ok()
}
