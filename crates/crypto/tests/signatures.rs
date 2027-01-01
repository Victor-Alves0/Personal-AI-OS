//! Official vectors: NIST ACVP (FIPS 204) and Wycheproof, in `vectors/`.
//! Long expected values are kept as their BLAKE2b-256.

use paios_crypto::owner::*;
use paios_crypto::{Key, blake2b};

fn bytes(hex: &str) -> Vec<u8> {
    if hex == "-" {
        return Vec::new();
    }
    (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect()
}

fn array<const N: usize>(hex: &str) -> [u8; N] {
    bytes(hex).try_into().unwrap()
}

fn hash(input: &[u8]) -> Vec<u8> {
    let mut out = [0; 32];
    blake2b(&[], input, &mut out);
    out.to_vec()
}

#[test]
fn sha512_matches_fips_180() {
    let abc = "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a\
               2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f";
    assert_eq!(sha512(b"abc").to_vec(), bytes(abc));
}

#[test]
fn ed25519_matches_rfc_8032() {
    // Tests 1 and 2 of section 7.1.
    for (secret, public, message, signature) in [
        (
            "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60",
            "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
            "-",
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        ),
        (
            "4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb",
            "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
            "72",
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
        ),
    ] {
        assert_eq!(ed25519_public(&array(secret)).to_vec(), bytes(public));
        assert_eq!(ed25519_sign(&array(secret), &bytes(message)).to_vec(), bytes(signature));
    }
}

#[test]
fn ed25519_accepts_and_refuses_as_wycheproof_says() {
    for line in include_str!("vectors/ed25519.txt").lines() {
        let f: Vec<_> = line.split(' ').collect();
        assert_eq!(ed25519_verify(&bytes(f[0]), &bytes(f[1]), &bytes(f[2])), f[3] == "1", "{line}");
    }
}

#[test]
fn ml_dsa_65_matches_nist_and_wycheproof() {
    // The repository keeps a selection; PAIOS_VECTORS points to a complete file.
    let text = match std::env::var("PAIOS_VECTORS") {
        Ok(path) => std::fs::read_to_string(path).unwrap(),
        Err(_) => include_str!("vectors/ml-dsa-65.txt").to_string(),
    };
    for line in text.lines() {
        let f: Vec<_> = line.split(' ').collect();
        let start = &line[..line.len().min(90)];
        match f[0] {
            "key" => {
                let (secret, public) = mldsa65_keys(&array(f[1]));
                assert_eq!((hash(&public), hash(&secret)), (bytes(f[2]), bytes(f[3])), "{start}");
            }
            "sign" => {
                let (secret, public) = mldsa65_keys(&array(f[1]));
                let signature = mldsa65_sign(&secret, &bytes(f[3]), &bytes(f[2]), &array(f[5]));
                assert_eq!(signature.map_or(Vec::new(), |s| hash(&s)), bytes(f[4]), "{start}");
                if let Some(s) = signature {
                    assert!(mldsa65_verify(&public, &bytes(f[3]), &bytes(f[2]), &s));
                }
            }
            "raw" => {
                let signature = mldsa65_sign(&array(f[1]), &bytes(f[3]), &bytes(f[2]), &array(f[4]));
                assert_eq!(hash(&signature.unwrap()), bytes(f[5]), "{start}");
            }
            "verify" => {
                let valid = mldsa65_verify(&bytes(f[1]), &bytes(f[3]), &bytes(f[2]), &bytes(f[4]));
                assert_eq!(valid, f[5] == "1", "{start}");
            }
            other => panic!("unknown line {other}"),
        }
    }
}

#[test]
fn a_signature_needs_both_halves() {
    let owner = Owner::new(&Key::new([7; 32]));
    let signature = owner.sign("note", b"message", &[1; 32]);
    assert_eq!((owner.public().len(), signature.len()), (PUBLIC_KEY, SIGNATURE));
    assert!(verify(owner.public(), "note", b"message", &signature));

    // One byte changed in either half, in the keys, in the message or in the purpose.
    for i in [0, 40, 63, 64, 2000, SIGNATURE - 1] {
        let mut bad = signature.clone();
        bad[i] ^= 1;
        assert!(!verify(owner.public(), "note", b"message", &bad), "byte {i}");
    }
    for i in [0, 31, 32, PUBLIC_KEY - 1] {
        let mut bad = owner.public().to_vec();
        bad[i] ^= 1;
        assert!(!verify(&bad, "note", b"message", &signature), "byte {i}");
    }
    assert!(!verify(owner.public(), "note", b"Message", &signature));
    assert!(!verify(owner.public(), "seal", b"message", &signature));
    assert!(!verify(owner.public(), "note", b"message", &signature[1..]));
    assert!(!verify(&[], "note", b"message", &signature));

    // Halves of two owners do not mix.
    let other = Owner::new(&Key::new([8; 32])).sign("note", b"message", &[1; 32]);
    let mixed = [&signature[..64], &other[64..]].concat();
    assert!(!verify(owner.public(), "note", b"message", &mixed));
}
