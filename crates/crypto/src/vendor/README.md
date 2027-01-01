# Vendored cryptography

We do not write our own ciphers. These files are copied from published crates so that the project builds with no external dependency.

| Folder | Origin | Commit | License |
|---|---|---|---|
| `hacl/` ChaCha20-Poly1305 | [`libcrux-chacha20poly1305` 0.0.12](https://crates.io/crates/libcrux-chacha20poly1305/0.0.12) | `764247886d3fdd0868e9f3af5fc8120c2debfd94` | Apache-2.0 |
| `hacl/` BLAKE2b | [`libcrux-blake2` 0.0.11](https://crates.io/crates/libcrux-blake2/0.0.11) | see crate | Apache-2.0 |
| `hacl/support.rs` | excerpts of `libcrux-hacl-rs` 0.0.8 | see crate | Apache-2.0 |
| `argon2/` Argon2id | [`argon2` 0.6.0, RustCrypto](https://crates.io/crates/argon2/0.6.0) | `b1e0ad6fe229b1ba74e4696c7359ab45d7e931f0` | MIT or Apache-2.0 |

The HACL* functions were formally verified upstream. **Argon2id was not**, and neither are our edits.

## What we changed

- **`hacl/`**: import paths; the unrolling macro became a plain loop; `memzero` really wipes (upstream leaves it empty); the streaming interface we do not use was removed; one call used only by upstream's own tests was removed.
- **`argon2/block.rs`**: the heap helper with `unsafe` was removed.
- **`argon2/mod.rs`**: Argon2id version 0x13 only, one lane after another, no `unsafe`, hashing through the BLAKE2b above.

## How we check it

`crates/crypto/tests` runs the official vectors of RFC 8439, RFC 7693 and RFC 9106. Update a file here only by repeating the copy from a newer release, never by hand.
