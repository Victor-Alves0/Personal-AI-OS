# Vendored cryptography

We do not write our own ciphers. These files are copied from published crates so that the project builds with no external dependency.

| Folder | Origin | Commit | License |
|---|---|---|---|
| `hacl/` ChaCha20-Poly1305 | [`libcrux-chacha20poly1305` 0.0.12](https://crates.io/crates/libcrux-chacha20poly1305/0.0.12) | `764247886d3fdd0868e9f3af5fc8120c2debfd94` | Apache-2.0 |
| `hacl/` BLAKE2b | [`libcrux-blake2` 0.0.11](https://crates.io/crates/libcrux-blake2/0.0.11) | see crate | Apache-2.0 |
| `hacl/support.rs` | excerpts of `libcrux-hacl-rs` 0.0.8 | see crate | Apache-2.0 |
| `hacl/` Ed25519 | [`libcrux-ed25519` 0.0.12](https://crates.io/crates/libcrux-ed25519/0.0.12), with two files of `libcrux-hacl-rs` 0.0.8 | `764247886d3fdd0868e9f3af5fc8120c2debfd94` | Apache-2.0 |
| `hacl/` SHA-512 | [`libcrux-sha2` 0.0.11](https://crates.io/crates/libcrux-sha2/0.0.11) | `764247886d3fdd0868e9f3af5fc8120c2debfd94` | Apache-2.0 |
| `mldsa/` ML-DSA-65 | [`libcrux-ml-dsa` 0.0.13](https://crates.io/crates/libcrux-ml-dsa/0.0.13) | `764247886d3fdd0868e9f3af5fc8120c2debfd94` | Apache-2.0 |
| `sha3/` SHAKE | [`libcrux-sha3` 0.0.13](https://crates.io/crates/libcrux-sha3/0.0.13) | `764247886d3fdd0868e9f3af5fc8120c2debfd94` | Apache-2.0 |
| `argon2/` Argon2id | [`argon2` 0.6.0, RustCrypto](https://crates.io/crates/argon2/0.6.0) | `b1e0ad6fe229b1ba74e4696c7359ab45d7e931f0` | MIT or Apache-2.0 |

The HACL* functions were formally verified upstream, and so were the arithmetic and the encodings of ML-DSA. **Argon2id, SHA-3 and the rest of ML-DSA were not**, and neither were our edits.

## What we changed

- **`hacl/`**: import paths; the unrolling macro became a plain loop; `memzero` really wipes (upstream leaves it empty); the streaming interface we do not use was removed; one call used only by upstream's own tests was removed.
- **Ed25519, SHA-512, `mldsa/` and `sha3/`**: import paths; annotations for the proof tools removed; only the portable code and only ML-DSA-65 and SHA-512 kept, without the versions for specific processors; wiping without `unsafe`, as above.
- **`argon2/block.rs`**: the heap helper with `unsafe` was removed.
- **`argon2/mod.rs`**: Argon2id version 0x13 only, one lane after another, no `unsafe`, hashing through the BLAKE2b above.

## How we check it

`crates/crypto/tests` runs the official vectors of RFC 8439, RFC 7693, RFC 9106 and RFC 8032, those of NIST for ML-DSA-65, and the hostile cases of [Wycheproof](https://github.com/C2SP/wycheproof).

The signature vectors in `tests/vectors` are a selection. All 365 that apply to ML-DSA-65 passed when the code was copied; to repeat it, point `PAIOS_VECTORS` to a complete file in the same format.

Update a file here only by repeating the copy from a newer release, never by hand.
