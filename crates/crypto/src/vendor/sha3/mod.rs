//! SHA-3 and SHAKE (FIPS 202) from libcrux, portable version. See `../README.md`.

mod generic_keccak;
pub(crate) mod portable;
mod simd;
mod traits;
