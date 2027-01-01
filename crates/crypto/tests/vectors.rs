//! Official test vectors of the standards.
use paios_crypto::*;

fn hex(s: &str) -> Vec<u8> {
    let s: String = s.split_whitespace().collect();
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn rfc8439_aead() {
    let key = Key::from_slice(&(0x80..0xa0).collect::<Vec<u8>>()).unwrap();
    let nonce: [u8; 12] = hex("070000004041424344454647").try_into().unwrap();
    let context = hex("50515253c0c1c2c3c4c5c6c7");
    let text = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
    let sealed = hex("d31a8d34648e60db7b86afbc53ef7ec2a4aded51296e08fea9e2b5a736ee62d6
         3dbea45e8ca9671282fafb69da92728b1a71de0a9e060b2905d6a5b67ecd3b36
         92ddbd7f2d778b8c9803aee328091b58fab324e4fad675945585808b4831d7bc
         3ff4def08e4b7a9de576d26586cec64b61161ae10b594f09e26a7e902ecbd0600691");
    assert_eq!(chacha20poly1305_encrypt(&key, &nonce, &context, text), sealed);
    assert_eq!(chacha20poly1305_decrypt(&key, &nonce, &context, &sealed).unwrap(), text);
}

#[test]
fn rfc7693_blake2b() {
    let mut out = [0u8; 64];
    blake2b(&[], b"abc", &mut out);
    let expected = "ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d1
                    7d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923";
    assert_eq!(out[..], hex(expected)[..]);
}

/// Every length around the block boundary, with and without a key, against
/// digests computed by Python's hashlib.
#[test]
fn blake2b_lengths() {
    let data: Vec<u8> = (0..=255).collect();
    let mut all = Vec::new();
    for n in 0..=256 {
        for key in [&data[..0], &data[..32]] {
            let mut out = [0u8; 32];
            blake2b(key, &data[..n], &mut out);
            all.extend_from_slice(&out);
        }
    }
    let mut out = [0u8; 32];
    blake2b(&[], &all, &mut out);
    assert_eq!(out[..], hex("065047ee3883bf7c0bc38b5da5dff6baf631c81419b54d0cf234bc9e3010afcf")[..]);
}

#[test]
fn any_change_is_rejected() {
    let key = Key::new([7; 32]);
    let sealed = seal(&key, &[1; 24], b"context", b"text");
    assert_eq!(open(&key, &[1; 24], b"context", &sealed).unwrap(), b"text");
    for i in 0..sealed.len() {
        let mut bad = sealed.clone();
        bad[i] ^= 1;
        assert!(open(&key, &[1; 24], b"context", &bad).is_none());
    }
    assert!(open(&key, &[2; 24], b"context", &sealed).is_none());
    assert!(open(&key, &[1; 24], b"other", &sealed).is_none());
    assert!(open(&Key::new([8; 32]), &[1; 24], b"context", &sealed).is_none());
    assert!(open(&key, &[1; 24], b"context", &sealed[..15]).is_none());
}

#[test]
fn absurd_costs_are_refused() {
    let c = PasswordCost::DEFAULT;
    for bad in
        [PasswordCost { memory_kib: u32::MAX, ..c }, PasswordCost { passes: 0, ..c }, PasswordCost { lanes: 0, ..c }]
    {
        assert!(password_key(b"x", &[0; 16], bad).is_none());
    }
}

#[test]
#[ignore = "measurement"]
fn speed() {
    let t = std::time::Instant::now();
    password_key(b"password", &[0; 16], PasswordCost::DEFAULT).unwrap();
    println!("password: {:?}", t.elapsed());
    let (key, text) = (Key::new([7; 32]), vec![1u8; 1000]);
    let t = std::time::Instant::now();
    for _ in 0..50_000 {
        let s = seal(&key, &[1; 24], b"c", &text);
        open(&key, &[1; 24], b"c", &s).unwrap();
    }
    println!("50k x 1 KB sealed and opened: {:?}", t.elapsed());
}

#[test]
fn rfc9106_argon2id() {
    let cost = PasswordCost { memory_kib: 32, passes: 3, lanes: 4 };
    let mut out = [0u8; 32];
    assert!(argon2id(&[1; 32], &[2; 16], &[3; 8], &[4; 12], cost, &mut out));
    assert_eq!(out[..], hex("0d640df58d78766c08c037a34a8b53c9d01ef0452d75b65eb52520e96b01e659")[..]);
}
